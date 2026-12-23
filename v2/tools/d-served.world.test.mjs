// souls#7921 on a real local world: a turn-taking game whose entry says each side's turn (`roles.<role>.turn`), two
// Souls joined to it with the client's one `join`, each with a `next` listener open as a harness keeps one. When a
// side's turn comes, the world only changes the field; that side's client reads it from its copy and hands its
// listener a `your turn` line within a second, with the side's own acts; the other side's listener is handed nothing.
// Run for checkers (field and value) and chess (the field alone, its values the sides' names; its moves a code hatch).
// Run with a world whose entry format has the role's turn (soulsimulation/soulsimulation#7921): WORLDD, GATEWAYD and TESTWORLD
// naming that build (`node v2/tools/dev/engine-build.mjs` in soulsimulation/soulsimulation). Fake minds; its own folder under
// the OS temp dir. The entries are the kit's, with the turns the world's own entries now declare.

import { TEST_HOME } from '../../test/home.mjs';
import { strict as assert } from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { appendFileSync, chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { DEFAULT_PKG, request } from '../daemon/client.mjs';
import { runtimeOf } from '../home/home.mjs';
import { stopThenRemove } from '../../kit/share/v2/tools/teardown/stop.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const v2 = resolve(here, '../..');
const bin = (n) => process.env[n.toUpperCase()] ?? join(v2, 'target/debug', n);
const PKG = process.env.SOULS_REPLICA_PKG ?? DEFAULT_PKG;
const SOULS = join(here, '../cli/souls.mjs');
const GOD = join(here, '../creator/souls-god.mjs');
const KINDS = process.env.KINDS_DIR;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const f of [join(PKG, 'replica.js'), bin('worldd'), bin('gatewayd'), bin('testworld')]) assert.ok(existsSync(f), `${f}: build it first (see the head of this file)`);

const dir = mkdtempSync(join(tmpdir(), 'souls-7921-'));
const procs = [], daemons = [];
const creator = `${randomBytes(16).toString('hex')}-1`;
let folder;

function run(path, args, ready) {
  const p = spawn(path, args, { stdio: ['ignore', 'pipe', 'pipe'], env: { PATH: process.env.PATH, HOME: TEST_HOME, BRAIN_MODE: 'fake' } });
  procs.push(p);
  return new Promise((ok, fail) => {
    let out = '';
    const take = (d) => { out += d; const m = ready?.exec(out); if (m) ok({ p, m }); };
    p.stdout.on('data', take);
    p.stderr.on('data', take);
    p.on('exit', (c) => (ready ? fail(new Error(`${path} ended (${c}): ${out.slice(-2000)}`)) : ok({ code: c, out })));
  });
}
async function waitFor(f, ms = 30_000) {
  for (const until = Date.now() + ms; ;) {
    const v = await f();
    if (v) return v;
    if (Date.now() > until) throw new Error('timed out');
    await sleep(200);
  }
}
const cli = (path, home, args) => {
  const r = spawnSync(process.execPath, [path, ...args], { env: { PATH: process.env.PATH, HOME: TEST_HOME, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG }, encoding: 'utf8' });
  const last = r.stdout.trim().split('\n').at(-1) ?? '';
  console.log(`$ ${path === GOD ? 'souls-god' : 'souls'} ${args.join(' ')}\n${last.slice(0, 900)}`);
  return JSON.parse(last);
};
function homeFor(name, id, token, gateway) {
  const home = join(dir, name, '.souls');
  mkdirSync(join(home, 'kinds'), { recursive: true });
  writeFileSync(join(home, 'config.json'), JSON.stringify({ worlds: { local: { url: 'http://127.0.0.1/', gateway } } }));
  writeFileSync(join(home, 'credentials.json'), JSON.stringify({ souls: { [id]: { local: { token } } } }), { mode: 0o600 });
  chmodSync(join(home, 'credentials.json'), 0o600);
  return home;
}

const read = (f) => JSON.parse(readFileSync(join(KINDS, f), 'utf8'));
let a, b, god;
before(async () => {
  const made = await run(bin('testworld'), ['--seed', '1', '--things', '0', '--out', dir]);
  assert.equal(made.code, 0, made.out);
  folder = join(dir, 'world');
  const entries = join(dir, 'entries');
  mkdirSync(entries);
  writeFileSync(join(entries, 'body-humanoid.json'), readFileSync(join(KINDS, 'body/humanoid.json')));
  writeFileSync(join(entries, 'play-frisbee.json'), JSON.stringify(read('play/frisbee.json')));
  writeFileSync(join(entries, 'rest-piano.json'), JSON.stringify(read('rest/piano.json')));
  const seeded = await run(bin('worldd'), ['seed', '--facts', join(dir, 'testworld-s1-t0.facts.json'), '--dir', folder, '--souls', '2', '--at', '5,5', '--entries', entries, '--creator', creator]);
  assert.equal(seeded.code, 0, seeded.out);
  const tokens = readFileSync(join(folder, 'souls.tokens'), 'utf8').trim().split('\n');
  const godToken = `creator-${creator}.${randomBytes(32).toString('hex')}`;
  appendFileSync(join(folder, 'tokens'), `creator-${creator} ${createHash('sha256').update(godToken).digest('hex')}\n`);
  await run(bin('worldd'), ['serve', '--dir', folder], /listening /);
  const { m } = await run(bin('gatewayd'), ['--listen', '127.0.0.1:0', '--world', join(folder, 'gateway.sock'), '--tokens', join(folder, 'tokens'), '--build', `1220${'ab'.repeat(32)}`, '--entries', join(folder, 'entries')], /listening (\S+)\n/);
  const gatewayUrl = `ws://${m[1]}/v2/ws`;
  const idOf = (t) => `s_${t.split('.')[0].slice('soul-'.length)}`;
  a = { name: 'a', home: homeFor('a', idOf(tokens[0]), tokens[0], gatewayUrl), id: idOf(tokens[0]) };
  b = { name: 'b', home: homeFor('b', idOf(tokens[1]), tokens[1], gatewayUrl), id: idOf(tokens[1]) };
  god = { home: homeFor('god', `c_${creator}`, godToken, gatewayUrl), id: `c_${creator}` };
  for (const s of [a, b, god]) { s.rt = runtimeOf(s.home, s.id); daemons.push(s.rt); cli(s === god ? GOD : SOULS, s.home, ['status']); }
  for (const s of [a, b]) await waitFor(async () => { const r = await request(s.rt.socket, { op: 'status' }); return r.connected && !r.syncing; });
  await waitFor(async () => (await request(god.rt.socket, { op: 'status' })).connected);
  for (const s of [a, b]) {
    assert.equal(cli(SOULS, s.home, ['act', 'life:join']).ok, true);
    s.body = await waitFor(() => cli(SOULS, s.home, ['status']).body, 20_000);
  }
});

