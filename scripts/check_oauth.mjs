// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from "node:assert/strict";
import worker from "../worker/index.js";
import { sha256 } from "../worker/accounts.js";
import { testDb } from "./pg/test_db.mjs";

const db = await testDb("accounts");
const env = { ACCOUNTS: db, LIBRARY: await testDb("library"), AUTH_SECRET: "test" };
const account = "private-account-id", origin = "https://wfsim.app";
await db.run("INSERT INTO entity_accounts(id,created_at,username,profile_id) VALUES(?,'2026','alice','public-profile')", account);
await db.run("INSERT INTO state_login_sessions(token_hash,account,expires_at) VALUES(?,?,'2999')", await sha256("session"), account);
const device = "0123456789abcdef01234567";
await db.run("INSERT INTO relation_account_compute_devices(verifier,account,claimed_at,label) VALUES(?,?,'2026','Desktop')", device, account);
await db.run("INSERT INTO record_compute_device_ownership_intervals(verifier,account,from_hour) VALUES(?,?,'2026-01-01T01')", device, account);
for (const hour of ["2026-01-01T00", "2026-01-01T01"]) await env.LIBRARY.run(
  "INSERT INTO record_hourly_compute_totals(verifier,hour,work,tasks) VALUES(?,?,1000000000,1)", device, hour);
const base = "/api/account/oauth", review = base + "/authorize/review", approve = base + "/authorize/approve";
const me = "/api/v1/me", summary = "/api/v1/contribution", ledger = summary + "/ledger";
async function call(path, body, token, status = 200, method = body ? "POST" : "GET") {
  const form = body instanceof URLSearchParams;
  const r = await worker.fetch(new Request(origin + path, { method, headers: { origin,
    "content-type": form ? "application/x-www-form-urlencoded" : "application/json",
    ...(token ? { authorization: "Bearer " + token } : { cookie: "wfsim_session=session" }) },
    body: form ? body : JSON.stringify(body) }), env, null);
  const text = await r.text();
  assert.equal(r.status, status, path + " " + text);
  if (method === "OPTIONS") return assert.match(r.headers.get("access-control-allow-headers"), /authorization/);
  const result = JSON.parse(text);
  if (status === 200) assert(result.ok);
  return result;
}
for (const headers of [{ origin }, { origin: "https://example.org", cookie: "wfsim_session=session" }]) {
  const r = await worker.fetch(new Request(origin + review, { method: "POST", body: "{}", headers: { ...headers, "content-type": "application/json" } }), env, null);
  assert.equal(r.status, headers.cookie ? 403 : 401);
}
const verifier = "x".repeat(48);
const params = { client_id: "simfleet", redirect_uri: "http://127.0.0.1:5555/callback", scope: "identity:read contribution:read",
  code_challenge_method: "S256", code_challenge: await sha256(verifier), state: "a+b" };
for (const change of [{ client_id: "unknown" }, { scope: "write" }, { scope: "" }, { code_challenge_method: "plain" },
  { code_challenge: "short" }, { redirect_uri: "http://localhost:123@evil.test/" },
  { redirect_uri: "https://dc.jiuuvd.cn/contributors" }]) await call(review, { ...params, ...change }, null, 400);
assert.equal((await call(review, params)).client.name, "simfleet");
const dcstatCallback = "https://dc.jiuuvd.cn/contributors";
const dcstatParams = { ...params, client_id: "sim_dcstat", redirect_uri: dcstatCallback };
assert.equal((await call(review, dcstatParams)).client.name, "Sim.DCStat");
for (const redirect_uri of ["http://127.0.0.1:5555/callback", "http://localhost:5555/contributors"])
  assert.equal((await call(review, { ...dcstatParams, redirect_uri })).redirect_uri, redirect_uri);
for (const redirect_uri of ["https://dc.jiuuvd.cn/", "https://dc.jiuuvd.cn/contributors/",
  "https://dc.jiuuvd.cn/contributors?x=1", "http://dc.jiuuvd.cn/contributors",
  "https://dc.jiuuvd.cn/contributors#frag", "https://evil.test/contributors"])
  await call(review, { ...dcstatParams, redirect_uri }, null, 400);
