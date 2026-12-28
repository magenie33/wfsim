// MERIT (docs/BOARD.md §"Merit"): what an account's verified compute buys back
// from the community's compute. Minted from contribution points, never bought,
// never moved between accounts, never decaying; held under a cap that grows
// with the contribution rank, and minted at most a day's cap a UTC day.
//
//   GET  /api/account/merit  → { balance, rank, daily, cap, minted_today, auto_priority, ledger: [{ at, kind, amount, balance }] }
//   POST /api/account/merit  { auto_priority: bool } → the same
//   GET  /api/merit          → { minted, granted, spent, refunded, accounts } — sums only, never an account
import { contributorRank, standings } from "./contribution.js";
import { sessionAccount, sameSite, initiatorCode } from "./accounts.js";
import { dialsOf } from "./dials.js";
import { iso } from "./instant.js";

const json = (body, status = 200) => new Response(JSON.stringify(body), {
  status, headers: { "content-type": "application/json", "cache-control": "no-store" } });

/// AN ACCOUNT'S CAPS at `points`: the day's mint and the balance's, both linear
/// in the contribution rank (dials `merit_daily_base`, `merit_daily_per_rank`,
/// `merit_balance_days`).
export function meritCaps(points, d) {
  const { rank } = contributorRank(points);
  const daily = d.merit_daily_base + d.merit_daily_per_rank * rank;
  return { rank, daily, cap: daily * d.merit_balance_days };
}

/// THE MINT, every account at once (the worker's ten-minute cron): an account
/// first seen is granted all its points so far up to its balance cap; after
/// that, each pass adds the points earned since, within what the day's cap and
/// the balance cap leave. A point past either cap is still a contribution
/// point, and mints nothing later: `points_seen` moves past it.
export async function mintMerit(env, now = Date.now()) {
  if (!env.ACCOUNTS || !env.LIBRARY) return 0;
  const d = await dialsOf(env, now);
  if (!d.merit_on) return 0;
  const rows = (await standings(env)).filter((e) => e.points > 0)
    .map((e) => ({ a: e.id, p: e.points, ...meritCaps(e.points, d) })).map(({ a, p, daily, cap }) => ({ a, p, daily, cap }));
  if (!rows.length) return 0;
  const A = env.ACCOUNTS, at = iso(now), day = at.slice(0, 10), x = JSON.stringify(rows);
  const input = `x AS (SELECT * FROM jsonb_to_recordset((?1::text)::jsonb) AS x(a text, p bigint, daily bigint, cap bigint))`;
  const [granted, minted] = await A.batch([
    A.prepare(`WITH ${input},
        g AS (INSERT INTO state_account_priority_credit AS t (account, balance, points_seen, day, minted_today, since, granted_at)
                SELECT x.a, LEAST(x.p, x.cap), x.p, ?2::text, 0, ?3::text, ?3::text FROM x JOIN entity_accounts ac ON ac.id = x.a
              ON CONFLICT (account) DO UPDATE SET balance = excluded.balance, points_seen = excluded.points_seen, granted_at = excluded.granted_at
                WHERE t.granted_at IS NULL
              RETURNING account, balance)
      INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance) SELECT account, ?3::text, 'grant', balance, balance FROM g WHERE balance > 0
      RETURNING amount`).bind(x, day, at),
    A.prepare(`WITH ${input},
        m AS (UPDATE state_account_priority_credit m SET
                last_mint = merit_room(x.p, m.points_seen, x.daily, CASE WHEN m.day = ?2::text THEN m.minted_today ELSE 0 END, x.cap, m.balance),
                balance = m.balance + merit_room(x.p, m.points_seen, x.daily, CASE WHEN m.day = ?2::text THEN m.minted_today ELSE 0 END, x.cap, m.balance),
                minted_today = CASE WHEN m.day = ?2::text THEN m.minted_today ELSE 0 END
                  + merit_room(x.p, m.points_seen, x.daily, CASE WHEN m.day = ?2::text THEN m.minted_today ELSE 0 END, x.cap, m.balance),
                day = ?2::text, points_seen = x.p
              FROM x WHERE m.account = x.a AND m.granted_at IS NOT NULL AND x.p > m.points_seen RETURNING m.account, m.last_mint, m.balance)
      INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance) SELECT account, ?3::text, 'mint', last_mint, balance FROM m WHERE last_mint > 0
      RETURNING amount`).bind(x, day, at),
  ]);
  return granted.results.length + minted.results.length;
}

