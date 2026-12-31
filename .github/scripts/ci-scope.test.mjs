import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { execFileSync, spawnSync } from 'node:child_process';
import { FULL_EVENTS, JOBS, KNOWN_READERS, NOT_SIM, V2_LEGS, V2_PATHS, changedFiles, ciRunsAt, deferredOnly, deferredReceipt, greenAtHead, greenCommand, lightOnly, jobsFor, runnerFor, smokeFor, bundleFor, windowFor, windowed } from './ci-scope.mjs';
import { SCOPE_RULES, scopeFor } from '../../tools/test-harness/release-gate.mjs';
import { BROWSER, LEFT_OUT, MEDIA, NIGHTLY, playtestSet, playtestTestFiles } from './playtest-tests.mjs';
import { FAST_SECONDS, LAUNCHER_NAMED, OPS_PATHS, REPO_TESTS, launcherFastFiles, repoTestImports, unscopedFiles, deletedFiles } from './ci-scope.mjs';
import { legDurations, legTestFiles } from './test-legs.mjs';
import { shareFiles } from '../../tools/kit/pack.mjs';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const names = files => jobsFor(files).include.map(j => j.name);
/** Full scope from a diff: every job but the path-only ones (the kinds' case files, F1). */
const FULL = JOBS.filter(j => !j.pathsOnly && !j.fullOnly).map(j => j.name);
/** What a change under mars/ alone runs: full scope, less the v2 legs that never read it (#9723). */
const MARS = FULL.filter(n => !n.startsWith('v2-') || ['v2-client', 'v2-optimised'].includes(n));
// Every job a diff can select: all but the full-run-only ones (v2-worldd-nightly and -storeys, v2-worldd-slots, v2-goes-back, v2-speed-bars),
// and the templates' walk and the facts legs, which only a template selects (#10160, #10448).
const BY_DIFF = JOBS.filter(j => !j.fullOnly && j.name !== 'v2-walk' && !j.name.startsWith('v2-facts-')).map(j => j.name);
/** BY_DIFF less the pick-up check, the playtest, decoder, floaters, set-down and template tests, which only their own paths select (K36b, #6669, #5744, #8771, #9806, #10061). */
const BY_DIFF_NO_PIN = BY_DIFF.filter(n => n !== 'pickup' && n !== 'playtest' && n !== 'decoder' && n !== 'floaters' && n !== 'set-down' && n !== 'template-clear');
/** The same with the playtest, set-down and template tests, for a diff that also changes a kind. */
const BY_DIFF_AND_PLAYTEST = BY_DIFF.filter(n => n === 'playtest' || n === 'set-down' || n === 'template-clear' || BY_DIFF_NO_PIN.includes(n));

/** A full run (daily, manual): every job but launcher-fast, whose files the launcher legs run (`within`, #6362). */
const FULL_RUN = JOBS.filter(j => !j.within).map(j => j.name);
/** The parallel legs of a kind split by test-legs.mjs (launcher-0 ...), in matrix order. */
const LEGS = kind => JOBS.filter(j => j.kind === kind).map(j => j.name);

test('docs and plain tools changes run no job', () => {
  assert.deepEqual(names(['README.md', 'docs/TESTING.md', 'tools/bugs/x.mjs']), []);
  assert.equal(jobsFor(['docs/a.md']).scope, 'none');
});

test('web changes run the typecheck/build, the web unit suite, the mars engine suite the page imports and the tools tests that read the page (#11205)', () => {
  assert.deepEqual(names(['apps/web/src/main.ts']), ['types-web', ...LEGS('web'), 'mars-engine', 'soul-tools']);
  assert.deepEqual(LEGS('web'), ['web-0', 'web-1', 'web-2', 'web-3'], '#8363: the suite in parallel legs');
});

test('launcher and client-cli changes run their own unit tests', () => {
  const launcher = names(['tools/world-launcher/launcher.mjs']);
  assert.deepEqual(launcher.filter(n => n.startsWith('launcher')), ['launcher-0', 'launcher-1', 'launcher-2', 'launcher-fast'], launcher.join());
  assert.ok(!launcher.some(n => n.startsWith('web-')) && !launcher.includes('client-cli'));
  assert.deepEqual(names(['tools/client-eval/eval.mjs']), ['client-cli']);
  // #11205: search-facts.test.mjs pins a hash of Eden's exported facts: whatever they are made from runs it
  for (const f of ['content/kinds/vehicles/rowing_boat.json', 'packages/world-compiler/src/core-kit/play.json', 'packages/ground/src/forms.ts', 'packages/generators/src/road.ts', 'v2/tools/import-eden/export/export.ts']) assert.ok(names([f]).includes('client-cli'), f);
  for (const f of ['apps/web/src/main.ts', 'docs/testing.md', 'packages/kernel/src/x.ts', 'packages/form-rules/cases/kettle.json']) assert.ok(!names([f]).includes('client-cli'), f);
});

// #6362: a pull request that changes the launcher, the sign-in glue or the release tools runs their tests.
const scopeCli = fileURLToPath(new URL('./ci-scope.mjs', import.meta.url));
/** The CLI's $GITHUB_OUTPUT for a change, as an object (matrix parsed). */
function outputsFor(files, event = 'pull_request') {
  const out = join(mkdtempSync(join(tmpdir(), 'ci-scope-6362-')), 'out');
  execFileSync(process.execPath, [scopeCli, '--files', files.join(','), '--event', event, '--draft', 'false'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, GITHUB_OUTPUT: out, GITHUB_STEP_SUMMARY: '' } });
  const o = Object.fromEntries(readFileSync(out, 'utf8').split('\n').filter(Boolean).map(l => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)]));
  rmSync(dirname(out), { recursive: true, force: true });
  return { ...o, matrix: JSON.parse(o.matrix).include };
}
const LAUNCHER_DIR = 'tools/world-launcher/';

test('A1: a launcher change and a sign-in glue change run launcher-fast on a pull request (#6362)', () => {
  for (const f of ['tools/world-launcher/launcher.mjs', 'tools/world-launcher/clerk-session.mjs']) {
    const o = outputsFor([f]);
    assert.deepEqual(o.matrix.map(j => j.name), ['launcher-fast'], f);
    assert.equal(o.unscoped, '', f);
    const tests = o.matrix[0].tests.split(' ');
    for (const named of LAUNCHER_NAMED) assert.ok(tests.includes(LAUNCHER_DIR + named), named);
    assert.ok(tests.includes(f.replace(/\.mjs$/, '.test.mjs')), 'its own test file');
  }
  // the launcher legs stay daily, unchanged; the full and requested runs run them and not launcher-fast
  assert.deepEqual(outputsFor(['tools/world-launcher/launcher.mjs'], 'push').matrix.map(j => j.name), ['launcher-fast']);
  const job = JOBS.find(j => j.name === 'launcher-fast');
  assert.deepEqual([job.light, job.heavy, job.assets, job.within], [true, undefined, true, 'launcher']);
  for (const event of ['schedule', 'workflow_dispatch', 'request']) {
    const names = lightOnly(jobsFor(['tools/world-launcher/launcher.mjs']).include, event).include.map(j => j.name);
    assert.ok(!names.includes('launcher-fast') && names.includes('launcher-0'), event);
  }
});

test('launcher-fast files: measured under 10 s, the three named, and what the change touches; never an unmeasured one otherwise', () => {
  const files = legTestFiles('launcher'), seconds = legDurations('launcher'), at = f => seconds[f.slice(LAUNCHER_DIR.length)];
  const fast = launcherFastFiles([]);
  assert.deepEqual(fast, files.filter(f => at(f) < FAST_SECONDS || LAUNCHER_NAMED.includes(f.slice(LAUNCHER_DIR.length))));
  assert.ok(fast.length >= 60 && fast.length < files.length, `${fast.length} of ${files.length}`);
  const measured = fast.filter(f => at(f) !== undefined).reduce((a, f) => a + at(f), 0);
  assert.ok(measured < 400, `${measured} s measured`);
  const opts = { files: ['t/a.test.mjs', 't/b.test.mjs', 't/c.test.mjs', 't/soul/d.test.mjs', 't/e.test.mjs'], seconds: { 'a.test.mjs': 3, 'b.test.mjs': 40 }, base: 't/' };
  assert.deepEqual(launcherFastFiles([], opts), ['t/a.test.mjs'], 'unmeasured c, d and e wait for the daily run');
  assert.deepEqual(launcherFastFiles(['t/b.mjs', 't/soul/d.test.mjs', 't/e.ts', 't/gone.test.mjs', 'docs/x.md'], opts),
    ['t/a.test.mjs', 't/b.test.mjs', 't/soul/d.test.mjs'], 'a source brings its test; a changed test runs; a deleted one is not named');
});

test('every module the world kit carries runs ops-tools, whose kit test checks what it imports (#9490)', () => {
  const carried = shareFiles().filter(f => f.endsWith('.mjs'));
  assert.ok(carried.length >= 20 && carried.includes('tools/entry/format.mjs'), String(carried));
  assert.deepEqual(carried.filter(f => !names([f]).includes('ops-tools')), []);
  // one added to a carried folder, or deleted from it
  assert.ok(names(['v2/tools/origin/not-yet.mjs']).includes('ops-tools'));
  // a kind is carried too and is no module; nor is a carried folder's test, or a module beside a carried one
  for (const f of ['content/kinds/construction/rack_bay.json', 'v2/tools/origin/origin.test.mjs', 'tools/entry/check.mjs']) assert.ok(!names([f]).includes('ops-tools'), f);
});

test('A3: the release tools, v2\'s release and proxy tools and the release workflows run ops-tools (#6362)', () => {
  for (const f of ['tools/release/post-check.mjs', 'v2/tools/ops/release/release.sh', 'v2/tools/ops/proxy/routes.mjs', 'tools/ci/setup-runners.sh',
    '.github/workflows/release.yml', '.github/workflows/release-v2.yml', 'tools/kit/pack.mjs', '.github/workflows/kit.yml']) assert.ok(names([f]).includes('ops-tools'), f);
  assert.deepEqual(outputsFor(['tools/release/post-check.mjs']).matrix.map(j => j.name), ['ops-tools']);
  for (const f of ['.github/workflows/client-ship.yml', 'v2/client/served/switch.mjs', 'v2/client/served/serve.mjs', 'v2/client/pin.mjs']) assert.ok(names([f]).includes('ops-tools'), f);   // a client update without a release (#6099)
  for (const f of ['v2/tools/ops/install.sh', 'v2/tools/ops/units/souls-mcp.service']) assert.ok(names([f]).includes('ops-tools'), f);   // the connector (0.159)
  for (const f of ['tools/releases/x.mjs', 'v2/tools/ops/other/x.sh', 'apps/web/src/main.ts']) assert.ok(!names([f]).includes('ops-tools'), f);
  // the case block runs every test file under the paths that select it
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const ops = workflow.slice(workflow.indexOf('            ops-tools)'), workflow.indexOf(';;', workflow.indexOf('            ops-tools)')));
  for (const glob of ['tools/release/**/*.test.mjs', 'tools/ci/*.test.mjs', 'v2/tools/ops/release/*.test.mjs', 'v2/tools/ops/proxy/*.test.mjs']) {
    assert.ok(ops.includes(glob), glob);
    assert.ok(OPS_PATHS.test(glob.replace(/\*\*\/|\*/g, 'x')), glob);
  }
  const fast = workflow.slice(workflow.indexOf('            launcher-fast)'), workflow.indexOf('            ops-tools)'));
  assert.match(fast, /read -ra files <<< "\$TESTS"/);
  assert.match(fast, /timeout 600 node --test --test-concurrency=1 "\$\{files\[@\]\}"/, 'one at a time, within 10 minutes');
  assert.match(workflow, /^          TESTS: \$\{\{ matrix\.tests \}\}$/m);
});

test('launcher-fast installs Chromium only when the release probe is selected (#9426)', () => {
  const workflow = readFileSync(new URL('../workflows/ci.yml', import.meta.url), 'utf8');
  const fast = workflow.slice(workflow.indexOf('            launcher-fast)'), workflow.indexOf('            ops-tools)'));
  const probe = LAUNCHER_DIR + 'deploy/release-probe.test.mjs';
  const tests = launcherFastFiles([probe]);
  assert.ok(tests.includes(probe));
  const setup = fast.slice(fast.indexOf('if [['), fast.indexOf('timeout 600'));
  const installs = selected => execFileSync('bash', ['-eu', '-c',
    `pnpm() { echo "$*"; }\nread -ra files <<< "$TESTS"\n${setup}`],
    { encoding: 'utf8', env: { TESTS: selected } }).trim();
  assert.equal(installs(tests.join(' ')), '--filter @souls/web exec playwright install chromium');
  assert.equal(installs(`other/${probe} ${probe}.bak`), '');
});

test('A4: ci-ok names what nothing checked, and fails when no job ran; a docs-only change passes (#6362)', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.match(workflow, /^      unscoped: \$\{\{ steps\.scope\.outputs\.unscoped \}\}$/m);
  const ok = workflow.slice(workflow.indexOf('\n  ci-ok:'));
  assert.match(ok, /UNSCOPED: \$\{\{ needs\.scope\.outputs\.unscoped \}\}/);
  // ci-ok's #6362 block on its own: the rest of the script has its own tests above
  const lines = ok.slice(ok.indexOf('        run: |\n', ok.indexOf('SCOPE:')) + 15).split('\n').filter(l => l.startsWith('          ')).map(l => l.slice(10));
  const from = lines.indexOf('if [ -n "$UNSCOPED" ]; then'), script = lines.slice(from, lines.indexOf('fi', from) + 1).join('\n');
  assert.ok(from > 0 && script.endsWith('\nfi'), script);
  const verdict = o => {
    const env = { PATH: process.env.PATH, ANY: o.any, SMOKE_SELECTED: o.smoke, GREEN: o.green, UNSCOPED: o.unscoped };
    try { return { verdict: 'pass', log: execFileSync('bash', ['-e', '-c', script], { env, encoding: 'utf8' }) }; }
    catch (e) { return { verdict: 'fail', log: e.stdout }; }
  };
  const code = outputsFor(['tools/bugs/state.mjs']);
  assert.deepEqual([code.any, code.unscoped], ['false', 'tools/bugs/state.mjs']);
  const red = verdict(code);
  assert.equal(red.verdict, 'fail');
  assert.match(red.log, /changed and checked by nothing:\n  tools\/bugs\/state\.mjs\n/);
  const docs = outputsFor(['docs/testing.md', 'README.md', 'changes/x.md', 'docs/media/a.png']);
  assert.deepEqual([docs.any, docs.unscoped, verdict(docs).verdict], ['false', '', 'pass']);
  // beside a change some job checks, it is printed and does not fail
  const mixed = outputsFor(['tools/bugs/state.mjs', 'tools/world-launcher/launcher.mjs']);
  assert.deepEqual([mixed.unscoped, verdict(mixed).verdict], ['tools/bugs/state.mjs', 'pass']);
  assert.match(verdict(mixed).log, /checked by nothing/);
  assert.equal(verdict({ ...code, green: 'true' }).verdict, 'pass', 'a head already green runs nothing and is not failed for it');
  // the old body's three cases (a launcher file, the sign-in glue, the release post-check) are each checked now
  assert.deepEqual(unscopedFiles(['tools/world-launcher/launcher.mjs', 'tools/world-launcher/clerk-session.mjs', 'tools/release/post-check.mjs'], 'pull_request'), []);
  // a heavy leg left to the daily run checks nothing on the pull request; the repo job's tests check their sources
  assert.deepEqual(unscopedFiles(['tools/body-authoring/a.mjs', 'tools/proof/tier.mjs', 'tools/proof/tier.test.mjs'], 'pull_request'), ['tools/body-authoring/a.mjs']);
  // tools/god-skill, which the page, its tests and the packages import, is checked by their jobs (#2839)
  assert.deepEqual(unscopedFiles(['tools/god-skill/a.mjs'], 'pull_request'), []);
  // and the sources they import from their own folder (#6679), not a sibling they do not import
  assert.deepEqual(unscopedFiles(['tools/first-day/report.mjs', 'tools/first-day/script.mjs', 'tools/first-day/no-such.mjs'], 'pull_request'), ['tools/first-day/no-such.mjs']);
  // a running world's extension (#10541): its test runs in the repo job and checks its three sources, not a file it does not import
  assert.deepEqual(unscopedFiles(['extend', 'extension', 'extension.test', 'record', 'no-such'].map(f => `tools/worlds/extend/${f}.mjs`), 'pull_request'), ['tools/worlds/extend/no-such.mjs']);
  assert.deepEqual(repoTestImports('tools/x/x.test.mjs', () => "import { a } from './a.mjs';\nimport { b } from '../y/b.mjs';\n"), ['tools/x/a.mjs']);
  assert.deepEqual(unscopedFiles(['tools/god-skill/a.mjs'], 'schedule'), []);
  assert.deepEqual(unscopedFiles(null, 'pull_request'), [], 'no diff: a full run');
  const repo = workflow.slice(workflow.indexOf('\n  repo:'), workflow.indexOf('\n  codex-files:'));
  for (const t of REPO_TESTS) assert.ok(repo.includes(`          ${t}\n`), `${t} is in the repo job's list`);
});

