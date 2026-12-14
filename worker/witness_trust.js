// SPDX-License-Identifier: AGPL-3.0-or-later
// Device links constrain independent proofs. Only ownership intervals assign points.
import { independent } from "./task_contract.js";
import { iso } from "./instant.js";

// Only the owners at credit time can collapse a published proof. Later
// transfers affect future eligibility without rewriting a previous holder.
async function creditOwners(accounts, proofs) {
  const devices = [...new Set(proofs.flatMap(p => p.witnesses.map(w => w.device)))];
  if (!devices.length) return;
  const { results } = await accounts.prepare(`SELECT verifier,account,from_hour,until_hour
    FROM record_compute_device_ownership_intervals WHERE account IS NOT NULL AND
      verifier IN (SELECT jsonb_array_elements_text((?::text)::jsonb))`).bind(JSON.stringify(devices)).all();
  const spans = new Map();
  for (const row of results) {
    if (!spans.has(row.verifier)) spans.set(row.verifier, []);
    spans.get(row.verifier).push(row);
  }
  for (const p of proofs) for (const w of p.witnesses) {
    const hour = w.credited_at.slice(0, 13);
    const link = spans.get(w.device)?.find(r => r.from_hour <= hour && (!r.until_hour || hour < r.until_hour));
    if (link) w.groups = [link.account];
  }
}

// Board signatures outlive answer detail. Scan the current selection by its
// device index and send only lost quorums through ordinary independent repair.
async function reviewBoardClaims(env, jobs, now, repair) {
  const pages = new Map(), size = 250;
  for (const job of jobs) {
    if (!job.board_cursor) continue;
    const cursor = JSON.parse(job.board_cursor);
    const { results } = await env.LIBRARY.prepare(`WITH mine AS MATERIALIZED (
        SELECT identity,ruler,mode,measured_at FROM relation_measurement_witnesses
        WHERE device=?1::text AND measured_at>=?2::text
          AND (measured_at,identity,ruler,mode)<(?3::text,?4::text,?5::text,?6::text)
        ORDER BY measured_at DESC,identity DESC,ruler DESC,mode DESC LIMIT ?7::bigint)
      SELECT m.*,p.witnesses FROM mine m CROSS JOIN LATERAL (
        SELECT json_agg(json_build_object('device',w.device,'owner',w.owner,'official',w.official,
          'credited_at',w.credited_at)) witnesses FROM relation_measurement_witnesses w
        WHERE (w.identity,w.ruler,w.mode,w.measured_at)=(m.identity,m.ruler,m.mode,m.measured_at)
      ) p ORDER BY m.measured_at DESC,m.identity DESC,m.ruler DESC,m.mode DESC`)
      .bind(job.verifier, iso(now - 30 * 86400000), ...cursor, size).all();
    pages.set(job.generation, results);
  }
  const proofs = [...pages.values()].flat().filter(r => r.witnesses?.length >= 2 && !r.witnesses.some(w => w.official));
  await creditOwners(env.ACCOUNTS, proofs);
  const next = new Map(), seen = new Set();
  for (const [id, page] of pages) {
    let cursor = null, processed = 0;
    for (const row of page) {
      const { identity, ruler, mode, measured_at, witnesses } = row;
      if (witnesses?.length >= 2 && !witnesses.some(w => w.official) && independent(witnesses).length < 2) {
        const key = JSON.stringify([identity, ruler, mode, measured_at]);
        if (!seen.has(key)) {
          if (seen.size >= 4) break;
          await repair({ identity, ruler, mode, measured_at, reason: 'independent witness review ' + measured_at });
          seen.add(key);
        }
      }
      cursor = JSON.stringify([measured_at, identity, ruler, mode]);
      processed++;
    }
    const complete = processed === page.length && page.length < size;
    next.set(id, complete ? null : cursor ?? jobs.find(j => j.generation === id).board_cursor);
  }
  return next;
}

