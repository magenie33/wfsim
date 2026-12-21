// SPDX-License-Identifier: AGPL-3.0-or-later
// Task selection and leases; verification and result delivery are separate.
import { iso } from "./instant.js";
import { dialsOf, DIAL_DEFAULTS } from "./dials.js";
import { OFFICIAL_STATES, CLAIM_SPARE, ceilingS, SUPERSEDE, PICK_ROUNDS, newLease, inIdOrder } from "./task_contract.js";

// The fixed-width prefix follows PostgreSQL signed bigint order under bytewise comparison.
export function dispatchOrder(zone, review, position, question) {
  const ordinal = (BigInt(position) + (1n << 63n)).toString().padStart(20, "0");
  return String(zone).padStart(2, "0") + ":" + (review ? "0" : "1") + ":" + ordinal + ":" + question;
}

function compareDispatch(a, b) {
  return a.dispatch_order < b.dispatch_order ? -1 : a.dispatch_order > b.dispatch_order ? 1 : 0;
}

export function createDispatch({ verbs, onLease, liveDemands, sift, restate, restateAll, charge } = {}) {
  const listOf = (db, p) => `(SELECT value FROM jsonb_array_elements_text((${p}::text)::jsonb))`;
  const PACKABLE = JSON.stringify(Object.keys(verbs).filter((v) => verbs[v].pack));
  /// THE QUESTION THIS WITNESS ANSWERS NEXT, leased, or null — §"Order" among
  /// exactly the questions it may answer. `w`: { device, owner,
  /// siblings, net, lanes, official, most, before }: `lanes` 0 is a witness with
  /// no cores free now (asking ahead), which a question someone waits on is never
  /// handed; `before` keeps to questions due before then.
  async function next(env, w, engine, now = Date.now()) {
    if(env.FACTORY_DRAINING==="1")return null;
    const db = env.LIBRARY, at = iso(now), most = w.most ?? 1, d = await dialsOf(env, now);
    for (let tries = 0; tries < PICK_ROUNDS; tries++) {
      const q = await db.prepare(CLAIM_HEAD).bind(...eligibleArgs(w, engine, at, d)).first();
      if (!q) return null;
      // A ROW NOBODY OWES ANY MORE is withdrawn where it is found, and the next
      // one is asked for.
      const live = await liveDemands(db, q.id);
      const active = await sift(env, live.map(d => ({ ...d, payload: JSON.parse(d.payload) })));
      const wanted = live.filter(d => active.some(x => x.producer === d.producer && x.ref === d.ref));
      if (q.state === "open" && !wanted.length) {
        await restate(db, q.id);
        continue;
      }
      const lease = newLease();
      // Report submissions only accept the current holder, including after a
      // handoff at the ceiling. Leave no prior claim for a sync to renew.
      const handoff = q.verb === "simulate_report" || q.verb === "optimize_report"
        ? "lease_prev=NULL, leased_to_prev=NULL, lease_prev_until=NULL" : SUPERSEDE;
      // THE RACE IS THE DATABASE'S, and so is the cap on what one witness holds.
      const took = await db.prepare(`UPDATE state_compute_work SET ${handoff}, lease = ?2::text, lease_until = ?3::text, leased_to = ?4::text, leased_at = ?1::text
          WHERE id = ?5::text AND state = ?6::text AND factory_takeable(lease_until, leased_at, ?1::text, ?8::bigint)
            AND (SELECT count(*) FROM state_compute_work h WHERE h.leased_to = ?4::text AND h.lease_until > ?1::text) < ?7::bigint RETURNING zone,zone_position::text AS position`)
        .bind(at, lease, iso(now + verbs[q.verb].lease_ms), w.device, q.id, q.state, most, ceilingS(d.row_ceiling_ms)).first();
      if (took) {
        if (!w.official) await charge(db, q);
        for (const d of wanted) await onLease(env, { ...d, payload: JSON.parse(d.payload) }, now);
        return { lease, question: q.id, zone: took.zone, dispatch_order: dispatchOrder(took.zone, q.review, took.position, q.id), review: q.review, verb: q.verb, request: JSON.parse(q.request), due_at: q.due_at,
          demands: wanted.map((d) => ({ producer: d.producer, ref: d.ref, payload: JSON.parse(d.payload) })) };
      }
      const held = await db.prepare("SELECT count(*) AS n FROM state_compute_work WHERE leased_to = ? AND lease_until > ?").bind(w.device, at).first();
      if (held.n >= most) return null;
    }
    return null;
  }


  /// A PACK: up to `n` questions of a packable verb, in the order `next` hands
  /// them, leased together under one lease for `lease_ms` — one statement, so a
  /// pack costs the database what one question did. A question someone waits on
  /// is never in one: it goes alone to a computer free now (`next`). `most` is
  /// how many packs the witness may then hold. Each comes with its live demands;
  /// a row no longer wanted is withdrawn where it is found and left out.
  ///
  /// AN OLDER ENGINE STILL ACCEPTED (`exclude`, worker/verify.js `graceOf`) is
  /// handed only rows of a weapon whose data it shares with the served engine.
  /// ONE WHOSE CODE MOVED (`join`, the served engine) is handed only a row a
  /// served answer of another owner and network already leads: its own answers
  /// never start a fact, so handed every row, every stale page answers the head of
  /// the queue again and none of it counts.
  /// The pick, the lease and the charge are worker/pg/sync.sql `factory_lease_pack`.
  async function nextPack(env, w, engine, { n, lease_ms, most = 1, exclude = null, join = null, producer = null, rcs = null, spareSlots = 0, heldRowLimit = 0 }, now = Date.now()) {
    if(env.FACTORY_DRAINING==="1")return null;
    const db = env.LIBRARY, at = iso(now), lease = newLease(), d = await dialsOf(env, now);
    const [, , , , , , , , ceiling, grace] = eligibleArgs(w, engine, at, d);
    const kept = [], wanted = [];
    // A PICK THAT WAS DEAD IS PICKED AGAIN, under the same lease, until the pack
    // is full, a pick finds nothing dead, or `PICK_ROUNDS` picks: rows cancelled
    // at the head of the order are withdrawn a pack's worth a pick, and the
    // client is handed the live rows behind them, never nothing.
    for (let round = 0; round < PICK_ROUNDS && kept.length < n; round++) {
      const picker = rcs ? "factory_lease_pack_rcs" : "factory_lease_pack_zoned";
      const review = join ? "true" : "factory_current_review(picked.id,?3::text)";
      const select = heldRowLimit
        ? `WITH room AS MATERIALIZED (SELECT factory_pack_room(?17::text,?1::text,?14::bigint,?${rcs ? 20 : 19}::bigint) AS n)
          SELECT picked.*,picked.zone_position::text AS position,${review} AS review FROM room CROSS JOIN LATERAL`
        : `SELECT picked.*,picked.zone_position::text AS position,${review} AS review FROM`;
      const statements = [
        db.prepare(`${select} ${picker}(?1::text, ?2::bigint, ?3::text, ?4::text, ?5::text, ?6::text, ?7::text, ?8::bigint, ?9::bigint,
            ?10::text, ?11::text, ?12::text, ?13::text, ${heldRowLimit ? "room.n" : "?14::bigint"}, ?15::text, ?16::text, ?17::text, ?18::bigint${rcs ? ", ?19::text" : ""}) picked${heldRowLimit ? " WHERE room.n > 0" : ""}`)
          .bind(at, w.lanes ?? 1, engine, JSON.stringify(w.siblings || [w.device]), w.owner || w.device, w.net || "", w.before ?? null, ceiling, grace,
            PACKABLE, exclude ? JSON.stringify(exclude) : null, join, producer, n - kept.length, lease, iso(now + lease_ms), w.device, most, ...(rcs ? [JSON.stringify(rcs)] : []), ...(heldRowLimit ? [heldRowLimit] : [])),
        // IN ONE ORDER, which the sync's procedure walks too (`board_sync`).
        db.prepare(`SELECT d.question, d.producer, d.ref, d.payload FROM relation_task_consumers d JOIN state_compute_work q ON q.id = d.question
            WHERE q.lease = ? AND q.leased_to = ? AND d.state = 'live' ORDER BY d.question, d.producer, d.ref`).bind(lease, w.device),
      ];
      if (spareSlots) statements.unshift(db.prepare("SELECT factory_admit_spare(?::integer)").bind(spareSlots));
      let replies;
      try {
        replies = await db.batch(statements);
      } catch (e) {
        if (!spareSlots || e.code !== "WS003") throw e;
        if (kept.length) break;
        return { deferred: true };
      }
      const [taken, ds] = replies.slice(-2);
      if (!taken.results.length) break;
      const ids = new Set(taken.results.map((q) => q.id));
      const owed = await sift(env, ds.results.filter((x) => ids.has(x.question)).map((x) => ({ ...x, payload: JSON.parse(x.payload) })));
      const owedIds = new Set(owed.map(x => x.question));
      const gone = taken.results.filter(q => !owedIds.has(q.id)).map(q => q.id);
      if (gone.length) {
        await db.prepare(`UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL
            WHERE ${inIdOrder(`id IN ${listOf(db, "?")} AND lease = ?`)}`).bind(JSON.stringify(gone), lease).run();
        // A ROW LEFT WITH NO LIVE DEMAND is withdrawn, not only given back: still
        // open, it heads every pack's pick again and every ask is handed nothing.
        await restateAll(db, gone);
      }
      kept.push(...taken.results.filter(q => owedIds.has(q.id)));
      wanted.push(...owed);
      if (!gone.length || (rcs && kept.length)) break;
    }
    for (const x of wanted) await onLease(env, x, now);
    const demands = new Map();
    for (const { question, producer, ref, payload } of wanted) {
      if (!demands.has(question)) demands.set(question, []);
      demands.get(question).push({ producer, ref, payload });
    }
    const questions = kept
      .map((q) => ({ question: q.id, zone: q.zone, dispatch_order: dispatchOrder(q.zone, q.review, q.position, q.id), review: q.review, verb: q.verb, request: JSON.parse(q.request), due_at: q.due_at,
        demands: demands.get(q.id) || [] }))
      .sort(compareDispatch);
    return questions.length ? { lease, lease_ms, questions } : null;
  }


  /// A LEASE KEPT while its witness is still at it, or given back.
  async function renew(env, device, lease, now = Date.now()) {
    const db = env.LIBRARY;
    const q = await db.prepare("SELECT verb FROM state_compute_work WHERE lease = ? AND leased_to = ? AND lease_until >= ?")
      .bind(lease, device, iso(now)).first();
    if (!q) return false;
    await db.prepare("UPDATE state_compute_work SET lease_until = ? WHERE lease = ? AND leased_to = ?")
      .bind(iso(now + verbs[q.verb].lease_ms), lease, device).run();
    return true;
  }


  /// ONE ROW OF A PACK KEPT while its page is computing it — renewed even once
  /// its lease ran out, as long as nobody took it since, and as the holder
  /// before (`SUPERSEDE`) for board work. Reports require the current lease at submission.
  async function renewRow(env, device, lease, question, now = Date.now()) {
    const db = env.LIBRARY, most = "GREATEST", renewMs = (await dialsOf(env, now)).renew_ms;
    const [kept, before] = await db.batch([
      db.prepare(`UPDATE state_compute_work SET lease_until = ${most}(lease_until, ?4)
                   WHERE id = ?1 AND lease = ?2 AND leased_to = ?3 RETURNING id`)
        .bind(question, lease, device, iso(now + renewMs)),
      db.prepare(`UPDATE state_compute_work SET lease_prev_until = ${most}(lease_prev_until, ?4)
                   WHERE id = ?1 AND lease_prev = ?2 AND leased_to_prev = ?3
                     AND verb NOT IN ('simulate_report','optimize_report') RETURNING id`)
        .bind(question, lease, device, iso(now + renewMs)),
    ]);
    return { held: kept.results.length > 0 || before.results.length > 0 };
  }


  /// PROTOCOL 8'S RENEWAL: every row a sync names as held, `ms` longer — as its
  /// holder, or as the holder before (`renewRow`, many at once). Returns the ids
  /// still held.
  async function renewMany(env, device, rows, ms, now = Date.now()) {
    if (!rows.length) return [];
    const list = JSON.stringify(rows.map(({ lease, question }) => ({ lease, question })));
    const { results } = await env.LIBRARY.prepare("SELECT k AS id FROM factory_renew(?1::text, ?2::text, ?3::text) k")
      .bind(list, device, iso(now + ms)).all();
    return [...new Set(results.map((r) => r.id))];
  }


  /// `keep` is a row the page will resume (69-board-work.js `RESUME_KEY`): left
  /// under the lease, which runs out unless the page comes back to renew it.
  async function release(env, device, lease, keep = null) {
    const db = env.LIBRARY;
    await db.prepare(`UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL
        WHERE ${inIdOrder("lease = ?::text AND leased_to = ?::text AND id IS DISTINCT FROM ?::text")}`)
      .bind(lease, device, keep).run();
  }


  /// EVERYTHING A WITNESS HOLDS goes back: one that asks for work again is
  /// working on nothing (worker/verify.js, asking ahead).
  async function releaseAll(env, device, now = Date.now()) {
    await releaseAllOf(env, device, now).run();
  }


  /// …AND A SYNC STATES EVERYTHING ITS ID HOLDS: a live lease on a row it names
  /// nowhere is one its page lost, given back here rather than waited out.
  function releaseUnnamedOf(env, device, named, now = Date.now()) {
    return env.LIBRARY.prepare("SELECT factory_release_unnamed(?1::text, ?2::text, ?3::text)").bind(device, iso(now), JSON.stringify(named));
  }


  /// ROWS A CLIENT'S ENGINE REFUSED, kept so they are not handed to it again and
  /// given back now; one refused by `withdrawAt` owners on the served engine is
  /// withdrawn — no client can answer it — and written down for the watchdog.
  /// worker/pg/sync.sql `factory_refuse`.
  async function refuseRows(env, w, engine, served, rows, withdrawAt, now = Date.now()) {
    if (!rows.length) return [];
    const { results } = await env.LIBRARY.prepare("SELECT f AS question FROM factory_refuse(?1::text, ?2::text, ?3::text, ?4::text, ?5::text, ?6::bigint, ?7::text) f")
      .bind(JSON.stringify(rows), w.device, w.owner || w.device, engine, served, withdrawAt, iso(now)).all();
    return results.map((r) => r.question);
  }


  async function openCutIndexes(db) {
    const stmt = db.prepare(`SELECT c.task_cutoff::text AS cutoff,
      EXISTS (SELECT 1 FROM pg_index i WHERE i.indexrelid=to_regclass('compute_scheduling_stock_epoch_due')
        AND i.indrelid='state_compute_scheduling'::regclass AND i.indisvalid AND i.indisready
        AND substring(pg_get_expr(i.indpred,i.indrelid) FROM 'task_id > ['' ]*([0-9]+)')::bigint<=c.task_cutoff) AS stock_due,
      EXISTS (SELECT 1 FROM pg_index i WHERE i.indexrelid=to_regclass('compute_scheduling_stock_epoch_zone')
        AND i.indrelid='state_compute_scheduling'::regclass AND i.indisvalid AND i.indisready
        AND substring(pg_get_expr(i.indpred,i.indrelid) FROM 'task_id > ['' ]*([0-9]+)')::bigint<=c.task_cutoff) AS stock_zone
      FROM compute_order_cut() c`);
    if (typeof stmt?.first !== "function") return null;
    const row = await stmt.first();
    if (!row || !/^[1-9][0-9]*$/.test(row.cutoff ?? "")) return null;
    return { cutoff: row.cutoff, stockDue: !!row.stock_due, stockZone: !!row.stock_zone };
  }

  /// THE OFFICIAL MACHINES TAKE A BATCH: up to `max` questions past their
  /// deadline (`open`) or theirs alone (`OFFICIAL_STATES`), as `states` says, of
  /// the given producers, leased for `lease_ms` in one statement. Each comes
  /// with its demands, the live ones first, which say what to compute — a fact
  /// checked again has only served ones.
  async function claim(env, w, { states = ["open", ...OFFICIAL_STATES], producers = null, max = 100, lease_ms = 6 * 3_600_000 }, engine, now = Date.now()) {
    if(env.FACTORY_DRAINING==="1")return [];
    const db = env.LIBRARY, at = iso(now);
    max = Math.trunc(Number(max));
    const wanted = ["open", ...OFFICIAL_STATES].filter((state) => states.includes(state));
    if (!Number.isSafeInteger(max) || max <= 0 || !wanted.length) return [];
    const selected = producers === null ? null : Array.isArray(producers)
      ? producers.filter(p => typeof p === "string" && !p.includes("\0")) : [];
    if (selected && !selected.length) return [];
    const openCut = wanted.includes("open") ? await openCutIndexes(db) : null;
    // EACH WHITELISTED STATE HAS ITS OWN LIMITED CANDIDATE READ. A bound state
    // array lets a generic prepared plan scan and sort the whole table. Limits
    // are safe integers in the SQL so that plan knows the candidate budget.
    // Spare candidates cover held rows; the lock rechecks eligibility.
    const stateOf = state => {
      if (state === "spot") return "q.state = 'spot' AND (q.fact_engine IS NULL OR q.fact_engine = ?4::text)";
      return `q.state = '${state}'${state === "open" ? " AND q.due_at < ?3::text" : ""}`;
    };
    const blocked = Object.keys(verbs).filter(verb => verbs[verb].official_producers
      && !verbs[verb].official_producers.some(p => selected?.includes(p)));
    // Producer constants let generic plans seek a sparse producer's demands;
    // a parameter's average selectivity can walk every overdue question.
    const literal = (text) => `E'${text.replaceAll("\\", "\\\\").replaceAll("'", "''")}'::text`;
    const selectedLiterals = selected ? selected.map(literal).join(", ") : "";
    const producer = selected ? `EXISTS (SELECT 1 FROM relation_task_consumers d WHERE d.question = q.id
              AND d.producer IN (${selectedLiterals}))` : "TRUE";
    // Read each question's answers before filtering its engine: a new engine
    // absent from statistics can otherwise read the closed field per candidate.
    const capabilities=Array.isArray(w.capabilities)?w.capabilities:[];
    const capable=capabilities.length ? `q.required_capability IN (${capabilities.map(literal).join(',')})` : 'FALSE';
    const takeable = `(q.required_engine IS NULL OR q.required_engine = ?4::text)
            AND (q.required_capability IS NULL OR ${capable}) AND q.verb NOT IN (SELECT value FROM jsonb_array_elements_text((?5::text)::jsonb))
            AND (q.lease_until IS NULL OR q.lease_until < ?3::text)
            AND compute_order_stock_dispatchable(q.task_id,q.zone)
            AND ${producer}
            AND NOT EXISTS (SELECT 1 FROM (SELECT a.device, a.engine FROM state_compute_candidate_answers a
              WHERE a.question = q.id OFFSET 0) a WHERE a.device = ?2::text AND a.engine = ?4::text)`;
    const take = async (n) => {
      const zoneExpr = "coalesce(guard.zone,factory_default_zone(guard.producer))";
      const posExpr = "coalesce(guard.zone_position,guard.task_id)";
      const fields = `guard.id,${zoneExpr} AS zone,${posExpr} AS position`;
      const limited = (state, metadata) => `(SELECT q.id FROM (${metadata} ORDER BY zone,position,id OFFSET 0) ordered
          CROSS JOIN LATERAL(SELECT q.id FROM state_compute_work q WHERE q.id=ordered.id AND ${stateOf(state)} AND ${takeable} OFFSET 0) q
          ORDER BY ordered.zone,ordered.position,ordered.id LIMIT ${n * CLAIM_SPARE})`;
      const scan=(state,from,range)=>{
        const raw=from.replaceAll('state_compute_work','state_compute_scheduling').replaceAll(' q',' guard');
        const terms=text=>text.replaceAll('q.zone_position',posExpr)
          .replaceAll('q.zone',zoneExpr).replaceAll('q.','guard.');
        const common=`${terms(stateOf(state))} AND ${terms(range)}`;
        if(!selected)return limited(state,`SELECT ${fields} FROM ${raw} WHERE ${common}`);
        return `(${limited(state,`SELECT ${fields} FROM ${raw} WHERE ${common} AND (SELECT dense FROM producer_density)`)}
          UNION ALL ${limited(state,`SELECT DISTINCT ${fields} FROM producer_heads h CROSS JOIN LATERAL(SELECT guard.* FROM ${raw}
            WHERE guard.id=h.question AND ${common} OFFSET 0) guard WHERE NOT (SELECT dense FROM producer_density)`)})`;
      };
      const boundary='(SELECT keep_zone,keep_position,keep_id FROM order_cut)';
      const denseFilter = selected ? " AND (SELECT dense FROM producer_density)" : "";
      const sparseOpen = () => limited("open", `SELECT DISTINCT ${fields} FROM producer_heads h CROSS JOIN LATERAL(
        SELECT guard.* FROM state_compute_scheduling guard
        WHERE guard.id=h.question AND guard.state='open' AND guard.due_at < ?3::text OFFSET 0) guard
        WHERE NOT (SELECT dense FROM producer_density)`);
      const preCutBranches = (cutoff) => [
        limited("open", `SELECT ${fields} FROM state_compute_scheduling guard
          WHERE guard.state='open' AND guard.task_id<=${cutoff} AND guard.due_at < ?3::text
            AND (${zoneExpr},${posExpr},guard.id)<=${boundary}${denseFilter}`),
        limited("open", `SELECT ${fields} FROM compute_order_cut_protections() p
          JOIN state_compute_scheduling guard ON guard.id=p.question AND guard.state='open' AND guard.task_id<=${cutoff}
          WHERE p.cut_id=(SELECT id FROM order_cut) AND guard.due_at < ?3::text
            AND (${zoneExpr},${posExpr},guard.id)>${boundary}${denseFilter}`),
      ];
      const useStockDue = !!(openCut && openCut.stockDue);
      const useStockZone = !!(openCut && !openCut.stockDue && openCut.stockZone);
      const openBranches = () => {
        if (useStockDue) {
          return [
            ...preCutBranches(openCut.cutoff),
            limited("open", "SELECT id,zone,position FROM post_cut_candidates"),
            ...(selected ? [sparseOpen()] : []),
          ];
        }
        if (useStockZone) {
          return [
            ...preCutBranches(openCut.cutoff),
            limited("open", `SELECT ${fields} FROM state_compute_scheduling guard
              WHERE guard.state='open' AND guard.task_id>${openCut.cutoff} AND guard.due_at < ?3::text${denseFilter}`),
            ...(selected ? [sparseOpen()] : []),
          ];
        }
        return [
          scan("open",'state_compute_work q','NOT EXISTS(SELECT 1 FROM order_cut)'),
          scan("open",'state_compute_work q',`EXISTS(SELECT 1 FROM order_cut) AND (q.zone,q.zone_position,q.id)<=${boundary}`),
          scan("open",'entity_compute_tasks t CROSS JOIN LATERAL(SELECT * FROM state_compute_work WHERE id=t.computation OFFSET 0) q',
            `t.id>(SELECT task_cutoff FROM order_cut) AND q.task_id=t.id AND (q.zone,q.zone_position,q.id)>${boundary}`),
          scan("open",'compute_order_cut_protections() p CROSS JOIN LATERAL(SELECT * FROM state_compute_work WHERE id=p.question OFFSET 0) q',
            `p.cut_id=(SELECT id FROM order_cut) AND q.task_id<=(SELECT task_cutoff FROM order_cut) AND (q.zone,q.zone_position,q.id)>${boundary}`),
        ];
      };
      const candidates = wanted.flatMap(state => state === "open" ? openBranches() : [scan(state, "state_compute_work q", "TRUE")]).join(" UNION ALL ");
      // A bounded index probe chooses complete sparse keys or correlated dense lookups.
      // Both paths apply the same eligibility and FIFO before their candidate limit.
      const sources = selected ? `producer_heads AS MATERIALIZED(SELECT question FROM relation_task_consumers WHERE producer IN (${selectedLiterals}) LIMIT 33),
        producer_density AS MATERIALIZED(SELECT count(*)>32 AS dense FROM producer_heads),` : "";
      let postCutCtes = "";
      if (useStockDue) {
        // Page post-cut overdue rows in bounded slices along compute_scheduling_stock_epoch_due
        // so Zone 1 bulk orders do not force per-row consumer lookups across unrelated producers.
        const postCutFilter = [
          "(b.required_engine IS NULL OR b.required_engine = ?4::text)",
          `(b.required_capability IS NULL OR ${capable.replaceAll("q.", "b.")})`,
          "b.verb NOT IN (SELECT value FROM jsonb_array_elements_text((?5::text)::jsonb))",
          "(b.lease_until IS NULL OR b.lease_until < ?3::text)",
          ...(selected ? [`(b.producer IN (${selectedLiterals}) OR b.producer = '' OR b.zone = 0)`] : []),
        ].join(" AND ");
        const denseGate = selected ? "WHERE (SELECT dense FROM producer_density)" : "";
        const duePages = (alias, waits) => `${alias}(d,i,rows) AS (
          SELECT ''::text COLLATE "C",''::text COLLATE "C",'[]'::jsonb
          UNION ALL
          SELECT p.d,p.i,p.rows FROM ${alias} cur CROSS JOIN LATERAL (
            WITH batch AS MATERIALIZED (
              SELECT s.due_at,s.id,coalesce(s.zone,factory_default_zone(s.producer)) AS zone,
                coalesce(s.zone_position,s.task_id) AS position,
                s.producer,s.lease_until,s.required_engine,s.required_capability,s.verb
              FROM state_compute_scheduling s
              WHERE s.state='open' AND s.task_id>${openCut.cutoff} AND s.waits=${waits}
                AND s.due_at < ?3::text AND (s.due_at,s.id)>(cur.d,cur.i)
              ORDER BY s.due_at,s.id LIMIT 8192
            ),
            tail AS (SELECT due_at,id FROM batch ORDER BY due_at DESC,id DESC LIMIT 1)
            SELECT t.due_at AS d,t.id AS i,
              coalesce((SELECT jsonb_agg(jsonb_build_object('id',b.id,'zone',b.zone,'position',b.position))
                FROM batch b WHERE ${postCutFilter}),'[]'::jsonb) AS rows
            FROM tail t
          ) p ${denseGate}
        )`;
        postCutCtes = `${duePages("post_cut_w1", 1)},${duePages("post_cut_w0", 0)},
          post_cut_candidates AS (SELECT r.id,r.zone,r.position FROM (SELECT rows FROM post_cut_w1 UNION ALL SELECT rows FROM post_cut_w0) p,
            jsonb_to_recordset(p.rows) AS r(id text,zone bigint,position bigint)),`;
      }
      const stmt = db.prepare(`WITH ${useStockDue ? "RECURSIVE " : ""}${sources} order_cut AS MATERIALIZED(SELECT * FROM compute_order_cut()),${postCutCtes}c AS MATERIALIZED (${candidates}),ordered_candidates AS MATERIALIZED(SELECT DISTINCT id FROM c ORDER BY id)
        UPDATE state_compute_work SET lease = replace(gen_random_uuid()::text, '-', ''), lease_until = ?1::text, leased_to = ?2::text, leased_at = NULL
        WHERE id IN (SELECT q.id FROM ordered_candidates candidate CROSS JOIN LATERAL(
          SELECT q.id,q.zone,q.zone_position FROM state_compute_work q WHERE q.id=candidate.id
            AND (${wanted.map((state) => `(${stateOf(state)})`).join(" OR ")}) AND ${takeable}
            FOR UPDATE OF q SKIP LOCKED) q ORDER BY q.zone,q.zone_position,q.id LIMIT ${n})
        RETURNING id, task_id, verb, request, state, lease, waits, due_at, zone, zone_position::text AS position`)
        .bind(iso(now + lease_ms), w.device, at, engine, JSON.stringify(blocked));
      if (openCut && typeof db.batch === "function") {
        const [, taken] = await db.batch([db.prepare("SET LOCAL jit = off"), stmt]);
        return taken;
      }
      return stmt.all();
    };
    // AN OPEN ROW NOBODY OWES ANY MORE is withdrawn where it is found and the
    // claim picks again (`PICK_ROUNDS`), as a pack does.
    const results = [];
    for (let round = 0; round < PICK_ROUNDS && results.length < max; round++) {
      const { results: got } = await take(max - results.length);
      if (!got.length) break;
      const opened = got.filter((q) => q.state === "open").map((q) => q.id);
      const { results: live } = opened.length ? await db.prepare(`SELECT question, producer, ref, payload FROM relation_task_consumers
          WHERE question IN ${listOf(db, "?")} AND state = 'live' ORDER BY question, producer, ref`).bind(JSON.stringify(opened)).all() : { results: [] };
      const owed = await sift(env, live.map((x) => ({ ...x, payload: JSON.parse(x.payload) })));
      const gone = opened.filter((id) => !owed.some((x) => x.question === id));
      if (gone.length) {
        await db.prepare(`UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL
            WHERE ${inIdOrder(`id IN ${listOf(db, "?")} AND leased_to = ?`)}`).bind(JSON.stringify(gone), w.device).run();
        await restateAll(db, gone);
      }
      results.push(...got.filter((q) => !gone.includes(q.id)));
      if (!gone.length) break;
    }
    if (!results.length) return [];
    // IN THE ORDER IT WAS CHOSEN: an UPDATE returns its rows in none.
    for (const q of results) q.dispatch_order = dispatchOrder(q.zone, false, q.position, q.id);
    results.sort(compareDispatch);
    // A SPOT NOBODY ASKS FOR ANY MORE still owes its volunteers a verdict, so it
    // comes with its withdrawn demands: without one it is claimed, skipped and
    // released forever, ahead of every question behind it.
    const { results: ds } = await db.prepare(
      `SELECT question, producer, ref, payload, state FROM relation_task_consumers WHERE question IN ${listOf(db, "?")}
        ORDER BY state = 'live' DESC, state <> 'withdrawn' DESC, producer, ref`)
      .bind(JSON.stringify(results.map((q) => q.id))).all();
    return results.map((q) => {
      const mine = ds.filter((d) => d.question === q.id);
      const kept = mine.some((d) => d.state !== "withdrawn") ? mine.filter((d) => d.state !== "withdrawn") : mine;
      return { question: q.id, task_id: q.task_id, verb: q.verb, state: q.state, lease: q.lease, request: JSON.parse(q.request),
        demands: kept.map((d) => ({ producer: d.producer, ref: d.ref, state: d.state, payload: JSON.parse(d.payload) })) };
    });
  }


  const releaseAllOf = (env, device, now = Date.now()) => env.LIBRARY.prepare(
    `UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL WHERE ${inIdOrder("leased_to = ? AND lease_until > ?")}`).bind(device, iso(now));
  const headOf = (env, w, engine, now = Date.now(), d = DIAL_DEFAULTS, pack = false) => env.LIBRARY.prepare(pack ? PACK_HEAD : HEAD)
    .bind(...eligibleArgs(w, engine, iso(now), d), ...(pack ? [PACKABLE] : []));
  const packable = (q) => !q.waits && !!(verbs[q.verb] || {}).pack;

  const HEAD = `SELECT * FROM factory_head(?1::text, ?2::bigint, ?3::bigint, ?4::text, ?5::text, ?6::text, ?7::text, ?8::text,
    ?9::bigint, ?10::bigint, ?11::text)`;
  const CLAIM_HEAD = HEAD.replace("SELECT *", "SELECT h.*,factory_current_review(h.id,?4::text) AS review") + " h";
  const PACK_HEAD = HEAD.replace(/\)$/, ', ?12::text)');
  function eligibleArgs(w, engine, at, d = DIAL_DEFAULTS) {
    return [at, w.official ? 1 : 0, w.lanes ?? 1, engine, JSON.stringify(w.siblings || [w.device]), w.owner || w.device, w.net || "", w.before ?? null,
      ceilingS(d.row_ceiling_ms), ceilingS(d.settle_grace_ms), JSON.stringify(OFFICIAL_STATES)];
  }


  return { next, nextPack, renew, renewRow, renewMany, release, releaseAll, releaseUnnamedOf, refuseRows, claim, releaseAllOf, headOf, packable };
}
