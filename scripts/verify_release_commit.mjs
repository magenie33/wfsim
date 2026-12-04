// SPDX-License-Identifier: AGPL-3.0-or-later
// Validate the generated commit through ordinary CI before moving a protected main.
import { execFileSync } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { trustedRun } from './ci_runs.mjs';

const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim();
const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8', timeout: 60_000 }).trim();
const repository = process.env.GITHUB_REPOSITORY;
const sha = git('rev-parse', 'HEAD');
const parent = git('rev-parse', 'HEAD^');
const id = process.env.GITHUB_RUN_ID, attempt = process.env.GITHUB_RUN_ATTEMPT;
if (!repository || !/^\d+$/.test(id) || !/^\d+$/.test(attempt)) throw Error('Missing release workflow identity');
const branch = 'ship-ci/' + id + '-' + attempt + '-' + sha;
const workflow = JSON.parse(gh('api', 'repos/' + repository + '/actions/workflows/ci.yml')).id;
const changed = git('diff', '--name-only', parent, sha, '--', '.', ':!site', ':!desktop/payload', ':!mcp/engine.js');
if (changed) throw Error('Generated release contains source changes: ' + changed);
if (parent !== git('rev-parse', 'origin/main')) throw Error('Release candidate must follow the checked main head');

git('push', 'origin', sha + ':refs/heads/' + branch);
try {
  gh('workflow', 'run', 'ci.yml', '--repo', repository, '--ref', branch);
  const deadline = Date.now() + 45 * 60_000;
  let verified = false;
  while (Date.now() < deadline) {
    const query = 'repos/' + repository + '/actions/workflows/' + workflow +
      '/runs?event=workflow_dispatch&head_sha=' + sha + '&branch=' + encodeURIComponent(branch) + '&per_page=5';
    const run = JSON.parse(gh('api', query)).workflow_runs[0];
    if (run?.status === 'completed') {
      if (!trustedRun(run, { sha, repository, workflow })) throw Error('Release candidate CI failed: ' + run.html_url);
      const jobs = JSON.parse(gh('api', 'repos/' + repository + '/actions/runs/' + run.id + '/jobs?per_page=100')).jobs;
      if (!jobs.some(j => j.name === 'Validate CI proof' && j.conclusion === 'success')) throw Error('Missing CI proof on ' + sha);
      const statuses = JSON.parse(gh('api', 'repos/' + repository + '/commits/' + sha + '/status')).statuses;
      const gate = statuses.find(s => s.context === 'ci-required');
      if (gate?.state !== 'success' || gate.target_url !== run.html_url) throw Error('Missing required commit status from ' + run.html_url);
      console.log('Generated commit passed CI: ' + run.html_url);
      verified = true;
      break;
    }
    await delay(20_000);
  }
  if (!verified) throw Error('Timed out waiting for generated release CI');
} finally {
  git('push', '--force-with-lease=refs/heads/' + branch + ':' + sha, 'origin', ':refs/heads/' + branch);
}
