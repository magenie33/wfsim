// SPDX-License-Identifier: AGPL-3.0-or-later
// The review sample is what makes the anonymous and real-rank behaviour
// checkable in the demo: half of the Volunteer fixtures are anonymous, so
// only named rows get ids/series and their leaderboard ranks have gaps.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const sample = JSON.parse(readFileSync(fileURLToPath(new URL("../data/sample.json", import.meta.url)), "utf8"));

test("the sample switches half its fixtures to anonymous-only", () => {
    assert.equal(Object.keys(sample.names).length, 20, "20 Volunteer fixtures stay named");
    assert.equal(Object.keys(sample.idMap).length, 20, "anonymous fixtures have no id mapping");
    assert.equal(sample.entries.length, 720);
    for (const e of sample.entries) {
        assert.equal(e.i.length, 20, "only the named rows are recorded per person");
        for (const f of ["p", "w", "r", "ra", "rw", "rm"]) {
            assert.equal(e[f].length, e.i.length, f + " aligns with the named rows");
        }
        assert.equal(new Set(e.i).size, e.i.length, "no duplicate named ids in a snapshot");
        for (const id of e.i) assert.ok(sample.names[id], "every recorded id has a public name");
        for (const f of ["ra", "rw", "rm"]) {
            assert.equal(new Set(e[f]).size, e[f].length, f + " has no duplicate ranks");
            const ranks = e[f].slice().sort((a, b) => a - b);
            assert.ok(ranks.some((r, k) => k > 0 && r > ranks[k - 1] + 1),
                f + " keeps the gaps left by anonymous rows");
        }
    }
});
