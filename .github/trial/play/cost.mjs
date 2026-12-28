// What a tick costs with 200 people standing about and none, one and 500 things that look at who is near (#11548): testworld's ground served by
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

let soulHome, godHome, ground, folderOf;
before(async () => {
  const made = await run(bin('testworld'), ['--seed', '1', '--things', '0', '--out', dir]);
  assert.equal(made.code, 0, made.out);
  const folder = join(dir, 'world'), entries = join(dir, 'entries');
  mkdirSync(entries);
  for (const [to, from] of ENTRIES) writeFileSync(join(entries, to), readFileSync(resolve(S, 'kit/share/content/kinds', from)));
  const seeded = await run(bin('worldd'), ['seed', '--facts', join(dir, 'testworld-s1-t0.facts.json'), '--dir', folder, '--souls', '200', '--at', '5,5', '--entries', entries, '--creator', creator]);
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
  folderOf = folder;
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


const health = () => JSON.parse(readFileSync(join(folderOf, 'health.json'), 'utf8')).phases;
async function costs(what) {
  await sleep(6000);
  const a = health();
  await sleep(30_000);
  const b = health(), mean = {};
  for (const p of Object.keys(b)) mean[p] = +((b[p].mean_us * b[p].count - a[p].mean_us * a[p].count) / (b[p].count - a[p].count)).toFixed(1);
  console.log(`COST ${what}: µs a tick ${JSON.stringify(mean)}, together ${Object.values(mean).reduce((x, y) => x + y, 0).toFixed(1)}`);
}
test('what a tick costs', {timeout: 600_000}, async () => {
  console.log(JSON.stringify(health()).slice(0, 400));
  await costs('no such thing');
  define('statue');
  place('greeting_statue', '30,0,5');
  await costs('one statue');
  const ops = [];
  for (let x = 14; x < 39; x++) for (let z = 14; z < 34; z++) ops.push({op: 'place', name: ops.length % 50 + 1, kind: 'wish:greeting_statue', in: ground, at: [x, 0, z]});
  for (let i = 0; i < ops.length; i += 50) { const a = cli(GOD, godHome, ['batch', JSON.stringify(ops.slice(i, i + 50))], i > 0); assert.equal(a.ok, true, JSON.stringify(a).slice(0, 600)); }
  await costs('501 statues');
});
