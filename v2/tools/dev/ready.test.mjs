// What a local world lacks is said, then fetched (ready.mjs, #9473): a made-up kit in the real kit's form
// (tools/kit/pack.mjs), published by a file server on loopback, with stand-ins for the programs, caddy and cargo. No
// test asks any address but loopback, and none builds.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, before, test } from 'node:test';
import { hostPlatform, pack, PROGRAMS, readProtocol } from '../../../tools/kit/pack.mjs';
import { engineBuild, engineTrees } from './engine-build.mjs';
import { withZone, zoneHere } from './zone.mjs';
import { CADDY, caddyFor, fetchCaddy, fetchKit, get, look, newEnough, words } from './ready.mjs';

const REPO = join(import.meta.dirname, '../../..'), READY = join(import.meta.dirname, 'ready.mjs'), RUN = join(import.meta.dirname, 'run.sh');
const root = mkdtempSync(join(tmpdir(), 'ready-')), www = join(root, 'www'), asked = join(root, 'asked'), VERSION = `${readProtocol()}.7`, OTHER = 'plan9-mips';
let server, from;
const put = (file, text, mode) => { mkdirSync(dirname(file), { recursive: true }); writeFileSync(file, text, { mode }); return file; };
const script = (file, body) => put(file, `#!/bin/sh\n${body}\n`, 0o755);
const git = (cwd, ...a) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t.invalid', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', ...a], { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
const requests = () => (existsSync(asked) ? readFileSync(asked, 'utf8').split('\n').filter(Boolean) : []);
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** A clone with a v2/, a content/ and the client's pin; its shared builds are its own `.local/engine-builds`. */
function checkout(name) {
  const dir = join(root, name);
  put(join(dir, 'v2/crates/a.rs'), 'fn a() {}\n'); put(join(dir, 'v2/.gitignore'), '/target/\n/web/node_modules/\n'); put(join(dir, 'content/move.json'), '{}\n'); put(join(dir, '.gitignore'), '.local/\n');
  mkdirSync(join(dir, 'v2/client')); cpSync(join(REPO, 'v2/client/release.json'), join(dir, 'v2/client/release.json'));
  git(dir, 'init', '-q'); git(dir, 'add', '-A'); git(dir, 'commit', '-qm', 'one');
  return dir;
}
/** Publishes a made-up kit of `co`'s commit as the site does: its tag, kit.json, the tarball and its hash. */
async function publishKit(co, { version = VERSION, platform = hostPlatform(), sources, starts = true, commit = git(co, 'rev-parse', 'HEAD') } = {}) {
  const bin = join(root, `bin-${version}-${platform}`), pkg = join(root, 'pkg'), at = join(www, `releases/download/kit-${version}`);
  for (const p of PROGRAMS) script(join(bin, p), p === 'worldd' && starts !== true ? starts || 'echo "version GLIBC_9.99 not found" >&2; exit 1' : `echo "${p} of kit ${version}"`);
  put(join(pkg, 'replica.js'), 'export function initSync({ module }) { new WebAssembly.Module(module); }\n'); put(join(pkg, 'replica_bg.wasm'), Buffer.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]));
  await pack({ version, commit, bin, pkg, out: at, platform });
  if (sources) { const f = join(at, 'kit.json'); writeFileSync(f, JSON.stringify({ ...JSON.parse(readFileSync(f, 'utf8')), sources })); }
  put(join(www, 'info/refs'), `${git(co, 'rev-parse', 'HEAD')}\trefs/heads/main\n${'1'.repeat(40)}\trefs/tags/kit-${readProtocol()}.6\n${commit}\trefs/tags/kit-${version}\n`);
  return at;
}
const PATH_WITH = (dir) => `${dir}:${process.env.PATH}`;
/** An environment whose PATH has stand-ins first: a caddy that says `caddy`, a cargo and a cc nobody should call. */
function env(name, { caddy = 'v2.10.0 h1:x', bare = false, ...more } = {}) {
  const bin = join(root, `path-${name}`);
  mkdirSync(bin, { recursive: true });
  if (caddy) script(join(bin, 'caddy'), `echo "${caddy}"`);
  if (!bare) for (const c of ['cargo', 'cc']) script(join(bin, c), 'exit 99');
  else for (const c of ['node', 'git', 'tar', 'gzip', 'sh', 'bash', 'sed', 'dirname', 'cat', 'echo']) script(join(bin, c), `exec "${execFileSync('sh', ['-c', `command -v ${c}`], { encoding: 'utf8' }).trim().replace(/^echo$/, '/bin/echo')}" "$@"`);
  return { PATH: bare ? bin : PATH_WITH(bin), HOME: root, SOULS_KITS: from, ...more };
}
const ready = (co, e, ...args) => spawnSync(process.execPath, [READY, '--checkout', co, ...args], { encoding: 'utf8', env: e });
const never = () => { throw new Error('nothing may be built'); };