const issue = async (p = params) => {
  const url = new URL((await call(approve, p)).redirect_to);
  assert.equal(url.searchParams.get("state"), p.state);
  return { client_id: p.client_id, redirect_uri: p.redirect_uri, code: url.searchParams.get("code"),
    grant_type: "authorization_code", code_verifier: verifier };
};
const exchange = "/api/oauth/token", expired = await issue();
await db.run("UPDATE state_oauth_authorization_codes SET expires_at='2000'");
await call(exchange, expired, null, 400);
const code = await issue();
for (const change of [{ code_verifier: "y".repeat(48) }, { redirect_uri: "http://localhost:5555/" }, { client_id: "sim_dcstat" }])
  await call(exchange, { ...code, ...change }, null, 400);
const { access_token: token } = await call(exchange, new URLSearchParams(code));
await call(exchange, code, null, 400);
for (const path of [me, summary, ledger]) {
  await call(path, undefined, null, 401);
  await call(path, undefined, null, 204, "OPTIONS");
  const result = await call(path, undefined, token);
  assert(!JSON.stringify(result).includes(account) && !("email" in result));
  if (path === me) assert.equal(result.profile, null);
}
const history = await call(ledger + "?from=", undefined, token);
assert.deepEqual(history.hours, [{ hour: "2026-01-01T01", id: device.slice(0, 6), points: 1 }]);
assert(!JSON.stringify(history).includes(device));
assert.equal((await call(summary, undefined, token)).devices[0].id, device.slice(0, 6));
const library = env.LIBRARY;
delete env.LIBRARY;
await call(ledger, undefined, token, 503);
env.LIBRARY = library;
await db.run("INSERT INTO state_account_public_attribution(account,named,chosen_at) VALUES(?,1,'2026')", account);
const named = await call(me, undefined, token);
assert.equal(named.profile, "public-profile");
assert.equal(named.sub.length, 32);
const pending = await issue();
await call(base + "/revoke", { kind: "grant", id: (await call(base)).grants[0].id });
await call(me, undefined, token, 401);
await call(exchange, pending, null, 400);
const dcstatCode = await issue(dcstatParams);
for (const change of [{ redirect_uri: "http://127.0.0.1:5555/callback" }, { client_id: "simfleet" }])
  await call(exchange, { ...dcstatCode, ...change }, null, 400);
const { access_token: dcstatToken } = await call(exchange, dcstatCode);
const dcstatMe = await call(me, undefined, dcstatToken);
assert.equal(dcstatMe.sub.length, 32);
assert.notEqual(dcstatMe.sub, named.sub);
await call(summary, undefined, dcstatToken);
const pat = { name: "test", scopes: ["identity:read"] };
for (const change of [{ scopes: [] }, { scopes: ["write"] }, { name: "bad\n" }, { expires_days: 366 }])
  await call(base + "/tokens", { ...pat, ...change }, null, 400);
const created = await call(base + "/tokens", pat);
const hash = await sha256(created.token);
assert.equal((await db.get("SELECT token_hash FROM entity_oauth_tokens WHERE kind='pat'")).token_hash, hash);
assert.notEqual((await call(me, undefined, created.token)).sub, named.sub);
assert.equal((await call(summary, undefined, created.token, 403)).reason, "insufficient_scope");
const list = JSON.stringify([await call(base), (await call("/api/account/export", {})).oauth]);
assert(list.includes(created.item.id));
assert(!list.includes(hash) && !list.includes(created.token) && !list.includes("token_hash"));
env.ACCOUNTS_PAUSED = "1";
await call(base);
await call(me, undefined, created.token);
for (const path of [approve, base + "/tokens", exchange, "/api/oauth/revoke"]) await call(path, {}, null, 503);
delete env.ACCOUNTS_PAUSED;
await call(base + "/revoke", { kind: "token", id: created.item.id });
await call(me, undefined, created.token, 401);
const other = await call(base + "/tokens", pat);
for (let i = 0; i < 2; i++) await call("/api/oauth/revoke", {}, other.token);
await call(me, undefined, other.token, 401);
const stale = await call(base + "/tokens", pat);
await db.run("UPDATE entity_oauth_tokens SET expires_at=? WHERE id=?", "2000", stale.item.id);
await call(me, undefined, stale.token, 401);
await db.run("DELETE FROM entity_accounts WHERE id=?", account);
for (const table of ["entity_oauth_tokens", "entity_oauth_grants", "state_oauth_authorization_codes"])
  assert.equal(await db.get("SELECT * FROM " + table) ?? null, null);
console.log("OAuth PKCE, scoped Bearer reads, PATs, pause, revocation and deletion passed");
