// The rehearsal of retire-souls.mjs (#10952) on a real local world and no mind: a copy of a template that stays
// (v2/tools/dev/run.sh --copy --dir), with a figure that nobody lives in, one Soul of Ada's and two of Bea's, each with a
// flower it picked on the ground and one in its hand. The figure is exported, removed by its id, brought back and
// removed again; a list with Ada's Soul in it changes nothing, told to or not; Bea's two are retired while the
// world's machine takes no files, which the command says until it does, and a retired Soul is refused. One of them
// drives a car with Ada's Soul in it, and its body goes while the car is on its way: the car comes to a stand on the
// ground, what the driver held lies in it, and Ada's Soul gets out and drives it back. The other's body goes and
// what it held is put down; what they made stays, Ada's Soul stands and acts, the past from before still reads, and
// after a stop and a start nobody comes back. Ada's is the copy's own Soul, which a start of the copy starts again.
// The directory has a map of placed worlds, as a site's has: a wrapper beside the other programs gives it one (`mapped`),
// and a stand-in for the machine's host agent writes the world's two files, or refuses to (`HOST`).
// Run from v2/ after `cargo build -p directoryd -p gatewayd -p worldd -p testworld --locked`, the same for
// `-p assets --bin assets-check` and `-p directoryd --bin register-world`, replica's package in target/wasm-load/pkg, and
// `pnpm install`, whose CBOR library writes the car's course for the replica:
//   node --test tools/ops/tests/retire-souls.test.mjs
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { appendFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { freePorts } from '../../../../tools/playtest/arena/new-engine/world.mjs';
import { hookOnce } from '../../../../tools/playtest/observer/new-engine/stream.mjs';
import { holder, running } from '../../dev/copy.mjs';

const v2 = resolve(import.meta.dirname, '../../..');
const PKG = process.env.V2_REPLICA_PKG ?? join(v2, 'target/wasm-load/pkg'), BIN = process.env.V2_BIN ?? join(v2, 'target/debug');
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const plain = (kind) => kind.split('@')[0];
const last = (text) => text.trim().split('\n').at(-1);
const alive = (id) => { try { process.kill(id, 0); return true; } catch { return false; } };
async function until(what, f, ms = 30_000) {
  for (const end = Date.now() + ms; ; await sleep(250)) { const v = await f(); if (v) return v; assert.ok(Date.now() < end, `${what}: not within ${ms / 1000} s`); }
}

/** The host agent's stand-in, a program of its own (this one waits for its commands): `tokens` as host.mjs writes them, in
 *  the world's one folder, and a refusal while the file `refuse` is there. */
const HOST = `
import { createServer } from 'node:http';
import { existsSync, renameSync, writeFileSync } from 'node:fs';
const [port, key, world, refuse] = process.argv.slice(1);
createServer(async (req, res) => {
  let text = '';
  for await (const part of req) text += part;
  const say = (status, body) => { res.writeHead(status, { 'content-type': 'application/json' }); res.end(JSON.stringify(body)); };
  if (req.headers.authorization !== 'Bearer ' + key) return say(403, { refused: 'host-key-wrong' });
  const verb = req.url.split('/').at(-1), body = JSON.parse(text);
  if (verb === 'tokens') {
    if (existsSync(refuse)) return say(500, { refused: 'host-tokens-failed' });
    for (const [name, value] of [['tokens', body.tokens], ['tokens.souls', body.souls]]) {
      if (value === undefined) continue;
      writeFileSync(world + '/' + name + '.new', value, { mode: 0o600 });
      renameSync(world + '/' + name + '.new', world + '/' + name);
    }
    return say(200, { world: body.world });
  }
  return say(200, verb === 'presence' ? { presence: 'unavailable' } : {});
}).listen(Number(port), [127, 0, 0, 1].join('.'), () => console.log('listening'));
`;
/** The programs in BIN with a directory that has a map of its one placed world, once that world is seeded. */
function mapped(base, dir, host) {
  const at = join(base, 'bin'), map = join(base, 'map.json'), q = (s) => `'${s}'`;
  mkdirSync(at);
  mkdirSync(join(base, 'templates'));
  for (const f of readdirSync(BIN)) if (f !== 'directoryd') symlinkSync(join(BIN, f), join(at, f));
  const write = `const fs = require('fs'), [dir, map, root] = process.argv.slice(1), read = (f) => fs.readFileSync(dir + '/' + f, 'utf8');
    const instance = JSON.parse(read('world/world.json')).name, creator = read('creator').trim().replace('-', ':');
    fs.writeFileSync(map, JSON.stringify({ format: 'souls/world-authority/1', worldsRoot: root, worlds: { 'pond-village': { instance, creator } } }));`;
  writeFileSync(join(at, 'directoryd'), `#!/bin/sh
if [ -f ${q(join(dir, 'world/world.json'))} ]; then
  [ -f ${q(map)} ] || ${q(process.execPath)} -e ${q(write.replaceAll("'", '"'))} ${[dir, map, base].map(q).join(' ')} || exit 1
  [ -f ${q(join(dir, 'world/tokens'))} ] || : > ${q(join(dir, 'world/tokens'))}
  export DIRECTORYD_AUTHORITY_MAP=${q(map)} DIRECTORYD_TEMPLATES=${q(join(base, 'templates'))} DIRECTORYD_WORLD_STORE=${q(join(dir, 'store'))}
  export DIRECTORYD_HOST_KEY=${q(host.key)} DIRECTORYD_HOST_PORT=${host.port} SOULS_MACHINES=${q(join(base, 'no-machines.json'))}
fi
exec ${q(join(BIN, 'directoryd'))} "$@"
`, { mode: 0o700 });
  return at;
}

/** Starts run.sh with `args` and waits until it is ready with its Soul. */
async function begin(args, env) {
  const p = spawn('bash', [join(v2, 'tools/dev/run.sh'), ...args], { env: { ...process.env, ...env }, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  const c = { p, out: '' };
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { c.out += d; });
  c.closed = new Promise((ok) => p.on('close', ok));
  await until('the copy', () => { assert.equal(p.exitCode, null, c.out); return /^end /m.test(c.out); }, 240_000);
  c.dir = /^soul {2}(\S+)\/soul look/m.exec(c.out)?.[1];
  assert.ok(c.dir, `no Soul:\n${c.out}`);
  c.world = /^world (\S+)/m.exec(c.out)[1];
  return c;
}
/** Stops it as Ctrl-C does, and waits until no program of it is left. */
async function stop(c) {
  const ids = running(c.dir);
  process.kill(-c.p.pid, 'SIGINT');
  await c.closed;
  await until('its programs end', () => !ids.some(alive) && !holder(c.dir));
}
const command = (file) => (...words) => {
  const r = spawnSync(file, words, { encoding: 'utf8', timeout: 120_000 });
  try { return JSON.parse(last(r.stdout)); } catch { throw new Error(`${words.join(' ')}: ${r.stdout}${r.stderr}`); }
};
/** One more Soul of the copy, of the test person `person`, with a home of its own, as copy.smoke.mjs `more` makes them. */
async function another(c, k, person, name) {
  const file = join(c.dir, `soul-${k}`), say = command(file);
  writeFileSync(file, readFileSync(join(c.dir, 'soul'), 'utf8').replaceAll(`${c.dir}/home/.souls`, `${c.dir}/home-${k}/.souls`), { mode: 0o700 });
  mkdirSync(join(c.dir, `home-${k}`));
  const code = say('pair', c.world, '--name', name).code;
  const yes = await fetch(new URL('/v1/pair/approve', c.world), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code, confirm: true, test_person: person }) });
  assert.ok(yes.ok, `the approval answered ${yes.status}`);
  const began = say('start');
  assert.ok(began.started, JSON.stringify(began));
  appendFileSync(join(c.dir, 'pids'), `${began.pid}\n`);   // ended with the copy, as its programs are
  return say;
}

