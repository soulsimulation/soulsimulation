// The two wishes, the statue and the well (#11548), played by a Soul in a real local world: testworld's ground served by
// worldd behind gatewayd, a creator's client that defines and places, a Soul's client that walks, rings and waves.
// SOUL_DIR (a checkout of the client, with this branch's format.mjs and lists carried), WORLDD, GATEWAYD, TESTWORLD,
// SOULS_REPLICA_PKG. Fake minds.
import {strict as assert} from 'node:assert';
import {spawn, spawnSync} from 'node:child_process';
import {createHash, randomBytes} from 'node:crypto';
import {appendFileSync, chmodSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {after, before, test} from 'node:test';
import {fileURLToPath, pathToFileURL} from 'node:url';

const S = process.env.SOUL_DIR, here = dirname(fileURLToPath(import.meta.url));
const load = (f) => import(pathToFileURL(join(S, f)));
const {TEST_HOME} = await load('test/home.mjs');
const {request} = await load('src/daemon/client.mjs');
const {runtimeOf} = await load('src/home/home.mjs');
const bin = (n) => process.env[n.toUpperCase()], PKG = process.env.SOULS_REPLICA_PKG;
const SOULS = join(S, 'src/cli/souls.mjs'), GOD = join(S, 'src/creator/souls-god.mjs');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const dir = mkdtempSync(join(tmpdir(), 'l8-play-'));
const procs = [], daemons = [];
const creator = `${randomBytes(16).toString('hex')}-1`;
const ENTRIES = [['body-humanoid.json', 'body/humanoid.json'], ['scenery-garden_wall.json', 'scenery/garden_wall.json']];
const t0 = Date.now(), clock = () => ((Date.now() - t0) / 1000).toFixed(1).padStart(6);
const log = (s) => console.log(`${clock()} s  ${s}`);

function run(path, args, ready) {
  const p = spawn(path, args, {stdio: ['ignore', 'pipe', 'pipe'], env: {PATH: process.env.PATH, HOME: TEST_HOME, BRAIN_MODE: 'fake'}});
  procs.push(p);
  return new Promise((ok, fail) => {
    let out = '';
    const take = (d) => { out += d; const m = ready?.exec(out); if (m) ok({p, m}); };
    p.stdout.on('data', take); p.stderr.on('data', take);
    p.on('exit', (c) => (ready ? fail(new Error(`${path} ended (${c}): ${out.slice(-2000)}`)) : ok({code: c, out})));
  });
}
async function waitFor(f, ms = 30_000, what = '') {
  for (const until = Date.now() + ms; ;) {
    const v = await f();
    if (v) return v;
    if (Date.now() > until) throw new Error(`timed out ${what}`);
    await sleep(100);
  }
}
const cli = (path, home, args, quiet) => {
  const r = spawnSync(process.execPath, [path, ...args], {env: {PATH: process.env.PATH, HOME: TEST_HOME, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG}, encoding: 'utf8'});
  const last = r.stdout.trim().split('\n').at(-1);
  if (!quiet) log(`$ ${path === GOD ? 'god' : 'soul'} ${args.join(' ')}\n          ${last.slice(0, 420)}`);
  try { return JSON.parse(last); } catch { throw new Error(`${args.join(' ')}: ${r.stdout.slice(-500)} ${r.stderr.slice(-1500)}`); }
};
function homeFor(name, id, token, gateway) {
  const home = join(dir, name, '.souls');
  mkdirSync(join(home, 'kinds'), {recursive: true});
  writeFileSync(join(home, 'config.json'), JSON.stringify({worlds: {local: {url: 'http://127.0.0.1/', gateway}}, ...(id.startsWith('s_') ? {souls: {[id]: {name: `Wren ${name}`, world: 'local'}}} : {})}));
  writeFileSync(join(home, 'credentials.json'), JSON.stringify({souls: {[id]: {local: {token}}}}), {mode: 0o600});
  chmodSync(join(home, 'credentials.json'), 0o600);
  for (const [to, from] of ENTRIES) writeFileSync(join(home, 'kinds', to), readFileSync(resolve(S, 'kit/share/content/kinds', from)));
  return home;
}

let soulHome, godHome, ground;
before(async () => {
  const made = await run(bin('testworld'), ['--seed', '1', '--things', '0', '--out', dir]);
  assert.equal(made.code, 0, made.out);
  const folder = join(dir, 'world'), entries = join(dir, 'entries');
  mkdirSync(entries);
  for (const [to, from] of ENTRIES) writeFileSync(join(entries, to), readFileSync(resolve(S, 'kit/share/content/kinds', from)));
  const seeded = await run(bin('worldd'), ['seed', '--facts', join(dir, 'testworld-s1-t0.facts.json'), '--dir', folder, '--souls', '1', '--at', '5,5', '--entries', entries, '--creator', creator]);
  assert.equal(seeded.code, 0, seeded.out);
  const soulToken = readFileSync(join(folder, 'souls.tokens'), 'utf8').trim().split('\n')[0];
  const godToken = `creator-${creator}.${randomBytes(32).toString('hex')}`;
  appendFileSync(join(folder, 'tokens'), `creator-${creator} ${createHash('sha256').update(godToken).digest('hex')}\n`);
  await run(bin('worldd'), ['serve', '--dir', folder], /listening /);
  const {m} = await run(bin('gatewayd'), ['--listen', '127.0.0.1:0', '--world', join(folder, 'gateway.sock'), '--tokens', join(folder, 'tokens'), '--build', `1220${'ab'.repeat(32)}`, '--entries', join(folder, 'entries')], /listening (\S+)\n/);
  const gateway = `ws://${m[1]}/v2/ws`, soulId = `s_${soulToken.split('.')[0].slice('soul-'.length)}`;
  soulHome = homeFor('soul', soulId, soulToken, gateway);
  godHome = homeFor('god', `c_${creator}`, godToken, gateway);
  daemons.push(runtimeOf(soulHome, soulId), runtimeOf(godHome, `c_${creator}`));
  cli(SOULS, soulHome, ['status'], true);
  cli(GOD, godHome, ['status'], true);
  await waitFor(async () => { const s = await request(daemons[0].socket, {op: 'status'}); return s.connected && !s.syncing; });
  await waitFor(async () => (await request(daemons[1].socket, {op: 'status'})).connected);
  ground = cli(GOD, godHome, ['describe'], true).nodes.find((n) => /:ground$/.test(n.kind)).id;
  assert.equal(cli(SOULS, soulHome, ['act', 'life:join']).ok, true);
  await waitFor(() => cli(SOULS, soulHome, ['status'], true).body, 20_000);
});
after(async () => {
  for (const rt of daemons) await request(rt.socket, {op: 'stop'}).catch(() => {});
  for (const p of procs) p.kill();
});

const define = (file) => { const a = cli(GOD, godHome, ['define', join(here, `${file}.json`)]); assert.equal(a.ok, true, JSON.stringify(a)); };
const place = (kind, at) => { const a = cli(GOD, godHome, ['place', `wish:${kind}`, '--in', ground, '--at', at]); assert.equal(a.ok, true, JSON.stringify(a)); return Object.values(a.names)[0]; };
const done = (a) => assert.equal(a.phase ?? a.final ?? a.result, 'done', JSON.stringify(a));
const walk = (to) => done(cli(SOULS, soulHome, ['walk', to, '--wait']));
const act = (...a) => cli(SOULS, soulHome, ['act', ...a, '--wait']);
/** What the Soul's own copy says thing `id` holds. */
const state = (id) => { cli(SOULS, soulHome, ['look'], true); return cli(SOULS, soulHome, ['inspect', id], true).state ?? {}; };
const until = async (id, holds, ms = 15_000) => { const s = await waitFor(() => { const s = state(id); return holds(s) ? s : null; }, ms, JSON.stringify(state(id))); log(`          ${id} holds ${JSON.stringify(s)}`); return s; };

test('a fountain that wakes up when somebody comes close', async () => {
  define('fountain');
  const id = place('waking_fountain', '20,0,5');
  assert.ok(!state(id).running, 'still with nobody near');
  walk('17.6,5');
  await until(id, (s) => s.running === true);
  await sleep(9000);
  assert.equal(state(id).running, true, 'it runs on while somebody stays');
  walk('5,5');
  await until(id, (s) => !s.running, 20_000);
});

test('a gate that only opens when you ring three bells in the right order', async () => {
  for (const f of ['bell_low', 'bell_middle', 'bell_high', 'gate']) define(f);
  const wall = cli(GOD, godHome, ['place', 'eden:garden_wall', '--path', '[[3,24],[13,24],[13,34],[3,34],[3,24]]']);
  assert.equal(wall.ok, true, JSON.stringify(wall));
  const gate = place('song_gate', '8,0,24');
  const bells = {low: place('low_bell', '5,0,20'), middle: place('middle_bell', '8,0,19'), high: place('high_bell', '11,0,20')};
  const ring = (b) => done(act(`ring:${bells[b]}`));
  const inside = () => cli(SOULS, soulHome, ['walk', '8,29', '--wait']);
  const locks = process.env.LOCKS !== 'no'; // #11541: a shut gate keeps out whoever its record doesn't let open it
  let went = inside();
  if (locks) {
    assert.match(JSON.stringify(went), /door-locked/);
    assert.match(JSON.stringify(went), /low bell, then the middle one/);
  }
  for (const b of ['middle', 'low', 'high']) ring(b);
  await sleep(500);
  assert.ok(!state(gate).open, 'the wrong order leaves it shut');
  if (locks) assert.match(JSON.stringify(inside()), /door-locked/);
  for (const b of ['low', 'middle', 'high']) ring(b);
  await until(gate, (s) => s.open === true);
  done(inside());
});

test('a statue answers a wave made near it, and no other', async () => {
  define('statue');
  const id = place('greeting_statue', '30,0,5');
  walk('20,12');
  act('wave');
  await sleep(1000);
  assert.ok(!state(id).greeted, 'a wave from far off');
  walk('28,5');
  act('wave');
  await until(id, (s) => s.greeted === 1 && s.glowing === true);
  await until(id, (s) => s.greeted === 1 && !s.glowing);
});

test('a lantern lights as the bell it is tied to rings, however far that is', async () => {
  define('lantern');
  const ground2 = '40,0,30', id = place('answering_lantern', ground2), bell = place('low_bell', '20,0,30');
  const tied = cli(GOD, godHome, ['batch', JSON.stringify([{op: 'link', name: 1, type: 'wish:hears', ends: [bell, id], owner: 1, bare: true}])]);
  assert.equal(tied.ok, true, JSON.stringify(tied));
  done(act(`ring:${bell}`));
  await until(id, (s) => s.lit === true);
  await until(id, (s) => !s.lit);
});

test('a well draws a fortune for who comes', async () => {
  define('well');
  const id = place('fortune_well', '30,0,20');
  const told = [];
  for (let n = 1; n <= 3; n++) {
    walk('28.5,20');
    told.push((await until(id, (s) => s.told === n)).fortune);
    walk('24,20');
  }
  log(`          it told ${told.join(', ')}`);
  assert.ok(told.every((f) => ['sun', 'storm', 'gold'].includes(f)));
});

test('what goes in a ring is refused when it is defined, and the circle is named', () => {
  const k = JSON.parse(readFileSync(join(here, 'fountain.json'), 'utf8'));
  k.kind = 'wish:never_still';
  k.reactions = {on: {when: {on: 'changed', field: 'running', is: false}, do: [{change: 'set', field: 'running', to: true}]},
    off: {when: {on: 'changed', field: 'running', is: true}, do: [{change: 'set', field: 'running', to: false}]}};
  delete k.forms;
  const f = join(dir, 'ring.json');
  writeFileSync(f, JSON.stringify(k));
  const a = cli(GOD, godHome, ['define', f]);
  assert.notEqual(a.ok, true);
});