before(async () => {
  for (const k of ['SOULS_ENGINE_BUILDS', 'CARGO_TARGET_DIR', 'CARGO_BUILD_BUILD_DIR', 'CI', 'CADDY', 'V2_BIN', 'V2_REPLICA_PKG', 'V2_WEB']) delete process.env[k];
  mkdirSync(www);
  // a process of its own: what is tested waits for git, which waits for this
  server = spawn(process.execPath, ['-e', `const { appendFileSync, readFileSync } = require('node:fs');
    require('node:http').createServer((q, r) => { const p = new URL(q.url, 'http://x').pathname; appendFileSync(process.argv[2], q.method + ' ' + p + '\\n');
      if (p.endsWith('/half')) { r.writeHead(200, { 'content-length': 3e6 }); r.write(Buffer.alloc(15e5)); return setTimeout(() => r.destroy(), 200); }
      let b; try { b = readFileSync(process.argv[1] + p); } catch { r.writeHead(404); return r.end(); }
      r.writeHead(200, { 'content-length': b.length }); r.end(q.method === 'HEAD' ? undefined : b); }).listen(0, '127.0.0.1', function () { console.log(this.address().port); });`, www, asked], { stdio: ['ignore', 'pipe', 'inherit'] });
  from = `http://127.0.0.1:${await new Promise((ok, no) => { server.stdout.once('data', (d) => ok(String(d).trim())); server.once('exit', () => no(new Error('no file server'))); })}`;
});
after(() => { server?.kill(); rmSync(root, { recursive: true, force: true }); });

