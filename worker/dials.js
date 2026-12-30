// SPDX-License-Identifier: AGPL-3.0-or-later
// THE FACTORY'S DIALS — docs/BOARD.md §"The dials". Every number that decides how
// work is handed out is set by the owner in `factory_dials` and logged in
// `factory_dial_log`; the code holds only its default and its bounds, so a dial
// moves without a deploy and a value outside its bounds is never used.
// `CLIENTS_PER_FACT` is not a dial: two owners per fact is the board's promise,
// not a capacity knob (worker/verify.js).
import { iso } from "./instant.js";

// Protocol 8 transport bounds apply to one request across all outstanding leases.
export const SYNC_BODY = 262_144;
export const SYNC_RESULTS_MAX = 500;
export const HELD_MAX = 1000;
export const STATES_MAX = 100;
export const REFUSED_MAX = 50;
export const MAX_COMPUTE_LANES = 256;
export const MIN_PACE_MS = 100;

const MAX_SUPPORTED_SPARES = 2;
export const DISPATCH_CONTROLS = Object.freeze({
  target_rcs: { dial: "pack_target_rcs_ms", scale: 1000 },
  spares: { dial: "pack_spares", scale: 1 },
  spare_picks: { dial: "spare_pick_slots", scale: 1 },
});

export function readRcsPilot(env) {
  try { return JSON.parse(env.WFSIM_RCS_PACK_PILOT || "null"); } catch { return null; }
}

export function packSlots(d, capabilities) {
  const queuedPack = Array.isArray(capabilities) && capabilities.includes("queued-pack-v1");
  const supportedSpares = queuedPack && capabilities.includes("two-spares-v1") ? MAX_SUPPORTED_SPARES : 1;
  const packsHeld = queuedPack ? 1 + Math.min(d.pack_spares, supportedSpares) : d.packs_held;
  return { queuedPack, packsHeld, twoSpares: queuedPack && packsHeld > 2 };
}

