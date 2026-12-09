// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { checkFastChanges, checkFastProof, FAST_JOBS, fastJobs, fastPageChecks, fastScope } from './ci_fast.mjs';

const base = 'a'.repeat(40), options = { base, verifiedBase: true, reason: 'bounded maintenance release' };
const paths = ['worker/pg/sync.sql', 'web/src/static/app/73-compute.js', 'cli/src/board/run.rs'];
const scope = fastScope(paths, options);
assert.deepEqual(scope.paths, [...paths].sort());
for (const path of ['engine/src/fight.rs', 'optimizer/src/lib.rs', 'data/weapons/torid.yaml',
  'worker/tasks.js', 'worker/pg/schema.sql', 'docs/CLIENTS.md', 'docs/measurements/M09.md', 'site/app.js'])
  assert.throws(() => fastScope([path], options));
for (const changed of [{ verifiedBase: false }, { force: true }, { hotfix: true }, { base: '' }, { reason: '' }])
  assert.throws(() => fastScope(paths, { ...options, ...changed }));
assert.throws(() => fastScope([], options));
const sponsor = ['web/src/static/app/16-support.js', 'web/src/static/app/12-views.js', 'web/src/static/style.css',
  'web/src/static/index.html', 'scripts/check_support.mjs', 'data/i18n/es/ui.yaml'];
assert.deepEqual(fastScope(sponsor, options).paths, [...sponsor].sort());
assert(fastScope(['docs/reuse/ja.html', 'scripts/mechanics_site.py', 'docs/mechanics/catalog.yaml'], options));
assert.throws(() => fastScope([...sponsor, 'engine/src/fight/melee.rs'], options));
assert.throws(() => fastScope(['data/i18n/es/names.yaml'], options));
assert.throws(() => fastScope(['worker/pages.js'], options));
const proof = { scope: 'fast', fast: scope, jobs: FAST_JOBS };
assert.deepEqual(checkFastProof(proof, paths), scope);
assert.throws(() => checkFastProof(proof, [...paths, 'worker/tasks.js']));
assert.throws(() => checkFastProof({ ...proof, fast: { ...scope, paths: [] } }, paths));
assert.throws(() => checkFastProof({ ...proof, jobs: FAST_JOBS.slice(1) }, paths));
const sql = 'outside;\nCREATE OR REPLACE FUNCTION factory_forget_codes() RETURNS bigint LANGUAGE sql AS $$ SELECT 1 $$;\n';
const fixture = (before, after) => args => args[1].startsWith(base + ':') ? before : after;
const installerPath = '.github/actions/site-tools/install.sh';
const installerScope = fastScope([installerPath, 'scripts/check_site_setup.mjs'], options);
const newInstaller = readFileSync(installerPath, 'utf8');
const oldInstaller = newInstaller
  .replace('against an independent signed Ubuntu mirror', 'against the official archive')
  .replace("lambda m: 'https://mirrors.edge.kernel.org/ubuntu'", "lambda m: 'https://' + ('security' if m[1] else 'archive') + '.ubuntu.com/ubuntu'")
  .replace("'https://mirrors.edge.kernel.org/ubuntu', text)", "'https://archive.ubuntu.com/ubuntu', text)");
checkFastChanges(installerScope, 'head', fixture(oldInstaller, newInstaller));
for (const unsafe of [newInstaller.replace('Acquire::Retries=0', 'Acquire::Retries=100'),
  newInstaller.replace('APT::Update::Error-Mode=any', 'APT::Update::Error-Mode=none'),
  newInstaller.replace('--no-install-recommends', '--allow-unauthenticated'),
  newInstaller.replaceAll('https://mirrors.edge.kernel.org', 'https://untrusted.example')])
  assert.throws(() => checkFastChanges(installerScope, 'head', fixture(oldInstaller, unsafe)));
assert.throws(() => checkFastChanges({ ...installerScope, paths: [installerPath] }, 'head', fixture(oldInstaller, newInstaller)));
const setupPath = '.github/actions/site-tools/action.yml';
const setupScope = fastScope([setupPath, 'scripts/check_site_setup.mjs'], options);
const newSetup = readFileSync(setupPath, 'utf8');
const publishGuard = "        if [ '${{ inputs.build }}' = 'publish' ]; then\n          echo 'using verified prepared components; no system build dependencies'\n          exit 0\n        fi\n";
const oldSetup = newSetup.replace(publishGuard, '').replace(
  '    # Source and legacy desktop builds need the CJK font and xwin linker.\n    # Prepared publication consumes checked artifacts without compiling them.\n',
  "    # Site builds need the CJK font and xwin's linker; publishing also builds\n    # the Linux desktop shell. The MSVC headers require clang 19 or newer.\n");
