import { initiatorCode, json, no, sameSite, sessionAccount } from "./accounts.js";
import { factoryAuthed } from "./factory.js";
import { dialsOf } from "./dials.js";
import { iso } from "./instant.js";
import { pricesOf, returnCampaignMerit } from "./merit.js";

const DAY = 86_400_000;
const root = "/api/campaigns";

export async function campaignDispatch(env, who, device, d, now, { roll = Math.random } = {}) {
  const empty = { tokens: [], campaignId: null };
  if (!env.ACCOUNTS || !env.LIBRARY || !d.campaigns_on || !who?.owner || who.owner === device) return empty;
  const join = await env.ACCOUNTS.prepare("SELECT campaign_id FROM relation_account_campaign_joins WHERE account = ?")
    .bind(who.owner).first();
  if (!join) return empty;
  const campaignId = join.campaign_id;
  const campaign = await env.LIBRARY.prepare(`SELECT
    EXISTS (SELECT 1 FROM state_compute_scheduling WHERE state = 'open' AND zone BETWEEN 1 AND 9)
    OR EXISTS (SELECT 1 FROM entity_board_orders WHERE state IN ('active','admitting') AND zone BETWEEN 0 AND 9) AS busy
    FROM entity_compute_campaigns WHERE id = ?1 AND state = 'active' AND (open_tasks > 0 OR
      EXISTS (SELECT 1 FROM state_campaign_open_tasks WHERE campaign_id = ?1))`).bind(campaignId).first();
  if (!campaign) return empty;
  const share = campaign.busy ? d.campaign_pref_floor_pct : d.campaign_pref_share_pct;
  if (share <= 0 || roll() * 100 >= share) return empty;
  return { tokens: ["campaign:" + campaignId, ...(d.campaign_yield_to_zone00 ? ["campaign_yield0"] : [])], campaignId };
}

export async function recordCampaignPreferredLease(env, campaignId, lease, tasks, at) {
  if (!campaignId || !lease || !tasks?.length) return 0;
  const rows = tasks.map(t => ({ question: t.question ?? t.id ?? t, task_id: t.task_id }));
  const result = await env.LIBRARY.prepare(`INSERT INTO state_campaign_preferred_leases
      (question, task_id, lease, campaign_id, leased_at)
    SELECT o.question, o.task_id, ?2, o.campaign_id, ?3 FROM state_campaign_open_tasks o
    JOIN jsonb_to_recordset((?4::text)::jsonb) AS t(question text, task_id bigint)
      ON t.question = o.question AND (t.task_id IS NULL OR t.task_id = o.task_id)
    WHERE o.campaign_id = ?1 ON CONFLICT DO NOTHING`).bind(campaignId, lease, at, JSON.stringify(rows)).run();
  return result.meta.changes;
}

const matchingWork = `FROM state_compute_work q WHERE q.state = 'open' AND q.waits = 0
  AND coalesce(q.request::jsonb #>> '{record,weapon}', q.request::jsonb ->> 'weapon') = ?1::text
  AND coalesce(q.request::jsonb ->> 'ruler', '') = ?2::text`;

async function refreshSupport(env, id) {
  if (!env.ACCOUNTS) return;
  const s = await env.ACCOUNTS.prepare(`SELECT
    (SELECT count(*) FROM relation_account_campaign_joins WHERE campaign_id = ?1) AS participants,
    (SELECT count(*) FROM record_campaign_wishes WHERE campaign_id = ?1) AS wishes,
    coalesce(sum(amount - refunded), 0) AS escrow, coalesce(sum(spent), 0) AS spent
    FROM record_campaign_merit_pledges WHERE campaign_id = ?1`).bind(id).first();
  await env.LIBRARY.prepare(`UPDATE entity_compute_campaigns SET participant_count = ?, wish_count = ?,
    merit_escrowed = ?, merit_spent = ? WHERE id = ?`).bind(s.participants, s.wishes, s.escrow, s.spent, id).run();
}