/// WHAT AN ACCOUNT SEES OF ITS OWN: its balance, rank, caps and last movements.
const LEDGER_SHOWN = 50;
async function mine(env, account, now = Date.now()) {
  const d = await dialsOf(env, now), today = iso(now).slice(0, 10);
  const [m, l] = await env.ACCOUNTS.batch([
    env.ACCOUNTS.prepare("SELECT balance, points_seen, day, minted_today, auto_priority FROM state_account_priority_credit WHERE account = ?").bind(account),
    env.ACCOUNTS.prepare("SELECT at, kind, amount, balance FROM record_priority_credit_entries WHERE account = ? AND amount > 0 ORDER BY id DESC LIMIT ?").bind(account, LEDGER_SHOWN),
  ]);
  const row = m.results[0] || null;
  const caps = meritCaps(row ? Number(row.points_seen) : 0, d);
  return { ok: true, on: !!d.merit_on, priority: !!d.merit_priority, balance: row ? Number(row.balance) : 0, ...caps,
    minted_today: row && row.day === today ? Number(row.minted_today) : 0, auto_priority: !!(row && Number(row.auto_priority)),
    ledger: l.results.map((r) => ({ at: r.at, kind: r.kind, amount: Number(r.amount), balance: Number(r.balance) })) };
}

/// THE PUBLIC LEDGER: sums by kind and how many accounts hold any, never a row.
export async function meritTotals(env) {
  if (!env.ACCOUNTS) return null;
  const { results } = await env.ACCOUNTS.prepare("SELECT kind, coalesce(sum(amount), 0) AS n FROM record_priority_credit_entries GROUP BY kind").all();
  const by = Object.fromEntries(results.map((r) => [r.kind, Number(r.n)]));
  const held = await env.ACCOUNTS.prepare("SELECT count(*) AS n, coalesce(sum(balance), 0) AS b FROM state_account_priority_credit WHERE balance > 0").first();
  return { ok: true, granted: by.grant || 0, minted: by.mint || 0, spent: by.spend || 0, refunded: by.refund || 0,
    held: Number(held.b), accounts: Number(held.n) };
}

export async function meritRoute(request, env, path) {
  if (!env.ACCOUNTS) return json({ ok: false, error: "not_configured" }, 503);
  if (path === "/api/merit") {
    if (request.method !== "GET") return json({ ok: false, error: "method" }, 405);
    return json(await meritTotals(env));
  }
  const account = await sessionAccount(env, request);
  if (!account) return json({ ok: false, error: "not_signed_in" }, 401);
  if (request.method === "POST") {
    if (!sameSite(request)) return json({ ok: false, error: "cross_site" }, 403);
    let b;
    try { b = await request.json(); } catch (_) { return json({ ok: false, error: "not_json" }, 400); }
    if (typeof b.auto_priority !== "boolean") return json({ ok: false, error: "auto_priority" }, 400);
    // WHOSE CODE IS WHOSE is kept while the switch is on, and only then (`merit_codes`).
    const code = await initiatorCode(env, "user", account);
    await env.ACCOUNTS.batch([
      env.ACCOUNTS.prepare(`INSERT INTO state_account_priority_credit (account, day, since, auto_priority) VALUES (?1, ?2, ?3, ?4)
          ON CONFLICT (account) DO UPDATE SET auto_priority = excluded.auto_priority`)
        .bind(account, iso(Date.now()).slice(0, 10), iso(Date.now()), b.auto_priority ? 1 : 0),
      b.auto_priority ? env.ACCOUNTS.prepare("INSERT INTO relation_account_priority_codes (code, account) VALUES (?, ?) ON CONFLICT (code) DO NOTHING").bind(code, account)
        : env.ACCOUNTS.prepare("DELETE FROM relation_account_priority_codes WHERE account = ?").bind(account),
    ]);
  } else if (request.method !== "GET") return json({ ok: false, error: "method" }, 405);
  return json(await mine(env, account));
}

// ---- Merit priority (docs/BOARD.md §"Merit priority") ---------------------------

