// SPDX-License-Identifier: AGPL-3.0-or-later
// Offline check for "cannot confirm current consent, hide first": a feed older
// than max(2 x sampleMs, 2 h) counts as stale, which hides every personal curve.
// `/api/curves` answers with no series while `meta.stale` is true, and shows the
// stored series again once the feed is fresh.
//
//   DC_DEMO=1 node --test server/tests/stale.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

process.env.DC_DEMO = "1";
process.env.DC_DATA = join(mkdtempSync(join(tmpdir(), "dc-stale-")), "state.json");

const require = createRequire(import.meta.url);
const core = require("../core.js");

test("a fresh copy with no fetch yet is stale", () => {
    core.resetHistory();
    assert.equal(core.state.lastSampleAt, 0);
    assert.equal(core.feedStale(), true);
});

test("an old feed is stale and a recent one is not", () => {
    core.resetHistory();
    core.state.lastSampleAt = Date.now() - 12 * 3600e3;
    assert.equal(core.feedStale(), true);

    core.state.lastSampleAt = Date.now() - 60e3;
    assert.equal(core.feedStale(), false);
});

test("the threshold is two hours or two sampling intervals, whichever is larger", () => {
    core.resetHistory();
    core.state.lastSampleAt = Date.now() - 3 * 3600e3;
    assert.equal(core.feedStale(), true, "past two hours is stale");
    core.state.lastSampleAt = Date.now() - 90 * 60e3;
    assert.equal(core.feedStale(), false, "inside the window is not stale");
});