async function syncOne(env, c, now, d) {
  const L = env.LIBRARY;
  await refreshSupport(env, c.id);
  const open = c.order_id ? `SELECT q.id AS question, q.task_id, min(i.ordinal) AS position
    FROM relation_board_order_items i JOIN state_compute_scheduling q ON q.id = i.computation
    WHERE i.order_id = ?1 AND i.state = 'queued' AND q.state = 'open' GROUP BY q.id, q.task_id`
    : `SELECT q.id AS question, q.task_id, q.zone_position AS position ${matchingWork}`;
  const counts = c.order_id ? `SELECT count(*) AS total, count(*) FILTER (WHERE state = 'settled') AS settled,
      count(*) FILTER (WHERE state = 'pending') AS pending,
      EXISTS (SELECT 1 FROM entity_board_orders WHERE id = ?1 AND state = 'completed') AS finished
    FROM relation_board_order_items WHERE order_id = ?1`
    : `SELECT 0 AS total, c.settled_tasks + (SELECT count(*) FROM removed r
      JOIN state_compute_scheduling q ON (q.id,q.task_id) = (r.question,r.task_id) WHERE q.state IN ('fact','settled')) AS settled,
      0 AS pending, false AS finished FROM current_campaign c`;
  // Both projections use the same snapshot. A removed task contributes to progress once.
  const row = await L.prepare(`WITH current_campaign AS (
      SELECT * FROM entity_compute_campaigns WHERE id = ?3 AND state = 'active' FOR UPDATE
    ), tasks AS MATERIALIZED (${open}), removed AS (
      DELETE FROM state_campaign_open_tasks o USING current_campaign c WHERE o.campaign_id = c.id
        AND NOT EXISTS (SELECT 1 FROM tasks t WHERE t.question = o.question)
        RETURNING o.question,o.task_id
    ), added AS (
      INSERT INTO state_campaign_open_tasks (campaign_id, question, task_id, position)
      SELECT c.id, t.question, t.task_id, t.position FROM tasks t CROSS JOIN current_campaign c
      ON CONFLICT (campaign_id, question) DO UPDATE SET task_id = excluded.task_id, position = excluded.position
        WHERE state_campaign_open_tasks.position <> excluded.position OR state_campaign_open_tasks.task_id <> excluded.task_id
    ), counts AS (${counts}), progress AS (
      SELECT c.id, n.open, greatest(c.total_tasks, k.total, n.open + k.settled) AS total,
        k.settled, k.pending, k.finished, CASE WHEN k.settled > c.settled_tasks THEN ?4::text
          ELSE coalesce(c.last_progress_at,c.created_at) END AS progress_at
      FROM current_campaign c CROSS JOIN counts k CROSS JOIN (SELECT count(*) AS open FROM tasks) n
    )
    UPDATE entity_compute_campaigns c SET updated_at = ?4, last_progress_at = p.progress_at,
      open_tasks = p.open, total_tasks = p.total, settled_tasks = p.settled,
      state = CASE WHEN p.open = 0 AND (p.finished OR (p.total > 0 AND p.pending = 0)) THEN 'completed'
        WHEN c.kind = 'community' AND c.participant_count = 0 AND p.progress_at < ?5::text THEN 'archived' ELSE 'active' END,
      completed_at = CASE WHEN p.open = 0 AND (p.finished OR (p.total > 0 AND p.pending = 0)) THEN ?4::text END
    FROM progress p WHERE p.id = c.id AND c.ruler = ?2::text RETURNING c.state`)
    .bind(c.order_id || c.weapon, c.ruler, c.id, iso(now), iso(now - d.campaign_idle_days * DAY)).first();
  if (row && row.state !== "active") await clearTasks(L, c.id);
  return row?.state;
}

async function clearTasks(L, id) {
  await L.prepare(`DELETE FROM state_campaign_open_tasks WHERE campaign_id = ?1
    AND NOT EXISTS (SELECT 1 FROM entity_compute_campaigns WHERE id = ?1 AND state = 'active')`).bind(id).run();
}