/// THE ANSWERS A ROW'S PRICE IS READ FROM, back from the newest by id.
const PRICE_SCAN = 200_000;
/// WHAT A ROW COSTS: the median work of the recent paid answers on its ruler
/// and mode, in points, up to the next ten; dial `merit_price_default` where
/// none is recent.
export async function pricesOf(db, keys, d) {
  const { results } = await db.prepare(`WITH s AS (SELECT question, work FROM record_candidate_answers
        WHERE id > (SELECT coalesce(max(id), 0) FROM record_candidate_answers) - ?2::bigint AND official = 0 AND credited = 1)
      SELECT k.ruler, k.mode, percentile_cont(0.5) WITHIN GROUP (ORDER BY s.work) AS w
        FROM s JOIN state_compute_work q ON q.id = s.question AND q.verb = 'simulate'
        JOIN jsonb_to_recordset((?1::text)::jsonb) AS k(ruler text, mode text)
          ON (q.request::jsonb ->> 'ruler') = k.ruler AND (q.request::jsonb ->> 'mode') = k.mode
      GROUP BY k.ruler, k.mode`).bind(JSON.stringify(keys), PRICE_SCAN).all();
  const by = new Map(results.map((r) => [`${r.ruler}|${r.mode}`, Math.max(10, Math.ceil(Number(r.w) / 1e9 / 10) * 10)]));
  return (ruler, mode) => by.get(`${ruler}|${mode}`) || d.merit_price_default;
}

/// A SIGNED-IN PLAYER'S ARRIVALS, MOVED WITH THEIR MERIT where they asked for it:
/// an account with `auto_priority` pays each row's price into a hold and the
/// row is due `merit_priority_pct` sooner — up to `merit_rows_per_hour` an
/// account, while the holds are under `merit_share_pct` of the board's live
/// rows, and as far as its balance goes; the rest go as they would. Returns the
/// asks, the moved ones with their sooner deadline; one waited on is never held.
/// `kinds`: the board's producers as an SQL list.
export async function holdPriority(env, batch, asks, kinds, now = Date.now()) {
  const d = await dialsOf(env, now);
  if (!d.merit_priority || !env.ACCOUNTS || !batch.startsWith("arrivals-")) return asks;
  const coded = [...new Set(asks.map((a) => a.initiator).filter((c) => typeof c === "string" && c.startsWith("user:")))];
  if (!coded.length) return asks;
  const A = env.ACCOUNTS, L = env.LIBRARY, at = iso(now);
  const hourNow = at.slice(0, 13);
  const { results: payers } = await A.prepare(`SELECT c.code, c.account, m.balance, CASE WHEN m.prio_hour = ?2::text THEN m.prio_rows ELSE 0 END AS used
      FROM relation_account_priority_codes c JOIN state_account_priority_credit m ON m.account = c.account
      WHERE c.code IN (SELECT jsonb_array_elements_text((?1::text)::jsonb)) AND m.auto_priority = 1 AND m.balance > 0`).bind(JSON.stringify(coded), hourNow).all();
  if (!payers.length) return asks;
  const [held, live] = await L.batch([
    L.prepare("SELECT count(*) AS n FROM state_compute_priority_holds WHERE state = 'held'"),
    L.prepare(`SELECT count(*) AS n FROM relation_task_consumers WHERE state = 'live' AND producer IN ${kinds}`),
  ]);
  let room = Math.floor((Number(live.results[0].n) + asks.length) * d.merit_share_pct / 100) - Number(held.results[0].n);
  const price = await pricesOf(L, [...new Map(asks.filter((a) => coded.includes(a.initiator))
    .map((a) => [`${a.request.ruler}|${a.request.mode}`, { ruler: a.request.ruler, mode: a.request.mode }])).values()], d);
  const out = asks.slice();
  for (const p of payers) {
    let left = Number(p.balance), n = 0, total = 0;
    const mine = [];
    out.forEach((a, k) => {
      // A ROW SOMEONE WAITS ON goes first already: merit would buy nothing.
      if (a.waits || a.initiator !== p.code || room <= 0 || Number(p.used) + n >= d.merit_rows_per_hour) return;
      const cost = price(a.request.ruler, a.request.mode);
      if (cost > left) return;
      left -= cost; total += cost; n++; room--;
      const sooner = Math.round(a.due_in_ms * (1 - d.merit_priority_pct / 100));
      mine.push({ k, hold: { producer: a.producer, ref: a.ref, code: p.code, price: cost,
        natural_due: iso(now + a.due_in_ms), boosted_due: iso(now + sooner), at }, sooner });
    });
    if (!n) continue;
    const paid = await A.prepare(`WITH m AS (UPDATE state_account_priority_credit SET balance = balance - ?2::bigint,
            prio_rows = CASE WHEN prio_hour = ?5::text THEN prio_rows ELSE 0 END + ?6::bigint, prio_hour = ?5::text
          WHERE account = ?1::text AND balance >= ?2::bigint RETURNING balance)
        INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance, note) SELECT ?1::text, ?3::text, 'spend', ?2::bigint, balance, ?4::text FROM m
        RETURNING balance`).bind(p.account, total, at, `${n} rows`, hourNow, n).all();
    if (!paid.results.length) continue;
    try {
      await L.prepare(`INSERT INTO state_compute_priority_holds (producer, ref, code, price, natural_due, boosted_due, at)
          SELECT producer, ref, code, price, natural_due, boosted_due, at FROM jsonb_to_recordset((?::text)::jsonb)
            AS x(producer text, ref text, code text, price bigint, natural_due text, boosted_due text, at text)`)
        .bind(JSON.stringify(mine.map((m) => m.hold))).run();
    } catch (e) {
      // NOT HELD, NOT PAID: the balance goes back and the rows go as they would.
      await A.prepare(`WITH r AS (INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance, note)
            SELECT ?1::text, ?2::text, 'refund', ?3::bigint, balance + ?3::bigint, ?4::text FROM state_account_priority_credit WHERE account = ?1::text
            ON CONFLICT (note) WHERE kind = 'refund' DO NOTHING RETURNING 1)
          UPDATE state_account_priority_credit SET balance = balance + ?3::bigint WHERE account = ?1::text AND EXISTS (SELECT 1 FROM r)`)
        .bind(p.account, at, total, `ask:${at}:${p.code}`).run();
      continue;
    }
    for (const m of mine) out[m.k] = { ...out[m.k], due_in_ms: m.sooner };
  }
  return out;
}

