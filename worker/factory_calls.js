// SPDX-License-Identifier: AGPL-3.0-or-later
// WHAT EACH FACTORY CALL COST — docs/ANALYTICS.md §"Factory calls". One point a
// call to `FACTORY_CALLS`: its path and protocol, the database calls, statements
// and time it took, and its wall time, so worker calls per device-hour and
// round trips per call are measured, never guessed. A device appears only as a
// salted hash of its id, which is its secret.

/// The databases' cost so far, summed over a request's handles (worker/db.js).
export const costOf = (env) => ["LIBRARY", "ACCOUNTS"].reduce((t, k) => {
  const c = env[k] && env[k].cost;
  return c ? { calls: t.calls + c.calls, statements: t.statements + c.statements, db_ms: t.db_ms + c.db_ms } : t;
}, { calls: 0, statements: 0, db_ms: 0 });

async function deviceHash(env, id) {
  if (!id) return "";
  const bytes = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(`${env.AUTH_SECRET || "wfsim"}|device|${id}`));
  return [...new Uint8Array(bytes).slice(0, 8)].map((x) => x.toString(16).padStart(2, "0")).join("");
}

/// ANSWER A FACTORY CALL and note what it cost. `handle` answers it; the body is
/// read again here only for who asked and with which protocol. Never throws: a
/// point that cannot be written costs the caller nothing.
export async function noteFactoryCall(request, env, path, handle) {
  const t0 = Date.now(), before = costOf(env);
  const peek = env.FACTORY_CALLS ? request.clone() : null;
  const isSync = path === "/api/board/sync";
  let outcome = "", granted = 0, first = 0, verification = 0;
  let acknowledged;
  const onReply = (body) => {
    acknowledged = body.taken;
    granted = body.pack?.tasks?.length || (body.work ? 1 : 0);
    for (const task of body.pack?.tasks || (body.work ? [body.work] : [])) {
      if (task.dispatch_phase === "verification") verification++;
      if (task.dispatch_phase === "first") first++;
    }
    outcome = body.wait_reason || (granted ? "grant" : ["spare_deferred", "paused", "busy", "early", "stale", "banned", "empty"]
      .find(key => body[key]) || "ack");
  };
  const response = await handle(peek && isSync ? onReply : undefined);
  if (!peek) return response;
  try {
    let b = {};
    try { b = JSON.parse(await peek.text()) || {}; } catch { /* not json */ }
    const after = costOf(env);
    const kind = b.want_ms === 0 ? "maintenance" :
      Array.isArray(b.held) && b.held.some(h => Array.isArray(h?.rows) && h.rows.length) ? "refill" : "foreground";
    // One aggregate per slot limit, so a mixed outbox retains each sample's policy.
    const gaps = [0, 0, 0, 0, 0, 0];
    const sampledGap = [0, 0, 0];
    if (acknowledged?.length && Array.isArray(b.results)) {
      const ids = new Set(acknowledged);
      for (const row of b.results) {
        const ms = row?.pack_gap_ms, slots = row?.pack_slots;
        if (!Number.isSafeInteger(slots) || slots < 1 || slots > 3 ||
            !Number.isSafeInteger(ms) || ms < 0 || ms > 86_400_000 || !ids.delete(row.question)) continue;
        const count = ++gaps[(slots - 1) * 2];
        gaps[(slots - 1) * 2 + 1] += ms;
        if (count === 1 || Math.random() < 1 / count) sampledGap[slots - 1] = ms;
      }
    }
    env.FACTORY_CALLS.writeDataPoint({
      indexes: [await deviceHash(env, typeof b.verifier === "string" ? b.verifier : "")],
      blobs: [path, Number.isInteger(b.protocol) ? String(b.protocol) : "", String(response.status), ...(isSync ? [kind, outcome] : [])],
      doubles: [1, after.calls - before.calls, after.statements - before.statements, after.db_ms - before.db_ms, Date.now() - t0, ...(isSync ? [granted, first, verification, ...gaps, ...sampledGap] : [])],
    });
  } catch { /* unmeasured */ }
  return response;
}