export async function syncCampaigns(env, now = Date.now()) {
  const L = env.LIBRARY;
  if (!L) return { synced: 0 };
  const d = await dialsOf(env, now);
  const { results } = await L.prepare("SELECT id, weapon, ruler, order_id FROM entity_compute_campaigns WHERE state = 'active'").all();
  for (const c of results) await syncOne(env, c, now, d);
  const settlement = await settleCampaignPledges(env, now);
  await L.prepare("DELETE FROM state_campaign_preferred_leases WHERE leased_at < ?").bind(iso(now - 7 * DAY)).run();
  return { synced: results.length, ...settlement };
}

export async function stageCampaignMerit(env, now = Date.now()) {
  const A = env.ACCOUNTS, L = env.LIBRARY, disabled = { staged: 0, mode: "disabled" };
  if (!A || !L) return disabled;
  const d = await dialsOf(env, now);
  if (!d.merit_priority || !d.campaigns_on) return disabled;
  const { results: pledges } = await A.prepare(`SELECT id, campaign_id, amount - spent - refunded AS available
    FROM record_campaign_merit_pledges WHERE state = 'active' AND amount > spent + refunded ORDER BY id`).all();
  const groups = new Map();
  for (const p of pledges) {
    if (!groups.has(p.campaign_id)) groups.set(p.campaign_id, []);
    groups.get(p.campaign_id).push(p);
  }
  let staged = 0;
  for (const [id, funds] of groups) {
    if (staged >= 200) break;
    const { results } = await L.prepare(`SELECT q.id, q.task_id, coalesce(q.request::jsonb ->> 'ruler','') AS ruler,
      coalesce(q.request::jsonb ->> 'mode','') AS mode FROM state_campaign_open_tasks o
      JOIN entity_compute_campaigns c ON c.id = o.campaign_id AND c.state = 'active'
      JOIN state_compute_work q ON (q.id,q.task_id) = (o.question,o.task_id)
      WHERE o.campaign_id = ? AND q.state = 'open' AND q.zone >= 20 AND q.waits = 0
        AND NOT EXISTS (SELECT 1 FROM state_merit_priority_tasks m WHERE (m.computation,m.task_id) = (q.id,q.task_id))
      ORDER BY o.position, o.question LIMIT 200`).bind(id).all();
    if (!results.length) continue;
    const price = await pricesOf(L, [...new Map(results.map(q => [q.ruler + "|" + q.mode, { ruler: q.ruler, mode: q.mode }])).values()], d);
    for (const q of results) {
      const cost = price(q.ruler, q.mode);
      const pledge = funds.find(p => Number(p.available) >= cost);
      if (!pledge) continue;
      const paid = await A.prepare(`UPDATE record_campaign_merit_pledges SET spent = spent + ?2::bigint
        WHERE id = ?1 AND state = 'active' AND amount - spent - refunded >= ?2::bigint RETURNING id`).bind(pledge.id, cost).first();
      if (!paid) { pledge.available = 0; continue; }
      let inserted;
      try {
        inserted = await L.prepare(`INSERT INTO state_merit_priority_tasks
          (computation, task_id, source_kind, source_ref, payer_code, ruler, mode, reserved_merit, created_at)
          SELECT ?1::text, ?2::bigint, 'campaign', ?3::text, ?4::text, ?5::text, ?6::text, ?7::bigint, ?8::text
          FROM entity_compute_campaigns c JOIN state_compute_work q ON q.id = ?1::text AND q.task_id = ?2::bigint
          WHERE c.id = ?9 AND c.state = 'active' AND q.state = 'open' AND q.zone >= 20 AND q.waits = 0
          ON CONFLICT DO NOTHING RETURNING id`)
          .bind(q.id, q.task_id, "pledge:" + pledge.id, "campaign:" + id, q.ruler, q.mode, cost, iso(now), id).first();
      } finally {
        if (!inserted) await returnCampaignMerit(env, pledge.id, cost, iso(now), "campaign_insert:" + crypto.randomUUID());
      }
      if (inserted) {
        pledge.available -= cost;
        if (++staged >= 200) break;
      }
    }
  }
  return { staged, mode: "active" };
}