/// EVERY HOLD SETTLED once its row is taken or gone (the ten-minute cron): CHARGED
/// where, when a computer first took it, an open row of its producer nobody paid
/// for was due between its new deadline and its old one — it went ahead of
/// someone — and REFUNDED where it went ahead of nobody, where its ask was
/// withdrawn, or past `merit_hold_max_ms`. A refund is one ledger row a hold.
const SETTLE_HOLDS = 500;
export async function settleMerit(env, now = Date.now()) {
  if (!env.ACCOUNTS || !env.LIBRARY) return 0;
  const d = await dialsOf(env, now), L = env.LIBRARY, at = iso(now);
  const { results } = await L.prepare(`SELECT h.id, h.code, h.price, h.at,
        (d.state IS NULL OR d.state = 'withdrawn' OR q.state = 'withdrawn' OR h.at < ?1::text) AS gone,
        (q.leased_at IS NOT NULL OR q.state <> 'open') AS taken,
        EXISTS (SELECT 1 FROM state_compute_work o WHERE o.state = 'open' AND o.producer = q.producer AND o.waits = 0
                  AND o.due_at > h.boosted_due AND o.due_at < h.natural_due AND o.opened_at <= h.at AND o.id <> q.id
                  AND NOT EXISTS (SELECT 1 FROM relation_task_consumers od JOIN state_compute_priority_holds oh ON oh.producer = od.producer AND oh.ref = od.ref
                                  WHERE od.question = o.id AND oh.state <> 'refunded')) AS jumped
      FROM state_compute_priority_holds h LEFT JOIN relation_task_consumers d ON d.producer = h.producer AND d.ref = h.ref LEFT JOIN state_compute_work q ON q.id = d.question
      WHERE h.state = 'held' ORDER BY h.id LIMIT ?2::bigint`).bind(iso(now - d.merit_hold_max_ms), SETTLE_HOLDS).all();
  const charge = results.filter((r) => !r.gone && r.taken && r.jumped).map((r) => r.id);
  const refund = results.filter((r) => r.gone || (r.taken && !r.jumped));
  if (charge.length) {
    await L.prepare("UPDATE state_compute_priority_holds SET state = 'charged', code = '' WHERE id IN (SELECT value::bigint FROM jsonb_array_elements_text((?::text)::jsonb)) AND state = 'held'")
      .bind(JSON.stringify(charge.map(String))).run();
  }
  if (refund.length) {
    // THE LEDGER FIRST, keyed by the hold: a pass dying between the two writes refunds nothing twice.
    await env.ACCOUNTS.prepare(`WITH x AS (SELECT * FROM jsonb_to_recordset((?1::text)::jsonb) AS x(id bigint, code text, price bigint)),
        r AS (INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance, note)
              SELECT c.account, ?2::text, 'refund', x.price, m.balance + x.price, 'hold:' || x.id FROM x
                JOIN relation_account_priority_codes c ON c.code = x.code JOIN state_account_priority_credit m ON m.account = c.account
              ON CONFLICT (note) WHERE kind = 'refund' DO NOTHING RETURNING account, amount),
        s AS (SELECT account, sum(amount) AS amount FROM r GROUP BY account)
      UPDATE state_account_priority_credit m SET balance = m.balance + s.amount FROM s WHERE m.account = s.account`)
      .bind(JSON.stringify(refund.map((r) => ({ id: Number(r.id), code: r.code, price: Number(r.price) }))), at).run();
    await L.prepare("UPDATE state_compute_priority_holds SET state = 'refunded', code = '' WHERE id IN (SELECT value::bigint FROM jsonb_array_elements_text((?::text)::jsonb)) AND state = 'held'")
      .bind(JSON.stringify(refund.map((r) => String(r.id)))).run();
  }
  const tasks = await settleMeritTasks(env, now);
  return charge.length + refund.length + tasks.charged + tasks.refunded;
}


