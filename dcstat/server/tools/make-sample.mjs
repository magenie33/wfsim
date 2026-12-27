// Generates server/data/sample.json: a synthetic 30-day history in the shape the
// service writes. No real names, profiles or points are reproduced.
//
// ONE SNAPSHOT PER SAMPLING INTERVAL. The service samples hourly by default and
// the page derives its time axis and growth rates from `meta.sampleMs`, so a
// sparser demo history renders as an empty chart. The output is deterministic:
// the same seed always writes the same bytes.
//
// Only publicly named contributors appear per person, matching the privacy rule:
// anonymous contributors are aggregated into `g` and never stored individually.
//
// Run: node server/tools/make-sample.mjs
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, "..", "data", "sample.json");

const SAMPLE_MS = 3_600_000;                   // the service's hourly interval
const SNAPSHOTS = 720;                         // 30 days of history
const END_T = Date.UTC(2026, 11, 14, 8, 0, 0); // fixed so the file stays reproducible
const VOLUNTEERS = 40;                         // fixtures before the anonymity split
const ANON = 120;                              // anonymous contributors, totals only
// Half the fixtures stay publicly named; the rest count only in the totals
// and in the leaderboard positions that leave the named ranks gapped.
const isNamed = id => id % 2 === 0;
const NAMED = [...Array(VOLUNTEERS).keys()].filter(isNamed);
const ANON_COUNT = ANON + VOLUNTEERS - NAMED.length;

// Deterministic pseudo-random so the sample is reproducible.
let seed = 20261213;
const rnd = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 0x100000000);

const names = {};
const idMap = {};
for (let id = 0; id < VOLUNTEERS; id += 1) {
  if (!isNamed(id)) continue;
  names[String(id)] = `Volunteer ${String(id + 1).padStart(2, "0")}`;
  idMap[`sample-${id}`] = id;
}

const score = Array.from({ length: VOLUNTEERS }, () => 500_000 + rnd() * 110_000_000);
// Earlier accounts climb harder, so the ranking has a shape to look at.
const rate = Array.from({ length: VOLUNTEERS }, (_, id) => Math.round(200 + (1 - id / VOLUNTEERS) * (3000 * rnd() + 2500)));
const energy = new Array(VOLUNTEERS).fill(1);
const week = new Array(VOLUNTEERS).fill(0);
const recent = new Array(VOLUNTEERS).fill(0);

const anonScore = Array.from({ length: ANON }, () => 300_000 + rnd() * 60_000_000);
const anonRate = Array.from({ length: ANON }, () => Math.round(150 + 1200 * rnd()));
const anonWeek = new Array(ANON).fill(0);
const anonRecent = new Array(ANON).fill(0);

const entries = [];
for (let n = 0; n < SNAPSHOTS; n += 1) {
  const t = END_T - (SNAPSHOTS - 1 - n) * SAMPLE_MS;
  for (let id = 0; id < VOLUNTEERS; id += 1) {
    energy[id] = Math.min(2.6, Math.max(0.25, energy[id] + (rnd() - 0.5) * 0.18));
    const gain = Math.round((rate[id] * energy[id] * (0.6 + rnd() * 0.8)) / 10) * 10;
    score[id] += gain;
    week[id] += gain;
    recent[id] += gain;
  }
  for (let id = 0; id < ANON; id += 1) {
    const gain = Math.round(anonRate[id] * (0.6 + rnd() * 0.8));
    anonScore[id] += gain;
    anonWeek[id] += gain;
    anonRecent[id] += gain;
  }

  const order = [...score.keys()].sort((a, b) => score[b] - score[a] || a - b);
  const namedOrder = order.filter(isNamed);
  const pv = score.map(Math.round), wv = week.map(Math.round), rv = recent.map(Math.round);
  const apv = anonScore.map(Math.round), awv = anonWeek.map(Math.round), arv = anonRecent.map(Math.round);
  // Actual leaderboard ranks include the anonymous rows, so named rows leave gaps.
  const rankByName = (namedVals, anonVals) => {
    const all = [];
    for (let id = 0; id < VOLUNTEERS; id += 1) all.push({ m: namedVals[id], p: pv[id], tie: id, named: id });
    for (let id = 0; id < ANON; id += 1) all.push({ m: anonVals[id], p: apv[id], tie: VOLUNTEERS + id, named: -1 });
    all.sort((a, b) => b.m - a.m || b.p - a.p || a.tie - b.tie);
    const map = new Array(VOLUNTEERS).fill(null);
    all.forEach((x, k) => { if (x.named >= 0) map[x.named] = k + 1; });
    return map;
  };
  const ra = rankByName(pv, apv);
  const rw = rankByName(wv, awv);
  const rm = rankByName(rv, arv);
  entries.push({
    t,
    p: namedOrder.map((id) => Math.round(score[id])),
    w: namedOrder.map((id) => Math.round(week[id])),
    r: namedOrder.map((id) => Math.round(recent[id])),
    i: namedOrder,
    ra: namedOrder.map((id) => ra[id]),
    rw: namedOrder.map((id) => rw[id]),
    rm: namedOrder.map((id) => rm[id]),
    g: {
      t: Math.round(score.reduce((s, v) => s + v, 0) + anonScore.reduce((s, v) => s + v, 0)),
      w: Math.round(week.reduce((s, v) => s + v, 0)),
      r: Math.round(recent.reduce((s, v) => s + v, 0)),
    },
  });
}

const payload = {
  v: 4,
  nextId: VOLUNTEERS,
  idMap,
  profiles: {},
  names,
  leftmarks: {},
  leftmarksAt: 0,
  logline: null,
  loglineAt: 0,
  entries,
  engineEvents: [],
  engineInfo: null,
  engineUpdatedAt: 0,
  lastSampleAt: entries.at(-1).t,
  upstreamAt: new Date(entries.at(-1).t).toISOString(),
  upstreamDay: new Date(entries.at(-1).t).toISOString().slice(0, 10),
  lastError: null,
};

writeFileSync(out, `${JSON.stringify(payload)}\n`, "utf8");
console.log(`wrote ${out}: ${entries.length} hourly samples, ${NAMED.length} named + ${ANON_COUNT} anonymous (totals only)`);