checkFastChanges(setupScope, 'head', fixture(oldSetup, newSetup));
assert.throws(() => checkFastChanges(setupScope, 'head', fixture(oldSetup, newSetup.replace("= 'publish'", "= 'false'"))));
assert.throws(() => checkFastChanges(setupScope, 'head', fixture(oldSetup, newSetup.replace('-ge 19', '-ge 1'))));
assert.throws(() => checkFastChanges(setupScope, 'head', fixture(oldSetup, newSetup.replace("./.github/actions/rust-toolchain", "other/rust-toolchain@master"))));
assert.throws(() => checkFastChanges({ ...setupScope, paths: [setupPath] }, 'head', fixture(oldSetup, newSetup)));
const capture = 'scripts/capture_compute_inventory.mjs';
const captureScope = fastScope([capture, 'scripts/check_inventory_capture.mjs'], options);
const oldCapture = "snapshot();\n'FETCH FORWARD 5000 FROM inventory_scan';\nrows.length < 5000;\n";
const newCapture = 'const FETCH_ROWS = 20000;\n\nsnapshot();\n`FETCH FORWARD ${FETCH_ROWS} FROM inventory_scan`;\nrows.length < FETCH_ROWS;\n';
checkFastChanges(captureScope, 'head', fixture(oldCapture, newCapture));
assert.throws(() => checkFastChanges(captureScope, 'head', fixture(oldCapture, newCapture.replace('20000', '100000'))));
assert.throws(() => checkFastChanges(captureScope, 'head', fixture(oldCapture, newCapture.replace('snapshot()', 'differentSnapshot()'))));
assert.throws(() => checkFastChanges({ ...captureScope, paths: [capture] }, 'head', fixture(oldCapture, newCapture)));
const servicesBody = readFileSync('.github/workflows/ci.yml', 'utf8').split('\n  services:\n')[1].split('\n  mcp:\n')[0];
assert(servicesBody.includes('node scripts/check_inventory_capture.mjs'));
checkFastChanges(scope, 'head', fixture(sql, sql.replace('SELECT 1', 'SELECT 2')));
assert.throws(() => checkFastChanges(scope, 'head', fixture(sql, sql.replace('outside;', 'changed;'))));
assert.throws(() => checkFastChanges({ ...scope, paths: ['worker/pg/library.sql'] }, 'head', fixture('', 'CREATE TABLE unsafe();')));
checkFastChanges({ ...scope, paths: ['worker/pg/library.sql'] }, 'head', fixture('', 'CREATE UNIQUE INDEX IF NOT EXISTS queue_calculation ON queue (build_id, ruler, mode);'));
assert.throws(() => checkFastChanges({ ...scope, paths: ['worker/pg/library.sql'] }, 'head', fixture('', 'CREATE UNIQUE INDEX unsafe ON scores (identity);')));
assert.throws(() => checkFastChanges({ ...scope, paths: ['worker/deadlines.js'] }, 'head', fixture('board_review: 15', 'board_review: 20')));
checkFastChanges({ ...scope, paths: ['worker/deadlines.js'] }, 'head', fixture('export const REFRESH_WITHIN_MS = 15;\n  refresh: 12,\n', 'export const REFRESH_WITHIN_MS = 14;\n  refresh: REFRESH_WITHIN_MS,\n'));
assert.throws(() => checkFastChanges({ ...scope, paths: ['scripts/ship_factoryd.py'] }, 'head', fixture('verify();', 'skip();')));
assert.throws(() => checkFastChanges({ ...scope, paths: ['scripts/factoryd.mjs'] }, 'head', fixture('settle();', 'other();')));
checkFastChanges({ ...scope, paths: ['scripts/factoryd.mjs'] }, 'head', fixture('export const PAST_MS = 60000, PAST_BATCH = 2_000;', 'export const PAST_MS = 60000, PAST_BATCH = 100;'));
assert.throws(() => checkFastChanges({ ...scope, paths: ['cli/src/board/assemble/inventory.rs'] }, 'head', fixture('runtime;#[cfg(test)]tests', 'changed;#[cfg(test)]tests')));
const parent = 'engine/src/board/builds/identity.rs';
const parentTests = 'engine/src/board/builds/tests/catalog.rs';
const parentScope = { ...scope, paths: [parent, parentTests, 'scripts/check_default_parent.mjs'] };
assert(fastJobs(parentScope.paths).includes('gas'), 'parent engine changes retain native/WASM and native library builds');
assert(!fastJobs(paths).includes('gas'), 'ordinary maintenance retains its bounded scope');
assert.throws(() => checkFastProof({ scope: 'fast', fast: parentScope, jobs: FAST_JOBS }, parentScope.paths));
assert.deepEqual(checkFastProof({ scope: 'fast', fast: parentScope, jobs: fastJobs(parentScope.paths) }, parentScope.paths), parentScope);
const unchanged = 'fn identity() {}\n';
const oldParent = unchanged + 'd.mods = mods;\n';
const fixedParent = unchanged + 'd.mods = canonical_mods_with(&d.weapon, &mods, d.riven.as_ref());\n';
const parentFixture = (old, current) => args => args[1].endsWith(parentTests) ? unchanged
  : args[1].startsWith(base + ':') ? old : current;