// Revisit retained rounds after claims. Only an active, still-selected proof
// can enter official review. Replaying a page cannot mint or remove credit.
export async function reviewClaims(env, now = Date.now(), repair = null) {
  const accounts = env.ACCOUNTS, db = env.LIBRARY;
  if (!accounts || !db) return 0;
  const at = iso(now);
  await accounts.prepare("DELETE FROM state_recent_witness_links WHERE expires_at<=?::timestamptz").bind(at).run();
  const { results: jobs } = await accounts.prepare(`SELECT verifier,generation,cursor_at,cursor_id,board_cursor
    FROM state_witness_claim_audits WHERE due_at<=?::timestamptz ORDER BY due_at,verifier LIMIT 8`).bind(at).all();
  if (!jobs.length) return 0;
  if (!repair) throw new Error("a board review handler is required");
  const board = await reviewBoardClaims(env, jobs, now, repair);
  const size = 500;
  const { results: page } = await db.prepare(`WITH answers AS MATERIALIZED (
    SELECT j.generation,a.* FROM jsonb_to_recordset((?1::text)::jsonb)
      j(verifier text,generation bigint,cursor_at text,cursor_id bigint)
    CROSS JOIN LATERAL (
      SELECT a.at,a.id,a.task_id,a.question FROM record_candidate_answers a
      WHERE a.device=j.verifier COLLATE "C" AND (a.at,a.id)<(j.cursor_at COLLATE "C",j.cursor_id)
        AND a.at>=?2::text AND a.official=0 AND a.void=0
      ORDER BY a.at DESC,a.id DESC LIMIT ?3::bigint
    ) a)
    SELECT a.*,s.result_id,s.needs,p.witnesses FROM answers a
    LEFT JOIN state_compute_scheduling s ON s.id=a.question AND s.task_id=a.task_id AND s.state='fact'
    LEFT JOIN record_compute_result_proofs p ON p.result_id=s.result_id
    ORDER BY a.generation,a.at DESC,a.id DESC`).bind(JSON.stringify(jobs), iso(now - 30 * 86400000), size).all();
  const proofs = new Map();
  for (const row of page) {
    if (!row.witnesses || proofs.has(row.result_id)) continue;
    const witnesses = JSON.parse(row.witnesses);
    if (!witnesses.length || witnesses.some(w => w.official)) continue;
    proofs.set(row.result_id, { question: row.question, task: row.task_id, result: row.result_id, needs: row.needs || 2, witnesses });
  }
  const all = [...proofs.values()];
  await creditOwners(accounts, all);
  const conflicts = all.filter(p => p.witnesses.length >= p.needs && independent(p.witnesses).length < p.needs)
    .map(({ question, task, result }) => ({ question, task, result }));
  let reviewed = 0;
  if (conflicts.length) {
    const { results } = await db.prepare(`UPDATE state_compute_scheduling s SET state='spot'
      FROM jsonb_to_recordset((?::text)::jsonb) x(question text,task bigint,result bigint)
      WHERE s.id=x.question AND s.task_id=x.task AND s.result_id=x.result AND s.state='fact'
      RETURNING 1`).bind(JSON.stringify(conflicts)).all();
    reviewed = results.length;
  }
  await accounts.batch(jobs.map(job => {
    const rows = page.filter(r => r.generation === job.generation);
    const boardCursor = board.get(job.generation) ?? null;
    if (rows.length < size && !boardCursor)
      return accounts.prepare("DELETE FROM state_witness_claim_audits WHERE verifier=? AND generation=?")
        .bind(job.verifier, job.generation);
    const last = rows.length < size ? { at: "", id: 0 } : rows.at(-1);
    return accounts.prepare(`UPDATE state_witness_claim_audits SET due_at=?,cursor_at=?,cursor_id=?,board_cursor=?
      WHERE verifier=? AND generation=? AND cursor_at=? AND cursor_id=? AND board_cursor IS NOT DISTINCT FROM ?::text`)
      .bind(at, last.at, last.id, boardCursor, job.verifier, job.generation, job.cursor_at, job.cursor_id, job.board_cursor);
  }));
  return reviewed;
}