export async function settleCampaignPledges(env, now = Date.now()) {
  const A = env.ACCOUNTS, L = env.LIBRARY;
  if (!A || !L) return { settled: 0 };
  const { results } = await A.prepare("SELECT DISTINCT campaign_id FROM record_campaign_merit_pledges WHERE state = 'active'").all();
  let settled = 0;
  for (const { campaign_id: id } of results) {
    if (await L.prepare("SELECT 1 FROM entity_compute_campaigns WHERE id = ? AND state = 'active'").bind(id).first()) continue;
    // Aggregate credits by account so every pledge is applied even with multiple pledges per person.
    const rows = await A.prepare(`WITH closed AS (
        UPDATE record_campaign_merit_pledges SET refunded = amount - spent,
          state = CASE WHEN spent > 0 THEN 'settled' ELSE 'refunded' END, settled_at = ?2::text
        WHERE campaign_id = ?1 AND state = 'active' RETURNING account, id, refunded
      ), receipts AS (
        INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance, note)
        SELECT account, ?2::text, 'refund', refunded,
          balance + sum(refunded) OVER (PARTITION BY account ORDER BY id), 'campaign_pledge_refund:' || id
        FROM closed JOIN state_account_priority_credit USING(account) WHERE refunded > 0
        ON CONFLICT (note) WHERE kind = 'refund' DO NOTHING RETURNING account, amount
      ), credited AS (
        UPDATE state_account_priority_credit b SET balance = b.balance + r.amount
          FROM (SELECT account, sum(amount) AS amount FROM receipts GROUP BY account) r WHERE b.account = r.account
      ) SELECT count(*) AS n FROM closed`).bind(id, iso(now)).first();
    settled += Number(rows.n);
    await refreshSupport(env, id);
  }
  return { settled };
}

async function listing(env, d, account, now) {
  const A = env.ACCOUNTS, at = iso(now);
  const { results: campaigns } = await env.LIBRARY.prepare(`SELECT id, weapon, ruler, kind, order_id, state, pinned, why,
    total_tasks, settled_tasks, open_tasks, participant_count, wish_count, merit_escrowed, merit_spent,
    created_at, updated_at, last_progress_at, completed_at FROM entity_compute_campaigns
    WHERE state = 'active' OR (state = 'completed' AND completed_at >= ?)
    ORDER BY state, pinned DESC, participant_count DESC, updated_at DESC, id`).bind(iso(now - 14 * DAY)).all();
  let mine = null;
  if (account) {
    const [joined, wishes, pledges] = await A.batch([
      A.prepare("SELECT campaign_id FROM relation_account_campaign_joins WHERE account = ?").bind(account),
      A.prepare("SELECT campaign_id FROM record_campaign_wishes WHERE account = ? AND day = ?").bind(account, at.slice(0, 10)),
      A.prepare(`SELECT id, campaign_id, amount, spent, refunded, state, created_at, settled_at
        FROM record_campaign_merit_pledges WHERE account = ? ORDER BY id`).bind(account),
    ]);
    mine = { joined_campaign_id: joined.results[0]?.campaign_id || null,
      wished_ids: wishes.results.map(w => w.campaign_id), pledges: pledges.results };
  }
  return json({ ok: true, enabled: !!d.campaigns_on, community_create: !!d.campaigns_community_create_on,
    merit_pledge: !!(d.campaigns_on && d.merit_priority), pref_share_pct: d.campaign_pref_share_pct,
    pref_floor_pct: d.campaign_pref_floor_pct, campaigns, mine });
}

const activeScope = "SELECT id FROM entity_compute_campaigns WHERE weapon = ? AND ruler = ? AND state = 'active'";
const success = id => json({ ok: true, id, campaign_id: id });

