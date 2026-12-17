// SPDX-License-Identifier: AGPL-3.0-or-later
// Provenance follows the accepted witnesses; aggregate credit is settled independently.
import { iso } from "./instant.js";

export const CREDIT_KEEP_MS = 30 * 86_400_000;
export const COMPUTATION_KEEP_MS = 14 * 86_400_000;
export function uniqueWitnesses(witnesses) {
  const seen = new Set(), out = [];
  for (const w of [...(witnesses || [])].sort((a, b) =>
    (Number(a?.position) - Number(b?.position)) || String(a?.completed_at || "").localeCompare(String(b?.completed_at || "")))) {
    if (!w || (w.device != null && seen.has(w.device))) continue;
    if (w.device != null) seen.add(w.device);
    out.push({ ...w, position: out.length });
  }
  return out;
}
export function computationWrites(db, q, witnesses, engine, at) {
  const guard = "id=?1::text AND canon=?2::text AND fact_engine=?3::text AND fact_at=?4::text AND state IN ('fact','spot')";
  const writes = [];
  if (!["optimize", "optimize_report", "simulate_report"].includes(q.verb)) return writes;
  const cohort = uniqueWitnesses(witnesses);
  const completedAt = cohort.map(w => w.completed_at).sort().at(-1) || at;
  const request = typeof q.request === "string" ? JSON.parse(q.request) : q.request;
  const weaponId = request?.weapon || request?.request?.weapon || request?.context?.weapon;
  const weapon = /^[a-z0-9_]{1,100}$/.test(weaponId || "") ? weaponId : null;
  writes.push(db.prepare(`INSERT INTO state_public_computation_summaries (question,kind,engine,weapon,completed_at,expires_at)
    SELECT ?1::text,?5::text,?3::text,?6::text,?8::text,?7::text FROM state_compute_work WHERE ${guard}
    ON CONFLICT (question) DO UPDATE SET engine=excluded.engine,weapon=excluded.weapon,
      completed_at=excluded.completed_at,expires_at=excluded.expires_at`)
    .bind(q.id, q.canon, engine, at, q.verb === "simulate_report" ? "simulation" : "optimization", weapon, iso(Date.parse(completedAt) + COMPUTATION_KEEP_MS), completedAt),
  db.prepare(`DELETE FROM relation_computation_witnesses WHERE question=?1::text AND EXISTS (SELECT 1 FROM state_compute_work WHERE ${guard})`).bind(q.id, q.canon, engine, at),
  db.prepare(`INSERT INTO relation_computation_witnesses (question,owner,device,official,completed_at,credited_at,position)
    SELECT ?1::text,x.owner,x.device,x.official,x.completed_at,x.credited_at,x.position
      FROM jsonb_to_recordset((?5::text)::jsonb) x(owner text,device text,official bigint,completed_at text,credited_at text,position bigint)
      WHERE EXISTS (SELECT 1 FROM state_compute_work WHERE ${guard})
    ON CONFLICT DO NOTHING`).bind(q.id, q.canon, engine, at, JSON.stringify(cohort)));
  return writes;
}
// A fact can reach several producers. Its task and acceptance clock travel together.
export const measurementId = fact => fact.task_id == null ? null : String(fact.task_id) + ":" + fact.at;
export function scoreWitnessWrites(db, identity, ruler, mode, at, fact) {
  const id = measurementId(fact);
  if (!id) return [];
  return [db.prepare("SELECT apply_measurement_witnesses(?::text,?::text,?::text,?::text,?::text,?::text,(?::text)::jsonb)")
    .bind(identity, ruler, mode, at, id, fact.engine, JSON.stringify(uniqueWitnesses(fact.witnesses)))];
}
// The pace index bounds the sample even when no fresh community results exist.
export async function attributionAudit(db) {
  const { missing, invalid } = await db.prepare(`WITH sample AS MATERIALIZED (
    SELECT identity,ruler,mode,finished_at,measurement_id,measured_by
    FROM state_board_measurement_selection ORDER BY finished_at DESC LIMIT 200
  )
  SELECT count(*) FILTER (WHERE n=0) AS missing,
    count(*) FILTER (WHERE n>0 AND (positions<>n OR first_pos<>0 OR last_pos<>n-1)) AS invalid
  FROM sample s CROSS JOIN LATERAL (
    SELECT count(*) AS n,count(DISTINCT position) AS positions,min(position) AS first_pos,max(position) AS last_pos
    FROM relation_measurement_witnesses w WHERE (w.identity,w.ruler,w.mode,w.measured_at)=(s.identity,s.ruler,s.mode,s.finished_at)
  ) a WHERE s.measurement_id IS NOT NULL AND s.measured_by LIKE 'verified:%'`).first();
  return missing || invalid ? [{ kind: "measurement_attribution", missing, invalid }] : [];
}
export async function purgeComputationRecords(env, now = Date.now()) {
  const db = env.LIBRARY;
  if (!db) return;
  await db.prepare(`DELETE FROM record_recent_compute_credits WHERE answer_id IN (
    SELECT answer_id FROM record_recent_compute_credits WHERE credited_at<? ORDER BY credited_at LIMIT 20000)`)
    .bind(iso(now - CREDIT_KEEP_MS)).run();
  const { results } = await db.prepare(`SELECT question,completed_at FROM state_public_computation_summaries WHERE expires_at<=? ORDER BY expires_at LIMIT 1000`)
    .bind(iso(now)).all();
  if (!results.length) return;
  const expired = JSON.stringify(results);
  await db.batch([
    db.prepare(`SELECT id FROM state_compute_work WHERE id IN (SELECT x.question FROM jsonb_to_recordset((?::text)::jsonb) x(question text)) ORDER BY id FOR UPDATE`).bind(expired),
    db.prepare(`DELETE FROM state_public_computation_summaries r USING jsonb_to_recordset((?::text)::jsonb) x(question text,completed_at text)
      WHERE r.question=x.question AND r.completed_at=x.completed_at`).bind(expired),
    db.prepare(`DELETE FROM record_compute_result_proofs p USING entity_compute_results r,
      jsonb_to_recordset((?::text)::jsonb) x(question text)
      WHERE p.result_id=r.id AND r.computation=x.question
        AND NOT EXISTS(SELECT 1 FROM state_public_computation_summaries s WHERE s.question=x.question)`).bind(expired),
  ]);
}