test('a kit built from these sources is said with its size, fetched once, and nothing is built', async () => {
  const co = checkout('match'), at = await publishKit(co), e = env('match'), size = readFileSync(join(at, `souls-kit-${VERSION}.tar.gz`)).length;
  const plan = ready(co, e, '--plan');
  assert.equal(plan.status, 0, plan.stderr);
  assert.match(plan.stdout, new RegExp(`fetches {2}the engine's programs, kit ${VERSION.replace('.', '\\.')}, built from these same sources: ${(size / 1e6).toFixed(1)} MB`));
  assert.match(plan.stdout, /builds {3}nothing of the engine/);
  assert.ok(!existsSync(join(co, '.local')), 'the plan writes nothing');
  assert.ok(!requests().some((r) => r.startsWith('GET') && r.endsWith('.tar.gz')), 'and downloads no kit');
  const first = ready(co, e);
  assert.equal(first.status, 0, first.stderr);
  assert.equal(first.stdout, 'CADDY=caddy\n');
  assert.ok(first.stderr.indexOf('fetches  the engine') < first.stderr.indexOf('the engine\'s programs are here'), 'said, then fetched');
  const built = engineBuild({ checkout: co, compile: never });
  assert.equal(built.built, false);
  assert.equal(spawnSync(join(built.bin, 'worldd'), { encoding: 'utf8' }).stdout, `worldd of kit ${VERSION}\n`);
  assert.ok(existsSync(join(built.pkg, 'replica_bg.wasm')));
  assert.deepEqual(readdirSync(join(co, '.local/engine-builds')), [built.key], 'no scratch folder is left');
  assert.equal(JSON.parse(readFileSync(join(built.shared, 'key.json'), 'utf8')).kit, VERSION);
  // the second start asks nothing of anybody
  const before = requests().length, second = ready(co, { ...e, SOULS_KITS: 'http://127.0.0.1:1' });
  assert.equal(second.status, 0, second.stderr);
  assert.doesNotMatch(second.stderr, /engine's programs, kit/);
  assert.match(second.stderr, /builds {3}nothing of the engine/);
  assert.equal(requests().length, before);
});

test('a changed file is built, said without asking for kits; a committed change finds none', async () => {
  const co = checkout('changed'); await publishKit(co);
  writeFileSync(join(co, 'v2/crates/a.rs'), 'fn a() { 1; }\n');
  const before = requests().length, edited = await look({ checkout: co, env: env('changed'), from });
  assert.match(words(edited).join('\n'), /builds {3}the engine, 4 to 14 minutes .*: 1 file in v2\/ or content\/ changed since the last commit/);
  assert.deepEqual([edited.stops, requests().length], [[], before]);
  git(co, 'commit', '-qam', 'two');
  const committed = await look({ checkout: co, env: env('changed'), from });
  assert.match(committed.engine.build, new RegExp(`^no published programs were built from these sources \\(the newest, kit ${VERSION}, are of other ones\\); to start without a build, clone the newest release: git clone --depth 1 --branch v<its number> ${from}$`));
  assert.ok(!requests().slice(before).some((r) => r.startsWith('GET') && r.endsWith('.tar.gz')));
  const elsewhere = await look({ checkout: co, env: env('changed'), from, host: OTHER });
  assert.equal(elsewhere.engine.build, `no published programs were built from these sources (the newest, kit ${VERSION}, are for ${hostPlatform()}, none for this machine (${OTHER}))`, 'no advice that would not help there');
});

test('an add-on of one\'s own in the sources of a release builds nothing, loose or committed; a shipped one that was changed does', async () => {
  const co = checkout('addon'), rule = (name, text) => put(join(co, 'v2/addons', name, 'rule.rs'), text), at = () => look({ checkout: co, env: env('addon'), from });
  rule('evening-rain', '// rain\n'); git(co, 'add', '-A'); git(co, 'commit', '-qm', 'shipped'); git(co, 'tag', 'v0.202');
  await publishKit(co);
  rule('sunday-storm', '// storm\n');
  assert.equal((await at()).engine.kit?.version, VERSION, 'loose');
  git(co, 'switch', '-qc', 'mine'); git(co, 'add', '-A'); git(co, 'commit', '-qm', 'mine');
  assert.equal((await at()).engine.kit?.version, VERSION, 'committed on a branch');
  rule('evening-rain', '// more rain\n');
  assert.match((await at()).engine.build, /^1 file in v2\/ or content\/ changed since the last commit$/, 'and only the shipped one is counted');
});

test('a clone that does not hold the kit\'s commit goes by the sources its kit.json names', async () => {
  const co = checkout('shallow'), trees = engineTrees(co), other = '2'.repeat(40);
  await publishKit(co, { commit: other });
  assert.match((await look({ checkout: co, env: env('shallow'), from })).engine.build, /no published programs/, 'a kit that names none is not guessed at');
  await publishKit(co, { commit: other, sources: trees });
  assert.equal((await look({ checkout: co, env: env('shallow'), from })).engine.kit?.version, VERSION);
  await publishKit(co, { commit: other, sources: { ...trees, content: other } });
  assert.match((await look({ checkout: co, env: env('shallow'), from })).engine.build, /no published programs/);
});

test('a machine the kit has no programs for builds and is told so; with its file beside the kit it fetches both', async () => {
  const co = checkout('platform'), at = await publishKit(co), plan = await look({ checkout: co, env: env('platform'), from, host: OTHER });
  assert.equal(plan.engine.build, `kit ${VERSION} is built from these sources and has programs for ${hostPlatform()}, none for this machine (${OTHER})`);
  const bin = join(root, 'extra'), tar = join(at, `souls-kit-${VERSION}-${OTHER}.tar.gz`);
  for (const p of PROGRAMS) script(join(bin, 'bin', OTHER, p), `echo "${p} for ${OTHER}"`);
  execFileSync('tar', ['-czf', tar, '-C', bin, 'bin']);
  put(join(at, `souls-kit-${VERSION}-${OTHER}.sha256`), `${sha256(readFileSync(tar))}  ${VERSION}\n`);
  const need = await look({ checkout: co, env: env('platform'), from, host: OTHER }), { engine } = need;
  assert.equal(engine.kit.files.length, 2);
  assert.match(words(need).join('\n'), /built from these same sources: \d+\.\d MB\n/, 'no size unpacked: the kit does not list the second file\'s');
  await fetchKit(engine.kit, { ...engine, host: OTHER });
  const built = engineBuild({ checkout: co, compile: never });
  assert.equal(spawnSync(join(built.bin, 'gatewayd'), { encoding: 'utf8' }).stdout, `gatewayd for ${OTHER}\n`);
});

test('a kit whose bytes are not the published ones is thrown away, and the engine is built, with the reason', async () => {
  const co = checkout('broken'), at = await publishKit(co), tar = join(at, `souls-kit-${VERSION}.tar.gz`), bytes = readFileSync(tar);
  bytes[bytes.length >> 1] ^= 1; writeFileSync(tar, bytes);
  const r = ready(co, env('broken'));
  assert.deepEqual([r.status, r.stdout], [0, 'CADDY=caddy\n'], r.stderr);
  assert.match(r.stderr, /run\.sh: the engine is built after all, 4 to 14 minutes .*: souls-kit-\d+\.7\.tar\.gz did not arrive as it was published \(its sha256 is [0-9a-f]{12}…, the published one [0-9a-f]{12}…\) and is thrown away\n/);
  assert.deepEqual(readdirSync(join(co, '.local/engine-builds')), [], 'nothing of it is kept');
  assert.throws(() => engineBuild({ checkout: co, compile: never }), /nothing may be built/, 'engine-build builds');
});

test('a kit whose own list does not fit its files, or its tag, is refused', async () => {
  const co = checkout('list'), at = await publishKit(co), { engine } = await look({ checkout: co, env: env('list'), from }), dir = join(root, 'repack');
  mkdirSync(dir); execFileSync('tar', ['-xzf', join(at, `souls-kit-${VERSION}.tar.gz`), '-C', dir]);
  const again = () => { const tar = join(at, `souls-kit-${VERSION}.tar.gz`); execFileSync('tar', ['-czf', tar, '-C', dir, 'kit.json', 'lib', 'bin', 'share']); writeFileSync(join(at, `souls-kit-${VERSION}.sha256`), `${sha256(readFileSync(tar))}  x\n`); };
  script(join(dir, 'bin', hostPlatform(), 'gatewayd'), 'echo another'); again();
  await assert.rejects(fetchKit(engine.kit, engine), /is not whole: bin\/[^:]+\/gatewayd: not the bytes kit\.json names$/);
  await assert.rejects(fetchKit({ ...engine.kit, commit: '3'.repeat(40) }, engine), /says it is \d+\.7 of another commit/);
  assert.deepEqual(readdirSync(join(co, '.local/engine-builds')), []);
});

test('programs that do not start here are not used: the machine\'s own words are in the reason', async () => {
  const co = checkout('old-system'); await publishKit(co, { starts: false });
  const { engine } = await look({ checkout: co, env: env('old-system'), from });
  await assert.rejects(fetchKit(engine.kit, engine), /do not start on this machine \(version GLIBC_9\.99 not found\)/);
  await publishKit(co, { starts: 'kill -9 $$' });   // what macOS does with a program it does not let run
  await assert.rejects(fetchKit(engine.kit, engine), /do not start on this machine \(the system ended worldd: SIGKILL\)/);
  assert.deepEqual(readdirSync(join(co, '.local/engine-builds')), []);
});

test('without a network it builds and says why; without Rust too it stops before anything begins', async () => {
  const co = checkout('offline'), nowhere = 'http://127.0.0.1:1';
  const r = ready(co, env('offline', { SOULS_KITS: nowhere }));
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stderr, /builds {3}the engine, .*: the list of published kits was not reached: .*127\.0\.0\.1/);
  const bare = ready(co, env('offline-bare', { bare: true, SOULS_KITS: nowhere }));
  assert.deepEqual([bare.status, bare.stdout], [1, '']);
  assert.match(bare.stderr, /stops {4}a build needs Rust \(https:\/\/rustup\.rs\) and a C compiler, not found on PATH\nrun\.sh: it stops here, before anything is fetched or built\n$/);
  assert.equal(ready(co, env('offline-bare', { bare: true, SOULS_KITS: nowhere }), '--plan').status, 1);
  assert.ok(!existsSync(join(co, '.local')));
});