/** The world as its public past has it at `ms`, read as the page reads it (copy.smoke.mjs `moment`): id → node. */
let heard = () => {}, seq = 0;
async function moment(c, ms) {
  if (!seq) {
    hookOnce(PKG);
    globalThis.self = { postMessage: (m) => heard(m) };
    await import('../../../../apps/web/src/v2-engine/history-worker.ts');
  }
  const base = new URL(Object.values(JSON.parse(readFileSync(join(c.dir, 'routes.json'), 'utf8')).worlds)[0].history, c.world).href;
  const m = await new Promise((ok) => { heard = (m) => m.t !== 'ahead' && ok(m); globalThis.self.onmessage({ data: { base, seq: ++seq, at: ms * 1000, now: Date.now() * 1000 } }); });
  assert.equal(m.t, 'seeked', `${new Date(ms).toISOString()}: ${m.message}`);
  const now = new Map(m.s.nodes.map((n) => [n.id, n]));
  for (const t of m.s.timeline.transitions.filter((t) => t.at <= ms * 1000)) { for (const n of t.nodes) now.set(n.id, n); for (const id of t.removed) now.delete(id); }
  return now;
}
/** The replica's `courseAt` of a course as an export writes it, now. A copy of the package of its own: the page's worker,
 *  which `moment` runs, starts the other. */
