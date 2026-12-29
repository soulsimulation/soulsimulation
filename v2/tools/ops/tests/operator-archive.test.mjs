// The operator's archive there and back (#8083) on a real world: `archive-world.mjs` with the built supervisor, directory,
// gateway and worldd. A world made as New world makes one is served as its units serve it (`supervisor launch`, a
// gateway) and stops answering: its process is held (SIGSTOP), so it takes no request and no polite stop. Root's command
// says what would happen, refuses while the number of other people's Souls is not the one given, archives it, and
// `restore` brings it back with the same data; then once more on another build (`--build`, #9704). Only systemd, the origin and the change of user stand in here.
//   cargo build -p gatewayd -p worldd -p directoryd -p supervisor -p templates -p ops --bins && node --test tools/ops/tests/operator-archive.test.mjs
import { strict as assert } from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { appendFileSync, chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, renameSync, statSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { after, before, test } from 'node:test';
import { stopThenRemove } from '../../teardown/stop.mjs';
import { archiveRequest, asks, operator } from '../archive-world.mjs';
import { different, measure, tool } from '../archive-data.mjs';
import { ready } from '../place-created-world.mjs';
import { server, verbs } from '../host-agent/host.mjs';

const V2 = resolve(import.meta.dirname, '../../..'), ROOT = resolve(V2, '..');
const BIN = join(process.env.CARGO_TARGET_DIR ? resolve(V2, process.env.CARGO_TARGET_DIR) : join(V2, 'target'), 'debug');
const WORLD = 'garden', TEMPLATE = 'pond-village';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
const hex = (n) => randomBytes(n).toString('hex');
// Short: a socket's path has a limit. Without a link in it, as the placement asks.
const dir = realpathSync(mkdtempSync(join(existsSync('/tmp') ? '/tmp' : tmpdir(), 'oa-')));
const env = { PATH: process.env.PATH, HOME: dir };
// The builds of this test: the built worldd without its debug information (`strip -S`, GNU's and macOS's alike). The tool
// reads a program of at most 256 MB; a release's is far below that, a debug build's with its line numbers is not.
const WORLDD = join(dir, 'worldd');
const procs = [], units = new Map();
let config, directory, instance, folder, port, host, origin, stuck = false;

const sh = (program, args, more = {}) => {
  const r = spawnSync(join(BIN, program), args, { encoding: 'utf8', timeout: 300_000, maxBuffer: 1 << 26, env: { ...env, ...more } });
  assert.equal(r.status, 0, `${program} ${args[0]}: ${r.stderr}${r.stdout.slice(-500)}`);
  return r.stdout;
};
function start(path, args, more = {}) {
  const p = spawn(path, args, { stdio: ['ignore', 'pipe', 'pipe'], env: { ...env, ...more } });
  p.said = '';
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { p.said = (p.said + d).slice(-20_000); });
  p.ended = new Promise((ok) => p.once('exit', (code, signal) => { p.over = code ?? signal; ok(); }));
  procs.push(p);
  return p;
}
async function waitFor(what, f, ms = 120_000) {
  for (const until = Date.now() + ms; ; await sleep(100)) {
    let v; try { v = await f(); } catch { /* not yet */ }
    if (v) return v;
    assert.ok(Date.now() < until, `${what}: not in ${ms / 1000} s\n${procs.map((p) => p.said.slice(-1500)).join('\n--\n')}`);
  }
}
/** `ready`, and when the world is not ready what its programs said and which of them ended: the refusal names neither. */
const served = () => ready(config, folder, port).catch((error) => {
  const said = [...units].map(([unit, p]) => `${unit}, ${p.over === undefined ? 'running' : `ended (${p.over})`}:\n${p.said.slice(-1500)}`);
  throw new Error(`${error.message}\n${said.join('\n--\n')}`, { cause: error });
});
const freePort = () => new Promise((ok) => { const s = net.createServer().listen(0, '127.0.0.1', () => { const { port: p } = s.address(); s.close(() => ok(p)); }); });
const post = async (path, body) => (await fetch(`http://${directory}${path}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })).json();
const listed = async () => (await (await fetch(`http://${directory}/v1/worlds`)).json()).worlds.some((w) => w.name === WORLD);

/** Every file of the world but what its running parts write about themselves: its views, health and tokens. */
function files(sub = '') {
  const out = {};
  for (const e of readdirSync(join(folder, sub), { withFileTypes: true })) {
    const at = join(sub, e.name);
    if (/^(?:views|history|receipts|health\.json|tokens|tokens\.souls|souls\.tokens)$/.test(at)) continue;
    if (e.isDirectory()) Object.assign(out, files(at)); else if (e.isFile()) out[at] = readFileSync(join(folder, at));
  }
  return out;
}
const hashes = (all) => Object.fromEntries(Object.entries(all).map(([k, v]) => [k, sha(v)]));

const supervised = () => ({ WORLDS_ROOT: config.worldsRoot, SOULS_ARCHIVE_FENCES: join(config.placement, 'archived'), WORLDD_SOCKET: join(dir, 'w.sock') });
/** systemd's part, for these two units and the placement's oneshot; a stop that is not taken in 2 s is a SIGKILL. */
async function systemctl(program, args) {
  assert.equal(program, '/usr/bin/systemctl');
  const [verb, unit] = args, p = units.get(unit), up = p && p.over === undefined;
  if (verb === 'show') return `ActiveState=${up ? 'active' : p?.over === 0 || !p ? 'inactive' : 'failed'}\nMainPID=${up ? p.pid : 0}\n`;
  if (verb === 'stop') {
    if (!up) return;
    p.kill('SIGTERM');
    await Promise.race([p.ended, sleep(2000)]);
    if (p.over === undefined) p.kill('SIGKILL');
    await p.ended;
    return;
  }
  assert.equal(verb, 'start');
  if (unit === `worldd@${instance}`) {
    if (!up) units.set(unit, start(join(BIN, 'supervisor'), ['launch', instance], supervised()));
  } else if (unit === `souls-gateway@${instance}`) {
    const world = units.get(`worldd@${instance}`); // one that has ended is not waited for: its gateway starts and finds no world
    await waitFor('the world listens', () => world.over !== undefined || (statSync(join(dir, 'w.sock')).isSocket() && /listening/.test(world.said)));
    units.set(unit, start(join(BIN, 'gatewayd'), ['--listen', `127.0.0.1:${port}`, '--world', join(dir, 'w.sock'), '--tokens', join(folder, 'tokens'), '--build', config.build, '--receipts', join(folder, 'receipts')]));
  } else if (unit === 'souls-place.service') {
    for (const request of readdirSync(join(config.placement, 'requests'))) { // place-created-world.mjs drain
      renameSync(join(config.placement, 'requests', request), join(config.placement, 'attempts', request));
      try { await archiveRequest(config, request, options); } catch (error) { console.log(`the oneshot refused: ${error.message}`); }
    }
  } else assert.equal(unit, 'souls-routes.service');
}
const options = {
  uid: 0, run: systemctl, every: 100, say: (line) => said.push(line),
  // `state` without the change to the souls user: the supervisor's own answer.
  getState: async (_, args) => JSON.parse(sh('supervisor', ['archive-state', ...args], { ...supervised(), SOULS_DIRECTORY: config.directory })),
  mirror: async (_, id) => { mkdirSync(join(config.backup, 'archives'), { recursive: true }); copyFileSync(join(config.placement, 'archives', id), join(config.backup, 'archives', id)); },
};
// The real programs answer what `restore --build` asks; only the systemd unit round the rehearsal, with its memory limit,
// and the change to the souls user stand in here.
options.ask = { ...asks,
  rehearse: async (_, id, build) => { const { code, text } = await tool(join(config.library, 'deploy'), [id, build, '--rehearse-only', '--records', '0'], 300_000, supervised()); return code === 0 ? null : text; },
  unhold: async (_, id) => { sh('supervisor', ['unhold', id], supervised()); } };
/** The world stopped, its log left as a compaction leaves it (`sim::log::compact`), and served again. A world this still
 *  writes too little to compact its own: the header, a hole where the first records were, the rest where it was, and
 *  beside it the cut, `[record, offset, checksum, note]` with its CRC-32C. */
async function compacted(records = 5) {
  for (const unit of [`souls-gateway@${instance}`, `worldd@${instance}`]) await systemctl('/usr/bin/systemctl', ['stop', unit]);
  const path = join(folder, 'log'), log = readFileSync(path), cut = Buffer.alloc(32);
  let at = 32, crc = 0;
  for (let k = 0; k < records; k++) { crc = log.readUInt32LE(at + 8); at += 12 + log.readUInt32LE(at); }
  cut.writeBigUInt64LE(BigInt(records), 0); cut.writeBigUInt64LE(BigInt(at), 8); cut.writeUInt32LE(crc, 16);
  let c = ~0;
  for (const b of cut.subarray(0, 28)) { c ^= b; for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0x82f63b78 : c >>> 1; }
  cut.writeUInt32LE(~c >>> 0, 28);
  writeFileSync(`${path}.cut`, cut); writeFileSync(path, log.fill(0, 32, at));
  for (const unit of [`worldd@${instance}`, `souls-gateway@${instance}`]) await systemctl('/usr/bin/systemctl', ['start', unit]);
  await served();
  return at;
}
const said = [];
const archive = async (...args) => {
  said.length = 0;
  try { return await operator(config, ['archive', WORLD, ...args], options); } catch (error) { return { refused: error.message, ...error.more }; }
};

before(async () => {
  const at = (...p) => join(dir, ...p), worldsRoot = at('worlds');
  for (const p of ['worlds/directory', 'worlds/worlds', 'placement/archived', 'placement/archives', 'placement/requests', 'placement/attempts', 'placement/status', 'backup', 'templates', 'library', 'support']) mkdirSync(at(p), { recursive: true });
  const stripped = spawnSync('strip', ['-S', '-o', WORLDD, join(BIN, 'worldd')], { encoding: 'utf8' });
  assert.equal(stripped.status, 0, `strip: ${stripped.error ?? stripped.stderr}`);
  const build = `1220${sha(readFileSync(WORLDD))}`;
  mkdirSync(at('worlds/builds', build), { recursive: true });
  copyFileSync(WORLDD, at('worlds/builds', build, 'worldd'));
  for (const program of ['deploy', 'supervisor']) copyFileSync(join(BIN, program), at('library', program));
  port = await freePort();
  // The origin's place: each world's own files under /w/<instance>/.
  origin = http.createServer((q, r) => {
    const m = /^\/w\/([a-f0-9-]+)\/((?:[A-Za-z0-9._-]+\/)*[A-Za-z0-9._-]+)$/.exec(q.url);
    try { const body = readFileSync(join(worldsRoot, 'worlds', m[1], m[2])); r.end(body); } catch { r.statusCode = 404; r.end(); }
  });
  await new Promise((ok) => origin.listen(0, '127.0.0.1', ok));
  config = { format: 'souls/placement/1', build, worldsRoot, templates: at('templates'), library: at('library'), placement: at('placement'), backup: at('backup'),
    worldRoutes: at('routes.json'), routesOut: at('routes-out'), portFirst: port, portLast: port, directory: 'http://127.0.0.1:1', originUpstream: `http://127.0.0.1:${origin.address().port}` };

  // Ada, who makes the world, signs in once: the directory gives her principal.
  const accounts = ['--store', at('accounts.db'), '--pairing', at('pairing.db'), '--test-sign-in', '--public-url', 'http://127.0.0.1:1'];
  const listening = (p) => waitFor('the directory listens', () => /listening on (\S+)\n/.exec(p.said)?.[1]);
  const first = start(join(BIN, 'directoryd'), ['--listen', '127.0.0.1:0', ...accounts]);
  directory = await listening(first);
  const ada = (await post('/v1/account/test-sign-in', { name: 'Ada' })).principal;
  first.kill('SIGTERM'); await first.ended;

  // A world as New world makes one: forked from a template this build seeds and publishes.
  const src = join(ROOT, 'worlds/templates', TEMPLATE), [x, z] = JSON.parse(readFileSync(join(src, 'entry.json'), 'utf8')), m = (v) => (v + Math.sign(v) / 2) / 1000;
  sh('worldd', ['seed', '--facts', join(src, 'facts.json'), '--souls', '0', '--at', `${m(x)},${m(z)}`, '--dir', at('support'), '--entries', join(ROOT, 'content/kinds')]);
  sh('templates', [join(src, 'facts.json'), at('templates'), '--name', TEMPLATE, '--support', at('support')]);
  sh('worldd', ['fork', '--from', at('templates', TEMPLATE, 'ckpt'), '--template', at('templates', TEMPLATE), '--to', at('made'), '--through', ada, '--scope', hex(16)]);
  instance = JSON.parse(readFileSync(at('made/world.json'), 'utf8')).name;
  folder = join(worldsRoot, 'worlds', instance);
  renameSync(at('made'), folder);
  mkdirSync(join(folder, 'receipts'), { recursive: true });
  if (!existsSync(join(folder, 'tokens'))) writeFileSync(join(folder, 'tokens'), '');
  sh('supervisor', ['pin', instance, build], supervised());
  const store = { DIRECTORYD_WORLD_STORE: join(worldsRoot, 'directory') };
  sh('register-world', [WORLD, '--instance', instance, '--creator', ada, '--label', 'Garden'], store);
  const [lineage, scope, counter] = instance.split('-');
  writeFileSync(at('placement/authority.json'), JSON.stringify({ format: 'souls/world-authority/1', worldsRoot, worlds: { [WORLD]: { instance, creator: ada, lineage, zone: `${scope}:${counter}`, port } } }));

  const key = hex(32);
  writeFileSync(at('host.key'), key);
  host = server(verbs(config, { log: () => {} }), { key, log: () => {} });
  await new Promise((ok) => host.listen(0, '127.0.0.1', ok));
  // Before the directory answers there is no number, so nothing begins: not asked at all, and asked but not answering
  // yet (its port is bound before its first answer).
  assert.equal((await archive()).refused, 'archive-souls-unknown', 'no directory');
  const mute = net.createServer(() => {}); await new Promise((ok) => mute.listen(0, '127.0.0.1', ok));
  config.directory = `http://127.0.0.1:${mute.address().port}`;
  const asked = Date.now();
  assert.equal((await archive()).refused, 'archive-souls-unknown', 'a directory still starting');
  assert.ok(Date.now() - asked < 9000, 'and no long wait for it');
  mute.close();
  const running = start(join(BIN, 'directoryd'), ['--listen', '127.0.0.1:0', ...accounts], { ...store, DIRECTORYD_TEMPLATES: at('templates'), DIRECTORYD_AUTHORITY_MAP: at('placement/authority.json'),
    DIRECTORYD_HOST_KEY: at('host.key'), DIRECTORYD_HOST_PORT: String(host.address().port), SOULS_MACHINES: at('no-machines.json') });
  directory = await listening(running);
  config.directory = `http://${directory}`;

  // Bea's Soul comes to live there, paired as any Soul is.
  const pair = await post('/v1/pair/request', { secret_hash: sha(hex(32)), device: 'a laptop', label: 'an agent', new: true, scope: 'soul', world: WORLD });
  assert.equal((await post('/v1/pair/approve', { code: pair.code, confirm: true, test_person: 'Bea' })).approved, true);

  await systemctl('/usr/bin/systemctl', ['start', `worldd@${instance}`]);
  await systemctl('/usr/bin/systemctl', ['start', `souls-gateway@${instance}`]);
  const pointer = await waitFor('the world publishes its stream', () => JSON.parse(readFileSync(join(folder, 'views/world.json'), 'utf8')).stream);
  writeFileSync(config.worldRoutes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { [WORLD]: { gateway: `http://127.0.0.1:${port}`, stream: `/s/w/${instance}/${pointer}`, history: `/s/w/${instance}/history/`, canonical: true } } }));
  await served();
  await waitFor('its first checkpoint', () => readdirSync(join(folder, 'checkpoints')).length);
});

