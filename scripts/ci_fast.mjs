// SPDX-License-Identifier: AGPL-3.0-or-later
import { execFileSync, spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

export const FAST_JOBS = ['site', 'checks', 'services', 'pipeline', 'page', 'published-board'];
const uiDictionary = path => /^data\/i18n\/(?:zh|tc|ja|ko|pt|es|ru)\/ui\.yaml$/.test(path);
const presentation = new Set([
  'web/src/static/index.html', 'web/src/static/style.css', 'web/src/static/app/03-i18n.js',
  'web/src/static/app/12-views.js', 'web/src/static/app/16-support.js',
  'scripts/check_support.mjs', 'scripts/check_page_titles.mjs',
]);
const editorial = path => path === 'scripts/mechanics_site.py' || path === 'scripts/check_mechanics_pages.mjs'
  || path === 'docs/mechanics/catalog.yaml' || path === 'docs/creator-use.html'
  || /^docs\/reuse\/(?:zh|tc|ja|ko|pt|es|ru)\.html$/.test(path)
  || /^docs\/mechanics\/(?:en|zh|tc|ja|ko|pt|es|ru)\/(?:[a-z0-9-]+\.md|meta\.yaml)$/.test(path);
const webPresentation = paths => paths.some(path => presentation.has(path) || uiDictionary(path));

export function fastJobs(paths = []) {
  if (!Array.isArray(paths)) throw new Error('Invalid fast CI paths');
  const jobs = [...FAST_JOBS];
  if (paths.includes('engine/src/board/builds/identity.rs')) jobs.push('gas');
  if (webPresentation(paths) || paths.some(editorial)) jobs.push('page-rest');
  if (paths.some(uiDictionary)) jobs.push('mcp', 'bot');
  return jobs;
}

export function fastPageChecks(paths) {
  if (!Array.isArray(paths) || !paths.length) throw new Error('Fast page checks require changed paths');
  const checks = ['check_compute_orders', 'check_compute_ui'];
  if (webPresentation(paths)) checks.push('check_support', 'check_mobile', 'check_agent_coverage', 'check_ime_search');
  return checks;
}

const PATHS = new Set([
  '.github/workflows/ci.yml', 'scripts/ci_policy.mjs', 'scripts/ci_runs.mjs',
  'scripts/ci_fast.mjs', 'scripts/check_ci_fast.mjs', 'scripts/check_ci_policy.mjs', 'scripts/check_ci_partitions.mjs',
  '.github/actions/site-tools/action.yml', '.github/actions/site-tools/install.sh', 'scripts/check_site_setup.mjs',
  'cli/src/board/run.rs', 'cli/src/board/assemble/inventory.rs',
  'engine/src/board/builds/identity.rs', 'engine/src/board/builds/tests/catalog.rs',
  'scripts/check_default_parent.mjs',
  'scripts/capture_compute_inventory.mjs', 'scripts/check_inventory_capture.mjs',
  'web/src/static/app/73-compute.js',
  'worker/clearance.js', 'worker/contribution.js', 'worker/usage_days.js',
  'worker/deadlines.js', 'worker/factory.js', 'worker/board_tasks.js', 'worker/task_observation.js',
  'worker/board_reviews.js', 'scripts/check_tasks.mjs',
  'scripts/ship_queue.sh', 'scripts/check_queue_once.mjs', 'scripts/check_pg_scripts.mjs', 'scripts/check_board_verify.mjs',
  'scripts/ship_factoryd.py', 'scripts/check_factory_deploy.py',
  'worker/pg/sync.sql', 'worker/pg/library.sql', 'scripts/factoryd.mjs',
  'scripts/inventory_phase.py', 'scripts/usage.py', 'scripts/check_clearance.mjs',
  'scripts/check_compute_orders.mjs', 'scripts/check_contribution.mjs',
  'scripts/check_factory_capacity.mjs', 'scripts/check_forget_past.mjs',
  'scripts/check_initiator.mjs', 'scripts/check_inventory_memory.mjs',
  'scripts/check_inventory_phase.py', 'scripts/check_usage_events.mjs', 'scripts/check_usage_report.py',
]);
const git = args => execFileSync('git', args, { encoding: 'utf8' });

export function fastScope(paths, { base, verifiedBase, force = false, hotfix = false, reason = '' }) {
  if (!verifiedBase || !/^[a-f0-9]{40}$/.test(base || '') || force || hotfix || !paths.length || !reason.trim())
    throw new Error('Fast CI requires a verified comparison base, reason and ordinary nonempty diff');
  for (const path of paths) {
    if (!PATHS.has(path) && !presentation.has(path) && !uiDictionary(path) && !editorial(path) && !/^docs\/(?!CLIENTS\.md$|measurements\/).*\.md$/.test(path))
      throw new Error(`Outside fast maintenance coverage: ${path}`);
  }
  return { base, paths: [...paths].sort(), reason: reason.trim() };
}

export function checkFastChanges(scope, head = 'HEAD', run = git) {
  const before = path => run(['show', `${scope.base}:${path}`]);
  const after = path => run(['show', `${head}:${path}`]);
  // Shared entry points admit only their named presentation changes.
  const sameOutside = (path, strip, label) => {
    if (scope.paths.includes(path) && strip(before(path)) !== strip(after(path))) {
      throw new Error('Outside fast ' + label + ' coverage: ' + path);
    }
  };
  sameOutside('web/src/static/style.css', text => text.replace(
    /^\/\* Partners:[^\n]*\n[\s\S]*?(?=^\/\* Home popularity ranking:)/m, ''), 'partner styles');
  sameOutside('web/src/static/app/16-support.js', text => text.replace(
    /^\/\/ Language- and region-scoped partner placements[^\n]*\n[\s\S]*?(?=^function renderSupport\(\))/m, ''), 'sponsorship section');
  sameOutside('web/src/static/app/12-views.js', text => text.replace(
    /^  if \(typeof renderPartners === "function"\) renderPartners\(\);\n/gm, ''), 'partner route refresh');
  sameOutside('web/src/static/app/03-i18n.js', text => text.replace(
    /^function (?:urlLocaleOf|urlLocalePrefix|stripLocalePrefix|localizedAppPath)\([^\n]*\) \{\n[\s\S]*?^\}\n/gm, ''), 'locale path helper');
  sameOutside('web/src/static/index.html', text => text.replace(
    /^[ \t]*<section id="(?:weapon|bench|home|support)-partners" class="[a-z -]+" aria-label="Partners" hidden><\/section>[^\S\n]*\n/gm, '')
    .replace(/^[ \t]*<a href="\/support#support-partners" title="Sponsor WFSim" data-i18n-title data-i18n>Sponsor<\/a> ·[^\S\n]*\n/gm, ''), 'sponsor placement');
  const installer = '.github/actions/site-tools/install.sh';
  if (scope.paths.includes(installer)) {
    const original = before(installer);
    const expected = original
      .replace('against the official archive', 'against an independent signed Ubuntu mirror')
      .replace("lambda m: 'https://' + ('security' if m[1] else 'archive') + '.ubuntu.com/ubuntu'", "lambda m: 'https://mirrors.edge.kernel.org/ubuntu'")
      .replace("'https://archive.ubuntu.com/ubuntu', text)", "'https://mirrors.edge.kernel.org/ubuntu', text)");
    if (expected === original || after(installer) !== expected || !scope.paths.includes('scripts/check_site_setup.mjs'))
      throw new Error('Fast CI permits only the independent signed Ubuntu fallback destination with its regression');
  }
  const setup = '.github/actions/site-tools/action.yml';
  if (scope.paths.includes(setup)) {
    const oldComment = "    # Site builds need the CJK font and xwin's linker; publishing also builds\n    # the Linux desktop shell. The MSVC headers require clang 19 or newer.\n";
    const newComment = "    # Source and legacy desktop builds need the CJK font and xwin linker.\n    # Prepared publication consumes checked artifacts without compiling them.\n";
    const guard = "        if [ '${{ inputs.build }}' = 'publish' ]; then\n          echo 'using verified prepared components; no system build dependencies'\n          exit 0\n        fi\n";
    const original = before(setup);
    const expected = original.replace(oldComment, newComment).replace('        set -euo pipefail\n', '        set -euo pipefail\n' + guard);
    if (!original.includes(oldComment) || expected === original || after(setup) !== expected
        || !scope.paths.includes('scripts/check_site_setup.mjs'))
      throw new Error('Fast CI permits only skipping source system dependencies for verified prepared publication, with its missing-tool regression');
  }
  const capture = 'scripts/capture_compute_inventory.mjs';
  if (scope.paths.includes(capture)) {
    const original = after(capture).replace('const FETCH_ROWS = 20000;\n\n', '')
      .replace('`FETCH FORWARD ${FETCH_ROWS} FROM inventory_scan`', "'FETCH FORWARD 5000 FROM inventory_scan'")
      .replace('rows.length < FETCH_ROWS', 'rows.length < 5000');
    if (original !== before(capture) || !scope.paths.includes('scripts/check_inventory_capture.mjs'))
      throw new Error('Fast CI permits only the bounded capture window with its snapshot regression');
  }
  const parent = 'engine/src/board/builds/identity.rs';
  if (scope.paths.includes(parent)) {
    const fixed = 'd.mods = canonical_mods_with(&d.weapon, &mods, d.riven.as_ref());';
    if (!after(parent).includes(fixed) || after(parent).replace(fixed, 'd.mods = mods;') !== before(parent))
      throw new Error('Fast CI permits only canonical normalization of the restored parent mods');
    if (!scope.paths.includes('engine/src/board/builds/tests/catalog.rs')
        || !scope.paths.includes('scripts/check_default_parent.mjs'))
      throw new Error('Fast parent repair requires engine and native admission regressions');
  }
  const parentTests = 'engine/src/board/builds/tests/catalog.rs';
  if (scope.paths.includes(parentTests)) {
    const withoutParentTests = text => text.replace(/\n#\[test\]\nfn (?:a_lowered_card_names_its_canonical_full_rank_parent|a_rank_parent_preserves_element_pairing_without_a_riven)\(\) \{[\s\S]*?\n}\n/g, '');
    if (withoutParentTests(before(parentTests)) !== withoutParentTests(after(parentTests)))
      throw new Error('Fast CI permits only the named parent normalization regressions');
  }
  if (scope.paths.includes('worker/pg/sync.sql')) {
    const withoutMaintenance = text => text.replace(/CREATE OR REPLACE FUNCTION factory_forget_(?:codes|past)\([\s\S]*?\$\$;/g, '');
    if (withoutMaintenance(before('worker/pg/sync.sql')) !== withoutMaintenance(after('worker/pg/sync.sql')))
      throw new Error('Fast CI cannot change other factory SQL');
  }
  if (scope.paths.includes('worker/pg/library.sql')) {
    const withoutQueueFence = text => text
      .replace(/CREATE OR REPLACE FUNCTION queue_once\(\) RETURNS trigger LANGUAGE plpgsql AS \$\$[\s\S]*?\$\$;/g, '')
      .replace(/DROP TRIGGER IF EXISTS queue_once ON queue;\s*CREATE TRIGGER queue_once BEFORE INSERT ON queue FOR EACH ROW EXECUTE FUNCTION queue_once\(\);/g, '')
      .replace(/CREATE UNIQUE INDEX IF NOT EXISTS queue_calculation ON queue \(build_id, ruler, mode\);/g, '')
      .split('\n').filter(line => line.trim() && !line.trimStart().startsWith('--')).join('\n');
    if (withoutQueueFence(before('worker/pg/library.sql')) !== withoutQueueFence(after('worker/pg/library.sql')))
      throw new Error('Fast CI cannot change table schemas outside the queue uniqueness fence');
  }
  for (const path of ['worker/board_reviews.js', 'scripts/check_tasks.mjs']) {
    if (scope.paths.includes(path) && before(path).replace(/\browRef\b/g, 'calculationId') !== after(path))
      throw new Error('Fast CI permits only the calculation ID name in reviews and generic task checks');
  }
  if (scope.paths.includes('worker/deadlines.js')) {
    const withoutRefresh = text => text.replace(/^export const REFRESH_WITHIN_MS = .*;\n/m, '')
      .replace(/^  refresh:.*,\n/m, '');
    if (withoutRefresh(before('worker/deadlines.js')) !== withoutRefresh(after('worker/deadlines.js')))
      throw new Error('Fast CI cannot change other task deadlines');
  }
  if (scope.paths.includes('scripts/ship_factoryd.py')) {
    const withoutQueueIndex = text => text.replaceAll(', "queue_calculation"', '').replaceAll(", 'queue_calculation'", '')
      .replace('SELECT count(*) = 4 AND', 'SELECT count(*) = 3 AND')
      .replace('CREATE (?:UNIQUE )?INDEX IF', 'CREATE INDEX IF')
      .replace('.replace("INDEX ", "INDEX CONCURRENTLY ", 1)', '.replace("CREATE INDEX ", "CREATE INDEX CONCURRENTLY ", 1)');
    if (withoutQueueIndex(before('scripts/ship_factoryd.py')) !== withoutQueueIndex(after('scripts/ship_factoryd.py')))
      throw new Error('Fast CI cannot change deployment beyond the queue index');
  }
  const native = 'cli/src/board/assemble/inventory.rs';
  if (scope.paths.includes(native) && before(native).split('#[cfg(test)]')[0] !== after(native).split('#[cfg(test)]')[0])
    throw new Error('Fast CI cannot change the incremental inventory protocol');
  if (scope.paths.includes('scripts/factoryd.mjs')) {
    const withoutBudget = text => text.replace(/\bPAST_BATCH = [\d_]+/, '');
    if (withoutBudget(before('scripts/factoryd.mjs')) !== withoutBudget(after('scripts/factoryd.mjs')))
      throw new Error('Fast CI cannot change daemon scheduling or settlement');
  }
}

export function checkFastProof(proof, paths) {
  if (proof.scope !== 'fast' || !proof.fast) throw new Error('Missing fast CI scope');
  if (JSON.stringify(proof.jobs) !== JSON.stringify(fastJobs(paths))) throw new Error('Missing fast CI coverage');
  const scope = fastScope(paths, { ...proof.fast, verifiedBase: true });
  if (JSON.stringify(scope.paths) !== JSON.stringify(proof.fast.paths)) throw new Error('Fast CI paths changed');
  return scope;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const paths = JSON.parse(process.env.CI_FAST_PATHS || 'null');
  if (!Array.isArray(paths) || !paths.length) throw new Error('Missing fast CI diff');
  const group = process.argv[2];
  if (!['articles', 'page'].includes(group)) throw new Error('Unknown fast check group');
  const checks = group === 'page' ? fastPageChecks(paths) : paths.some(editorial) ? ['check_mechanics_pages'] : [];
  for (const name of checks) {
    const result = spawnSync(process.execPath, [`scripts/${name}.mjs`], { stdio: 'inherit' });
    if (result.error) throw result.error;
    if (result.status !== 0) process.exit(result.status || 1);
  }
}