let replica = null;
async function course(way) {
  replica ??= import(`${pathToFileURL(join(PKG, 'replica.js')).href}?course`).then(async (r) => { await r.default({ module_or_path: readFileSync(join(PKG, 'replica_bg.wasm')) }); return r; });
  const { encode } = await import('../../../../apps/web/node_modules/cborg/cborg.js');
  const value = (v) => (Array.isArray(v) ? v.map(value) : v?.map ? new Map(v.map.map(([k, x]) => [k, value(x)])) : v?.int ? BigInt(v.int) : v);
  return (await replica).courseAt(encode(value(way)), BigInt(Date.now()) * 1000n);
}
const inPast = (id) => id.replace(/-(\d+)$/, '.$1');

test('a figure nobody lives in goes by its id, and one account\'s Souls go by the list', { timeout: 900_000 }, async (t) => {
  // Short: the world's socket is in it, and a socket's path has room for about a hundred letters.
  const base = realpathSync(mkdtempSync(join(tmpdir().length > 40 ? '/tmp' : tmpdir(), 'retire-'))), dir = join(base, 'pond');
  let c = null, agent = null;
  t.after(async () => { if (c && c.p.exitCode === null && c.p.signalCode === null) await stop(c); agent?.kill('SIGTERM'); rmSync(base, { recursive: true, force: true }); });
  mkdirSync(join(base, 'page'));
  writeFileSync(join(base, 'page/index.html'), '<!doctype html><title>no page is looked at here</title>');
  const port = await freePorts(undefined, undefined, 6), key = randomBytes(32).toString('hex'), host = { key: join(base, 'host.key'), port: port + 5 }, refuse = join(base, 'refuse');
  writeFileSync(host.key, key, { mode: 0o600 });
  agent = spawn(process.execPath, ['--input-type=module', '-e', HOST, String(host.port), key, join(dir, 'world'), refuse], { stdio: ['ignore', 'pipe', 'inherit'] });
  await new Promise((ok, fail) => { agent.stdout.once('data', ok); agent.once('exit', (code) => fail(new Error(`the host agent's stand-in ended (${code})`))); });
  const env = { V2_BIN: mapped(base, dir, host), V2_REPLICA_PKG: PKG, V2_WEB: join(base, 'page') };
  c = await begin(['--copy', 'pond-village', '--dir', dir, '--port', String(port)], env);
  const god = command(join(dir, 'god')), directory = `http://${['127', 0, 0, 1].join('.')}:${port + 1}`;
  const did = (a) => { assert.ok(a.ok && (a.phase ?? 'done') === 'done', JSON.stringify(a).slice(0, 800)); return a; };
  let files = 0;
  /** Every thing of the world as its creator exports it, and how many Souls' bodies stand in it. */
  const world = () => {
    const file = join(base, `world-${++files}.json`), { bodies } = did(god('export', file));
    return { bodies, file, things: new Map(JSON.parse(readFileSync(file, 'utf8')).nodes.map((n) => [n.id, n])) };
  };

  // The Souls: Ada's Wren, the copy's own, and Bea's two.
  const souls = [{ name: 'Wren', say: command(join(dir, 'soul')) }, { name: 'Fern', say: await another(c, 1, 'Bea', 'Fern') }, { name: 'Moss', say: await another(c, 2, 'Bea', 'Moss') }];
  const [wren, ...beas] = souls, ground = god('describe').nodes.find((n) => plain(n.kind) === 'eden:ground').id;
  const put = (kind, at) => did(god('place', kind, '--in', ground, '--at', at)).names[1];
  for (const [k, s] of souls.entries()) {
    s.bed = put('eden:wildflowers', ['-6,0,-4', '-6,0,-9', '-12,0,-4'][k]);
    did(s.say('act', 'life:join', '--wait'));
    s.its = await until(`${s.name} is in the world`, () => { const at = s.say('status'); return at.body && at; });
    s.grant = s.its.soul.replace(/^s_/, 'soul-');
    const held = () => { const h = s.say('look', '--fresh').holding; return Array.isArray(h) ? h[0]?.id : undefined; };
    const pick = async () => { did(s.say('act', `pick:${s.bed}`, '--wait')); return until(`${s.name} holds a flower`, held); };
    s.made = await pick();
    did(s.say('set-down', s.made, 'here', '--wait'));
    s.held = await pick();
    assert.notEqual(s.held, s.made);
  }

  // The figure: a body's kind placed as a thing, with no Soul. By its id: a copy, out, back, and out again.
  const figure = put('eden:humanoid', '-9,0,-11');
  const first = world();
  assert.equal(first.bodies, 3, 'the figure is no Soul\'s body');
  assert.equal(plain(first.things.get(figure).kind), 'eden:humanoid', 'the copy from before holds it');
  did(god('remove', figure));
  assert.equal(world().things.has(figure), false);
  did(god('undo'));
  assert.deepEqual(world().things.get(figure)?.pose, first.things.get(figure).pose, 'it stands again where it stood');
  did(god('remove', figure));
  const before = world();
  assert.deepEqual([before.things.has(figure), before.bodies], [false, 3], 'gone, and every Soul is there');
  for (const s of souls) assert.deepEqual([before.things.has(s.made), before.things.has(s.held)], [true, false], `${s.name}'s flowers: one lies there, one is in its hand`);
  await sleep(1500); const then = Date.now(); await sleep(1500);

  // The command, run as an operator runs it.
  const bea = (await (await fetch(new URL('/v1/account/test-sign-in', directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ name: 'Bea' }) })).json()).account;
  const account = join(base, 'account');
  writeFileSync(account, bea, { mode: 0o600 });
  const retire = (list, ...more) => {
    const r = spawnSync(process.execPath, [join(v2, 'tools/ops/retire-souls.mjs'), '--account', account, ...list.map((s) => s.grant), '--directory', directory, ...more], { encoding: 'utf8', timeout: 200_000 });
    assert.ok(!(r.stdout + r.stderr).includes(bea), 'the account is never named');
    return r;
  };
  // A second device of Fern's owner: its pairing is approved, and it has not come for its key.
  const post = async (path, body) => (await fetch(new URL(path, directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })).json();
  const secret = randomBytes(32).toString('hex');
  const asked = await post('/v1/pair/request', { secret_hash: createHash('sha256').update(secret).digest('hex'), device: 'another device', label: 'an agent', soul: beas[0].grant, world: 'pond-village', scope: 'soul' });
  const yes = await post('/v1/pair/approve', { code: asked.code, confirm: true, test_person: 'Bea' });
  assert.ok(asked.code && !yes.refused, JSON.stringify([asked, yes]));
  const notices = () => readFileSync(join(dir, 'world/tokens.souls'), 'utf8'), kept = notices();
  const record = join(base, 'record');
  for (const more of [[], ['--yes', '--record', record]]) {
    const mixed = retire([...beas, wren], ...more);
    assert.equal(mixed.status, 1, mixed.stdout + mixed.stderr);
    assert.match(mixed.stdout, /REFUSED, the whole list\. Nothing was changed: 1 of 3 may not go[^]*Wren .*REFUSED not-yours/);
  }
  // The command stops at the list it is shown. Told to all the same, as if Wren had changed hands in between, the
  // directory itself refuses.
  const told = await fetch(new URL('/v1/pair/operator/retire-list', directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ account: bea, souls: [...beas, wren].map((s) => s.grant), confirm: true }) });
  const said = await told.json();
  assert.deepEqual([told.status, said.refused, said.souls.map((s) => s.refused)], [409, 'list-refused', [null, null, 'not-yours']]);
  const shown = retire(beas);
  assert.equal(shown.status, 0, shown.stderr);
  assert.match(shown.stdout, /^2 Souls of this account would be retired, for good:\n {4}Fern {2}pond-village .*1 approved pairing with a key nobody has collected.*\n {4}Moss {2}pond-village (?!.*approved pairing)[^]*Nothing was changed/);
  await sleep(3000);
  assert.deepEqual([notices(), world().bodies], [kept, 3], 'a refused list and a shown one change nothing');
  for (const s of souls) assert.equal(s.say('status').body, s.its.body);

  // Fern drives a car and Ada's Wren is in it beside her.
  const START = [-20, -30], FAR = [110, -110], car = put('eden:open_car', `${START[0]},0,${START[1]}`), [fern] = beas;
  const act = (s, ...words) => did(s.say('act', ...words, '--wait'));
  // Sent and not waited for: the act ends when the car is there.
  const steer = (s, [x, z]) => { const a = s.say('act', `carrier:steer:${car}`, `x=${x}`, `z=${z}`); assert.ok(a.ok && a.sent, JSON.stringify(a).slice(0, 800)); };
  const metres = ([x, z], [u, w]) => Math.hypot(x - u, z - w);
  /** The car as it stands on the ground: where, m. */
  const stands = () => { const n = world().things.get(car); assert.equal(n?.parent, ground); return n.pose.at.map((v) => Number(v) / 1e6); };
  const flat = ([x, , z]) => [x, z];
  /** Where the car is on its way now, m, and how fast, m/s, by the formula the world moves it by; null while it stands. */
  const going = async () => {
    const way = world().things.get(car).fields['80'];   // its course (replica `schedule::F_COURSE`)
    if (!way?.map.length) return null;
    const v = await course(way).then((v) => Array.from(v, Number), (e) => { if (/before-track-start/.test(e)) return null; throw e; });
    if (!v) return null;
    return { at: [v[0] / 1e6, v[2] / 1e6], speed: Math.hypot(v[3], v[5]) / 1e6 };
  };
  act(fern, `ride:${car}`);
  act(wren, `board:${car}`);
  const not = wren.say('act', `carrier:steer:${car}`, 'x=0', 'z=-60', '--wait');
  assert.match(JSON.stringify(not), /not-its-driver/, 'Wren is in it, and Fern has the wheel');

  // The world's machine takes no files: they are retired, and the command says that the world has not taken them.
  writeFileSync(refuse, '');
  const done = retire(beas, '--yes', '--record', record), pending = /PENDING: retired in the directory, not yet taken by world pond-village\./;
  assert.equal(done.status, 1, done.stdout + done.stderr);
  assert.match(done.stdout, /^Retired 2 Souls in the directory, for good/);
  assert.match(done.stdout, pending);
  assert.deepEqual(readFileSync(record, 'utf8').trim().split('\n').map((l) => Object.keys(JSON.parse(l))[1]), ['about_to_retire', 'retired']);

  await sleep(3000);
  assert.deepEqual([notices(), world().bodies], [kept, 3], 'the bodies stand, as the command said');
  const still = retire(beas, '--check');
  assert.equal(still.status, 1);
  assert.match(still.stdout, pending);
  // On its way, some 150 m, when the world hears of it: it goes, and is farther on a second later.
  assert.equal(await going(), null, 'the car stands before it is steered');
  steer(fern, FAR);
  const one = await until('the car goes', async () => { const g = await going(); return g?.speed > 1 && g; });
  await sleep(1000);
  const two = await going();
  rmSync(refuse);
  assert.ok(two?.speed > 1 && metres(two.at, one.at) > 1, `the car moves: ${JSON.stringify([one, two])}`);
  t.diagnostic(`when the world could hear of it the car was ${metres(two.at, START).toFixed(1)} m on, at ${two.speed.toFixed(1)} m/s`);
  const now = retire(beas, '--check');
  assert.equal(now.status, 0, now.stdout + now.stderr);
  assert.match(now.stdout, /^2 Souls are retired:[^]*Every world's files are written/);

  assert.equal((await post('/v1/pair/poll', { secret })).refused, 'soul-retired', 'a retired Soul is refused');

  /** Bea's are gone, all that was made is there, and Ada's stands where it was, its flower in its hand, and walks. */
  const holds = (when) => {
    const now = world();
    assert.equal(now.bodies, 1, `${when}: one body stands`);
    // The count is of bodies with a Soul: one that had lost its Soul would be among the things.
    for (const s of beas) assert.equal(now.things.has(s.its.body), false, `${when}: ${s.name}'s body is gone`);
    for (const s of beas) for (const id of [s.made, s.held]) assert.equal(now.things.get(id)?.parent, id === fern.held ? car : ground, `${when}: ${s.name}'s flower lies ${id === fern.held ? 'in the car' : 'on the ground'}`);
    assert.deepEqual([now.things.has(wren.made), now.things.has(wren.held)], [true, false], `${when}: Wren's flowers are as they were`);
    assert.equal(now.things.has(figure), false, `${when}: the figure is gone`);
    assert.equal(wren.say('status').body, wren.its.body, `${when}: Wren is itself`);
    for (const to of ['mother-duck', 'bank-bench']) did(wren.say('act', to, '--wait'));
  };
  await until('Bea\'s bodies go', () => world().bodies === 1, 60_000);

  // The car stands on the ground, short of where it was going, with the flower in it; Ada's Soul gets out and drives it back.
  let at = START, looks = 0;
  await until('the car stands', async () => { const was = at; await sleep(2000); at = flat(stands()); looks++; return metres(at, START) > 1 && metres(at, was) === 0; }, 60_000);
  const [, high] = stands(), lies = world().things.get(fern.held);
  t.diagnostic(`the car stands at ${at.map((v) => v.toFixed(1))} m, ${metres(at, START).toFixed(1)} m on and ${metres(at, FAR).toFixed(1)} m short, after ${looks} looks; the driver's flower lies in it at ${lies.pose.at.map((v) => (Number(v) / 1e6).toFixed(2))} m`);
  assert.ok(metres(at, FAR) > 5, 'its driver went while it was on its way');
  assert.ok(Math.abs(high) < 0.1, `it stands on the ground: ${high} m`);
  assert.equal(lies.parent, car, 'what the driver held lies in the car');
  assert.ok(lies.pose.at.every((v, k) => Math.abs(Number(v)) / 1e6 <= [0.85, 1.4, 1.85][k]), `inside it: ${lies.pose.at}`);
  act(wren, 'rise');
  act(wren, `ride:${car}`);
  steer(wren, START);
  await until('the car is back', () => metres(flat(stands()), START) < 0.5, 60_000);
  act(wren, 'rise');
  assert.equal(world().things.get(fern.held)?.parent, car, 'the flower went with it');
  holds('retired');
  const again = retire(beas, '--yes', '--record', join(base, 'again'));
  assert.equal(again.status, 1);
  assert.match(again.stdout, /2 of 2 may not go[^]*REFUSED soul-retired/);

  // The past from before: every body stands in it. Its open minute is in it some seconds after it closes.
  const past = async (when) => {
    const was = await until(`the past, ${when}`, async () => { const m = await moment(c, then).catch(() => null); return m?.has(inPast(wren.its.body)) && m; }, 120_000);
    for (const s of souls) for (const id of [s.its.body, s.made, s.held]) assert.ok(was.has(inPast(id)), `${when}: ${s.name}'s ${id === s.its.body ? 'body' : 'flower'} is in the past`);
  };
  await past('while it runs');

  await stop(c);
  c = await begin(['--dir', dir], env);
  for (const s of beas) { try { s.say('start'); } catch { /* its key is gone: how it says so is the client's */ } }
  await sleep(5000);
  // Whether or not such a start said it began, its client may be running: ended with the copy, as `another` ends its own.
  for (const k of [1, 2]) {
    const homes = join(c.dir, `home-${k}/.souls/souls`);
    for (const h of readdirSync(homes)) try { appendFileSync(join(c.dir, 'pids'), `${JSON.parse(readFileSync(join(homes, h, 'runtime/daemon.lock'), 'utf8')).pid}\n`); } catch { /* it runs no more */ }
  }
  holds('after a restart');
  await past('after a restart');
});
