// SPDX-License-Identifier: AGPL-3.0-or-later
// Candidate rows are checked against the published board by the calculator's shared identity API.
import { json, no, sessionAccount, sameSite, limited } from "./accounts.js";
import { CREDIT_KEEP_MS } from "./computation_records.js";
import { iso } from "./instant.js";
import { contributionOf } from "./contribution.js";
import { accountBadgeView, badgesArchiveOn } from "./badges.js";
import { contributorAccounts, contributorMarks, witnessNames } from "./contributor_identity.js";

const ID = /^[a-f0-9]{32}$/, SLUG = /^[a-z0-9_]{1,128}$/;
const reply = (body, status = 200) => json(body, status, { "cache-control": "no-store" });
const bounded = value => typeof value === "string" && value.length <= 200;
const minute = at => typeof at === "string" ? at.slice(0, 16) : "";
async function ownershipSpans(env, account) {
  const { results } = await env.ACCOUNTS.prepare("SELECT verifier,from_hour,until_hour FROM record_compute_device_ownership_intervals WHERE account=?").bind(account).all();
  return JSON.stringify(results);
}
const OWNED_WITNESS_SQL = `EXISTS (SELECT 1 FROM jsonb_to_recordset((?1::text)::jsonb) o(verifier text,from_hour text,until_hour text)
  WHERE o.verifier=w.device AND left(w.credited_at,13)>=o.from_hour AND (o.until_hour IS NULL OR left(w.credited_at,13)<o.until_hour))`;
