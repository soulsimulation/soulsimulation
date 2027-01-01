// release.sh's release-head checks, the reseed it carries (0.133 R13) and its move of the directory and the origin,
// with stand-ins for gh and the machine's programs: the merge queue's green ci run counts for ci-ok and the v2 legs, a
// staged release runs Eden's reseed pre-check with its own kinds on a fresh store generation, and the move restarts the directory
// and the origin once, after the worlds and the gateway, on the release's programs and units, and puts each back on its
// previous ones when it does not answer as healthy.
//   node --test v2/tools/ops/release/release.test.mjs

import { strict as assert } from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const release = join(here, 'release.sh');
const dir = mkdtempSync(join(tmpdir(), 'souls-r13-release-'));
after(() => rmSync(dir, { recursive: true, force: true }));
const sha = 'a'.repeat(40);
const exe = (path, body) => { mkdirSync(dirname(path), { recursive: true }); writeFileSync(path, `#!/bin/sh\n${body}\n`); chmodSync(path, 0o755); };
// The world programs here are stand-ins with no socket: the move's serving probe (#7527) is off unless a test asks for it.
const run = (args, env = {}) => spawnSync('bash', [release, ...args], { encoding: 'utf8', env: { ...process.env, RELEASE_PROBE_SERVING: '0', ...env } });
/** Worlds that serve (#7527): one process listening on `<folder>/<world>.sock` for each, by name from that folder (a
 *  world's path is longer than a socket address allows); resolves once all listen, with the process to stop. */
const serve = (folder, worlds) => new Promise((ok, fail) => {
  mkdirSync(folder, { recursive: true });
  const p = spawn(process.execPath, ['-e', 'const net = require("net"), n = process.argv.slice(1); let up = 0;'
    + 'for (const w of n) net.createServer((s) => s.destroy()).listen(`${w}.sock`, () => { if (++up === n.length) console.log("up"); });', ...worlds],
  { cwd: folder, stdio: ['ignore', 'pipe', 'inherit'] });
  p.stdout.once('data', () => ok(p)); p.once('exit', (c) => fail(new Error(`the stand-in worlds ended (${c})`)));
});
/** The stand-in client's connector, as its `soul.mjs version` unpacks it (#7361). */
const STAND_IN_SERVER = "// the pinned client's connector\nexport function mcpService() {}\n";
/** A stand-in client pin (pin.test.mjs checks the real one): `pin.mjs served --out` writes a served set at the pinned
 *  version, so a bundle needs no network and no installed packages: its `soul.mjs version` unpacks the client into
 *  $SOULS_HOME/bin/client/<version>-<digest>/ as the real one does, here only the connector's server. */
const standInClient = (client) => {
  mkdirSync(client, { recursive: true });
  writeFileSync(join(client, 'release.json'), '{"version": "1.0.0"}\n');
  const soul = [
    "import { mkdirSync, writeFileSync } from 'node:fs';",
    "const at = process.env.SOULS_HOME + '/bin/client/1.0.0-0123456789abcdef/src/mcp';",
    "mkdirSync(at, { recursive: true, mode: 0o700 });",   // private, as the real client unpacks a person's home
    `writeFileSync(at + '/server.mjs', ${JSON.stringify(STAND_IN_SERVER)});`,
  ].join('\n');
  writeFileSync(join(client, 'pin.mjs'), [
    "import { mkdirSync, writeFileSync } from 'node:fs';",
    "const out = process.argv[process.argv.indexOf('--out') + 1];",
    "mkdirSync(out, { recursive: true });",
    "writeFileSync(out + '/eden.mjs', '// client');",
    `writeFileSync(out + '/soul.mjs', ${JSON.stringify(soul + '\n')});`,
    "writeFileSync(out + '/soul-client.json', '{\"version\": \"1.0.0\"}');",
  ].join('\n') + '\n');
};

test('checks: the merge queue\'s green ci run at the head counts for ci-ok and the v2 legs', () => {
  const bin = join(dir, 'gh-bin');
  // gh api: the head's successful check runs are the security ones only (main's push run was cancelled); the Actions
  // runs API answers how many merge_group ci runs passed there (QUEUED).
  exe(join(bin, 'gh'), 'case "$*" in *check-runs*) printf "scrub-guard\\ngitleaks\\n" ;; *actions/runs*) echo "${QUEUED:-0}" ;; esac');
  const env = { PATH: `${bin}:${process.env.PATH}`, GITHUB_REPOSITORY: 'o/r' };
  const refused = run(['checks', sha], { ...env, QUEUED: '0' });
  assert.equal(refused.status, 3, refused.stdout + refused.stderr);
  for (const n of ['ci-ok', 'v2-rust', 'v2-sim', 'v2-worldd', 'v2-worldd-long', 'v2-worldd-slow', 'v2-worldd-edit-0', 'v2-worldd-edit-1', 'v2-worldd-edit-2', 'v2-wasm', 'v2-client', 'v2-optimised']) assert.match(refused.stdout, new RegExp(`release.missing-check: ${n} `));
  const passed = run(['checks', sha], { ...env, QUEUED: '1' });
  assert.equal(passed.status, 0, passed.stdout + passed.stderr);
  // and it says what that run proves: the code compiles; the legs it only counts are named, scrub-guard, which ran, is not
  assert.match(passed.stdout, /merge queue's ci run passed at \w+: that proves the combined code compiles, not that a v2 test passes/);
  const last = passed.stdout.trimEnd().split('\n').at(-1), counted = /; only counted by the merge queue's run, their tests not run at this commit .*$/.exec(last)?.[0] ?? '';   // the last line: release.yml's summary shows only that
  assert.match(counted, / v2-rust .*v2-client v2-optimised ci-ok/);
  assert.doesNotMatch(counted, /scrub-guard|gitleaks/);
  assert.match(last, /every listed check passed or counts/);
  // the security checks still have to pass at the head itself
  exe(join(bin, 'gh'), 'case "$*" in *check-runs*) printf "gitleaks\\n" ;; *actions/runs*) echo 1 ;; esac');
  const noScrub = run(['checks', sha], env);
  assert.equal(noScrub.status, 3);
  assert.match(noScrub.stdout, /release.missing-check: scrub-guard /);
});

test('checks: the list is release-checks.txt beside the script, whole, and a release stops without it', () => {
  const m = join(dir, 'checks-list'), bin = join(m, 'bin'), asked = join(m, 'asked');
  // gh api: no check has passed and no queue run did, so the refusal names every check the script read
  exe(join(bin, 'gh'), `echo asked >> ${asked}\ncase "$*" in *actions/runs*) echo 0 ;; esac`);
  const env = { PATH: `${bin}:${process.env.PATH}`, GITHUB_REPOSITORY: 'o/r' };
  const none = run(['checks', sha], env);
  assert.equal(none.status, 3, none.stdout + none.stderr);
  assert.deepEqual([...none.stdout.matchAll(/^refused: release\.missing-check: (.+) has not passed at a{12}$/gm)].map((l) => l[1]),
    ['v2-rust', 'v2-sim', 'v2-worldd', 'v2-worldd-long', 'v2-worldd-slow', 'v2-worldd-edit-0', 'v2-worldd-edit-1', 'v2-worldd-edit-2',
      'v2-wasm', 'v2-client', 'v2-optimised', 'ci-ok', 'scrub-guard', 'gitleaks']);
  // no file, an empty one, one with notes alone: refused before anything is asked, never passed
  rmSync(asked);
  const alone = join(m, 'alone', 'release.sh'), list = join(m, 'alone', 'release-checks.txt');
  mkdirSync(dirname(alone), { recursive: true });
  cpSync(release, alone);
  for (const text of [null, '', '\n  \n', '# a note\n   # another\n']) {
    if (text !== null) writeFileSync(list, text);
    const r = spawnSync('bash', [alone, 'checks', sha], { encoding: 'utf8', env: { ...process.env, ...env } });
    assert.equal(r.status, 2, `${JSON.stringify(text)}: ${r.stdout}${r.stderr}`);
    assert.match(r.stderr, /release: no (?:list of checks at|checks listed in) \S+\/release-checks\.txt$/m);
    assert.equal(r.stdout, '');
  }
  assert.ok(!existsSync(asked));
  // release.yml's own lines, run as the runner runs them: the script and its list are those of the commit the workflow
  // runs at, whatever the pinned commit's tree holds; without the list there, the job ends and says no check passed.
  const flows = join(here, '../../../../.github/workflows');
  const step = /\n( {10}if \[ "\$V2" = true \]; then\n {12}mkdir [^]*?\n {10}fi)\n/.exec(readFileSync(join(flows, 'release.yml'), 'utf8'))[1];
  exe(join(bin, 'git'), `case "$1 $2" in
    "rev-parse HEAD") echo ${sha} ;;
    "show THERE:"*) cat "${join(here, '../../../..')}/\${2#THERE:}" ;;
    *) echo "fatal: $2 is not in that commit" >&2; exit 128 ;;
  esac`);
  const does = (at, passed) => {
    exe(join(bin, 'gh'), `case "$*" in *check-runs*) printf '${passed}' ;; *actions/runs*) echo 1 ;; esac`);
    const tmp = join(m, `${at}-${passed.length}`); mkdirSync(tmp);
    const r = spawnSync('bash', ['-eo', 'pipefail', '-c', step], { encoding: 'utf8', env: { ...process.env, ...env, V2: 'true', GITHUB_SHA: at, RUNNER_TEMP: tmp, GITHUB_STEP_SUMMARY: join(tmp, 'summary') } });
    return { status: r.status, said: r.stdout, summary: existsSync(join(tmp, 'summary')) ? readFileSync(join(tmp, 'summary'), 'utf8') : '' };
  };
  const good = does('THERE', 'scrub-guard\\ngitleaks\\n');
  assert.equal(good.status, 0, good.said);
  assert.match(good.summary, /^Engine v2: checks: every listed check passed or counts at a{12}: v2-rust .* ci-ok scrub-guard gitleaks ;/);
  const bad = does('THERE', 'gitleaks\\n');
  assert.equal(bad.status, 1);
  assert.match(bad.said, /release\.missing-check: scrub-guard .*\n::error::Engine v2's checks refused this head/);
  const older = does('OLDER', 'scrub-guard\\ngitleaks\\n');
  assert.notEqual(older.status, 0);
  assert.deepEqual([older.said, older.summary], ['', '']);
  // release-v2.yml asks in a checkout of that same commit: its preflight's checkout names no other
  const v2 = readFileSync(join(flows, 'release-v2.yml'), 'utf8'), preflight = v2.slice(v2.indexOf('\n  preflight:\n'), v2.indexOf('\n  kit:\n'));
  assert.match(preflight, /\n {10}bash v2\/tools\/ops\/release\/release\.sh checks "\$SHA" /);
  assert.match(preflight, /uses: actions\/checkout@\S+[^\n]*\n {8}with: \{ fetch-depth: 0, persist-credentials: false \}\n/);
  assert.doesNotMatch(preflight, /git checkout/);
});

test('a staged release carries the reseed, and its pre-check uses that release\'s kinds and a fresh store generation', () => {
  const bins = join(dir, 'bins'), page = join(dir, 'page'), pkg = join(dir, 'pkg'), out = join(dir, 'bundle');
  const data = join(dir, 'data'), etc = join(dir, 'etc'), lib = join(dir, 'lib');
  for (const d of [page, pkg, etc, lib]) mkdirSync(d, { recursive: true });
  const world = `${'c'.repeat(32)}-${'c'.repeat(32)}-0`;
  // Stand-ins: worldd answers `schemas` (stage's start check); deploy says what is pinned; both read a store generation
  // (#4954: they carry its refusal, 'generation-bad: '), and so does the installed supervisor.
  exe(join(bins, 'worldd'), '# generation-bad: \nexit 0');
  exe(join(bins, 'gatewayd'), 'exit 0');
  exe(join(bins, 'directoryd'), 'exit 0');
  exe(join(bins, 'deploy'), '# generation-bad: \necho 1220' + '0'.repeat(64));
  exe(join(bins, 'gateway-upgrade'), 'exit 0');
  exe(join(bins, 'world-aside'), 'echo "dry run: 3 objects of $1 would move; nothing changed"');
  exe(join(bins, 'assets-check'), 'exit 0');
  for (const b of ['store-copy', 'ops']) exe(join(bins, b), 'exit 0');
  exe(join(bins, 'templates'), 'exit 0');
  exe(join(lib, 'supervisor'), 'if [ "$1" = generation ]; then echo none; exit 0; fi; if command -v sha256sum > /dev/null; then s=$(sha256sum "$2"); else s=$(shasum -a 256 "$2"); fi; echo "1220$(echo "$s" | cut -c1-64)"');
  writeFileSync(join(page, 'index.html'), '<!doctype html>');
  writeFileSync(join(pkg, 'replica.js'), 'export function initSync() {}\n');
  writeFileSync(join(pkg, 'replica_bg.wasm'), Buffer.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]));
  writeFileSync(join(etc, 'cutover.env'), `WORLD="${world}"\n`);
  const folder = join(data, 'worlds/worlds', world);
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'facts.json'), '{}');
  writeFileSync(join(folder, 'world.json'), '{"entry": [1000, 2000]}');

  const client = join(dir, 'client');
  standInClient(client);
  const bundled = run(['bundle', out, sha, '0.133.1', bins, page, client, pkg]);
  assert.equal(bundled.status, 0, bundled.stdout + bundled.stderr);
  const env = { RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds'), RESEED_DATA: data, RESEED_ETC: etc, RESEED_LIB: lib };
  const staged = run(['stage', out], env);
  assert.equal(staged.status, 0, staged.stdout + staged.stderr);
  const check = run(['reseed', sha, 'check'], env);
  assert.equal(check.status, 0, check.stdout + check.stderr);
  const rel = join(data, 'releases', sha);
  assert.match(check.stdout, new RegExp(`kind entries +${rel}/reseed/kinds \\(\\d+ entries\\)`));
  // #4837: Eden's stock and its libraries go with the release, as a world folder keeps them, and the reseed seeds with them
  assert.match(check.stdout, new RegExp(`stock +${rel}/reseed/stock/stock\\.json`));
  for (const f of ['stock.json', 'library/books.json', 'library/garments.json']) assert.ok(existsSync(join(rel, 'reseed/stock', f)), f);
  assert.match(check.stdout, /generation +the fresh world's objects under g\/\d{8}T\d{6}Z\/; the old world's \(at their keys\) stay where they are: none moves/);
  assert.match(check.stdout, /check only; nothing changed/);
  // a fresh reseed refuses while a reseed to this build is not undone, and names the label to resume
  const manifest = readFileSync(join(rel, 'manifest.json'), 'utf8');
  const built = /"name":"worldd","hash":"(1220[0-9a-f]{64})"/.exec(manifest)[1];
  mkdirSync(join(data, 'worlds/aside'), { recursive: true });
  writeFileSync(join(data, 'worlds/aside', `${world}-20261124T000000Z.reseed`), `world=${world}\nold=1220${'0'.repeat(64)}\nnew=${built}\nlabel=20261124T000000Z\n`);
  const again = run(['reseed', sha, 'check'], env);
  assert.equal(again.status, 1, again.stdout + again.stderr);
  assert.match(again.stderr, /reseed 20261124T000000Z to this build is not undone: resume it \(reseed=20261124T000000Z/);
  writeFileSync(join(data, 'worlds/aside', `${world}-20261124T000000Z.reseed`), `world=${world}\nnew=${built}\nlabel=20261124T000000Z\nundone=20261124T010000Z\n`);
  assert.equal(run(['reseed', sha, 'check'], env).status, 0, 'an undone reseed does not block a fresh one');
  // and an undone reseed is not resumed
  const resumed = run(['reseed', sha, 'check', '20261124T000000Z'], env);
  assert.equal(resumed.status, 1, resumed.stdout + resumed.stderr);
  assert.match(resumed.stderr, /reseed 20261124T000000Z was undone: start a fresh reseed instead/);
  // a label that is not one is refused before anything runs
  assert.equal(run(['reseed', sha, 'run', 'tomorrow'], env).status, 1);
  assert.equal(run(['reseed-undo', 'nope', 'check'], env).status, 2);
});