after(async () => {
  if (stuck) units.get(`worldd@${instance}`)?.kill('SIGKILL'); // a held process takes no other signal
  host?.close(); origin?.closeAllConnections(); origin?.close();
  await stopThenRemove(procs, dir);
});

test('a world that answers nothing is archived by root, and restored with the same data', async () => {
  const world = units.get(`worldd@${instance}`);
  world.kill('SIGSTOP'); stuck = true;
  await sleep(500);
  const health = readFileSync(join(folder, 'health.json'), 'utf8'), data = files();
  assert.ok(data.log.length > 0 && Object.keys(data).some((f) => f.startsWith('checkpoints/')));
  await sleep(2500);
  assert.equal(readFileSync(join(folder, 'health.json'), 'utf8'), health, 'it says nothing any more');

  // It looks, and says whose Souls are there; without their number nothing begins. The supervisor counts for itself.
  const next = `node /usr/local/lib/souls/ops/archive-world.mjs archive ${WORLD} --confirm ${WORLD} --souls 1`;
  assert.deepEqual(await archive(), { refused: 'archive-confirmation', world: WORLD, next });
  assert.ok(said.some((l) => l.includes('Souls that live there: 1, of other people 1, of its creator 0 ')), said.join('\n'));
  assert.equal((await archive('--confirm', WORLD)).refused, 'archive-confirmation');
  assert.deepEqual(await archive('--confirm', WORLD, '--souls', '0'), { refused: 'archive-souls-changed', world: WORLD, souls: 1, next });
  assert.deepEqual(await options.getState(config, ['archive', WORLD, WORLD, '0']), { refused: 'archive-souls-changed', detail: '1' });
  // A directory that cannot read which world is which gives no number either.
  const map = join(config.placement, 'authority.json');
  renameSync(map, `${map}.away`);
  assert.deepEqual(await options.getState(config, ['archive', WORLD]), { refused: 'archive-souls-unknown', detail: 'world-authority-unavailable' });
  renameSync(`${map}.away`, map);
  // Nor while a release holds its lock.
  const release = spawn('/usr/bin/flock', ['-x', join(config.worldsRoot, 'release.lock'), 'sh', '-c', 'echo held; exec cat'], { stdio: ['pipe', 'pipe', 'inherit'] });
  await new Promise((ok) => release.stdout.once('data', ok));
  assert.equal((await archive('--confirm', WORLD, '--souls', '1')).refused, 'archive-release-running');
  assert.equal((await operator(config, ['restore', WORLD], options).catch((e) => ({ refused: e.message }))).refused, 'archive-release-running');
  release.stdin.end(); await new Promise((ok) => release.once('exit', ok));
  assert.ok(await listed()); assert.equal(world.over, undefined);

  assert.deepEqual(await archive('--confirm', WORLD, '--souls', '1'), { archived: true, world: WORLD, undo: `node /usr/local/lib/souls/ops/archive-world.mjs restore ${WORLD}` });
  assert.equal(world.over, 'SIGKILL', 'it took no polite stop'); stuck = false;
  assert.notEqual(units.get(`souls-gateway@${instance}`).over, undefined);
  assert.equal(await listed(), false);
  assert.deepEqual(hashes(files()), hashes(data), 'the archive changed no byte of the world');
  const launch = start(join(BIN, 'supervisor'), ['launch', instance], supervised()); await launch.ended;
  assert.equal(launch.over, 76, `its fence holds: ${launch.said}`);
  assert.equal((await archive()).refused, 'archive-already');

  assert.deepEqual(await operator(config, ['restore', WORLD], options), { restored: true, world: WORLD });
  assert.ok(await listed());
  const back = files();
  assert.ok(back.log.subarray(0, data.log.length).equals(data.log), 'its log goes on from the same bytes');
  assert.ok(back.log.length > data.log.length, 'and the world lives');
  for (const f of ['world.json', 'facts.json', ...Object.keys(data).filter((n) => n.startsWith('entries/'))]) assert.equal(sha(back[f]), sha(data[f]), f);
  assert.equal((await options.getState(config, ['archive', WORLD])).souls, 1, 'Bea\'s Soul still lives there');
  console.log(`the world again: ${/^.*started at tick.*$/m.exec(units.get(`worldd@${instance}`).said)?.[0] ?? '(no start line)'}`);
});