test('every step the scope map can select is run by some job', () => {
  const selectable = new Set(SCOPE_RULES.flatMap(([prefix]) => scopeFor([`${prefix}x.ts`]).steps));
  const owned = step => JOBS.some(job => job.steps.some(s => s.endsWith('-') ? step.startsWith(s) : step === s));
  for (const step of selectable) assert.ok(owned(step), `${step} is selectable by --scope auto but no CI job runs it`);
  for (const step of ['V4-web', 'V3-launcher-unit', 'V3-client-cli']) assert.ok(selectable.has(step) && owned(step), step);
});

test('each job kind has a branch in ci.yml', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  for (const job of JOBS) assert.match(workflow, new RegExp(`^\\s+${job.kind}\\)$`, 'm'), job.kind);
});

test('a package change runs packages and types-web; no old-server or mars engine job is left (#2839)', () => {
  const picked = names(['packages/kernel/src/x.ts']);
  for (const n of ['packages', 'types-web']) assert.ok(picked.includes(n), n);
  for (const kind of ['server', 'latency', 'native']) assert.ok(!JOBS.some(j => j.kind === kind), kind);
});

// The page imports mars/viewer/engine's modules: their suite (V3-mars-engine) runs on a page or mars change, not on others.
test('the freeze yardstick alone runs the web suite, which pins its numbers (#8087)', () => {
  for (const f of ['tools/smooth/holds.mjs', 'tools/smooth/traces.mjs']) assert.deepEqual(names([f]), ['types-web', ...LEGS('web')], f);
  assert.deepEqual(unscopedFiles(['tools/smooth/traces.mjs'], 'pull_request'), []);
});

test('the mars engine suite runs on apps/web and mars/ changes, and in the full runs; not on a tools change', () => {
  for (const f of ['apps/web/src/Shell.tsx', 'mars/viewer/engine/take/replay.ts']) assert.ok(names([f]).includes('mars-engine'), f);
  for (const f of ['tools/world-launcher/launcher.mjs', 'packages/kernel/src/x.ts', 'content/kinds/a.json']) assert.ok(!names([f]).includes('mars-engine'), f);
  assert.ok(names(null).includes('mars-engine'));
  assert.equal(JOBS.find(j => j.name === 'mars-engine').heavy, undefined, 'never heavy: its camera budgets are wall time (#1162)');
});

// tools/body-authoring builds the pinned shared presets (D028): the packages leg runs its renderer tests (ci.yml);
// nothing else, and no browser smoke.
test('body-authoring changes run the packages leg, and nothing else', () => {
  const files = ['tools/body-authoring/pip/robot.mjs'];
  assert.deepEqual(names(files), ['packages']);
  assert.equal(jobsFor(files).scope, 'scoped');
  assert.equal(smokeFor(files), false);
});

test('the types-web job, which runs the bundle comparison, covers what can move the bundle (#1117)', () => {
  for (const f of ['apps/web/src/App.tsx', 'packages/world-compiler/src/joints.ts', 'tools/test-harness/bundle-budget/baseline.json', 'tools/test-harness/bundle-budget/budget.mjs']) assert.ok(names([f]).includes('types-web'), f);
  assert.ok(!names(['docs/testing.md']).includes('types-web'));
  assert.match(readFileSync(new URL('../workflows/ci.yml', import.meta.url), 'utf8'), /types-web\)[^;]*@souls\/web build\n[^;]*budget\.mjs --check/);
});

test('routing: the long legs go to CI_HEAVY_RUNNER; the short legs and smoke stay hosted', () => {
  const heavy = JOBS.filter(j => j.heavy).map(j => j.name).sort();
  assert.deepEqual(heavy, [...LEGS('launcher'), 'packages'].sort());
  for (const job of JOBS) assert.deepEqual(runnerFor(job, '["self-hosted","souls-heavy"]'), job.heavy ? ['self-hosted', 'souls-heavy'] : 'ubuntu-latest', job.name);
  assert.equal(runnerFor(JOBS.find(j => j.kind === 'packages'), 'souls-ci'), 'souls-ci');
  assert.ok(jobsFor(['package.json']).include.some(j => j.heavy === true), 'the flag reaches the matrix');
});

test('routing: the short legs go to CI_LIGHT_RUNNER when set', () => {
  const light = JOBS.filter(j => j.light).map(j => j.name).sort();
  assert.deepEqual(light, ['client-cli', 'decoder', 'floaters', 'kinds', 'launcher-fast', 'ops-tools', 'pickup', 'playtest', 'playtest-nightly', 'set-down', 'soul-tools', 'template-clear', 'types-web', 'web-0', 'web-1', 'web-2', 'web-3']);
  for (const job of JOBS) assert.deepEqual(runnerFor(job, 'souls-heavy', 'souls-light'), job.heavy ? 'souls-heavy' : job.light ? 'souls-light' : 'ubuntu-latest', job.name);
  assert.ok(jobsFor(['package.json']).include.some(j => j.light === true), 'the flag reaches the matrix');
});

test('routing fallback: with CI_HEAVY_RUNNER and CI_LIGHT_RUNNER unset every job is hosted', () => {
  for (const unset of ['', undefined]) for (const job of JOBS) assert.equal(runnerFor(job, unset, unset), 'ubuntu-latest', job.name);
});

test('ci.yml: qualify runs-on reads the matrix flag, and smoke stays hosted (#1162)', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const runsOn = /^  qualify:[\s\S]*?^    runs-on: (.*)$/m.exec(workflow)?.[1] ?? '';
  assert.equal(runsOn, "${{ github.event.pull_request && github.event.pull_request.head.repo.full_name != github.repository && 'ubuntu-latest' || matrix.heavy && vars.CI_HEAVY_RUNNER && (startsWith(vars.CI_HEAVY_RUNNER, '[') && fromJSON(vars.CI_HEAVY_RUNNER) || vars.CI_HEAVY_RUNNER) || matrix.light && vars.CI_LIGHT_RUNNER && (startsWith(vars.CI_LIGHT_RUNNER, '[') && fromJSON(vars.CI_LIGHT_RUNNER) || vars.CI_LIGHT_RUNNER) || 'ubuntu-latest' }}");
  assert.equal(/^  smoke:[\s\S]*?^    runs-on: (.*)$/m.exec(workflow)?.[1], 'ubuntu-24.04', 'GitHub-hosted, and 24.04: 26.04 lacks the fonts --with-deps asks apt for');
});

test('the soul-tools job runs on its own paths, full scope included, and on nothing else (#1111)', () => {
  for (const f of ['tools/soul-runtime/run.test.mjs', 'tools/soul-trace/tap.mjs', 'tools/lib/test-port.ts', 'tools/mars-fidelity/drop-node.mjs', 'tools/world-launcher/soul/eden.mjs', 'content/kinds/chair.json', 'packages/form-rules/src/index.ts']) assert.ok(names([f]).includes('soul-tools'), f);
  for (const f of ['apps/web/index.html', 'docs/testing.md', 'tools/world-launcher/launcher.mjs']) assert.ok(!names([f]).includes('soul-tools'), f);
  // #11205: tools tests import the page's modules or read its files by their text; a change there turned main red, unseen on its own pull request (#11155)
  for (const f of ['apps/web/src/App.tsx', 'apps/web/src/v2-engine/source/worker.ts', 'apps/web/src/v2-engine/source/node-record.ts', 'apps/web/src/v2-engine/history-worker.ts', 'apps/web/src/cdn-manifest.json', 'apps/web/test/new-check.cpu.mjs']) assert.ok(names([f]).includes('soul-tools'), f);
  assert.ok(names(['pnpm-lock.yaml']).includes('soul-tools'));
  assert.ok(!('paths' in jobsFor(['tools/soul-trace/x.test.mjs']).include.find(j => j.name === 'soul-tools')));
});

test('the physical manifest and its checker select the soul-tools leg', () => {
  for (const file of ['docs/design/physical-coordination-manifest.json', 'tools/physical-manifest/check.mjs', 'tools/physical-manifest/check.test.mjs']) {
    assert.deepEqual(names([file]), ['soul-tools']);
  }
  // #11205: the check reads the kit's lists of assets
  assert.ok(names(['packages/world-compiler/src/core-kit/furniture.json']).includes('soul-tools'));
  assert.ok(!names(['packages/world-compiler/src/joints.ts']).includes('soul-tools'));
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const tools = workflow.slice(workflow.indexOf('            soul-tools)'), workflow.indexOf('            kinds)'));
  assert.match(tools, /node --test tools\/physical-manifest\/check\.test\.mjs/);
});

test('the kinds job (case files) runs only when a kind, the form rules or the entry tools change; full scope never adds it (F1)', () => {
  for (const f of ['content/kinds/chair.json', 'packages/form-rules/cases/kettle.json', 'packages/form-rules/src/rules.ts', 'tools/entry/check.mjs', 'content/activities/party.json']) assert.ok(names([f]).includes('kinds'), f);
  // #11205: format.test.mjs and roams.test.mjs read these two of the page's files by their text
  for (const f of ['apps/web/src/v2-engine/creator-kinds.ts', 'apps/web/src/creatures/looks.ts']) assert.ok(names([f]).includes('kinds'), f);
  assert.ok(!names(['apps/web/src/main.ts']).includes('kinds'));
  for (const f of ['pnpm-lock.yaml', '.github/workflows/ci.yml', 'packages/kernel/src/x.ts', 'content/worlds/eden/map.json', 'content/asks/a.json', 'tools/world-launcher/soul/eden.mjs']) assert.ok(!names([f]).includes('kinds'), f);
  assert.ok(names(['pnpm-lock.yaml', 'content/kinds/chair.json']).includes('kinds'), 'full scope with a kind in it still runs the kinds');
  assert.ok(names(null).includes('kinds'), 'the daily and manual full runs run them');
  const job = jobsFor(['content/kinds/chair.json']).include.find(j => j.name === 'kinds');
  assert.ok(!('paths' in job) && !('pathsOnly' in job));
});

test('#9806: the set-down job runs on an entry, a kind of the kit, a template or what draws them, and on nothing else; it pulls the stored meshes it reads', () => {
  for (const f of ['content/kinds/furniture/table.json', 'packages/world-compiler/src/core-kit/families/mars.family.ts', 'packages/generators/src/kit.ts', 'apps/web/src/gen-mesh/kit.mesh.ts', 'worlds/templates/mars-two.json', 'content/worlds/mars/map.json', 'worlds/core-assets/renditions.json', 'v2/tools/import-eden/bake/bake.ts', 'tools/set-down/known.json', 'tools/entry/look.mjs', 'tools/mesh-floors/tops.mjs']) assert.ok(names([f]).includes('set-down'), f);
  for (const f of ['pnpm-lock.yaml', '.github/workflows/ci.yml', 'apps/web/src/main.ts', 'v2/crates/sim/src/lib.rs', 'packages/kernel/src/x.ts', 'tools/entry/check.mjs', 'worlds/patches/a/batch.json']) assert.ok(!names([f]).includes('set-down'), f);
  assert.ok(names(null).includes('set-down'), 'the daily and manual full runs run it');
  assert.equal(outputsFor(['tools/set-down/known.json']).unscoped, '');
});

test('#10061: the template check runs on a template, on what its facts come from and on its own files, and on nothing else', () => {
  for (const f of ['worlds/templates/eden-2026.json', 'worlds/templates/pond-village/facts.json', 'content/known-kinds.json', 'tools/template-clear/clear.mjs', 'tools/template-clear/known.json', 'content/kinds/furniture/table.json', 'content/worlds/eden/map.json', 'packages/generators/src/road.ts', 'packages/world-compiler/src/core-kit/play.json']) assert.ok(names([f]).includes('template-clear'), f);
  for (const f of ['pnpm-lock.yaml', '.github/workflows/ci.yml', 'apps/web/src/gen-mesh/areas.mesh.ts', 'worlds/patches/a/batch.json']) assert.ok(!names([f]).includes('template-clear'), f);
  assert.ok(names(null).includes('template-clear'), 'the daily and manual full runs run it');
  assert.equal(outputsFor(['tools/template-clear/known.json']).unscoped, '');
});

const PIN_JOBS = ['client-cli', 'decoder', 'launcher-fast', 'ops-tools', 'pickup', 'playtest', 'soul-tools', 'v2-client', 'v2-optimised', 'v2-rust', 'v2-wasm'];
test('K36b: a pin-only change runs the pick-up check and every job whose tests read the pinned client, no other; the pick-up\'s own files add it', () => {
  // 0.159: and ops-tools, which starts the pinned release's chat-app connector as the release's move does; #7969: and
  // the client leg, whose walk drives the pinned release (and the kit it carries) against this world
  // #8840: and soul-tools, whose test holds docs/site/client to the client the pin names
  assert.deepEqual(names(['v2/client/release.json']).sort(), PIN_JOBS);
  assert.deepEqual(names(['v2/client/release.json', 'changes/k36b.md']).sort(), PIN_JOBS);
  // #12128: 0.6.44's pin merged with a row of v2-rust red (away-scale.test.mjs measures the pinned release's turn prompt).
  // Whoever fetches the pinned client needs the token ci.yml gives by name, so that line is the list of its readers. Left
  // out: the jobs of the full runs alone, and `web`, whose one reader (creator-build.test.ts) the decoder job runs.
  const line = readFileSync(new URL('../workflows/ci.yml', import.meta.url), 'utf8').split('\n').find(l => l.includes('GH_TOKEN') && l.includes('"pickup"'));
  const [kinds, legs] = [...line.matchAll(/fromJSON\('(\[[^']*\])'\)/g)].map(m => JSON.parse(m[1]));
  const picked = jobsFor(['v2/client/release.json']).include, runs = [...kinds.filter(k => !['web', 'launcher', 'playtest-nightly'].includes(k)), ...legs.filter(l => l !== 'worldd-nightly').map(l => `v2-${l}`)];
  assert.deepEqual(runs.filter(k => !picked.some(j => (j.leg ? `v2-${j.leg}` : j.kind) === k)), [], 'a job that fetches the pinned client is not picked by a new pin');
  assert.ok(launcherFastFiles(['v2/client/release.json']).includes('tools/world-launcher/release-item.test.mjs'), 'it runs the pinned client\'s news');
  assert.ok(V2_PATHS.client.test('v2/client/release.json') && V2_PATHS.rust.test('v2/client/release.json') && !V2_PATHS.sim.test('v2/client/release.json'));
  for (const f of ['v2/client/pin.mjs', 'v2/client/pin.test.mjs', 'v2/client/test/compat/upgrade-compat.test.mjs', 'v2/client/test/compat/pinned/pinned.test.mjs', 'v2/client/served/switch.mjs']) assert.ok(names([f]).includes('pickup'), f);
  for (const f of ['v2/client/served/served.test.mjs', 'v2/crates/replica/src/intents.rs', 'pnpm-lock.yaml']) assert.ok(!names([f]).includes('pickup'), f);
  assert.ok(names(null).includes('pickup'), 'the daily and manual full runs run it');
});