export async function returnCampaignMerit(env, id, amount, at, note) {
  // A zero-value receipt guards a return to escrow across retries of library settlement.
  const A = env.ACCOUNTS;
  const [locked] = await A.batch([
    A.prepare("SELECT campaign_id, state FROM record_campaign_merit_pledges WHERE id = ? FOR UPDATE").bind(id),
    A.prepare(`WITH pledge AS (
      SELECT id, account, state FROM record_campaign_merit_pledges WHERE id = ?1::bigint
        AND NOT EXISTS (SELECT 1 FROM record_priority_credit_entries e
          WHERE e.account = record_campaign_merit_pledges.account AND e.kind = 'escrow' AND e.note = ?4::text)
    ), receipt AS (
      INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance, note)
      SELECT account, ?2::text, CASE WHEN credit = 0 THEN 'escrow' ELSE 'refund' END, credit, balance + credit, ?4::text
      FROM (SELECT account, CASE WHEN state = 'active' THEN 0 ELSE ?3::bigint END AS credit FROM pledge) p
      JOIN state_account_priority_credit USING(account)
      ON CONFLICT (note) WHERE kind = 'refund' DO NOTHING RETURNING account, amount
    ), restored AS (
      UPDATE record_campaign_merit_pledges p SET spent = greatest(0, p.spent - ?3::bigint),
        refunded = p.refunded + r.amount FROM receipt r WHERE p.id = ?1::bigint
    )
    UPDATE state_account_priority_credit b SET balance = b.balance + r.amount
      FROM receipt r WHERE b.account = r.account AND r.amount > 0`)
      .bind(id, at, amount, note),
  ]);
  const pledge = locked.results[0];
  if (!pledge || pledge.state === "active") return;
  // Closed campaigns no longer receive periodic progress updates.
  const totals = await env.ACCOUNTS.prepare(`SELECT sum(amount - refunded) AS escrow, sum(spent) AS spent
    FROM record_campaign_merit_pledges WHERE campaign_id = ?`).bind(pledge.campaign_id).first();
  await env.LIBRARY.prepare(`UPDATE entity_compute_campaigns SET merit_escrowed = ?, merit_spent = ?
    WHERE id = ? AND state <> 'active'`).bind(totals.escrow || 0, totals.spent || 0, pledge.campaign_id).run();
}

