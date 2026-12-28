// SPDX-License-Identifier: AGPL-3.0-or-later
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { captureBoardBuilds } from './board_coverage_gaps.mjs';
import { requestedPlan } from './board_requested_intake.mjs';
import { prepareIntakeBuild } from './build_batches.mjs';
import { close, query } from './db.mjs';
import { DIAL_DEFAULTS } from '../worker/dials.js';
import { DEADLINE_MS, REFRESH_WITHIN_MS } from '../worker/deadlines.js';

const DAY_MS = 86_400_000;
export const REFRESH_ZONE = 22;
const PAGE = 64;
const REASON = 'periodic board refresh';

export function refreshCutoff(now, days = REFRESH_WITHIN_MS / DAY_MS) {
  if (!Number.isSafeInteger(days) || days <= 0 || !Number.isFinite(now))
    throw Error('the board refresh age must be a positive number of whole days');
  return new Date(now - days * DAY_MS).toISOString();
}

const HIGH_WATER = 5000;
const GATE = `SELECT CASE
  WHEN EXISTS(SELECT 1 FROM state_task_pipeline_controls WHERE name='admission' AND paused) THEN 'paused'
  WHEN coalesce((SELECT value FROM state_factory_parameters WHERE name='board_admission'),${DIAL_DEFAULTS.board_admission})<>1 THEN 'board-disabled'
  WHEN EXISTS(SELECT 1 FROM state_build_effective_admission_work WHERE NOT family LIMIT 1 OFFSET (?::bigint-1)) THEN 'backlog'
  END AS reason`;

async function gate(read, highWater) {
  const [row] = await read(GATE, [highWater]);
  return row.reason;
}

export async function refreshPage({ read, capture, admit, cutoff, after = ['', '', '', ''], now = Date.now(), limit = PAGE, highWater = HIGH_WATER, expired = () => false }) {
  const stopped = reason => ({ reason, scanned: 0, asked: 0, refused: 0 });
  const reason = await gate(read, highWater);
  if (reason || expired()) return stopped(reason || 'time-limit');
  const rows = await read('SELECT * FROM board_periodic_refresh_candidates(?::text,?::text,?::text,?::text,?::text,?::bigint)', [cutoff, ...after, limit]);
  if (!rows.length) return { after: null, scanned: 0, asked: 0, refused: 0 };

  if (expired()) return stopped('time-limit');
  const builds = new Map(rows.map(row => [row.identity, { id: row.identity, at: row.at, record: row.record }]));
  const captured = new Map((await capture([...builds.values()])).map(build => [build.id, build]));
  const plans = [];
  let refused = 0;
  for (const row of rows) {
    const build = captured.get(row.identity);
    if (!build || !build.flow?.nodes?.some(node => node.kind === 'measure'
        && node.identity === row.identity && node.ruler === row.ruler && node.mode === row.mode)) {
      refused++;
      continue;
    }
    const plan = requestedPlan(build, { kind: 'refresh', ruler: row.ruler, mode: row.mode });
    const source = row.source_id;
    plan.initiator = 'system';
    plan.zone = REFRESH_ZONE;
    plan.from = [source + '|' + row.identity];
    plan.observation = null;
    plan.system_source = { id: source, reason: REASON, measured_at: row.finished_at };
    plan.deadlines = { ...plan.deadlines, system: new Date(now + DEADLINE_MS.refresh).toISOString() };
    plans.push(await prepareIntakeBuild(plan));
  }
  // Recheck the captured baseline before durable admission. Expansion also
  // rechecks it if another calculation lands while the workflow is waiting.
  if (expired()) return stopped('time-limit');
  // Recheck in the write statement after the native capture and plan preparation.
  const [result] = plans.length ? await admit(`WITH guard AS MATERIALIZED (${GATE})
    SELECT reason, CASE WHEN reason IS NULL THEN board_periodic_refresh_admit(?::text) ELSE 0 END AS asked FROM guard`,
    [highWater, JSON.stringify(plans)]) : [{ asked: 0 }];
  if (result.reason) return stopped(result.reason);
  const last = rows.at(-1);
  const key = [last.finished_at,last.identity,last.ruler,last.mode];
  return { key, after: rows.length === limit ? key : null,
    scanned: rows.length, asked: Number(result.asked), refused };
}

export async function refreshBoard({ binary, days, now = Date.now(), read = query, admit = query,
  capture = rows => captureBoardBuilds(binary, rows), clock = () => performance.now(),
  maxPages = 32, maxAsked = 512, maxMs = 480_000, highWater = HIGH_WATER, cursor, log = () => {} }) {
  const start = clock();
  const expired = () => clock() - start >= maxMs;
  const cutoff = refreshCutoff(now, days);
  const total = { cutoff, pages: 0, scanned: 0, asked: 0, refused: 0, cursor: null };
  if (cursor && cursor.days === days && cursor.cutoff <= cutoff && Array.isArray(cursor.after)
      && cursor.after.length === 4 && cursor.after.every(value => typeof value === 'string')) {
    total.cursor = cursor;
    total.cutoff = cursor.cutoff;
  }
  for (;;) {
    if (expired()) return { ...total, reason: 'time-limit' };
    if (total.pages >= maxPages) return { ...total, reason: 'page-limit' };
    if (total.asked >= maxAsked) return { ...total, reason: 'row-limit' };
    const tick = clock();
    const result = await refreshPage({ cutoff: total.cutoff, now, after: total.cursor?.after, read, admit, capture,
      expired, highWater, limit: Math.min(PAGE, maxAsked - total.asked) });
    if (result.reason) return { ...total, reason: result.reason };
    for (const key of ['scanned','asked','refused']) total[key] += result[key];
    total.cursor = result.after ? { days, cutoff: total.cutoff, after: result.after } : null;
    log({ page: ++total.pages, scanned: result.scanned, asked: result.asked, refused: result.refused,
      elapsed_ms: Math.round(clock() - tick), last: result.key || null });
    if (!total.cursor) return { ...total, reason: 'complete' };
  }
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  try {
    const log = value => console.log(JSON.stringify(value));
    if (process.argv[2] === '--preflight') {
      const reason = await gate(query, HIGH_WATER);
      log({ reason: reason || 'ready' });
      if (process.env.GITHUB_OUTPUT) writeFileSync(process.env.GITHUB_OUTPUT, 'ready=' + !reason + '\n', { flag: 'a' });
    } else {
      const binary = process.argv[2] || 'target/release/wfsim-intake';
      const days = process.env.BOARD_REFRESH_DAYS ? Number(process.env.BOARD_REFRESH_DAYS) : undefined;
      const file = process.env.BOARD_REFRESH_CURSOR;
      const cursor = file && existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : null;
      const result = await refreshBoard({ binary, days, cursor, log });
      if (file) writeFileSync(file, JSON.stringify(result.cursor));
      log(result);
    }
  } finally {
    await close();
  }
}
