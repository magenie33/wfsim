// SPDX-License-Identifier: AGPL-3.0-or-later
import { hmac, json, later, limited, no, now, random, sameSite, sessionAccount, sha256 } from "./accounts.js";
import { devices, accountLedger, ledgerFrom, contributionOf } from "./contribution.js";
import { contributorAccounts } from "./contributor_identity.js";

const scopes = ["identity:read", "contribution:read"];
export const OAUTH_CLIENTS = {
  simfleet: { id: "simfleet", name: "simfleet", description: "Independent compute CLI client for WFSim.",
    homepage: "https://github.com/superexboom/simfleet", loopback: true, redirect_uris: [], allowed_scopes: scopes },
  sim_dcstat: { id: "sim_dcstat", name: "Sim.DCStat", description: "Independent contributor-points statistics tool for WFSim.",
    homepage: "https://github.com/ZTKenan/Sim.DCStat", loopback: true,
    redirect_uris: ["https://dc.jiuuvd.cn/contributors"], allowed_scopes: scopes },
};
const prefix = "/api/account/oauth";
const day = 86400;
const bearer = request => /^Bearer +([^\s]+)$/i.exec(request.headers.get("authorization"))?.[1];
const clientOf = id => typeof id === "string" && Object.hasOwn(OAUTH_CLIENTS, id) && OAUTH_CLIENTS[id];
const validScopes = (list, allowed) => Array.isArray(list) && list.length && list.every(s => allowed.includes(s));

