// SPDX-License-Identifier: AGPL-3.0-or-later
// THE POPULARITY RANKING — docs/ANALYTICS.md §"Shown publicly". Weapons rank by
// finished simulations or searches (`tested`), Warframes and Companions rank by
// builder usage (`builder.warframe`, `builder.companion`), and Operator Focus
// schools rank by deduplicated builder configuration plus finished simulation
// or search usage (`operator.used`), each summed over the last 30 finished UTC
// days. Totals the cron already keeps; nothing new is collected, and no visitor
// is in it.

const DAYS = 30;
const EVENTS = ["tested"];
const ALL_EVENTS = ["tested", "builder.warframe", "builder.companion", "operator.used"];

const reply = (body, status, maxAge) => new Response(JSON.stringify(body), {
  status, headers: { "content-type": "application/json; charset=utf-8",
    "cache-control": maxAge ? `public, max-age=${maxAge}` : "no-store" } });

export async function popularity(request, env, ctx) {
  if (request.method !== "GET") return reply({ ok: false, error: "GET only" }, 405);
  if (!env.LIBRARY) return reply({ ok: false, error: "not offered here" }, 501);
  // ONE ANSWER AN HOUR at each edge: the totals move once a day.
  const key = new Request(new URL("/api/popularity", request.url).toString());
  const hit = await caches.default.match(key);
  if (hit) return hit;
  // THE WINDOW ENDS AT THE NEWEST FINISHED DAY, not today: a day is written
  // after midnight UTC, so "today" would always be an empty day in the sum.
  const last = (await env.LIBRARY.prepare("SELECT MAX(day) AS d FROM record_daily_usage_summaries WHERE event = 'visitors' AND subject = 'all'").first() || {}).d;
  const after = last ? new Date(Date.parse(`${last}T00:00:00Z`) - DAYS * 86_400_000).toISOString().slice(0, 10) : null;
  const { results } = after ? await env.LIBRARY.prepare(
    `SELECT event, subject, SUM(visitors) AS n, MIN(day) AS first FROM record_daily_usage_summaries
     WHERE event IN (${ALL_EVENTS.map(() => "?").join(",")}) AND subject != '' AND day > ? GROUP BY event, subject`).bind(...ALL_EVENTS, after).all() : { results: [] };
  const mapOf = (ev) => Object.fromEntries(results.filter((r) => r.event === ev && r.n > 0).map((r) => [r.subject, r.n]));
  const scores = mapOf("tested");
  const warframes = mapOf("builder.warframe");
  const companions = mapOf("builder.companion");
  const operators = mapOf("operator.used");
  const testedDays = results.filter((r) => r.event === "tested" && r.n > 0).map((r) => r.first).sort();
  const anyDays = results.filter((r) => r.n > 0).map((r) => r.first).sort();
  const res = reply({ ok: true, window_days: DAYS, from: testedDays[0] || anyDays[0] || null,
    to: anyDays.length ? last : null, events: EVENTS, scores, warframes, companions, operators }, 200, 3600);
  ctx.waitUntil(caches.default.put(key, res.clone()));
  return res;
}