checkFastChanges(parentScope, 'head', parentFixture(oldParent, fixedParent));
assert.throws(() => checkFastChanges(parentScope, 'head', parentFixture(oldParent, fixedParent.replace('fn identity()', 'fn changed()'))));
assert.throws(() => checkFastChanges(parentScope, 'head', parentFixture(oldParent, fixedParent.replace('d.riven.as_ref()', 'None'))));
assert.throws(() => checkFastChanges({ ...parentScope, paths: [parent] }, 'head', parentFixture(oldParent, fixedParent)));
assert.throws(() => checkFastChanges({ ...scope, paths: [parentTests] }, 'head', fixture('existing tests', 'deleted tests')));
const sponsorScope = fastScope(sponsor, options);
const sponsorJobs = fastJobs(sponsor);
assert.deepEqual(sponsorJobs, [...FAST_JOBS, 'page-rest', 'mcp', 'bot']);
for (const skipped of ['page-rest', 'mcp', 'bot'])
  assert.throws(() => checkFastProof({scope: 'fast', fast: sponsorScope, jobs: sponsorJobs.filter(j => j !== skipped)}, sponsor));
assert.deepEqual(fastPageChecks(sponsor), ['check_compute_orders', 'check_compute_ui', 'check_support', 'check_mobile', 'check_agent_coverage', 'check_ime_search']);
assert.deepEqual(fastPageChecks(paths), ['check_compute_orders', 'check_compute_ui']);
assert.throws(() => fastPageChecks([]));
const guard = (path, before, after) => checkFastChanges(fastScope([path], options), 'head', fixture(before, after));
const view = 'function route() {\n  render();\n}\n';
guard('web/src/static/app/12-views.js', view, view.replace('  render();', '  render();\n  if (typeof renderPartners === "function") renderPartners();'));
assert.throws(() => guard('web/src/static/app/12-views.js', view, view.replace('render();', 'loadAccount();')));
const shell = '<main>\n</main>\n';
guard('web/src/static/index.html', shell, shell.replace('</main>', '  <section id="bench-partners" class="partners-sec" aria-label="Partners" hidden></section>\n</main>'));
assert.throws(() => guard('web/src/static/index.html', shell, shell.replace('<main>', '<main><script src="/other.js"></script>')));
const style = '/* Partners: cards */\n.pcard{display:flex}\n/* Home popularity ranking: tabs */\n.home{display:grid}';
guard('web/src/static/style.css', style, style.replace('.pcard{display:flex}', '.pcard{display:grid}'));
assert.throws(() => guard('web/src/static/style.css', style, style.replace('.home{display:grid}', '.home{display:none}')));
const region = '// Language- and region-scoped partner placements\nfunction renderPartners() {}\nfunction renderSupport() {}\n';
guard('web/src/static/app/16-support.js', region, region.replace('renderPartners() {}', 'renderPartners() { renderBanner(); }'));
assert.throws(() => guard('web/src/static/app/16-support.js', region, region.replace('renderSupport() {}', 'renderSupport() { loadAccount(); }')));
const locale = 'function localizedAppPath(path) {\n  return path;\n}\nfunction other() {}\n';
guard('web/src/static/app/03-i18n.js', locale, locale.replace('return path;', 'return "/" + path;'));
assert.throws(() => guard('web/src/static/app/03-i18n.js', locale, locale.replace('other() {}','other() { loadAccount(); }')));
const workflow = readFileSync('.github/workflows/ci.yml', 'utf8');
assert(workflow.includes("if: needs.plan.outputs.factory == 'true' && needs.plan.outputs.reuse == ''"));
assert(!workflow.includes('node scripts/check_tasks.mjs'), 'full factory cases are owned by the coverage-checked runner');
assert(workflow.includes("if: matrix.group == 'fast'"));
for (const group of ['articles', 'page']) {
  assert(workflow.includes('CI_FAST_PATHS: ${{ toJSON(fromJSON(needs.plan.outputs.plan).fast.paths) }}\n        run: node scripts/ci_fast.mjs ' + group));
}
assert(workflow.includes('cargo test -p wfsim-cli --lib board::'));
assert(workflow.includes('cargo test -p wfsim-engine --lib board::'));
assert(workflow.includes('node scripts/check_default_parent.mjs'));
assert(workflow.split('\n  pipeline:\n')[1].split('\n  page:\n')[0].includes('components: clippy'));

console.log('Fast CI rejects unrelated code, unverified bases, changed schemas/protocol and incomplete proof scope.');
