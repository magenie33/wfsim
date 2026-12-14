// SPDX-License-Identifier: AGPL-3.0-or-later
// The session supplies the holder. Neither a profile URL nor a request id authorizes a read.
import { hmac, json, no } from "./accounts.js";

export async function explorationKey(env, account) {
  if (!env.AUTH_SECRET || !account) throw Error("Missing private exploration identity");
  return "explore:" + await hmac(env.AUTH_SECRET + ":private-exploration", account);
}

// Server-only tag, alongside the existing dispatch capabilities. An unlinked
// device is its own owner, even if its browser is signed in.
export async function explorationDispatch(env, who, device) {
  return env.AUTH_SECRET && who.owner && who.owner !== device ? [await explorationKey(env, who.owner)] : [];
}

export async function rememberExploration(env, account, entry, item) {
  if (!account || !env.AUTH_SECRET || typeof entry?.profile !== "string") return null;
  const owner = await env.ACCOUNTS.prepare("SELECT profile_id FROM entity_accounts WHERE id=? AND delete_after IS NULL").bind(account).first();
  if (!owner?.profile_id || owner.profile_id !== entry.profile) return null;
  return env.LIBRARY.prepare(`INSERT INTO record_private_explorations
      (request_id,holder,submitted_at,weapon,ruler,mode,prefer,build)
      VALUES(?,?,?,?,?,?,?::boolean,(?::text)::jsonb)`)
    .bind(item.id, await explorationKey(env, account), new Date().toISOString(), item.rec.weapon,
      item.ruler, item.rec.mode || "base", !!item.ruler && entry.prefer === true, JSON.stringify(item.rec));
}

const columns = `request_id,submitted_at,weapon,ruler,mode,prefer,build,phase,first_entry,score,metric,
  measured_at,measured_by,best_place,ranked_score,ranked_at,ranked_engine,previous_best,record_score,record_at`;
export async function explorationHistory(env, account, body) {
  if (!env.LIBRARY) return no("unavailable",503);
  const holder = await explorationKey(env, account);
  if (body?.remove || body?.stop) {
    const id = body.remove || body.stop;
    if (!/^[a-f0-9-]{36}$/.test(id)) return no("bad_request");
    const action = body.remove ? "DELETE FROM record_private_explorations" : "UPDATE record_private_explorations SET prefer=false";
    await env.LIBRARY.prepare(action+" WHERE holder=? AND request_id=?").bind(holder,id).run();
    return json({ok:true});
  }
  const cursor = body?.before;
  if (cursor != null && (!Array.isArray(cursor) || cursor.length!==2 || !/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z$/.test(cursor[0])
      || !/^[a-f0-9-]{36}$/.test(cursor[1]))) return no("bad_cursor");
  const {results} = await env.LIBRARY.prepare(`SELECT ${columns} FROM record_private_explorations
    WHERE holder=? AND (submitted_at,request_id)<(?::text,?::text) ORDER BY submitted_at DESC,request_id DESC LIMIT 21`)
    .bind(holder,...(cursor || ["9999","~"])).all();
  const last = results[19];
  return json({ok:true, rows:results.slice(0,20), next:results.length>20 ? [last.submitted_at,last.request_id] : null});
}
export async function explorationExport(env, account) {
  if (!env.LIBRARY) return {};
  const {results} = await env.LIBRARY.prepare(`SELECT ${columns} FROM record_private_explorations
    WHERE holder=? ORDER BY submitted_at DESC,request_id DESC`).bind(await explorationKey(env,account)).all();
  return {explorations:results};
}

// Bound each invocation independently of board size or the number of accounts.
export async function advanceExplorations(env) {
  if (!env.LIBRARY) return;
  for (let page=0; page<32; page++) {
    const row = await env.LIBRARY.prepare("SELECT exploration_advance() AS advanced").first();
    if (!row?.advanced) return;
  }
}