/// A personal reservation references its spend entry so opting out can remove
/// the priority code without losing the route for a pending refund.
async function refundTask(env, row, amount, at, failed = false) {
  const A = env.ACCOUNTS;
  const note = failed ? 'merit_insert:' + row.source_ref : 'merit_task:' + row.id;
  if (row.source_kind === "campaign" && /^pledge:\d+$/.test(row.source_ref)) {
    await returnCampaignMerit(env, row.source_ref.slice(7), amount, at, note);
    return;
  }
  await A.prepare(`WITH payer AS (
      SELECT account FROM record_priority_credit_entries WHERE id = ?1::bigint AND kind = 'spend'
      UNION ALL SELECT account FROM relation_account_priority_codes WHERE ?1::bigint IS NULL AND code = ?2::text
    ), r AS (
      INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance, note)
        SELECT account, ?3::text, 'refund', ?4::bigint, balance + ?4::bigint, ?5::text
        FROM state_account_priority_credit JOIN payer USING(account)
        ON CONFLICT (note) WHERE kind = 'refund' DO NOTHING RETURNING account
    )
    UPDATE state_account_priority_credit m SET balance = balance + ?4::bigint,
      prio_rows = CASE WHEN prio_hour = ?6::text THEN greatest(0, prio_rows - 1) ELSE prio_rows END
      FROM r WHERE m.account = r.account`)
    .bind(row.source_kind === "personal" && /^spend:\d+$/.test(row.source_ref) ? row.source_ref.slice(6) : null,
      row.payer_code, at, amount, note, failed ? at.slice(0, 13) : null).run();
}

export async function stagePersonalMerit(env, now = Date.now()) {
  const A = env.ACCOUNTS, L = env.LIBRARY;
  const disabled = { staged: 0, skipped: 0, mode: "disabled" };
  if (!A || !L) return disabled;
  const d = await dialsOf(env, now);
  if (!d.merit_priority) return disabled;
  const at = iso(now), hour = at.slice(0, 13);
  const { results: payers } = await A.prepare(`SELECT c.code, m.balance,
      ?2::bigint - CASE WHEN m.prio_hour = ?1::text THEN m.prio_rows ELSE 0 END AS remaining
    FROM relation_account_priority_codes c JOIN state_account_priority_credit m USING(account) WHERE m.auto_priority = 1 AND m.balance > 0
      AND (m.prio_hour IS DISTINCT FROM ?1::text OR m.prio_rows < ?2::bigint)`).bind(hour, d.merit_rows_per_hour).all();
  const result = { staged: 0, skipped: 0, mode: "personal" };
  if (!payers.length) return result;
  const { results: rows } = await L.prepare(`SELECT q.id, q.task_id, q.initiator, k.ruler, k.mode
    FROM state_compute_work q
    LEFT JOIN LATERAL (SELECT payload::jsonb AS data FROM relation_task_consumers
      WHERE question = q.id AND state = 'live' ORDER BY (initiator = q.initiator) DESC NULLS LAST, asked_at LIMIT 1) c ON true
    CROSS JOIN LATERAL (SELECT coalesce(c.data->>'identity', q.request::jsonb->>'identity', split_part(q.id,'|',1)) AS identity,
      coalesce(q.request::jsonb->>'ruler', c.data->>'ruler', '') AS ruler,
      coalesce(q.request::jsonb->>'mode', c.data->>'mode', '') AS mode) k
    WHERE q.state = 'open' AND q.waits = 0 AND q.zone >= 20 AND q.initiator LIKE 'user:%'
      AND q.initiator IN (SELECT jsonb_array_elements_text((?1::text)::jsonb))
      AND NOT EXISTS (SELECT FROM state_merit_priority_tasks m WHERE (m.computation,m.task_id) = (q.id,q.task_id))
      AND NOT EXISTS (SELECT FROM state_board_measurement_selection s
        WHERE (s.identity,s.ruler,s.mode) = (k.identity,k.ruler,k.mode) AND s.score IS NOT NULL)
    ORDER BY q.task_id LIMIT 500`).bind(JSON.stringify(payers.map(p => p.code))).all();
  if (!rows.length) return result;
  const available = new Map(payers.map(p => [p.code, p]));
  const keys = new Map(rows.map(({ ruler, mode }) => [ruler + "|" + mode, { ruler, mode }]));
  const price = await pricesOf(L, [...keys.values()], d);
  for (const q of rows) {
    const cost = price(q.ruler, q.mode), payer = available.get(q.initiator);
    if (payer.balance < cost || payer.remaining <= 0) { result.skipped++; continue; }
    const paid = await A.prepare(`WITH debit AS (
        UPDATE state_account_priority_credit m SET balance = balance - ?2::bigint, prio_hour = ?3::text,
          prio_rows = CASE WHEN prio_hour = ?3::text THEN prio_rows ELSE 0 END + 1
        FROM relation_account_priority_codes c WHERE c.account = m.account AND c.code = ?1::text
          AND auto_priority = 1 AND balance >= ?2::bigint AND (prio_hour IS DISTINCT FROM ?3::text OR prio_rows < ?4::bigint)
        RETURNING m.account, m.balance)
      INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance, note)
        SELECT account, ?5::text, 'spend', ?2::bigint, balance, 'personal priority' FROM debit RETURNING id`)
      .bind(q.initiator, cost, hour, d.merit_rows_per_hour, at).first();
    if (!paid) { result.skipped++; continue; }
    const ref = "spend:" + paid.id;
    const reservation = { source_kind: "personal", source_ref: ref, payer_code: q.initiator };
    let inserted;
    try {
      inserted = await L.prepare(`INSERT INTO state_merit_priority_tasks
          (computation, task_id, source_kind, source_ref, payer_code, ruler, mode, reserved_merit, created_at)
        SELECT id, task_id, 'personal', ?3::text, initiator, ?5::text, ?6::text, ?7::bigint, ?8::text
          FROM state_compute_work WHERE id = ?1::text AND task_id = ?2::bigint AND initiator = ?4::text
            AND state = 'open' AND waits = 0 AND zone >= 20
        ON CONFLICT (computation, task_id) DO NOTHING RETURNING id`)
        .bind(q.id, q.task_id, ref, q.initiator, q.ruler, q.mode, cost, at).first();
    } catch (error) {
      await refundTask(env, reservation, cost, at, true);
      throw error;
    }
    if (inserted) {
      payer.balance -= cost;
      payer.remaining--;
      result.staged++;
    } else {
      await refundTask(env, reservation, cost, at, true);
      result.skipped++;
    }
  }
  return result;
}