function callbackAllowed(client, uri) {
  if (!client || typeof uri !== "string" || /[\\#\s\p{Cc}]/u.test(uri) || !URL.canParse(uri)) return false;
  const url = new URL(uri);
  if (url.username || url.password || url.hash || ["code", "state", "error"].some(key => url.searchParams.has(key))) return false;
  return client.redirect_uris.includes(uri) || client.loopback &&
    url.protocol === "http:" && (url.hostname === "127.0.0.1" || url.hostname === "localhost") && !!url.port;
}

export async function oauthMetadata(db, account) {
  const grants = await db.prepare(`SELECT id, client_id, scopes, created_at, updated_at FROM entity_oauth_grants
    WHERE account=? AND revoked_at IS NULL ORDER BY updated_at DESC`).bind(account).all();
  const tokens = await db.prepare(`SELECT id, name, scopes, created_at, expires_at, last_used_at FROM entity_oauth_tokens
    WHERE account=? AND kind='pat' AND revoked_at IS NULL AND expires_at>? ORDER BY created_at DESC`).bind(account, now()).all();
  const item = row => ({ ...row, scopes: row.scopes.split(" ") });
  return { grants: grants.results.map(row => ({ ...item(row), name: clientOf(row.client_id)?.name || row.client_id })),
    tokens: tokens.results.map(item) };
}

async function authorize(db, account, b, review) {
  const client = clientOf(b.client_id);
  const list = typeof b.scope === "string" && b.scope.split(" ");
  if (!callbackAllowed(client, b.redirect_uri) || !validScopes(list, client.allowed_scopes) ||
      b.code_challenge_method !== "S256" || typeof b.code_challenge !== "string" ||
      !/^[\w-]{43,128}$/.test(b.code_challenge) || (b.state !== undefined && typeof b.state !== "string") ||
      (b.response_type !== undefined && b.response_type !== "code")) return no("invalid_request");
  const { id, name, description, homepage } = client;
  const requested = [...new Set(list)].sort();
  if (review) return json({ ok: true, client: { id, name, description, homepage }, scopes: requested, redirect_uri: b.redirect_uri });
  const code = "wfsim_code_" + random(32), at = now();
  // A grant lists the union of approvals. Each code carries only its own approval.
  await db.batch([
    db.prepare("DELETE FROM state_oauth_authorization_codes WHERE expires_at<=?").bind(at),
    db.prepare(`WITH approved AS (
      INSERT INTO entity_oauth_grants(id,account,client_id,scopes,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?5)
      ON CONFLICT(account,client_id) WHERE revoked_at IS NULL DO UPDATE SET updated_at=?5,
        scopes=(SELECT string_agg(DISTINCT s,' ' ORDER BY s) FROM unnest(string_to_array(entity_oauth_grants.scopes || ' ' || ?4,' ')) s)
      RETURNING id)
      INSERT INTO state_oauth_authorization_codes(code_hash,account,grant_id,client_id,redirect_uri,scopes,code_challenge,created_at,expires_at)
      SELECT ?6,?2,id,?3,?7,?4,?8,?5,?9 FROM approved`)
      .bind(random(16), account, id, requested.join(" "), at, await sha256(code), b.redirect_uri, b.code_challenge, later(60)),
  ]);
  const url = new URL(b.redirect_uri);
  url.searchParams.set("code", code);
  if (b.state !== undefined) url.searchParams.set("state", b.state);
  return json({ ok: true, redirect_to: url.href });
}

async function personal(db, account, { name, scopes: list, expires_days: days = 90 }) {
  if (typeof name !== "string" || !name.trim() || !/^[^\p{Cc}]{1,40}$/u.test(name) ||
      !validScopes(list, scopes) || !Number.isInteger(days) || days < 1 || days > 365) return no("invalid_request");
  const token = "wfsim_pat_" + random(32);
  const item = { id: random(16), name: name.trim(), scopes: [...new Set(list)].sort(), created_at: now(), expires_at: later(days * day) };
  const [, inserted] = await db.batch([
    db.prepare("SELECT id FROM entity_accounts WHERE id=? FOR UPDATE").bind(account),
    db.prepare(`INSERT INTO entity_oauth_tokens(id,token_hash,account,kind,name,scopes,created_at,expires_at)
      SELECT ?1,?2,?3,'pat',?4,?5,?6,?7 WHERE
      (SELECT count(*) FROM entity_oauth_tokens WHERE account=?3 AND kind='pat' AND revoked_at IS NULL AND expires_at>?6)<20 RETURNING id`)
      .bind(item.id, await sha256(token), account, item.name, item.scopes.join(" "), item.created_at, item.expires_at),
  ]);
  return inserted.results.length ? json({ ok: true, token, item }) : no("token_limit", 409);
}

async function revoke(db, account, { id, kind }) {
  if (typeof id !== "string") return no("invalid_request");
  const at = now();
  if (kind === "grant") await db.batch([
    db.prepare("UPDATE entity_oauth_grants SET revoked_at=? WHERE account=? AND id=? AND revoked_at IS NULL").bind(at, account, id),
    db.prepare("UPDATE entity_oauth_tokens SET revoked_at=? WHERE account=? AND grant_id=? AND revoked_at IS NULL").bind(at, account, id),
  ]);
  else if (kind === "token") await db.prepare("UPDATE entity_oauth_tokens SET revoked_at=? WHERE account=? AND id=? AND revoked_at IS NULL")
    .bind(at, account, id).run();
  else return no("invalid_request");
  return json({ ok: true });
}

async function exchange(db, b) {
  if (b.grant_type !== "authorization_code" || !callbackAllowed(clientOf(b.client_id), b.redirect_uri) ||
      typeof b.code !== "string" || typeof b.code_verifier !== "string" || !/^[\w.~-]{43,128}$/.test(b.code_verifier)) return no("invalid_grant", 400, { error: "invalid_grant" });
  const token = "wfsim_oat_" + random(32), seconds = 30 * day;
  const row = await db.prepare(`WITH consumed AS (
    UPDATE state_oauth_authorization_codes SET used_at=?1 WHERE code_hash=?2 AND used_at IS NULL AND expires_at>?1
      AND client_id=?3 AND redirect_uri=?4 AND code_challenge=?5 RETURNING account,client_id,grant_id,scopes)
    INSERT INTO entity_oauth_tokens(id,token_hash,account,kind,grant_id,client_id,scopes,created_at,expires_at)
    SELECT ?6,?7,c.account,'oauth',c.grant_id,c.client_id,c.scopes,?1,?8 FROM consumed c
      JOIN entity_oauth_grants g ON g.id=c.grant_id WHERE g.revoked_at IS NULL FOR UPDATE OF g RETURNING scopes`)
    .bind(now(), await sha256(b.code), b.client_id, b.redirect_uri, await sha256(b.code_verifier),
      random(16), await sha256(token), later(seconds)).first();
  return row ? json({ ok: true, access_token: token, token_type: "Bearer", expires_in: seconds, scope: row.scopes }) : no("invalid_grant", 400, { error: "invalid_grant" });
}

async function read(request, env, path) {
  const token = bearer(request);
  const row = token && await env.ACCOUNTS.prepare(`SELECT account,client_id,scopes,id FROM entity_oauth_tokens t
    WHERE token_hash=? AND revoked_at IS NULL AND expires_at>? AND
    (kind='pat' OR EXISTS(SELECT 1 FROM entity_oauth_grants g WHERE g.id=t.grant_id AND g.revoked_at IS NULL))`)
    .bind(await sha256(token), now()).first();
  if (!row) return no("invalid_token", 401);
  const identity = path === "/api/v1/me";
  if (!row.scopes.split(" ").includes(identity ? "identity:read" : "contribution:read")) return no("insufficient_scope", 403);
  if (env.ACCOUNTS_PAUSED !== "1") await env.ACCOUNTS.prepare("UPDATE entity_oauth_tokens SET last_used_at=? WHERE id=?")
    .bind(now(), row.id).run().catch(() => {});
  const { account } = row;
  if (identity) {
    const person = (await contributorAccounts(env, [account])).get(account);
    if (!person) return no("invalid_token", 401);
    const sub = (await hmac(env.AUTH_SECRET, "oauth-sub:" + (row.client_id || "pat") + ":" + account)).slice(0, 32);
    return json({ ok: true, sub, username: person.username, display_name: person.name === person.display_name ? person.display_name : null,
      named: !!person.named, profile: person.named ? person.profile_id : null, developer_honors: person.developer_honors || [],
      contributor_rank: env.LIBRARY ? (await contributionOf(env, account)).contributor_rank : null });
  }
  if (!env.LIBRARY) return no("unavailable", 503);
  if (path === "/api/v1/contribution") return devices(request, env, account);
  return accountLedger(env, account, ledgerFrom(new URL(request.url).searchParams.get("from") ?? undefined));
}

async function handle(request, env, path, external) {
  const get = path === prefix || path.startsWith("/api/v1/");
  if (request.method !== (get ? "GET" : "POST")) return no("method", 405);
  const db = env.ACCOUNTS;
  if (!db || !env.AUTH_SECRET) return no("unavailable", 503);
  if (await limited(env, request, path + ":")) return no("rate_limited", 429);
  if (!external && !get && !sameSite(request)) return no("cross_site", 403);
  const account = !external && await sessionAccount(env, request);
  if (!external && !account) return no("not_signed_in", 401);
  if (get) return external ? read(request, env, path) : json({ ok: true, scopes, ...await oauthMetadata(db, account) });
  const text = await request.text();
  if (text.length > 8192) return no("too_large", 413);
  let b;
  try {
    b = external && request.headers.get("content-type")?.startsWith("application/x-www-form-urlencoded")
      ? Object.fromEntries(new URLSearchParams(text)) : JSON.parse(text || "{}");
  } catch { return no("invalid_request"); }
  if (!b || typeof b !== "object" || Array.isArray(b)) return no("invalid_request");
  if (path === "/api/oauth/token") return exchange(db, b);
  if (path === "/api/oauth/revoke") {
    const token = b.token || bearer(request);
    if (typeof token !== "string") return no("invalid_request");
    await db.prepare("UPDATE entity_oauth_tokens SET revoked_at=? WHERE token_hash=? AND revoked_at IS NULL").bind(now(), await sha256(token)).run();
    return json({ ok: true });
  }
  if (path === prefix + "/tokens") return personal(db, account, b);
  if (path === prefix + "/revoke") return revoke(db, account, b);
  if ([prefix + "/authorize/review", prefix + "/authorize/approve"].includes(path)) return authorize(db, account, b, path.endsWith("/review"));
  return no("not_found", 404);
}

export const oauthCors = { "access-control-allow-origin": "*", "access-control-allow-headers": "authorization, content-type",
  "access-control-allow-methods": "GET, POST, OPTIONS", "cache-control": "no-store" };

export async function oauthRoute(request, env, path) {
  if (path === prefix || path.startsWith(prefix + "/")) return handle(request, env, path, false);
  if (!path.startsWith("/api/v1/") && !path.startsWith("/api/oauth/")) return null;
  if (request.method === "OPTIONS") return new Response(null, { status: 204, headers: oauthCors });
  const known = ["/api/oauth/token", "/api/oauth/revoke", "/api/v1/me", "/api/v1/contribution", "/api/v1/contribution/ledger"];
  const response = known.includes(path) ? await handle(request, env, path, true) : no("not_found", 404);
  for (const [key, value] of Object.entries(oauthCors)) response.headers.set(key, value);
  if (response.status === 401) response.headers.set("www-authenticate", 'Bearer error="invalid_token"');
  return response;
}