test('#5744: the decoder job runs on a replica, lockfile or decoder-test change and in the full runs, never on other launcher or page files', () => {
  for (const f of ['v2/crates/replica/src/intents.rs', 'v2/Cargo.lock', 'tools/world-launcher/canonical-appearance.mjs', 'tools/world-launcher/canonical-appearance.test.mjs', 'apps/web/src/v2-engine/creator-build.ts', 'apps/web/src/v2-engine/creator-build.test.ts']) assert.ok(names([f]).includes('decoder'), f);
  for (const f of ['tools/world-launcher/server.mjs', 'apps/web/src/v2-engine/bridge.ts', 'v2/crates/sim/src/lib.rs', 'pnpm-lock.yaml', '.github/workflows/ci.yml']) assert.ok(!names([f]).includes('decoder'), f);
  assert.ok(names(null).includes('decoder'), 'the daily and manual full runs run it');
});

test('#8771: every file of tools/floaters is checked by the floaters job, which installs its lock file and runs the tools', () => {
  for (const f of ['package-lock.json', 'package.json', 'build-assets.mjs', 'sources.mjs', 'preview.mjs', 'preview-entry.ts', 'policy-table.mjs']) {
    const o = outputsFor([`tools/floaters/${f}`]);
    assert.deepEqual([o.matrix.map(j => j.name), o.any, o.unscoped], [['floaters'], 'true', ''], f);
  }
  for (const f of ['tools/floaters-x/a.mjs', 'mars/viewer/app/engine-view/floaters.ts', 'pnpm-lock.yaml']) assert.ok(!names([f]).includes('floaters'), f);
  assert.ok(names(null).includes('floaters'), 'the daily and manual full runs run it');
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const leg = /^\s+floaters\)\n[\s\S]*?;;/m.exec(workflow)?.[0] ?? '';
  assert.match(leg, /npm ci --prefix tools\/floaters --ignore-scripts/);
  assert.match(leg, /node --test tools\/floaters\/floaters\.test\.mjs/);
});

const V2_NAMES = ['v2-rust', 'v2-sim', 'v2-worldd', 'v2-worldd-long', 'v2-worldd-slow', 'v2-worldd-edit-0', 'v2-worldd-edit-1', 'v2-worldd-edit-2', 'v2-wasm', 'v2-client', 'v2-optimised'];
test('a v2/-only change runs the v2 legs alone, scope none; v2 runs on nothing else (K15, #2637)', () => {
  // the lockfile also selects the decoder tests (#5744), which build the replica package it pins
  for (const [files, also] of [[['v2/x.rs'], []], [['v2/crates/seed/src/lib.rs', 'v2/docs/TRUNK.md', 'v2/Cargo.lock'], ['decoder']]]) {
    assert.deepEqual(names(files), [...V2_NAMES, ...also], files.join());
    assert.deepEqual(jobsFor(files).include.filter(j => j.kind === 'v2').map(j => j.leg), V2_LEGS);
    assert.equal(jobsFor(files).scope, 'none');
    assert.equal(smokeFor(files), true, 'the smoke draws a world of the new engine (#6564)');
  }
  for (const f of ['packages/kernel/src/x.ts', 'apps/web/src/App.tsx', 'docs/testing.md', 'tools/v2/x.mjs']) assert.ok(!names([f]).some(n => n.startsWith('v2')), f);
  for (const n of V2_NAMES) assert.ok(names(['pnpm-lock.yaml']).includes(n), `full scope includes ${n}`);
  assert.ok(!('paths' in jobsFor(['v2/x.rs']).include[0]));
});

test('#9266: the three parts of worldd\'s edit_served hold every test once, and near as many each', () => {
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  const part = /^edit_part\(\) \{.*\}$/m.exec(ci)?.[0];
  for (const n of [1, 2, 3, 7, 1014]) {
    const all = Array.from({ length: n }, (_, i) => `a_module::test_${i}`);
    const parts = [0, 1, 2].map(k => execFileSync('bash', ['-c', `${part}; edit_part ${k}`], { input: `${all.join('\n')}\n`, encoding: 'utf8' }).split('\n').filter(Boolean));
    assert.deepEqual(parts.flat().sort(), [...all].sort());
    const sizes = parts.map(p => p.length);
    assert.ok(Math.max(...sizes) - Math.min(...sizes) <= 1, sizes.join());
  }
  assert.match(ci, /for k in 0 1 2; do if on "worldd-edit-\$k"; then tests_worldd_edit "\$k"; fi; done/);
});

// The affected-paths split (21 Nov): each v2 leg runs on its own inputs (V2_PATHS), in pull_request and merge_group runs
// alike; a changelog fragment beside code no longer reads as an unmapped path that runs every job.
const plan = (files, event = 'merge_group') => run('--files', files.join(','), '--event', event);
test('affected paths: a client-only change runs the client, optimised, rust and sim legs, not worldd or WASM', () => {
  for (const event of ['merge_group', 'pull_request']) {
    const p = run('--files', 'v2/client/served/calendar.test.mjs,changes/x.md', '--event', event, '--labels', '["merge:ready"]');
    assert.deepEqual([p.scope, p.matrix, p.smoke], ['none', ['v2-rust', 'v2-sim', 'v2-client', 'v2-optimised'], 'true'], event);
  }
  // #7364: the pinned client's source module also runs WASM, whose tools/facts reads the pinned client's history
  assert.deepEqual(names(['v2/client/test/compat/pinned/source.mjs']), ['v2-rust', 'v2-sim', 'v2-wasm', 'v2-client', 'v2-optimised', 'pickup']);
});
test('affected paths: a page-only change runs the client, optimised, rust and sim legs', () => {
  assert.deepEqual(plan(['v2/web/src/draw/main.ts', 'changes/x.md']).matrix, ['v2-rust', 'v2-sim', 'v2-client', 'v2-optimised']);
  assert.deepEqual(names(['v2/web/src/hatch/hatch.browser.mjs']), ['v2-rust', 'v2-sim', 'v2-client', 'v2-optimised']);
  assert.deepEqual(names(['v2/web/package-lock.json']), ['v2-rust', 'v2-sim', 'v2-client', 'v2-optimised']);
  // #7672: the entries runner builds and its tests run on the optimised leg; the kinds leg runs the rest of tools/entry.
  for (const f of ['tools/entry/v2/src/main.rs', 'tools/entry/v2.mjs', 'tools/entry/v2-runner.test.mjs']) assert.ok(V2_PATHS.optimised.test(f) && names([f]).includes('v2-optimised') && names([f]).includes('kinds'), f);
});
test('affected paths: a change of the page\'s stream reader, or of its tests on a real world, runs the client leg, which runs them', () => {
  for (const f of ['apps/web/src/v2-engine/source/worker.ts', 'apps/web/src/v2-engine/owner-mailbox.ts', 'apps/web/src/v2-engine/course-samples.ts', 'apps/web/served/live.test.ts']) {
    assert.deepEqual(names([f]).filter(n => n.startsWith('v2')), ['v2-client'], f);
    assert.equal(jobsFor([f]).include.find(j => j.leg === 'client').pnpm, true, 'they import the page\'s modules');
  }
  assert.deepEqual(names(['apps/web/src/App.tsx']).filter(n => n.startsWith('v2')), []);
  assert.match(readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8'), /^if on client; then\n.* page_served; /m);
});
test('affected paths: a Rust, workspace or v2 tools change runs every v2 leg and nothing else', () => {
  for (const f of ['v2/crates/sim/src/lib.rs', 'v2/Cargo.lock', 'v2/Cargo.toml', 'v2/clippy.toml', 'v2/rust-toolchain.toml', 'v2/tools/ci.sh', 'v2/tools/ops/stores.json', 'v2/newdir/x.rs'])
    assert.deepEqual(plan([f, 'changes/x.md']).matrix, f === 'v2/Cargo.lock' ? [...V2_NAMES, 'decoder'] : V2_NAMES, f);
});
test('affected paths: content the v2 world loads runs every v2 leg; other content does not', () => {
  for (const f of ['content/kinds/seating/bench.json', 'content/moves/sit.json', 'content/worlds/eden/map.json']) assert.deepEqual(names([f]).filter(n => n.startsWith('v2')), V2_NAMES, f);
  assert.deepEqual(names(['content/asks/a.json']), ['soul-tools']);
  // content the v2 legs never read selects none of them (an unmapped folder still runs every job, through full scope)
  for (const f of ['content/asks/a.json', 'content/tunes/a.json', 'content/library/a.json']) assert.ok(V2_LEGS.every(leg => !V2_PATHS[leg].test(f)), f);
  // #9218: but the slides' library, which the world serves its clients, runs the worldd leg, whose tests make the record
  assert.ok(V2_PATHS.worldd.test('content/library/pictures.json') && !V2_PATHS.rust.test('content/library/pictures.json'));
  // content/worlds stays unmapped for today's gate (today's server loads it), so every job runs
  assert.deepEqual(names(['content/worlds/eden/map.json']).filter(n => n !== 'set-down' && n !== 'template-clear'), FULL);
});
test('#7058: Eden\'s template and its showcase plans run the optimised leg, which applies every plan to current Eden, and the client leg', () => {
  for (const f of ['worlds/templates/eden-2026.json', 'worlds/patches/eden-2026-showcase-music-band-20261207/batch.json', 'v2/tools/import-eden/showcase/plans.test.mjs'])
    for (const leg of ['client', 'optimised']) assert.ok(V2_PATHS[leg].test(f) && names([f]).includes(`v2-${leg}`), `${leg}: ${f}`);
  for (const leg of ['client', 'optimised']) assert.ok(!V2_PATHS[leg].test('worlds/patches/mars-about-20261205/batch.json'));
});
test('#6399: a change to the gateway, the replica, the world, the directory or the kinds runs the pinned client\'s walk', () => {
  for (const f of ['v2/crates/gatewayd/src/lib.rs', 'v2/crates/replica/src/intents.rs', 'v2/crates/worldd/src/main.rs', 'v2/crates/directoryd/src/main.rs', 'content/kinds/doors/door.json'])
    assert.ok(names([f]).includes('v2-client'), f);
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  assert.match(/^client_steps\(\) \{[\s\S]*?^\}/m.exec(ci)?.[0] ?? '', /^step client-pinned-walk pinned_walk$/m);
  assert.match(/^pinned_walk\(\) \{[\s\S]*?^\}/m.exec(ci)?.[0] ?? '', /client\/test\/compat\/pinned\/walk\.test\.mjs/);
  // the pick-up job builds no engine: it runs the compatibility tests that need none
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.doesNotMatch(/^\s+pickup\)\n[\s\S]*?;;/m.exec(workflow)?.[0] ?? '', /pinned\/\*|walk\.test/);
});
test('affected paths: a Soul Actions case runs the rust and sim legs, which check it on the Rust rules (#6364), and the optimised leg, whose entries runner reads it', () => {
  for (const f of ['packages/form-rules/cases/kettle.json', 'packages/form-rules/cases/who/vehicles.json'])
    assert.deepEqual(names([f]).filter(n => n.startsWith('v2')), ['v2-rust', 'v2-sim', 'v2-optimised'], f);
  assert.equal(V2_PATHS.rust.test('packages/form-rules/src/rules.ts'), false);
});
test('affected paths: v2 docs run no leg (#7364: the pinned client carries its own MCP page)', () => {
  assert.deepEqual(names(['v2/docs/TRUNK.md']), []);
  assert.deepEqual(names(['v2/docs/site/mcp.md']), []);
});
test('affected paths: a changelog fragment beside code selects nothing itself; beside .github or the lockfile, everything runs', () => {
  assert.deepEqual(names(['apps/web/src/App.tsx', 'changes/x.md']), names(['apps/web/src/App.tsx']));
  assert.notEqual(jobsFor(['apps/web/src/App.tsx', 'changes/x.md']).scope, 'full');
  for (const f of ['.github/workflows/ci.yml', 'pnpm-lock.yaml', 'package.json'])
    assert.deepEqual(names([f, 'changes/x.md']), FULL, f);
  assert.deepEqual(names(['changes/x.md']), []);
});
test('affected paths: the leg map matches what v2/tools/ci.sh runs in each leg', () => {
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  // rust leg: the origin tests import the pinned client and the page; sim leg: the hatch step; wasm leg: tools/facts
  // #9723: the checks that build nothing run on the sim leg too, and only the tests and the hatch can be left out
  assert.match(ci, /if on sim; then\n  rust_checks; lints\n  \[\[ \$skip == sim-tests \]\] \|\| tests_sim\n  wasm_pkg\n  \[\[ \$skip == sim-tests \]\] \|\| hatch\n  rules_equal\nfi/);
  assert.match(ci, /if on rust; then\n  tests_rest; small_node; small_node2\n/);
  // #9490: Clippy and the form rules in WASM moved from rust to sim, so sim runs whenever rust does
  for (const f of ['v2/crates/replica/src/lib.rs', 'v2/tools/ops/src/main.rs', 'v2/Cargo.lock', 'v2/clippy.toml', 'packages/form-rules/cases/x.json', 'v2/web/src/x.ts', 'v2/client/x.mjs']) {
    assert.ok(V2_PATHS.sim.test(f) && V2_PATHS.rust.test(f), f);
  }
  assert.match(ci, /node web\/src\/hatch\/hatch\.node\.mjs && node web\/src\/hatch\/hatch\.browser\.mjs/);
  const origin = readFileSync(fileURLToPath(new URL('../../v2/tools/origin/origin.test.mjs', import.meta.url)), 'utf8');
  assert.match(origin, /\.\.\/\.\.\/client\/test\/compat\/pinned\/source\.mjs/); assert.match(origin, /\.\.\/\.\.\/web\/src\//);
  const facts = readFileSync(fileURLToPath(new URL('../../v2/tools/facts/history.mjs', import.meta.url)), 'utf8');
  assert.match(facts, /client\/test\/compat\/pinned\/source\.mjs/);   // #7364: the pinned client's history
  assert.equal(V2_PATHS.worldd.test('v2/client/served/x.mjs') || V2_PATHS.wasm.test('v2/web/src/x.ts'), false);
});

test('ci.yml: the v2 job skips the pnpm install and runs v2/tools/ci.sh on the pinned toolchain', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const qualify = /^  qualify:[\s\S]*?(?=^  \S)/m.exec(workflow)?.[0] ?? '';
  assert.match(qualify, /if: matrix\.kind != 'v2' \|\| matrix\.pnpm\n\s+run: pnpm install --frozen-lockfile/);
  assert.match(qualify, /^\s+v2\)\n.*\n\s+bash v2\/tools\/ci\.sh "\$V2_LEG"$/m);
  assert.match(qualify, /V2_LEG: \$\{\{ matrix\.leg \}\}/);
  assert.match(qualify, /rust-toolchain\.toml/);
  assert.match(qualify, /key: v2-cargo-.*hashFiles\('v2\/rust-toolchain\.toml', 'v2\/Cargo\.lock'\)/);
});

