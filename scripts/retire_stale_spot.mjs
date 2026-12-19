// SPDX-License-Identifier: AGPL-3.0-or-later
// Withdraw only the scheduling obligation. The selected result and its evidence
// stay attached to the same task. A renewed request opens a new task.
import { randomUUID } from "node:crypto";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import postgres from "./pg/node_modules/postgres/src/index.js";
import { pgDb, postgresClient, POSTGRES_OPTIONS } from "../worker/db.js";

const engineId = /^[0-9a-f]{12}$/;
const reason = "delivered spot check for a superseded engine";

async function servedEngine() {
  const response = await fetch("https://wfsim.app/release.json", {
    cache: "no-store", redirect: "error", signal: AbortSignal.timeout(5000),
  });
  if (!response.ok) throw Error("served release unavailable");
  return (await response.json()).engine;
}

function pageSql(apply) {
  // Page before checking deliveries. Lock only eligible scheduling rows, in
  // stable order, and derive the durable receipt from UPDATE RETURNING.
  return `WITH page AS MATERIALIZED (
    SELECT id,task_id,result_id FROM state_compute_scheduling
    WHERE state='spot' AND id>?1::text AND fact_engine<>?2::text
    ORDER BY id LIMIT ?3::bigint
  ), eligible AS MATERIALIZED (
    SELECT s.id,s.task_id,s.result_id,s.fact_engine FROM page p
    JOIN state_compute_scheduling s USING(id,task_id,result_id)
    WHERE s.state='spot' AND s.fact_engine<>?2::text
      AND (s.lease IS NULL OR s.lease_until<?4::text)
      AND (s.lease_prev IS NULL OR s.lease_prev_until<?4::text)
      AND EXISTS (SELECT 1 FROM relation_task_consumers d WHERE d.question=s.id
        AND d.state='served' AND d.served_at>=s.fact_at)
      AND NOT EXISTS (SELECT 1 FROM relation_task_consumers d WHERE d.question=s.id AND d.state='live')
      AND NOT EXISTS (SELECT 1 FROM state_pending_verifications v WHERE v.question=s.id)
      AND NOT EXISTS (SELECT 1 FROM record_compute_order_cancellations c
        WHERE c.question=s.id AND c.task_id=s.task_id AND c.cut_id=(SELECT id FROM compute_order_cut()))
      AND EXISTS (SELECT 1 FROM entity_compute_results r WHERE r.id=s.result_id AND r.task_id=s.task_id)
    ORDER BY s.id LIMIT ?5::bigint ${apply ? "FOR UPDATE OF s SKIP LOCKED" : ""}
  ), selected AS (
    ${apply ? `UPDATE state_compute_scheduling s SET state='withdrawn',withdrawn_at=?4::text,
      lease=NULL,leased_to=NULL,lease_until=NULL,lease_prev=NULL,leased_to_prev=NULL,lease_prev_until=NULL
      FROM eligible e WHERE (s.id,s.task_id,s.result_id)=(e.id,e.task_id,e.result_id)
        AND s.state='spot' AND s.fact_engine<>?2::text
      RETURNING s.id,s.task_id,s.result_id,s.fact_engine` : "SELECT * FROM eligible"}
  ), totals AS (
    SELECT count(*)::int AS n,coalesce((SELECT jsonb_object_agg(fact_engine,n)
      FROM (SELECT fact_engine,count(*) n FROM selected GROUP BY fact_engine) groups),'{}') AS engines
    FROM selected
  )${apply ? `, receipt AS (
    INSERT INTO state_factory_findings(kind,body,at)
    SELECT ?6::text,jsonb_build_object('operator',?7::text,'role',current_user,'reason',?8::text,
      'at',?4::text,'served_engine',?2::text,'count',n,'engines',engines,
      'items',(SELECT jsonb_agg(jsonb_build_array(id,task_id::text,result_id::text) ORDER BY id) FROM selected))::text,
      ?4::text FROM totals WHERE n>0
  )` : ""}
  SELECT (SELECT max(id) FROM page) cursor,(SELECT count(*)::int FROM page) scanned,n,engines FROM totals`;
}

export async function retireStaleSpot(db, args, served = servedEngine) {
  const { values } = parseArgs({ args, options: {
    apply: { type: "boolean" }, "dry-run": { type: "boolean" }, engine: { type: "string" },
    operator: { type: "string" }, batch: { type: "string", default: "100" }, limit: { type: "string", default: "1000" },
  } });
  const apply = values.apply === true, operator = values.operator?.trim(), engine = values.engine;
  if ((apply && (values["dry-run"] || !operator)) || !engineId.test(engine ?? ""))
    throw Error("expected --engine=<served engine> [--dry-run | --apply --operator=<name>]");
  const batch = Number(values.batch), limit = Number(values.limit);
  if (![batch, limit].every(n => Number.isSafeInteger(n) && n > 0) || batch > 1000)
    throw Error("positive integer --batch (max 1000) and --limit required");
  const run = "retire_stale_spot:" + randomUUID();
  const summary = { run, apply, engine, operator, reason, scanned: 0, count: 0, engines: Object.create(null) };
  let cursor = "", page = 0;
  while (summary.count < limit) {
    if (await served() !== engine) throw Error("served engine changed or unavailable: " + run);
    const params = [cursor, engine, batch, new Date().toISOString(), limit - summary.count];
    if (apply) params.push(run + ":" + ++page, operator, reason);
    const row = await db.prepare(pageSql(apply)).bind(...params).first();
    summary.scanned += row.scanned;
    summary.count += row.n;
    for (const [id, n] of Object.entries(row.engines)) summary.engines[id] = (summary.engines[id] ?? 0) + n;
    if (row.scanned < batch) break;
    cursor = row.cursor;
  }
  return summary;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { PG_URL, PG_SOCKET } = process.env;
  if (!PG_URL) throw Error("PG_URL is required");
  const client = postgresClient(postgres(PG_URL, { ...POSTGRES_OPTIONS, max: 1, prepare: false,
    ...(PG_SOCKET ? { host: PG_SOCKET } : {}),
    connection: { application_name: "retire_stale_spot", statement_timeout: 15000, lock_timeout: 1000 } }));
  try { console.log(JSON.stringify(await retireStaleSpot(pgDb(client), process.argv.slice(2)))); }
  finally { await client.end(); }
}