export async function promoteMeritTasks(env, now = Date.now()) {
  const L = env.LIBRARY, paused = { promoted: 0, open: 0, mode: "paused" };
  if (!L) return paused;
  const d = await dialsOf(env, now);
  if (!d.merit_priority || d.merit_share_pct <= 0) return paused;
  const at = iso(now);
  let budget = d.merit_max_open_rows;
  if (d.merit_share_pct < 100) {
    const fleet = await L.prepare(`SELECT count(DISTINCT task_id) AS n FROM record_candidate_answers
      WHERE at >= ?1::text AND at <= ?2::text AND credited = 1 AND void = 0 AND official = 0`)
      .bind(iso(now - 600_000), at).first();
    budget = Math.min(budget, Math.max(d.merit_min_open_rows, Math.floor(Number(fleet.n) * d.merit_share_pct / 100)));
  }

  // Serialize budget allocation. Restatement reads the consumer updates in
  // the next statement and dispatch_phase_schedule projects the new positions.
  const [, moved] = await L.batch([
    L.prepare("SELECT pg_advisory_xact_lock(hashtext('merit_priority'))"),
    L.prepare(`WITH current_open AS MATERIALIZED (
        SELECT count(*) AS n FROM state_merit_priority_tasks m
          JOIN state_compute_scheduling q ON (q.id,q.task_id) = (m.computation,m.task_id)
          WHERE m.state = 'promoted' AND q.state = 'open'
      ), picked AS MATERIALIZED (
        SELECT m.id, m.computation, z.target, nextval('compute_queue_position') AS pos
          FROM state_merit_priority_tasks m JOIN state_compute_scheduling q ON (q.id,q.task_id) = (m.computation,m.task_id)
          CROSS JOIN LATERAL (SELECT CASE WHEN m.source_kind = 'personal' THEN ?1::bigint ELSE ?2::bigint END AS target) z
          WHERE m.state = 'staged' AND m.actual_merit IS NULL AND m.created_at >= ?3::text AND q.state = 'open' AND q.waits = 0
            AND coalesce(q.zone,factory_default_zone(q.producer)) > z.target
            AND compute_order_cancelled(q.id,q.task_id,coalesce(q.zone,factory_default_zone(q.producer)),
              coalesce(q.zone_position,q.task_id),q.state) IS NULL
            AND EXISTS (SELECT FROM relation_task_consumers WHERE question = q.id AND state = 'live')
          ORDER BY (m.source_kind = 'personal') DESC, m.id
          LIMIT (SELECT greatest(0, ?4::bigint - n) FROM current_open) FOR UPDATE OF m,q
      ), changed AS (
        UPDATE relation_task_consumers c SET zone = least(coalesce(c.zone,99), p.target), zone_position = p.pos
          FROM picked p WHERE c.question = p.computation AND c.state = 'live' RETURNING p.id
      ), promoted AS (
        UPDATE state_merit_priority_tasks SET state = 'promoted', promoted_at = ?5::text
          WHERE id IN (SELECT id FROM changed) RETURNING id
      )
      SELECT n, (SELECT count(*) FROM promoted) AS promoted FROM current_open`)
      .bind(d.merit_personal_zone, d.merit_campaign_zone, iso(now - d.merit_hold_max_ms), budget, at),
    L.prepare(`SELECT factory_restate(computation) FROM state_merit_priority_tasks
      WHERE state = 'promoted' AND promoted_at = ?1::text ORDER BY id`).bind(at),
  ]);
  const { n, promoted } = moved.results[0];
  return { promoted: Number(promoted), open: Number(n) + Number(promoted), mode: "active" };
}

