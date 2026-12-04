// SPDX-License-Identifier: AGPL-3.0-or-later
// Archived scores retain the engine that measured them across later releases.
import { execFileSync } from "node:child_process";
import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { signedEngine } from "./signed_engine.mjs";
import { trustedRun } from "./ci_runs.mjs";

const engines = new Set();
const input = createReadStream(process.argv[2], "utf8");
for await (const line of createInterface({ input, crlfDelay: Infinity })) {
  if (!line.trim()) continue;
  const row = JSON.parse(line);
  if (row.retired_at) continue;
  const engine = /^(?:verified:)?([0-9a-f]{12})$/.exec(row.measured_by)?.[1];
  if (!engine) throw Error("Score has no verifiable engine identity");
  engines.add(engine);
}
const repo = process.env.GITHUB_REPOSITORY;
const api = path => JSON.parse(execFileSync("gh", ["api", "repos/" + repo + "/" + path], { encoding: "utf8" }));
const workflow = api("actions/workflows/ci.yml").id;
for (const engine of engines) {
  const manifest = await signedEngine(engine);
  const commit = /^([0-9a-f]{7,40})\+?$/.exec(manifest.commit)?.[1];
  if (!commit) throw Error("Engine has no source commit: " + engine);
  const sha = api("commits/" + commit).sha;
  if (!/^[0-9a-f]{40}$/.test(sha) || !sha.startsWith(commit)) throw Error("Unresolved source commit");
  if (manifest.ci && (manifest.ci.sha !== sha || !/^[1-9][0-9]*$/.test(manifest.ci.run))) {
    throw Error("Signed CI provenance differs from source: " + engine);
  }
  const runs = manifest.ci ? [api("actions/runs/" + manifest.ci.run)]
    : api("actions/workflows/" + workflow + "/runs?head_sha=" + sha + "&status=success&per_page=100").workflow_runs;
  const passed = runs.filter(run => trustedRun(run, { sha, repository: repo, workflow }));
  // 'test' may be skipped on a docs-only run.
  const tested = passed.some(run => {
    const jobs = api("actions/runs/" + run.id + "/jobs?per_page=100").jobs;
    const tests = jobs.filter(job => job.name === "test" || job.name.startsWith("test ("));
    return tests.length > 0 && tests.every(job => job.conclusion === "success");
  });
  if (!tested) throw Error("No successful engine test for " + engine + " at " + sha);
  console.log(engine, sha);
}