test('archived again, it is restored on another build only while its data is what was archived, and only on one that can read it (#9704)', async () => {
  const old = config.build, count = '1', restore = (...args) => operator(config, ['restore', WORLD, ...args], options).catch((e) => ({ refused: e.message, ...e.more }));
  const receipt = () => JSON.parse(readFileSync(join(config.placement, 'archives', instance), 'utf8'));
  /** A build of these bytes, pinned as root pins one. */
  const pin = (bytes) => { const hash = `1220${sha(bytes)}`, at = join(config.worldsRoot, 'builds', hash); mkdirSync(at, { recursive: true }); writeFileSync(join(at, 'worldd'), bytes); chmodSync(join(at, 'worldd'), 0o755); sh('supervisor', ['pin', instance, hash], supervised()); return hash; };
  const pinned = () => sh('deploy', ['pinned', instance], supervised()).trim();
  const cut = await compacted();
  assert.equal((await archive('--confirm', WORLD, '--souls', count)).archived, true);
  const { data } = receipt(), log = join(folder, 'log'), length = statSync(log).size;
  assert.deepEqual([data.log.from, data.log.end, data.log.whole], [cut, length, true], JSON.stringify(data.log));
  assert.ok(['world.json', 'facts.json', 'boot', 'entries', 'header', 'log.cut', 'checkpoints'].every((p) => data.parts[p]?.sha256), JSON.stringify(data.parts));

  // The same program with a few bytes more is another build, which reads all the old one wrote.
  const worldd = readFileSync(WORLDD), now = pin(Buffer.concat([worldd, Buffer.from('\n#9704\n')])), was = hashes(files());
  assert.equal((await restore()).refused, 'archive-data-mismatch');
  assert.equal((await restore('--build', old)).refused, 'archive-build-unpinned');
  const middle = readFileSync(log), changed = Buffer.from(middle); changed[length >> 1] ^= 1; writeFileSync(log, changed);
  const no = await restore('--build', now);
  assert.deepEqual([no.refused, no.was, no.now, /not what was archived: log$/.test(no.detail)], ['archive-data-changed', old, now, true], JSON.stringify(no));
  writeFileSync(log, middle);
  // A program that is no world server: the rehearsal says so, and the world is not touched.
  const none = pin(Buffer.from('#!/bin/sh\necho this build reads nothing >&2\nexit 3\n'));
  const cannot = await restore('--build', none);
  assert.deepEqual([cannot.refused, cannot.was, cannot.now], ['archive-build-cannot-read', old, none], JSON.stringify(cannot));
  assert.deepEqual(hashes(files()), was, 'no refusal changed a byte');
  assert.equal(JSON.parse(sh('supervisor', ['archive-state', 'get', WORLD], { ...supervised(), SOULS_DIRECTORY: config.directory })).state, 'archived');

  // A record that was being written when the world was killed is cut off by a start, so it is no change.
  sh('supervisor', ['pin', instance, now], supervised());
  appendFileSync(log, 'torn');
  assert.deepEqual(await restore('--build', now), { restored: true, world: WORLD, was: old, now });
  assert.ok(await listed()); assert.equal(pinned(), now);
  assert.ok(readFileSync(log).subarray(0, length).equals(middle) && statSync(log).size > length, 'its log goes on from the same bytes');
  const kept = receipt();
  assert.deepEqual([kept.build, kept.try, kept.accepted], [old, undefined, undefined], 'what it was archived with stays in its receipt');

  // Archived once more, and tried on a build that reads all of it and dies once it serves the world itself: it stays
  // archived, and with the pin put back it is restored plainly, on the records the other build wrote.
  assert.equal((await archive('--confirm', WORLD, '--souls', count)).archived, true);
  const good = join(config.worldsRoot, 'builds', now, 'worldd'), before = receipt().data;
  // Its own process is the world server's, as a build's is, so stopping its unit ends it; killed at its first record.
  const dies = pin(Buffer.from(`#!/bin/sh
if [ "$1" = serve ] && [ "$3" = '${folder}' ]; then
  n=$(wc -c < "$3/log")
  (while kill -0 $$ && [ "$(wc -c < "$3/log")" -le "$n" ]; do sleep 0.1; done; kill -9 $$) > /dev/null 2>&1 &
fi
exec '${good}' "$@"
`));
  // `ready` asks a world for 60 s; this one has ended long before.
  options.probe = async () => { await units.get(`worldd@${instance}`).ended; throw Error('placement-not-ready'); };
  const failed = await restore('--build', dies);
  delete options.probe;
  assert.deepEqual([failed.restored, failed.was, failed.now], [undefined, now, dies], JSON.stringify(failed));
  assert.equal(await listed(), false);
  const after = receipt();
  assert.deepEqual([after.build, after.wrote, after.try], [now, [dies], undefined], failed.refused);
  assert.ok(after.data.log.end > before.log.end, 'the measure is of what lies there now');
  assert.equal(different(after.data, await measure(folder, (ms) => asks.logged(config, instance, ms), 60_000)), null, 'a start wrote in no part that is held to be the archive\'s');
  sh('supervisor', ['pin', instance, now], supervised());
  assert.deepEqual(await restore(), { restored: true, world: WORLD });
  assert.ok(await listed()); assert.equal(pinned(), now);
});