test('a download that breaks off is told from an address that is not reached; without caddy the way out is named', async () => {
  await assert.rejects(get(`${from}/half`), /^Error: the download from 127\.0\.0\.1:\d+ broke off after 1\.5 MB: /);
  await assert.rejects(get('http://127.0.0.1:1/half'), /^Error: 127\.0\.0\.1:1 was not reached: /);
  const none = { fetch: { name: 'half', sha512: '' }, dir: join(root, 'half/caddy'), path: join(root, 'half/caddy/caddy') };
  await assert.rejects(fetchCaddy(none, { version: '2.10.0', oldest: '2.10', from }), /^Error: caddy 2\.10\.0 was not fetched: the download .*; one of your own on PATH, 2\.10 or newer, does too$/);
  assert.deepEqual(readdirSync(join(root, 'half')), []);
});

test('--page asks for all a person installs, before anything is fetched: the packages and the page\'s own pictures', async () => {
  const co = checkout('page'); await publishKit(co);
  const plan = () => ready(co, env('page'), '--page', '--plan'), stop = (r) => r.stdout.split('\n').filter((l) => l.startsWith('  stops')).join();
  const both = plan();
  assert.equal(both.status, 1);
  assert.match(stop(both), /pnpm install --frozen-lockfile.*; and .*pnpm assets:pull/);
  mkdirSync(join(co, 'apps/web/node_modules/vite'), { recursive: true }); put(join(co, 'tools/assets/pull.mjs'), 'process.exit(1);\n');
  const pictures = plan();
  assert.equal(pictures.status, 1);
  assert.match(stop(pictures), /the page's own pictures .*pnpm assets:pull/); assert.doesNotMatch(stop(pictures), /pnpm install/);
  writeFileSync(join(co, 'tools/assets/pull.mjs'), 'process.exit(0);\n');
  const none = plan();
  assert.deepEqual([none.status, stop(none)], [0, '']);
});

test('which caddy: a new enough one is used, an old one is named and left alone, the pinned one is fetched once', async () => {
  for (const [v, ok] of [['2.6.2', false], ['2.9.1', false], ['1.0.5', false], ['2.10.0', true], ['2.11.9', true], ['3.0.0', true], ['', true]]) assert.equal(newEnough(v), ok, v);
  assert.match(readFileSync(join(REPO, '.github/scripts/install-caddy.sh'), 'utf8'), new RegExp(`CADDY_VERSION:-${CADDY.version.replaceAll('.', '\\.')}\\}`), 'the version the checks here use');
  const builds = () => join(root, 'caddies/engine-builds'), made = join(root, 'caddy-made'), saved = process.env.PATH;
  script(join(made, 'caddy'), 'echo v2.10.0'); execFileSync('tar', ['-czf', join(www, 'caddy.tar.gz'), '-C', made, 'caddy']);
  const bytes = readFileSync(join(www, 'caddy.tar.gz')), file = { name: 'caddy.tar.gz', bytes: bytes.length, sha512: createHash('sha512').update(bytes).digest('hex') };
  const pinned = { version: '2.10.0', oldest: '2.10', from, files: { [hostPlatform()]: file } }, of = (e, p = pinned) => { process.env.PATH = e.PATH; try { return caddyFor({ env: e, builds, pinned: p }); } finally { process.env.PATH = saved; } };
  assert.deepEqual(of(env('caddy-new')), { path: 'caddy' });
  const old = of(env('caddy-old', { caddy: '2.6.2' }));
  assert.equal(old.why, 'yours is 2.6.2, too old: 2.10 or newer is needed; yours stays as it is');
  await assert.rejects(fetchCaddy({ ...old, fetch: { ...file, sha512: 'x' } }, pinned), /is not the file its release published, and is thrown away/);
  assert.ok(!existsSync(old.path));
  await fetchCaddy(old, pinned);
  assert.deepEqual(of(env('caddy-old', { caddy: '2.6.2' })), { path: join(root, 'caddies/caddy-2.10.0/caddy'), why: old.why }, 'the next start has it');
  assert.match(of({ ...env('caddy-old', { caddy: '2.6.2' }), CADDY: 'caddy' }).stop, /^CADDY names caddy 2\.6\.2, too old: 2\.10 or newer is needed/);
  assert.match(caddyFor({ env: {}, builds: () => join(root, 'none/engine-builds'), pinned: { ...pinned, oldest: '99.0' }, host: OTHER }).stop ?? '', /there is none to fetch for plan9-mips/);
});

test('run.sh tells an old caddy before anything begins, and --plan does nothing', () => {
  const tmp = join(root, 'tmp'); mkdirSync(tmp);
  const e = env('run', { caddy: '2.6.2', CI: 'true', TMPDIR: tmp }), run = (more, ...args) => spawnSync('bash', [RUN, ...args], { encoding: 'utf8', env: { ...e, ...more } });
  const plan = run({}, '--copy', 'pond-village', '--plan');
  assert.match(plan.stdout, /^what this run needs on this machine/);
  if (!existsSync(join(REPO, '.local', `caddy-${CADDY.version}`))) assert.match(plan.stdout, /fetches {2}caddy 2\.10\.0: \d+\.\d MB \(yours is 2\.6\.2, too old: 2\.10 or newer is needed; yours stays as it is\)/);
  for (const args of [['--copy', 'pond-village'], ['--dir', join(tmp, 'world')]]) {
    const r = run({ CADDY: 'caddy' }, ...args);
    assert.equal(r.status, 1);
    assert.match(r.stderr, /stops {4}CADDY names caddy 2\.6\.2, too old: 2\.10 or newer is needed; without CADDY the right one is found or fetched\nrun\.sh: it stops here, before anything is fetched or built\n$/);
  }
  assert.deepEqual(readdirSync(tmp).filter((f) => f !== 'node-compile-cache'), [], 'no folder is made or left');
});

test('#11306: a new world is given its computer\'s zone, by a name the tz database has', () => {
  const zones = join(root, 'zones/zoneinfo'), link = join(root, 'localtime');
  for (const z of ['America/Los_Angeles', 'Asia/Kolkata', 'UTC']) put(join(zones, z), 'TZif2');
  symlinkSync(join(zones, 'Asia/Kolkata'), link);
  const here = (o) => zoneHere({ env: {}, link: join(root, 'none'), root: zones, says: 'Nowhere/Known', ...o });
  assert.equal(here({ env: { TZ: 'America/Los_Angeles' }, link }), 'America/Los_Angeles', 'the word before the command comes first');
  assert.equal(here({ link, says: 'Asia/Calcutta' }), 'Asia/Kolkata', 'not node\'s old name for it');
  assert.equal(here({ says: 'UTC' }), 'UTC');
  for (const TZ of ['../../etc/passwd', '/etc/passwd', 'EST5EDT,M3.2.0,M11.1.0', '']) assert.equal(here({ env: { TZ } }), null, TZ);
  assert.equal(here({}), null, 'a container with no tz database');
});

test('#11306: the zone is named in world.json, and nothing else in it changes; one that names a zone keeps it', () => {
  const text = '{"format": "souls/world/1", "name": "x", "big": 12345678901234567890}\n', given = withZone(text, 'Europe/Lisbon');
  assert.equal(given, '{"time_zone": "Europe/Lisbon", "format": "souls/world/1", "name": "x", "big": 12345678901234567890}\n');
  assert.equal(withZone(given, 'America/Los_Angeles'), given);
  // run.sh names it once: between the seed of a new world and the end of that block, which one that is there never enters
  const run = readFileSync(RUN, 'utf8'), born = run.indexOf('if [ ! -f world/world.json ]; then'), over = run.indexOf('\nfi\n', born), zone = run.indexOf('zone.mjs" world/world.json');
  assert.ok(born > 0 && run.indexOf('" seed --facts', born) < zone && zone < over && run.indexOf('zone.mjs" world/world.json', zone + 1) < 0);
});