/// EVERY DIAL, its default (what the code did before it was a dial), its bounds
/// and what it decides. Whole numbers all; `_ms` are milliseconds.
export const DIALS = {
  lease_ms: { default: 1_800_000, min: 600_000, max: 7_200_000, unit: "ms",
    says: "how long a protocol 6 row, or a question that goes alone, is leased" },
  pack_ms: { default: 60_000, min: 10_000, max: 1_800_000, unit: "ms",
    says: "how much of a computer's time one pack is, by its reported pace" },
  pack_first: { default: 3, min: 1, max: 20, unit: "rows",
    says: "the pack of a computer whose pace is not known yet" },
  pack_max: { default: 20, min: 1, max: 200, unit: "rows",
    says: "the most rows one pack holds" },
  pack_lease_ms: { default: 300_000, min: 60_000, max: 1_800_000, unit: "ms",
    says: "how long a pack is leased before its rows must be renewed" },
  packs_held: { default: 2, min: 1, max: 4, unit: "packs",
    says: "how many packs one computer holds at once, asking ahead included" },
  renew_ms: { default: 300_000, min: 60_000, max: 1_800_000, unit: "ms",
    says: "how far one renewal moves a row's lease" },
  row_ceiling_ms: { default: 7_200_000, min: 1_800_000, max: 86_400_000, unit: "ms",
    says: "how long a row is one computer's before another may take it too" },
  asked_every_ms: { default: 60_000, min: 10_000, max: 600_000, unit: "ms",
    says: "how often an ask is written down as a computer being on" },
  compute_cap: { default: 0, min: 0, max: 1_000_000, unit: "computers",
    says: "past this many asking, one that answered nothing lately waits; 0 is no cap" },
  // PROTOCOL 8 (worker/sync.js, docs/CLIENTS.md §"The cycle, protocol 8").
  pack_target_rcs_ms: { default: 1_200_000, min: 1, max: Number.MAX_SAFE_INTEGER, unit: "reference core-ms",
    says: "reference work targeted by one priced pack" },
  pack_spares: { default: MAX_SUPPORTED_SPARES, min: 0, max: MAX_SUPPORTED_SPARES, unit: "packs",
    says: "spare packs behind the running one, within the client capability" },
  spare_pick_slots: { default: 0, min: 0, max: 32, unit: "transactions",
    says: "concurrent protocol 8 spare pack picks; 0 leaves them unlimited" },
  pack8_ms: { default: 600_000, min: 60_000, max: 3_600_000, unit: "ms",
    says: "how much of a computer's time one protocol 8 pack is, while work is plentiful" },
  pack8_max: { default: 500, min: 1, max: 1_000, unit: "rows",
    says: "the most rows one protocol 8 pack holds" },
  sync_lease_ms: { default: 1_500_000, min: 300_000, max: 7_200_000, unit: "ms",
    says: "how long a protocol 8 pack is leased while work is plentiful; short work leases pack_lease_ms" },
  sync_low_ms: { default: 120_000, min: 10_000, max: 1_800_000, unit: "ms",
    says: "the low-work refill ceiling; official protocol 8 clients adapt their lead within it" },
  sync_floor_ms: { default: 60_000, min: 5_000, max: 3_600_000, unit: "ms",
    says: "the refill gate after a hand-out, shortened for a bootstrap or a pack reaching sync_low_ms sooner" },
  sync_idle_ms: { default: 20_000, min: 5_000, max: 3_600_000, unit: "ms",
    says: "the soonest a protocol 8 client is handed work again after a sync that found none" },
  flush_ms: { default: 600_000, min: 60_000, max: 3_600_000, unit: "ms",
    says: "a protocol 8 client sends the results it keeps at least this often" },
  poll_ms: { default: 10_000, min: 2_000, max: 600_000, unit: "ms",
    says: "how often an idle protocol 8 client reads work.json" },
  jitter_ms: { default: 5_000, min: 0, max: 120_000, unit: "ms",
    says: "the most an idle client waits at random before syncing when work.json shows work" },
  urgent_jitter_ms: { default: 2_000, min: 0, max: 60_000, unit: "ms",
    says: "the same wait when work.json shows a question someone waits on" },
  report_ms: { default: 3_600_000, min: 0, max: 86_400_000, unit: "ms",
    says: "how often an idle protocol 8 client syncs only to say it is on; 0 never" },
  sync_scale_pct: { default: 100, min: 50, max: 1_000, unit: "%",
    says: "every next_ms is multiplied by this: one dial to slow every client down" },
  refusals_to_withdraw: { default: 3, min: 1, max: 20, unit: "owners",
    says: "this many owners refusing a question on the served engine withdraw it" },
  sync_off: { default: 0, min: 0, max: 1, unit: "switch",
    says: "1 answers every protocol 8 sync with fallback 7" },
  sync_proc: { default: 0, min: 0, max: 1, unit: "switch",
    says: "1: a protocol 8 sync's database work is one CALL board_sync (worker/pg/sync.sql); 0: the worker's statements one by one" },
  answer_bulk: { default: 0, min: 0, max: 1, unit: "switch",
    says: "1 records each result batch, its settlement queue and producer costs in one database call; 0 uses separate statements" },
  board_admission: { default: 0, min: 0, max: 1, unit: "switch",
    says: "1 admits board work through registration, explicit asks, backfill, retained-order adoption and family recovery" },
  board_recovery_open_max: { default: 50000, min: 250, max: 1000000, unit: "questions",
    says: "historical registration pauses while this many open computations exist; new source registration continues" },
  board_order_refill_on: { default: 1, min: 0, max: 1, unit: "switch",
    says: "1 automatically admits staged board-order slices when ready-in-pool work drops below board_order_refill_low; 0 pauses refill" },
  board_order_refill_low: { default: 100_000, min: 0, max: 5_000_000, unit: "questions",
    says: "ready-in-pool low watermark that starts automatic board-order refill" },
  board_order_refill_high: { default: 1_000_000, min: 1_000, max: 10_000_000, unit: "questions",
    says: "ready-in-pool high watermark that stops automatic board-order refill" },
  board_order_refill_slice: { default: 1_000, min: 100, max: 2_500, unit: "questions",
    says: "the most staged board-order items admitted in one automatic refill pass" },
  board_autofill_on: { default: 1, min: 0, max: 1, unit: "switch",
    says: "1 automatically backfills top builds across base benchmarks (zone 20) and same-family scenario variants (zone 21); 0 pauses auto-fill" },
  board_autofill_min_open: { default: 0, min: 0, max: 1_000_000, unit: "questions",
    says: "low watermark of open auto-fill items that starts refilling up to board_autofill_max_open; 0 refills whenever below max" },
  board_autofill_max_open: { default: 2_000, min: 100, max: 1_000_000, unit: "questions",
    says: "maximum open auto-fill items across zones 20 and 21 before pausing new waves" },
  board_autofill_batch: { default: 500, min: 50, max: 2_500, unit: "questions",
    says: "the most missing scenario items created in one auto-fill wave order" },
  board_autofill_top_base: { default: 3, min: 1, max: 50, unit: "builds",
    says: "top rivenless and top riven builds per weapon propagated across all base benchmarks in zone 20" },
  board_autofill_top_family: { default: 2, min: 1, max: 50, unit: "builds",
    says: "top rivenless and top riven builds per benchmark family propagated to its variant scenarios in zone 21" },
  board_autofill_library_on: { default: 1, min: 0, max: 1, unit: "switch",
    says: "1 continues after top-K waves with deep ranked winners and complete library coverage in zone 22; 0 stops after top-K waves" },
  board_autofill_queue_ceiling: { default: 1_500_000, min: 10_000, max: 10_000_000, unit: "questions",
    says: "total open queue ceiling above which automatic scenario backfilling pauses" },
  signal_mode: { default: 0, min: 0, max: 1, unit: "mode",
    says: "0: computers wait on the signal; 1: they ask the worker directly, the signal unused" },
  // THE SETTLER (worker/settler.js `settleBatch`, docs/BOARD.md §"The settler").
  settle_async: { default: 0, min: 0, max: 1, unit: "switch",
    says: "1: a volunteer's board answers are queued and the settler beside the database settles them; 0: settled in the request" },
  settle_grace_ms: { default: 120_000, min: 10_000, max: 3_600_000, unit: "ms",
    says: "a queued question is handed to nobody for this long, then to anyone again should the settler not have come" },
  settle_batch: { default: 200, min: 1, max: 2_000, unit: "questions",
    says: "the most queued questions one settler pass takes" },
  // WHO ASKED (docs/BOARD.md §"Who asked"): read by worker/pg/sync.sql `factory_capped` too.
  initiator_share_pct: { default: 0, min: 0, max: 100, unit: "%",
    says: "one person or chat holding more than this share of the live leases is passed over until it holds less; 0 off" },
  initiator_floor_rows: { default: 50, min: 1, max: 100_000, unit: "rows",
    says: "nobody is passed over for their share while holding this many leases or fewer" },
  initiator_forget_ms: { default: 600_000, min: 60_000, max: 86_400_000, unit: "ms",
    says: "how often the settler erases the code of an ask that is over" },
  settled_prune_on: { default: 0, min: 0, max: 1, unit: "switch",
    says: "0 leaves task pruning to verified R2 archival. 1 allows direct deletion without archive verification" },
  settled_keep_ms: { default: 8 * 86_400_000, min: 8 * 86_400_000, max: 2_592_000_000, unit: "ms",
    says: "how long completely settled task and workflow detail stays before automatic pruning" },
  campaigns_on: { default: 0, min: 0, max: 1, unit: "switch",
    says: "1 enables compute campaigns and volunteer campaign preference; 0 disables them" },
  campaigns_community_create_on: { default: 0, min: 0, max: 1, unit: "switch",
    says: "1 allows signed-in accounts to create community campaigns; 0 limits creation to official campaigns" },
  campaign_pref_share_pct: { default: 80, min: 0, max: 100, unit: "%",
    says: "normal pack preference share for devices joined to a campaign" },
  campaign_pref_floor_pct: { default: 50, min: 0, max: 100, unit: "%",
    says: "protected minimum pack preference share for joined devices while 0x operator orders are active" },
  campaign_yield_to_zone00: { default: 1, min: 0, max: 1, unit: "switch",
    says: "1 yields campaign preference to eligible zone 00 interactive work; 0 prefers the joined campaign first" },
  campaigns_max_active: { default: 50, min: 1, max: 500, unit: "campaigns",
    says: "maximum concurrently active community campaigns" },
  campaign_idle_days: { default: 14, min: 1, max: 90, unit: "days",
    says: "days without verification progress before an automatic campaign archive" },
  campaign_min_gap: { default: 1, min: 1, max: 1000, unit: "tasks",
    says: "minimum open tasks required to open a community campaign" },
  campaign_max_created_per_account: { default: 1, min: 1, max: 20, unit: "campaigns",
    says: "maximum concurrently active community campaigns created by one account" },
  campaign_pledge_max: { default: 50_000, min: 10, max: 10_000_000, unit: "merit",
    says: "maximum Merit pledged in a single campaign request" },

  // MERIT (docs/BOARD.md §"Merit"), worker/merit.js.
  merit_on: { default: 1, min: 0, max: 1, unit: "switch",
    says: "1 mints merit from contribution points each ten-minute cron; 0 mints nothing (balances stay)" },
  merit_daily_base: { default: 16_000, min: 0, max: 10_000_000, unit: "merit",
    says: "the most merit an account mints a UTC day, at rank 0" },
  merit_daily_per_rank: { default: 500, min: 0, max: 1_000_000, unit: "merit",
    says: "…and this much more per contribution rank" },
  merit_balance_days: { default: 10, min: 1, max: 365, unit: "days",
    says: "the balance an account may hold, in days of its daily cap" },
  merit_priority: { default: 0, min: 0, max: 1, unit: "switch",
    says: "1 enables zone 1x Merit priority for opted-in accounts and campaigns" },
  merit_priority_pct: { default: 30, min: 1, max: 90, unit: "%",
    says: "a row bought priority is due this much of its deadline sooner" },
  merit_rows_per_hour: { default: 100, min: 1, max: 100_000, unit: "rows",
    says: "the most rows one account's merit moves in an hour; the rest go as they would" },
  merit_share_pct: { default: 20, min: 0, max: 100, unit: "%",
    says: "share of verified tasks in ten minutes used to pace Merit promotions, 0 pauses and 100 uses the hard ceiling" },
  merit_personal_zone: { default: 10, min: 10, max: 19, unit: "zone",
    says: "queue zone for personal Merit priority tasks" },
  merit_campaign_zone: { default: 11, min: 10, max: 19, unit: "zone",
    says: "queue zone for campaign Merit priority tasks" },
  merit_min_open_rows: { default: 2, min: 0, max: 200, unit: "rows",
    says: "minimum concurrently promoted Merit rows during low traffic" },
  merit_max_open_rows: { default: 500, min: 10, max: 10_000, unit: "rows",
    says: "hard ceiling on concurrently promoted open Merit rows" },
  merit_price_default: { default: 100, min: 10, max: 1_000_000, unit: "merit",
    says: "a row's price where no recent row of its ruler and mode says what one costs" },
  merit_hold_max_ms: { default: 604_800_000, min: 3_600_000, max: 2_592_000_000, unit: "ms",
    says: "a hold not settled by then is refunded" },
  // THE PUBLIC STATS (docs/BOARD.md §"The public stats"), written to the public bucket.
  stats_tally_ms: { default: 60_000, min: 10_000, max: 3_600_000, unit: "ms",
    says: "how often the settler writes stats/tally.json, the home page's count" },
  stats_contributors_ms: { default: 600_000, min: 600_000, max: 86_400_000, unit: "ms",
    says: "how often the worker's ten-minute cron writes stats/contributors.json, the ranking" },
  appraisal_calibration_rows: { default: 10, min: 0, max: 500, unit: "rows",
    says: "old-engine rows per riven category calibrated alongside an appraisal; 0 disables the trigger" },
};
/// …AND THE ONES A CLIENT READS, sent with every hand-out so no client
/// hard-codes them (docs/CLIENTS.md §"Values").
export const CLIENT_DIALS = ["lease_ms", "pack_ms", "pack_max", "pack_lease_ms", "packs_held", "renew_ms", "row_ceiling_ms"];
/// …A PROTOCOL 8 CLIENT'S, in every sync reply and in work.json.
export const SYNC_CLIENT_DIALS = ["pack8_ms", "pack8_max", "sync_lease_ms", "pack_lease_ms", "sync_low_ms", "sync_floor_ms",
  "sync_idle_ms", "flush_ms", "packs_held", "row_ceiling_ms", "poll_ms", "jitter_ms", "urgent_jitter_ms", "report_ms"];

