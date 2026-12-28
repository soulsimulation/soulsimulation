// A client update without a release (K43 #6099), client-ship.mjs: a folder made as a Souls release makes it, answered
// from by the site's real routes in a process of its own, and the switch run as on the machine, through a stand-in for
// ssh that runs the same script here. Made-up releases, so nothing reaches the network.
//   node --test v2/tools/ops/release/client-ship.test.mjs

import { strict as assert } from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { after, before, beforeEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { served as releaseServed } from '../../../client/pin.mjs';
import { AT_WORK, atWork, checkKit, CONNECTOR, hiding, hostOf, ship } from './client-ship.mjs';

const here = dirname(fileURLToPath(import.meta.url)), ROOT = resolve(here, '../../../..');
const dir = realpathSync(mkdtempSync(join(tmpdir(), 'client-ship-test-')));
const lib = join(dir, 'lib'), worlds = join(dir, 'worlds'), folder = join(lib, 'client'), bin = join(dir, 'bin'), lock = join(worlds, 'release.lock');
const HERE = 'localhost';
const sha = (b) => createHash('sha256').update(b).digest('hex');
const sh = (name, text) => { const f = join(bin, name); writeFileSync(f, text); chmodSync(f, 0o755); return f; };

/** A started program's first line; an error when it ends without one. */
const firstLine = (p) => new Promise((ok, no) => { p.stdout.once('data', (b) => ok(String(b).trim())); p.once('exit', (c) => no(new Error(`it ended (${c}) before it said anything`))); });

/** A release file as soul's release workflow packs one. */
function release(version, note = '') {
  const set = join(dir, `set-${version}${note}`), tar = join(dir, `soul-client-${version}${note}.tar`);
  mkdirSync(set);
  for (const [n, text] of [['soul.mjs', `const VERSION = "${version}"; // ${note}\n`], ['eden.mjs', `const VERSION = "${version}"; // ${note}\n`], ['skill.md', `skill ${version}\n`]]) writeFileSync(join(set, n), text);
  const files = ['soul.mjs', 'eden.mjs', 'skill.md'].map((name) => { const b = readFileSync(join(set, name)); return { name, version, bytes: b.length, sha256: sha(b) }; });
  writeFileSync(join(set, 'soul-client.json'), JSON.stringify({ version, bytes: files[1].bytes, sha256: files[1].sha256, minVersion: '0.0.0', files }));
  assert.equal(spawnSync('tar', ['-cf', tar, '-C', set, '.'], { env: { ...process.env, COPYFILE_DISABLE: '1' } }).status, 0);
  const b = readFileSync(tar);
  return { tar, named: { version, sha256: sha(b), bytes: b.length } };
}
const A = release('1.0.9'), B = release('1.0.10'), C = release('1.1.0'), OTHER_B = release('1.0.10', '-other');
const pinOf = (r, supported = [], more = {}) => ({ ...r.named, kit: { version: '2.4', protocol: 2 }, minVersion: '1.0.2', supported: supported.map((s) => s.named), ...more });
const PIN_A = pinOf(A), PIN_B = pinOf(B, [A]), PIN_C = pinOf(C, [B, A]);
const fileOf = { [A.named.sha256]: A.tar, [B.named.sha256]: B.tar, [C.named.sha256]: C.tar, [OTHER_B.named.sha256]: OTHER_B.tar };

let server, origin, ssh;
before(async () => {
  for (const d of [lib, worlds, bin, join(dir, 'web'), join(dir, 'data'), join(lib, 'mcp')]) mkdirSync(d, { recursive: true });
  writeFileSync(join(lib, 'mcp/version.env'), 'MCP_VERSION=0.300\n');
  ssh = sh('ssh-here', '#!/bin/sh\n[ "$1" = the-machine ] || exit 255\nexec sh -c "$2"\n');
  // A Mac has no flock(1): the same system call, with the options used here.
  if (spawnSync('sh', ['-c', 'command -v flock']).status !== 0) sh('flock', `#!/usr/bin/env python3
import fcntl, subprocess, sys
a = sys.argv[1:]; how = 0; code = 1
while a[0].startswith('-'):
    o = a.pop(0)
    if o == '-E': code = int(a.pop(0))
    else: how |= {'-x': fcntl.LOCK_EX, '-s': fcntl.LOCK_SH, '-n': fcntl.LOCK_NB}[o]
f = open(a.pop(0), 'a')
try: fcntl.flock(f, how)
except OSError: sys.exit(code)
sys.exit(subprocess.call(a))
`);
  process.env.PATH = `${bin}${delimiter}${process.env.PATH}`;
  server = spawn(process.execPath, ['--input-type=module', '-e', `import { createServer } from 'node:http';
import { siteRoutes } from ${JSON.stringify(join(ROOT, 'v2/tools/origin/site.mjs'))};
const r = siteRoutes({ web: ${JSON.stringify(join(dir, 'web'))}, data: ${JSON.stringify(join(dir, 'data'))}, client: ${JSON.stringify(folder)}, auth: {} });
const s = createServer((q, a) => { if (!r.handle(q, a)) { a.writeHead(404); a.end(); } });
s.listen(0, '${HERE}', () => console.log(s.address().port));`], { stdio: ['ignore', 'pipe', 'inherit'] });
  origin = `http://${HERE}:${await firstLine(server)}`;
});
after(() => { server?.kill(); rmSync(dir, { recursive: true, force: true }); });

/** What a Souls release puts there: pin.mjs `served`, as its bundle makes it. */
const byRelease = (pin, out, n = '0.300') => releaseServed({ out, pin, from: fileOf[pin.sha256], cache: join(dir, 'cache'), protocol: 2, release: n });
beforeEach(async () => { rmSync(`${folder}.previous`, { recursive: true, force: true }); await byRelease(PIN_A, folder); });

const tree = (d, more = () => '') => Object.fromEntries(readdirSync(d, { recursive: true }).sort().map((n) => {
  const f = join(d, n), s = statSync(f); return [n, `${s.isFile() ? sha(readFileSync(f)) : 'folder'} ${more(s)}`]; }));
const everything = () => tree(lib, (s) => `${s.ino} ${s.mode} ${s.mtimeMs}`);
const config = async () => (await fetch(`${origin}/w/eden/v1/config`)).json();
/** One run, as the workflow starts it; what it says, hidden as in the public log. */
async function run(pin, o = {}) {
  const said = [], plain = hiding(['the-machine']);
  const p = ship({ pin, version: pin.version, origin, target: 'the-machine', repository: 'x/y', ask: () => [], kit: () => {}, fetchFile: (r) => fileOf[r.sha256],
    read: (v) => ({ ...[A, B, C].find((r) => r.named.version === v).named, kit: { version: '2.3', protocol: 2 } }), ssh: [ssh], lib, worlds, say: (l) => said.push(plain(l)), ...o });
  try { return { ...(await p), said }; } catch (e) { return { ok: false, code: e.code, message: plain(e.message), said }; }
}
/** A run that must stop with `code` and leave every file, its time and its rights as they were. */
async function stops(code, pin, o) {
  const was = everything(), r = await run(pin, { apply: true, ...o });
  assert.equal(r.code, code, JSON.stringify(r));
  assert.deepEqual(everything(), was, `${code}: something changed`);
  return r;
}

test('a dry run, the default, makes every check and changes nothing', async () => {
  const was = everything(), r = await run(PIN_B);
  assert.deepEqual([r.ok, r.dry, r.version, r.from.version, r.connector], [true, true, '1.0.10', '1.0.9', '0.300'], JSON.stringify(r));
  assert.deepEqual(everything(), was);
  assert.match(r.said.join('\n'), /Dry run: every check passed\. A real run would serve client 1\.0\.10 in place of 1\.0\.9\. Nothing changed\./);
});

test('forward: the folder is then what a release of that pin would have put there, answered at once, readable by all', async () => {
  const r = await run(PIN_B, { apply: true });
  assert.deepEqual([r.ok, r.version, r.from.version], [true, '1.0.10', '1.0.9'], JSON.stringify(r));
  const like = join(dir, 'like-a-release');
  await byRelease(PIN_B, like);
  assert.deepEqual(tree(folder), tree(like));
  assert.equal(statSync(folder).mode & 0o777, 0o755);
  for (const n of readdirSync(folder)) assert.equal(statSync(join(folder, n)).mode & 0o777, 0o644, n);
  const c = await config();
  assert.deepEqual([c.soulClient.version, c.soulClient.minVersion, c.soulClient.supported, c.world], ['1.0.10', '1.0.2', ['1.0.9'], { release: '0.300', protocol: 2, kit: '2.4' }]);
  assert.equal(server.exitCode, null, 'the process that answers was not restarted');
  assert.deepEqual(readdirSync(lib).sort(), ['client', 'client.previous', 'mcp'], 'no staging left');
  assert.equal((await run(PIN_B, { apply: true })).unchanged, true, 'the same again changes nothing');
  // the pin says something else beside the same client: still nothing changes, and the step back stays
  const was = everything();
  assert.equal((await run({ ...PIN_B, hold: 'a reason' }, { apply: true })).unchanged, true);
  assert.deepEqual(everything(), was);
  assert.equal((await run({ ...PIN_B, hold: 'a reason' }, { version: '1.0.9', back: true, apply: true })).version, '1.0.9');
});

test('a run broken off between the two renames: the next one puts the client before back, and goes on', async () => {
  await run(PIN_B, { apply: true });
  const kept = tree(folder);
  rmSync(`${folder}.previous`, { recursive: true }); renameSync(folder, `${folder}.previous`);
  // a release's move that broke off in the same way is the release's to finish: the kept one may be of an earlier release
  mkdirSync(join(lib, '.client.old'));
  await stops('ship.live-unknown', PIN_C);
  rmSync(join(lib, '.client.old'), { recursive: true });
  // a dry run only says so; a lock held, or a site that is down for another reason, changes nothing
  assert.match((await stops('ship.broken-off', PIN_C, { apply: false })).message, /a real run puts it back first/i);
  const holder = spawn('flock', ['-x', '-n', '-E', '75', lock, 'sh', '-c', 'echo held; exec sleep 60'], { stdio: ['ignore', 'pipe', 'inherit'], detached: true });
  await firstLine(holder);
  try { await stops('ship.release-at-work', PIN_C); } finally { process.kill(-holder.pid); await new Promise((ok) => holder.once('exit', ok)); }
  const r = await run(PIN_C, { apply: true });
  assert.deepEqual([r.ok, r.version, r.from.version], [true, '1.1.0', '1.0.10'], JSON.stringify(r));
  assert.match(r.said[0], /The client before is back in place/);
  assert.deepEqual(tree(`${folder}.previous`), kept);
  await stops('ship.live-unknown', PIN_C, { origin: 'http://' + HERE + ':1' });
});

test('one step back, and forward again; the oldest accepted client stays', async () => {
  assert.equal((await run(PIN_B, { apply: true })).ok, true);
  const r = await run(PIN_B, { version: '1.0.9', back: true, apply: true });
  assert.deepEqual([r.ok, r.version, r.from.version], [true, '1.0.9', '1.0.10'], JSON.stringify(r));
  assert.match(r.said.join('\n'), /A home that already took client 1\.0\.10 keeps it: for it only a newer client helps/);
  const c = await config();
  assert.deepEqual([c.soulClient.version, c.soulClient.minVersion, c.soulClient.supported, c.world], ['1.0.9', '1.0.2', ['1.0.10'], { release: '0.300', protocol: 2, kit: '2.3' }]);
  await stops('ship.nothing-to-go-back-from', PIN_B, { version: '1.0.9', back: true });
  assert.equal((await run(PIN_B, { apply: true })).version, '1.0.10');
});

test('a step back goes only to the client the last switch replaced', async () => {
  // served by a release: nothing was replaced
  await byRelease(PIN_B, folder);
  await stops('switch.not-the-one-before', PIN_B, { version: '1.0.9', back: true });
  // two before
  await byRelease(PIN_A, folder);
  await run(PIN_B, { apply: true }); await run(PIN_C, { apply: true });
  await stops('switch.not-the-one-before', PIN_C, { version: '1.0.9', back: true });
  // kept from before the next Souls release
  const kept = join(dir, 'kept');
  cpSync(`${folder}.previous`, kept, { recursive: true });
  await byRelease(PIN_C, folder, '0.301');
  cpSync(kept, `${folder}.previous`, { recursive: true });
  await stops('switch.not-the-one-before', PIN_C, { version: '1.0.10', back: true });
  // not listed by the pin
  await stops('ship.not-in-the-pin', PIN_C, { version: '1.0.8', back: true });
  // listed with another hash than its own release says
  await stops('ship.not-in-the-pin', pinOf(C, [OTHER_B]), { version: '1.0.10', back: true });
});

test('it stops, with nothing changed, when something is not the one expected', async () => {
  await stops('ship.not-the-pin', PIN_B, { version: '1.1.0' });
  await stops('ship.usage', PIN_B, { version: '1.0.10; true' });
  await stops('switch.hash-mismatch', PIN_B, { fetchFile: () => OTHER_B.tar });
  await stops('switch.floor', pinOf(B, [A], { minVersion: '1.0.3' }));
  await stops('switch.floor', pinOf(B, [A], { minVersion: '1.0.1' }));
  await stops('pin.protocol', pinOf(B, [A], { kit: { version: '3.0', protocol: 3 } }));
  await stops('ship.kit-ahead', PIN_B, { kit: () => { throw Object.assign(new Error('x'), { code: 'ship.kit-ahead' }); } });
  // the site said one thing, the folder under the lock another
  await stops('switch.live-moved', PIN_B, { live: () => ({ version: '1.0.8', release: '0.300' }) });
  await stops('switch.live-moved', PIN_B, { live: () => ({ version: '1.0.9', release: '0.299' }) });
  // lower, and the same version from another file
  await byRelease(PIN_B, folder);
  await stops('ship.lower', PIN_A);
  await stops('switch.other-file', pinOf(OTHER_B, [A]));
  // a folder no release wrote its files into
  rmSync(join(folder, 'release.json'));
  await stops('switch.live-unknown', PIN_C, { live: () => ({ version: '1.0.10', release: '0.300' }) });
});

test('never beside a release: asked of GitHub twice, and by the lock on the machine, held through the switch', async () => {
  const r = await stops('ship.release-at-work', PIN_B, { ask: () => ['release.yml queued'] });
  assert.match(r.message, /release\.yml queued/);
  let asked = 0;
  await stops('ship.release-at-work', PIN_B, { ask: () => (++asked === 2 ? ['release-v2.yml in_progress'] : []) });
  assert.equal(asked, 2);
  // somebody holds the lock: a dry run and a real one refuse
  const holder = spawn('flock', ['-x', '-n', '-E', '75', lock, 'sh', '-c', 'echo held; exec sleep 60'], { stdio: ['ignore', 'pipe', 'inherit'], detached: true });
  await firstLine(holder);
  try {
    await stops('ship.release-at-work', PIN_B);
    await stops('ship.release-at-work', PIN_B, { apply: false });
  } finally { process.kill(-holder.pid); await new Promise((ok) => holder.once('exit', ok)); }
  // a real run holds it, whole, while the switch runs: node there asks for it first and must not get it
  const real = process.execPath, asks = join(dir, 'asks');
  const slow = join(dir, 'slow-bin'); mkdirSync(slow);
  writeFileSync(join(slow, 'node'), `#!/bin/sh\nflock -s -n -E 75 ${lock} true; echo $? >> ${asks}\nexec ${real} "$@"\n`); chmodSync(join(slow, 'node'), 0o755);
  const path = process.env.PATH;
  process.env.PATH = `${slow}${delimiter}${path}`;
  try {
    assert.equal((await run(PIN_B)).ok, true);
    assert.equal((await run(PIN_B, { apply: true })).ok, true);
  } finally { process.env.PATH = path; }
  assert.deepEqual(readFileSync(asks, 'utf8').trim().split('\n'), ['0', '75'], 'a dry run leaves it free, a real one holds it');
  assert.equal(spawnSync('flock', ['-x', '-n', '-E', '75', lock, 'true']).status, 0, 'free again after');
});

test('GitHub is asked for every workflow that changes the machine; no answer is a stop', () => {
  const names = [], run = (_, a) => { names.push(a[a.indexOf('--workflow') + 1]); return { status: 0, stdout: JSON.stringify([{ status: 'completed' }, ...(names.at(-1) === 'install-v2.yml' ? [{ status: 'waiting' }] : [])]) }; };
  assert.deepEqual(atWork({ repository: 'x/y', run }), ['install-v2.yml waiting']);
  assert.deepEqual(names, AT_WORK);
  for (const n of AT_WORK) assert.ok(existsSync(join(ROOT, '.github/workflows', n)), n);
  for (const bad of [{ status: 1, stdout: '' }, { status: 0, stdout: 'no' }]) assert.throws(() => atWork({ repository: 'x/y', run: () => bad }), { code: 'ship.unknown' });
});

test('a kit goes out only when the release the worlds run holds it', () => {
  // A repository of its own: nothing a hook or a caller set points git at another one, and its top folder is looked at
  // before the first commit.
  for (const k of ['GIT_DIR', 'GIT_WORK_TREE', 'GIT_INDEX_FILE']) delete process.env[k];
  const repo = join(dir, 'repo'), git = (...a) => { const r = spawnSync('git', ['-C', repo, ...a], { encoding: 'utf8' }); assert.equal(r.status, 0, `${a.join(' ')}: ${r.stderr}`); return r.stdout.trim(); };
  mkdirSync(repo); git('init', '-q');
  assert.equal(realpathSync(git('rev-parse', '--show-toplevel')), realpathSync(repo));
  git('config', 'user.name', 'test'); git('config', 'user.email', ['test', 'example.com'].join('@'));
  for (const [n, ...tags] of [['one', 'kit-2.3'], ['two', 'kit-2.4', 'v0.300'], ['three', 'kit-2.5']]) { git('commit', '-q', '--allow-empty', '-m', n); for (const t of tags) git('tag', t); }
  assert.doesNotThrow(() => checkKit('2.3', '0.300', { root: repo }));
  assert.doesNotThrow(() => checkKit('2.4', '0.300', { root: repo }));
  assert.throws(() => checkKit('2.5', '0.300', { root: repo }), { code: 'ship.kit-ahead' });
  assert.throws(() => checkKit('2.6', '0.300', { root: repo }), { code: 'ship.no-tag' });
  assert.throws(() => checkKit('2.4', '0.301', { root: repo }), { code: 'ship.no-tag', message: /it is not finished: nothing changed/ });
});

test('a world that does not name the new client gets the folder before back', async () => {
  const stale = join(dir, 'stale'); await byRelease(PIN_A, stale);
  const other = spawn(process.execPath, [join(ROOT, 'v2/client/served/serve.mjs'), stale], { stdio: ['ignore', 'pipe', 'inherit'] });
  const at = `http://${HERE}:${new URL((await firstLine(other)).split(' ')[1]).port}`;
  try {
    const was = tree(folder), r = await run(PIN_B, { apply: true, origin: at });
    assert.equal(r.code, 'switch.not-served', JSON.stringify(r));
    // the message names the address it asked: the log hides its host
    assert.ok(r.message.includes(hostOf(at)));
    const line = hiding([hostOf(at)])(r.message);
    assert.ok(!line.includes(hostOf(at)) && line.startsWith('http://<hidden>/w/eden/v1/config gives 1.0.9'), line);
    assert.deepEqual(tree(folder), was);
    assert.equal((await config()).soulClient.version, '1.0.9');
  } finally { other.kill(); }
});

test('no host, user, address or folder of the machine is in what it says, ssh\'s own errors included', async () => {
  // Made up, and put together here, so that this file holds no such detail either.
  const at = ['box7', 'example', 'net'].join('.'), four = [203, 0, 113, 9].join('.'), six = ['2001', 'db8', '', '17'].join(':'), key = ['', 'home', 'deployer', '.ssh', 'key'].join('/');
  const words = `ssh: connect to host ${at} port 22 as ${['deployer', at].join('@')} (${four}, [${six}]): refused; ${key}`;
  const down = sh('ssh-down', `#!/bin/sh\necho '${words}' >&2; echo '${words}'; exit 255\n`);
  const r = await stops('ship.no-answer', PIN_B, { ssh: [down] });
  assert.match(r.message, /no clear answer \(exit 255\): look at what the site serves/);
  // an error of the switch itself names the folder it could not write
  const shut = sh('ssh-shut', `#!/bin/sh\necho '${JSON.stringify({ ok: false, code: 'switch.failed', message: `EACCES: permission denied, rename /usr/local/lib/souls/client on box7 at ${four}` })}'; exit 1\n`);
  const s = await run(PIN_B, { apply: true, ssh: [shut], target: 'box7' }), line = hiding(['box7', 'deployer'])(s.message);
  assert.equal(line, "EACCES: permission denied, rename client on <hidden> at <address>");
  for (const l of [...r.said, r.message, ...s.said, line, hiding(['box7', 'deployer'])(words)]) assert.doesNotMatch(l, /box7|deployer|203\.0|2001:|\/usr|\/home|\/var/, l);
  assert.equal(hiding(['t', 'root'])('Stopped at root: the rooted tree'), 'Stopped at <hidden>: the rooted tree', 'whole words only');
  assert.equal(hiding()(`from there:${key}`), 'from there:key');
  assert.equal(hiding()('https://soul.game/w/eden/v1/config gives 1.0.9'), 'https://soul.game/w/eden/v1/config gives 1.0.9');
});

test('the last line of every run says that chat-app users keep the old client', () => {
  const cli = (args, env) => spawnSync(process.execPath, [join(here, 'client-ship.mjs'), ...args], { encoding: 'utf8', env: { PATH: process.env.PATH, ...env } });
  const r = cli(['--back'], { VERSION: 'x', SIM_ORIGIN: 'https://example.com', SHIP_TARGET: 't', GITHUB_REPOSITORY: 'x/y' });
  assert.equal(r.status, 1);
  assert.deepEqual(r.stdout.trim().split('\n'), ['Stopped: ship.usage: the version is x.y.z', CONNECTOR]);
  assert.equal(cli(['--force'], {}).stdout.trim().split('\n').at(-1), CONNECTOR);
});

test('the workflow: by hand, a dry run unless asked, a group of its own, reading rights, and no input inside a script', () => {
  const y = readFileSync(join(ROOT, '.github/workflows/client-ship.yml'), 'utf8');
  assert.match(y, /^on:\n {2}workflow_dispatch:\n/m);
  assert.match(y, /dry_run:\n(?: {8}.*\n)*? {8}default: true\n/);
  assert.match(y, /^concurrency:\n {2}group: client-ship\n {2}cancel-in-progress: false\n/m);
  assert.match(y, /^permissions:\n {2}contents: read\n {2}actions: read\b/m);
  assert.doesNotMatch(y, /: write\b/);
  assert.match(y, /StrictHostKeyChecking yes/);
  assert.match(y, /^ {4}environment: production$/m);
  // a variable's value is printed before anything can mask it: the machine's host and user come from secrets alone
  assert.doesNotMatch(y, /vars\.SIM_DEPLOY/);
  const scripts = [...y.matchAll(/^( +)run: \|\n((?:\1 {2}.*\n|\n)+)/gm)].map((m) => m[2]);
  assert.equal(scripts.length, 3);
  for (const s of scripts) assert.doesNotMatch(s, /\$\{\{/);
});