export async function settleMeritTasks(env, now = Date.now()) {
  const A = env.ACCOUNTS, L = env.LIBRARY, totals = { charged: 0, refunded: 0 };
  if (!A || !L) return totals;
  const d = await dialsOf(env, now), at = iso(now);
  // Freeze the amount before crediting the other database. A retry across
  // the expiry boundary must apply the same refund as the first attempt.
  const { results } = await L.prepare(`WITH due AS (
      SELECT m.id, m.reserved_merit, a.work,
        (m.source_kind = 'campaign' AND EXISTS (SELECT 1 FROM state_campaign_preferred_leases l
          WHERE l.question = m.computation AND l.task_id = m.task_id)) AS via_campaign_pref,
        (q.id IS NULL OR q.state IN ('withdrawn','cancelled','canceled') OR m.created_at < ?1::text OR m.state = 'staged') AS refund
      FROM state_merit_priority_tasks m
      LEFT JOIN state_compute_work q ON (q.id,q.task_id) = (m.computation,m.task_id)
      LEFT JOIN LATERAL (
        SELECT work FROM record_candidate_answers
          WHERE question = m.computation AND task_id = m.task_id AND void = 0
            AND (credited = 1 OR (canon = q.canon AND engine = q.fact_engine))
          ORDER BY id LIMIT 1
      ) a ON true
      WHERE m.state IN ('staged','promoted') AND (m.actual_merit IS NOT NULL OR m.created_at < ?1::text
        OR q.state IS DISTINCT FROM 'open' OR a.work IS NOT NULL)
      ORDER BY m.created_at, m.id LIMIT 500 FOR UPDATE OF m
    )
    UPDATE state_merit_priority_tasks m SET actual_merit = coalesce(m.actual_merit,
      CASE WHEN due.refund OR due.via_campaign_pref THEN 0 WHEN due.work IS NULL THEN due.reserved_merit
        ELSE least(due.reserved_merit, greatest(10, ceil(due.work / 10000000000.0) * 10))::bigint END)
      FROM due WHERE m.id = due.id RETURNING m.*`).bind(iso(now - d.merit_hold_max_ms)).all();
  for (const row of results) {
    const delta = Number(row.reserved_merit) - Number(row.actual_merit);
    if (delta > 0) await refundTask(env, row, delta, at);
    const state = Number(row.actual_merit) ? "charged" : "refunded";
    const done = await L.prepare(`UPDATE state_merit_priority_tasks SET state = ?2::text, settled_at = ?3::text, payer_code = ''
      WHERE id = ?1::bigint AND state IN ('staged','promoted') RETURNING id`).bind(row.id, state, at).first();
    if (done) totals[state]++;
  }
  return totals;
}