async function createCampaign(env, d, account, official, b, now) {
  const L = env.LIBRARY, at = iso(now);
  const weapon = typeof b.weapon === "string" && b.weapon.trim(), ruler = typeof b.ruler === "string" && b.ruler.trim();
  if (!weapon || !ruler || weapon.length > 256 || ruler.length > 256) return no("invalid_scope");
  let c;
  if (official) {
    if (b.order_id != null && typeof b.order_id !== "string") return no("invalid_order");
    c = await L.prepare(`INSERT INTO entity_compute_campaigns
      (id, weapon, ruler, kind, order_id, pinned, why, created_at, updated_at, last_progress_at)
      VALUES (?1, ?2, ?3, 'official', ?4, coalesce(?5::boolean,false), coalesce(?6::text,''), ?7, ?7, ?7)
      ON CONFLICT (weapon,ruler) WHERE state = 'active' DO UPDATE SET kind = 'official',
        order_id = coalesce(excluded.order_id,entity_compute_campaigns.order_id),
        pinned = coalesce(?5::boolean,entity_compute_campaigns.pinned), why = coalesce(?6::text,entity_compute_campaigns.why),
        updated_at = excluded.updated_at RETURNING id, weapon, ruler, order_id`)
      .bind(crypto.randomUUID(), weapon, ruler, b.order_id || null, b.pinned ?? null, b.why ?? null, at).first();
  } else {
    if (Object.keys(b).some(k => k !== "weapon" && k !== "ruler")) return no("invalid_scope");
    if (!d.campaigns_community_create_on) return no("disabled", 403);
    const existing = await L.prepare(activeScope).bind(weapon, ruler).first();
    if (existing) return success(existing.id);
    const creator = await initiatorCode(env, "user", account);
    const gap = await L.prepare(`SELECT count(*) AS n FROM (SELECT 1 ${matchingWork} LIMIT ?3) t`)
      .bind(weapon, ruler, d.campaign_min_gap).first();
    if (Number(gap.n) < d.campaign_min_gap) return no("insufficient_gap", 409);
    // Serialize the capacity check and insertion across concurrent creators.
    const [, inserted] = await L.batch([
      L.prepare("SELECT pg_advisory_xact_lock(hashtext('community_campaigns'))"),
      L.prepare(`INSERT INTO entity_compute_campaigns
          (id, weapon, ruler, kind, why, creator_code, created_at, updated_at, last_progress_at)
        SELECT ?1::text, ?2::text, ?3::text, 'community', '', ?4::text, ?5::text, ?5::text, ?5::text
        FROM entity_compute_campaigns WHERE state = 'active' AND kind = 'community'
        HAVING count(*) < ?6::bigint AND count(*) FILTER (WHERE creator_code = ?4::text) < ?7::bigint
        ON CONFLICT DO NOTHING RETURNING id, weapon, ruler, order_id`)
        .bind(crypto.randomUUID(), weapon, ruler, creator, at, d.campaigns_max_active, d.campaign_max_created_per_account),
    ]);
    c = inserted.results[0];
    if (!c) {
      const duplicate = await L.prepare(activeScope).bind(weapon, ruler).first();
      return duplicate ? success(duplicate.id) : no("campaign_limit", 409);
    }
  }
  await syncOne(env, c, now, d);
  return success(c.id);
}

async function setState(env, id, b, now, d) {
  if (b.state !== undefined && !["active", "completed", "archived"].includes(b.state)) return no("invalid_state");
  const c = await env.LIBRARY.prepare(`UPDATE entity_compute_campaigns SET state = coalesce(?2::text,state),
    pinned = coalesce(?3::boolean,pinned), why = CASE WHEN kind = 'official' THEN coalesce(?4::text,why) ELSE '' END,
    updated_at = ?5, completed_at = CASE WHEN ?2::text = 'completed' THEN ?5::text
      WHEN ?2::text IS NULL THEN completed_at END,
    open_tasks = CASE WHEN ?2::text IN ('completed','archived') THEN 0 ELSE open_tasks END
    WHERE id = ?1 RETURNING id, state, weapon, ruler, order_id`)
    .bind(id, b.state ?? null, b.pinned ?? null, b.why ?? null, iso(now)).first();
  if (!c) return no("not_found", 404);
  if (c.state === "active") await syncOne(env, c, now, d);
  else {
    await clearTasks(env.LIBRARY, id);
    await settleCampaignPledges(env, now);
  }
  return success(id);
}