const roleOf = position => position === 0 ? "calculator" : "verifier";
async function namesForRows(env, rows, table, key, mine = []) {
  if (!rows.length) return [];
  const wanted = JSON.stringify(rows.map(row => key === "question" ? { question: row.question } : { identity: row.identity, ruler: row.ruler, mode: row.mode, measured_at: row.finished_at }));
  const match = key === "question" ? "x.question=w.question" : "x.identity=w.identity AND x.ruler=w.ruler AND x.mode=w.mode AND x.measured_at=w.measured_at";
  const shape = key === "question" ? "question text" : "identity text,ruler text,mode text,measured_at text";
  const { results } = await env.LIBRARY.prepare(`SELECT w.* FROM ${table} w JOIN jsonb_to_recordset((?::text)::jsonb) x(${shape}) ON ${match}
    ORDER BY w.position`).bind(wanted).all();
  const named = await witnessNames(env, results);
  return rows.map(row => {
    let my_role;
    const witnesses = results.flatMap((w, i) => {
      if (key === "question" ? w.question !== row.question : w.identity !== row.identity || w.ruler !== row.ruler
        || w.mode !== row.mode || w.measured_at !== row.finished_at) return [];
      const hour = w.credited_at.slice(0, 13), role = roleOf(w.position);
      if (!w.official && mine.some(s => s.verifier === w.device && s.from_hour <= hour && (!s.until_hour || hour < s.until_hour))) my_role ??= role;
      return [{ ...named[i], position: w.position, role }];
    });
    return { ...row, witnesses, ...(my_role ? { my_role } : {}) };
  });
}
export async function computationNames(env, rows) {
  if (!env.LIBRARY || !rows.length) return [];
  const { results } = await env.LIBRARY.prepare(`SELECT s.identity,s.ruler,s.mode,s.score,s.measured_by,s.finished_at
    FROM board_facts s JOIN jsonb_to_recordset((?::text)::jsonb) x(identity text,ruler text,mode text)
      ON x.identity=s.identity AND x.ruler=s.ruler AND x.mode=s.mode WHERE s.retired_at IS NULL`).bind(JSON.stringify(rows)).all();
  const current = results.filter(s => rows.some(row => row.identity === s.identity && row.ruler === s.ruler && row.mode === s.mode
    && minute(row.measured_at) === minute(s.finished_at) && row.measured_by === s.measured_by.replace(/^verified:/, "")
    && Math.abs(row.score - s.score) <= 1e-12 * Math.max(1, Math.abs(s.score))));
  const named = await namesForRows(env, current, "relation_measurement_witnesses", "score");
  return named.map(row => ({ identity: row.identity, ruler: row.ruler, mode: row.mode, measured_at: row.finished_at,
    witnesses: row.witnesses.length ? row.witnesses : row.measured_by.startsWith("verified:") ? [] : [{ official: true, name: null }] }));
}
export async function contributorProfilesRoute(request, env, path) {
  const profile = path.match(/^\/api\/contributors\/profile\/([a-f0-9]{32})$/);
  const record = path.match(/^\/api\/computations\/([a-f0-9]{32})$/);
  if (!profile && !record && !["/api/account/contribution-profile", "/api/computations/names"].includes(path)) return null;
  if (!env.ACCOUNTS || (!env.LIBRARY && (record || path === "/api/computations/names"))) return no("unavailable", 503);
  if (await limited(env, request, "computation_records", "BOARD_LIMIT")) return no("rate_limited", 429);
  if (path === "/api/computations/names") {
    if (request.method !== "POST" || !sameSite(request)) return no("bad_request", 403);
    const raw = await request.text();
    if (raw.length > 131072) return no("too_large", 413);
    let body;
    try { body = JSON.parse(raw); } catch { return no("not_json"); }
    if (!Array.isArray(body?.rows) || body.rows.length > 200 || body.rows.some(row => !row || !ID.test(row.identity || "")
      || !SLUG.test(row.ruler || "") || !SLUG.test(row.mode || "") || !bounded(row.measured_at) || !bounded(row.measured_by) || !Number.isFinite(row.score))) return no("bad_rows");
    return reply({ ok: true, rows: await computationNames(env, body.rows) });
  }
  if (request.method !== "GET") return no("method", 405);
  if (record) {
    const row = await env.LIBRARY.prepare("SELECT * FROM state_public_computation_summaries WHERE question=? AND expires_at>?").bind(record[1], iso(Date.now())).first();
    if (!row) return no("unavailable", 410);
    return reply({ ok: true, record: (await namesForRows(env, [row], "relation_computation_witnesses", "question"))[0] });
  }
  const me = await sessionAccount(env, request);
  if (!profile && !me) return no("not_signed_in", 401);
  const people = await contributorAccounts(env, [profile ? profile[1] : me], !!profile);
  const person = profile ? people.values().next().value : people.get(me), account = person?.id;
  if (!person || !person.named && account !== me) return no("not_found", 404);
  const query = new URL(request.url).searchParams, kind = query.get("kind") || "board", weapon = query.get("weapon") || "";
  const view = query.get("view") || "full", size = Number(query.get("limit") || 50);
  let before = null;
  try { before = query.has("before") ? JSON.parse(query.get("before")) : null; } catch { return no("bad_cursor"); }
  if (!["full", "identity", "summary", "records", "count"].includes(view) || !Number.isInteger(size) || size < 1 || size > 50
    || !["board", "optimization", "recent"].includes(kind) || weapon && !SLUG.test(weapon) || before && (!Array.isArray(before)
    || before.length !== (kind === "board" ? 4 : kind === "recent" ? 1 : 2) || !before.every(bounded))) return no("bad_query");
  const role = query.get("role") || "";
  if (!["", "calculator", "verifier"].includes(role)) return no("bad_query");
  if (kind === "recent" && account !== me) return no("not_found", 404);
  const identity = { id: person.profile_id, name: person.name, username: person.username, named: !!person.named, you: account === me, developer_honors: person.developer_honors || [] };
  if (view === "identity") return reply({ ok: true, profile: identity });
  identity.mark = (await contributorMarks(env, people))?.[account] || null;
  if (!env.LIBRARY) return no("unavailable", 503);
  const badgeView = env.ACCOUNTS && badgesArchiveOn(env) && view !== "identity" ? await accountBadgeView(env, account) : null;
  identity.badges = badgeView ? badgeView.shown.profile.map(id => badgeView.badges.find(b => b.id === id)).filter(Boolean) : [];
  const contribution = view === "records" || view === "count" ? {} : await contributionOf(env, account);
  if (view === "summary") return reply({ ok: true, profile: { ...identity, ...contribution }, keep_days: 14 });
  const owners = await ownershipSpans(env, account);
  const mine = identity.you ? JSON.parse(owners) : [];
  if (view === "count") {
    const value = await env.LIBRARY.prepare(`SELECT count(*) AS n FROM
      jsonb_to_recordset((?1::text)::jsonb) o(verifier text,from_hour text,until_hour text)
      JOIN relation_measurement_witnesses w ON w.device=o.verifier COLLATE "C"
      WHERE left(w.credited_at,13)>=o.from_hour AND (o.until_hour IS NULL OR left(w.credited_at,13)<o.until_hour)
      AND NOT EXISTS (SELECT FROM entity_measurement_reviews r JOIN state_board_measurement_selection s ON s.review_id=r.id
        WHERE r.invalidated_at IS NOT NULL AND r.state<>'succeeded' AND (w.identity,w.ruler,w.mode)=(s.identity,s.ruler,s.mode))`).bind(owners).first();
    return reply({ ok: true, count: Number(value.n) });
  }
  let rows, next;
  if (kind === "recent") {
    const floor = iso(Date.now() - CREDIT_KEEP_MS);
    const { results } = await env.LIBRARY.prepare(`WITH hits AS (
      SELECT h.* FROM jsonb_to_recordset((?1::text)::jsonb) o(verifier text,from_hour text,until_hour text)
      CROSS JOIN LATERAL (
        SELECT c.credited_at, count(*) FILTER (WHERE position=0) AS calculations,
          count(*) FILTER (WHERE position>0) AS verifications, sum(work) AS work, array_agg(DISTINCT kind) AS kinds
        FROM record_recent_compute_credits c WHERE c.verifier=o.verifier COLLATE "C"
          AND c.credited_at>=?2::text AND c.credited_at<?3::text AND left(c.credited_at,13)>=o.from_hour
          AND (o.until_hour IS NULL OR left(c.credited_at,13)<o.until_hour)
        GROUP BY c.credited_at ORDER BY c.credited_at DESC LIMIT ?4::bigint
      ) h)
      SELECT credited_at,sum(calculations) AS calculations,sum(verifications) AS verifications,sum(work) AS work,
        json_agg(kinds) AS kinds FROM hits GROUP BY credited_at ORDER BY credited_at DESC LIMIT ?4::bigint`)
      .bind(owners, floor, before?.[0] || "9999", size + 1).all();
    return reply({ ok: true, profile: identity, kind, candidates: results.slice(0, size),
      next: results.length > size ? [results[size - 1].credited_at] : null });
  }
  if (kind === "board") {
    const cursor = before || ["9999", "~", "~", "~"];
    // Bound each device scan before combining devices or loading full build JSON.
    ({ results: rows } = await env.LIBRARY.prepare(`WITH page AS MATERIALIZED (
      SELECT DISTINCT hit.* FROM jsonb_to_recordset((?1::text)::jsonb) o(verifier text,from_hour text,until_hour text)
      CROSS JOIN LATERAL (
        SELECT w.identity,w.ruler,w.mode,w.measured_at FROM relation_measurement_witnesses w
        WHERE w.device=o.verifier COLLATE "C" AND left(w.credited_at,13)>=o.from_hour
        AND (o.until_hour IS NULL OR left(w.credited_at,13)<o.until_hour)
        AND (?8::text='' OR (?8::text='calculator')=(w.position=0))
        AND (w.measured_at,w.identity,w.ruler,w.mode)<(?3::text,?4::text,?5::text,?6::text)
        AND (?2::text='' OR EXISTS (SELECT FROM entity_weapon_builds b WHERE b.id=w.identity AND b.weapon=?2::text))
        AND EXISTS (SELECT FROM board_facts s WHERE (s.identity,s.ruler,s.mode,s.finished_at)=(w.identity,w.ruler,w.mode,w.measured_at)
          AND s.retired_at IS NULL OFFSET 0)
        ORDER BY w.measured_at DESC,w.identity DESC,w.ruler DESC,w.mode DESC LIMIT ?7::bigint
      ) hit ORDER BY hit.measured_at DESC,hit.identity DESC,hit.ruler DESC,hit.mode DESC LIMIT ?7::bigint)
      SELECT s.identity,s.ruler,s.mode,s.score,s.metric,s.finished_at,s.measured_by,b.weapon,b.record
      FROM page p JOIN state_board_measurement_selection s USING(identity,ruler,mode)
      JOIN entity_weapon_builds b ON b.id=p.identity ORDER BY p.measured_at DESC,p.identity DESC,p.ruler DESC,p.mode DESC`)
      .bind(owners, weapon, ...cursor, size + 1, role).all());
    next = rows.length > size ? rows[size - 1] : null;
    rows = (await namesForRows(env, rows.slice(0, size), "relation_measurement_witnesses", "score", mine)).map(row => ({ ...row, record: JSON.parse(row.record) }));
    next = next ? [next.finished_at, next.identity, next.ruler, next.mode] : null;
  } else {
    const cursor = before || ["9999", "~"];
    ({ results: rows } = await env.LIBRARY.prepare(`SELECT DISTINCT r.* FROM state_public_computation_summaries r JOIN relation_computation_witnesses w ON w.question=r.question
      WHERE r.kind='optimization' AND ${OWNED_WITNESS_SQL} AND r.expires_at>?2::text
      AND (?3::text='' OR r.weapon=?3::text) AND (r.completed_at,r.question)<(?4::text,?5::text)
      ORDER BY r.completed_at DESC,r.question DESC LIMIT ?6::bigint`).bind(owners, iso(Date.now()), weapon, ...cursor, size + 1).all());
    next = rows.length > size ? [rows[size - 1].completed_at, rows[size - 1].question] : null;
    rows = await namesForRows(env, rows.slice(0, size), "relation_computation_witnesses", "question", mine);
  }
  return reply({ ok: true, profile: { ...identity, ...contribution }, kind, keep_days: 14, candidates: rows, next });
}