// #9982: a release carries the launcher and the unit files it does not lay, and never fails for them.
test('the launcher goes with a release under its own list, and nothing about it stops one', () => {
  const t = join(dir, 'launcher'), bins = join(t, 'bins'), page = join(t, 'page'), client = join(t, 'client'), pkg = join(t, 'pkg');
  for (const d of [page, pkg]) mkdirSync(d, { recursive: true });
  standInClient(client);
  for (const b of ['worldd', 'gatewayd', 'directoryd', 'deploy', 'gateway-upgrade', 'world-aside', 'assets-check', 'store-copy', 'templates', 'ops']) exe(join(bins, b), 'exit 0');
  writeFileSync(join(page, 'index.html'), '<!doctype html>');
  writeFileSync(join(pkg, 'replica.js'), 'export function initSync() {}\n');
  const files = ['souls-agents.service', 'souls-gateway@.service', 'supervisor', 'worldd@.service'];
  // as the real one: `hash <file>` prints the file's hash as a build is named
  const starts = 'if command -v sha256sum > /dev/null; then s=$(sha256sum "$2"); else s=$(shasum -a 256 "$2"); fi; echo "1220$(echo "$s" | cut -c1-64)"';
  const bundle = (name, supervisor) => {
    rmSync(join(bins, 'supervisor'), { force: true });
    if (supervisor) exe(join(bins, 'supervisor'), supervisor);
    const out = join(t, name), r = run(['bundle', out, sha, '0.198.0', bins, page, client, pkg]);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    return { out, said: r.stdout, manifest: readFileSync(join(out, 'manifest.json'), 'utf8') };
  };
  const data = join(t, 'data'), rel = join(data, 'releases', sha), env = { RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds') };
  const stage = (out) => {
    const r = run(['stage', out], env);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.ok(!existsSync(join(rel, '.launcher.new')), 'nothing half copied is left');
    return r.stdout;
  };
  const hashOf = (f) => `1220${createHash('sha256').update(readFileSync(f)).digest('hex')}`;

  const whole = bundle('whole', starts);
  assert.doesNotMatch(whole.said, /release\.launcher/);
  assert.doesNotMatch(stage(whole.out), /release\.launcher/);
  assert.deepEqual(readdirSync(join(rel, 'launcher')).sort(), ['files.json', ...files]);
  const list = JSON.parse(readFileSync(join(rel, 'launcher/files.json'), 'utf8'));
  assert.equal(list.commit, sha);
  assert.deepEqual(list.artifacts.map((a) => a.name).sort(), files);
  for (const a of list.artifacts) assert.equal(hashOf(join(rel, 'launcher', a.name)), a.hash, a.name);
  for (const u of files.filter((f) => f !== 'supervisor')) assert.equal(readFileSync(join(rel, 'launcher', u), 'utf8'), readFileSync(join(here, '../units', u), 'utf8'), u);

  // it was not built: the same release without it, and an earlier stage's copy goes
  const without = bundle('without', null);
  assert.match(without.said, /^warn: release\.launcher: the release goes on without/m);
  assert.doesNotMatch(whole.manifest + without.manifest, /supervisor|launcher/, 'manifest.json says nothing of the launcher');
  assert.ok(!existsSync(join(without.out, 'launcher')));
  assert.match(stage(without.out), /^warn: release\.launcher: /m);
  assert.ok(!existsSync(join(rel, 'launcher')), 'the copy of an earlier stage is not taken for this one\'s');

  // it does not start on the machine; a file is not what the list names: a warning each
  assert.doesNotMatch(stage(whole.out), /release\.launcher/);
  const from = join(whole.out, 'launcher');
  exe(join(from, 'supervisor'), 'exit 127');
  writeFileSync(join(from, 'files.json'), readFileSync(join(from, 'files.json'), 'utf8').replace(/("name":"supervisor","hash":")[^"]*/, `$1${hashOf(join(from, 'supervisor'))}`));
  assert.match(stage(whole.out), /the launcher does not start on this machine\nwarn: release\.launcher: /);
  assert.ok(!existsSync(join(rel, 'launcher')));
  writeFileSync(join(from, 'worldd@.service'), '# another\n');
  assert.match(stage(whole.out), /the launcher's worldd@\.service is not what its list names\nwarn: release\.launcher: /);
  assert.ok(!existsSync(join(rel, 'launcher')));
});

test('move: the directory and the origin go on the release once, after the worlds and the gateway, and go back when unhealthy', async () => {
  const t = join(dir, 'services'), bins = join(t, 'bins'), page = join(t, 'page'), pkg = join(t, 'pkg');
  const client = join(t, 'client'), out = join(t, 'bundle');
  for (const d of [page, pkg]) mkdirSync(d, { recursive: true });
  standInClient(client);
  // Stand-ins: deploy and gateway-upgrade say what they moved in the machine's log; directoryd is the release's.
  exe(join(bins, 'worldd'), 'exit 0');
  exe(join(bins, 'gatewayd'), 'exit 0');
  exe(join(bins, 'directoryd'), '# the release\'s directoryd');
  // FENCE_DURING: a fence file the first deploy sets, as an archive asked for while the move runs (#7498)
  // ARCHIVED_ROW: the world whose directory row the launch guard reads as archived (#7677); ROW_DURING: a world whose
  // row the first deploy marks so, as an archive asked for while the move runs
  exe(join(bins, 'deploy'), ['if [ "$1" = archived ]; then if [ "$2" = "${ARCHIVED_ROW:-}" ] || { [ -n "${ROW_DURING:-}" ] && [ -e "$LOG.row" ] && [ "$2" = "$ROW_DURING" ]; }; then echo "archived world-archived"; else echo active; fi; exit 0; fi',
    // #6586: a world ASLEEP names, deployed with --leave-asleep, is pinned and not started: it ends MovedAsleep
    'case " $* " in *" --leave-asleep "*) case " ${ASLEEP:-} " in *" $1 "*) echo "deploy $1 moved asleep" >> "$LOG"; echo MovedAsleep; exit 0 ;; esac ;; esac',
    'echo "deploy $1" >> "$LOG"; [ -z "${FENCE_DURING:-}" ] || touch "$FENCE_DURING"; [ -z "${ROW_DURING:-}" ] || touch "$LOG.row"'].join('\n'));
  exe(join(bins, 'gateway-upgrade'), 'echo "gateway-upgrade" >> "$LOG"; echo "$*" >> "$LOG.gateways"');
  exe(join(bins, 'world-aside'), 'exit 0');
  exe(join(bins, 'assets-check'), 'exit 0');
  for (const b of ['store-copy', 'ops']) exe(join(bins, b), 'exit 0');
  exe(join(bins, 'templates'), 'exit 0');
  writeFileSync(join(page, 'index.html'), '<!doctype html>');
  writeFileSync(join(pkg, 'replica.js'), 'export function initSync() {}\n');
  writeFileSync(join(pkg, 'replica_bg.wasm'), Buffer.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]));
  const bundled = run(['bundle', out, sha, '0.135.1', bins, page, client, pkg]);
  assert.equal(bundled.status, 0, bundled.stdout + bundled.stderr);
  for (const a of ['directoryd', 'origin\\.tar', 'units\\.tar', 'watch\\.tar', 'mcp\\.tar', 'proxy\\.tar']) assert.match(bundled.stdout, new RegExp(`  ${a} +1220`));
  // #6558: the front door's files, as frontdoor-install.sh needs them beside it
  const proxyTar = spawnSync('tar', ['-tf', join(out, 'artifacts/proxy.tar')], { encoding: 'utf8' }).stdout.split('\n').map((f) => f.replace(/^\.\//, '')).filter((f) => f && f !== '.');
  assert.deepEqual(proxyTar.sort(), ['front-paths.json', 'frontdoor-install.sh', 'moved-install.sh', 'soul-game-moved.caddy', 'souls-game.caddy']);
  const unitsDir = join(here, '../units');
  const read = (f) => readFileSync(f, 'utf8');

  // One machine: two worlds (the first's stream named in its views/world.json), the previous directoryd, origin and
  // directory unit (the origin's unit is already the release's), and systemctl and curl that write to its log. curl
  // answers the directory 401 and the origin 200, unless BAD_DIRECTORY or BAD_ORIGIN makes the release's one unhealthy.
  const machine = (name, extra = {}) => {
    const m = join(t, name), data = join(m, 'data'), lib = join(m, 'lib'), etc = join(m, 'etc'), units = join(m, 'units');
    const shim = join(m, 'shim'), log = join(m, 'log');
    for (const d of [etc, units, join(lib, 'origin')]) mkdirSync(d, { recursive: true });
    const worlds = ['a', 'b'].map((c) => `${c.repeat(32)}-${c.repeat(32)}-0`);
    for (const w of worlds) mkdirSync(join(data, 'worlds/worlds', w, 'views'), { recursive: true });
    writeFileSync(join(data, 'worlds/worlds', worlds[0], 'views/world.json'), '{"stream": "views/root/", "history": "history/"}');
    writeFileSync(join(lib, 'directoryd'), '# the previous directoryd\n');
    writeFileSync(join(lib, 'origin/origin.mjs'), '// the previous origin\n');
    writeFileSync(join(units, 'souls-directory.service'), '# the previous unit\n');
    writeFileSync(join(units, 'souls-origin.service'), readFileSync(join(unitsDir, 'souls-origin.service')));
    writeFileSync(join(etc, 'directory.args'), 'DIRECTORYD_ARGS=--listen 127.0.0.1:7999 --store /nowhere\n');
    // WATCH: the operator installed the watcher's look (its env file), a hand-made copy and unit before releases moved it
    if (extra.WATCH) {
      writeFileSync(join(etc, 'watch.env'), 'WATCH_TOKEN=test\n');
      mkdirSync(join(lib, 'watch'));
      writeFileSync(join(lib, 'watch/look.mjs'), '// the previous look\n');
      writeFileSync(join(units, 'souls-watch-look.service'), '# the previous look unit\n');
    }
    // MCP_BEFORE: a connector an earlier release moved and enabled (its copy answers its card)
    if (extra.MCP_BEFORE) {
      mkdirSync(join(lib, 'mcp'));
      writeFileSync(join(lib, 'mcp/version.env'), 'MCP_VERSION=previous\n');
      writeFileSync(join(units, 'souls-mcp.service'), '# the previous connector unit\n');
      writeFileSync(`${log}.mcp-enabled`, '');
    }
    // is-enabled answers, unlogged: each world's worldd is enabled unless DISABLED names it (worldd@<world>)
    // #6198: the connector's unit is disabled until the release enables it (then $LOG.mcp-enabled says so)
    // #6586: worldd@<world> is inactive with last exit 75 (asleep) when ASLEEP names it, else active; unlogged
    // UNIT: what `systemctl show` says of every unit, and CAT its text, unlogged; without them, that it knows no unit.
    // LOAD: every unit's LoadState; MASKED names the worlds whose unit is masked
    // systemd-run: the settings files and the credentials as systemd gives them, then the command; its words, to $LOG.asked
    exe(join(shim, 'systemd-run'), [
      '[ -z "$NO_RUN" ] || { echo "Failed to start transient service unit" >&2; exit 1; }',
      'echo "$*" >> "$LOG.asked"',
      'while [ $# -gt 0 ]; do case $1 in -p) case $2 in EnvironmentFile=*) f=${2#*=}; case $f in -*) f=${f#-}; [ -e "$f" ] || f=/dev/null ;; esac; set -a; . "$f"; set +a ;; Environment=*) export "${2#*=}" ;; LoadCredential=*) c=${2#*=}; CREDENTIALS_DIRECTORY=$LOG.credentials; export CREDENTIALS_DIRECTORY; mkdir -p "$CREDENTIALS_DIRECTORY"; cp "${c#*:}" "$CREDENTIALS_DIRECTORY/${c%%:*}" || { echo "Failed to set up credentials" >&2; exit 243; } ;; esac; shift ;; -*) ;; *) break ;; esac; shift; done',
      'exec "$@"',
    ].join('\n'));
    exe(join(shim, 'systemctl'), [
      'case "$1 $3 $4" in "show -p LoadState") if [ -n "$MUTE" ]; then exit 1; elif [ -n "$UNIT" ]; then w=${2#worldd@}; w=" ${w%.service} "; on=active; load=${LOAD:-loaded}; case " $STILL $ASLEEP " in *"$w"*) on=inactive ;; esac; case " $MASKED " in *"$w"*) load=masked ;; esac; printf "LoadState=%s\\nActiveState=%s\\n%s\\n" "$load" "$on" "$UNIT"; else echo LoadState=not-found; fi; exit 0 ;; esac',
      'case $1 in cat) printf "%s\\n" "$CAT"; exit 0 ;; esac',
      'case "$1 $2" in "is-active --quiet") case $3 in worldd@*) w=${3#worldd@}; case " $STILL " in *" ${w%.service} "*) exit 3 ;; esac; case " $ASLEEP " in *" ${w%.service} "*) exit 3 ;; esac; exit 0 ;; esac ;; esac',
      'case "$1 $2 $3 $4" in "show -p ExecMainStatus --value") w=${5#worldd@}; case " $ASLEEP " in *" ${w%.service} "*) echo 75 ;; *) echo 0 ;; esac; exit 0 ;; esac',
      'case "$1 $2" in "is-enabled souls-mcp.service") if [ -f "$LOG.mcp-enabled" ]; then echo enabled; exit 0; fi; echo disabled; exit 1 ;; esac',
      'case "$1" in is-enabled) case " $DISABLED " in *" ${2%.service} "*) echo disabled; exit 1 ;; esac; echo enabled; exit 0 ;; esac',
      'case "$1 $3" in "enable souls-mcp.service") touch "$LOG.mcp-enabled" ;; esac',
      'echo "systemctl $*" >> "$LOG"',
    ].join('\n'));
    exe(join(shim, 'curl'), [
      'for a in "$@"; do url=$a; done',
      'echo "curl $url" >> "$LOG"',
      'case $url in',
      '  */v1/account/session) if [ -n "$BAD_DIRECTORY" ] && grep -q release "$RELEASE_LIB/directoryd"; then printf 500; else printf 401; fi ;;',
      '  */ops/watch) if [ -n "$BAD_WATCH" ] && [ -f "$RELEASE_LIB/watch/watch/look.mjs" ]; then printf 000; else printf 401; fi ;;',
      '  */.well-known/mcp/server.json) if [ -n "$BAD_MCP" ] && ! { [ -f "$RELEASE_LIB/mcp/version.env" ] && grep -q previous "$RELEASE_LIB/mcp/version.env"; }; then printf 000; else printf 200; fi ;;',
      '  *) if [ -n "$BAD_ORIGIN" ] && ! grep -q previous "$RELEASE_LIB/origin/origin.mjs"; then printf 503; else printf 200; fi ;;',
      'esac',
    ].join('\n'));
    const env = { RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds'), RELEASE_LIB: lib, RELEASE_ETC: etc, RELEASE_UNITS: units,
      RELEASE_CADDY_ETC: join(m, 'caddy'), RELEASE_HEALTH_S: '1', LOG: log, PATH: `${shim}:${process.env.PATH}`, ...extra };
    const staged = run(['stage', out], env);
    assert.equal(staged.status, 0, staged.stdout + staged.stderr);
    return { env, lib, units, worlds, rel: join(data, 'releases', sha), lines: () => read(log).trim().split('\n') };
  };

  const lines0 = (m) => (existsSync(m.env.LOG) ? m.lines() : []);

  // Healthy: both worlds and the gateway first, then one daemon-reload for the changed directory unit, then each
  // service restarted once and asked; the release's programs and units are in place and nothing is left beside them.
  const ok = machine('ok');
  // #6199: Eden registered in the world-authority map, its alias not yet set
  const okMap = join(ok.env.RELEASE_ETC, 'placement-data/authority.json');
  mkdirSync(dirname(okMap));
  writeFileSync(okMap, JSON.stringify({ format: 'souls/world-authority/1', worlds: { eden: { instance: ok.worlds[0], creator: `${'0'.repeat(32)}:1` } } }));
  const moved = run(['move', sha], ok.env);
  assert.equal(moved.status, 0, moved.stdout + moved.stderr);
  assert.deepEqual(ok.lines(), [
    `deploy ${ok.worlds[0]}`, `deploy ${ok.worlds[1]}`, 'gateway-upgrade',
    'systemctl daemon-reload', 'systemctl restart souls-directory.service', 'curl http://127.0.0.1:7999/v1/account/session',
    'systemctl restart souls-origin.service', `curl http://localhost:7320/w/${ok.worlds[0]}/views/root/pointer`,
    'systemctl daemon-reload', 'systemctl restart souls-mcp.service', 'curl http://127.0.0.1:7360/.well-known/mcp/server.json',
    'systemctl enable --quiet souls-mcp.service',
  ]);
  assert.equal(read(join(ok.lib, 'directoryd')), read(join(bins, 'directoryd')));
  assert.equal(read(join(ok.lib, 'origin/origin.mjs')), read(join(here, '../../origin/origin.mjs')));
  assert.equal(read(join(ok.units, 'souls-directory.service')), read(join(unitsDir, 'souls-directory.service')));
  assert.equal(existsSync(join(ok.lib, '.directoryd.prev')) || existsSync(join(ok.lib, '.origin.prev')), false);
  assert.match(moved.stdout, /souls-directory\.service answers 401/);
  assert.match(moved.stdout, /souls-origin\.service answers 200/);
  assert.match(moved.stdout, /the directory and the origin$/m);
  // #6558: last, the front door's files beside the library's others; no front door on this machine, nothing to compare
  assert.equal(read(join(ok.lib, 'proxy/frontdoor-install.sh')), read(join(here, '../proxy/frontdoor-install.sh')));
  assert.match(moved.stdout, /front-door: no live front door here \(\S+caddy\/sites\/soul-game\.caddy\): nothing to compare\nmoved: /);
  assert.doesNotMatch(moved.stdout, /warn: /);
  // Unit files a release does not lay: the older ones here are named, one that is the release's is not, and none changes.
  const older = machine('older');
  writeFileSync(join(older.units, 'souls-gateway@.service'), '# an older unit\n');
  writeFileSync(join(older.units, 'souls-agents.service'), '# an older unit\n');
  writeFileSync(join(older.units, 'worldd@.service'), readFileSync(join(unitsDir, 'worldd@.service')));
  const lag = run(['move', sha], older.env);
  assert.equal(lag.status, 0, lag.stdout + lag.stderr);
  assert.match(lag.stdout, /^warn: release\.units-differ: this machine's souls-gateway@\.service souls-agents\.service differ from this release's/m);
  assert.equal(read(join(older.units, 'souls-gateway@.service')), '# an older unit\n');
  assert.match(moved.stdout, /move: no \S+watch\.env: the watcher's look is not installed on this machine/);
  // #6198: the chat-app connector, installed by its first release: its unit, the pinned client release unpacked (#7361;
  // its modules load where they are), the daemon's library and the release's version; enabled once it answered its card
  assert.match(moved.stdout, /souls-mcp\.service answers 200/);
  assert.equal(read(join(ok.units, 'souls-mcp.service')), read(join(unitsDir, 'souls-mcp.service')));
  assert.equal(read(join(ok.lib, 'mcp/app/src/mcp/server.mjs')), STAND_IN_SERVER, 'the pinned client\'s own connector (#7361)');
  // root unpacks mcp.tar and souls-mcp.service runs as souls (0.159): the client's private folders are readable by others
  for (const d of ['mcp/app', 'mcp/app/src', 'mcp/app/src/mcp']) assert.equal(statSync(join(ok.lib, d)).mode & 0o055, 0o055, d);
  assert.equal(read(join(ok.lib, 'mcp/pkg/replica.js')), read(join(pkg, 'replica.js')));
  assert.equal(read(join(ok.lib, 'mcp/version.env')), 'MCP_VERSION=0.135.1\n');
  const mcpLoads = spawnSync(process.execPath, ['--input-type=module', '-e', `const m = await import(${JSON.stringify(join(ok.lib, 'mcp/app/src/mcp/server.mjs'))}); console.log(typeof m.mcpService)`], { encoding: 'utf8' });
  assert.equal(mcpLoads.stdout.trim(), 'function', mcpLoads.stderr);
  const routes = join(t, 'routes.json'), mcpWorlds = join(t, 'mcp-worlds.json');
  writeFileSync(routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:7330' }, gone: { gateway: 'http://127.0.0.1:7501', archived: true } } }));
  const wrote = spawnSync(process.execPath, [join(ok.lib, 'mcp/ops/proxy/mcp-worlds.mjs'), routes, mcpWorlds], { encoding: 'utf8' });
  assert.equal(wrote.status, 0, wrote.stderr);
  assert.deepEqual(JSON.parse(read(mcpWorlds)), { eden: 'ws://127.0.0.1:7330/v2/ws' }, 'each world not archived, at its own gatewayd');
  assert.equal(statSync(mcpWorlds).mode & 0o777, 0o600);
  // R13: the move gave the directory the mailbox key before it restarted it, and checked the gateways (none here)
  assert.match(read(join(ok.env.RELEASE_ETC, 'directory.args')), / --mailbox-key \S+mailbox\.key\n$/);
  assert.match(moved.stdout, /mailbox: add --mailbox-key [\s\S]*mailbox: no gateway here to check/);
  // #6535: the move adds the kept inbox after the mailbox, before the gateway (none here)
  assert.match(moved.stdout, /mailbox: add --mailbox-key [\s\S]*inbox: no gateway here\n[\s\S]*move: gateway-upgrade/);
  // #6199: the move set the Eden alias, after the mailbox and before the gateway
  assert.match(moved.stdout, /mailbox: [\s\S]*eden-alias: created: eden-2026 -> eden\n[\s\S]*move: gateway-upgrade/);
  assert.equal(JSON.parse(read(okMap)).aliases['eden-2026'], 'eden');
  // a second dispatch of the same release restarts nothing again, and leaves the alias alone
  const before = ok.lines().length;
  const again = run(['move', sha], ok.env);
  assert.equal(again.status, 0);
  assert.match(again.stdout, /eden-alias: unchanged: eden-2026 -> eden/);
  assert.equal(ok.lines().slice(before).filter((l) => l.startsWith('systemctl')).length, 0);

  // A world whose worldd unit is disabled was stopped on purpose (29 Nov): the move leaves it stopped. It is not
  // deployed (a deploy restarts the world), its gateway is not upgraded, and the move still ends moved.
  const off = machine('off');
  off.env.DISABLED = `worldd@${off.worlds[1]}`;
  const skipped = run(['move', sha], off.env);
  assert.equal(skipped.status, 0, skipped.stdout + skipped.stderr);
  assert.deepEqual(off.lines().filter((l) => l.startsWith('deploy')), [`deploy ${off.worlds[0]}`]);
  assert.doesNotMatch(read(`${off.env.LOG}.gateways`), new RegExp(off.worlds[1]));
  assert.match(skipped.stdout, new RegExp(`move: ${off.worlds[1]} stays stopped: worldd@${off.worlds[1]} is disabled`));
  assert.match(skipped.stdout, /is live on 1 worlds/);

  // #6586: a sleeper is deployed --leave-asleep, pinned and not started, and the move is green; with no canary named the
  // canary is the first awake world. A sleeping canary is restarted and watched (deployed without the flag).
  const sleepy = machine('asleep');
  sleepy.env.ASLEEP = sleepy.worlds[0];
  const slept = run(['move', sha], sleepy.env);
  assert.equal(slept.status, 0, slept.stdout + slept.stderr);
  assert.deepEqual(sleepy.lines().filter((l) => l.startsWith('deploy')), [`deploy ${sleepy.worlds[1]}`, `deploy ${sleepy.worlds[0]} moved asleep`]);
  assert.match(slept.stdout, new RegExp(`move: ${sleepy.worlds[0]} is asleep: it is moved asleep unless it is the canary`));
  assert.match(slept.stdout, new RegExp(`canary ${sleepy.worlds[1]}, then 2 worlds`));
  assert.match(slept.stdout, new RegExp(`move: 1 moved asleep \\(pinned, not started; each takes the build at its next wake\\): ${sleepy.worlds[0]}$`, 'm'));
  assert.match(slept.stdout, /is live on 2 worlds \(1 of them asleep, at their next wake\)/);
  assert.equal(read(join(sleepy.rel, 'moved', sleepy.worlds[0])), 'asleep\n');
  const woken = machine('asleep-canary');
  woken.env.ASLEEP = woken.worlds[0];
  const named = run(['move', sha, woken.worlds[0]], woken.env);
  assert.equal(named.status, 0, named.stdout + named.stderr);
  assert.deepEqual(woken.lines().filter((l) => l.startsWith('deploy')), [`deploy ${woken.worlds[0]}`, `deploy ${woken.worlds[1]}`]);

  // #7498: a world being archived carries the archive's fence, which both its units test before they start, so a
  // deploy could only fail (0.163). The move names it and leaves it, and news announces the release without it.
  const fenced = machine('fenced');
  mkdirSync(join(fenced.env.RELEASE_ETC, 'placement-data/archived'), { recursive: true });
  writeFileSync(join(fenced.env.RELEASE_ETC, 'placement-data/archived', fenced.worlds[1]), '{"format":"souls/archive-fence/1"}\n');
  const left = run(['move', sha], fenced.env);
  assert.equal(left.status, 0, left.stdout + left.stderr);
  assert.deepEqual(fenced.lines().filter((l) => l.startsWith('deploy')), [`deploy ${fenced.worlds[0]}`]);
  assert.doesNotMatch(read(`${fenced.env.LOG}.gateways`), new RegExp(fenced.worlds[1]));
  assert.match(left.stdout, new RegExp(`move: ${fenced.worlds[1]} left as it is: its archive fence is set`));
  const told = run(['news', sha, '0.0', 'https://example.invalid/r', '2026-12-10'], fenced.env);
  assert.equal(told.status, 0, told.stdout + told.stderr);
  assert.match(told.stdout, /news: one entry/);
  // An archive asked for while the move runs: the fence is checked again just before each deploy, and the world's
  // gateway is not upgraded either.
  const during = machine('fenced-during', { FENCE_DURING: '' });
  const fence = join(during.env.RELEASE_ETC, 'placement-data/archived', during.worlds[1]);
  mkdirSync(dirname(fence), { recursive: true });
  const mid = run(['move', sha], { ...during.env, FENCE_DURING: fence });
  assert.equal(mid.status, 0, mid.stdout + mid.stderr);
  assert.deepEqual(during.lines().filter((l) => l.startsWith('deploy')), [`deploy ${during.worlds[0]}`]);
  assert.match(mid.stdout, new RegExp(`move: ${during.worlds[1]} left as it is: its archive fence is set .*\\(set during the move\\)`));
  assert.doesNotMatch(read(`${during.env.LOG}.gateways`), new RegExp(during.worlds[1]));

  // #7717: a world in a restart loop (it serves, then is killed, again and again: 0.167's held world) answers a probe in
  // one window and not the next. Its supervisor's restart record holds 3 failed exits in the last 10 minutes: the move
  // leaves it as it is, named, its gateway not upgraded, and goes on; news names it. The other world's record holds
  // only old failures and planned stops: it is deployed as ever.
  const loop = machine('looping');
  const health = join(loop.env.WORLDS_ROOT, 'health'), now = Date.now();
  mkdirSync(health, { recursive: true });
  const lines = (...l) => l.map(([ago, what]) => `${now - ago * 1000} ${what}\n`).join('');
  writeFileSync(join(health, `${loop.worlds[1]}.log`), lines([300, 'start'], [295, 'ready'], [230, 'exit oom-kill (killed KILL)'], [195, 'start'], [190, 'ready'],
    [125, 'exit oom-kill (killed KILL)'], [90, 'start'], [85, 'ready'], [20, 'exit oom-kill (killed KILL)']));
  writeFileSync(join(health, `${loop.worlds[0]}.log`), lines([7200, 'exit crashed'], [7000, 'exit crashed'], [6900, 'exit crashed'], [6800, 'start'], [6790, 'ready'], [60, 'stop'], [59, 'start'], [55, 'ready']));
  const looped = run(['move', sha], loop.env);
  assert.equal(looped.status, 0, looped.stdout + looped.stderr);
  assert.deepEqual(loop.lines().filter((l) => l.startsWith('deploy')), [`deploy ${loop.worlds[0]}`]);
  assert.match(looped.stdout, new RegExp(`move: ${loop.worlds[1]} left as it is: restarting in a loop \\(3 failed exits in the last 10 min\\)`));
  assert.doesNotMatch(looped.stdout, new RegExp(`move: ${loop.worlds[0]} left as it is`));
  assert.doesNotMatch(read(`${loop.env.LOG}.gateways`), new RegExp(loop.worlds[1]));
  assert.match(read(`${loop.env.LOG}.gateways`), new RegExp(loop.worlds[0]));
  assert.match(looped.stdout, /is live on 1 worlds/);
  const loopNews = run(['news', sha, '0.0', 'https://example.invalid/r', '2026-12-10'], loop.env);
  assert.equal(loopNews.status, 0, loopNews.stdout + loopNews.stderr);
  assert.match(loopNews.stdout, new RegExp(`news: ${loop.worlds[1]} left as it is: restarting in a loop`));

  // #7677: a world whose directory row is archiving or archived with no fence (an archive that failed after the row
  // changed, 0.166) still serves, but the launch guard refuses every restart: the move leaves it as it is, its gateway
  // not upgraded, the other worlds move, and news announces the release without it, naming it.
  const row = machine('archive-row', { ARCHIVED_ROW: '' });
  const rowLeft = run(['move', sha], { ...row.env, ARCHIVED_ROW: row.worlds[1] });
  assert.equal(rowLeft.status, 0, rowLeft.stdout + rowLeft.stderr);
  assert.deepEqual(row.lines().filter((l) => l.startsWith('deploy')), [`deploy ${row.worlds[0]}`]);
  assert.match(rowLeft.stdout, new RegExp(`move: ${row.worlds[1]} left as it is: its directory row is archived or being archived`));
  assert.doesNotMatch(read(`${row.env.LOG}.gateways`), new RegExp(row.worlds[1]));
  assert.match(rowLeft.stdout, /is live on 1 worlds/);
  const rowNews = run(['news', sha, '0.0', 'https://example.invalid/r', '2026-12-10'], { ...row.env, ARCHIVED_ROW: row.worlds[1] });
  assert.equal(rowNews.status, 0, rowNews.stdout + rowNews.stderr);
  assert.match(rowNews.stdout, new RegExp(`news: ${row.worlds[1]} left as it is: its directory row is archived`));
  // a row marked while the move runs: asked again just before each deploy
  const rowMid = machine('archive-row-during');
  const marked = run(['move', sha], { ...rowMid.env, ROW_DURING: rowMid.worlds[1] });
  assert.equal(marked.status, 0, marked.stdout + marked.stderr);
  assert.deepEqual(rowMid.lines().filter((l) => l.startsWith('deploy')), [`deploy ${rowMid.worlds[0]}`]);
  assert.match(marked.stdout, new RegExp(`move: ${rowMid.worlds[1]} left as it is: its directory row is archived .*\\(set during the move\\)`));
  assert.doesNotMatch(read(`${rowMid.env.LOG}.gateways`), new RegExp(rowMid.worlds[1]));

  // #7527: a world whose socket does not answer before the move is dead on any build (0.164): it is left as it is,
  // named, its gateway not upgraded or asked, and news announces the release without it, naming it.
  const dead = machine('dead', { RELEASE_PROBE_SERVING: '1', RELEASE_SERVING_S: '1' });
  const live = await serve(join(dead.env.RELEASE_DATA, 'run'), [dead.worlds[0]]);
  try {
    const passed = run(['move', sha], dead.env);
    assert.equal(passed.status, 0, passed.stdout + passed.stderr);
    assert.deepEqual(dead.lines().filter((l) => l.startsWith('deploy')), [`deploy ${dead.worlds[0]}`]);
    assert.match(passed.stdout, new RegExp(`move: ${dead.worlds[1]} left as it is: not serving before the move`));
    assert.doesNotMatch(read(`${dead.env.LOG}.gateways`), new RegExp(dead.worlds[1]));
    assert.match(passed.stdout, /is live on 1 worlds/);
    const named = run(['news', sha, '0.0', 'https://example.invalid/r', '2026-12-10'], dead.env);
    assert.equal(named.status, 0, named.stdout + named.stderr);
    assert.match(named.stdout, new RegExp(`news: ${dead.worlds[1]} left as it is: not serving before the move`));
    assert.match(named.stdout, /news: one entry/);
    // the dead world as the named canary: the move refuses, and says why
    const deadCanary = run(['move', sha, dead.worlds[1]], dead.env);
    assert.equal(deadCanary.status, 3, deadCanary.stdout + deadCanary.stderr);
    assert.match(deadCanary.stdout, /refused: release\.canary-not-serving/);
  } finally { live.kill(); }

  // A world's start that cannot read a file its settings name is down on every build, and a rehearsal, run without those
  // settings, does not see it: the move asks as the unit's own user before anything restarts, and refuses.
  const reads = machine('reads'), etcOf = reads.env.RELEASE_ETC, keyFile = join(etcOf, 'a.key'), secrets = join(etcOf, 'secrets.env');
  const asUnit = { ...reads.env, UNIT: `User=souls\nSupplementaryGroups=\nProtectHome=yes\nEnvironment=\nEnvironmentFiles=${join(etcOf, 'directory.env')} (ignore_errors=yes)\nEnvironmentFiles=${secrets} (ignore_errors=yes)` };
  const note = join(etcOf, 'reads-check.txt');
  const refusedFor = (why, more = {}) => {
    const quietly = lines0(reads);
    for (const cmd of [['reads'], ['move', sha]]) {
      const r = run(cmd, { ...asUnit, ...more });
      assert.equal(r.status, 3, r.stdout + r.stderr);
      assert.match(r.stdout, /refused: release\.unreadable: 3 of 3 could not start again: nothing was restarted \(reads-check\.txt/);
      assert.ok(!(r.stdout + r.stderr).includes(keyFile) && !r.stdout.includes('SOULS_BACKUP'), 'the log is public');
      const said = read(note).trim().split('\n');
      assert.deepEqual(said.map((l) => l.split(' ')[0]), [...reads.worlds.map((w) => `worldd@${w}.service`), 'souls-directory.service']);
      for (const l of said) assert.match(l, why);
      assert.equal(statSync(note).mode & 0o777, 0o600);
      assert.deepEqual(lines0(reads), quietly, 'no world deployed, nothing restarted');
    }
  };
  writeFileSync(secrets, 'SOULS_BACKUP_URL=s3:https://store.test/backup\n');
  refusedFor(/cannot: SOULS_BACKUP_URL is set and SOULS_BACKUP_KEY_FILE is not/);
  writeFileSync(secrets, `SOULS_BACKUP_URL=s3:https://store.test/backup\nSOULS_BACKUP_KEY_FILE=${keyFile}\n`);
  refusedFor(/cannot: the file SOULS_BACKUP_KEY_FILE names is not there or not readable by /);
  writeFileSync(keyFile, 'too short\n');
  refusedFor(/cannot: the first line of the file SOULS_BACKUP_KEY_FILE names has fewer than 16 bytes/);
  writeFileSync(keyFile, 'a passphrase of the test\n');
  if (process.getuid() !== 0) {
    chmodSync(keyFile, 0);
    refusedFor(/not readable by /);
    chmodSync(keyFile, 0o600);
  }
  // a check that cannot ask holds nothing up
  const unasked = run(['reads'], { ...asUnit, NO_RUN: '1' });
  assert.equal(unasked.status, 0, unasked.stdout + unasked.stderr);
  assert.match(unasked.stdout, /^warn: release\.reads: 3 of 3 could not be asked /m);
  assert.match(read(note), /could not be asked: Failed to start transient service unit/);
  writeFileSync(`${reads.env.LOG}.asked`, '');
  const readable = run(['reads'], asUnit);
  assert.equal(readable.status, 0, readable.stdout + readable.stderr);
  assert.match(readable.stdout, /^reads: all 3 can read the backup's key, where one is set$/m);
  assert.equal(existsSync(note), false, 'the note of an earlier refusal goes');
  assert.equal(read(`${reads.env.LOG}.asked`), `--quiet --wait --pipe --collect -p RuntimeMaxSec=30 -p User=souls -p ProtectHome=yes -p EnvironmentFile=-${join(etcOf, 'directory.env')} -p EnvironmentFile=-${secrets} /bin/sh -s -- \n`,
    'as the unit runs, and units of the same settings once');
  // A drop-in that gives the unit the file as a credential, named in its start line: that one counts, and what the
  // settings file names, which the unit's user cannot read, does not. `systemctl show` does not print the credential.
  const kept = join(etcOf, 'kept.key');
  writeFileSync(kept, 'another passphrase of the test\n');
  writeFileSync(secrets, `SOULS_BACKUP_URL=s3:https://store.test/backup\nSOULS_BACKUP_KEY_FILE=${join(etcOf, 'not-here')}\n`);
  refusedFor(/not there or not readable/);
  const given = { ...asUnit, CAT: `[Service]\nUser=souls\n\n# a drop-in\n[Service]\nLoadCredential=the-key:${kept}\nExecStart=`,
    UNIT: `${asUnit.UNIT}\nLoadCredential=[unprintable]\nExecStart={ path=/usr/bin/env ; argv[]=/usr/bin/env SOULS_BACKUP_KEY_FILE=\${CREDENTIALS_DIRECTORY}/the-key /bin/program launch a ; ignore_errors=no ; pid=0 }` };
  for (const cmd of [['reads'], ['move', sha]]) assert.match(run(cmd, given).stdout, /^reads: all 3 can read the backup's key, where one is set$/m);
  rmSync(`${reads.env.LOG}.credentials`, { recursive: true });
  writeFileSync(kept, 'too short\n');
  assert.match(run(['reads'], given).stdout, /refused: release\.unreadable: 3 of 3 /);
  rmSync(kept);
  assert.match(run(['reads'], given).stdout, /refused: release\.unreadable: 3 of 3 /);
  assert.match(read(note), /cannot: a credential of its unit cannot be set up/);
  // a key the unit gets another way than this check carries, and a specifier other than its instance: a warning
  for (const CAT of ['SetCredential=the-key:a passphrase in the unit', 'ImportCredential=the-key', `LoadCredential=the-key:%h/kept.key`]) {
    const other = run(['reads'], { ...given, CAT: `[Service]\n${CAT}` });
    assert.equal(other.status, 0, other.stdout + other.stderr);
    assert.match(other.stdout, /^warn: release\.reads: 3 of 3 could not be asked /m);
    assert.match(read(note), /could not be asked: its key is a credential given in a way this check does not carry/);
  }
  // blanks round the sign, and the unit's own instance in the name
  for (const w of [...reads.worlds, 'souls-directory']) writeFileSync(join(etcOf, `${w}.key`), 'another passphrase of the test\n');
  assert.match(run(['reads'], { ...given, CAT: `[Service]\n LoadCredential = the-key:${join(etcOf, '%i.key')}` }).stdout, /^reads: all 3 /m);
  // a unit systemd holds as broken, one that runs and was masked meanwhile, and a settings file its unit requires and
  // that is not there: none starts again; no answer at all is a warning
  writeFileSync(secrets, 'SOULS_BACKUP_URL=\n');
  for (const LOAD of ['bad-setting', 'masked', 'error']) refusedFor(new RegExp(`cannot: systemd does not start it as its unit stands \\(LoadState=${LOAD}\\)`), { LOAD });
  refusedFor(/cannot: a settings file its unit requires is not there/, { UNIT: `${asUnit.UNIT}\nEnvironmentFiles=${join(etcOf, 'gone.env')} (ignore_errors=no)` });
  const mute = run(['reads'], { ...asUnit, MUTE: '1' });
  assert.equal(mute.status, 0, mute.stdout + mute.stderr);
  assert.match(mute.stdout, /^warn: release\.reads: 3 of 3 could not be asked /m);
  assert.match(read(note), /could not be asked: systemctl show gave no answer/);
  rmSync(join(reads.env.RELEASE_DATA, 'releases', sha, 'moved'), { recursive: true });
  mkdirSync(join(reads.env.RELEASE_DATA, 'releases', sha, 'moved'));
  writeFileSync(secrets, `SOULS_BACKUP_URL=s3:https://store.test/backup\nSOULS_BACKUP_KEY_FILE=${keyFile}\n`);
  // a world that does not run holds no release: a release does not start it
  writeFileSync(keyFile, 'too short\n');
  assert.match(run(['reads'], { ...asUnit, STILL: reads.worlds.join(' ') }).stdout, /refused: release\.unreadable: 1 of 1 /);
  writeFileSync(secrets, 'SOULS_BACKUP_URL=\n'); // no bucket: nothing ships, so nothing is read
  const goes = run(['move', sha], asUnit);
  assert.equal(goes.status, 0, goes.stdout + goes.stderr);
  assert.match(goes.stdout, /^reads: all 3 can read[^]*^move: deploy /m);
  const unmoved = () => { rmSync(join(reads.env.RELEASE_DATA, 'releases', sha, 'moved'), { recursive: true }); mkdirSync(join(reads.env.RELEASE_DATA, 'releases', sha, 'moved')); };

  // A world an operator masked and that does not run, though its last exit reads as asleep: nothing starts it, so it holds
  // no release, whatever its settings; it is counted. The same one running is a `no`: the restart would end it for good.
  const [one, two] = reads.worlds, masked = { ...asUnit, MASKED: one, ASLEEP: one };
  for (const cmd of [['reads'], ['reads', sha], ['move', sha]]) {
    unmoved();
    const r = run(cmd, masked);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, /^reads: 1 masked and not running: not asked, for nothing starts them\nreads: all 2 can read/m);
    assert.equal(existsSync(note), false);
  }
  unmoved();
  const running = run(['move', sha], { ...asUnit, MASKED: one });
  assert.equal(running.status, 3, running.stdout + running.stderr);
  assert.match(running.stdout, /refused: release\.unreadable: 1 of 3 could not start again/);
  assert.equal(read(note), `worldd@${one}.service cannot: systemd does not start it as its unit stands (LoadState=masked)\n`);

  // Asked with the release's sha it takes the worlds the move takes: neither one whose row is archived nor one in a loop.
  const loops = join(reads.env.WORLDS_ROOT, 'health', `${two}.log`);
  mkdirSync(dirname(loops), { recursive: true });
  writeFileSync(loops, [90, 60, 30].map((ago) => `${Date.now() - ago * 1000} exit crashed\n`).join(''));
  assert.match(run(['reads', sha], { ...asUnit, ARCHIVED_ROW: one, LOAD: 'error' }).stdout, /refused: release\.unreadable: 1 of 1 /);
  assert.match(read(note), /^souls-directory\.service cannot: /);
  rmSync(loops);

  // The way past a wrong `no` without a new cut: a reason, said in the log with how many it lets through. Blanks are none.
  const reason = `the note is wrong: "$(id)" isn't read, 'said' twice`;
  for (const cmd of [['reads', sha], ['move', sha]]) {
    unmoved();
    assert.equal(run(cmd, { ...asUnit, LOAD: 'error', RELEASE_READS_ANYWAY: ' \n' }).status, 3);
    const r = run(cmd, { ...asUnit, LOAD: 'error', RELEASE_READS_ANYWAY: reason });
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.ok(`\n${r.stdout}`.includes(`\nwarn: release.unreadable: 3 of 3 could not start again (reads-check.txt on the machine names each and why), and the release goes on: ${reason}\n`), r.stdout);
    assert.equal(read(note).trim().split('\n').length, 3, 'the note still names each');
    if (cmd[0] === 'move') assert.match(r.stdout, /^move: deploy /m);
  }

  // The workflow's step runs the release.sh of the commit it releases: one from before the question goes on without it.
  const step = read(join(here, '../../../../.github/workflows/release-v2.yml')).match(/- name: What a start reads\n[^]*?run: \|\n([^]*?)\n {6}#/)[1];
  const tree = join(dirname(reads.env.LOG), 'tree'), copy = join(tree, 'v2/tools/ops/release/release.sh');
  mkdirSync(dirname(copy), { recursive: true });
  // as over ssh, the machine has none of this run's settings but those in the command
  exe(join(tree, 'ssh'), 'shift\nunset RELEASE_READS_ANYWAY\nexec bash -c "$*"');
  for (const [text, status, says, why = ''] of [[read(release), 3, /refused: release\.unreadable/], [read(release).replace(/^reads\(\)/m, 'was()'), 0, /^::warning::what a start reads is not asked/],
    [read(release), 0, new RegExp(`^::warning title=What a start reads::3 of 3 could not start again .*, and the release goes on: ${reason.replace(/[$()]/g, '\\$&')} and more$`, 'm'), `${reason}\n  and more \n`], [read(release), 3, /refused: release\.unreadable/, ' ']]) {
    writeFileSync(copy, text);
    const r = spawnSync('bash', ['-eo', 'pipefail', '-c', step], { cwd: tree, encoding: 'utf8', env: { ...process.env, ...asUnit, LOAD: 'masked', SHA: sha, RELEASE_READS_ANYWAY: why, RELEASE_TARGET: 'machine.test', RELEASE_SSH: join(tree, 'ssh'), GITHUB_STEP_SUMMARY: join(tree, 'summary') } });
    assert.equal(r.status, status, r.stdout + r.stderr);
    assert.match(r.stdout, says);
  }

  // An unhealthy directory: its previous program and unit go back, it is restarted on them, and the release stops
  // before the origin.
  const bad = machine('bad-directory', { BAD_DIRECTORY: '1' });
  const refused = run(['move', sha], bad.env);
  assert.equal(refused.status, 3, refused.stdout + refused.stderr);
  assert.match(refused.stdout, /refused: release\.directory-unhealthy: souls-directory\.service answered 500, not 401, on 1220[0-9a-f]{12}…; back on its previous program it answers 401/);
  assert.equal(read(join(bad.lib, 'directoryd')), '# the previous directoryd\n');
  assert.equal(read(join(bad.units, 'souls-directory.service')), '# the previous unit\n');
  assert.deepEqual(bad.lines().filter((l) => l.startsWith('systemctl')), [
    'systemctl daemon-reload', 'systemctl restart souls-directory.service', 'systemctl daemon-reload', 'systemctl restart souls-directory.service',
  ]);
  assert.equal(existsSync(join(bad.rel, 'moved/directory')), false);

  // An unhealthy origin: the directory stays on the release; the previous origin folder goes back.
  const badOrigin = machine('bad-origin', { BAD_ORIGIN: '1' });
  const refusedOrigin = run(['move', sha], badOrigin.env);
  assert.equal(refusedOrigin.status, 3, refusedOrigin.stdout + refusedOrigin.stderr);
  assert.match(refusedOrigin.stdout, /refused: release\.origin-unhealthy: souls-origin\.service answered 503, not 200, .*answers 200/);
  assert.equal(read(join(badOrigin.lib, 'origin/origin.mjs')), '// the previous origin\n');
  assert.equal(existsSync(join(badOrigin.lib, 'origin/site.mjs')), false);
  assert.equal(read(join(badOrigin.lib, 'directoryd')), read(join(bins, 'directoryd')));
  assert.equal(existsSync(join(badOrigin.rel, 'moved/directory')), true);
  assert.equal(existsSync(join(badOrigin.rel, 'moved/origin')), false);
  // the origin's unit was already the release's: only the directory's change reloaded systemd
  assert.equal(badOrigin.lines().filter((l) => l === 'systemctl daemon-reload').length, 1);

  // M10: where the operator installed the watcher's look (its env file), each release refreshes its copy and unit, and
  // puts them back when it does not answer.
  const wanted = (lines) => lines.filter((l) => /watch/.test(l));
  const m = machine('watch', { WATCH: '1' });
  const watched = run(['move', sha], m.env);
  assert.equal(watched.status, 0, watched.stdout + watched.stderr);
  assert.deepEqual(wanted(m.lines()), ['systemctl restart souls-watch-look.service', 'curl http://127.0.0.1:8091/ops/watch']);
  assert.match(watched.stdout, /souls-watch-look\.service answers 401/);
  assert.equal(read(join(m.lib, 'watch/watch/look.mjs')), read(join(here, '../watch/look.mjs')));
  assert.equal(read(join(m.lib, 'watch/health/read.mjs')), read(join(here, '../health/read.mjs')));
  assert.equal(existsSync(join(m.lib, 'watch/look.mjs')), false, 'the hand-made copy is replaced, not kept beside');
  assert.equal(read(join(m.units, 'souls-watch-look.service')), read(join(here, '../units/souls-watch-look.service')));
  assert.match(read(join(m.units, 'souls-watch-look.service')), /ExecStart=\/usr\/bin\/node \/usr\/local\/lib\/souls\/watch\/watch\/look\.mjs /);
  // the installed copy loads where it is: its imports stay inside $LIB/watch
  const loads = spawnSync(process.execPath, ['--input-type=module', '-e', `const l = await import(${JSON.stringify(join(m.lib, 'watch/watch/look.mjs'))}); console.log(l.PATH)`], { encoding: 'utf8' });
  assert.equal(loads.stdout.trim(), '/ops/watch', loads.stderr);
  // once per release
  const seen = m.lines().length;
  assert.equal(run(['move', sha], m.env).status, 0);
  assert.deepEqual(wanted(m.lines().slice(seen)), []);

  // A look that does not answer: the previous copy and unit go back, and the release stops
  const badWatch = machine('bad-watch', { WATCH: '1', BAD_WATCH: '1' });
  const refusedWatch = run(['move', sha], badWatch.env);
  assert.equal(refusedWatch.status, 3, refusedWatch.stdout + refusedWatch.stderr);
  assert.match(refusedWatch.stdout, /refused: release\.watch-unhealthy: souls-watch-look\.service answered 000, not 401, .*answers 401/);
  assert.equal(read(join(badWatch.lib, 'watch/look.mjs')), '// the previous look\n');
  assert.equal(read(join(badWatch.units, 'souls-watch-look.service')), '# the previous look unit\n');

  // #6198: a connector whose first install does not answer its card is stopped and not enabled, after the mailbox
  // check, and the release goes on: a named warning, never its stop. A retry of the move (the same failure) ends the
  // same way: stopped, never restarted on the copy the first try left, which never passed.
  const mcpLines = (lines) => lines.filter((l) => /mcp/.test(l)).filter((l, i, all) => l !== all[i - 1]);
  const badMcp = machine('bad-mcp', { BAD_MCP: '1' });
  for (const attempt of ['first', 'retry']) {
    const before = existsSync(badMcp.env.LOG) ? badMcp.lines().length : 0;
    const warned = run(['move', sha], badMcp.env);
    assert.equal(warned.status, 0, `${attempt}: ${warned.stdout}${warned.stderr}`);
    assert.match(warned.stdout, /warn: release\.mcp-unhealthy: souls-mcp\.service answered 000, not 200, on 1220[0-9a-f]{12}…, and was never healthy here: stopped/);
    assert.match(warned.stdout, /the rest of the release stands\. Retry: rerun this move/);
    assert.ok(warned.stdout.indexOf('mailbox: ') < warned.stdout.indexOf('warn: '), `${attempt}: the connector moves after the mailbox check`);
    assert.match(warned.stdout, /^moved: /m);
    assert.deepEqual(mcpLines(badMcp.lines().slice(before)), ['systemctl restart souls-mcp.service', 'curl http://127.0.0.1:7360/.well-known/mcp/server.json', 'systemctl stop souls-mcp.service'], attempt);
  }
  assert.equal(existsSync(join(badMcp.rel, 'moved/origin')), true);
  // #6558: with front_door=install, the front door's install asks the connector first: the connector's warning is its
  // reason, nothing is installed, and the release still ends moved
  const noMcp = machine('bad-mcp-front-door', { BAD_MCP: '1', RELEASE_FRONT_DOOR: 'install' });
  const noFront = run(['move', sha], noMcp.env);
  assert.equal(noFront.status, 0, noFront.stdout + noFront.stderr);
  assert.match(noFront.stdout, /warn: release\.front-door: the chat-app connector did not move \(release\.mcp-unhealthy: souls-mcp\.service answered 000, not 200, .*\), and the front door's install asks it first: nothing changed\. Retry: rerun this move once the connector answers\nmoved: /);
  assert.equal(existsSync(join(noMcp.rel, 'moved/front-door')), false);
  assert.equal(existsSync(join(badMcp.rel, 'moved/mcp')), false);
  assert.equal(existsSync(`${badMcp.env.LOG}.mcp-enabled`), false, 'never enabled');

  // A connector that was healthy (enabled) and whose new copy does not answer: its previous copy and unit go back, it is
  // restarted on them and answers, and the release goes on with a warning.
  const prevMcp = machine('prev-mcp', { BAD_MCP: '1', MCP_BEFORE: '1' });
  const reverted = run(['move', sha], prevMcp.env);
  assert.equal(reverted.status, 0, reverted.stdout + reverted.stderr);
  assert.match(reverted.stdout, /warn: release\.mcp-unhealthy: souls-mcp\.service answered 000, not 200, on 1220[0-9a-f]{12}…; back on its previous program it answers 200/);
  assert.equal(read(join(prevMcp.lib, 'mcp/version.env')), 'MCP_VERSION=previous\n');
  assert.equal(read(join(prevMcp.units, 'souls-mcp.service')), '# the previous connector unit\n');
  assert.deepEqual(mcpLines(prevMcp.lines()), ['systemctl restart souls-mcp.service', 'curl http://127.0.0.1:7360/.well-known/mcp/server.json', 'systemctl restart souls-mcp.service', 'curl http://127.0.0.1:7360/.well-known/mcp/server.json']);
});

test('a move gives each world the page\'s body catalogue before its deploy, and the binding the page\'s catalogue folder', () => {
  const root = join(dir, 'bodies'), bins = join(root, 'bins'), page = join(root, 'page'), out = join(root, 'bundle');
  const data = join(root, 'data'), etc = join(root, 'etc'), lib = join(root, 'lib'), worlds = join(data, 'worlds/worlds');
  for (const d of [etc, lib, join(page, 'assets/bodies')]) mkdirSync(d, { recursive: true });
  const h = (c) => c.repeat(64), cat = (...hs) => JSON.stringify({ format: 'souls/bodies/1', bodies: hs.map((hash, i) => ({ preset: `p${i}`, hash, size: 'standard', height: 1000, hover: 0 })) });
  const released = cat(h('a'), h('b'));
  writeFileSync(join(page, 'assets/bodies/bodies.json'), released);
  exe(join(bins, 'worldd'), 'exit 0');
  exe(join(bins, 'gatewayd'), 'exit 0');
  exe(join(bins, 'directoryd'), 'exit 0');
  // deploy restarts the world: the stand-in says whether the world's folder held a catalogue then
  const deployed = join(root, 'deployed');
  exe(join(bins, 'deploy'), `[ "$1" != archived ] || { echo active; exit 0; }\nif [ -f "$WORLDS_ROOT/worlds/$1/bodies.json" ]; then echo "$1 has" >> "${deployed}"; else echo "$1 none" >> "${deployed}"; fi`);
  exe(join(bins, 'gateway-upgrade'), 'exit 0');
  exe(join(bins, 'world-aside'), 'exit 0');
  exe(join(bins, 'assets-check'), 'exit 0');
  for (const b of ['store-copy', 'ops']) exe(join(bins, b), 'exit 0');
  exe(join(bins, 'templates'), 'exit 0');
  const client = join(root, 'client'), pkg = join(root, 'pkg');
  standInClient(client);
  mkdirSync(pkg, { recursive: true });
  // none: no catalogue; fork: none, and a fork's boot pins it; older: one the release's admits; other: one with a body
  // the release's lacks
  const world = (name, meta, bodies) => {
    mkdirSync(join(worlds, name), { recursive: true });
    writeFileSync(join(worlds, name, 'world.json'), meta);
    if (bodies) writeFileSync(join(worlds, name, 'bodies.json'), bodies);
  };
  world('none', '{"format":"souls/world/1"}');
  world('fork', '{"format":"souls/world/1","fork":true}');
  world('older', '{"format":"souls/world/1"}', cat(h('a')));
  world('other', '{"format":"souls/world/1"}', cat(h('c')));
  writeFileSync(join(etc, 'cutover-binding.json'), JSON.stringify({ schema: 'souls/cutover-binding/2', worlds: [
    { oldWorldId: 'eden-1', canonicalSlug: 'eden', routesFile: '/r.json', clientDir: '/c' },
    { oldWorldId: 'lab-1', canonicalSlug: 'lab', routesFile: '/r.json', clientDir: '/c', v2Bodies: '/elsewhere/' }] }, null, 2));
  writeFileSync(join(pkg, 'replica.js'), 'export function initSync() {}\n');   // #6198: mcp.tar carries the daemon's library
  const bundled = run(['bundle', out, sha, '0.135', bins, page, client, pkg]);
  assert.equal(bundled.status, 0, bundled.stdout + bundled.stderr);
  // the directory and origin step has its own test
  const env = { RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds'), RELEASE_LIB: lib, RELEASE_ETC: etc, RELEASE_SERVICES: '' };
  const staged = run(['stage', out], env);
  assert.equal(staged.status, 0, staged.stdout + staged.stderr);
  const moved = run(['move', sha, 'none'], env);
  assert.equal(moved.status, 0, moved.stdout + moved.stderr);
  const read = (...p) => readFileSync(join(...p), 'utf8');
  assert.equal(read(worlds, 'none/bodies.json'), released);
  assert.equal(read(worlds, 'older/bodies.json'), released);
  assert.equal(read(worlds, 'other/bodies.json'), cat(h('c')));
  assert.throws(() => read(worlds, 'fork/bodies.json'));
  assert.deepEqual(read(deployed).trim().split('\n').sort(), ['fork none', 'none has', 'older has', 'other has']);
  assert.match(moved.stdout, /bodies: other keeps its own catalogue \(this release's does not admit every body it does\)/);
  const binding = JSON.parse(read(etc, 'cutover-binding.json'));
  assert.equal(binding.worlds[0].bodiesDir, join(lib, 'web/assets/bodies'));
  assert.equal(binding.worlds[1].bodiesDir, undefined, 'a world that names its catalogue keeps it');
  assert.equal(read(lib, 'web/assets/bodies/bodies.json'), released);
  assert.match(moved.stdout, /bodies: the binding serves .* for 1 world; 1 already named a catalogue/);
  // #6530: the move puts every world's stream on the CDN, site-wide, with no hand step
  assert.equal(binding.streamOriginDefault, 'https://stream.soul.game');
  assert.match(moved.stdout, /stream: every world now reads its stream from https:\/\/stream\.soul\.game/);
  // the release's own appearance step (#6798), run from the staged release; these worlds have no route, so each keeps its binding
  assert.match(moved.stdout, /appearance: eden keeps its binding: ENOENT\nappearance: lab keeps its binding: ENOENT/);
  // again: nothing changes
  assert.match(run(['bodies', 'binding'], env).stdout, /for no other world; 2 already named a catalogue/);
  const pageHash = /"name":"page.tar","hash":"(1220[0-9a-f]{64})"/.exec(read(data, 'releases', sha, 'manifest.json'))[1];
  assert.match(run(['bodies', 'worlds', join(data, 'worlds/builds', pageHash, 'page.tar')], env).stdout, /bodies: none has this release's catalogue/);
});

test('#6530: stream binding sets the site-wide stream CDN on a binding that has none, keeps the owner\'s off and any world\'s own', () => {
  const etc = join(dir, 'stream-etc'), file = join(etc, 'cutover-binding.json'), env = { RELEASE_ETC: etc };
  const read = () => JSON.parse(readFileSync(file, 'utf8')), CDN = 'https://stream.soul.game';
  mkdirSync(etc, { recursive: true });
  assert.match(run(['stream', 'binding'], env).stdout, /stream: no cutover binding at/);
  // the one world's binding, as installed: the setting goes on its top level, where the launcher reads it
  const eden = { oldWorldId: 'eden-1', canonicalSlug: 'eden', routesFile: '/r.json', clientDir: '/c', v2StreamOrigin: CDN };
  writeFileSync(file, JSON.stringify(eden), { mode: 0o640 });
  const set = run(['stream', 'binding'], env);
  assert.equal(set.status, 0, set.stderr);
  assert.match(set.stdout, /stream: every world now reads its stream from https:\/\/stream\.soul\.game, but one switched off by name/);
  assert.deepEqual(read(), { ...eden, streamOriginDefault: CDN });
  assert.equal(statSync(file).mode & 0o777, 0o640, 'the file keeps its mode');
  assert.match(run(['stream', 'binding'], env).stdout, /already reads its stream from https:\/\/stream\.soul\.game/);
  // the owner's off (stream-cdn-switch.mjs --default off writes false) is kept, and so is a world's own false
  const off = { schema: 'souls/cutover-binding/2', worlds: [eden, { ...eden, oldWorldId: 'mars-1', canonicalSlug: 'mars', v2StreamOrigin: false }], streamOriginDefault: false };
  writeFileSync(file, JSON.stringify(off));
  assert.match(run(['stream', 'binding'], env).stdout, /keeps every world on its own origin/);
  assert.deepEqual(read(), off);
  writeFileSync(file, '{ not json');
  const bad = run(['stream', 'binding'], env);
  assert.equal(bad.status, 0, 'an unreadable binding never stops a move');
  assert.match(bad.stdout, /could not be read; it is unchanged/);
  assert.equal(readFileSync(file, 'utf8'), '{ not json');
});

test('mailbox: plan shows, apply makes the key once (0600) and adds only the missing flags, a second apply changes nothing', () => {
  const etc = join(dir, 'mailbox-etc'), key = join(etc, 'mailbox.key'), env = { RELEASE_ETC: etc, RELEASE_ACCOUNT: 'nobody-here' };
  const read = (f) => readFileSync(f, 'utf8');
  mkdirSync(etc, { recursive: true });
  assert.match(run(['mailbox', 'plan'], env).stdout, /no directory here .*nothing to set\nchanged: *\n?$/);
  writeFileSync(join(etc, 'directory.args'), 'DIRECTORYD_ARGS="--listen 127.0.0.9:7310 --store /s"\n');
  writeFileSync(join(etc, 'gateway-a.env'), 'GATEWAYD_ARGS=--listen 127.0.0.1:7500 --view-key /v\n', { mode: 0o640 });
  writeFileSync(join(etc, 'gateway-b.env'), 'GATEWAYD_ARGS=--listen 127.0.0.1:7501 --mailbox 127.0.0.1:1 --view-key /v\n');
  const plan = run(['mailbox', 'plan'], env);
  assert.equal(plan.status, 0, plan.stderr);
  assert.match(plan.stdout, /would make .*mailbox\.key \(a new key, 0600\)/);
  assert.match(plan.stdout, /^changed: key directory a b$/m);
  assert.equal(existsSync(key), false, 'a plan changes nothing');
  assert.doesNotMatch(read(join(etc, 'directory.args')), /mailbox/);
  const applied = run(['mailbox', 'apply'], env);
  assert.equal(applied.status, 0, applied.stderr);
  assert.match(read(key), /^[0-9a-f]{64}$/);
  assert.equal(statSync(key).mode & 0o777, 0o600);
  assert.equal(read(join(etc, 'directory.args')), `DIRECTORYD_ARGS="--listen 127.0.0.9:7310 --store /s --mailbox-key ${key}"\n`, 'inside its quotes');
  assert.equal(read(join(etc, 'gateway-a.env')), `GATEWAYD_ARGS=--listen 127.0.0.1:7500 --view-key /v --mailbox 127.0.0.9:7310 --mailbox-key ${key}\n`, 'the directory\'s own address');
  assert.equal(read(join(etc, 'gateway-b.env')), `GATEWAYD_ARGS=--listen 127.0.0.1:7501 --mailbox 127.0.0.1:1 --view-key /v --mailbox-key ${key}\n`, 'a flag already there is kept');
  assert.equal(statSync(join(etc, 'gateway-a.env')).mode & 0o777, 0o640, 'the file keeps its mode');
  const first = read(key), again = run(['mailbox', 'apply'], env);
  assert.match(again.stdout, /already have it\nchanged: *\n?$/);
  assert.equal(read(key), first, 'the key is never made again');
  // the check, with no gateway to ask, says so and passes
  rmSync(join(etc, 'gateway-a.env')); rmSync(join(etc, 'gateway-b.env'));
  const checked = run(['mailbox', 'check'], env);
  assert.equal(checked.status, 0, checked.stderr);
  assert.match(checked.stdout, /no gateway here to check/);
  // A world stopped on purpose (its worldd unit disabled, 29 Nov) is not asked: the move leaves it stopped, so its
  // gateway cannot answer. Every other gateway still must accept (here none answers on port 1).
  const shim = join(dir, 'mailbox-shim'), viewKey = join(etc, 'view.key');
  exe(join(shim, 'systemctl'), 'case "$1" in is-enabled) case " $DISABLED " in *" ${2%.service} "*) echo disabled; exit 1 ;; esac; echo enabled ;; esac');
  writeFileSync(viewKey, `${'0'.repeat(64)}\n`);
  for (const w of ['a', 'b']) writeFileSync(join(etc, `gateway-${w}.env`), `GATEWAYD_ARGS=--listen 127.0.0.1:1 --view-key ${viewKey}\n`);
  const shimmed = { ...env, PATH: `${shim}:${process.env.PATH}` };
  const oneOff = run(['mailbox', 'check'], { ...shimmed, DISABLED: 'worldd@a' });
  assert.equal(oneOff.status, 1, 'b is enabled and does not answer');
  assert.match(oneOff.stdout, /mailbox: a: not asked, stopped on purpose \(worldd@a is disabled\)/);
  assert.match(oneOff.stdout, /mailbox: b: an owner send was not accepted \(not-reachable\)/);
  assert.doesNotMatch(oneOff.stderr, /RangeError/, 'a socket that fails ends once');
  // #6586: gateways here and none asked is no check: it fails, named
  const bothOff = run(['mailbox', 'check'], { ...shimmed, DISABLED: 'worldd@a worldd@b' });
  assert.equal(bothOff.status, 1, bothOff.stdout + bothOff.stderr);
  assert.match(bothOff.stdout, /mailbox: b: not asked, stopped on purpose/);
  assert.match(bothOff.stdout, /mailbox: no gateway was asked: every world here was set aside$/m);
  // #7498: a world whose archive fence is set is not asked either, and the check says so
  mkdirSync(join(etc, 'placement-data/archived'), { recursive: true });
  writeFileSync(join(etc, 'placement-data/archived/b'), '{}\n');
  const fencedOff = run(['mailbox', 'check'], { ...shimmed, DISABLED: 'worldd@a' });
  assert.equal(fencedOff.status, 1, fencedOff.stdout + fencedOff.stderr);
  assert.match(fencedOff.stdout, /mailbox: b: not asked, its archive fence is set \(archived, or being archived\)/);
  assert.match(fencedOff.stdout, /mailbox: no gateway was asked/);
  rmSync(join(etc, 'placement-data/archived/b'));
  // #6586: a world asleep is not asked, save the move's canary: an all-asleep machine still asks its canary
  exe(join(shim, 'systemctl'), ['case "$1" in is-enabled) echo enabled; exit 0 ;; is-active) exit 3 ;;',
    '  show) w=${5#worldd@}; case " $ASLEEP " in *" ${w%.service} "*) echo 75 ;; *) echo 0 ;; esac ;; esac'].join('\n'));
  const allAsleep = run(['mailbox', 'check'], { ...shimmed, ASLEEP: 'a b' });
  assert.equal(allAsleep.status, 1, allAsleep.stdout + allAsleep.stderr);
  assert.match(allAsleep.stdout, /mailbox: a: not asked, asleep[\s\S]*mailbox: b: not asked, asleep[\s\S]*no gateway was asked/);
  const canaryAsked = run(['mailbox', 'check'], { ...shimmed, ASLEEP: 'a b', RELEASE_CANARY: 'a' });
  assert.match(canaryAsked.stdout, /mailbox: a: an owner send was not accepted \(not-reachable\)/, 'the canary is asked, asleep or not');
  assert.match(canaryAsked.stdout, /mailbox: b: not asked, asleep/);
  assert.doesNotMatch(canaryAsked.stdout, /no gateway was asked/);
});

test('inbox: plan names each gateway file without --inbox-dir and changes nothing; apply adds it once, last; a placed world is left alone and still resumes', () => {
  const root = join(dir, 'inbox-root'), etc = join(root, 'etc/souls'), env = { RELEASE_ETC: etc };
  const read = (f) => readFileSync(f, 'utf8');
  const place = (name) => spawnSync('bash', [join(here, '..', 'place-world.sh'), '--configuration-only', '--instance', name, '--port', '7500', '--resume'], { encoding: 'utf8', env: { ...process.env, PLACE_ROOT: root } });
  const fresh = `${'a'.repeat(32)}-${'1'.repeat(32)}-0`, old = `${'b'.repeat(32)}-${'2'.repeat(32)}-0`;
  assert.match(run(['inbox', 'plan'], env).stdout, /no gateway here\nchanged: *\n?$/);
  for (const w of [fresh, old]) { const p = place(w); assert.equal(p.status, 0, p.stderr); }
  const freshFile = join(etc, `gateway-${fresh}.env`), oldFile = join(etc, `gateway-${old}.env`), placed = read(oldFile), freshText = read(freshFile);
  assert.match(placed, new RegExp(` --inbox-dir /var/lib/souls/worlds/worlds/${old}/inbox\n$`), 'place-world.sh writes it last');
  // a world placed before #6535: the same line without the flag; and a file with no tokens to place it beside
  writeFileSync(oldFile, placed.replace(/ --inbox-dir \S+\n$/, '\n')); chmodSync(oldFile, 0o640);
  writeFileSync(join(etc, 'gateway-odd.env'), 'GATEWAYD_ARGS=--listen 127.0.0.1:7502\n');
  const before = read(oldFile), plan = run(['inbox', 'plan'], env);
  assert.equal(plan.status, 0, plan.stderr);
  assert.match(plan.stdout, new RegExp(`inbox: would add --inbox-dir /var/lib/souls/worlds/worlds/${old}/inbox to \\S+gateway-${old}\\.env`));
  assert.match(plan.stdout, /gateway-odd\.env has no --tokens; left as it is/);
  assert.match(plan.stdout, new RegExp(`^changed: ${old}$`, 'm'), 'only the file without it');
  assert.equal(read(oldFile), before, 'a plan changes nothing');
  const applied = run(['inbox', 'apply'], env);
  assert.equal(applied.status, 0, applied.stderr);
  assert.match(applied.stdout, new RegExp(`^changed: ${old}$`, 'm'));
  assert.equal(read(oldFile), placed, 'apply adds the flag at the end: the line place-world.sh writes');
  assert.equal(statSync(oldFile).mode & 0o777, 0o640, 'the file keeps its mode');
  assert.equal(read(freshFile), freshText, 'a world placed with the flag is left alone');
  assert.equal(read(join(etc, 'gateway-odd.env')), 'GATEWAYD_ARGS=--listen 127.0.0.1:7502\n');
  const again = run(['inbox', 'apply'], env);
  assert.match(again.stdout, /every gateway already has --inbox-dir\nchanged: *\n?$/);
  assert.equal(read(oldFile), placed, 'a second apply changes nothing');
  const resumed = place(old);
  assert.equal(resumed.status, 0, `place-world.sh --resume accepts the file apply changed: ${resumed.stderr}`);
});

test('eden-alias: created, unchanged, a stale one of Eden\'s replaced, one held by another world refused; plan changes nothing', () => {
  const etc = join(dir, 'alias-etc'), map = join(etc, 'placement-data/authority.json'), env = { RELEASE_ETC: etc };
  const inst = (c) => `${c.repeat(32)}-${c.repeat(32)}-0`, creator = `${'0'.repeat(32)}:1`;
  const put = (aliases) => writeFileSync(map, JSON.stringify({ format: 'souls/world-authority/1', worldsRoot: '/w',
    worlds: { eden: { instance: inst('e'), creator }, garden: { instance: inst('9'), creator } }, ...(aliases ? { aliases } : {}) }));
  const aliases = () => JSON.parse(readFileSync(map, 'utf8')).aliases;
  mkdirSync(dirname(map), { recursive: true });
  // no map on this machine: nothing to set
  assert.match(run(['eden-alias', 'plan'], env).stdout, /eden-alias: no world-authority map here .*: nothing to set/);

  // create: a plan says so and writes nothing; apply writes it, keeping the file's mode
  put();
  chmodSync(map, 0o640);
  const bytes = readFileSync(map, 'utf8');
  const plan = run(['eden-alias', 'plan'], env);
  assert.equal(plan.status, 0, plan.stdout + plan.stderr);
  assert.equal(plan.stdout, 'eden-alias: would be created: eden-2026 -> eden\n');
  assert.equal(readFileSync(map, 'utf8'), bytes);
  const created = run(['eden-alias', 'apply'], env);
  assert.equal(created.stdout, 'eden-alias: created: eden-2026 -> eden\n');
  assert.deepEqual(aliases(), { 'eden-2026': 'eden' });
  assert.equal(statSync(map).mode & 0o777, 0o640);
  assert.deepEqual(readdirSync(dirname(map)), ['authority.json']);

  // unchanged: a correct entry is left alone, byte for byte
  const same = readFileSync(map, 'utf8'), kept = run(['eden-alias', 'apply'], env);
  assert.equal(kept.stdout, 'eden-alias: unchanged: eden-2026 -> eden\n');
  assert.equal(readFileSync(map, 'utf8'), same);

  // stale, the same world: Eden named by its instance, or a name the map no longer holds; other aliases are kept
  for (const [was, why] of [[inst('e'), 'eden by another key'], ['eden-old', 'nothing the map holds']]) {
    put({ 'eden-2026': was, 'old-garden': 'garden' });
    const p = run(['eden-alias', 'plan'], env);
    assert.equal(p.stdout, `eden-alias: would be replaced: eden-2026 -> eden (was "${was}": ${why})\n`);
    assert.equal(aliases()['eden-2026'], was);
    const replaced = run(['eden-alias', 'apply'], env);
    assert.equal(replaced.status, 0);
    assert.equal(replaced.stdout, `eden-alias: replaced: eden-2026 -> eden (was "${was}": ${why})\n`);
    assert.deepEqual(aliases(), { 'eden-2026': 'eden', 'old-garden': 'garden' });
  }

  // held by another world (by its name, its instance or its alias), or the alias is a world's own name or instance:
  // refused by name, exit 3, the map unchanged, by plan and apply alike
  for (const [aliasesNow, name, want] of [
    [{ 'eden-2026': 'garden' }, 'eden-2026', /eden-2026 -> garden, the world garden/],
    [{ 'eden-2026': inst('9') }, 'eden-2026', /the world garden/],
    [{ 'eden-2026': 'old-garden', 'old-garden': 'garden' }, 'eden-2026', /the world garden/],
    [undefined, 'garden', /garden is the world garden/],
    [undefined, inst('9'), /is the instance of the world garden/],
  ]) {
    put(aliasesNow);
    const before = readFileSync(map, 'utf8');
    for (const act of ['plan', 'apply']) {
      const held = run(['eden-alias', act], { ...env, RELEASE_EDEN_ALIAS: name });
      assert.equal(held.status, 3, held.stdout + held.stderr);
      assert.match(held.stdout, /^eden-alias: held: /);
      assert.match(held.stdout, want);
      assert.match(held.stdout, /the map is unchanged\n$/);
      assert.equal(readFileSync(map, 'utf8'), before);
    }
  }

  // Eden is the world cutover.env's SLUG names; one the map does not hold is refused, as is a map that is not one
  put();
  writeFileSync(join(etc, 'cutover.env'), 'SLUG=garden\nWORLD=x\n');
  assert.match(run(['eden-alias', 'apply'], env).stdout, /eden-alias: created: eden-2026 -> garden\n/);
  writeFileSync(join(etc, 'cutover.env'), 'SLUG="paradise"\n');
  const noEden = run(['eden-alias', 'apply'], env);
  assert.equal(noEden.status, 3);
  assert.match(noEden.stdout, /eden-alias: no-eden: paradise is not in the map/);
  writeFileSync(map, '{"format":"something else"}');
  assert.match(run(['eden-alias', 'plan'], env).stdout, /eden-alias: invalid: /);
  // the directory's own map, when directory.env names one
  const own = join(etc, 'own-authority.json');
  writeFileSync(own, JSON.stringify({ format: 'souls/world-authority/1', worlds: { paradise: { instance: inst('e'), creator } } }));
  writeFileSync(join(etc, 'directory.env'), `DIRECTORYD_AUTHORITY_MAP=${own}\n`);
  assert.match(run(['eden-alias', 'apply'], env).stdout, /eden-alias: created: eden-2026 -> paradise\n/);
});

test('entries: plan lists each world\'s changes and changes nothing; the move stages a world\'s just before its deploy, which takes them, and a failed deploy leaves none', () => {
  const root = join(dir, 'entries'), bins = join(root, 'bins'), page = join(root, 'page'), out = join(root, 'bundle');
  const data = join(root, 'data'), etc = join(root, 'etc'), lib = join(root, 'lib'), worlds = join(data, 'worlds/worlds');
  for (const d of [etc, lib, page]) mkdirSync(d, { recursive: true });
  writeFileSync(join(page, 'index.html'), '<!doctype html>');
  // Stand-in worldd: `entries plan|stage --dir <w> --kinds <k>` says it changes the humanoid, and stage writes "new"
  // as <w>/entries.next. Stand-in deploy: records what it rehearses on and, unless FAIL_DEPLOY, swaps it in as the
  // real one does between the pin and the restart.
  exe(join(bins, 'worldd'), [
    'case "$1" in schemas) exit 0 ;; entries) ;; *) exit 1 ;; esac',
    '[ -d "$6/body" ] || exit 1',
    '[ -z "$SLOW_ENTRIES" ] || exec sleep 60',
    'echo "ride: a ride line the world prints"',
    'echo "entries: ${4##*/}: change eden:humanoid aaaaaaaaaaaa..bbbbbbbbbbbb (eden.humanoid.json)"',
    'body=new; for k in ${REHASHED:-}; do case "$7" in --keep-hashes) echo "kept: entries.pin-changed: ${4##*/}: $k: x";; *) body=rehashed; echo "entries: ${4##*/}: change $k aaaaaaaaaaaa..bbbbbbbbbbbb ($k.json); its kind gets another hash";; esac; done',
    'if [ "$2" = stage ]; then mkdir -p "$4/entries.next"; echo $body > "$4/entries.next/eden.humanoid.json"; echo "entries: ${4##*/}: 1 staged, 0 unchanged"; fi',
  ].join('\n'));
  exe(join(bins, 'gatewayd'), 'exit 0');
  exe(join(bins, 'directoryd'), 'exit 0');
  const deployed = join(root, 'deployed');
  exe(join(bins, 'deploy'), [
    '[ "$1" != archived ] || { echo active; exit 0; }',
    'f="$WORLDS_ROOT/worlds/$1"',
    `if [ -d "$f/entries.next" ]; then echo "$1 rehearsed $(cat "$f/entries.next/eden.humanoid.json")" >> "${deployed}"; else echo "$1 rehearsed own" >> "${deployed}"; fi`,
    '[ -z "$FAIL_DEPLOY" ] || exit 1',
    'case " ${FAIL_ON:-} " in *" =$(cat "$f/entries.next/eden.humanoid.json" 2>/dev/null) "*) echo "NotDeployed { why: \\"rehearsal.no-start: x\\" }"; exit 1 ;; esac',
    '[ -z "$KILL_DEPLOY" ] || { echo note > "$f/entries.swapping"; exit 137; }',
    'if [ -d "$f/entries.next" ]; then mv "$f/entries" "$f/entries.before"; mv "$f/entries.next" "$f/entries"; fi',
  ].join('\n'));
  exe(join(bins, 'gateway-upgrade'), 'exit 0');
  exe(join(bins, 'world-aside'), 'exit 0');
  exe(join(bins, 'assets-check'), 'exit 0');
  for (const b of ['store-copy', 'ops']) exe(join(bins, b), 'exit 0');
  exe(join(bins, 'templates'), 'exit 0');
  const client = join(root, 'client'), pkg = join(root, 'pkg');
  standInClient(client);
  mkdirSync(pkg, { recursive: true });
  for (const w of ['none', 'up']) {
    mkdirSync(join(worlds, w), { recursive: true });
    writeFileSync(join(worlds, w, 'world.json'), '{"format":"souls/world/1"}');
  }
  mkdirSync(join(worlds, 'up/entries'));
  writeFileSync(join(worlds, 'up/entries/eden.humanoid.json'), 'old\n');
  // a stale staging in a world with no entries is never taken
  mkdirSync(join(worlds, 'none/entries.next'));
  writeFileSync(join(pkg, 'replica.js'), 'export function initSync() {}\n');   // #6198: mcp.tar carries the daemon's library
  const bundled = run(['bundle', out, sha, '0.136.1', bins, page, client, pkg]);
  assert.equal(bundled.status, 0, bundled.stdout + bundled.stderr);
  const env = { RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds'), RELEASE_LIB: lib, RELEASE_ETC: etc, RELEASE_SERVICES: '' };
  const staged = run(['stage', out], env);
  assert.equal(staged.status, 0, staged.stdout + staged.stderr);
  const read = (...p) => readFileSync(join(...p), 'utf8');

  const plan = run(['entries', 'plan', sha], env);
  assert.equal(plan.status, 0, plan.stdout + plan.stderr);
  assert.match(plan.stdout, /^entries: none: kept: no entries$/m);
  assert.match(plan.stdout, /^entries: up: change eden:humanoid aaaaaaaaaaaa\.\.bbbbbbbbbbbb/m);
  assert.doesNotMatch(plan.stdout, /ride:/, 'the build\'s own lines are left out');
  assert.equal(read(worlds, 'up/entries/eden.humanoid.json'), 'old\n', 'a plan changes nothing');
  assert.equal(existsSync(join(worlds, 'up/entries.next')), false, 'a plan stages nothing');

  // One that does not come back is stopped, says so, and stops nothing else.
  if (spawnSync('timeout', ['--version']).status === 0) {
    const slow = run(['entries', 'stage', sha], { ...env, SLOW_ENTRIES: '1', ENTRIES_WITHIN_S: '1' });
    assert.equal(slow.status, 0, slow.stdout + slow.stderr);
    assert.match(slow.stdout, /^entries: up: not upgraded: worldd entries stage stopped \(exit 124; it has 1 s\)$/m);
    assert.equal(existsSync(join(worlds, 'up/entries.next')), false, 'nothing staged');
  }

  // A failed deploy leaves the world's own entries and nothing staged.
  const failed = run(['move', sha, 'up'], { ...env, FAIL_DEPLOY: '1' });
  assert.equal(failed.status, 3, failed.stdout + failed.stderr);
  assert.match(failed.stdout, /entries: up: 1 staged, 0 unchanged\nmove: deploy up \(the canary\)/);
  assert.equal(read(worlds, 'up/entries/eden.humanoid.json'), 'old\n');
  assert.equal(existsSync(join(worlds, 'up/entries.next')), false);
  assert.deepEqual(read(deployed).trim().split('\n'), ['up rehearsed new'], 'the deploy rehearsed the release\'s entries');

  // One killed as it swaps them (#9483): entries.next may be the world's own by then, and stays for the next look.
  const killed = run(['move', sha, 'up'], { ...env, KILL_DEPLOY: '1' });
  assert.equal(killed.status, 3, killed.stdout + killed.stderr);
  assert.equal(existsSync(join(worlds, 'up/entries.next')), true, 'left as the kill left it');
  rmSync(join(worlds, 'up/entries.swapping'));

  rmSync(deployed);
  const moved = run(['move', sha, 'up'], env);
  assert.equal(moved.status, 0, moved.stdout + moved.stderr);
  assert.deepEqual(read(deployed).trim().split('\n'), ['up rehearsed new', 'none rehearsed own']);
  assert.equal(read(worlds, 'up/entries/eden.humanoid.json'), 'new\n', 'the deploy took them');
  assert.equal(read(worlds, 'up/entries.before/eden.humanoid.json'), 'old\n', 'the world\'s own kept beside them');

  // #12025: where the rehearsal fails on entries whose kinds get another hash, it is made once more on the world's own of
  // these, and once only; where no such entry went, it is not.
  for (const w of ['up', 'none']) rmSync(join(data, 'releases', sha, 'moved', w));
  const twice = { ...env, REHASHED: 'eden:piano eden:lectern', FAIL_ON: '=rehashed =new' };
  for (const [more, tries] of [[twice, ['up rehearsed rehashed', 'up rehearsed new']], [{ ...env, FAIL_ON: '=new' }, ['up rehearsed new']]]) {
    rmSync(deployed);
    const no = run(['move', sha, 'up'], more);
    assert.equal(no.status, 3, no.stdout + no.stderr);
    assert.match(no.stdout, /refused: release\.deploy-failed: up /);
    assert.deepEqual(read(deployed).trim().split('\n'), tries);
    assert.equal(existsSync(join(worlds, 'up/entries.next')), false);
  }
  rmSync(deployed);
  const again = run(['move', sha, 'up'], { ...twice, FAIL_ON: '=rehashed' });
  assert.equal(again.status, 0, again.stdout + again.stderr);
  assert.match(again.stdout, /^move: up: its rehearsal failed; once more on its own entries of eden:piano eden:lectern, whose kinds the release's give another hash$/m);
  assert.match(again.stdout, /^kept: entries\.pin-changed: up: eden:piano: /m);
  assert.deepEqual(read(deployed).trim().split('\n'), ['up rehearsed rehashed', 'up rehearsed new', 'none rehearsed own']);
  assert.equal(read(worlds, 'up/entries/eden.humanoid.json'), 'new\n', 'it moved, on the release\'s other entries');
});

test('rollback refuses a build from before #4954 for a world on a store generation, and takes back every other world', () => {
  const m = join(dir, 'rollback'), data = join(m, 'data'), root = join(data, 'worlds'), log = join(m, 'log');
  const [from, to, toOld] = ['f', '7', '0'].map((c) => `1220${c.repeat(64)}`);
  const [fresh, kept] = ['c', 'd'].map((c) => `${c.repeat(32)}-${c.repeat(32)}-0`);
  // The release that brought <from>, its deploy a stand-in that logs; <to> reads store generations, <toOld> does not.
  exe(join(data, 'releases', sha, 'bin/deploy'), `echo "deploy $*" >> ${log}`);
  writeFileSync(join(data, 'releases', sha, 'manifest.json'),
    `{"commit":"${sha}","version":"0.135.1","files":[]}\n{"name":"worldd","hash":"${from}","path":"bin/worldd"}\n`);
  exe(join(root, 'builds', to, 'worldd'), '# generation-bad: ');
  exe(join(root, 'builds', toOld, 'worldd'), '# a build from before #4954');
  for (const w of [fresh, kept]) mkdirSync(join(root, 'worlds', w), { recursive: true });
  writeFileSync(join(root, 'worlds', fresh, 'generation'), '20261125T010000Z\n');
  const env = { RELEASE_DATA: data, WORLDS_ROOT: root, RELEASE_ETC: join(m, 'etc') };

  const old = run(['rollback', toOld, from, fresh, kept], env);
  assert.equal(old.status, 3, old.stdout + old.stderr);
  assert.match(old.stdout, new RegExp(`refused: rollback\\.generation: ${fresh} is on store generation g/20261125T010000Z/, which 1220000000000000… cannot read`));
  assert.deepEqual(readFileSync(log, 'utf8').trim().split('\n'), [`deploy rollback ${kept} ${toOld} --from ${from} --leave-asleep --entries-within-s 300`], 'only the world on no generation');
  rmSync(log);
  const ok = run(['rollback', to, from, fresh], env);
  assert.equal(ok.status, 0, ok.stdout + ok.stderr);
  assert.deepEqual(readFileSync(log, 'utf8').trim().split('\n'), [`deploy rollback ${fresh} ${to} --from ${from} --leave-asleep --entries-within-s 300`]);
});

test('rollback of a whole site: a world the older build cannot read stays, one it cannot start is named apart, the others go back (#10197)', () => {
  const m = join(dir, 'rollback-site'), data = join(m, 'data'), root = join(data, 'worlds'), log = join(m, 'log');
  const [from, to] = ['f', '7'].map((c) => `1220${c.repeat(64)}`);
  const [first, made, last, dead, lost] = ['a', 'b', 'c', 'd', 'e'].map((c) => `${c.repeat(32)}-${c.repeat(32)}-0`);
  // The stand-in keeps each world's pin and ends as `deploy rollback` does: a world made since is refused before its pin
  // (its header says its ground is in blocks); the pin of one whose old build does not start has moved by then; and one
  // whose pin cannot be read.
  exe(join(data, 'releases', sha, 'bin/deploy'), [
    `if [ "$1" = pinned ]; then [ "$2" != ${lost} ] || exit 2; cat ${m}/pin-$2; exit; fi`,
    `echo "$2" >> ${log}`,
    `[ "$2" != ${made} ] || { echo 'refused: rollback.kept-unread: the new build keeps the world in ["checkpoint 2"]'; exit 1; }`,
    `[ "$2" != ${lost} ] || { echo 'refused: store: no answer'; exit 1; }`,
    `echo "$3" > ${m}/pin-$2`,
    `[ "$2" != ${dead} ] || { echo 'refused: canary.not-serving: it does not start'; exit 1; }`].join('\n'));
  writeFileSync(join(data, 'releases', sha, 'manifest.json'),
    `{"commit":"${sha}","version":"0.198.1","files":[]}\n{"name":"worldd","hash":"${from}","path":"bin/worldd"}\n`);
  for (const b of [from, to]) exe(join(root, 'builds', b, 'worldd'), '# generation-bad: ');
  const back = (...worlds) => {
    rmSync(log, { force: true });
    for (const w of worlds) {
      mkdirSync(join(root, 'worlds', w), { recursive: true });
      writeFileSync(join(m, `pin-${w}`), `${from}\n`);
      exe(join(data, 'releases', sha, 'moved', w), '');
    }
    const got = run(['rollback', to, from, ...worlds], { RELEASE_DATA: data, WORLDS_ROOT: root, RELEASE_ETC: join(m, 'etc') });
    assert.deepEqual(readFileSync(log, 'utf8').trim().split('\n'), worlds, 'each in turn, those after a refused one too');
    const says = got.stdout.trim().split('\n'), moved = worlds.filter((w) => existsSync(join(data, 'releases', sha, 'moved', w)));
    return { status: got.status, moved, says, named: says.filter((l) => /^refused: rollback\.(stayed|not-serving|pin-unknown): /.test(l)) };
  };
  const stays = `refused: rollback.stayed: ${made} did not go back and stays on ${from.slice(0, 16)}… (why is above, at each)`;
  const one = back(first, made, last);
  assert.equal(one.status, 3);
  assert.deepEqual([one.says.at(-1), one.named, one.moved], [stays, [stays], [made]]);
  assert.ok(existsSync(join(root, 'builds', from, 'worldd')), 'the build it still runs on is there');
  // A world whose old build does not start has gone back by its pin and stands still: it is never said to have stayed.
  const all = back(first, made, dead, lost, last);
  assert.equal(all.status, 3);
  assert.equal(all.named.length, 3, all.says.join('\n'));
  assert.equal(all.named[0], stays);
  assert.match(all.named[1], new RegExp(`^refused: rollback\\.not-serving: ${dead} is pinned to ${to.slice(0, 16)}… .*may stand still.*deploy <world> ${from} takes it forward again$`));
  assert.match(all.named[2], new RegExp(`^refused: rollback\\.pin-unknown: ${lost} `));
  assert.deepEqual(all.says.slice(-3), all.named, 'the last lines');
  assert.deepEqual(all.moved, [made, lost], 'a world back on the old build is no longer one this release moved');
  const whole = back(first, last);
  assert.deepEqual([whole.status, whole.named, whole.moved], [0, [], []]);
});

test('rollback check says which build each world is pinned to and changes nothing', () => {
  const m = join(dir, 'rollback-check'), data = join(m, 'data'), root = join(data, 'worlds'), log = join(m, 'log');
  const [from, to, other] = ['f', '7', '5'].map((c) => `1220${c.repeat(64)}`);
  const [on, off, lost] = ['a', 'b', 'c'].map((c) => `${c.repeat(32)}-${c.repeat(32)}-0`);
  // The stand-in logs every call, so one that isn't `pinned` would show.
  exe(join(data, 'releases', sha, 'bin/deploy'), [`echo "$*" >> ${log}`, `cat ${m}/pin-$2`].join('\n'));
  writeFileSync(join(data, 'releases', sha, 'manifest.json'), `{"commit":"${sha}"}\n{"name":"worldd","hash":"${from}","path":"bin/worldd"}\n`);
  exe(join(root, 'builds', to, 'worldd'), '# generation-bad: ');
  for (const w of [on, off, lost]) exe(join(data, 'releases', sha, 'moved', w), '');
  writeFileSync(join(m, `pin-${on}`), `${from}\n`);
  writeFileSync(join(m, `pin-${off}`), `${other}\n`);
  const env = { RELEASE_DATA: data, WORLDS_ROOT: root, RELEASE_ETC: join(m, 'etc') };
  const good = run(['rollback', 'check', to, from, on], env);
  assert.equal(good.status, 0, good.stdout + good.stderr);
  assert.match(good.stdout, new RegExp(`${on} is pinned to ${from.slice(0, 16)}…\nrollback check: nothing was changed\n$`));
  const bad = run(['rollback', 'check', to, from, on, off, lost], env);
  assert.equal(bad.status, 3);
  assert.match(bad.stdout, new RegExp(`rollback\\.wrong-from: ${off} is pinned to ${other}, not`));
  assert.match(bad.stdout, new RegExp(`rollback\\.wrong-from: ${lost} is pinned to a build that could not be read, not`));
  assert.match(bad.stdout, new RegExp(`refused: rollback\\.would-stay: ${off} ${lost} would not go back .*\n$`));
  assert.match(run(['rollback', 'check', other, from, on], env).stdout, /rollback\.to-missing/);
  assert.deepEqual(readFileSync(log, 'utf8').trim().split('\n'), [on, on, off, lost].map((w) => `pinned ${w}`));
  for (const w of [on, off, lost]) assert.ok(existsSync(join(data, 'releases', sha, 'moved', w)));
  assert.ok(!existsSync(join(root, 'release.lock')), 'a look holds no lock');
});

test('the engine\'s release and rollback name one machine, are a dry run unless told otherwise, and name a value that is missing', () => {
  for (const [f, jobs] of [['release-v2.yml', 1], ['rollback-v2.yml', 2]]) {
    const yml = readFileSync(join(here, '../../../../.github/workflows', f), 'utf8');
    const by = yml.slice(yml.indexOf('  workflow_dispatch:'), yml.indexOf('\npermissions:'));
    const input = (name) => new RegExp(`\\n {6}${name}:\\n((?: {8}.*\\n)+)`).exec(`${by}\n`)[1];
    assert.match(input('target'), /options: \[production\]\n {8}default: production\n/, f);
    assert.match(input('dry_run'), /type: boolean\n {8}default: true\n/, f);
    // Each job's own check, run as the runner runs it, up to where it hides the values.
    const checks = [...yml.matchAll(/\n( {10}missing=\n[^]*?)\n {10}echo "::add-mask::/g)].map((c) => c[1]);
    assert.equal(checks.length, jobs, f);
    for (const c of checks) {
      const say = (env) => spawnSync('bash', ['-e', '-c', c], { encoding: 'utf8', env: { PATH: process.env.PATH, ...env } });
      const all = { SIM_DEPLOY_HOST: 'h', SIM_DEPLOY_USER: 'u', HAS_KEY: 'true', HAS_KNOWN_HOSTS: 'true' };
      assert.deepEqual([say(all).status, say(all).stdout], [0, ''], f);
      const keyless = say({ ...all, HAS_KEY: 'false' });
      assert.equal(keyless.status, 1);
      assert.match(keyless.stdout, /^::error::This job did nothing: the environment production has no value for DEPLOY_SSH_KEY\. Set it/);
      assert.match(say({}).stdout, /no value for SIM_DEPLOY_HOST SIM_DEPLOY_USER DEPLOY_SSH_KEY SIM_DEPLOY_KNOWN_HOSTS\./);
    }
  }
  // Its last line is the real one's command, without a world's name; one that could not run says so instead.
  const m = join(dir, 'rollback-step'), w = `${'a'.repeat(32)}-${'b'.repeat(32)}-0`;
  const step = readFileSync(join(here, '../../../../.github/workflows/rollback-v2.yml'), 'utf8')
    .match(/- name: deploy rollback, world by world\n[^]*?run: \|\n([^]*?)\n {6}- name/)[1];
  const does = (dry, says, code) => {
    exe(join(m, 'v2/tools/ops/release/release.sh'), `echo "$*" > ${m}/args\n${says}\nexit ${code}`);
    const got = spawnSync('bash', ['-e', '-c', step], { cwd: m, encoding: 'utf8',
      env: { PATH: process.env.PATH, RUNNER_TEMP: m, GITHUB_STEP_SUMMARY: join(m, 'summary'), TO: 'T', FROM: 'F', WORLDS: w, DRY_RUN: dry } });
    return { code: got.status, args: readFileSync(join(m, 'args'), 'utf8').trim(), last: got.stdout.trim().split('\n').at(-1) };
  };
  const real = 'Nothing was changed. The real switch back: gh workflow run rollback-v2.yml --ref main -f target=production -f to=T -f from=F -f worlds="<the same worlds>" -f dry_run=false';
  assert.deepEqual(does('true', 'echo fine', 0), { code: 0, args: `remote rollback check T F ${w}`, last: real });
  assert.deepEqual(does('true', "echo 'refused: rollback.would-stay: [world]'", 3), { code: 3, args: `remote rollback check T F ${w}`, last: real });
  assert.match(does('true', "echo 'refused: rollback.to-missing: T'", 3).last, /^Nothing was changed\. A real switch back would stop here too/);
  assert.equal(does('', 'echo fine', 0).args, `remote rollback check T F ${w}`, 'only the word false is a real one');
  assert.deepEqual(does('false', 'echo gone', 0), { code: 0, args: `remote rollback T F ${w}`, last: 'gone' });
  // A rollback's dry run only looks: both of its jobs change something under dry_run=false alone.
  const back = readFileSync(join(here, '../../../../.github/workflows/rollback-v2.yml'), 'utf8');
  assert.match(back, /look=check\n {10}\[ "\$DRY_RUN" != false \] \|\| look=\n[^]*?remote rollback \$look "\$TO"/);
  assert.match(back, /reseed-undo "\$RESEED" check [^\n]*\n {10}\[ "\$DRY_RUN" = false \] \|\| \{[^\n]*exit 0; \}\n[^\n]*reseed-undo "\$RESEED" run /);
});

test('move: a world whose rehearsal fails keeps its build and the other worlds move; the canary\'s, or any later failure, stops the move', async () => {
  const m = join(dir, 'kept'), data = join(m, 'data'), root = join(data, 'worlds'), rel = join(data, 'releases', sha);
  const log = join(m, 'log');
  const hash = (c) => `1220${c.repeat(64)}`;
  mkdirSync(join(rel, 'moved'), { recursive: true });
  writeFileSync(join(rel, 'manifest.json'), `{"commit":"${sha}","version":"0.143.1","files":[]}\n`
    + ['worldd', 'gatewayd', 'page.tar', 'client.tar'].map((n, i) => `{"name":"${n}","hash":"${hash(String(i + 1))}","bytes":1}\n`).join(''));
  // Stand-in deploy: as `deploy` ends (its last line), by the world's FAIL_<world> setting: a failed rehearsal, a
  // rollback after a canary fault, or kept.
  exe(join(rel, 'bin/deploy'), [
    '[ "$1" != archived ] || { echo active; exit 0; }',
    `echo "$1" >> ${log}`,
    'case $(eval echo "\\${FAIL_$1:-}") in',
    '  rehearsal) echo "  120466 ms  rehearsal failed: rehearsal.no-start: x"; echo "NotDeployed { why: \\"rehearsal.no-start: the build did not serve the scratch copy\\" }"; exit 1 ;;',
    '  uncounted) echo "NotDeployed { why: \\"deploy.records-uncounted: log-corrupt: x\\" }"; exit 1 ;;',
    '  pin) echo "NotDeployed { why: \\"deploy.pin-moved: x\\" }"; exit 1 ;;',
    '  canary) echo "RolledBack { fault: \\"canary.unanswered\\" }"; exit 1 ;;',
    'esac',
    'echo Kept',
  ].join('\n'));
  for (const w of ['a', 'b', 'c']) mkdirSync(join(root, 'worlds', w), { recursive: true });
  const env = { RELEASE_DATA: data, WORLDS_ROOT: root, RELEASE_ETC: join(m, 'etc'), RELEASE_LIB: join(m, 'lib') };
  const deployed = () => { const l = readFileSync(log, 'utf8').trim().split('\n'); rmSync(log); return l; };
  const moved = (w) => existsSync(join(rel, 'moved', w));

  // The canary's failed rehearsal stops the move: no other world is deployed.
  const canary = run(['move', sha, 'a'], { ...env, FAIL_a: 'rehearsal' });
  assert.equal(canary.status, 3, canary.stdout + canary.stderr);
  assert.match(canary.stdout, /refused: release\.deploy-failed: a \(worlds after it keep their build/);
  assert.deepEqual(deployed(), ['a']);

  // #9562: a release that carries ops ships every world's support before the first world moves; a ship that fails is
  // said and stops nothing. One that carries none (above) makes no call.
  mkdirSync(join(m, 'etc'), { recursive: true });
  writeFileSync(join(m, 'etc/secrets.env'), 'DIRECTORY_STORE_URL=s3:https://store.test/worlds\n');
  exe(join(rel, 'bin/ops'), `echo "ops $*" >> ${log}; echo "$DIRECTORY_STORE_URL"; exit \${SHIP:-0}`);
  for (const [ship, says] of [['0', /^support: shipped for every world that had none in the bucket$/m], ['5', /^warn: release\.support-ship: ops support-ship exited 5: placement asks the bucket/m]]) {
    const shipped = run(['move', sha, 'a'], { ...env, FAIL_a: 'rehearsal', SHIP: ship });
    assert.match(shipped.stdout, says);
    assert.ok(!(shipped.stdout + shipped.stderr).includes('store.test'), 'no store address in a public log');
    assert.deepEqual(deployed(), ['ops support-ship --in-release', 'a']);
  }
  rmSync(join(rel, 'bin/ops'));

  // b's rehearsal fails: it keeps its build and is named, c moves, and nothing after the worlds moves.
  const kept = run(['move', sha, 'a'], { ...env, FAIL_b: 'rehearsal' });
  assert.equal(kept.status, 3, kept.stdout + kept.stderr);
  assert.match(kept.stdout, /move: b keeps its build: its rehearsal failed; the other worlds move/);
  assert.match(kept.stdout, /refused: release\.deploy-failed: b kept their build \(refused before their pin, each named above\); every other world moved$/m);
  assert.deepEqual(deployed(), ['a', 'b', 'c']);
  assert.deepEqual(['a', 'b', 'c', 'gateway'].map(moved), [true, false, true, false]);

  // #9726: so does one whose log's records cannot be counted, also refused before its pin; another `deploy.` refusal
  // stops the move.
  rmSync(join(rel, 'moved', 'c'));
  const uncounted = run(['move', sha, 'a'], { ...env, FAIL_b: 'uncounted' });
  assert.equal(uncounted.status, 3, uncounted.stdout + uncounted.stderr);
  assert.match(uncounted.stdout, /move: b keeps its build: its log's records could not be counted; the other worlds move/);
  assert.match(uncounted.stdout, /refused: release\.deploy-failed: b kept their build/);
  assert.deepEqual(deployed(), ['b', 'c']);
  const other = run(['move', sha, 'a'], { ...env, FAIL_b: 'pin' });
  assert.match(other.stdout, /refused: release\.deploy-failed: b \(worlds after it keep their build/);
  assert.deepEqual(deployed(), ['b']);

  // A fault after b's pin (rolled back) stops the move as before; a rerun deploys only b.
  const fault = run(['move', sha, 'a'], { ...env, FAIL_b: 'canary' });
  assert.equal(fault.status, 3, fault.stdout + fault.stderr);
  assert.match(fault.stdout, /refused: release\.deploy-failed: b \(worlds after it keep their build/);
  assert.deepEqual(deployed(), ['b']);

  // #7527: with the serving probe on, b served before the move and fails after it: the release still stops there;
  // d, new here and not serving before the move, is left as it is and never deployed (c, already moved by this
  // release, is not asked again).
  mkdirSync(join(root, 'worlds', 'd'), { recursive: true });
  const live = await serve(join(data, 'run'), ['b']);
  try {
    const served = run(['move', sha, 'b'], { ...env, FAIL_b: 'canary', RELEASE_PROBE_SERVING: '1', RELEASE_SERVING_S: '1' });
    assert.equal(served.status, 3, served.stdout + served.stderr);
    assert.match(served.stdout, /move: d left as it is: not serving before the move/);
    assert.doesNotMatch(served.stdout, /move: c left/);
    assert.match(served.stdout, /refused: release\.deploy-failed: b \(worlds after it keep their build/);
    assert.deepEqual(deployed(), ['b']);
  } finally { live.kill(); }
});

test('placement: New world on the release\'s build, the templates republished and dry-run forked first, nothing changed by a check or a failure', () => {
  const m = join(dir, 'placement'), bins = join(m, 'bins'), page = join(m, 'page'), client = join(m, 'client'), pkg = join(m, 'pkg');
  const out = join(m, 'bundle'), data = join(m, 'data'), etc = join(m, 'etc'), lib = join(m, 'lib'), shim = join(m, 'shim');
  const tpl = join(lib, 'templates'), log = join(m, 'systemctl.log'), units = join(m, 'units');
  for (const d of [page, pkg, etc, units]) mkdirSync(d, { recursive: true });
  writeFileSync(join(units, 'souls-host.service'), '# the host agent unit an older install laid\n');
  standInClient(client);
  writeFileSync(join(page, 'index.html'), '<!doctype html>');
  // The release's worldd: its seed pins `new` in the support's boot (entry.json from --at, truncated as worldd does), and
  // its fork accepts only a template sealed with those pins (FAIL_FORK plants a refusal for a template by name).
  exe(join(bins, 'worldd'), `# the release's worldd
cmd=$1; shift; at=0,0; e=; b=
while [ $# -gt 0 ]; do case $1 in --facts) f=$2 ;; --entries) e=$2 ;; --dir) d=$2 ;; --at) at=$2 ;; --bodies) b=$2 ;; --template) t=$2 ;; --to) to=$2 ;; esac; shift; done
case $cmd in
  schemas) exit 0 ;;
  seed) mkdir -p "$d/entries"; cp "$f" "$d/facts.json"; [ -z "$e" ] || cp -R "$e"/. "$d/entries/"; [ -z "$b" ] || cp "$b" "$d/bodies.json"
    node -e 'const [x, z] = process.argv[1].split(",").map(Number); process.stdout.write("[" + Math.trunc(x * 1000) + ", " + Math.trunc(z * 1000) + "]")' "$at" > "$d/entry.json"
    echo "pins new" > "$d/boot"; echo "seeded" ;;
  fork) case " $FAIL_FORK " in *" \${t##*/} "*) echo "worldd: fork: template-pins-mismatch: planted" >&2; exit 1 ;; esac
    grep -q "pins new" "$t/template" || { echo "worldd: fork: template-pins-mismatch: public boot pins differ from the sealed template" >&2; exit 1; }
    mkdir -p "$to"; echo "fork: lineage $(cat "$t/lineage") at sequence 7, 0 bodies removed" ;;
esac`);
  // publish-template (#5047): <out>/<name> with the support's files, sealed with its boot's pins, under a fresh lineage.
  exe(join(bins, 'templates'), `facts=$1 o=$2; shift 2
while [ $# -gt 0 ]; do case $1 in --name) n=$2 ;; --support) s=$2 ;; esac; shift; done
mkdir -p "$o/$n/ckpt" "$o/$n.source"; cp -R "$s/entries" "$s/facts.json" "$s/boot" "$s/entry.json" "$o/$n/"
for f in moves.json bodies.json; do [ ! -f "$s/$f" ] || cp "$s/$f" "$o/$n/"; done
echo "$$" > "$o/$n/lineage"; echo "$(cat "$s/boot") lineage $$" > "$o/$n/template"`);
  for (const b of ['gatewayd', 'directoryd', 'deploy', 'gateway-upgrade', 'world-aside', 'assets-check', 'store-copy', 'ops']) exe(join(bins, b), 'exit 0');
  writeFileSync(join(pkg, 'replica.js'), 'export function initSync() {}\n');   // #6198: mcp.tar carries the daemon's library
  const bundled = run(['bundle', out, sha, '0.143.0', bins, page, client, pkg]);
  assert.equal(bundled.status, 0, bundled.stdout + bundled.stderr);
  // #9562: Eden's facts too, exported from the repository, every def's settings in them (without, the page draws each wood
  // with trees the world does not have). A release without them comes first here, and one with small ones after it.
  assert.deepEqual(readdirSync(join(out, 'templates')).sort(), ['eden-2026', 'empty', 'mars-camp', 'pond-village']);
  const eden = JSON.parse(readFileSync(join(out, 'templates/eden-2026/facts.json'), 'utf8'));
  const woods = eden.things.filter((x) => x.entry === 'eden:woodland');
  assert.ok(woods.length > 100 && woods.every((x) => JSON.parse(x.params).density > 0), `${woods.length} woods, each with its settings`);
  assert.ok(eden.things.filter((x) => x.params !== undefined).length > 4000);
  // #11825: the Mars camp's too, its map read with it: what lies on its tables names what it is, or no Soul can take it.
  const camp = JSON.parse(readFileSync(join(out, 'templates/mars-camp/facts.json'), 'utf8'));
  const named = (entry) => camp.things.filter((x) => x.entry === entry).length;
  assert.deepEqual(['eden:spoon', 'mars:paperback', 'mars:sketch_pad', 'mars:drawing_pencil'].map(named), [5, 1, 1, 1]);
  for (const t of ['eden-2026', 'mars-camp']) rmSync(join(out, 'templates', t), { recursive: true });
  const env = { RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds'), RELEASE_ETC: etc, RELEASE_LIB: lib, RELEASE_SERVICES: 'directory',
    RELEASE_HEALTH_S: '1', RELEASE_DIRECTORY_URL: 'http://directory.test', RELEASE_UNITS: units, PATH: `${shim}:${process.env.PATH}` };
  assert.equal(run(['stage', out], env).status, 0);
  const pinOf = (f) => `1220${createHash('sha256').update(readFileSync(f)).digest('hex')}`;
  const built = pinOf(join(bins, 'worldd'));

  // No placement.json: this machine makes no worlds.
  const none = run(['placement', sha, 'run'], env);
  assert.equal(none.status, 0, none.stdout + none.stderr);
  assert.match(none.stdout, /this machine makes no new worlds/);

  // The machine as 0.142's hand fix left it: the previous worldd (pinned), ops/ and two templates it published, which
  // the release's worldd refuses; the operator's own copy aside.
  exe(join(lib, 'worldd'), '# the previous worldd');
  mkdirSync(join(lib, 'ops'), { recursive: true });
  writeFileSync(join(lib, 'ops/place-created-world.mjs'), '// the previous\n');
  const template = (name, entry, extra = {}) => {
    const t = join(tpl, name);
    mkdirSync(join(t, 'entries'), { recursive: true });
    mkdirSync(join(t, 'ckpt'));
    writeFileSync(join(t, 'facts.json'), `{"name": "${name}"}`);
    writeFileSync(join(t, 'entries/mars.rack_bay.json'), '{"kind": "mars:rack_bay"}');
    writeFileSync(join(t, 'entry.json'), entry);
    writeFileSync(join(t, 'lineage'), 'old');
    writeFileSync(join(t, 'template'), 'pins old lineage old\n');
    for (const [f, text] of Object.entries(extra)) writeFileSync(join(t, f), text);
  };
  template('eden-2026', '[4000, -2500]', { 'bodies.json': '{"format": "souls/bodies/1", "bodies": []}' });
  template('mars-camp', '[12345, -6789]', { 'moves.json': '{"moves": []}' });
  mkdirSync(join(tpl, '.aside/mars-camp.20261126'), { recursive: true });
  const config = { format: 'souls/placement/1', build: pinOf(join(lib, 'worldd')), worldsRoot: join(data, 'worlds'), templates: tpl,
    library: lib, placement: join(etc, 'placement-data'), portFirst: 7500, portLast: 7999 };
  writeFileSync(join(etc, 'placement.json'), `${JSON.stringify(config)}\n`);
  chmodSync(join(etc, 'placement.json'), 0o640);
  // No host key: the directory could reach no world here, so even a check stops by name.
  const keyless = run(['placement', sha, 'check'], env);
  assert.equal(keyless.status, 3, keyless.stdout + keyless.stderr);
  assert.match(keyless.stdout, /refused: release\.host-agent-missing: no .*host\.key/);
  writeFileSync(join(etc, 'host.key'), 'ab'.repeat(32));
  // systemctl: the host agent and the directory run, souls-place.service is placing a world only while BUSY is set; it
  // logs every other call. curl answers the directory 401, or 500 while BAD_DIRECTORY is set.
  exe(join(shim, 'systemctl'), `case "$*" in
  "is-active --quiet souls-place.service") [ -n "$BUSY" ] ;;
  "is-active --quiet souls-host.service") [ -z "$PATH_FAILED$HOST_DOWN$HOST_ENDS" ] ;;
  "is-active souls-host.service") if [ -n "$PATH_FAILED" ]; then echo failed; elif [ -n "$HOST_ENDS" ]; then echo activating; elif [ -n "$HOST_DOWN" ]; then echo inactive; else echo active; fi ;;
  "is-active "souls-*) echo active ;;
  "is-failed --quiet souls-host.service") [ -n "$PATH_FAILED" ] ;;
  "is-active --quiet souls-usage.timer") [ -z "$USAGE_DOWN" ] ;;
  "is-active --quiet "*) exit 0 ;;
  *) echo "$*" >> ${log} ;;
esac`);
  exe(join(shim, 'curl'), 'if [ -n "$BAD_DIRECTORY" ]; then echo 500; else echo 401; fi');
  // Everything under the library and the settings, by path and bytes.
  const tree = (root) => {
    const seen = {};
    const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) {
      const p = join(d, e.name);
      if (e.isDirectory()) { seen[p] = 'dir'; walk(p); } else seen[p] = readFileSync(p, 'utf8');
    } };
    walk(root);
    return seen;
  };
  // The worlds that exist, Eden and one made from its template, as the machine holds them (#9562): byte for byte, times too.
  for (const w of ['eden-2026', 'made-from-eden']) {
    const d = join(data, 'worlds/worlds', w);
    mkdirSync(join(d, 'entries'), { recursive: true });
    mkdirSync(join(d, 'checkpoints'));
    for (const f of ['facts.json', 'world.json', 'boot', 'entry.json', 'entries/mars.rack_bay.json', 'checkpoints/7']) writeFileSync(join(d, f), `${w}'s own ${f}\n`);
    if (w !== 'eden-2026') writeFileSync(join(d, 'world.json'), '{"format":"souls/world/1","fork":true}');
  }
  const stamps = (root) => readdirSync(root, { recursive: true }).sort().map((f) => { const s = statSync(join(root, f)); return [f, s.ino, s.mtimeMs, s.ctimeMs, s.mode]; });
  const worldsNow = () => ({ bytes: tree(join(data, 'worlds/worlds')), stamps: stamps(join(data, 'worlds/worlds')) });
  const worldsBefore = worldsNow();
  assert.equal(Object.keys(worldsBefore.bytes).length, 18, 'two worlds of six files and three folders');
  const before = { ...tree(lib), ...tree(etc) };
  const unchanged = (what) => assert.deepEqual({ ...tree(lib), ...tree(etc) }, before, `${what} changes nothing`);
  const restarts = () => (existsSync(log) ? readFileSync(log, 'utf8').trim().split('\n') : []);

  const check = run(['placement', sha, 'check'], env);
  assert.equal(check.status, 0, check.stdout + check.stderr);
  assert.match(check.stdout, /^placement: eden-2026 republished and dry-run forked: fork: lineage \d+ at sequence 7/m);
  assert.match(check.stdout, /^placement: mars-camp republished and dry-run forked: fork: lineage \d+ at sequence 7/m);
  // E105: the repository's empty template, which the catalogue does not hold yet, made from its facts and the kinds
  assert.match(check.stdout, /templates: eden-2026 empty mars-camp pond-village \(from the repository: empty pond-village\)$/m);
  assert.match(check.stdout, /^placement: empty republished and dry-run forked: fork: lineage \d+ at sequence 7/m);
  assert.match(check.stdout, /run would rename into place: the library's worldd its ops\/ the pin \(was 1220[0-9a-f]{12}…\) eden-2026 empty mars-camp pond-village; check only, nothing changed/);
  unchanged('a check');
  assert.deepEqual(restarts(), []);

  // A template the release cannot fork stops it before any rename: the previous templates, worldd, ops/ and pin stay.
  const failed = run(['placement', sha, 'run'], { ...env, FAIL_FORK: 'mars-camp' });
  assert.equal(failed.status, 3, failed.stdout + failed.stderr);
  assert.match(failed.stdout, /^refused: release\.template-fork: mars-camp: worldd: fork: template-pins-mismatch: planted$/m);
  unchanged('a failed fork');
  assert.deepEqual(restarts(), []);

  // A world still being placed: it is waited for, then nothing is renamed and the host agent runs again.
  const busy = run(['placement', sha, 'run'], { ...env, BUSY: '1', RELEASE_PLACE_WAIT_S: '1' });
  assert.equal(busy.status, 3, busy.stdout + busy.stderr);
  assert.match(busy.stdout, /refused: release\.placement-busy: souls-place\.service was still placing a world after 1 s; nothing renamed/);
  unchanged('a placement in flight');
  // The release's host agent unit is laid before it is stopped, so the stop waits for a placement in flight; the usage
  // counts' two units (#8161) beside it, with one reload of their own.
  assert.deepEqual(restarts(), ['daemon-reload', 'daemon-reload', 'stop souls-host.service', 'start souls-host.service']);
  for (const t of ['souls-usage.service', 'souls-usage.timer']) assert.equal(readFileSync(join(units, t), 'utf8'), readFileSync(join(here, '../units', t), 'utf8'));
  assert.equal(readFileSync(join(units, 'souls-host.service'), 'utf8'), readFileSync(join(here, '../units/souls-host.service'), 'utf8'));
  assert.match(readFileSync(join(units, 'souls-host.service'), 'utf8'), /^KillMode=mixed$/m);
  rmSync(log);

  // A host agent systemd failed for its start limit is cleared and started again, even when nothing is renamed.
  // (A usage timer that is not running, #8161, is enabled and started on the way, its units already the release's.)
  const revived = run(['placement', sha, 'run'], { ...env, BUSY: '1', RELEASE_PLACE_WAIT_S: '1', PATH_FAILED: '1', USAGE_DOWN: '1' });
  assert.equal(revived.status, 3, revived.stdout + revived.stderr);
  unchanged('a revived host agent');
  assert.match(revived.stdout, /^placement: souls-host\.service had failed \(New world was not placing\): reset/m);
  // The shim keeps it failed: the release names that it did not come back.
  assert.match(revived.stdout, /^placement: warning: souls-host\.service is not active after its reset/m);
  assert.deepEqual(restarts(), ['enable --now --quiet souls-usage.timer', 'reset-failed souls-host.service', 'start souls-host.service']);
  rmSync(log);

  // A host agent never started (a machine installed before #6591) is started; one that does not come up stops it.
  const down = run(['placement', sha, 'run'], { ...env, HOST_DOWN: '1' });
  assert.equal(down.status, 3, down.stdout + down.stderr);
  assert.match(down.stdout, /refused: release\.host-agent-missing: souls-host\.service does not start .*; nothing renamed/);
  unchanged('a host agent that does not start');
  assert.deepEqual(restarts(), ['enable --now souls-host.service']);
  rmSync(log);

  // One that ends at each start and waits for its next: it does not stop the release that may mend it, is stopped for the
  // renames, started again after them, and named when it still does not run.
  const ends = run(['placement', sha, 'run'], { ...env, BUSY: '1', RELEASE_PLACE_WAIT_S: '1', HOST_ENDS: '1' });
  assert.equal(ends.status, 3, ends.stdout + ends.stderr);
  assert.match(ends.stdout, /refused: release\.placement-busy/, 'not refused for the host agent');
  unchanged('a host agent that ends at each start');
  assert.match(ends.stdout, /^placement: souls-host\.service ended at each start .*: stopped, started again with the others$/m);
  assert.match(ends.stdout, /^placement: warning: souls-host\.service is not active after its reset/m);
  assert.deepEqual(restarts(), ['stop souls-host.service', 'start souls-host.service']);
  rmSync(log);

  // A directory that does not answer on the new catalogue: all of it goes back, and it is restarted on the previous one.
  const unhealthy = run(['placement', sha, 'run'], { ...env, BAD_DIRECTORY: '1' });
  assert.equal(unhealthy.status, 3, unhealthy.stdout + unhealthy.stderr);
  assert.match(unhealthy.stdout, /refused: release\.placement-directory-unhealthy: souls-directory\.service answered 500, not 401/);
  unchanged('an unhealthy directory');
  assert.deepEqual(restarts(), ['stop souls-host.service', 'stop souls-directory.service', 'start souls-directory.service',
    'start souls-host.service', 'stop souls-host.service', 'stop souls-directory.service', 'start souls-directory.service', 'start souls-host.service']);
  rmSync(log);

  // A stray folder the directory would list as a template stops even a check, by name.
  mkdirSync(join(tpl, '.mars-camp.new'));
  writeFileSync(join(tpl, '.mars-camp.new/template'), 'pins old\n');
  const stray = run(['placement', sha, 'check'], env);
  assert.equal(stray.status, 3, stray.stdout + stray.stderr);
  assert.match(stray.stdout, /refused: release\.placement-stray: .*\/\.mars-camp\.new is listed by the directory/);
  rmSync(join(tpl, '.mars-camp.new'), { recursive: true });

  const ran = run(['placement', sha, 'run'], env);
  assert.equal(ran.status, 0, ran.stdout + ran.stderr);
  assert.match(ran.stdout, /souls-directory\.service reads the new catalogue and answers 401\nplacement: new worlds are made on 1220/);
  assert.deepEqual(restarts(), ['stop souls-host.service', 'stop souls-directory.service', 'start souls-directory.service',
    'start souls-host.service'], 'nothing creates during the renames; the directory starts on the new catalogue');
  assert.equal(pinOf(join(lib, 'worldd')), built, 'the library\'s worldd is the release\'s');
  assert.equal(readFileSync(join(lib, '.worldd.prev'), 'utf8'), '#!/bin/sh\n# the previous worldd\n');
  assert.equal(readFileSync(join(lib, 'ops/place-created-world.mjs'), 'utf8'), readFileSync(join(here, '../place-created-world.mjs'), 'utf8'));
  assert.equal(readFileSync(join(lib, '.ops.prev/place-created-world.mjs'), 'utf8'), '// the previous\n');
  assert.deepEqual(JSON.parse(readFileSync(join(etc, 'placement.json'), 'utf8')), { ...config, build: built }, 'only the pin moved');
  assert.equal(statSync(join(etc, 'placement.json')).mode & 0o777, 0o640);
  assert.equal(JSON.parse(readFileSync(join(etc, '.placement.json.prev'), 'utf8')).build, config.build);
  // Only the three templates beside the aside folder: nothing stray the directory would list.
  assert.deepEqual(readdirSync(tpl).sort(), ['.aside', 'eden-2026', 'empty', 'mars-camp', 'pond-village']);
  assert.deepEqual(readdirSync(join(tpl, '.aside')).sort(), ['eden-2026', 'eden-2026.own', 'mars-camp', 'mars-camp.20261126', 'mars-camp.own']);
  assert.equal(existsSync(join(lib, '.templates.next')), false);
  for (const n of ['eden-2026', 'mars-camp']) {
    assert.match(readFileSync(join(tpl, n, 'template'), 'utf8'), /^pins new lineage \d+$/m, n);
    assert.equal(readFileSync(join(tpl, '.aside', n, 'template'), 'utf8'), 'pins old lineage old\n', `${n}'s previous, aside`);
  }
  assert.equal(readFileSync(join(tpl, 'mars-camp/entry.json'), 'utf8'), '[12345, -6789]', 'the entry point exactly');
  assert.equal(readFileSync(join(tpl, 'mars-camp/moves.json'), 'utf8'), '{"moves": []}');
  assert.equal(readFileSync(join(tpl, 'eden-2026/bodies.json'), 'utf8'), '{"format": "souls/bodies/1", "bodies": []}');
  assert.equal(readFileSync(join(tpl, 'mars-camp/entries/mars.rack_bay.json'), 'utf8'), '{"kind": "mars:rack_bay"}');
  // E105: the empty template is the repository's facts and entry point, its entries every kind of the library
  const repo = join(here, '../../../..');
  assert.match(readFileSync(join(tpl, 'empty', 'template'), 'utf8'), /^pins new lineage \d+$/m);
  assert.equal(readFileSync(join(tpl, 'empty/facts.json'), 'utf8'), readFileSync(join(repo, 'worlds/templates/empty/facts.json'), 'utf8'));
  assert.equal(readFileSync(join(tpl, 'empty/entry.json'), 'utf8'), '[0, 0]');
  const kinds = (d) => readdirSync(d, { recursive: true }).filter((f) => f.endsWith('.json')).sort();
  assert.deepEqual(kinds(join(tpl, 'empty/entries')), kinds(join(repo, 'content/kinds')));
  for (const k of ['construction/rack_beam.json', 'seating/bench.json', 'lights/desk_lamp.json']) assert.ok(existsSync(join(tpl, 'empty/entries', k)), k);
  // #6606: the repository's starter, Pond village, is made the same way from its own facts and entry point
  assert.equal(readFileSync(join(tpl, 'pond-village/facts.json'), 'utf8'), readFileSync(join(repo, 'worlds/templates/pond-village/facts.json'), 'utf8'));
  assert.equal(readFileSync(join(tpl, 'pond-village/entry.json'), 'utf8'), '[0, 0]');
  assert.deepEqual(kinds(join(tpl, 'pond-village/entries')), kinds(join(repo, 'content/kinds')));

  // #9562: a release that carries no facts of Eden: its template is made again from the catalogue's own, as before: a new
  // Eden starts with the same bytes. What it replaced is kept whole, as its release made it.
  const own = join(tpl, '.aside/eden-2026.own'), facts = (d) => readFileSync(join(d, 'facts.json'), 'utf8');
  const parts = (d) => Object.fromEntries(readdirSync(d, { recursive: true }).map(String).sort().filter((f) => /^(entries|facts|entry|moves|bodies)/.test(f) && statSync(join(d, f)).isFile()).map((f) => [f, readFileSync(join(d, f), 'utf8')]));
  assert.deepEqual(parts(join(tpl, 'eden-2026')), parts(own));
  assert.deepEqual(parts(own), { 'bodies.json': '{"format": "souls/bodies/1", "bodies": []}', 'entries/mars.rack_bay.json': '{"kind": "mars:rack_bay"}', 'entry.json': '[4000, -2500]', 'facts.json': '{"name": "eden-2026"}' });
  assert.equal(readFileSync(join(own, 'template'), 'utf8'), 'pins old lineage old\n', 'as its release made it');
  assert.match(ran.stdout, /^placement: eden-2026: the first one is kept for good in \.aside\/eden-2026\.own$/m);
  assert.equal(existsSync(join(lib, '.eden-2026.exported')), false);
  // No world that exists was touched: not a byte, not a time.
  assert.deepEqual(worldsNow(), worldsBefore);

  // Once per release: a second run changes and restarts nothing.
  const again = run(['placement', sha, 'run'], env);
  assert.equal(again.status, 0, again.stdout + again.stderr);
  assert.match(again.stdout, /already done by this release/);
  assert.equal(restarts().length, 4);

  // A release that carries facts of Eden (#9562): its template takes them and the release's kinds. What the repository
  // does not say stays the catalogue's: where people arrive, its bodies. The first one stays the one that is kept.
  const without = () => { rmSync(join(data, 'releases', sha, 'templates/eden-2026'), { recursive: true, force: true }); rmSync(join(data, 'releases', sha, 'moved/placement')); };
  const repositorys = '{"name": "the repository\'s Eden", "things": []}';
  const carries = () => { without(); mkdirSync(join(data, 'releases', sha, 'templates/eden-2026')); writeFileSync(join(data, 'releases', sha, 'templates/eden-2026/facts.json'), repositorys); };
  carries();
  const placed = run(['placement', sha, 'run'], env);
  assert.equal(placed.status, 0, placed.stdout + placed.stderr);
  assert.match(placed.stdout, /^placement: eden-2026: facts before: none that can be read; after: 0 things, 0 with settings, 0 naming an entry$/m);
  assert.doesNotMatch(placed.stdout, /kept for good/, 'it was kept before');
  assert.equal(facts(join(tpl, 'eden-2026')), repositorys);
  assert.equal(readFileSync(join(tpl, 'eden-2026/entry.json'), 'utf8'), '[4000, -2500]', 'people arrive where they did');
  assert.equal(readFileSync(join(tpl, 'eden-2026/bodies.json'), 'utf8'), '{"format": "souls/bodies/1", "bodies": []}');
  assert.deepEqual(kinds(join(tpl, 'eden-2026/entries')), kinds(join(repo, 'content/kinds')));
  assert.equal(readFileSync(join(own, 'template'), 'utf8'), 'pins old lineage old\n', 'the first one, as its release made it');
  assert.ok(existsSync(join(lib, '.eden-2026.exported')));
  assert.deepEqual(worldsNow(), worldsBefore);

  // Going back. A release that carries no facts of Eden makes the template again from the catalogue's, which are then the
  // new ones, so nothing breaks and nothing goes back by itself.
  without();
  const older = run(['placement', sha, 'run'], env);
  assert.equal(older.status, 0, older.stdout + older.stderr);
  assert.equal(facts(join(tpl, 'eden-2026')), repositorys);
  assert.equal(facts(own), '{"name": "eden-2026"}', 'the first one is still kept, though .aside/eden-2026 now holds the last release\'s');
  assert.equal(facts(join(tpl, '.aside/eden-2026')), repositorys);
  // With the kept one put back in the catalogue first, that release makes the old template again on its own build.
  rmSync(join(tpl, 'eden-2026'), { recursive: true });
  cpSync(own, join(tpl, 'eden-2026'), { recursive: true });
  without();
  const back = run(['placement', sha, 'run'], env);
  assert.equal(back.status, 0, back.stdout + back.stderr);
  assert.equal(facts(join(tpl, 'eden-2026')), '{"name": "eden-2026"}');
  assert.match(readFileSync(join(tpl, 'eden-2026/template'), 'utf8'), /^pins new lineage \d+$/m);

  // Gone altogether: the catalogue's, the repository's by now, is never kept in its place.
  rmSync(own, { recursive: true });
  carries();
  const lost = run(['placement', sha, 'run'], env);
  assert.equal(lost.status, 0, lost.stdout + lost.stderr);
  assert.match(lost.stdout, /^warn: release\.template-own: eden-2026: the one kept is gone/m);
  assert.equal(existsSync(own), false);
  assert.deepEqual(worldsNow(), worldsBefore);
});

// #9562: what replaces a template must leave every world a way back. A machine with one world of each kind made from the
// template that is about to be replaced, a bucket that is a folder, and stand-ins for worldd, publish-template and
// `ops support-ship` (its contract: it ships where nothing lies yet; --check exits 0, or 1 with `missing <instance>:
// <why>` lines, or 3 when it could not ask; its lines are the command's own, as support_ship.rs writes them). `mv` can kill the release at its nth rename.
const ABSENT = 'not in the bucket: support, facts.json (made from eden-2026; asleep)', NOTHING = 'nothing left to ship: its folder: boot: not there; the bucket: no support (made from eden-2026; archived)';
const KINDS_OF_WORLD = ['awake-1', 'asleep-1', 'held-1', 'stopped-1', 'fails-to-start-1', 'broken-folder-1'];
const placementMachine = (name) => {
  const m = join(dir, name), data = join(m, 'data'), etc = join(m, 'etc'), lib = join(m, 'lib'), tpl = join(lib, 'templates');
  const rel = join(data, 'releases', sha), builds = join(data, 'worlds/builds'), worlds = join(data, 'worlds/worlds'), bucket = join(m, 'bucket');
  const shim = join(m, 'shim'), log = join(m, 'systemctl.log'), asked = join(m, 'ops.log'), renames = join(m, 'renames.log'), units = join(m, 'units');
  for (const d of [bucket, units, join(rel, 'moved')]) mkdirSync(d, { recursive: true });
  const put = (f, text) => { mkdirSync(dirname(f), { recursive: true }); writeFileSync(f, text); };
  const hashOf = (b) => `1220${createHash('sha256').update(b).digest('hex')}`;
  // The release, staged. Its worldd forks only a template sealed `pins new`; the previous one only `pins old`.
  const worldd = (pins) => `#!/bin/sh
cmd=$1; shift; at=0,0; b=
while [ $# -gt 0 ]; do case $1 in --facts) f=$2 ;; --entries) e=$2 ;; --dir) d=$2 ;; --at) at=$2 ;; --bodies) b=$2 ;; --template) t=$2 ;; --to) to=$2 ;; esac; shift; done
case $cmd in
  seed) cp -R "$e" "$d/entries"; cp "$f" "$d/facts.json"; [ -z "$b" ] || cp "$b" "$d/bodies.json"
    node -e 'const [x, z] = process.argv[1].split(",").map(Number); process.stdout.write("[" + Math.trunc(x * 1000) + ", " + Math.trunc(z * 1000) + "]")' "$at" > "$d/entry.json"
    echo "pins ${pins}" > "$d/boot" ;;
  fork) grep -q "pins ${pins}" "$t/template" || { echo "worldd: fork: template-pins-mismatch" >&2; exit 1; }
    mkdir -p "$to"; echo "fork: lineage $(cat "$t/lineage")" ;;
esac
`;
  const now = worldd('new'), before = worldd('old');
  put(join(m, 'tar/souls-host.service'), '# the host agent\n');
  assert.equal(spawnSync('tar', ['-C', join(m, 'tar'), '-cf', join(m, 'units.tar'), '.'], { env: { ...process.env, COPYFILE_DISABLE: '1' } }).status, 0);
  const tar = readFileSync(join(m, 'units.tar'));
  put(join(builds, hashOf(now), 'worldd'), now);
  chmodSync(join(builds, hashOf(now), 'worldd'), 0o755);
  put(join(builds, hashOf(tar), 'units.tar'), tar);
  put(join(rel, 'manifest.json'), `{"commit":"${sha}","version":"0.0.1","artifacts":[\n${[['worldd', now], ['units.tar', tar]].map(([n, b]) => `{"name":"${n}","hash":"${hashOf(b)}","bytes":${b.length}}`).join(',\n')}\n],"served":[\n]}\n`);
  put(join(rel, 'ops/place-created-world.mjs'), '// the release\'s\n');
  put(join(rel, 'reseed/kinds/bench.json'), '{"kind": "a:bench"}');
  put(join(rel, 'templates/eden-2026/facts.json'), '{"name": "the repository\'s Eden", "things": []}');
  exe(join(rel, 'bin/templates'), `o=$2; shift 2
while [ $# -gt 0 ]; do case $1 in --name) n=$2 ;; --support) s=$2 ;; esac; shift; done
mkdir -p "$o/$n/ckpt"; cp -R "$s"/. "$o/$n/"; echo "$$" > "$o/$n/lineage"; echo "$(cat "$s/boot") lineage $$" > "$o/$n/template"`);
  // The stand-in of `ops support-ship`. It says the store's address, as a careless one might: no line of the release may.
  exe(join(rel, 'bin/ops'), `echo "$* backup=$SOULS_BACKUP_URL key=$SOULS_BACKUP_KEY_FILE" >> ${asked}
echo "store at $SOULS_BACKUP_URL"; echo "store at $SOULS_BACKUP_URL" >&2
[ -z "$BUCKET_DOWN" ] || exit 3
cd "$WORLDS_ROOT/worlds" || exit 3
[ "$1 $2" = "support-ship --in-release" ] || exit 2
shift 2; check=; only=
while [ $# -gt 0 ]; do case $1 in --check) check=1 ;; --world) only="$only $2"; shift ;; *) exit 2 ;; esac; shift; done
m=0
for w in \${only:-*}; do
  [ -n "$check$SHIP_FAILS" ] || [ "$w" = "$SHIP_FAILS_FOR" ] || [ -e "${bucket}/$w" ] || [ ! -f "$w/boot" ] || cp "$w/boot" "${bucket}/$w"
  [ -n "$check" ] || [ "$w" != "$REPLACED" ] || echo "replaced $w: support, 12 bytes; the copy that lay there is kept at aside/support-ship/ab12/$w"
  if [ "$w" = "$UNREAD" ]; then echo "unread $w: $SOULS_BACKUP_URL"; m=3
    elif [ "$w" = "$GARBLED" ]; then echo "missing: $w"; [ $m = 3 ] || m=1
    elif [ "$w" = "$ODD" ]; then echo "missing $w: \${ODD_WHY:-$SOULS_BACKUP_URL}"; [ $m = 3 ] || m=1
    elif [ ! -e "${bucket}/$w" ]; then
      if [ -f "$w/boot" ]; then echo "missing $w: ${ABSENT}"; else echo "missing $w: ${NOTHING}"; fi; [ $m = 3 ] || m=1
  else echo "fits $w: (made from eden-2026; asleep)"; fi
done
echo "support-ship: 6 worlds: 5 fit, 1 missing, 0 unread; 1 bytes read from the bucket in 1 ms"
exit $m`);
  // The machine: the previous worldd, pinned, and the templates its release made.
  put(join(lib, 'worldd'), before);
  chmodSync(join(lib, 'worldd'), 0o755);
  put(join(lib, 'ops/place-created-world.mjs'), '// the previous\n');
  const made = (name, extra) => { for (const [f, t] of Object.entries({ 'facts.json': `{"name": "${name}, November"}`, 'entries/bench.json': '{"kind": "a:bench"}', 'ckpt/7': 'c', lineage: 'old', template: 'pins old lineage old\n', ...extra })) put(join(tpl, name, f), t); };
  made('eden-2026', { 'entry.json': '[4000, -2500]', 'bodies.json': '{"format": "souls/bodies/1", "bodies": []}' });
  made('mars-camp', { 'entry.json': '[12345, -6789]', 'moves.json': '{"moves": []}' });
  put(join(etc, 'placement.json'), JSON.stringify({ format: 'souls/placement/1', build: hashOf(before), templates: tpl, library: lib }));
  put(join(etc, 'host.key'), 'ab'.repeat(32));
  put(join(etc, 'secrets.env'), 'DIRECTORY_STORE_URL=s3:https://store.test/worlds\nexport SOULS_BACKUP_URL="s3:https://store.test/backup"\nSOULS_BACKUP_KEY_FILE=/a/key\n');
  for (const w of KINDS_OF_WORLD) for (const f of ['world.json', 'facts.json', 'boot']) if (w !== 'broken-folder-1' || f !== 'boot') put(join(worlds, w, f), `${w}'s ${f}\n`);
  const down = join(m, 'directory-down'), hostDown = join(m, 'host-down'), within = join(m, 'within.log'), slow = join(m, 'agent-slow'), mended = join(m, 'agent-mended');
  put(join(etc, 'directory.args'), '--listen 127.0.0.1:1\n');
  // A unit is up or down by a file. MADE_IN_THE_PAUSE: a world whose placement the host agent finishes as it stops.
  // KILL_AT: the release is killed once that call is done. AGENT_ENDS: the host agent ends at each start, but answers the
  // first ask; the release's start of it is on the new ops/ and stays up.
  exe(join(shim, 'systemctl'), `case "$*" in is-*) ;; *) echo "$*" >> ${log} ;; esac
case "$*" in
  "is-active --quiet souls-place.service"|"is-failed "*) exit 1 ;;
  "is-active --quiet souls-directory.service") [ ! -e ${down} ]; exit ;;
  "is-active --quiet souls-host.service") [ ! -e ${hostDown} ] && { [ -z "$AGENT_ENDS" ] || [ -e ${mended} ]; }; exit ;;
  "is-active souls-directory.service") [ -e ${down} ] || echo active; exit ;;
  "is-active souls-host.service") if [ -n "$AGENT_ENDS" ] && [ ! -e ${mended} ]; then echo activating; elif [ ! -e ${hostDown} ]; then echo active; fi; exit ;;
  "stop souls-directory.service") touch ${down} ;;
  "start souls-directory.service"|"restart souls-directory.service") [ -n "$DIRECTORY_DEAD" ] || rm -f ${down} ;;
  "stop souls-host.service") touch ${hostDown}
    [ -z "$MADE_IN_THE_PAUSE" ] || { mkdir -p "${worlds}/$MADE_IN_THE_PAUSE"; for f in world.json facts.json boot; do echo "$MADE_IN_THE_PAUSE's $f" > "${worlds}/$MADE_IN_THE_PAUSE/$f"; done; } ;;
  "restart souls-host.service") if [ -n "$AGENT_DEAD" ]; then touch ${hostDown}; else rm -f ${hostDown}; fi; [ -z "$AGENT_SLOW" ] || echo x > ${slow} ;;
  "start souls-host.service"|"enable --now souls-host.service") rm -f ${hostDown}; touch ${mended} ;;
esac
[ "$*" != "$KILL_AT" ] || kill -9 $PPID`);
  // what \`timeout -k 5 <seconds> <command>\` allows, and the command
  exe(join(shim, 'timeout'), `echo "$3" >> ${within}; shift 3; exec "$@"`);
  // PAUSES: the host agent knows the pause (#9694). It answers while it runs and says whether the list stands; it is asked
  // with the key on stdin. The first ask in the pause still counts a placement, whose world is then made.
  const told = join(m, 'placing.log');
  exe(join(shim, 'curl'), `case "$*" in *7340/v1/placing)
  if [ -s ${slow} ]; then echo 'no answer yet' >> ${log}; if grep -q xx ${slow}; then rm ${slow}; else echo xx > ${slow}; fi; exit 7; fi
  [ -n "$PAUSES" ] && [ ! -e ${hostDown} ] && grep -q "Bearer ${'ab'.repeat(32)}" || exit 7
  if [ -n "$AGENT_WAS_OLD" ] && [ "$(grep -c '^restart souls-host.service' ${log})" -gt 1 ]; then echo '{"refused":"host-verb-unknown"}'; exit; fi
  if [ -n "$AGENT_ENDS" ] && [ ! -e ${mended} ]; then [ ! -e ${told} ] || exit 7; touch ${told}; fi
  if [ ! -e ${lib}/.placement.renaming ]; then echo '{"placing":0,"paused":false}'; exit; fi
  if [ ! -e ${told} ] && [ -n "$MADE_IN_THE_PAUSE" ]; then touch ${told}; echo '{"placing":1,"paused":true}'
    mkdir -p "${worlds}/$MADE_IN_THE_PAUSE"; for f in world.json facts.json boot; do echo "$MADE_IN_THE_PAUSE's $f" > "${worlds}/$MADE_IN_THE_PAUSE/$f"; done; exit; fi
  echo '{"placing":'"\${STUCK:-0}"',"paused":true}'; exit ;;
esac
if [ -e ${down} ]; then echo 500; else echo 401; fi`);
  exe(join(shim, 'sync'), 'exit 0');
  // Every rename while the list of them is open, counted; the STOP_ATth is made and the release killed before its next line.
  exe(join(shim, 'mv'), `/bin/mv "$@" || exit 1
[ -e ${lib}/.placement.renaming ] || exit 0
case "$*" in *support-check*) exit 0 ;; esac
echo "$*" >> ${renames}
[ "$(wc -l < ${renames} | tr -d ' ')" != "$STOP_AT" ] || kill -9 $PPID`);
  const env = { RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds'), RELEASE_ETC: etc, RELEASE_LIB: lib, RELEASE_SERVICES: 'directory', RELEASE_HEALTH_S: '1',
    RELEASE_DIRECTORY_URL: 'http://directory.test', RELEASE_UNITS: units, PATH: `${shim}:${process.env.PATH}`, DIRECTORY_STORE_URL: '', DIRECTORY_STORE_ENDPOINT: '', WORLDD_STORE: '', SOULS_BACKUP_URL: '' };
  const place = (act = 'run', more = {}) => { rmSync(renames, { force: true }); return run(['placement', sha, act], { ...env, ...more }); };
  const read = (f) => (existsSync(f) ? readFileSync(f, 'utf8') : null);
  const all = (root) => Object.fromEntries(readdirSync(root, { recursive: true }).map(String).sort().filter((f) => statSync(join(root, f)).isFile()).map((f) => [f, readFileSync(join(root, f), 'utf8')]));
  const lines = (f) => (read(f) ?? '').trim().split('\n').filter(Boolean);
  /** Which worldd, ops/, pin and templates are live: the previous release's or this one's, each. */
  const live = () => {
    const of = (x, a, b) => (x === a ? 'before' : x === b ? 'after' : `neither: ${x}`);
    return [of(read(join(lib, 'worldd')), before, now), of(read(join(lib, 'ops/place-created-world.mjs')), '// the previous\n', '// the release\'s\n'),
      of(JSON.parse(read(join(etc, 'placement.json'))).build, hashOf(before), hashOf(now)),
      ...['eden-2026', 'mars-camp'].map((n) => of((read(join(tpl, n, 'template')) ?? 'gone').replace(/ lineage .*\n/, ''), 'pins old', 'pins new'))];
  };
  const running = (what) => { for (const f of [down, hostDown]) assert.equal(existsSync(f), false, `${what}: the directory and the host agent run`); };
  /** The release's Eden, whole: people arrive where they did, with its bodies, and the first one is kept as it was. */
  const whole = (what) => {
    assert.deepEqual(live(), Array(5).fill('after'), what);
    assert.equal(read(join(tpl, 'eden-2026/facts.json')), '{"name": "the repository\'s Eden", "things": []}', what);
    assert.equal(read(join(tpl, 'eden-2026/entry.json')), '[4000, -2500]', `${what}: people arrive where they did`);
    assert.equal(read(join(tpl, 'eden-2026/bodies.json')), '{"format": "souls/bodies/1", "bodies": []}', what);
    assert.equal(read(join(tpl, 'mars-camp/entry.json')), '[12345, -6789]', what);
    assert.equal(read(join(tpl, '.aside/eden-2026.own/facts.json')), '{"name": "eden-2026, November"}', what);
    assert.equal(read(join(tpl, '.aside/eden-2026.own/template')), 'pins old lineage old\n', what);
    assert.equal(existsSync(join(lib, '.placement.renaming')), false, what);
    running(what);
  };
  return { m, etc, lib, tpl, rel, worlds, bucket, log, asked, renames, down, hostDown, within, running, env, place, read, all, lines, live, whole, put };
};
const BEFORE = Array(5).fill('before');

test('placement: a template is replaced only when every world has its support in the bucket; otherwise the whole placement waits, says so, and a rerun does it (#9562)', () => {
  const p = placementMachine('support');
  const untouched = () => { const t = { ...p.all(p.lib), ...p.all(p.etc) }; delete t['support-check.txt']; delete t['support-ahead.txt']; return t; }, first = untouched(), worldsFirst = p.all(p.worlds);
  const waits = (r, why) => {
    assert.equal(r.status, 0, `the release goes on: ${r.stdout}${r.stderr}`);
    assert.match(r.stdout, why);
    assert.equal(r.stdout.split('\n').filter((l) => /^warn: release\.placement-waits: .*: nothing is replaced and new worlds are made as before, on 1220[0-9a-f]{12}…; to do it later: release\.sh placement a{40} run$/.test(l)).length, 1, r.stdout);
    assert.deepEqual(untouched(), first, 'nothing is replaced');
    assert.equal(existsSync(join(p.rel, 'moved/placement')), false, 'not done, so a rerun does it');
    assert.deepEqual(p.lines(p.log).filter((l) => / souls-(host|directory)/.test(l)), [], 'New world is not even paused');
    p.running('it waits');
    quiet(r);
  };
  // A release's log is public: no store address, no world's name and no path of this machine's settings in it.
  const quiet = (r) => { for (const word of ['store.test', p.etc, ...KINDS_OF_WORLD]) assert.ok(!(r.stdout + r.stderr).includes(word), `${word}: ${r.stdout}${r.stderr}`); };
  const noted = () => p.lines(join(p.etc, 'support-check.txt'));
  // Asked with the store settings a world ships its own with.
  // A dry run says already whether the run would wait, and for how many: not for a world whose support is only not there
  // yet, which the run ships, nor for a copy that does not fit where the run replaces it. It ships nothing itself.
  const named = () => p.lines(join(p.etc, 'support-ahead.txt'));
  const ahead = (more, why, names) => {
    const r = p.place('check', more);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, why);
    assert.match(r.stdout, /; check only, nothing changed$/m);
    assert.deepEqual(untouched(), first, 'a check changes nothing');
    assert.deepEqual(readdirSync(p.bucket), []);
    assert.deepEqual(named(), names);
    quiet(r);
  };
  const UNFIT = 'there but does not fit: support (made from eden-2026; ', broken = `broken-folder-1 ${NOTHING}`;
  ahead({}, /^warn: release\.placement-waits: a run now would wait, and new worlds would be made as before: a release cannot ship the support of 1 world \(1 nothing left to ship\), named in support-ahead\.txt \(/m, [broken]);
  for (const life of ['archived)', 'asleep)', 'held; the log: whole)', 'stopped)', 'running)']) ahead({ ODD: 'held-1', ODD_WHY: UNFIT + life }, /support of 1 world \(1 nothing/, [broken]);
  for (const why of [`${UNFIT}not serving, not known to be stopped)`, 'there but does not fit: support; not replaced, for the bucket\'s entries has a and the folder has not (made from eden-2026; asleep)', 'could not be judged: its row: no lineage']) {
    ahead({ ODD: 'held-1', ODD_WHY: why }, /support of 2 worlds \(/, [broken, `held-1 ${why}`]);
  }
  for (const more of [{ BUCKET_DOWN: '1' }, { GARBLED: 'held-1' }, { UNREAD: 'held-1' }]) assert.match(p.place('check', more).stdout, /^warn: release\.placement-waits: a run now would wait, and new worlds would be made as before: the bucket could not be asked /m);
  p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n');
  assert.match(p.place('check').stdout, /^placement: a run would wait for no world's support$/m);
  assert.deepEqual([...named(), ...noted()], []);
  rmSync(join(p.etc, 'support-missing'));
  assert.ok(p.lines(p.asked).every((l) => l.startsWith('support-ship --in-release --check ')), 'it only asks');
  rmSync(p.asked);
  waits(p.place('run', { BUCKET_DOWN: '1' }), /^warn: release\.placement-waits: the bucket could not be asked which worlds have their support \(ops support-ship --check exited 3\)/m);
  assert.deepEqual(p.lines(p.asked), ['', ' --check'].map((c) => `support-ship --in-release${c} backup=s3:https://store.test/backup key=/a/key`));
  assert.deepEqual(noted(), []);
  waits(p.place('run', { SHIP_FAILS: '1' }), /no support in the bucket for 6 worlds \(5 not in the bucket, 1 nothing left to ship\), named in support-check\.txt \(/);
  assert.deepEqual(noted().sort(), [...KINDS_OF_WORLD].sort().map((w) => `missing ${w}: ${w === 'broken-folder-1' ? NOTHING : ABSENT}`));
  assert.equal(statSync(join(p.etc, 'support-check.txt')).mode & 0o777, 0o600);
  // Every world but the one whose folder is broken: it holds the release until the operator names it.
  waits(p.place(), /no support in the bucket for 1 world \(1 nothing left to ship\), named in support-check\.txt \(one with nothing to ship: name it in support-missing\)/);
  assert.deepEqual(noted(), [`missing broken-folder-1: ${NOTHING}`]);
  assert.deepEqual(readdirSync(p.bucket).sort(), ['asleep-1', 'awake-1', 'fails-to-start-1', 'held-1', 'stopped-1']);
  waits(p.place('run', { UNREAD: 'held-1' }), /\(ops support-ship --check exited 3; 1 not read, named in support-check\.txt\)/);
  // By name only: `all`, a pattern or a part of a name lets nothing through.
  p.put(join(p.etc, 'support-missing'), 'all\n*\nbroken\n');
  assert.match(p.place().stdout, /^warn: release\.placement-waits: no support in the bucket for 1 world \(/m);
  assert.deepEqual(p.live(), BEFORE);
  // A why that is not one of the command's fixed ones is never repeated in the log.
  p.put(join(p.etc, 'support-missing'), '# broken since November\n broken-folder-1  # no boot\nasleep-1\n');
  const odd = p.place('run', { ODD: 'held-1' });
  assert.match(odd.stdout, /for 1 world \(1 other\), named/);
  quiet(odd);
  assert.match(p.place('run', { ODD: 'held-1', ODD_WHY: 'could not be judged: its row: no lineage' }).stdout, /for 1 world \(1 could not be judged\), named/);
  // A copy that was replaced: how many in the log, which and where for the operator only, and kept through later runs.
  assert.ok(!existsSync(join(p.etc, 'support-replaced.txt')));
  const mended = p.place('run', { ODD: 'held-1', REPLACED: 'awake-1' });
  assert.match(mended.stdout, /^support: 1 in the bucket did not fit or did not open: replaced, the old copies kept \(support-replaced\.txt names them\)$/m);
  quiet(mended);
  assert.match(readFileSync(join(p.etc, 'support-replaced.txt'), 'utf8'), /^\d{4}-\d\d-\d\dT[\d:]+Z replaced awake-1: support, 12 bytes; the copy that lay there is kept at aside\/support-ship\/ab12\/awake-1\n$/);
  assert.equal(statSync(join(p.etc, 'support-replaced.txt')).mode & 0o777, 0o600);
  // A line it cannot read may name a world: the bucket was not asked then, whatever else it says.
  const garbled = p.place('run', { GARBLED: 'held-1' });
  assert.match(garbled.stdout, /^warn: release\.placement-waits: the bucket could not be asked .* exited 1; 1 of its lines not understood\)/m);
  quiet(garbled);
  assert.deepEqual(p.live(), BEFORE);
  const ran = p.place();
  assert.equal(ran.status, 0, ran.stdout + ran.stderr);
  assert.match(ran.stdout, /^support: shipped for every world that had none in the bucket, but those named in support-missing$/m);
  assert.doesNotMatch(ran.stdout, /release\.support-ship/, 'a world the operator named is no warning');
  assert.match(ran.stdout, /^warn: release\.support-missing: going on without 1 world \(1 nothing left to ship\), each named in support-missing$/m);
  assert.match(ran.stdout, /^warn: release\.support-missing: 1 named in support-missing not missing any more: take them out \(support-check\.txt names them\)$/m);
  assert.deepEqual(noted(), [`missing broken-folder-1: ${NOTHING}`, 'not missing any more, take it out of support-missing: asleep-1']);
  assert.doesNotMatch(ran.stdout, /placement-waits/);
  quiet(ran);
  p.whole('the rerun does the placement');
  assert.match(p.place().stdout, /already done by this release/);
  assert.deepEqual(p.all(p.worlds), worldsFirst, 'no world\'s folder is written');

  // A release whose bundle carries no ops (0.197, switched back to) goes its own way, without the call.
  const old = placementMachine('no-ops');
  rmSync(join(old.rel, 'bin/ops'));
  const without = old.place();
  assert.equal(without.status, 0, without.stdout + without.stderr);
  assert.match(without.stdout, /^support: not asked: this release carries no ops \(from before #9562\)$/m);
  assert.equal(existsSync(old.asked), false);
  old.whole('a release with no ops');
  // A machine with no store backs no world up: nothing to ask.
  const none = placementMachine('no-store');
  none.put(join(none.etc, 'secrets.env'), 'OTHER=1\n');
  assert.match(none.place().stdout, /^support: not asked: no store is set on this machine, so no world is backed up$/m);
  assert.equal(existsSync(none.asked), false);
  none.whole('a machine with no store');
});

test('placement: stopped at any of its renames, every world keeps a way back, and a rerun puts everything back and does it again (#9562)', () => {
  const table = [];
  /** What each world's restore uses now: with `on the machine`, a lost machine takes it too. */
  const ways = (p) => Object.fromEntries(KINDS_OF_WORLD.map((w) => [w, p.read(join(p.bucket, w)) !== null && p.read(join(p.bucket, w)) === p.read(join(p.worlds, w, 'boot')) ? 'own support, bucket'
    : p.read(join(p.tpl, 'eden-2026/template')) === 'pins old lineage old\n' ? 'template, on the machine' : 'none']));
  const row = (at, p) => { const w = ways(p); table.push([at, ...Object.values(w)]); return w; };
  const machine = (name) => { const p = placementMachine(name); p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n'); return p; };

  const c = machine('stop-0');
  row('before the ship', c);
  c.place('run', { SHIP_FAILS: '1' });
  assert.ok(Object.values(row('the ship failed', c)).every((x) => x === 'template, on the machine'), 'the template they were made from stays');
  rmSync(join(c.etc, 'support-missing'));
  assert.match(c.place().stdout, /placement-waits/);
  row('shipped, nothing replaced', c);
  c.put(join(c.etc, 'support-missing'), 'broken-folder-1\n');
  assert.equal(c.place().status, 0);
  const done = row('after the renames', c);
  c.whole('not stopped');
  const steps = c.lines(c.renames).map((l) => l.replaceAll(`${c.m}/`, ''));
  const between = steps.findIndex((l) => l === 'lib/templates/eden-2026 lib/templates/.aside/eden-2026') + 1;
  assert.ok(between > 0 && steps.length >= 9, steps.join('\n'));
  for (let n = 1; n <= steps.length; n++) {
    const p = machine(`stop-${n}`), at = `stopped after rename ${n} of ${steps.length}`;
    const stopped = p.place('run', { STOP_AT: String(n) });
    assert.equal(stopped.signal, 'SIGKILL', `${at}: ${stopped.stdout}${stopped.stderr}`);
    const w = ways(p);
    if (n === between) {
      assert.equal(existsSync(join(p.tpl, 'eden-2026')), false, 'between the two renames of the live template');
      row('between its two renames', p);
    }
    for (const k of KINDS_OF_WORLD) if (k !== 'broken-folder-1') assert.equal(w[k], 'own support, bucket', `${at}: ${k}`);
    // A check says it and changes nothing.
    const files = p.all(p.m), check = p.place('check');
    assert.equal(check.status, 0, check.stdout + check.stderr);
    assert.match(check.stdout, new RegExp(`^warn: release\\.placement-paused: souls-host\\.service does not run: no new world is made until: release\\.sh placement ${sha} run$`, 'm'), at);
    // the first is the copy of what is replaced, made before the first rename is listed
    if (n > 1) assert.match(check.stdout, /^placement: a run was stopped between its renames \(.+\): run puts back what was there before them, then does them again; check only, nothing changed$/m);
    delete files['renames.log'];
    // before the first rename is listed, a check goes on as any does, and clears what the killed run had only prepared
    const kept = (all) => Object.fromEntries(Object.entries(all).filter(([f]) => n > 1 || !/(^|\/)\.(templates\.next\/|[a-z.]+\.new)/.test(f)));
    const looked = p.all(p.m);
    for (const f of ['ops.log', 'within.log']) { delete looked[f]; delete files[f]; } // what was asked, as the stand-ins note it
    assert.deepEqual(kept(looked), kept(files), `${at}: a check changes nothing`);
    // With the bucket out of reach the rerun puts everything back and waits: never half of each.
    if (n === between || n === steps.length) {
      const waits = p.place('run', { BUCKET_DOWN: '1' });
      assert.equal(waits.status, 0, waits.stdout + waits.stderr);
      assert.match(waits.stdout, /^placement: a run was stopped between its renames: put back what was there before them \(.*eden-2026.*\); they are done again below$/m);
      assert.match(waits.stdout, /^warn: release\.placement-waits: /m);
      assert.deepEqual(p.live(), BEFORE, `${at}: all of it is the previous release's`);
      assert.equal(p.read(join(p.tpl, 'eden-2026/entry.json')), '[4000, -2500]');
      p.running('what the stopped run had stopped');
    }
    const again = p.place();
    assert.equal(again.status, 0, `${at}: ${again.stdout}${again.stderr}`);
    p.whole(at);
  }
  for (const k of KINDS_OF_WORLD) if (k !== 'broken-folder-1') assert.equal(done[k], 'own support, bucket', k);
  console.log(`| the restore uses | ${KINDS_OF_WORLD.map((w) => w.slice(0, -2)).join(' | ')} |\n${table.map((r) => `| ${r.join(' | ')} |`).join('\n')}\nthe ${steps.length} renames:\n${steps.join('\n')}`);
});

test('placement: a world made between the ship and the pause has its support in the bucket, or the template it was made from stays (#9562)', () => {
  const machine = (name) => { const p = placementMachine(name); p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n'); return p; };
  const calls = (p) => p.lines(p.asked).map((l) => (/--check/.test(l) ? 'check' : 'ship'));
  // No world made meanwhile: nothing is asked during the pause.
  const p = machine('pause-none');
  assert.equal(p.place().status, 0);
  p.whole('no world made');
  assert.deepEqual(calls(p), ['ship', 'check']);
  assert.deepEqual(p.lines(p.within), ['600', '600']);
  // One made as the host agent stops: shipped and asked for before anything is replaced, each call with a minute.
  const q = machine('pause-made'), late = { MADE_IN_THE_PAUSE: 'late-1' };
  const ran = q.place('run', late);
  assert.equal(ran.status, 0, ran.stdout + ran.stderr);
  q.whole('one made in the pause');
  assert.equal(q.read(join(q.bucket, 'late-1')), "late-1's boot\n");
  assert.deepEqual(calls(q), ['ship', 'check', 'ship', 'check']);
  assert.deepEqual(q.lines(q.within), ['600', '600', '60', '60']);
  // Its support does not get there: its template stays, with all the rest, and New world goes on.
  const n = machine('pause-not-shipped');
  const waits = n.place('run', { ...late, SHIP_FAILS_FOR: 'late-1' });
  assert.equal(waits.status, 0, waits.stdout + waits.stderr);
  assert.match(waits.stdout, /^warn: release\.placement-waits: no support in the bucket for 1 world \(1 not in the bucket\)/m);
  assert.ok(!waits.stdout.includes('late-1'), waits.stdout);
  assert.deepEqual(n.live(), BEFORE);
  n.running('it waits');
  assert.equal(existsSync(join(n.lib, '.placement.renaming')), false);
  // Stopped at each of its steps, the world always has the one or the other.
  const steps = q.lines(q.renames).length;
  for (const stop of [...['stop souls-host.service', 'stop souls-directory.service', 'start souls-directory.service', 'start souls-host.service'].map((KILL_AT) => ({ KILL_AT })), ...Array.from({ length: steps }, (_, i) => ({ STOP_AT: String(i + 1) }))]) {
    const at = JSON.stringify(stop), k = machine(`pause-${Object.values(stop)[0].replaceAll(' ', '-')}`);
    assert.equal(k.place('run', { ...late, ...stop }).signal, 'SIGKILL', at);
    const own = k.read(join(k.bucket, 'late-1')) === "late-1's boot\n", template = k.read(join(k.tpl, 'eden-2026/template')) === 'pins old lineage old\n';
    assert.ok(own || template, at);
    assert.equal(k.place().status, 0, at);
    k.whole(at);
    assert.equal(k.read(join(k.bucket, 'late-1')), "late-1's boot\n", at);
  }
});

test('placement: a host agent that knows the pause runs through it and restarts once, on the release\'s ops/; killed anywhere, the next run ends the pause (#9694)', () => {
  const machine = (name) => { const p = placementMachine(name); p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n'); return p; };
  const calls = (p) => p.lines(p.log).filter((l) => /^(stop|start|restart) /.test(l));
  const list = (p) => join(p.lib, '.placement.renaming');
  const late = { PAUSES: '1', MADE_IN_THE_PAUSE: 'late-1' };
  const p = machine('agent-stays'), ran = p.place('run', late);
  assert.equal(ran.status, 0, ran.stdout + ran.stderr);
  p.whole('the agent stays');
  assert.deepEqual(calls(p), ['stop souls-directory.service', 'restart souls-host.service', 'start souls-directory.service']);
  assert.equal(p.read(join(p.bucket, 'late-1')), "late-1's boot\n", 'the world being placed as the pause began is finished, then shipped');
  const steps = p.lines(p.renames).length;

  // A placement that never ends, or a bucket that cannot be asked in the pause: nothing is replaced and the pause is over.
  const stuck = machine('agent-stuck'), busy = stuck.place('run', { PAUSES: '1', STUCK: '1', RELEASE_PLACE_WAIT_S: '1' });
  assert.equal(busy.status, 3, busy.stdout + busy.stderr);
  assert.match(busy.stdout, /refused: release\.placement-busy: the host agent or souls-place\.service was still placing a world after 1 s; nothing renamed/);
  const waits = machine('agent-waits');
  assert.match(waits.place('run', { ...late, SHIP_FAILS_FOR: 'late-1' }).stdout, /^warn: release\.placement-waits: /m);
  for (const q of [stuck, waits]) {
    assert.deepEqual([q.live(), existsSync(list(q)), calls(q)], [BEFORE, false, []]);
    q.running('not paused any more');
  }
  // One that ends at each start, but answers in the moment it is asked: it is stopped for the renames, not waited for.
  const ends = machine('agent-ends'), mends = ends.place('run', { PAUSES: '1', AGENT_ENDS: '1', RELEASE_PLACE_WAIT_S: '1' });
  assert.equal(mends.status, 0, mends.stdout + mends.stderr);
  ends.whole('an agent that ends at each start');
  assert.deepEqual(calls(ends), ['stop souls-host.service', 'stop souls-directory.service', 'start souls-directory.service', 'start souls-host.service']);

  // The new catalogue does not answer: all of it goes back, and the agent restarts on the ops/ from before.
  const dead = machine('agent-dead'), back = dead.place('run', { PAUSES: '1', DIRECTORY_DEAD: '1' });
  assert.equal(back.status, 3, back.stdout + back.stderr);
  assert.deepEqual([dead.live(), existsSync(list(dead))], [BEFORE, false]);
  assert.deepEqual(calls(dead).filter((l) => l.includes('host')), Array(2).fill('restart souls-host.service'));

  // The ops/ from before do not know the question (#9694): the agent on them refuses it, which is an answer, no warning.
  const old = machine('agent-was-old'), known = old.place('run', { PAUSES: '1', DIRECTORY_DEAD: '1', AGENT_WAS_OLD: '1', RELEASE_HOST_WAIT_S: '1' });
  assert.equal(known.status, 3, known.stdout + known.stderr);
  assert.deepEqual(calls(old).filter((l) => l.includes('host')), Array(2).fill('restart souls-host.service'));
  assert.doesNotMatch(known.stdout, /does not answer after its restart/);

  // The agent does not listen at once after its restart: the directory, which would send it a click, starts when it does.
  const slow = machine('agent-slow'), slowly = slow.place('run', { PAUSES: '1', AGENT_SLOW: '1' });
  assert.equal(slowly.status, 0, slowly.stdout + slowly.stderr);
  assert.doesNotMatch(slowly.stdout, /does not answer/);
  assert.deepEqual(slow.lines(slow.log).filter((l) => /^((stop|start|restart) |no answer)/.test(l)),
    ['stop souls-directory.service', 'restart souls-host.service', 'no answer yet', 'no answer yet', 'start souls-directory.service']);
  // Neither the agent nor the directory comes up on the new ones: said, and put back without the five minutes for a placement.
  const none = machine('agent-gone'), since = Date.now(), gone = none.place('run', { PAUSES: '1', DIRECTORY_DEAD: '1', AGENT_DEAD: '1', RELEASE_HOST_WAIT_S: '1' });
  assert.equal(gone.status, 3, gone.stdout + gone.stderr);
  assert.match(gone.stdout, /^placement: warning: souls-host\.service does not answer after its restart: New world is not placing/m);
  assert.deepEqual([none.live(), existsSync(list(none))], [BEFORE, false]);
  assert.ok(Date.now() - since < 60_000, `${Date.now() - since} ms`);

  for (const stop of [...['stop souls-directory.service', 'restart souls-host.service', 'start souls-directory.service'].map((KILL_AT) => ({ KILL_AT })), ...Array.from({ length: steps }, (_, i) => ({ STOP_AT: String(i + 1) }))]) {
    const at = JSON.stringify(stop), k = machine(`agent-${Object.values(stop)[0].replaceAll(' ', '-')}`);
    assert.equal(k.place('run', { ...late, ...stop }).signal, 'SIGKILL', at);
    assert.equal(existsSync(k.hostDown), false, `${at}: the agent runs`);
    assert.match(k.place('check').stdout, new RegExp(`^warn: release\\.placement-paused: .*no new world is made until.* release\\.sh placement ${sha} run$`, 'm'), at);
    const again = k.place('run', { PAUSES: '1' });
    assert.equal(again.status, 0, at + again.stdout + again.stderr);
    assert.match(again.stdout, /^placement: that run had stopped or paused .*souls-host\.service: started again$/m);
    k.whole(at);
    assert.equal(k.read(join(k.bucket, 'late-1')), "late-1's boot\n", at);
  }
});

test('move and placement run hold release.lock from first to last, a check does not, and a second release is refused (#9562)', () => {
  const p = placementMachine('lock'), lock = join(p.worlds, '../release.lock'), held = join(p.m, 'held.log'), shim = join(p.m, 'shim');
  p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n');
  // A machine without flock(1) (a Mac) gets its three forms from perl's.
  if (spawnSync('sh', ['-c', 'command -v flock']).status !== 0) exe(join(shim, 'flock'), `[ "$2" = -w ] && exec perl -e 'open(F, ">&=9") or exit 2; for (1 .. 50) { exit 0 if flock(F, $ARGV[0] eq "-s" ? 5 : 6); select(undef, undef, undef, 0.1) } exit 1' -- "$1"
[ "$2" = 9 ] && exec perl -e 'open(F, ">&=9") or exit 2; exit(flock(F, 6) ? 0 : 1)'
exec perl -e 'open(F, ">>", $ARGV[0]) or exit 2; exit(flock(F, 5) ? 0 : 1)' "$3"`);
  // Asked as an operator's command asks, with none of the release's own files open, from the first program each runs to the last.
  const ask = `( exec 9>&-; flock -n -s ${lock} true ) && echo free >> ${held} || echo held >> ${held}`;
  const program = (f) => writeFileSync(f, readFileSync(f, 'utf8').replace('\n', `\n${ask}\n`));
  for (const f of ['systemctl', 'curl', 'sync', 'mv'].map((n) => join(shim, n))) program(f);
  const asked = () => { const l = p.lines(held); rmSync(held, { force: true }); return l; };
  assert.equal(p.place('check').status, 0);
  assert.ok(asked().every((l) => l === 'free'), 'a check holds nothing');
  assert.equal(p.place().status, 0);
  const during = asked();
  assert.ok(during.length > 20 && during.every((l) => l === 'held'), during.join(' '));
  exe(join(p.rel, 'bin/deploy'), `${ask}\n[ "$1" != archived ] || { echo active; exit 0; }\necho "NotDeployed { why: \\"rehearsal.no-start: x\\" }"; exit 1`);
  const moved = run(['move', sha, 'awake-1'], p.env);
  assert.match(moved.stdout, /refused: release\.deploy-failed: awake-1/, moved.stdout + moved.stderr);
  assert.ok(asked().includes('held'));
  // Free again once it has ended; held by somebody else, a release changes nothing.
  const freed = () => { for (let i = 0; i < 20 && spawnSync('bash', ['-c', `flock -n -s ${lock} true`], { env: { ...process.env, ...p.env } }).status !== 0; i++) spawnSync('sleep', ['0.1']); };
  freed();
  const outside = (then) => spawnSync('bash', ['-c', `exec 9>> ${lock}; flock -n 9 || { echo busy; exit 0; }; ${then}`], { encoding: 'utf8', env: { ...process.env, ...p.env } });
  assert.equal(outside('echo free').stdout, 'free\n');
  rmSync(join(p.rel, 'moved/placement'));
  const before = { ...p.all(p.lib), ...p.all(p.etc) };
  const second = outside(`(exec 9>&-; bash ${release} placement ${sha} run)`);
  assert.equal(second.status, 3, second.stdout + second.stderr);
  assert.match(second.stdout, /^refused: release\.running: /m);
  assert.deepEqual({ ...p.all(p.lib), ...p.all(p.etc) }, before, 'nothing changed');
  // A check would empty the folder a run at work makes its templates in: it is refused too. It goes on beside a command
  // that only shares the lock, and a run is refused beside either.
  const making = join(p.lib, '.templates.next/eden-2026/half made');
  p.put(making, '');
  const check = outside(`(exec 9>&-; bash ${release} placement ${sha} check)`);
  assert.deepEqual([check.status, existsSync(making)], [3, true], check.stdout + check.stderr);
  assert.match(check.stdout, /^refused: release\.running: a release is at work here, or /m);
  const beside = (act) => spawnSync('bash', ['-c', `exec 9>> ${lock}; flock -s -w 5 9; (exec 9>&-; bash ${release} placement ${sha} ${act})`], { encoding: 'utf8', env: { ...process.env, ...p.env } });
  assert.equal(beside('check').status, 0);
  freed();
  assert.match(beside('run').stdout, /^refused: release\.running: /m);
  freed();
  // A lock that cannot be opened is said to be that.
  renameSync(lock, `${lock}.kept`); mkdirSync(lock);
  assert.match(run(['placement', sha, 'run'], p.env).stdout, /^refused: release\.lock-shut: /m);
  rmSync(lock, { recursive: true }); renameSync(`${lock}.kept`, lock);
  // Killed while a program it started hangs on: the lock is free within a second or two, though that program still runs.
  const pid = join(p.m, 'hangs.pid');
  exe(join(p.rel, 'bin/deploy'), `[ "$1" != archived ] || { echo active; exit 0; }\n${ask}\necho $$ > ${pid}; kill -9 $(cat ${pid}.run); exec sleep 60`);
  const killed = spawnSync('bash', ['-c', `echo $$ > ${pid}.run; exec bash ${release} move ${sha} awake-1 > ${p.m}/killed.log 2>&1`], { encoding: 'utf8', env: { ...process.env, RELEASE_PROBE_SERVING: '0', ...p.env } });
  assert.equal(killed.signal, 'SIGKILL', p.read(join(p.m, 'killed.log')));
  assert.deepEqual(asked().slice(-1), ['held']);
  const hangs = Number(p.read(pid));
  assert.doesNotThrow(() => process.kill(hangs, 0), 'the program still runs');
  freed();
  try { assert.equal(outside('echo free').stdout, 'free\n'); } finally { process.kill(hangs); }
});

test('placement: a run killed while new worlds are paused: a check says so with the command, and every run ends with the directory answering or refuses (#9562)', () => {
  const machine = (name) => { const p = placementMachine(name); p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n'); return p; };
  const says = (p, unit) => assert.match(p.place('check').stdout, new RegExp(`^warn: release\\.placement-paused: ${unit}\\.service does not run: no new world is made until: release\\.sh placement ${sha} run$`, 'm'));
  const clean = machine('paused-never');
  assert.doesNotMatch(clean.place('check').stdout, /placement-paused/);
  for (const KILL_AT of ['stop souls-host.service', 'stop souls-directory.service']) {
    const killed = (name) => { const p = machine(`${name}-${KILL_AT.replaceAll(' ', '-')}`); assert.equal(p.place('run', { KILL_AT }).signal, 'SIGKILL'); return p; };
    const p = killed('paused');
    says(p, 'souls-host');
    if (/directory/.test(KILL_AT)) says(p, 'souls-directory');
    const again = p.place();
    assert.equal(again.status, 0, again.stdout + again.stderr);
    assert.match(again.stdout, /^placement: that run had stopped .*souls-host\.service: started again$/m);
    p.whole(KILL_AT);
    // The rerun is refused before the renames (a template not made), or waits: what was stopped runs again all the same.
    const refused = killed('refused');
    rmSync(join(refused.rel, 'bin/templates'));
    assert.equal(refused.place().status, 3);
    refused.running('refused');
    const waits = killed('waits');
    assert.match(waits.place('run', { BUCKET_DOWN: '1' }).stdout, /placement-waits/);
    waits.running('waits');
    // An older release's run keeps no such list: a directory it left stopped is started, and must answer.
    const older = killed('older');
    rmSync(join(older.lib, '.placement.renaming'));
    const after = older.place();
    assert.equal(after.status, 0, after.stdout + after.stderr);
    older.whole('after an older release');
  }
  // The connection is lost once both run again: the next run puts everything back only with both stopped, and so does
  // one whose directory does not answer on the new catalogue.
  const lost = machine('paused-lost'), under = join(lost.m, 'under.log'), mv = join(lost.m, 'shim/mv');
  writeFileSync(mv, readFileSync(mv, 'utf8').replace('\n', `\n[ ! -e ${lost.lib}/.placement.renaming ] || { [ -e ${lost.hostDown} ] && [ -e ${lost.down} ]; } || case "$*" in *support-check*) ;; *) echo "$*" >> ${under} ;; esac\n`));
  assert.equal(lost.place('run', { KILL_AT: 'start souls-host.service' }).signal, 'SIGKILL');
  assert.equal(lost.place('run', { DIRECTORY_DEAD: '1' }).status, 3);
  assert.deepEqual(lost.live(), BEFORE);
  const back = lost.place();
  assert.equal(back.status, 0, back.stdout + back.stderr);
  lost.whole('after a lost connection');
  assert.deepEqual(lost.lines(under), [], 'nothing is renamed under a running host agent or directory');
  // No world yet: it says what it does all the same.
  const none = machine('paused-no-worlds');
  rmSync(none.worlds, { recursive: true });
  assert.match(none.place().stdout, /^warn: release\.placement-waits: /m);
  // Already done, with the directory stopped since: started; one that does not answer is refused, not passed over.
  assert.equal(clean.place().status, 0);
  for (const f of [clean.down, clean.hostDown]) writeFileSync(f, '');
  const dead = clean.place('run', { DIRECTORY_DEAD: '1' });
  assert.equal(dead.status, 3, dead.stdout + dead.stderr);
  assert.match(dead.stdout, /^refused: release\.placement-directory-unhealthy: souls-directory\.service answered 500, not 401/m);
  const done = clean.place();
  assert.equal(done.status, 0, done.stdout + done.stderr);
  assert.match(done.stdout, /^placement: already done by this release$/m);
  clean.running('already done');
  // Waiting, or with nothing of the catalogue changed, it must answer too.
  const w = machine('waits-dead');
  writeFileSync(w.down, '');
  assert.equal(w.place('run', { BUCKET_DOWN: '1', DIRECTORY_DEAD: '1' }).status, 3);
  assert.equal(existsSync(join(w.rel, 'moved/placement')), false);
});

test('placement: a template an older release left between its two renames is put back; one with no entry point anywhere is not made (#9562)', () => {
  const machine = (name) => { const p = placementMachine(name); p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n'); mkdirSync(join(p.tpl, '.aside')); return p; };
  // The state a release from before the list leaves: the template aside, none in the catalogue.
  const p = machine('older-stop');
  renameSync(join(p.tpl, 'eden-2026'), join(p.tpl, '.aside/eden-2026'));
  assert.match(p.place('check').stdout, /^placement: eden-2026: a stopped release left it only in \.aside\/: run puts it back first$/m);
  assert.equal(existsSync(join(p.tpl, 'eden-2026')), false, 'a check changes nothing');
  const ran = p.place();
  assert.equal(ran.status, 0, ran.stdout + ran.stderr);
  assert.match(ran.stdout, /^placement: eden-2026: a stopped release left it only in \.aside\/: put back, then made again below$/m);
  p.whole('after an older release was stopped');
  // One the repository does not make may have been taken out on purpose: named, never put back by itself.
  const q = machine('taken-out');
  renameSync(join(q.tpl, 'mars-camp'), join(q.tpl, '.aside/mars-camp'));
  const out = q.place();
  assert.equal(out.status, 0, out.stdout + out.stderr);
  assert.match(out.stdout, /^warn: release\.template-aside: mars-camp is in \.aside\/ and not in the catalogue/m);
  assert.equal(existsSync(join(q.tpl, 'mars-camp')), false);
  // In the catalogue with no entry point: it cannot be made again, and worldd would no longer fork it, so all of it waits.
  const e = machine('live-no-entry');
  rmSync(join(e.tpl, 'eden-2026/entry.json'));
  assert.match(e.place('check').stdout, /^placement: run would wait: eden-2026 is in the catalogue and cannot be made again without its entry point; check only, nothing changed$/m);
  const held = e.place();
  assert.equal(held.status, 0, held.stdout + held.stderr);
  assert.match(held.stdout, /^warn: release\.placement-waits: eden-2026 is in the catalogue and cannot be made again without its entry point: nothing is replaced/m);
  assert.deepEqual(e.live(), BEFORE);
  // Neither the catalogue nor .aside/ has Eden: a new one would start at 0, 0 with no bodies, so none is made.
  const n = machine('no-entry');
  rmSync(join(n.tpl, 'eden-2026'), { recursive: true });
  const bare = n.place();
  assert.equal(bare.status, 0, bare.stdout + bare.stderr);
  assert.match(bare.stdout, /^warn: release\.template-entry: eden-2026: neither the repository nor this machine's catalogue says where people arrive in it: not made$/m);
  assert.deepEqual(readdirSync(n.tpl).sort(), ['.aside', 'mars-camp']);
  assert.equal(existsSync(join(n.lib, '.eden-2026.exported')), false, 'a later release that finds one keeps it');
});

test('placement: switching back to a release from before #9562 finds the templates it needs, and its own November Eden when that is put back (#9562)', () => {
  const p = placementMachine('switch-back');
  p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n');
  assert.equal(p.place().status, 0);
  p.whole('this release');
  // The older release, staged: its worldd forks only `pins old`; it carries no facts of Eden and no ops. OLDER_RELEASE_SH
  // runs its own release.sh (a checkout of its tag), as its release does; without it, this one.
  const older = 'b'.repeat(40), rel = join(p.rel, '..', older), before = readFileSync(join(p.lib, '.worldd.prev')), hash = `1220${createHash('sha256').update(before).digest('hex')}`;
  cpSync(p.rel, rel, { recursive: true });
  for (const f of ['bin/ops', 'templates/eden-2026', 'moved/placement']) rmSync(join(rel, f), { recursive: true });
  const builds = join(p.worlds, '../builds'), now = readdirSync(builds).find((h) => existsSync(join(builds, h, 'worldd')));
  cpSync(join(builds, now), join(builds, hash), { recursive: true });
  writeFileSync(join(builds, hash, 'worldd'), before);
  writeFileSync(join(rel, 'manifest.json'), readFileSync(join(rel, 'manifest.json'), 'utf8').replaceAll(now, hash).replaceAll(sha, older));
  const place = () => spawnSync('bash', [process.env.OLDER_RELEASE_SH ?? release, 'placement', older, 'run'], { encoding: 'utf8', env: { ...process.env, ...p.env } });
  const asked = p.lines(p.asked).length, eden = () => ['facts.json', 'entry.json', 'bodies.json'].map((f) => p.read(join(p.tpl, 'eden-2026', f)));
  const back = place();
  assert.equal(back.status, 0, back.stdout + back.stderr);
  assert.equal(p.lines(p.asked).length, asked, 'no call of ops');
  const olds = (what) => {
    assert.equal(p.read(join(p.lib, 'worldd')), before.toString(), what);
    for (const n of ['eden-2026', 'mars-camp']) assert.match(p.read(join(p.tpl, n, 'template')), /^pins old lineage \d+$/m, `${what}: ${n} is made on that release's build, so it makes new worlds`);
  };
  olds('switched back');
  assert.deepEqual(eden(), ['{"name": "the repository\'s Eden", "things": []}', '[4000, -2500]', '{"format": "souls/bodies/1", "bodies": []}']);
  assert.equal(p.read(join(p.tpl, '.aside/eden-2026.own/template')), 'pins old lineage old\n', 'the first one is not touched');
  // With the first one put back over the catalogue's, as its release made it, that release makes the November Eden again.
  rmSync(join(p.tpl, 'eden-2026'), { recursive: true });
  cpSync(join(p.tpl, '.aside/eden-2026.own'), join(p.tpl, 'eden-2026'), { recursive: true });
  rmSync(join(rel, 'moved/placement'));
  const november = place();
  assert.equal(november.status, 0, november.stdout + november.stderr);
  olds('with the first one put back');
  assert.deepEqual(eden(), ['{"name": "eden-2026, November"}', '[4000, -2500]', '{"format": "souls/bodies/1", "bodies": []}']);
});

test('placement: a release without facts of Eden and then one with them end with the files that the second alone leaves (#9562)', () => {
  const machine = (name) => { const p = placementMachine(name); p.put(join(p.etc, 'support-missing'), 'broken-folder-1\n'); return p; };
  const carried = (p) => join(p.rel, 'templates/eden-2026'), NOVEMBER = { 'facts.json': '{"name": "eden-2026, November"}', 'entry.json': '[4000, -2500]', 'bodies.json': '{"format": "souls/bodies/1", "bodies": []}', 'entries/bench.json': '{"kind": "a:bench"}' };
  const eden = (p, at = 'eden-2026') => Object.fromEntries(Object.keys(NOVEMBER).map((f) => [f, p.read(join(p.tpl, at, f))]));
  // what stays: all but the previous of each rename, which is the last release's, and each template's fresh lineage
  const stays = (p) => Object.fromEntries(Object.entries(p.all(p.lib)).filter(([f]) => !/\.prev(\/|$)/.test(f) && !/\.aside\/(eden-2026|mars-camp)\//.test(f)).map(([f, t]) => [f, t.replace(/^(pins new lineage )?\d+$/m, '$1n')]));
  const once = machine('at-once');
  assert.equal(once.place().status, 0);
  once.whole('at once');

  const p = machine('one-after-the-other');
  const facts = readFileSync(join(carried(p), 'facts.json'));
  rmSync(carried(p), { recursive: true });
  const first = p.place(), steps = p.lines(p.renames);
  assert.equal(first.status, 0, first.stdout + first.stderr);
  assert.deepEqual(p.live(), Array(5).fill('after'));
  assert.deepEqual(eden(p), NOVEMBER, 'new Eden worlds start as before, byte for byte');
  assert.deepEqual(eden(p, '.aside/eden-2026.own'), NOVEMBER);
  assert.equal(p.read(join(p.lib, '.eden-2026.exported')), null);
  const second = () => { mkdirSync(carried(p)); writeFileSync(join(carried(p), 'facts.json'), facts); rmSync(join(p.rel, 'moved/placement')); return p.place(); };
  const then = second();
  assert.equal(then.status, 0, then.stdout + then.stderr);
  p.whole('one after the other');
  assert.deepEqual(stays(p), stays(once));

  // The first, killed at each of its renames: a rerun ends as if it never had been.
  assert.ok(steps.some((l) => l.includes('eden-2026.own')) && steps.length > 6, steps.join('\n'));
  for (let n = 1; n <= steps.length; n++) {
    const k = machine(`first-stopped-${n}`);
    rmSync(carried(k), { recursive: true });
    assert.notEqual(k.place('run', { STOP_AT: String(n) }).status, 0, steps[n - 1]);
    const again = k.place();
    assert.equal(again.status, 0, again.stdout + again.stderr);
    assert.deepEqual([k.live(), eden(k), eden(k, '.aside/eden-2026.own')], [Array(5).fill('after'), NOVEMBER, NOVEMBER], steps[n - 1]);
    assert.equal(k.read(join(k.tpl, '.aside/eden-2026.own/template')), 'pins old lineage old\n', steps[n - 1]);
    k.running(steps[n - 1]);
  }
});

// #6558: the front door, from a staged release's proxy.tar (the repository's files), on a machine whose live file is
// shaped as production's before its first install: plan says which path families the live file lacks and how many world
// lines differ, and never a line of either file; the move compares (default) or installs, and only warns on a failure.
test('front-door: plan names what the live file lacks and prints no line of either file; the move compares, or installs and only warns; a rerun puts the release\'s own files back', () => {
  const t = join(dir, 'front-door'), data = join(t, 'data'), caddy = join(t, 'caddy'), lib = join(t, 'lib'), tarDir = join(t, 'proxy');
  const proxy = join(here, '../proxy');
  for (const d of [join(caddy, 'sites'), join(data, 'routes'), lib, tarDir]) mkdirSync(d, { recursive: true });
  for (const f of ['soul-game-moved.caddy', 'moved-install.sh', 'frontdoor-install.sh', 'front-paths.json', 'souls-game.caddy']) writeFileSync(join(tarDir, f), readFileSync(join(proxy, f)));
  const tar = join(t, 'proxy.tar');
  assert.equal(spawnSync('tar', ['-C', tarDir, '-cf', tar, '.'], { env: { ...process.env, COPYFILE_DISABLE: '1' } }).status, 0);
  const bytes = readFileSync(tar), h = `1220${createHash('sha256').update(bytes).digest('hex')}`;
  mkdirSync(join(data, 'worlds/builds', h), { recursive: true });
  writeFileSync(join(data, 'worlds/builds', h, 'proxy.tar'), bytes);
  const rel = join(data, 'releases', sha);
  mkdirSync(join(rel, 'moved'), { recursive: true });
  writeFileSync(join(rel, 'manifest.json'), `{"commit":"${sha}","version":"0.0.1","artifacts":[\n{"name":"proxy.tar","hash":"${h}","bytes":${bytes.length}}\n],"served":[\n]}\n`);
  // the machine's own values: the launcher's port, the proxy ranges and a world's gateway, none of which may be printed
  const secret = ['4987', '10.9.8.0', '192.0.2.0', '7431'];
  const live = 'https://soul.game {\n  handle_path /s/* {\n    header X-Souls-System v2\n    reverse_proxy localhost:7320\n  }\n  handle {\n    reverse_proxy 127.0.0.1:4987 {\n      trusted_proxies 10.9.8.0/24 192.0.2.0/24\n    }\n  }\n}\n';
  const livePath = join(caddy, 'sites/soul-game.caddy'), routes = join(data, 'routes/worlds.json');
  writeFileSync(livePath, live);
  // #4972: the older name's site, already the release's (its own lines are below)
  const oldPath = join(caddy, 'sites/souls-game.caddy');
  writeFileSync(oldPath, readFileSync(join(proxy, 'souls-game.caddy')));
  const table = (worlds) => writeFileSync(routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds }));
  table({ eden: { gateway: 'http://127.0.0.1:7431', canonical: true } });
  // #7336: the install's own checks, which the plan runs read only, on stand-ins: a connector that answers its card (curl)
  // and a Caddy whose adapted config is the file FAKE_ADAPT (every server trusting the CDN, unless a test says not)
  const fake = join(t, 'bin'), adapt = join(t, 'adapted.json');
  exe(join(fake, 'curl'), 'exit 0');
  exe(join(fake, 'caddy'), '[ "$1" = adapt ] && cat "$FAKE_ADAPT"');
  const adapted = (trusted) => writeFileSync(adapt, JSON.stringify({ apps: { http: { servers: { srv0: { listen: [':443'], ...(trusted ? { trusted_proxies: { source: 'static', ranges: ['198.51.100.0/24'] } } : {}) } } } } }));
  adapted(true);
  const env = { RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds'), RELEASE_LIB: lib, RELEASE_CADDY_ETC: caddy, ROUTES: '/nowhere', SRC: '/nowhere', PATH: `${fake}:${process.env.PATH}`, FAKE_ADAPT: adapt };
  const rendered = join(t, 'rendered.caddy');
  const render = spawnSync('bash', [join(proxy, 'frontdoor-install.sh'), 'render', rendered], { encoding: 'utf8', env: { ...process.env, ETC: caddy, ROUTES: routes } });
  assert.equal(render.status, 0, render.stdout + render.stderr);
  /** A4: no line of either file is in what a run prints, nor any of the machine's values. */
  const printsNoLine = (out) => {
    for (const l of [...live.split('\n'), ...readFileSync(rendered, 'utf8').split('\n')].map((x) => x.trim()).filter((x) => x.length >= 8 && !/^[{}]/.test(x))) assert.ok(!out.includes(l), `prints a line of a file: ${l}`);
    for (const v of secret) assert.ok(!out.includes(v), `prints ${v}`);
  };

  const plan = run(['front-door', 'plan', sha], env);
  assert.equal(plan.status, 0, plan.stdout + plan.stderr);
  const [verdict, command, ...more] = plan.stdout.trim().split('\n');
  assert.deepEqual(more, [], plan.stdout);
  assert.match(verdict, /^front-door: differs: the live file lacks gateway \(ws creator-token creator-upload creator-edit creator-helper entries kinds uploads uploads\/1220\[0-9a-f\]\{64\}\), directory \([^)]*\/v1\/agent\/feedback [^)]*\/v1\/agent\/reports [^)]*\), connector, origin \(\/w\/<slug>\/v1\/bootstrap\); 1 world line differs$/);
  assert.equal(command, `front-door: to install it, as root, once this release's move is done: sudo bash ${lib}/proxy/frontdoor-install.sh`);
  assert.doesNotMatch(plan.stdout, /\/s\/\*/, 'the live file has the streams');
  printsNoLine(plan.stdout + plan.stderr);
  // #7336: Caddy's global options without the CDN's trust: the plan warns with the line the install itself refuses
  // with (run here as its root, on the same files), between the verdict and the command; it still exits 0
  adapted(false);
  const untrusted = run(['front-door', 'plan', sha], env);
  assert.equal(untrusted.status, 0, untrusted.stdout + untrusted.stderr);
  const install = spawnSync('bash', [join(proxy, 'frontdoor-install.sh')], { encoding: 'utf8', env: { ...process.env, ...env, ETC: caddy, ROUTES: routes, SRC: join(proxy, 'soul-game-moved.caddy'), ROOT_UID: String(process.getuid()) } });
  assert.equal(install.status, 1, install.stdout + install.stderr);
  const refusal = install.stdout.trim().split('\n').at(-1);
  assert.match(refusal, /^frontdoor-install: FAILED: Caddy's global options do not trust the CDN .*; nothing was changed$/);
  assert.deepEqual(untrusted.stdout.trim().split('\n'), [verdict, `warn: release.front-door: the install would refuse: ${refusal}`, command]);
  assert.equal(readFileSync(livePath, 'utf8'), live, 'neither wrote the live file');
  printsNoLine(untrusted.stdout);
  adapted(true);
  // #7079: a live file that serves /mars-assets from a folder by hand says so, with a count and never the folder; the
  // same rule in another Caddy file is named by that file, since installing the front door leaves it
  const hand = '/srv/hand-mars-folder';
  writeFileSync(livePath, live.replace('https://soul.game {\n', `https://soul.game {\n  handle_path /mars-assets/* {\n    root * ${hand}\n    file_server\n  }\n`));
  const marsPlan = run(['front-door', 'plan', sha], env);
  assert.equal(marsPlan.status, 0, marsPlan.stdout + marsPlan.stderr);
  assert.match(marsPlan.stdout, /^front-door: differs: the live file lacks .*; 1 world line differs; the live file serves 1 folder the release's does not, with a \/mars-assets rule \(gone at install\)\nfront-door: to install it/);
  assert.ok(!marsPlan.stdout.includes(hand), marsPlan.stdout);
  writeFileSync(livePath, live);
  const other = join(caddy, 'Caddyfile');
  writeFileSync(other, `(blobs) {\n  @legacy path /mars-assets/*\n  handle @legacy {\n    root * /srv/sim-blobs/legacy\n  }\n}\nhandle_path /mars-assets/* {\n  root * ${hand}\n}\n`);
  const elsewhere = run(['front-door', 'plan', sha], env);
  assert.match(elsewhere.stdout, /^front-door: differs: the live file lacks .*; 1 world line differs\nfront-door: Caddyfile also serves \/mars-assets from 1 folder no release writes: installing the front door does not change it\nfront-door: to install it/);
  assert.ok(!elsewhere.stdout.includes(hand), elsewhere.stdout);
  // the blobs folder is the release's (activate.sh restages it): no line
  writeFileSync(other, '(blobs) {\n  @legacy path /mars-assets/*\n  handle @legacy {\n    root * /srv/sim-blobs/legacy\n  }\n}\n');
  assert.doesNotMatch(run(['front-door', 'plan', sha], env).stdout, /also serves/);
  rmSync(other);
  // the release's file live: the same; a world added to the table since: only its line differs
  writeFileSync(livePath, readFileSync(rendered));
  assert.equal(run(['front-door', 'plan', sha], env).stdout, 'front-door: same\n');
  // #4972: the older name's site missing, then not the release's: a difference with the one root command; a site for
  // the name in another file Caddy imports is the line the install would refuse with, naming that file
  rmSync(oldPath);
  assert.equal(run(['front-door', 'plan', sha], env).stdout, `front-door: differs: sites/souls-game.caddy is not installed\n${command}\n`);
  writeFileSync(oldPath, '# a hand-made site\nhttps://souls.game {\n  redir https://soul.game{uri} 308\n}\n');
  assert.equal(run(['front-door', 'plan', sha], env).stdout, `front-door: differs: sites/souls-game.caddy is not this release's\n${command}\n`);
  rmSync(oldPath);
  writeFileSync(join(caddy, 'sites/hand.caddy'), 'souls.game, www.souls.game {\n  reverse_proxy 127.0.0.1:4987\n}\n');
  const taken = run(['front-door', 'plan', sha], env);
  assert.equal(taken.status, 0, taken.stdout + taken.stderr);
  assert.match(taken.stdout, /^front-door: differs: sites\/souls-game\.caddy is not installed\nwarn: release\.front-door: the install would refuse: frontdoor-install: FAILED: souls\.game already has a site in sites\/hand\.caddy .*nothing changed for it; soul\.game: .*\nfront-door: to install it/);
  printsNoLine(taken.stdout);
  rmSync(join(caddy, 'sites/hand.caddy'));
  writeFileSync(oldPath, readFileSync(join(proxy, 'souls-game.caddy')));
  table({ eden: { gateway: 'http://127.0.0.1:7431', canonical: true }, hamlet: { gateway: 'http://127.0.0.1:7432' } });
  const added = run(['front-door', 'plan', sha], env);
  assert.match(added.stdout, /^front-door: differs: the live file lacks no path family; 1 world line differs\nfront-door: to install it/);
  printsNoLine(added.stdout);
  // a table that does not render: the reason, its addresses hidden, and a plan that cannot compare exits 1
  table({ eden: { gateway: 'http://127.0.0.1:7431/x' } });
  const unknown = run(['front-door', 'plan', sha], env);
  assert.equal(unknown.status, 1, unknown.stdout + unknown.stderr);
  assert.match(unknown.stdout, /^front-door: unknown: the release's file did not render: moved-install: eden: no line: its gateway "http:\/\/<address>\/x" is not http:\/\/<host>:<port>/);
  printsNoLine(unknown.stdout);
  // #7023: a name or an IPv6 address there is hidden as well
  for (const gateway of ['http://worlds-box.example.internal:7431/x', 'http://[2001:db8::5]:7431/x']) {
    table({ eden: { gateway } });
    const named = run(['front-door', 'plan', sha], env);
    assert.equal(named.status, 1, named.stdout + named.stderr);
    assert.match(named.stdout, /^front-door: unknown: the release's file did not render: moved-install: eden: no line: its gateway "http:\/\/<(host|address)>\/x" is not http:\/\/<host>:<port>/);
    for (const v of ['worlds-box', 'example.internal', '2001', 'db8', '7431']) assert.ok(!named.stdout.includes(v), `prints ${v}: ${named.stdout}`);
  }
  table({ eden: { gateway: 'http://127.0.0.1:7431', canonical: true } });
  writeFileSync(livePath, live);

  // The move, compare (the default): the release's files at $LIB/proxy, the verdict, and the one root command
  const compared = run(['front-door', 'move', sha], env);
  assert.equal(compared.status, 0, compared.stdout + compared.stderr);
  assert.match(compared.stdout, /^move: the front door's files are 1220[0-9a-f]{12}… \(\S+\/lib\/proxy\)\nfront-door: differs: the live file lacks .*connector.*; 1 world line differs\nfront-door: to install it, as root, once this release's move is done: sudo bash \S+\/lib\/proxy\/frontdoor-install\.sh\n$/);
  printsNoLine(compared.stdout);
  assert.equal(readFileSync(livePath, 'utf8'), live);
  for (const f of ['soul-game-moved.caddy', 'moved-install.sh', 'frontdoor-install.sh', 'front-paths.json']) assert.equal(readFileSync(join(lib, 'proxy', f), 'utf8'), readFileSync(join(proxy, f), 'utf8'), f);
  // install, refused by the script's first check (not root here): a warning with its last line; the move still ends 0
  const refused = run(['front-door', 'move', sha], { ...env, RELEASE_FRONT_DOOR: 'install' });
  assert.equal(refused.status, 0, refused.stdout + refused.stderr);
  assert.match(refused.stdout, /^move: the front door's files are already this release's\nmove: the front door: frontdoor-install\.sh \(about a minute\) …\nwarn: release\.front-door: FAILED: run it as root: sudo bash \S+\/lib\/proxy\/frontdoor-install\.sh; nothing was changed\nmove: the front door is not this release's/);
  assert.equal(readFileSync(livePath, 'utf8'), live);
  assert.equal(existsSync(join(rel, 'moved/front-door')), false);
  assert.equal(statSync(join(rel, 'front-door.out')).mode & 0o777, 0o600);
  // #7023: a mistyped choice compares, and says so
  const odd = run(['front-door', 'move', sha], { ...env, RELEASE_FRONT_DOOR: 'yes' });
  assert.equal(odd.status, 0);
  assert.match(odd.stdout, /warn: release\.front-door: RELEASE_FRONT_DOOR is 'yes', not install or compare: compared, nothing installed\nfront-door: differs: .*\nfront-door: to install it/);
  assert.equal(readFileSync(livePath, 'utf8'), live);

  // #7023: a later release's move puts its own files at $LIB/proxy; a rerun of this release's move puts this one's back
  // (what its install would run), and a second rerun leaves them
  const later = 'b'.repeat(40), laterDir = join(t, 'proxy-later'), laterTar = join(t, 'proxy-later.tar');
  mkdirSync(laterDir);
  for (const f of ['moved-install.sh', 'frontdoor-install.sh', 'front-paths.json']) writeFileSync(join(laterDir, f), readFileSync(join(proxy, f)));
  writeFileSync(join(laterDir, 'soul-game-moved.caddy'), `# a later release's front door\n${readFileSync(join(proxy, 'soul-game-moved.caddy'), 'utf8')}`);
  assert.equal(spawnSync('tar', ['-C', laterDir, '-cf', laterTar, '.'], { env: { ...process.env, COPYFILE_DISABLE: '1' } }).status, 0);
  const laterBytes = readFileSync(laterTar), lh = `1220${createHash('sha256').update(laterBytes).digest('hex')}`;
  mkdirSync(join(data, 'worlds/builds', lh), { recursive: true });
  writeFileSync(join(data, 'worlds/builds', lh, 'proxy.tar'), laterBytes);
  mkdirSync(join(data, 'releases', later, 'moved'), { recursive: true });
  writeFileSync(join(data, 'releases', later, 'manifest.json'), `{"commit":"${later}","version":"0.0.2","artifacts":[\n{"name":"proxy.tar","hash":"${lh}","bytes":${laterBytes.length}}\n],"served":[\n]}\n`);
  const caddyFile = () => readFileSync(join(lib, 'proxy/soul-game-moved.caddy'), 'utf8');
  assert.match(run(['front-door', 'move', later], env).stdout, /^move: the front door's files are 1220/);
  assert.match(caddyFile(), /^# a later release's front door/);
  const back = run(['front-door', 'move', sha], env);
  assert.match(back.stdout, new RegExp(`^move: the front door's files are ${h.slice(0, 16)}…`));
  assert.equal(caddyFile(), readFileSync(join(proxy, 'soul-game-moved.caddy'), 'utf8'));
  assert.match(run(['front-door', 'move', sha], env).stdout, /^move: the front door's files are already this release's\n/);

  // #7023: a proxy.tar that does not unpack: the plan says so, exits 1 and leaves no folder behind
  const scratch = join(t, 'scratch');
  mkdirSync(scratch);
  writeFileSync(join(data, 'worlds/builds', lh, 'proxy.tar'), 'not a tar');
  const broken = run(['front-door', 'plan', later], { ...env, TMPDIR: scratch });
  assert.equal(broken.status, 1, broken.stdout + broken.stderr);
  assert.match(broken.stdout, /^front-door: unknown: the release's proxy\.tar did not unpack \(above\)$/m);
  assert.deepEqual(readdirSync(scratch), []);

  // remote: the choice goes with the command to the machine
  const ssh = join(t, 'ssh');
  exe(ssh, 'echo "$2"');
  const sent = run(['remote', 'front-door', 'plan', sha], { RELEASE_TARGET: 'machine', RELEASE_SSH: ssh, RELEASE_FRONT_DOOR: 'install' });
  assert.equal(sent.stdout, `RELEASE_LOG=public RELEASE_FRONT_DOOR=install bash -s -- front-door plan ${sha} \n`);
  // #7023: anything else warns and compares; it never stops the move before anything moves
  const maybe = run(['remote', 'move', sha], { RELEASE_TARGET: 'machine', RELEASE_SSH: ssh, RELEASE_FRONT_DOOR: 'maybe' });
  assert.equal(maybe.status, 0, maybe.stdout + maybe.stderr);
  assert.equal(maybe.stdout, `RELEASE_LOG=public RELEASE_FRONT_DOOR=compare bash -s -- move ${sha} \n`);
  assert.match(maybe.stderr, /warn: release\.front-door: RELEASE_FRONT_DOOR is 'maybe', not install or compare: compare/);
});

test('the release log: every command `remote` runs prints no world, folder, host, address or port of the machine; the names are in a file there', () => {
  const m = join(dir, 'log'), data = join(m, 'data'), root = join(data, 'worlds'), etc = join(m, 'etc'), rel = join(data, 'releases', sha);
  const world = (c, n) => `${c.repeat(32)}-${'0123456789abcdef'.repeat(2)}-${n}`;
  const worlds = [world('a', 1), world('b', 1), world('c', 2), world('d', 1), world('e', 1)], own = 'a-world-by-name';
  const hash = (c) => `1220${c.repeat(64)}`;
  for (const w of [...worlds, own]) mkdirSync(join(root, 'worlds', w), { recursive: true });
  mkdirSync(join(rel, 'moved'), { recursive: true });
  mkdirSync(etc, { recursive: true });
  writeFileSync(join(rel, 'manifest.json'), `{"commit":"${sha}","version":"0.143.1","files":[]}\n`
    + ['worldd', 'gatewayd', 'page.tar', 'client.tar'].map((n, i) => `{"name":"${n}","hash":"${hash(String(i + 1))}","bytes":1}\n`).join(''));
  // The programs it calls name the machine too: a world, its folder, an address, a host and a port, on both streams.
  exe(join(rel, 'bin/deploy'), [
    '[ "$1" != archived ] || { echo active; exit 0; }',
    'echo "$1: pinned in $WORLDS_ROOT/worlds/$1, asked at 10.1.2.3:7411, [fe80::12]:7411 and node-7.example.net:7412 or box.lan"',
    'echo "$1 answered on localhost:7413, port 7414, /srv/other/$1.sock" >&2',
    // with the last a refused copy said (#9726), which may hold a world's words: in the timeline and as it ends
    `why='rehearsal.no-start: x (the copy said: worldd: kind "moss lantern" (left out) / b / it reads "good night")'`,
    'case $1 in b*|c*) echo "  120466 ms  rehearsal failed: $why"; echo "NotDeployed { why: \\"$why\\" }"; exit 1 ;; esac',
    'echo Kept',
  ].join('\n'));
  // ssh: its own words (an address) on stderr, then the command as the machine's shell runs it
  const ssh = join(m, 'ssh');
  exe(ssh, 'echo "ssh: a slow answer from 10.9.8.7 port 7499" >&2; shift; exec bash -c "$*"');
  const env = { RELEASE_DATA: data, WORLDS_ROOT: root, RELEASE_ETC: etc, RELEASE_LIB: join(m, 'lib'), RELEASE_TARGET: 'machine', RELEASE_SSH: ssh };
  const facts = [/[0-9a-f]{32}-[0-9a-f]{32}/, /(?<![0-9a-f])[0-9a-f]{32}(?![0-9a-f])/, new RegExp(own), new RegExp(m.replaceAll('.', '\\.')),
    /\/(var|etc|srv|tmp|private|home|usr)\//, /\d+\.\d+\.\d+\.\d+/, /fe80/, /example\.net/, /box\.lan/, /74\d\d/, /moss lantern|left out|good night/];
  const clean = (r, what) => { for (const f of facts) assert.doesNotMatch(r.stdout + r.stderr, f, what); };

  // A move of six worlds, two of which keep their build: counts and fixed reasons, and the command's own exit status.
  const moved = run(['remote', 'move', sha, worlds[0]], env);
  assert.equal(moved.status, 3, moved.stdout + moved.stderr);
  clean(moved, 'move');
  assert.match(moved.stdout, /^move: aaaaaaaaaaaa: worldd 1220111111111111…, canary \[world\], then 6 worlds in all$/m);
  assert.match(moved.stdout, /^move: \[world\] keeps its build: its rehearsal failed; the other worlds move/m);
  const why = 'rehearsal.no-start: x (what the copy said is kept on the machine)';
  assert.ok(moved.stdout.includes(`rehearsal failed: ${why}`) && moved.stdout.includes(`NotDeployed { why: "${why}" }`), moved.stdout);
  assert.match(moved.stdout, /^refused: release\.deploy-failed: \[2 worlds\] kept their build \(refused before their pin, each named above\); every other world moved$/m);
  assert.match(moved.stdout, /release-log\.txt on the machine$/m);
  // The names, for whoever is on the machine.
  const kept = join(etc, 'release-log.txt');
  assert.equal(statSync(kept).mode & 0o777, 0o600);
  assert.match(readFileSync(kept, 'utf8'), new RegExp(`^move: ${worlds[1]} keeps its build: its rehearsal failed`, 'm'));
  assert.match(readFileSync(kept, 'utf8'), new RegExp(`${own} answered on localhost:7413`));
  assert.match(readFileSync(kept, 'utf8'), /NotDeployed \{ why: "rehearsal\.no-start: x \(the copy said: worldd: kind "moss lantern" .* it reads "good night"\)" \}/);

  // Any other command, whatever it ends as: the next adds to the file, and an unknown world's refusal names none.
  for (const args of [['verify', sha], ['entries', 'plan', sha], ['mailbox', 'plan'], ['inbox', 'plan'], ['eden-alias', 'plan'], ['bodies', 'worlds', join(m, 'none.tar')],
    ['stream', 'binding'], ['front-door', 'plan', sha], ['placement', sha, 'check'], ['news', sha, '0.1', 'https://example.net/x', '2026-01-01'],
    ['rollback', hash('1'), hash('2'), worlds[0]], ['rollback', 'check', hash('1'), hash('2'), worlds[0]], ['move', sha, world('f', 9)], ['reseed', sha, 'check'], ['reseed-undo', '20260101T000000Z', 'check']]) clean(run(['remote', ...args], env), args.join(' '));
  assert.match(readFileSync(kept, 'utf8'), /keeps its build[\s\S]*release\.no-such-world: ffff/);
  // The bundle's stage: its own way to the machine.
  const bundle = join(m, 'bundle');
  mkdirSync(bundle);
  writeFileSync(join(bundle, 'manifest.json'), '{}\n');
  writeFileSync(join(bundle, 'release.sh'), readFileSync(release));
  clean(run(['remote', 'stage', bundle], env), 'stage');

  // Lines about worlds that then read the same are one, with its count; what a person needs is left: hashes, times,
  // versions, a page's paths, the workflow's own markers and the front door's install command.
  const said = join(m, 'said');
  const lines = [...worlds.map((w) => `move: ${w} is asleep`), `verify: ${hash('9')} at 12:34:56 for 0.143.1`, `now: ${worlds[0]} ${worlds[1]}, ${worlds[2]}`,
    `gateways: ${etc}/gateways/${worlds[0]}.env`, 'the live file lacks /v1/config, /api/x', 'reseed: label 20260101T000000Z', 'supervisor::deploy ended',
    'front-door: to install it, as root, once this release\'s move is done: sudo bash /usr/local/lib/souls/proxy/frontdoor-install.sh'];
  writeFileSync(said, `${lines.join('\n')}\n`);
  exe(join(m, 'say'), `cat ${said}`);
  assert.equal(run(['remote', 'move', sha], { ...env, RELEASE_SSH: join(m, 'say') }).stdout, ['move: [world] is asleep (5 worlds)', lines[5], 'now: [3 worlds]',
    'gateways: [world].env', ...lines.slice(8), ''].join('\n'));

  // The workflows reach the machine's release only through `remote`.
  for (const f of ['release-v2.yml', 'rollback-v2.yml']) {
    const steps = readFileSync(join(here, '../../../../.github/workflows', f), 'utf8').split('\n').filter((l) => !/^\s*#/.test(l));
    for (const l of steps) assert.doesNotMatch(l, /^\s*(run:\s*)?(ssh|scp|rsync)\s/, `${f}: ${l.trim()}`);
    for (const l of steps.filter((s) => /bash \S*release\.sh /.test(s))) assert.match(l, /release\.sh (remote|checks|bundle|publish)\b/, `${f}: ${l.trim()}`);
  }
});