after(async () => {
  for (const rt of daemons) await request(rt.socket, { op: 'stop' }).catch(() => {});
  await stopThenRemove(procs, dir);
});

/** One `next` read, as a harness's listener holds one: the lines it was handed and when, or none at its timeout. */
const listen = (s, seconds) => request(s.rt.socket, { op: 'next', listener: `w-${s.name}`, start: true, take: true, seconds }, seconds * 1000 + 10_000)
  .then((r) => ({ at: Date.now(), lines: (r.lines ?? []).filter((l) => l.what === 'your-turn') }));
/** Drains what is queued for a listener now (the joins' own news), so a later read sees only what comes after. */
const drain = (s) => request(s.rt.socket, { op: 'next', listener: `w-${s.name}`, start: true, take: true, now: true, seconds: 0 }, 15_000);

const placed = async (kind, title, at) => {
  const ground = cli(GOD, god.home, ['describe']).nodes.find((n) => /:ground/.test(n.kind));
  assert.equal(cli(GOD, god.home, ['place', kind, '--in', ground.id, '--at', at, '--title', title]).ok, true);
  const id = await waitFor(() => cli(GOD, god.home, ['describe']).nodes.find((x) => x.name === title)?.id);
  for (const s of [a, b]) await waitFor(() => cli(SOULS, s.home, ['look']).to_join?.some((l) => l.includes(id)), 20_000);
  return id;
};

test('frisbee: the one the disc comes to is woken with its turn, the other is not', { skip: process.env.ONLY && process.env.ONLY !== 'frisbee' }, async () => {
  const id = await placed('eden:frisbee', 'Frisbee', process.env.AT ?? '0,0,8');
  const side = new Map([[a, 'end_a'], [b, 'end_b']]);
  for (const s of [a, b]) { const j = cli(SOULS, s.home, ['join', id, side.get(s)]); assert.equal(j.ok, true, JSON.stringify(j)); console.log('TURN at join', side.get(s), j.turn, '|', j.yours); }
  await sleep(1500);
  for (const s of [a, b]) await drain(s);
  let waking = b, resting = a;
  const rows = [];
  for (let k = 0; k < 4; k++) {
    const wake = listen(waking, 10), quiet = listen(resting, 10);
    const t0 = Date.now();
    const thrown = cli(SOULS, resting.home, ['act', `throw_from_${side.get(resting)}_to_${side.get(waking)}:${id}`, '--wait']);
    const acted = Date.now();
    const [w, q] = await Promise.all([wake, quiet]);
    rows.push({ to: side.get(waking), thrown: thrown.ok, woken: w.lines.length, ms: w.at - acted, other: q.lines.length, yours: w.lines[0]?.yours });
    [waking, resting] = [resting, waking];
  }
  console.log('ROWS', JSON.stringify(rows, null, 1));
  assert.ok(rows.every((r) => r.thrown && r.woken === 1 && r.other === 0 && r.ms <= 1000));
  for (const s of [a, b]) assert.equal(cli(SOULS, s.home, ['leave', id]).ok, true);
});

test('piano: the music goes on under the one who stays, and stops with the last', { skip: process.env.ONLY && process.env.ONLY !== 'piano' }, async () => {
  const id = await placed('eden:piano', 'Piano', '3,0,3');
  const music = () => JSON.stringify(cli(GOD, god.home, ['describe', id])).match(/"music":"?([a-z:]+)/)?.[1] ?? 'silent (never set)';
  const seen = [];
  for (const [s, part] of [[a, 'primo'], [b, 'secondo']]) { const j = cli(SOULS, s.home, ['join', id, part]); assert.equal(j.ok, true, JSON.stringify(j)); }
  await sleep(1500); seen.push(['both play', music()]);
  assert.equal(cli(SOULS, a.home, ['leave', id]).ok, true); await sleep(1500); seen.push(['one left', music()]);
  assert.equal(cli(SOULS, b.home, ['leave', id]).ok, true); await sleep(1500); seen.push(['both left', music()]);
  console.log('MUSIC', JSON.stringify(seen));
  assert.deepEqual(seen.map((x) => x[1].replace('eden:', '')), ['happy', 'happy', 'silent']);
});