export const DIAL_DEFAULTS = Object.freeze(Object.fromEntries(Object.entries(DIALS).map(([k, d]) => [k, d.default])));
const inBounds = (name, v) => Number.isSafeInteger(v) && v >= DIALS[name].min && v <= DIALS[name].max;

/// HOW LONG ONE ISOLATE KEEPS WHAT IT READ: a change is in force within this.
export const DIALS_FRESH_MS = 60_000;
let held = null;
/// THE DIALS AS SET, read at most once a `DIALS_FRESH_MS` per isolate. A dial
/// never set, unreadable, or set out of its bounds is its default, so a missing
/// table or a bad row changes nothing.
export function resolvedDials(env, results) {
  const values = { ...DIAL_DEFAULTS };
  const pilot = readRcsPilot(env);
  if (inBounds("pack_target_rcs_ms", pilot?.target_rcs_ms)) values.pack_target_rcs_ms = pilot.target_rcs_ms;
  if (env.WFSIM_TWO_SPARES === "0") values.pack_spares = 1;
  const settings = results.filter(r => Object.hasOwn(DIALS, r.name) && inBounds(r.name, Number(r.value)));
  if (settings.some(r => r.name === "packs_held" && Number(r.value) === 1)) values.pack_spares = 0;
  for (const r of settings) values[r.name] = Number(r.value);
  return values;
}
export async function dialsOf(env, now = Date.now()) {
  if (held && now - held.at < DIALS_FRESH_MS) return held.values;
  let rows = [];
  try { ({ results: rows } = await env.LIBRARY.prepare("SELECT name, value FROM state_factory_parameters").all()); } catch { /* defaults */ }
  const values = resolvedDials(env, rows);
  held = { at: now, values: Object.freeze(values) };
  return held.values;
}
/// What this isolate read is dropped: the next read is the table's.
export const forgetDials = () => { held = null; };