export async function campaignsRoute(request, env, path) {
  const now = Date.now(), at = iso(now), A = env.ACCOUNTS, L = env.LIBRARY;
  if (!L) return no("unavailable", 503);
  const d = await dialsOf(env, now);
  if (request.method === "GET" && path === root) return listing(env, d, await sessionAccount(env, request), now);
  if (request.method !== "POST") return no("method", 405);
  const match = /^\/api\/campaigns\/([^/]+)\/(join|leave|wish|pledge|state)$/.exec(path);
  const id = match?.[1], action = match?.[2], official = path === root + "/official";
  if (!match && !official && path !== root) return no("not_found", 404);
  let account;
  if (official || action === "state") {
    if (!factoryAuthed(request, env)) return no("unauthorized", 401);
    if (official && !d.campaigns_on) return no("disabled", 403);
  } else {
    if (!sameSite(request)) return no("origin", 403);
    account = await sessionAccount(env, request);
    if (!account) return no("unauthorized", 401);
    if (!d.campaigns_on && action !== "leave") return no("disabled", 403);
  }
  const b = ["join", "leave", "wish"].includes(action) ? {} : await request.json().catch(() => null);
  if (!b || typeof b !== "object" || Array.isArray(b)) return no("invalid_body");
  if ((b.pinned !== undefined && typeof b.pinned !== "boolean") ||
      (b.why !== undefined && typeof b.why !== "string")) return no("invalid_metadata");
  if (official || path === root) return createCampaign(env, d, account, official, b, now);
  if (action === "state") return setState(env, id, b, now, d);
  if (action !== "leave" && !await L.prepare("SELECT 1 FROM entity_compute_campaigns WHERE id = ? AND state = 'active'").bind(id).first())
    return no("inactive", 409);
  if (action === "join") {
    const old = await A.prepare("SELECT campaign_id FROM relation_account_campaign_joins WHERE account = ?").bind(account).first();
    await A.prepare(`INSERT INTO relation_account_campaign_joins (account, campaign_id, joined_at) VALUES (?, ?, ?)
      ON CONFLICT (account) DO UPDATE SET campaign_id = excluded.campaign_id, joined_at = excluded.joined_at`).bind(account, id, at).run();
    if (old && old.campaign_id !== id) await refreshSupport(env, old.campaign_id);
  } else if (action === "leave") {
    await A.prepare("DELETE FROM relation_account_campaign_joins WHERE account = ? AND campaign_id = ?").bind(account, id).run();
  } else if (action === "wish") {
    await A.prepare(`INSERT INTO record_campaign_wishes (account, campaign_id, day, created_at)
      VALUES (?, ?, ?, ?) ON CONFLICT DO NOTHING`).bind(account, id, at.slice(0, 10), at).run();
  } else {
    if (!d.merit_priority) return no("disabled", 403);
    if (!Number.isInteger(b.amount) || b.amount < 10 || b.amount > d.campaign_pledge_max || b.amount % 10) return no("invalid_amount");
    const paid = await A.prepare(`WITH debit AS (
        UPDATE state_account_priority_credit SET balance = balance - ?2::bigint
        WHERE account = ?1 AND balance >= ?2::bigint RETURNING account, balance
      ), entry AS (
        INSERT INTO record_priority_credit_entries (account, at, kind, amount, balance, note)
        SELECT account, ?3::text, 'spend', ?2::bigint, balance, 'campaign:' || ?4::text FROM debit RETURNING account
      )
      INSERT INTO record_campaign_merit_pledges (account, campaign_id, amount, created_at)
      SELECT account, ?4::text, ?2::bigint, ?3::text FROM entry RETURNING id`).bind(account, b.amount, at, id).first();
    if (!paid) return no("insufficient_merit", 409);
  }
  await refreshSupport(env, id);
  return success(id);
}