test('unmapped paths (lockfile, .github) run every job; mars/ every job but the v2 legs that never read it (#9723)', () => {
  for (const f of ['pnpm-lock.yaml', '.github/workflows/ci.yml', 'mars/viewer/engine/bodies/models.ts']) assert.deepEqual(names([f]), FULL, f);
  assert.deepEqual(names(['mars/viewer/x.js']), MARS);
});

// #9723: folders whose readers are known run those legs only.
const v2Of = files => names(files).filter(n => n.startsWith('v2-')).map(n => n.slice(3));
const WORLDD = V2_LEGS.filter(l => l.startsWith('worldd'));
/** What each real pull request changed, and the v2 legs it needs: all ten ran for each. */
const REAL = [
  ['#9667', ['apps/web/src/v2-engine/hand-after-a-reach.test.ts', 'mars/viewer/app/engine-view/humans.ts'], ['client', 'optimised']],
  ['#9655', ['apps/web/src/v2-engine/bridge.ts', 'apps/web/src/v2-engine/takes.ts', 'mars/viewer/app/engine-view/humans.ts', 'mars/viewer/app/engine-view/take-replay.ts'], ['client', 'optimised']],
  ['#9632', ['v2/docs/runbook/restore.md', 'v2/tools/ops/restore-after-release.test.mjs', 'v2/tools/ops/src/world_restore.rs', 'v2/tools/ops/world-restore.sh'], ['rust', 'sim', 'client']],
  ['#9653', ['v2/crates/worldd/tests/carry_served/floors.rs', 'v2/crates/worldd/tests/restart_owed.rs', 'v2/crates/worldd/tests/stage_restart.rs'], ['sim', ...WORLDD]],
];
test('#9723: real pull requests run only the v2 legs that read what they changed, and two together the legs of both', () => {
  for (const [pr, files, legs] of REAL) {
    assert.deepEqual(v2Of(files), legs, pr);
    assert.deepEqual(v2Of([...files, 'changes/x.md']), legs, `${pr} with a fragment`);
  }
  for (const [a, filesA, legsA] of REAL) for (const [b, filesB, legsB] of REAL)
    assert.deepEqual(v2Of([...filesA, ...filesB]), V2_LEGS.filter(l => legsA.includes(l) || legsB.includes(l)), `${a} and ${b}`);
});
test('#9723: a file no rule knows still runs everything, alone or beside files whose readers are known', () => {
  for (const unknown of ['pnpm-lock.yaml', '.github/scripts/ci-scope.mjs', 'vendor/x.js', 'a-new-folder/x.rs']) {
    assert.deepEqual(names([unknown]), FULL, unknown);
    for (const [pr, files] of REAL) assert.deepEqual(names([...files, unknown]), FULL, `${pr} and ${unknown}`);
    assert.ok(!jobsFor([...REAL[2][1], unknown]).include.some(j => j.skip), `${unknown}: no step is left out`);
  }
  // a file of v2's that is in no known folder runs every v2 leg beside one that is
  for (const f of ['v2/newdir/x.rs', 'v2/crates/worldd/src/main.rs', 'v2/tools/ci.sh', 'v2/tools/ops/backup/src/lib.rs', 'v2/tools/ops/stores.json'])
    assert.deepEqual(v2Of([...REAL[3][1], f]), V2_LEGS, f);
});
test('#9723: a full run has every leg and leaves no step out', () => {
  for (const event of FULL_EVENTS) {
    const { matrix } = outputsFor([], event);
    for (const leg of V2_LEGS) assert.ok(matrix.some(j => j.leg === leg), `${event}: ${leg}`);
    assert.ok(!matrix.some(j => 'skip' in j), event);
  }
});