/// SET A DIAL, and log it, in one transaction. Refused — nothing written — for
/// a name that is not a dial or a value outside its bounds.
export async function setDial(env, name, value, by, now = Date.now()) {
  if (!DIALS[name]) return { ok: false, error: "not a dial" };
  if (!inBounds(name, value)) return { ok: false, error: `outside ${DIALS[name].min}..${DIALS[name].max}` };
  if (typeof by !== "string" || !by) return { ok: false, error: "who set it is required" };
  const db = env.LIBRARY, at = iso(now);
  await db.batch([
    db.prepare("SELECT pg_advisory_xact_lock(hashtextextended('factory-dial:' || ?::text,0))").bind(name),
    db.prepare(`INSERT INTO record_factory_parameter_changes (name, value_before, value_after, set_by, set_at)
        VALUES (?1::text, (SELECT value FROM state_factory_parameters WHERE name = ?1::text), ?2::double precision, ?3::text, ?4::text)`)
      .bind(name, value, by, at),
    db.prepare(`INSERT INTO state_factory_parameters (name, value, set_by, set_at) VALUES (?1::text, ?2::double precision, ?3::text, ?4::text)
        ON CONFLICT (name) DO UPDATE SET value = excluded.value, set_by = excluded.set_by, set_at = excluded.set_at`)
      .bind(name, value, by, at),
  ]);
  forgetDials();
  return { ok: true, name, value };
}

/// THE DIALS A CLIENT IS TOLD, from what is in force.
export const clientDials = (d, names = CLIENT_DIALS) => Object.fromEntries(names.map((k) => [k, d[k]]));
