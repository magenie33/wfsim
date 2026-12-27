// SPDX-License-Identifier: AGPL-3.0-or-later
// WFSim #46 final answer: publishing a name on the public ranking is the single
// consent switch. Every named row is recorded with no second opt-in, anonymous
// rows only land in the site totals, and switching back to anonymous drops the
// person's stored history on the next fetch.
//
//   DC_DEMO=1 node --test server/tests/published-name.test.mjs
import { beforeEach, test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

process.env.DC_DEMO = "1";
process.env.DC_DATA = join(mkdtempSync(join(tmpdir(), "dc-named-")), "state.json");

const require = createRequire(import.meta.url);
const core = require("../core.js");

let clock = Date.UTC(2026, 11, 14, 8, 0, 0);

const feed = rows => ({ at: new Date(clock).toISOString(), day: "2026-12-14", rankings: { all: rows } });

// The published feed carries no consent flag; a name is the whole signal.
const row = (key, points, extra = {}) => ({
    key,
    points,
    week: extra.week ?? points,
    recent: extra.recent ?? points,
    profile: extra.profile ?? null,
    name: extra.name ?? null
});

function sample(rows) {
    clock += 3600e3;
    return core.recordSnapshot(core.buildSnapshot(feed(rows)), { t: clock, forceNew: true });
}

beforeEach(() => {
    clock = Date.UTC(2026, 11, 14, 8, 0, 0);
    core.resetHistory();
});

test("every named row is recorded without a second opt-in", () => {
    sample([
        row("a", 100, { name: "Alice", profile: "1" }),
        row("b", 200, { name: "Bob", profile: "2" })
    ]);
    const entry = core.state.entries.at(-1);
    assert.deepEqual(entry.p, [200, 100], "named rows are stored by score");
    assert.deepEqual(entry.i, [0, 1], "every named row gets a stable id");
    assert.deepEqual(Object.values(core.state.names).sort(), ["Alice", "Bob"]);
});

test("anonymous rows count into the totals and store no personal point", () => {
    sample([
        row("a", 100, { name: "Alice", profile: "1" }),
        row("b", 900)
    ]);
    const entry = core.state.entries.at(-1);
    assert.deepEqual(entry.p, [100], "only the named row is stored per person");
    assert.equal(entry.i.length, 1);
    assert.equal(entry.g.t, 1000, "the anonymous points still count into the site total");
});

test("a snapshot of anonymous rows only still records the site total", () => {
    sample([row("b", 200), row("c", 300)]);
    const entry = core.state.entries.at(-1);
    assert.deepEqual(entry.p, []);
    assert.deepEqual(entry.i, []);
    assert.equal(entry.g.t, 500);
    assert.deepEqual(core.state.names, {});
    assert.deepEqual(core.state.idMap, {});
});

test("named rows store their actual leaderboard ranks, including anonymous positions", () => {
    clock += 3600e3;
    const snap = core.buildSnapshot({
        at: new Date(clock).toISOString(),
        day: "2026-12-14",
        rankings: {
            all: [row("a", 900, { name: "Alice" }), row("b", 800), row("c", 700, { name: "Carol" })],
            week: [row("c", 60, { name: "Carol" }), row("a", 20, { name: "Alice" }), row("d", 10)],
            recent: [row("b", 50), row("a", 40, { name: "Alice" }), row("c", 30, { name: "Carol" })]
        }
    });
    core.recordSnapshot(snap, { t: clock, forceNew: true });
    const entry = core.state.entries.at(-1);
    const idOf = name => Number(Object.keys(core.state.names).find(k => core.state.names[k] === name));
    const kA = entry.i.indexOf(idOf("Alice"));
    const kC = entry.i.indexOf(idOf("Carol"));
    assert.equal(entry.ra[kA], 1);
    assert.equal(entry.ra[kC], 3, "the anonymous second place leaves a rank gap");
    assert.equal(entry.rw[kA], 2);
    assert.equal(entry.rw[kC], 1);
    assert.equal(entry.rm[kA], 2);
    assert.equal(entry.rm[kC], 3);
});

test("switching back to anonymous drops the stored history", () => {
    sample([row("k1", 100, { name: "Ann", profile: "p1" })]);
    sample([row("k1", 140, { name: "Ann", profile: "p1" })]);
    assert.equal(core.state.entries.filter(e => e.p.length === 1).length, 2);

    sample([row("k1", 140, { profile: "p1" })]);
    assert.ok(core.state.entries.every(e => !e.i || e.i.length === 0), "per-person points are purged from history");
    assert.deepEqual(core.state.names, {}, "the stored name is purged");
    assert.deepEqual(core.state.profiles, {}, "the profile claim is purged");
    for (const e of core.state.entries) {
        for (const f of ["ra", "rw", "rm"]) {
            if (e[f]) assert.equal(e[f].length, e.i.length, "rank arrays follow the retired rows");
        }
    }
});

test("a named row missing from the next fetch is withdrawn and purged", () => {
    sample([row("k1", 100, { name: "Ann", profile: "p1" }), row("k2", 50, { name: "Bob", profile: "p2" })]);
    const annId = Object.keys(core.state.names).find(k => core.state.names[k] === "Ann");
    sample([row("k2", 60, { name: "Bob", profile: "p2" })]);
    assert.equal(core.state.names[annId], undefined, "the withdrawn name is gone");
    for (const e of core.state.entries) {
        assert.equal((e.i || []).includes(Number(annId)), false, "no trace of Ann remains in history");
    }
});

test("anonymous rows never bridge across a rotated key", () => {
    sample([row("k1", 100)]);
    // Same person, new UTC day, new key: the totals follow, no id does.
    sample([row("k2", 100)]);
    const entries = core.state.entries;
    assert.equal(entries.at(-1).p.length, 0);
    assert.equal(entries.at(-1).i.length, 0, "no anonymous id is allocated");
    assert.deepEqual(core.state.idMap, {}, "no anonymous key is remembered");
    assert.deepEqual(core.state.names, {});
});

test("an upstream outage keeps the last state and adds no snapshot", () => {
    sample([row("k1", 100, { name: "Ann", profile: "p1" })]);
    const entries = core.state.entries.length;

    assert.throws(() => core.buildSnapshot({ rankings: { all: [] } }), /rankings\.all/);
    const res = sample([row("k1", 0, { name: "Ann", profile: "p1" })]);
    assert.equal(res.skipped, "zero");
    assert.equal(core.state.entries.length, entries);
});

test("a returned name starts a fresh series with no back-fill", () => {
    sample([row("k1", 100, { name: "Ann", profile: "p1" })]);
    sample([row("k1", 140, { profile: "p1" })]);
    assert.deepEqual(core.state.names, {});

    sample([row("k1", 500, { name: "Ann", profile: "p1" })]);
    const perPerson = core.state.entries.filter(e => e.p.length === 1);
    assert.equal(perPerson.length, 1, "the fresh recording adds one point, the purged ones stay gone");
    assert.deepEqual(perPerson.at(-1).p, [500]);
    assert.deepEqual(core.state.names, { [perPerson.at(-1).i[0]]: "Ann" });
});