/** The code of v2 and of the entry tools: [path, its lines that are no comment, joined]. */
const CODE = () => execFileSync('git', ['ls-files', '-z', 'v2', 'tools/entry'], { cwd: REPO, encoding: 'utf8', maxBuffer: 64 << 20 }).split('\0')
  .filter(f => /\.(rs|mjs|ts|sh|toml)$/.test(f) && existsSync(join(REPO, f)))
  .map(f => [f, readFileSync(join(REPO, f), 'utf8').split('\n').filter(l => !/^\s*(\/\/|#(?!\[)|\*|\/\*)/.test(l)).join('\n')]);
const REPO = fileURLToPath(new URL('../../', import.meta.url));
/** Who names a file in a known folder from outside it, and the legs that run the namer ([]: a bench or a tool no leg runs).
 * A new one fails the test below: find the leg that runs it (v2/tools/ci.sh), add it here, and see that the folder's `legs`
 * have it, or take the file it reads off the list. */
const NAMED_BY = {
  'mars/': [[/^v2\/web\//, ['client', 'optimised']], [/^v2\/tools\/import-body\//, ['optimised']], [/^v2\/tools\/ops\/cutover\/rehearse-switch\.mjs$/, []],
    [/^tools\/entry\/draws\.mjs$/, []],   // draws.mjs: the kinds leg, which its own paths pick
    [/^v2\/tools\/dev\/copy-page\.mjs$/, []]],   // no v2 leg: ci.yml's smoke job (copy.smoke.mjs), which a change under mars/ alone starts only in the nightly full run
  'v2/crates/worldd/tests/': [[/^v2\/tools\/ci\.sh$/, WORLDD], [/^v2\/crates\/worldd\/src\/(?:.*\/)?tests\.rs$/, ['worldd']], [/^v2\/tools\/bench\/crowd-gate\/run\.sh$/, []]],
  'v2/tools/ops/': [[/^v2\/Cargo\.toml$/, ['rust', 'sim']], [/^v2\/tools\/ci\.sh$/, ['rust', 'client']], [/^v2\/tools\/origin\//, ['rust']], [/^v2\/crates\/supervisor\/tests\/unit\.rs$/, ['rust']],
    [/^v2\/tools\/templates\/publish\.test\.mjs$/, ['client']], [/^v2\/client\/served\/served\.test\.mjs$/, ['client']],
    [/^v2\/crates\/worldd\/tests\/first_walk\.rs$/, []],   // names it only as why its `drill_` cases are ignored: no leg runs those, the nightly restore-drill.yml does
    [/^v2\/(?:crates\/supervisor\/runs\/|tools\/bench\/stage2a\/|tools\/dev\/run\.sh$)/, []]],
};
test('#9723: each place in the code that names a file of a known folder is run by one of the folder\'s legs', () => {
  const NAMES = { 'mars/': /(?<![\w/.-])(?:(?:\.\.\/)+)?(mars\/(?:viewer|scripts)\/[\w./-]*)/g, 'v2/crates/worldd/tests/': /worldd\/tests\/([\w./-]*)/g, 'v2/tools/ops/': /(?:tools\/|\.\.\/)ops\/([\w@./-]*)/g };
  const legsOf = f => KNOWN_READERS.find(k => k.path.test(f))?.legs, seen = Object.fromEntries(Object.keys(NAMES).map(k => [k, 0]));
  for (const [file, code] of CODE()) for (const [folder, re] of Object.entries(NAMES)) {
    if (file.startsWith(folder)) continue;
    for (const [, rest] of code.matchAll(re)) {
      const target = folder === 'mars/' ? rest : folder + rest, legs = legsOf(`${target}/`) && legsOf(target);   // (a folder may be named without its slash)
      if (!legs) continue;   // off the list: it runs every leg
      seen[folder]++;
      const by = NAMED_BY[folder].find(([who]) => who.test(file));
      assert.ok(by, `${file} reads ${target}: which leg runs it? See NAMED_BY`);
      for (const leg of by[1]) assert.ok(legs.includes(leg), `${file}, on the ${leg} leg, reads ${target}`);
    }
  }
  for (const [folder, n] of Object.entries(seen)) assert.ok(n > 0, `${folder}: the search finds its readers`);
  // named in parts, or only looked for: these files are off the list
  const wear = /\[\['worldd', '(\w+)'/.exec(readFileSync(join(REPO, 'v2/tools/import-body/prepare.mjs'), 'utf8'));
  for (const f of [`v2/crates/worldd/tests/${wear[1]}.rs`, 'v2/crates/worldd/tests/acts/crowd_gate.rs', 'v2/crates/worldd/tests/end_group/mod.rs', 'v2/tools/ops/stores.json', 'v2/tools/ops/backup/src/lib.rs', 'mars/viewer/engine/bodies/models.ts']) {
    assert.ok(existsSync(join(REPO, f)), f);
    assert.equal(legsOf(f), undefined, f);
  }
});
test('#9723: a renamed file counts under both names, so the legs that read the old one run', () => {
  const dir = mkdtempSync(join(tmpdir(), 'ci-scope-9723-')), git = (...a) => execFileSync('git', ['-C', dir, '-c', 'user.name=t', '-c', 'user.email=t@example.com', ...a], { encoding: 'utf8' });
  try {
    const wear = 'v2/crates/worldd/tests/wear.rs', kit = 'v2/crates/replica/fixtures/kit.txt';
    git('init', '-q', '-b', 'main');
    for (const f of [wear, kit]) { mkdirSync(join(dir, dirname(f)), { recursive: true }); writeFileSync(join(dir, f), `${f}\n`.repeat(40)); }
    git('add', '-A'); git('commit', '-qm', 'a');
    git('mv', wear, 'v2/crates/worldd/tests/wear2.rs'); git('mv', kit, 'v2/crates/worldd/tests/kit.txt'); git('commit', '-qm', 'b');
    const files = changedFiles('HEAD~1', 'HEAD', git);
    assert.deepEqual(files.sort(), [kit, 'v2/crates/worldd/tests/kit.txt', wear, 'v2/crates/worldd/tests/wear2.rs'].sort());
    assert.deepEqual(deletedFiles('HEAD~1', 'HEAD', git).sort(), [kit, wear].sort());
    for (const pair of [files.filter(f => /wear/.test(f)), files.filter(f => /kit/.test(f))]) assert.deepEqual(v2Of(pair), V2_LEGS, pair.join());
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
/** Each crate's folder and the folders its manifest's `path` dependencies name, a test's own included. */
const crates = () => new Map(CODE().filter(([f]) => /(^|\/)Cargo\.toml$/.test(f) && f !== 'v2/Cargo.toml').map(([f, toml]) => [dirname(f), [...toml.matchAll(/path\s*=\s*"(\.[^"]*)"/g)].map(m => join(dirname(f), m[1]))]));
test('#9723: no crate is built with the ops crate, and sim is built with none of what its tests are said not to read', () => {
  const all = crates();
  assert.ok(all.size > 25 && all.get('v2/crates/worldd').includes('v2/tools/ops/backup'), `${all.size} crates read`);
  for (const [crate, deps] of all) assert.ok(!deps.includes('v2/tools/ops'), crate);
  const built = new Set(['v2/crates/sim']);
  for (const c of built) for (const d of all.get(c) ?? []) built.add(d);
  assert.deepEqual([...built].sort(), ['v2/crates/replica', 'v2/crates/sim', 'v2/crates/skills', 'v2/tools/import-eden', 'v2/tools/testworld']);
  for (const c of built) assert.ok(!NOT_SIM.test(`${c}/src/lib.rs`), c);
  // nor do their sources walk the crates' folder or v2/ whole. The one that did, sim's look for a second weather field, is a
  // rule of tools/arch now; the skill wall's test makes a throwaway crate from replica and the lock file alone
  for (const [file, code] of CODE()) if (file.endsWith('.rs') && file !== 'v2/crates/skills/tests/wall.rs' && [...built].some(c => file.startsWith(`${c}/`)))
    assert.doesNotMatch(code, /"(?:\{\w*\})?\/?\.\.(?:\/\.\.)?\/?"/, file);
  // nor open a file there
  for (const [file, code] of CODE()) if (file.endsWith('.rs') && [...built].some(c => file.startsWith(`${c}/`)))
    for (const [, crate] of code.matchAll(/"[^"\n]*\.\.\/((?:v2\/crates\/)?(?:worldd|gatewayd|directoryd|supervisor|assets|machines|listen|ops|web|client|apps|mars|docs))\//g)) assert.fail(`${file} opens ${crate}`);
});
test('#9723: the sim leg leaves its tests out only when nothing changed that they read, and ci.sh knows the word', () => {
  const skip = files => jobsFor(files).include.find(j => j.leg === 'sim')?.skip;
  for (const files of [['v2/crates/worldd/src/main.rs'], ['v2/web/src/draw/main.ts', 'apps/web/src/main.ts'], ['v2/client/served/serve.mjs', 'v2/docs/release.md'], REAL[2][1], REAL[3][1]]) assert.equal(skip(files), 'sim-tests', files[0]);
  for (const f of ['v2/crates/sim/src/lib.rs', 'v2/crates/replica/src/lib.rs', 'v2/crates/skills/src/lib.rs', 'v2/tools/import-eden/src/lib.rs', 'v2/tools/testworld/src/lib.rs', 'v2/web/src/hatch/hatch.node.mjs', 'v2/Cargo.lock', 'v2/tools/ci.sh',
    'content/kinds/seating/bench.json', 'packages/form-rules/cases/kettle.json', '.github/workflows/ci.yml']) assert.equal(skip(['v2/crates/worldd/src/main.rs', f]), undefined, f);
  const ci = readFileSync(join(REPO, 'v2/tools/ci.sh'), 'utf8'), workflow = readFileSync(join(REPO, '.github/workflows/ci.yml'), 'utf8');
  assert.match(workflow, /V2_SKIP: \$\{\{ matrix\.skip \}\}/);
  assert.match(ci, /^skip=\$\{V2_SKIP:-\}$/m);
  const wrong = spawnSync('bash', [join(REPO, 'v2/tools/ci.sh'), 'sim'], { encoding: 'utf8', env: { ...process.env, V2_SKIP: 'lints' } });
  assert.deepEqual([wrong.status, wrong.stderr.trim()], [2, "ci.sh: unknown V2_SKIP 'lints'"]);
});

test('matrix entries keep the shape the workflow expects', () => {
  for (const job of jobsFor(['package.json']).include) {
    assert.ok(job.name && job.kind && typeof job.assets === 'boolean');
    assert.ok(!('steps' in job));
  }
});

test('no usable base means run everything', () => {
  assert.equal(changedFiles(''), null);
  assert.equal(changedFiles('0000000000000000000000000000000000000000'), null);
  assert.equal(changedFiles('abc', 'def', () => { throw Error('bad ref'); }), null);
  assert.deepEqual(changedFiles('abc', 'def', () => 'a\nb\n'), ['a', 'b']);
});

test('the local smoke runs for web, e2e, v2 and its start\'s changes, or with no base; not for the old server (#6564)', () => {
  for (const f of ['apps/web/src/main.ts', 'e2e/local-smoke.mjs', 'v2/crates/worldd/src/serve.rs', 'v2/web/src/main.ts', 'tools/playtest/arena/new-engine/old-page.mjs']) assert.equal(smokeFor([f]), true, f);
  for (const f of ['docs/testing.md', 'packages/kernel/src/x.ts', 'tools/playtest/x.mjs', 'apps/webby/x', 'v2x/y']) assert.equal(smokeFor([f]), false, f);
  assert.equal(smokeFor(null), true);
});

// Music source changes must retain the web generation/composition checks after leaving vendor/.
test('owned music source selects web build, web tests and package checks', () => {
  const names = jobsFor(['packages/music/source/site/pieces/pixel-town.js']).include.map(j => j.name);
  assert.deepEqual(names.sort(), ['packages', 'types-web', 'web-0', 'web-1', 'web-2', 'web-3']);
});

test('the daily run and manual runs check everything; pull request, merge group and push runs stay scoped', () => {
  const script = fileURLToPath(new URL('./ci-scope.mjs', import.meta.url));
  const plan = event => JSON.parse(execFileSync(process.execPath, [script, '--files', 'docs/a.md', '--event', event], { encoding: 'utf8', env: { ...process.env, GITHUB_OUTPUT: '', GITHUB_STEP_SUMMARY: '' } }));
  assert.deepEqual(FULL_EVENTS, ['schedule', 'workflow_dispatch']);
  for (const event of FULL_EVENTS) {
    const p = plan(event);
    assert.equal(p.scope, 'full', event);
    assert.deepEqual(p.matrix, FULL_RUN, event);
    assert.equal(p.smoke, 'true', event);
  }
  for (const event of ['pull_request', 'merge_group', 'push']) {
    const p = plan(event);
    assert.equal(p.scope, 'none', event);
    assert.deepEqual(p.matrix, [], event);
  }
  // ci.yml passes the event to the scope step, and only takes pushes to main.
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.match(workflow, /ci-scope\.mjs --base "\$BASE" --head "\$HEAD_SHA" --event "\$EVENT"/);
  assert.match(workflow, /push:\n\s+branches: \[main\]/);
});

// #6562: tools/god-skill keeps only what kept code imports (the furnish recipes and libraries); its tests went with the
// old god CLI, so no job runs them and none is left.
test('no job runs god-skill tests, and tools/god-skill holds none', async () => {
  assert.deepEqual(JOBS.filter(j => j.godSkill).map(j => j.name), []);
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.ok(!workflow.includes('GOD_SKILL'));
  const { readdirSync } = await import('node:fs');
  const root = fileURLToPath(new URL('../../tools/god-skill/', import.meta.url));
  assert.deepEqual(readdirSync(root, { recursive: true }).filter(f => /\.test\.mjs$/.test(f) && !f.includes('node_modules')), []);
});

// The CI window (#913, docs/testing.md#ci-window).
const script = fileURLToPath(new URL('./ci-scope.mjs', import.meta.url));
const run = (...args) => JSON.parse(execFileSync(process.execPath, [script, ...args], { encoding: 'utf8', env: { ...process.env, GITHUB_OUTPUT: '', GITHUB_STEP_SUMMARY: '' } }));

test('window: every ready PR is open with no label; only drafts are closed; other events are never windowed', () => {
  assert.equal(windowFor({ event: 'pull_request' }).open, true);
  assert.equal(windowFor({ event: 'pull_request', draft: false }).open, true);
  assert.equal(windowFor({ event: 'pull_request', draft: true }).open, false);
  for (const event of ['push', 'workflow_dispatch', 'merge_group', 'request']) assert.equal(windowFor({ event }).open, true, event);
});

test('window: closed with heavy jobs selected defers them all; nothing selected is never deferred', () => {
  const heavy = { include: jobsFor(['packages/kernel/src/x.ts']).include, smoke: true };
  const closed = windowFor({ event: 'pull_request', draft: true }), open = windowFor({ event: 'pull_request' });
  assert.deepEqual(windowed(heavy, closed), { include: [], smoke: false, deferred: true, why: closed.why });
  assert.deepEqual(windowed(heavy, open), { ...heavy, deferred: false, why: open.why });
  assert.equal(windowed({ include: [], smoke: false }, closed).deferred, false);
  assert.equal(windowed({ include: [], smoke: true }, closed).deferred, true, 'the smoke alone is heavy work too');
  const already = windowed(heavy, windowFor({ event: 'request' }), { greenAtHead: true });
  assert.deepEqual([already.include, already.smoke, already.deferred], [[], false, false]);
  assert.equal(windowed(heavy, closed, { greenAtHead: true }).deferred, true, 'an earlier green never opens a closed window');
});

test('window CLI: the outputs ci.yml reads, for a draft, a ready PR with no label and a requested run', () => {
  const server = ['--files', 'packages/kernel/src/x.ts'];
  const out = run(...server, '--event', 'pull_request', '--draft', 'true');
  assert.deepEqual([out.matrix, out.any, out.smoke, out.deferred], [[], 'false', 'false', 'true']);
  assert.ok(out.selected.includes('types-web'), 'the deferred jobs are still reported');
  assert.ok(out.daily.includes('packages'), 'and the heavy legs left to after the merge');
  const inside = run(...server, '--event', 'pull_request', '--draft', 'false');
  assert.deepEqual([inside.any, inside.smoke, inside.deferred], ['true', 'false', 'false'], 'a ready PR runs with no label');
  assert.deepEqual(inside.matrix, names(['packages/kernel/src/x.ts']).filter(n => !JOBS.find(j => j.name === n).heavy));
  const requested = run(...server, '--event', 'request');
  assert.deepEqual([requested.scope, requested.deferred, requested.matrix], ['scoped', 'false', names(['packages/kernel/src/x.ts'])], 'a request is path-scoped, not full');
  assert.deepEqual(run(...server, '--event', 'request', '--green-at-head', 'true').matrix, []);
  const docs = run('--files', 'docs/a.md', '--event', 'pull_request', '--draft', 'true');
  assert.deepEqual([docs.deferred, docs.any, docs.smoke], ['false', 'false', 'false']);
  for (const event of FULL_EVENTS) assert.equal(run('--files', 'docs/a.md', '--event', event).deferred, 'false', event);
});

test('greenAtHead: the newest uncancelled ci run at the head passed, and none newer is running', () => {
  const r = (id, status, conclusion = null) => ({ id, status, conclusion });
  assert.equal(greenAtHead([]), false);
  assert.equal(greenAtHead([r(1, 'completed', 'success')]), true);
  assert.equal(greenAtHead([r(1, 'completed', 'success'), r(2, 'completed', 'failure')]), false, 'a deferred or failed newer run');
  assert.equal(greenAtHead([r(1, 'completed', 'success'), r(2, 'completed', 'cancelled')]), true, 'cancelled says nothing');
  assert.equal(greenAtHead([r(1, 'completed', 'success'), r(2, 'in_progress')]), false, 'a newer run is still going');
  assert.equal(greenAtHead([r(1, 'completed', 'success'), r(2, 'in_progress')], 2), true, 'a run never counts itself');
});

// Gene, 18 Nov (startup mode): the heavy legs run in the daily full run on main and before a release, not per change.
const HEAVY = JOBS.filter(j => j.heavy).map(j => j.name);
const SERVER = ['--files', 'packages/kernel/src/x.ts'];

test('heavy legs: pull_request, merge_group and push runs select none; the daily, manual and requested runs select them', () => {
  assert.deepEqual(HEAVY, ['packages', ...LEGS('launcher')]);
  for (const event of ['pull_request', 'merge_group', 'push']) {
    assert.deepEqual(lightOnly(JOBS, event).daily, HEAVY, event);
    assert.equal(lightOnly(JOBS, event).include.some(j => j.heavy), false, event);
  }
  for (const event of ['schedule', 'workflow_dispatch', 'request']) assert.deepEqual(lightOnly(JOBS, event), { include: JOBS.filter(j => !j.within), daily: [] }, event);
  const light = ['types-web'];
  const pr = run(...SERVER, '--event', 'pull_request', '--draft', 'false', '--labels', '["merge:ready"]');
  assert.deepEqual(pr.matrix, light, 'the light legs the paths pick still run on the PR');
  assert.equal(pr.smoke, 'false', 'and not the smoke, which a package change does not select');
  assert.deepEqual(pr.daily, names(['packages/kernel/src/x.ts']).filter(n => HEAVY.includes(n)));
  const group = run(...SERVER, '--event', 'merge_group');
  assert.deepEqual([group.matrix, group.smoke, group.deferred], [light, 'false', 'false'], 'the queue runs the same light legs');
  assert.deepEqual(group.daily, pr.daily);
  const push = run(...SERVER, '--event', 'push');
  assert.deepEqual([push.matrix, push.smoke, push.daily], [light, 'false', pr.daily], 'a push to main runs the same light set as its merge group');
  for (const event of FULL_EVENTS) {
    const main = run(...SERVER, '--event', event);
    assert.deepEqual([main.matrix, main.daily], [FULL_RUN, []], `${event}: every heavy leg runs`);
  }
  // a change whose paths pick only heavy legs has nothing of its own to run, so it is never deferred
  const only = run('--files', 'tools/body-authoring/a.test.mjs', '--event', 'pull_request', '--draft', 'true', '--labels', '[]');
  assert.deepEqual([only.matrix, only.daily, only.deferred], [[], names(['tools/body-authoring/a.test.mjs']), 'false']);
  assert.deepEqual(run('--files', 'tools/body-authoring/a.test.mjs', '--event', 'merge_group').matrix, []);
});

test('ci-ok: a ready pull_request with only light legs green passes; a failed leg or a deferred run still fails', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const ok = workflow.slice(workflow.indexOf('\n  ci-ok:'));
  const script = ok.slice(ok.indexOf('        run: |\n', ok.indexOf('SCOPE:')) + 15).split('\n').filter(l => l.startsWith('          ')).map(l => l.slice(10)).join('\n');
  assert.match(script, /test "\$SCOPE" = success/);
  const verdict = env => { try { execFileSync('bash', ['-e', '-c', script], { env: { PATH: process.env.PATH, ...env }, stdio: 'ignore' }); return 'pass'; } catch { return 'fail'; } };
  const pr = run('--files', 'apps/web/src/main.ts', '--event', 'pull_request', '--draft', 'false', '--labels', '["ci:run"]');
  assert.equal(pr.deferred, 'false', 'the deferral step does not run');
  assert.equal(pr.smoke, 'true');
  const needs = { SCOPE: 'success', REPO: 'success', QUALIFY: 'success', ANY: pr.any, SMOKE: 'success', SMOKE_SELECTED: pr.smoke, BUNDLE: 'skipped', BUNDLE_SELECTED: pr.bundle };
  assert.equal(pr.bundle, 'false', 'a page change does not move the release bundle');
  assert.equal(verdict(needs), 'pass');
  assert.equal(verdict({ ...needs, BUNDLE_SELECTED: 'true', BUNDLE: 'success' }), 'pass');
  assert.equal(verdict({ ...needs, BUNDLE_SELECTED: 'true', BUNDLE: 'failure' }), 'fail', 'the release bundle check failed (#6367)');
  assert.equal(verdict({ ...needs, BUNDLE_SELECTED: 'true', BUNDLE: 'skipped' }), 'fail', 'a selected bundle check that did not run');
  assert.equal(verdict({ ...needs, QUALIFY: 'failure' }), 'fail', 'a light leg that failed');
  assert.equal(verdict({ ...needs, SMOKE: 'failure' }), 'fail');
  const none = run('--files', 'docs/a.md', '--event', 'pull_request', '--draft', 'false', '--labels', '["ci:run"]');
  assert.equal(verdict({ ...needs, ANY: none.any, QUALIFY: 'skipped', SMOKE_SELECTED: none.smoke, SMOKE: 'skipped' }), 'pass', 'nothing of its own to run');
  assert.match(ok, /if: needs\.scope\.outputs\.deferred == 'true'[\s\S]*?exit 1/, 'outside the window a deferred run still fails');
});

test('green at head: a requested run reads only requested runs, since a pull_request pass covers no heavy leg', () => {
  const r = (id, event, conclusion = 'success') => ({ id, event, status: 'completed', conclusion });
  const runs = [r(1, 'workflow_dispatch', 'failure'), r(2, 'pull_request')];
  assert.equal(greenAtHead(runs), true, 'a label run repeats the newest result');
  assert.equal(greenAtHead(runs, null, ['workflow_dispatch']), false);
  assert.equal(greenAtHead([r(1, 'workflow_dispatch'), r(2, 'pull_request', 'failure')], null, ['workflow_dispatch']), true);
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.match(workflow, /EVENTS: \$\{\{ github\.event_name == 'workflow_dispatch' && 'workflow_dispatch' \|\| '' \}\}/);
  assert.match(workflow, /--self "\$GITHUB_RUN_ID" --events "\$EVENTS"/);
});

test('ci.yml: a label starts no run; a push replaces the PR\'s older run (F1)', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const job = name => workflow.slice(workflow.indexOf(`\n  ${name}:\n`) + 1).split(/\n  [a-z-]+:\n/)[0];
  assert.doesNotMatch(workflow, /github\.event\.label\.name|labeled/);
  assert.equal(job('repo').match(/^    if: (.*)$/m)[1], "needs.scope.outputs.green != 'true'", 'repo skips only on a green head');
  const ok = job('ci-ok');
  assert.doesNotMatch(ok, /^    name: /m, 'the job is always named ci-ok');
  assert.equal(ok.match(/^    if: (.*)$/m)[1], 'always()');
  assert.match(workflow.match(/^  group: (.*)$/m)[1], /format\('ci-\{0\}', github\.event\.pull_request\.number \|\| inputs\.pr \|\| github\.ref\)/);
  assert.match(workflow, /cancel-in-progress: \$\{\{ github\.event_name == 'pull_request' \}\}/);
  assert.match(job('scope'), /green --repo "\$GITHUB_REPOSITORY" --sha "\$HEAD_SHA" --self/);
});

test('green at the head does no heavy work in an open window, and a draft stays deferred', () => {
  const heavy = { include: [{ name: 'server-0' }], smoke: true };
  const win = windowFor({ event: 'pull_request' });
  assert.deepEqual(windowed(heavy, win, { greenAtHead: true }), { include: [], smoke: false, deferred: false, green: true, why: 'a ci run at this head already passed' });
  assert.deepEqual(windowed(heavy, win).include, heavy.include);
  assert.equal(windowed(heavy, windowFor({ event: 'pull_request', draft: true })).deferred, true, 'a draft stays deferred');
});

test('ci.yml: the window reaches the scope step, and a deferred run fails ci-ok', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.match(workflow, /--draft "\$DRAFT" --green-at-head "\$GREEN"/);
  // F1: every push to a ready PR runs once; a label starts no run
  assert.match(workflow, /types: \[opened, synchronize, reopened, ready_for_review\]/);
  assert.doesNotMatch(workflow, /labeled|LABELS/);
  const ok = workflow.slice(workflow.indexOf('\n  ci-ok:'));
  assert.match(ok, /if: needs\.scope\.outputs\.deferred == 'true'[\s\S]*?exit 1/);
});

test('#9120: client-builds runs on the daily and manual full runs only, five bays and the shade, and its failure fails ci-ok', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const job = workflow.slice(workflow.indexOf('\n  client-builds:'), workflow.indexOf('\n  memory-flat:'));
  assert.match(job, /if: needs\.scope\.outputs\.any == 'true' && \(github\.event_name == 'schedule' \|\| \(github\.event_name == 'workflow_dispatch' && inputs\.pr == ''\)\)/);
  assert.doesNotMatch(job, /continue-on-error/);
  const step = job.slice(job.indexOf('- name: Five bays'));
  const script = step.slice(step.indexOf('        run: |\n') + 15).split('\n').filter(l => l.startsWith('          ')).map(l => l.slice(10)).join('\n');
  // a failed bay run fails the step, and the shade still runs
  const run = bad => spawnSync('bash', ['-e', '-c', `node() { echo "$*"; [[ "$*" != *${bad}* ]]; }\n${script}`], { encoding: 'utf8' });
  for (const [bad, code] of [['nothing', 0], ['deck_single', 1], ['shade_site', 1]]) {
    const r = run(bad);
    assert.equal(r.status, code, bad);
    assert.deepEqual(r.stdout.trim().split('\n').map(l => l.replace(/^\S+ /, '')), ['--plan mars:deck_single --runs 5', '--plan mars:shade_site --runs 1']);
  }
  const ok = workflow.slice(workflow.indexOf('\n  ci-ok:'));
  assert.match(ok, /case "\$\{CLIENT_BUILDS:-\}" in failure\|cancelled\)[^\n]*exit 1;; esac/);
});

test('#8111: memory-flat runs on the daily and manual full runs only, with its bar written beside it, and its failure fails ci-ok', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const job = workflow.slice(workflow.indexOf('\n  memory-flat:'), workflow.indexOf('\n  release-bundle:'));
  assert.match(job, /if: needs\.scope\.outputs\.any == 'true' && \(github\.event_name == 'schedule' \|\| \(github\.event_name == 'workflow_dispatch' && inputs\.pr == ''\)\)/);
  assert.doesNotMatch(job, /continue-on-error/);
  assert.match(job, /memory-flat\/run\.mjs --out \S+ --minutes 75 --warm 10 --restart 0 [\s\S]*--souls 10 [\s\S]*--slope-mb-h '\d+,Soul client=\d+,world=\d+' --end-pct Infinity\n/);
  const ok = workflow.slice(workflow.indexOf('\n  ci-ok:'));
  assert.match(ok, /MEMORY_FLAT: \$\{\{ needs\.memory-flat\.result \}\}/);
  assert.match(ok, /case "\$\{MEMORY_FLAT:-\}" in failure\|cancelled\)[^\n]*exit 1;; esac/);
});

test('ci.yml: a merge group runs no test again; ci-ok there waits only for group-check (F1, B1-8)', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const scope = workflow.slice(workflow.indexOf('\n  scope:'), workflow.indexOf('\n  repo:'));
  assert.match(scope, /if: github\.event_name != 'merge_group'/);
  // repo, qualify and smoke need scope with no status function in their `if`, so they skip with it
  for (const job of ['repo', 'qualify', 'smoke']) {
    const body = workflow.slice(workflow.indexOf(`\n  ${job}:`));
    assert.match(body.slice(0, body.indexOf('runs-on')), /needs: scope\n    if: needs\.scope\.outputs\./, job);
  }
  const ok = workflow.slice(workflow.indexOf('\n  ci-ok:'));
  const script = ok.slice(ok.indexOf('        run: |\n', ok.indexOf('SCOPE:')) + 15).split('\n').filter(l => l.startsWith('          ')).map(l => l.slice(10)).join('\n');
  const verdict = env => { try { execFileSync('bash', ['-e', '-c', script], { env: { PATH: process.env.PATH, ...env }, stdio: 'ignore' }); return 'pass'; } catch { return 'fail'; } };
  const skipped = { SCOPE: 'skipped', REPO: 'skipped', QUALIFY: 'skipped', SMOKE: 'skipped', ANY: '', SMOKE_SELECTED: '', GREEN: '' };
  assert.equal(verdict({ ...skipped, EVENT: 'merge_group', GROUP: 'success' }), 'pass');
  assert.equal(verdict({ ...skipped, EVENT: 'merge_group', GROUP: 'failure' }), 'fail', 'a group that does not compile fails');
  assert.equal(verdict({ ...skipped, EVENT: 'merge_group', GROUP: 'skipped' }), 'fail', 'a group-check that did not run fails');
  assert.equal(verdict({ ...skipped, EVENT: 'pull_request', GROUP: 'skipped' }), 'fail', 'everything skipped anywhere else fails');
});

// Low-risk paths (Gene, 17 Nov): a change confined to entry, content, form-rules, docs or changelog fragments runs no
// server, smoke (e2e), walk (packages) or bundle (types-web) job; it keeps repo (always), the entry tests and the
// form-rules tests (soul-tools).
const SKIPPED = JOBS.filter(j => ['packages', 'types-web', 'launcher'].includes(j.kind)).map(j => j.name);
const LOW = ['tools/entry/check.mjs', 'content/kinds/seating/bench.json', 'content/asks/a.json', 'content/moves/a.json', 'packages/form-rules/cases/kettle.json', 'docs/testing.md', 'changes/a-fragment.md', 'README.md'];

test('low-risk: a diff confined to the allowlist runs soul-tools, kinds (and client-cli, playtest and the v2 legs, which read content/kinds) only: no server, smoke, walk or bundle job', () => {
  const plan = jobsFor(LOW);
  assert.equal(plan.scope, 'low-risk');
  assert.deepEqual(plan.include.map(j => j.name), ['client-cli', 'soul-tools', 'kinds', 'set-down', 'template-clear', 'playtest', ...V2_NAMES]);
  assert.deepEqual(names(LOW.filter(f => !/^(?:content\/(?:kinds|moves)|packages\/form-rules\/cases)\//.test(f))), ['soul-tools', 'kinds']);
  for (const n of SKIPPED) assert.ok(!names(LOW).includes(n), n);
  assert.equal(smokeFor(LOW), false);
  for (const f of LOW) assert.deepEqual(names([f]).filter(n => SKIPPED.includes(n)), [], f);
  assert.deepEqual(names(['changes/a.md']), [], 'a fragment alone runs no job');
  assert.deepEqual(names(['docs/site/limits.md']), [], 'no other docs page runs a job');
  assert.deepEqual(names(['docs/site/client/talk.md', 'tools/docs/lint.mjs']), ['soul-tools'], '#8840: the client\'s generated pages and the docs tools run their tests');
  // the soul-tools job runs the launcher test that reads content/kinds; the kinds job the entry and form-rules tests
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const tools = workflow.slice(workflow.indexOf('            soul-tools)'), workflow.indexOf('            kinds)'));
  const kinds = workflow.slice(workflow.indexOf('            kinds)'), workflow.indexOf('            v2)'));
  assert.ok(tools.includes('tools/world-launcher/soul/card-search.test.mjs'));
  for (const t of ['tools/entry/*.test.mjs', 'packages/form-rules/src/*.test.ts']) assert.ok(kinds.includes(t) && !tools.includes(t), t);
});

test('low-risk: form-rules source keeps the web jobs, because apps/web imports it', () => {
  assert.deepEqual(names(['packages/form-rules/src/looks.ts']).sort(), ['kinds', 'soul-tools', 'types-web', 'web-0', 'web-1', 'web-2', 'web-3']);
  const importer = readFileSync(fileURLToPath(new URL('../../apps/web/src/gen-mesh/vocab-look.ts', import.meta.url)), 'utf8');
  assert.match(importer, /packages\/form-rules\/src\/looks\.ts/);
});

test('low-risk: exact prefixes; one file outside the allowlist runs the full battery', () => {
  for (const f of ['content/other/a.json', 'contents/kinds/a.json', 'tools/entryx/a.mjs', 'packages/form-rules-x/a.ts', 'AGENTS.md', 'CLAUDE.md', 'apps/docs/a.md'])
    assert.notEqual(jobsFor([...LOW, f]).scope, 'low-risk', f);
  // a PR carries a changelog fragment, which the path map does not name: beside any outside file, every job runs
  for (const f of ['vendor/x.js', 'tools/proof/tier.mjs', 'AGENTS.md', 'pnpm-lock.yaml', '.github/workflows/ci.yml'])
    assert.deepEqual(names([...LOW, f]), BY_DIFF_AND_PLAYTEST, f);
  assert.deepEqual(names(['tools/entry/check.mjs', 'vendor/x.js']), BY_DIFF_NO_PIN, 'an unmapped path, no fragment');
  assert.equal(smokeFor([...LOW, 'apps/web/src/main.ts']), true);
  assert.equal(smokeFor([...LOW, 'packages/kernel/src/x.ts']), false, 'a package change does not select the smoke');
});

test('low-risk: an empty, missing or unreadable diff runs the full battery', () => {
  for (const files of [[], null, undefined]) {
    assert.equal(jobsFor(files).scope, 'full', String(files));
    assert.deepEqual(names(files), JOBS.map(j => j.name), String(files));
    assert.equal(smokeFor(files), true, String(files));
  }
  assert.equal(changedFiles('abc', 'def', () => { throw Error('bad object'); }), null);
  const light = JOBS.filter(j => !j.heavy && !j.fullOnly).map(j => j.name);
  for (const [event, matrix] of [['pull_request', light], ['merge_group', light], ['push', light], ['schedule', FULL_RUN]]) {
    const empty = run('--files', '', '--event', event, '--labels', '["ci:run"]');
    assert.deepEqual([empty.scope, empty.matrix, empty.smoke], ['full', matrix, 'true'], event);
  }
});

test('low-risk: a merge group of two allowlist PRs is scoped; one with an unmapped path in it runs every light leg', () => {
  const a = ['tools/entry/format.mjs', 'changes/sa-f6c.md'], b = ['content/kinds/kitchen/kettle.json', 'packages/form-rules/cases/kettle.json', 'changes/sa-d3.md'];
  const group = run('--files', [...a, ...b].join(','), '--event', 'merge_group');
  assert.deepEqual([group.scope, group.matrix, group.smoke, group.deferred, group.any], ['low-risk', ['ops-tools', 'client-cli', 'soul-tools', 'kinds', 'set-down', 'template-clear', 'playtest', ...V2_NAMES], 'false', 'false', 'true']);
  const mixed = run('--files', [...a, ...b, 'mars/viewer/x.js', 'changes/mars.md'].join(','), '--event', 'merge_group');
  assert.deepEqual([mixed.scope, mixed.matrix, mixed.smoke], ['full', JOBS.filter(j => !j.heavy && !j.fullOnly && BY_DIFF_AND_PLAYTEST.includes(j.name)).map(j => j.name), 'false'], 'an unmapped path outside the smoke paths selects no smoke');
});

/** Every edit_served test marked nightly, as the binary names it (`<file>::<test>`, or the test alone in edit_served.rs), in
 * the binary's order, and those of the files that write rows for the night's table. */
function nightlyTests() {
  const dir = new URL('../../v2/crates/worldd/tests/', import.meta.url), marked = [], writers = [];
  for (const f of ['edit_served.rs', ...readdirSync(new URL('edit_served/', dir)).filter(f => f.endsWith('.rs')).map(f => `edit_served/${f}`)]) {
    const text = readFileSync(new URL(f, dir), 'utf8'), mod = f === 'edit_served.rs' ? '' : `${f.slice(12, -3)}::`;
    const own = [...text.matchAll(/#\[ignore = "nightly[^\n]*\n(?:[^\n]*\n){0,2}?\s*fn (\w+)\(/g)].map(m => mod + m[1]);
    assert.equal(own.length, text.split('#[ignore = "nightly').length - 1, `${f}: every marked test's name is read`);
    marked.push(...own);
    if (text.includes('"NIGHTLY_ROWS"')) writers.push(...own);
  }
  marked.sort();
  return { marked, writers };
}

test('the two nightly legs share every nightly test of edit_served, each once, and the rows of the night stay in one', () => {
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  const cut = /^nightly_part\(\) \{.*\}$/m.exec(ci)?.[0];
  assert.ok(cut, 'ci.sh has nightly_part on one line');
  const { marked, writers } = nightlyTests();
  const parts = [0, 1].map(k => execFileSync('bash', ['-c', `${cut}; nightly_part ${k}`], { input: `${marked.join('\n')}\n`, encoding: 'utf8' }).split('\n').filter(Boolean));
  assert.deepEqual(parts.flat().sort(), marked);
  assert.ok(writers.length > 0 && writers.every(t => parts[0].includes(t)), 'nightly-report.mjs reads the rows from v2-worldd-nightly alone');
  assert.ok(parts[1].length > 0);
  const run = [...ci.matchAll(/^if on (worldd-nightly\S*) && \[\[ -n \$full \]\]; then tests_worldd_nightly (\d); fi$/gm)].map(m => [`v2-${m[1]}`, m[2]]);
  assert.deepEqual(run, [['v2-worldd-nightly', '0'], ['v2-worldd-nightly-storeys', '1']]);
  assert.deepEqual(JOBS.filter(j => j.name.startsWith('v2-worldd-nightly')).map(j => j.name), run.map(([name]) => name));
});

test('v2-goes-back: the jobs are the parts ci.sh runs, every test name is in one of them, and the restart scenes run in one', () => {
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  const parts = ci.match(/^for k in ([\d ]+); do if on "goes-back-\$k" && \[\[ -n \$full \]\]; then goes_back "\$k"; fi; done$/m)[1].split(' ');
  assert.deepEqual(JOBS.filter(j => j.leg?.startsWith('goes-back')).map(j => [j.name, j.leg]), parts.map(k => [`v2-goes-back-${k}`, `goes-back-${k}`]));
  assert.ok(ci.includes(`goes-back-[0-${parts.at(-1)}] |`), 'the names ci.sh takes');
  const cut = ci.match(/^goes_back_part\(\) \{ .* \}$/m)[0];
  for (const n of [1, 5, 1047, 1048, 1049]) {
    const names = Array.from({ length: n }, (_, i) => `t${i}`);
    const ran = parts.flatMap(k => execFileSync('bash', ['-c', `${cut}; goes_back_part ${k}`], { input: `${names.join('\n')}\n`, encoding: 'utf8' }).split('\n').filter(Boolean));
    assert.deepEqual(ran.sort(), names.sort(), `${n} names, each once`);
  }
  const [, rest] = ci.match(/^  \[\[ \$1 != (\d) \]\] \|\| step worlds-of-the-rest /m);
  assert.ok(parts.includes(rest));
});

const FACTS = [...[0, 1, 2, 3, 4].map(k => `v2-facts-sim-${k}`), ...[0, 1, 2, 3, 4, 5, 6].map(k => `v2-facts-worldd-${k}`), 'v2-facts-tools'];
test('v2-worldd-nightly and -storeys, v2-worldd-slots, v2-goes-back and v2-speed-bars run only in the daily and manual full runs, the runs where ci.sh runs their tests; the facts legs there and by their own path (#10448)', () => {
  for (const leg of ['v2-worldd-nightly', 'v2-worldd-nightly-storeys', 'v2-worldd-slots', 'v2-goes-back-0', 'v2-goes-back-1', 'v2-goes-back-2', 'v2-goes-back-3', 'v2-goes-back-4', 'v2-speed-bars', ...FACTS]) {
    for (const event of ['schedule', 'workflow_dispatch']) assert.ok(run('--files', '', '--event', event).matrix.includes(leg), event);
    // With no diff to read, a run does each job that a path selects, the facts legs too.
    if (!FACTS.includes(leg)) for (const event of ['pull_request', 'merge_group', 'push', 'request']) assert.ok(!run('--files', '', '--event', event, '--labels', '["ci:run"]').matrix.includes(leg), event);
    for (const f of ['v2/crates/worldd/tests/edit_served.rs', 'v2/crates/sim/tests/routes.rs', 'v2/tools/import-eden/export/export.ts', '.github/workflows/ci.yml']) assert.ok(!names([f]).includes(leg), f);
  }
  // The facts legs export with the workspace's packages: the matrix carries `pnpm`, and ci.yml installs for it (#6365).
  for (const leg of FACTS) assert.equal(JOBS.find(j => j.name === leg).pnpm, true, leg);
  // #11154: the parts here are the parts ci.sh cuts the tests in, each cut whole: a part with no job is tests that never run.
  assert.deepEqual(JOBS.filter(j => j.name.startsWith('v2-facts-')).map(j => j.name), FACTS);
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  const parts = [...ci.matchAll(/^for k in ([\d ]+); do if on "(facts-\w+)-\$(?:k|\(\(k \+ (\d)\)\))" .* tests_facts \w+ .*\$k\/(\d)" .*done$/gm)].flatMap(([line, ks, leg, from, of]) => {
    assert.equal(ks, [...Array(Number(of)).keys()].join(' '), line);
    return ks.split(' ').map(k => `v2-${leg}-${Number(k) + Number(from ?? 0)}`);
  });
  assert.deepEqual([...parts, 'v2-facts-tools'], FACTS);
});

test('#10160: a change under worlds/templates walks every template on the pull request; no other change does, and the full runs leave it to packages', () => {
  const job = JOBS.find(j => j.name === 'v2-walk');
  assert.deepEqual([job.leg, job.pnpm, job.heavy, job.within], ['walk', true, undefined, 'packages']);
  for (const f of ['worlds/templates/eden-2026.json', 'worlds/templates/pond-village/facts.json'])
    for (const event of ['pull_request', 'merge_group']) {
      const r = run('--files', f, '--event', event, '--labels', '["ci:run"]');
      assert.ok(r.matrix.includes('v2-walk') && !r.matrix.includes('packages'), `${event} ${f}: the walk, and the heavy job still left to the daily run`);
    }
  for (const f of ['worlds/patches/a/batch.json', 'content/kinds/furniture/table.json', 'packages/generators/src/road.ts', 'v2/crates/sim/src/lib.rs', 'pnpm-lock.yaml'])
    assert.ok(!names([f]).includes('v2-walk'), f);
  for (const event of ['schedule', 'workflow_dispatch']) {
    const full = run('--files', '', '--event', event).matrix;
    assert.ok(full.includes('packages') && !full.includes('v2-walk'), event);
  }
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  assert.match(ci, /^if \[\[ \$leg == walk \]\]; then step walk node tools\/walk-gate\/walk\.mjs; fi$/m);
});

test('#10448: a change of Eden\'s template runs every facts leg on the pull request, and ci.sh runs their tests there; no other template does', () => {
  for (const event of ['pull_request', 'merge_group']) {
    const { matrix } = run('--files', 'worlds/templates/eden-2026.json', '--event', event, '--labels', '["ci:run"]');
    for (const leg of FACTS) assert.ok(matrix.includes(leg), `${event} ${leg}`);
  }
  for (const f of ['worlds/templates/mars-two.json', 'worlds/templates/eden-district.json', 'content/worlds/eden/map.json', 'v2/crates/sim/src/lib.rs']) assert.deepEqual(names([f]).filter(n => FACTS.includes(n)), [], f);
  // ci.sh leaves these legs' tests out of a run that is not full: without this the jobs would be green and empty.
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.match(workflow, /^ +V2_FULL: \$\{\{ \(.* \|\| startsWith\(matrix\.leg, 'facts-'\)\) && '1' \|\| '' \}\}$/m);
});

test('#9136: no job may only report: none is marked to, and qualify, whose result ci-ok reads, lets none fail quietly', () => {
  assert.deepEqual(JOBS.filter(j => 'report' in j).map(j => j.name), []);
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const qualify = /^  qualify:[\s\S]*?(?=^  \S)/m.exec(workflow)?.[0] ?? '';
  assert.match(qualify, /^    timeout-minutes:/m);
  assert.doesNotMatch(qualify, /^\s*(?:- )?continue-on-error:/m);
  // Every reason ci.sh picks tests by runs in a leg that fails with them: none ends in `|| true`.
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  assert.doesNotMatch(ci, /cargo test[^\n]*\|\| true/);
  assert.doesNotMatch(ci, /^\s*step tests-[^\n]*(?:\n[^\n]*)?\|\| true$/m);
});

test('the speed bars run once, on a leg of their own and not on the client leg, which they took to its time limit (#5540)', () => {
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  assert.match(ci, /^if on speed-bars && \[\[ -n \$full \]\]; then speed_bars; fi$/m);
  assert.equal(ci.match(/\bspeed_bars\b(?!\()/g)?.length, 1);
});

test('v2-crowd-gate runs in the full runs only, exports facts, keeps its table, and can fail (#8114)', () => {
  for (const event of ['schedule', 'workflow_dispatch']) assert.ok(run('--files', '', '--event', event).matrix.includes('v2-crowd-gate'), event);
  for (const event of ['pull_request', 'merge_group', 'push', 'request']) assert.ok(!run('--files', '', '--event', event).matrix.includes('v2-crowd-gate'), event);
  const job = JOBS.find(j => j.name === 'v2-crowd-gate');
  assert.deepEqual([job.pnpm, job.fullOnly, job.report], [true, true, undefined]);
  const ci = readFileSync(fileURLToPath(new URL('../../v2/tools/ci.sh', import.meta.url)), 'utf8');
  assert.match(ci, /^if on crowd-gate && \[\[ -n \$full \]\]; then crowd_gate; fi$/m);
  // The check is the leg's last command, with nothing after it to hide its exit.
  assert.match(/^crowd_gate\(\) \{[\s\S]*?^\}/m.exec(ci)?.[0] ?? '', /\n  node tools\/bench\/crowd-gate\/check\.mjs [^|;]*\n\}$/);
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.match(workflow, /if: always\(\) && matrix\.leg == 'crowd-gate'\n        uses: actions\/upload-artifact@/);
});

// A label run at a head whose newest ci run passed: only scope and ci-ok run (18 Nov). The green step used the gh CLI,
// which the light self-hosted runners lack, so it always answered nothing and every label re-ran the light legs.
test('green at head: read with fetch and GH_TOKEN, no gh CLI; a failed read is not green', async () => {
  const runs = [{ id: 1, event: 'pull_request', status: 'completed', conclusion: 'success', head_sha: 'abc', path: '.github/workflows/ci.yml' }, { id: 2, event: 'pull_request', status: 'in_progress', conclusion: null }];
  let seen;
  const get = async (url, init) => { seen = { url, auth: init.headers.authorization }; return { ok: true, json: async () => ({ workflow_runs: runs }) }; };
  assert.deepEqual(await ciRunsAt('o/r', 'abc', { token: 't', api: 'https://api.example', fetch: get }), runs);
  assert.deepEqual(seen, { url: 'https://api.example/repos/o/r/actions/workflows/ci.yml/runs?head_sha=abc&per_page=100', auth: 'Bearer t' });
  assert.equal(await greenCommand({ repo: 'o/r', sha: 'abc', self: 2 }, { token: 't', fetch: get }), 'true', 'the label run itself never counts');
  assert.equal(await greenCommand({ repo: 'o/r', sha: 'abc', self: 9 }, { token: 't', fetch: get }), 'false', 'a newer run still going');
  const warn = console.error; console.error = () => {};
  try {
    assert.equal(await greenCommand({ repo: 'o/r', sha: 'abc' }, { fetch: async () => ({ ok: false, status: 403 }) }), 'false');
    assert.equal(await greenCommand({ repo: 'o/r', sha: 'abc' }, { fetch: async () => { throw new Error('offline'); } }), 'false');
  } finally { console.error = warn; }
  assert.doesNotMatch(readFileSync(fileURLToPath(new URL('./ci-scope.mjs', import.meta.url)), 'utf8'), /execFileSync\('gh'/);
});

// Shape retained from the actual sibling draft failure: scope/repo passed, the matrix and smoke never ran,
// and only the closed-window step failed. These are API metadata, not invented success statuses.
const RECEIPT_SHA = 'a'.repeat(40);
const receiptRun = (id, conclusion = 'failure') => ({ id, head_sha: RECEIPT_SHA, path: '.github/workflows/ci.yml', event: 'pull_request', status: 'completed', conclusion });
const receiptStep = (name, conclusion = 'success') => ({ name, status: 'completed', conclusion });
const aggregateName = 'Run echo "scope=$SCOPE repo=$REPO qualify=$QUALIFY jobs_selected=$ANY smoke=$SMOKE smoke_selected=$SMOKE_SELECTED green_at_head=$GREEN"';
const receiptJob = (id, name, conclusion = 'success', steps = [receiptStep('Run assigned checks')]) => ({ run_id: id, head_sha: RECEIPT_SHA, name, status: 'completed', conclusion, steps });
const deferredJobs = id => ({ total_count: 5, jobs: [receiptJob(id, 'scope'), receiptJob(id, 'repo'), receiptJob(id, 'matrix.name', 'skipped', []), receiptJob(id, 'smoke', 'skipped', []), receiptJob(id, 'ci-ok', 'failure', [receiptStep('Set up job'), receiptStep('Full CI deferred', 'failure'), receiptStep(aggregateName, 'skipped'), receiptStep('Complete job')])] });
const qualifiedJobs = id => ({ total_count: 4, jobs: ['scope', 'repo', 'ci-ok', 'v2-rust'].map(name => receiptJob(id, name)) });

test('deferred receipt: only verified closed-window siblings can precede an actual exact-head qualification', () => {
  const runs = [receiptRun(3), receiptRun(2), receiptRun(1, 'success')];
  const evidence = new Map([[3, deferredJobs(3)], [2, deferredJobs(2)], [1, qualifiedJobs(1)]]);
  assert.equal(deferredOnly(runs[0], evidence.get(3), RECEIPT_SHA), true);
  assert.deepEqual(deferredReceipt(runs, evidence, { sha: RECEIPT_SHA }), { green: true, receipt: 1, deferred: [3, 2] });
  assert.deepEqual(deferredReceipt(runs, new Map(), { sha: RECEIPT_SHA }), { inspect: 3 });
  for (const change of [r => r.head_sha = 'b'.repeat(40), r => r.path = 'other.yml', r => r.status = 'queued', r => r.status = 'in_progress', r => r.conclusion = 'cancelled', r => r.conclusion = 'skipped']) {
    const altered = structuredClone(runs); change(altered[0]);
    assert.deepEqual(deferredReceipt(altered, evidence, { sha: RECEIPT_SHA }), { green: false });
  }
  const many = [...Array.from({ length: 8 }, (_, i) => receiptRun(i + 2)), receiptRun(1, 'success')];
  const all = new Map(many.map(r => [r.id, r.conclusion === 'success' ? qualifiedJobs(r.id) : deferredJobs(r.id)]));
  assert.deepEqual(deferredReceipt(many, all, { sha: RECEIPT_SHA }), { green: false }, 'eight inspected deferrals never reach a ninth run');
});

test('deferred receipt: missing, mixed, genuine failure or mismatched job evidence blocks every older pass', () => {
  const variants = [
    e => e.jobs[0].conclusion = 'failure',
    e => e.jobs[1].steps.push(receiptStep('unexpected failure', 'failure')),
    e => e.jobs[2] = receiptJob(2, 'v2-rust', 'failure'),
    e => e.jobs[3].steps.push(receiptStep('unexpected work')),
    e => e.jobs[4].steps[1].name = 'actual qualification failed',
    e => e.jobs[4].steps[2].conclusion = 'failure',
    e => e.jobs[4].steps.pop(),
    e => e.jobs[0].run_id = 99,
    e => e.jobs[0].head_sha = 'b'.repeat(40),
    e => e.jobs[0].status = 'in_progress',
    e => e.jobs[0].steps = [],
    e => delete e.jobs[0].steps,
    e => e.jobs[0].name = 'repo',
    e => e.total_count++,
    e => e.jobs.pop(),
    e => e.jobs[0].steps[0].conclusion = null,
  ];
  const runs = [receiptRun(2), receiptRun(1, 'success')];
  for (const mutate of variants) {
    const newer = deferredJobs(2); mutate(newer);
    assert.deepEqual(deferredReceipt(runs, new Map([[2, newer], [1, qualifiedJobs(1)]]), { sha: RECEIPT_SHA }), { green: false }, String(mutate));
  }
  for (const mutate of [e => e.jobs.pop(), e => e.jobs[3].conclusion = 'failure', e => e.jobs[3].steps = [], e => e.jobs[3].head_sha = 'b'.repeat(40), e => e.jobs[0].run_id = 88]) {
    const older = qualifiedJobs(1); mutate(older);
    assert.deepEqual(deferredReceipt(runs, new Map([[2, deferredJobs(2)], [1, older]]), { sha: RECEIPT_SHA }), { green: false }, 'the older qualification itself needs complete proof');
  }
  const manual = { ...runs[0], event: 'workflow_dispatch' };
  assert.equal(deferredOnly(manual, deferredJobs(2), RECEIPT_SHA), false, 'requested runs cannot have a closed PR window');
  assert.deepEqual(deferredReceipt([runs[0], { ...runs[1], head_sha: 'b'.repeat(40) }], new Map([[2, deferredJobs(2)], [1, qualifiedJobs(1)]]), { sha: RECEIPT_SHA }), { green: false }, 'an older pass at another SHA is never reused');
  assert.deepEqual(deferredReceipt([manual, runs[1]], new Map([[2, deferredJobs(2)], [1, qualifiedJobs(1)]]), { sha: RECEIPT_SHA, events: ['workflow_dispatch'] }), { green: false }, 'requested-event separation still blocks a failed request');
});

test('green command: bounded metadata lookup reuses the receipt, annotates it and never writes a status', async () => {
  const calls = [], notices = [], original = console.error;
  const runs = [receiptRun(2), receiptRun(1, 'success')];
  const evidence = new Map([[2, deferredJobs(2)], [1, qualifiedJobs(1)]]);
  const get = async (url, init) => {
    calls.push({ url, method: init.method ?? 'GET' });
    const id = /\/runs\/(\d+)\/jobs\?/.exec(url)?.[1];
    return { ok: true, json: async () => id ? evidence.get(Number(id)) : { workflow_runs: runs } };
  };
  console.error = s => notices.push(s);
  try {
    assert.equal(await greenCommand({ repo: 'o/r', sha: RECEIPT_SHA, self: 3 }, { fetch: get }), 'true');
    assert.equal(calls.length, 3);
    assert.ok(calls.every(c => c.method === 'GET'));
    assert.match(notices[0], /Reused ci receipt 1; verified deferred runs 2/);
    assert.equal(await greenCommand({ repo: 'o/r', sha: 'b'.repeat(40), self: 3 }, { fetch: get }), 'false');
    evidence.delete(2);
    assert.equal(await greenCommand({ repo: 'o/r', sha: RECEIPT_SHA, self: 3 }, { fetch: get }), 'false');
    assert.equal(await greenCommand({ repo: 'o/r', sha: RECEIPT_SHA }, { fetch: async () => ({ ok: false, status: 403 }) }), 'false');
  } finally { console.error = original; }
});

test('green at head: a green head selects nothing and outputs green; a push, a closed window or a red head runs as today', () => {
  const ready = [...SERVER, '--event', 'pull_request', '--draft', 'false'];
  const green = run(...ready, '--green-at-head', 'true');
  assert.deepEqual([green.matrix, green.any, green.smoke, green.deferred, green.green], [[], 'false', 'false', 'false', 'true']);
  const red = run(...ready, '--green-at-head', 'false');
  assert.deepEqual([red.any, red.smoke, red.green], ['true', 'false', 'false'], 'a head that was not green runs its jobs (the old server selects no smoke, #6564)');
  const closed = run(...SERVER, '--event', 'pull_request', '--draft', 'true', '--green-at-head', 'true');
  assert.deepEqual([closed.deferred, closed.green], ['true', 'false'], 'an earlier green never opens a closed window');
  for (const event of ['merge_group', 'push']) assert.equal(run(...SERVER, '--event', event).green, 'false', event);
  // ci.yml only asks on a requested run: a pull_request, a merge group and a push never read green at head
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  assert.match(workflow, /- id: green\n        name: Already green at this head\n        if: github\.event_name == 'workflow_dispatch' && inputs\.pr != ''\n/);
  assert.match(workflow, /^      green: \$\{\{ steps\.scope\.outputs\.green \}\}$/m);
});

test('ci-ok: on a green head it passes with repo, qualify and smoke skipped; a skipped repo fails anywhere else', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const ok = workflow.slice(workflow.indexOf('\n  ci-ok:'));
  assert.match(ok, /GREEN: \$\{\{ needs\.scope\.outputs\.green \}\}/);
  const script = ok.slice(ok.indexOf('        run: |\n', ok.indexOf('SCOPE:')) + 15).split('\n').filter(l => l.startsWith('          ')).map(l => l.slice(10)).join('\n');
  const verdict = env => { try { execFileSync('bash', ['-e', '-c', script], { env: { PATH: process.env.PATH, ...env }, stdio: 'ignore' }); return 'pass'; } catch { return 'fail'; } };
  const g = run(...SERVER, '--event', 'pull_request', '--draft', 'false', '--labels', '["merge:ready"]', '--green-at-head', 'true');
  const skipped = { SCOPE: 'success', REPO: 'skipped', QUALIFY: 'skipped', ANY: g.any, SMOKE: 'skipped', SMOKE_SELECTED: g.smoke, GREEN: g.green, BUNDLE: 'skipped', BUNDLE_SELECTED: g.bundle };
  assert.equal(g.bundle, 'false', 'a green head runs no bundle check');
  assert.equal(verdict(skipped), 'pass');
  assert.equal(verdict({ ...skipped, GREEN: 'false' }), 'fail', 'repo skipped without a green head');
  assert.equal(verdict({ ...skipped, SCOPE: 'failure' }), 'fail');
  assert.equal(verdict({ ...skipped, REPO: 'success', GREEN: '' }), 'pass', 'an ordinary run, green unset');
});

// B1-8: a merge group compiles its combined code (cargo check of v2, tsc of apps/web, by what changed); nothing else
// runs again, and a pull request or a push never runs it.
test('a merge group compiles what it changed: v2 with cargo check, the web app with tsc', async () => {
  const { groupChecks } = await import('./ci-scope.mjs');
  const g = (...files) => groupChecks(files);
  assert.deepEqual(g('v2/crates/worldd/src/acts.rs'), { rust: true, web: false });
  assert.deepEqual(g('v2/Cargo.lock'), { rust: true, web: false });
  assert.deepEqual(g('content/moves/nod.json'), { rust: true, web: false }, 'worldd includes the content moves');
  assert.deepEqual(g('apps/web/src/LiveWorld.tsx'), { rust: false, web: true });
  assert.deepEqual(g('v2/web/src/source/worker.ts'), { rust: false, web: true }, 'apps/web bundles the v2 reader');
  assert.deepEqual(g('pnpm-lock.yaml'), { rust: false, web: true });
  assert.deepEqual(g('docs/testing.md', 'v2/docs/TRUNK.md', 'v2/crates/sim/README.md'), { rust: false, web: false });
  assert.deepEqual(g('v2/client/served/serve.mjs'), { rust: false, web: false });
  assert.deepEqual(g('.github/workflows/ci.yml'), { rust: true, web: true });
  assert.deepEqual(groupChecks(null), { rust: true, web: true }, 'no diff: both');
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const job = workflow.slice(workflow.indexOf('\n  group-check:'), workflow.indexOf('\n  ci-ok:'));
  assert.match(job, /if: github\.event_name == 'merge_group'\n/, 'only in a merge group');
  assert.match(job, /cargo check --workspace --all-targets --locked/);
  assert.match(job, /npx tsc --noEmit -p apps\/web/);
  assert.match(job, /runs-on: \$\{\{ fromJSON\(vars\.GROUP_CHECK_RUNNER \|\| '"ubuntu-latest"'\) \}\}\n/, 'the runner the variable names, else a hosted one');
  assert.doesNotMatch(job, /cargo test|node --test|pnpm test/, 'compile only');
  const ok = workflow.slice(workflow.indexOf('\n  ci-ok:'));
  assert.match(ok, /needs: \[scope, repo, client-moved, qualify, smoke, client-builds, memory-flat, release-bundle, group-check\]/, 'ci-ok waits for it');
  assert.match(ok, /merge_group \]; then [^\n]*test "\$GROUP" = success/, 'a merge group passes only when the group compiles');
});

test('client-moved (#6216): under v2/client/ a PR changes only the world\'s side; anything else fails with one line naming soul', () => {
  const workflow = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const job = workflow.slice(workflow.indexOf('\n  client-moved:'), workflow.indexOf('\n  qualify:'));
  const side = new RegExp(/WORLD_SIDE: '([^']+)'/.exec(job)[1].replace(/\\\\/g, '\\'));
  const refused = (f) => f.startsWith('v2/client/') && !side.test(f);
  for (const f of ['v2/client/release.json', 'v2/client/README.md', 'v2/client/pin.mjs', 'v2/client/pin.test.mjs', 'v2/client/served/serve.mjs',
    'v2/client/served/switch.mjs', 'v2/client/served/served.test.mjs', 'v2/client/served/switch.test.mjs', 'v2/client/test/compat/pinned/pinned.test.mjs', 'apps/web/src/main.tsx']) assert.equal(refused(f), false, f);
  for (const f of ['v2/client/src/cli/souls.mjs', 'v2/client/skill/SKILL.md', 'v2/client/skills/creator.md', 'v2/client/served/build.mjs', 'v2/client/served/eden.mjs',
    'v2/client/pin.mjs.bak', 'v2/client/test/other.test.mjs']) assert.equal(refused(f), true, f);
  assert.match(job, /select\(\.status != "removed"\)/, 'a deleted file is not client work (#7362)');
  assert.equal(job.match(/::error/g).length, 1, 'one line');
  assert.match(job, /::error[^\n]*soulsimulation\/soul/);
  assert.doesNotMatch(job, /label/i, 'by path, with no label');
  assert.match(workflow.slice(workflow.indexOf('\n  ci-ok:')), /case "\$CLIENT_MOVED" in failure\|cancelled\)/);
});

test('the playtest job runs on tools/playtest changes and the full runs; playtest-nightly only in the full runs (#6669)', () => {
  for (const f of ['tools/playtest/runs/cast.mjs', 'tools/playtest/scenarios/casts/smoke-duo.json']) assert.deepEqual(names([f]), ['playtest'], f);
  assert.ok(names(['.github/scripts/playtest-tests.mjs']).includes('playtest'), 'the list itself (and, as .github, every job)');
  // its tests read the library's entries: #9454 changed one, ran none of them, and left meal.test.mjs red on main
  for (const f of ['content/kinds/food/camp_soup_pot.json', 'content/activities/shared_meal.json']) assert.ok(names([f]).includes('playtest'), f);
  assert.ok(names(['worlds/core-assets/mars-tops.index.json']).includes('playtest'), 'tools/cdn/cdn.test.mjs pins each index');
  for (const f of ['pnpm-lock.yaml', 'packages/kernel/src/x.ts', 'tools/coordinator/x.mjs']) assert.ok(!names([f]).includes('playtest'), f);
  assert.ok(jobsFor(null).include.some(j => j.name === 'playtest') && jobsFor(null).include.some(j => j.name === 'playtest-nightly'));
  assert.ok(!names(['tools/playtest/x.mjs', 'package.json']).includes('playtest-nightly'));
});

test('the media tools\' recording tests run in the playtest job, which installs ffmpeg, and a change to them picks it (#7684)', () => {
  const root = fileURLToPath(new URL('../..', import.meta.url));
  for (const f of MEDIA) { assert.ok(existsSync(join(root, f)), `${f} is gone`); assert.ok(playtestSet('ci', root).includes(f), f); assert.ok(names([f]).includes('playtest'), f); }
});

test('the proof tools\' page-reading tests run in the playtest job, which installs Chromium, and a change to them or their source picks it (#6497)', () => {
  const root = fileURLToPath(new URL('../..', import.meta.url));
  for (const f of BROWSER) {
    assert.ok(existsSync(join(root, f)), `${f} is gone`); assert.ok(playtestSet('ci', root).includes(f), f);
    for (const g of [f, f.replace(/\.test\.mjs$/, '.mjs')]) { assert.ok(names([g]).includes('playtest'), g); assert.deepEqual(unscopedFiles([g], 'pull_request'), [], g); }
  }
});

test('every tools/playtest test file is in exactly one of the playtest sets or left out with a reason (#6669)', () => {
  const root = fileURLToPath(new URL('../..', import.meta.url));
  const all = playtestTestFiles(root), ci = playtestSet('ci', root), nightly = playtestSet('nightly', root), out = Object.keys(LEFT_OUT);
  for (const f of [...NIGHTLY, ...out]) assert.ok(all.includes(f), `${f} is listed but does not exist`);
  for (const reason of Object.values(LEFT_OUT)) assert.ok(reason.length > 20);
  assert.deepEqual([...ci.filter(f => !MEDIA.includes(f) && !BROWSER.includes(f)), ...nightly, ...out].sort(), all);
  // a floor against a set emptied by mistake; #7806 deleted the old engine's playtest tests (89 left)
  assert.ok(ci.length > 80, `${ci.length} files in the playtest job`);
});

test('a PR that only deletes files passes scope; one that adds an unchecked file still fails (found on PR 7163)', () => {
  const gone = ['tools/soul-repo/stage.mjs', 'tools/soul-repo/stage.test.mjs'];
  assert.deepEqual(unscopedFiles(gone, 'pull_request', gone), [], 'deleted: nothing left to check');
  assert.deepEqual(unscopedFiles([...gone, 'tools/body-authoring/a.mjs'], 'pull_request', gone), ['tools/body-authoring/a.mjs'], 'an added unchecked file');
  assert.deepEqual(unscopedFiles(['tools/body-authoring/a.mjs'], 'pull_request'), ['tools/body-authoring/a.mjs']);
  const calls = [];
  const git = (...a) => { calls.push(a); return gone.join('\n') + '\n'; };
  assert.deepEqual(deletedFiles('main', 'HEAD', git), gone);
  assert.deepEqual(calls[0], ['diff', '--name-only', '--no-renames', '--diff-filter=D', 'main...HEAD']);
  assert.deepEqual(deletedFiles('', 'HEAD', git), [], 'a new branch: a full run, nothing deleted');
});

test('the release bundle check runs on what the release bundle reads or installs, and with no diff (#6367)', () => {
  for (const f of ['packages/ground/src/forms.ts', 'v2/client/release.json', 'v2/tools/ops/release/release.sh', 'v2/tools/ops/install.sh',
    'v2/tools/import-body/prepare.mjs', 'v2/web/package-lock.json', '.github/workflows/release-v2.yml', '.github/workflows/ci.yml',
    'pnpm-lock.yaml', 'package.json', 'tools/world-launcher/canonical-appearance.mjs', 'tools/lib/is-main.mjs',
    'v2/tools/origin/origin.mjs', 'worlds/templates/park/facts.json']) assert.equal(bundleFor([f]), true, f);
  for (const f of ['apps/web/src/main.ts', 'v2/crates/sim/src/lib.rs', 'docs/testing.md', 'v2/web/src/main.ts', 'changes/x.md',
    'tools/world-launcher/server.mjs'])
    assert.equal(bundleFor([f]), false, f);
  assert.equal(bundleFor(null), true);
  assert.equal(bundleFor([]), true);
  assert.deepEqual(unscopedFiles(['v2/tools/ops/release/prepare.sh', 'v2/tools/ops/release/bundle-check.sh'], 'pull_request'), [],
    'the bundle check counts as checking the release scripts');
});

test('the release bundle check runs on what the release bundle reads or installs, and with no diff (#6367)', () => {
  for (const f of ['packages/ground/src/forms.ts', 'v2/client/release.json', 'v2/tools/ops/release/release.sh', 'v2/tools/ops/install.sh',
    'v2/tools/import-body/prepare.mjs', 'v2/web/package-lock.json', '.github/workflows/release-v2.yml', '.github/workflows/ci.yml',
    'pnpm-lock.yaml', 'package.json']) assert.equal(bundleFor([f]), true, f);
  for (const f of ['apps/web/src/main.ts', 'v2/crates/sim/src/lib.rs', 'docs/testing.md', 'v2/web/src/main.ts', 'changes/x.md'])
    assert.equal(bundleFor([f]), false, f);
  assert.equal(bundleFor(null), true);
  assert.equal(bundleFor([]), true);
  assert.deepEqual(unscopedFiles(['v2/tools/ops/release/prepare.sh', 'v2/tools/ops/release/bundle-check.sh'], 'pull_request'), [],
    'the bundle check counts as checking the release scripts');
});

test('#6503: the nightly worldd legs end as cargo did, and the first gives the rows its tests wrote either way', () => {
  const v2 = fileURLToPath(new URL('../../v2', import.meta.url)), dir = mkdtempSync(join(tmpdir(), 'nightly-leg-'));
  const pick = ['step', 'tests_worldd_nightly', 'nightly_tests', 'gap_rows'].map(f => `/^${f}()/,/^}/p`).join(';') + ';/^nightly_part()/p';
  const { marked } = nightlyTests();
  // A cargo that lists `list`, and runs the tests it is given by name; `lost` of them it leaves out.
  const run = (code, part = 0, { list = marked, lost = 0 } = {}) => spawnSync('bash', ['-c', `set -euo pipefail; eval "$(sed -n '${pick}' tools/ci.sh)"
    cargo() {
      case "$*" in *--no-run*) return 0 ;; *--list*) printf '%s: test\\n' $LIST; return 0 ;; esac
      [[ -z \${NIGHTLY_ROWS:-} ]] || { echo '| b | row |' >> "$NIGHTLY_ROWS"; echo '| a | row |' >> "$NIGHTLY_ROWS"; }
      echo CARGO; while [[ $1 != --exact ]]; do shift; done; shift
      [[ ${code} != 0 ]] || echo "test result: ok. $(($# - ${lost})) passed; 0 failed; 0 ignored; 0 measured; 9 filtered out"
      return ${code}
    }
    tests_worldd_nightly ${part}`], { cwd: v2, encoding: 'utf8', env: { PATH: process.env.PATH, TMPDIR: dir, LIST: list.join(' '), GITHUB_STEP_SUMMARY: join(dir, `summary-${code}`) } });
  const served = join(v2, 'crates/worldd/tests/edit_served');
  const gaps = [join(v2, 'crates/worldd/tests/edit_served.rs'), ...readdirSync(served).filter(f => f.endsWith('.rs')).map(f => join(served, f))]
    .flatMap(f => [...readFileSync(f, 'utf8').matchAll(/#\[ignore = "gap: (#\d+)"\]\n(?:#\[.*\n)*fn (\w+)/g)].map(([, issue, name]) => ({ issue, name: name.replaceAll('_', ' ') })));
  try {
    for (const code of [0, 101]) {
      const r = run(code);
      assert.equal(r.status, code, r.stderr);
      assert.match(r.stdout, /^nightly row: \| build \|.*\nnightly row: \|(---\|){9}\n(nightly row: \| .*NOT PROVED.* \|\n)*CARGO$/m, 'the heading comes before the tests, which write their rows as they end');
      const summary = readFileSync(join(dir, `summary-${code}`), 'utf8');
      assert.match(summary, /^\| build \|.*\n\|(---\|){9}\n\| a \| row \|\n\| b \| row \|\n/);
      for (const text of [r.stdout, summary]) {
        assert.equal(text.match(/NOT PROVED/g)?.length ?? 0, gaps.length, 'a test marked gap is a row, never silence');
        for (const g of gaps) assert.ok(text.includes(`| ${g.name} | - | - | - | - | - | - | not run | **NOT PROVED**, fails for ${g.issue} |`), g.name);
      }
    }
    // The second part writes no rows, and ends as cargo did too.
    for (const code of [0, 101]) {
      const r = run(code, 1);
      assert.equal(r.status, code, r.stderr);
      assert.ok(r.stdout.includes('CARGO') && !r.stdout.includes('nightly row:'), r.stdout);
    }
    // A test the binary doesn't have, and one that didn't run, are red.
    for (const part of [0, 1]) {
      assert.match(run(0, part, { list: marked.slice(1) }).stderr, /the two parts are not the \d+ edit_served tests marked nightly/);
      const short = run(0, part, { lost: 1 });
      assert.deepEqual([short.status, /not all of its \d+ tests ran and passed/.test(short.stderr)], [1, true]);
    }
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
