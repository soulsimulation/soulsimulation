// #9623: `run.sh --copy pond-village` with real local programs and no mind: a Soul walks in the copy, every answer names
// the copy and its build, nothing of the shell's environment is in its programs, nothing listens off this machine, and
// however it ends (stopped, killed, a program of it fallen over) no process and no folder is left. The second copy is of
// the first one's world as its creator exported it, its kinds named as another release would name them. The last stays
// (`--dir`, #10887): it is built in, stopped, killed and gone on with, its past is read as the page reads it, and it goes
// on without that past too. An engine that cannot read it leaves it as it was, and --back puts one from before in its place.
// Run as pair.smoke.mjs is; V2_BIN, V2_REPLICA_PKG and V2_WEB name prebuilt ones.
import assert from 'node:assert/strict';
import { execFile, spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { networkInterfaces, tmpdir } from 'node:os';
import { join } from 'node:path';
import { freePorts } from '../../../tools/playtest/arena/new-engine/world.mjs';
import { hookOnce } from '../../../tools/playtest/observer/new-engine/stream.mjs';
import { holder, running } from './copy.mjs';
import { kept } from './export-file.mjs';

const PLANTED = 'folder:/planted-by-the-smoke';
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const started = [];
process.on('exit', () => { for (const p of started) if (p.exitCode === null && p.signalCode === null) p.kill('SIGTERM'); });

const RUN = join(import.meta.dirname, 'run.sh');
async function copy(...of) {
  const port = await freePorts(undefined, undefined, 5);
  const c = await begin(['--copy', ...(of.length ? of : ['pond-village']), '--port', String(port)]);
  console.log(`a copy of ${/\.json$/.test(of[0]) ? 'an export' : 'pond-village'} in ${c.took} s, ${c.ids.length} processes`);
  return Object.assign(c, { port });
}
async function begin(asked, env = {}) {
  const t0 = Date.now(), p = spawn('bash', [RUN, ...asked], { env: { ...process.env, WORLDD_STORE: PLANTED, SOULS_BACKUP_URL: PLANTED, ...env }, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  started.push(p);
  const c = { p, out: '' };
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { c.out += d; });
  c.closed = new Promise((ok) => p.on('close', ok));
  while (!/^end /m.test(c.out)) { assert.ok(p.exitCode === null && Date.now() - t0 < 210_000, c.out); await sleep(100); }
  c.dir = /^soul {2}(\S+)\/soul look/m.exec(c.out)?.[1];
  assert.ok(c.dir, `no test Soul:\n${c.out}`);
  c.world = /^world (\S+)/m.exec(c.out)[1];
  c.build = /build (1220[0-9a-f]{64})/.exec(c.out)[1];
  c.ids = running(c.dir);
  assert.ok(c.ids.length >= 5, `its five programs: ${c.ids}`);
  const home = `${realpathSync(c.dir)}/home/`, args = (id) => spawnSync('ps', ['-ww', '-o', 'args=', '-p', String(id)], { encoding: 'utf8' }).stdout;
  assert.equal(c.ids.some((id) => args(id).includes(home)), asked.includes('--with-soul'), `a Souls client runs only when it is asked for: ${c.ids.map(args)}`);
  c.took = ((Date.now() - t0) / 1000).toFixed(1);
  return c;
}
/** A command of the copy's Soul. The first starts its client: it is held of that too that it ends with the copy. */
function soul(c, ...words) {
  const did = JSON.parse(spawnSync(join(c.dir, 'soul'), words, { encoding: 'utf8', timeout: 120_000 }).stdout.trim().split('\n').at(-1));
  if (!c.used) Object.assign(c, { used: true, ids: running(c.dir) });
  return did;
}
const god = (c, ...words) => JSON.parse(spawnSync(join(c.dir, 'god'), words, { encoding: 'utf8', timeout: 120_000 }).stdout.trim().split('\n').at(-1));
/** Three more Souls of the copy, each with a home of its own in its folder, as `copy.mjs soul` makes the first. */
async function more(c) {
  const all = [(...words) => soul(c, ...words)], text = readFileSync(join(c.dir, 'soul'), 'utf8');
  for (let k = 1; k < 4; k++) {
    const file = join(c.dir, `soul-${k}`), say = (...words) => JSON.parse(spawnSync(file, words, { encoding: 'utf8', timeout: 120_000 }).stdout.trim().split('\n').at(-1));
    writeFileSync(file, text.replaceAll(`${c.dir}/home/.souls`, `${c.dir}/home-${k}/.souls`), { mode: 0o700 });
    mkdirSync(join(c.dir, `home-${k}`));
    const yes = await fetch(new URL('/v1/pair/approve', c.world), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: say('pair', c.world, '--name', `Wren ${k + 1}`).code, confirm: true, test_person: 'Ada' }) });
    assert.ok(yes.ok, `the approval answered ${yes.status}`);
    const began = say('start');
    assert.ok(began.started, JSON.stringify(began));
    appendFileSync(join(c.dir, 'pids'), `${began.pid}\n`);   // ended with the copy, as its programs are
    assert.equal(say('act', 'life:join', '--wait').phase, 'done');
    all.push(say);
  }
  return all;
}
/** The copy's world as its creator, the test person Ada, exports it to `file`. */
function exported(c, file) {
  const did = god(c, 'export', file);
  assert.ok(did.ok, JSON.stringify(did));
  return JSON.parse(readFileSync(file, 'utf8'));
}
/** The things of a world a copy takes, however their ids and kinds are named: how many of each kind, and where each
 *  stands. */
const things = (w) => kept(w).nodes.map((n) => `${n.kind.split('@')[0]} ${n.pose?.slot ?? ''} ${n.pose?.at} ${n.pose?.orientation} ${Object.keys(n.fields).length} ${n.links?.length ?? 0}`).sort();
/** The kinds a world's creator made: the full name and the record of each (those the engine writes itself have none). */
const made = (w) => w.nodes.filter((n) => n.kind.startsWith('souls:kind@') && n.fields[2].hex).map((n) => [n.fields[1], n.fields[2].hex]).sort();
/** A model file of boxes, `[x0, y0, z0, x1, y1, z1]` each, in metres: there is none in the repository to upload. */
function boxes(...all) {
  const faces = [[2, 6, 7, 3], [0, 1, 5, 4], [1, 3, 7, 5], [0, 4, 6, 2], [4, 5, 7, 6], [0, 2, 3, 1]];   // each outward, by its corners' bits: x 4, y 2, z 1
  const points = all.flatMap((b) => faces.flatMap(([p, q, r, s]) => [p, r, q, p, s, r]).map((c) => [b[c & 4 ? 3 : 0], b[c & 2 ? 4 : 1], b[c & 1 ? 5 : 2]]));
  const bin = Buffer.from(new Float32Array(points.flat()).buffer), side = (of) => [0, 1, 2].map((k) => of(...points.map((p) => Math.fround(p[k]))));
  let text = JSON.stringify({ asset: { version: '2.0' }, buffers: [{ byteLength: bin.length }], bufferViews: [{ buffer: 0, byteLength: bin.length }],
    accessors: [{ bufferView: 0, componentType: 5126, count: points.length, type: 'VEC3', min: side(Math.min), max: side(Math.max) }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }], nodes: [{ mesh: 0 }], scenes: [{ nodes: [0] }], scene: 0 });
  text += ' '.repeat(-text.length & 3);
  const part = (type, b) => { const h = Buffer.alloc(8); h.writeUInt32LE(b.length); h.write(type, 4, 'latin1'); return Buffer.concat([h, b]); };
  const body = Buffer.concat([part('JSON', Buffer.from(text)), part('BIN\0', bin)]), head = Buffer.alloc(12);
  head.write('glTF', 'latin1'); head.writeUInt32LE(2, 4); head.writeUInt32LE(12 + body.length, 8);
  return Buffer.concat([head, body]);
}
const alive = (id) => { try { process.kill(id, 0); return true; } catch { return false; } };
async function nothingLeft(c, how) {
  for (const end = Date.now() + 20_000; existsSync(c.dir) || c.ids.some(alive);) { assert.ok(Date.now() < end, `${how}: left ${c.ids.filter(alive)} ${existsSync(c.dir) ? c.dir : ''}`); await sleep(100); }
  console.log(`${how}: no process and no folder left`);
}

// The first is drawn too (`--page`, #9856): what is held of a copy here is held of its page's program.
let c = await copy('pond-village', '--page');
assert.ok(c.ids.length >= 6, `the page's launcher is one more: ${c.ids}`);
assert.match(c.out, /^soul .*\(not started: .*--with-soul/m); assert.match(c.out, /^god .*\(not started: /m);
// The first command of each at once, as agents send them: the two clients share a home, and neither start breaks the other's.
const [answered, creator] = await Promise.all([['soul', 'status'], ['god', 'status']].map(([of, ...words]) => new Promise((ok, no) => {
  execFile(join(c.dir, of), words, { timeout: 120_000, maxBuffer: 1 << 26 }, (e, out, err) => (e ? no(new Error(`${of}: ${err}`)) : ok(JSON.parse(out.trim().split('\n').at(-1)))));
})));
Object.assign(c, { used: true, ids: running(c.dir) });
assert.ok(answered.ok !== false && creator.connected, JSON.stringify([answered, creator]).slice(0, 600));
assert.ok(c.ids.length >= 8, `and with those commands its Soul's client and its creator's: ${c.ids}`);
let status = answered; // the first answer may come before its client has the world
for (const end = Date.now() + 60_000; !status.connected; await sleep(250), status = soul(c, 'status')) assert.ok(Date.now() < end, 'the Soul did not connect');
const slug = new URL(c.world).pathname.split('/')[2];
assert.equal(slug, `pond-village-copy-${c.build.slice(4, 12)}`);
if (process.env.V2_BIN) assert.equal(c.build, `1220${createHash('sha256').update(readFileSync(join(process.env.V2_BIN, 'worldd'))).digest('hex')}`);
for (const path of ['v1/config', 'v1/bootstrap', 'soul.mjs', 'v2/entries', 'no-such-page', '']) {
  const r = await fetch(new URL(path, c.world));
  await r.arrayBuffer();
  assert.equal(r.headers.get('x-souls-copy'), `pond-village; build=${c.build}`, `/${path} (${r.status}) does not say it is a copy`);
}
const drawn = await (await fetch(c.world, { headers: { accept: 'text/html' } })).text();
assert.equal(JSON.parse(/"v2World":("[^"]*")/.exec(drawn)?.[1] ?? 'null'), slug, `its address is the drawn page of it: ${drawn.slice(0, 300)}`);
// The page is the copy's own: another build of the same checkout meanwhile (a second copy, after a change) is not shown by this one.
const built = join(import.meta.dirname, '../../../apps/web/dist/index.html'), bytes = readFileSync(built);
writeFileSync(built, 'another build');
try { assert.doesNotMatch(await (await fetch(c.world, { headers: { accept: 'text/html' } })).text(), /another build/, 'a copy that runs keeps its page'); } finally { writeFileSync(built, bytes); }
const [model] = Object.entries(JSON.parse(readFileSync(join(import.meta.dirname, '../../../worlds/core-assets/index.json'), 'utf8')).assets).find(([, a]) => a.name === 'oak-tree-1-pack');
for (const path of [`asset-view/${model}.glb`, '/modular/humanoid/kit.json']) assert.equal((await fetch(new URL(path, c.world))).status, 200, `the page is given ${path}`);
for (const id of c.ids) {
  const env = existsSync(`/proc/${id}/environ`) ? readFileSync(`/proc/${id}/environ`, 'utf8') : spawnSync('ps', ['eww', '-o', 'command=', '-p', String(id)], { encoding: 'utf8' }).stdout;
  assert.ok(env.length && !env.includes(PLANTED), `process ${id} has the shell's environment`);
}
const outside = Object.values(networkInterfaces()).flat().filter((a) => a.family === 'IPv4' && !a.internal).map((a) => a.address);
for (const host of outside) for (let k = 0; k < 5; k++) {
  const open = await new Promise((ok) => { const s = connect({ host, port: c.port + k, timeout: 2000 }); for (const [e, v] of [['connect', true], ['error', false], ['timeout', false]]) s.once(e, () => { s.destroy(); ok(v); }); });
  assert.equal(open, false, `port ${c.port + k} answers off this machine`);
}
assert.deepEqual([status.world, status.build, status.connected], [slug, c.build, true], 'the Soul\'s own answer names the copy and its build');
assert.equal(soul(c, 'act', 'life:join', '--wait').phase, 'done');
const t0 = Date.now(), walked = soul(c, 'act', 'bank-bench', '--wait');
assert.equal(walked.phase, 'done', JSON.stringify(walked).slice(0, 500));
console.log(`the Soul walked ${walked.resolved?.metres} m to ${walked.resolved?.name} in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
// Its creator's commands, whose client the first of them started: a thing put into the copy is there for its Soul, and they pair no other world.
const put = god(c, 'place', 'eden:bench', '--at', '-6,0,-4', '--in', god(c, 'describe').nodes?.find((n) => n.kind === 'eden:ground')?.id, '--title', 'Bench of the copy');
assert.ok(put.ok, JSON.stringify(put));
for (const end = Date.now() + 10_000; soul(c, 'find', 'Bench of the copy').found?.[0]?.name !== 'Bench of the copy'; await sleep(100)) assert.ok(Date.now() < end, 'the Soul does not see it');
for (const words of [['god', 'pair'], ['soul', '--soul', status.soul, 'pair'], ['soul', 'login'], ['soul', 'cast', 'up', 'none.json', '--world']]) {
  const other = spawnSync(join(c.dir, words[0]), [...words.slice(1), 'https://world.invalid/w/other/'], { encoding: 'utf8' });
  assert.equal(other.status, 2, `${words}: ${other.stdout}`); assert.match(other.stderr, /for no other world/);
}
// An answer that names a command names this one, not the client of whoever reads it.
const help = spawnSync(join(c.dir, 'soul'), ['help', 'skill'], { encoding: 'utf8' }).stdout;
assert.ok(help.includes(`${c.dir}/soul <command>`) && !/node \S*soul\.mjs/.test(help), help.slice(0, 2000));
console.log('its creator set a bench in it, which its Soul finds');
// #11111: what its creator says about it, as its Soul reads it and as the creator finds it by its other name.
const about = god(c, 'about', Object.values(put.names)[0], '--alias', 'old seat', '--what', 'She sat here every evening.', '--use', 'watch the pond');
assert.ok(about.ok, JSON.stringify(about));
const saidOf = (w) => {
  const { id } = soul(w, 'find', 'Bench of the copy').found[0], seen = soul(w, 'inspect', id), by = god(w, 'search', 'old seat').found?.[0];
  return { what: seen.what, uses: seen.uses, name: by?.name, why: by?.why };
};
for (const end = Date.now() + 10_000; !saidOf(c).what; await sleep(100)) assert.ok(Date.now() < end, 'the Soul does not read what is said of it');
const said = saidOf(c);
assert.deepEqual(said, { what: 'She sat here every evening.', uses: ['watch the pond'], name: 'Bench of the copy', why: ['alias: old seat'] });
const files = mkdtempSync(join(tmpdir(), 'export-')), letter = 'only for the keeper';
// Two kinds of its creator's own: a thing of one stands in it, the other is only defined.
const open = (w) => god(w, 'describe').nodes.find((n) => n.kind === 'eden:ground').id;
for (const name of ['birdbath', 'flowerpot']) {
  writeFileSync(join(files, 'kit.json'), JSON.stringify({ name, box: [1, 1.2, 1], shapes: [{ kind: 'cyl', at: [0, 0.4, 0], r: 0.18, h: 0.8, material: 'stone' }] }));
  const defined = god(c, 'define-kit', join(files, 'kit.json'), '--ns', 'garden');
  assert.ok(defined.ok, JSON.stringify(defined));
}
const bath = god(c, 'place', 'garden:birdbath', '--in', open(c), '--at', '-6,0,-8', '--title', 'The old birdbath');
assert.ok(bath.ok, JSON.stringify(bath));
// A chair of the creator's own model, and an activity of their own.
writeFileSync(join(files, 'chair.glb'), boxes([-0.22, 0, -0.2, 0.22, 0.45, 0.22], [-0.22, 0.45, -0.22, 0.22, 0.9, -0.18]));
const chair = god(c, 'adopt', join(files, 'chair.glb'), '--name', 'garden:chair', '--like', 'eden:chair', '--place', '--at', '-9,-8');
assert.ok(chair.ok && chair.placed, JSON.stringify(chair));
const called = god(c, 'about', Object.values(chair.placed.names)[0], '--title', 'The box chair');
assert.ok(called.ok, JSON.stringify(called));
writeFileSync(join(files, 'story.json'), JSON.stringify({ format: 'souls-activity/1', kind: 'garden:story_bench', card: 'One tells a story; one listens.', category: 'talk', synonyms: ['story'], geometry: { bounds_mm: [2400, 900, 2400] },
  roles: { teller: { need: 'required', most: 1, places: { in: 'this', slots: { at_the_front: { at_mm: [0, 0, -900] } } } }, listener: { need: 'optional', most: 1, places: { in: 'this', slots: { at_the_side: { at_mm: [900, 0, 0] } } } } } }));
const story = god(c, 'define-activity', join(files, 'story.json'), '--ns', 'garden');
assert.ok(story.ok, JSON.stringify(story));
const told = god(c, 'place', 'garden:story_bench', '--in', open(c), '--at', '-9,0,-3', '--title', 'The story bench');
assert.ok(told.ok, JSON.stringify(told));
const glb = async (w) => Buffer.from(await (await fetch(new URL(`v2/uploads/${chair.hash}`, w.world))).arrayBuffer());
const shape = await glb(c);
// Exported in the middle of things: two Souls talk, one waits for an answer to its offer, two carry a board, and a
// letter lies in a chest.
{
  const ok = (a) => { assert.ok(a.ok && (a.phase ?? 'done') === 'done', JSON.stringify(a).slice(0, 600)); return a; };
  const [a, b, d, e] = await more(c), [, B, D, E] = [a, b, d, e].map((s) => s('status').body), ground = b('inspect', B).parent;
  const placed = (kind, ...where) => ok(god(c, 'place', kind, '--in', ...where)).names[1];
  const board = placed('mars:two_by_four', ground, '--at', '3,3'), chest = placed('eden:chest', ground, '--at', '6,-3.3');
  placed('eden:apple', chest, '--slot', '1', '--title', letter);
  ok(a('act', E, '--wait'));
  ok(a('converse', 'start', E, 'the boat leaves at nine'));
  let talk;
  for (const end = Date.now() + 20_000; !(talk = e('conversations').conversations?.[0]?.id); await sleep(250)) assert.ok(Date.now() < end, 'no invitation came');
  ok(e('converse', 'accept', talk));
  const { crew } = ok(b('carry', 'offer', D, '--wait'));
  ok(d('carry', 'accept', '--wait'));
  ok(b('carry', 'grip', board, 'front', '--wait')); ok(d('carry', 'grip', board, 'back', '--wait'));
  ok(b('carry', 'lift', crew, board, '--wait'));
  ok(e('together', 'offer', 'bow-to-each-other', B, '--wait'));
}
const first = exported(c, join(files, 'mine.souls.json'));
const doing = first.nodes.filter((n) => n.links?.some((l) => l.type.split('@')[0] === 'souls:member'));
assert.ok(doing.length === 3 && first.nodes.some((n) => doing.includes(first.nodes.find((x) => x.id === n.parent))), `a talk, an offer and a carry with its load: ${doing.map((n) => n.kind)}`);
assert.ok(JSON.stringify([first.names, first.words]).includes(letter), 'the creator sees what is in the chest');
c.ids = running(c.dir);
process.kill(-c.p.pid, 'SIGINT'); await c.closed;   // to its whole group, as a terminal's Ctrl-C is
await nothingLeft(c, 'Ctrl-C');

first.nodes.find((n) => n.parent === null).fields[93] = [2000, -1500];   // where the world has Souls arrive
first.nodes = first.nodes.map((n) => ({ ...n, kind: `${n.kind.split('@')[0]}@1220${'0'.repeat(64)}` }));
// A release that brings a kind to a running world defines it there by its name alone.
const zone = first.nodes.find((n) => n.parent === null).id;
first.nodes.push({ id: `${zone.split('-')[0]}-999999999`, kind: `souls:kind@1220${'0'.repeat(64)}`, parent: zone, fields: { 1: `eden:bench@1220${'1'.repeat(64)}`, 2: { hex: '' } } });
first.models ??= [{ hash: chair.hash, base64: shape.toString('base64') }];   // a client before #10891 writes none
writeFileSync(join(files, 'mine.souls.json'), JSON.stringify(first));
c = await copy(join(files, 'mine.souls.json'));
assert.match(new URL(c.world).pathname, /^\/w\/world-copy-[0-9a-f]{8}\/$/);
assert.equal(soul(c, 'act', 'life:join', '--wait').phase, 'done');
const again = soul(c, 'act', 'bank-bench', '--wait');
assert.equal(again.phase, 'done', JSON.stringify(again).slice(0, 500));
const second = exported(c, join(files, 'again.souls.json'));
assert.deepEqual(soul(c, 'find', 'birdbath').found?.map((f) => [f.name, f.kind]), [['The old birdbath', 'garden:birdbath']]);
const pot = god(c, 'place', 'garden:flowerpot', '--in', open(c), '--at', '-6,0,-11');
assert.ok(pot.ok, `a kind only defined there is a kind here: ${JSON.stringify(pot)}`);
// Its creator's kinds are the creator's here too, by the same names, their models with them, to use and to add to.
assert.deepEqual(made(second), made(first), 'the same kinds under the same names');
assert.deepEqual(await glb(c), shape, 'the model as that world served it');
const own = god(c, 'uploads').uploads?.map((u) => [u.hash, u.state, u.use]);
assert.deepEqual(own, [[chair.hash, 'allowed', 'now']]);
const seat = soul(c, 'find', 'box chair').found?.[0];
assert.equal(seat?.kind, 'garden:chair', JSON.stringify(seat));
const sat = soul(c, 'act', `sit:${seat.id}`, '--wait');
assert.equal(sat.phase, 'done', JSON.stringify(sat).slice(0, 500));
assert.equal(god(c, 'describe', soul(c, 'status').body).in?.[0]?.id, seat.id, 'the Soul sits on the chair of that model');
const teller = soul(c, 'act', `join_teller:${soul(c, 'find', 'story bench').found?.[0]?.id}`, '--wait');
assert.equal(teller.phase, 'done', JSON.stringify(teller).slice(0, 500));
writeFileSync(join(files, 'kit.json'), JSON.stringify({ name: 'lantern', box: [0.4, 1.2, 0.4], shapes: [{ kind: 'cyl', at: [0, 0.6, 0], r: 0.1, h: 1.2, material: 'stone' }] }));
const lantern = god(c, 'define-kit', join(files, 'kit.json'), '--ns', 'garden');
assert.ok(lantern.ok, `one more of their own: ${JSON.stringify(lantern)}`);
assert.deepEqual(kept(second).at, [2000, -1500], 'Souls arrive where the file has it');
assert.deepEqual(things(second), things(first), 'the copy holds what the file holds, each where it stood');
assert.deepEqual(kept(second).names, kept(first).names);
assert.deepEqual(saidOf(c), said, 'what its creator said of a thing is read in the copy as in that world');
assert.ok(!JSON.stringify(second).includes(letter));
const holding = (text) => spawnSync('grep', ['-rlaF', text, c.dir], { encoding: 'utf8' }).stdout.trim();
assert.deepEqual([holding(letter), /souls:conversation|_activity/.test(readFileSync(join(c.dir, 'facts.json'), 'utf8'))], ['', false], 'none of it is in the folder or in the log');
assert.notEqual(holding('bank-bench'), '', 'what is in the copy is found so');
assert.match(c.out, /^from .* 1 load laid back where it first lay; left out: 4 Souls and what they held, 3 things under way between Souls, the contents of 1 closed thing; came along, closed or not, for want of an entry here: what is in eden:plaza$/m);
console.log(`a Soul walked to ${again.resolved?.name} in a copy of an export: ${/^from .*/m.exec(c.out)?.[0]}`);
rmSync(files, { recursive: true });
c.ids = running(c.dir);
process.kill(-c.p.pid, 'SIGKILL');   // everything but its watcher, which is in a session of its own, and the Soul's client
await nothingLeft(c, 'killed');

c = await copy('pond-village', '--page');
assert.match(c.out, /the drawn page is unchanged since its last build here: reused/);
const world = c.ids.find((id) => /worldd serve/.test(spawnSync('ps', ['-ww', '-o', 'args=', '-p', String(id)], { encoding: 'utf8' }).stdout));
process.kill(world, 'SIGKILL'); await c.closed;
assert.match(c.out, /worldd ended with exit status 137/);
assert.match(c.out, new RegExp(`listening ${c.dir}/w\\.sock`), 'the last of its log is printed');
await nothingLeft(c, 'its world killed');

// A copy that stays (#10887). Its past is read as the page reads it, with the page's own history worker, over the
// address the world serves it at: a bundle's opening state, then its changes up to the moment asked for.
const PKG = process.env.V2_REPLICA_PKG ?? join(import.meta.dirname, '../../target/wasm-load/pkg');
let heard, seq = 0;
async function moment(c, ms) {
  if (!heard) {
    hookOnce(PKG);
    globalThis.self = { postMessage: (m) => heard(m) };
    heard = () => {};
    await import('../../../apps/web/src/v2-engine/history-worker.ts');
  }
  const base = new URL(Object.values(JSON.parse(readFileSync(join(c.dir, 'routes.json'), 'utf8')).worlds)[0].history, c.world).href;
  const m = await new Promise((ok) => { heard = (m) => m.t !== 'ahead' && ok(m); globalThis.self.onmessage({ data: { base, seq: ++seq, at: ms * 1000, now: Date.now() * 1000 } }); });
  assert.equal(m.t, 'seeked', `${new Date(ms).toISOString()}: ${m.message}`);
  const now = new Map(m.s.nodes.map((n) => [n.id, n]));
  for (const t of m.s.timeline.transitions.filter((t) => t.at <= ms * 1000)) { for (const n of t.nodes) now.set(n.id, n); for (const id of t.removed) now.delete(id); }
  return now;
}
const over = async (c, how) => { for (const end = Date.now() + 25_000; c.ids.some(alive) || holder(c.dir); await sleep(100)) assert.ok(Date.now() < end, `${how}: left ${c.ids.filter(alive)}`); assert.ok(existsSync(join(c.dir, 'world/world.json'))); console.log(`${how}: no process left, the folder stays`); };
const dir = join(realpathSync(mkdtempSync(join(tmpdir().length > 40 ? '/tmp' : tmpdir(), 'stays-'))), 'pond'), port = await freePorts(undefined, undefined, 5);
c = await begin(['--copy', 'pond-village', '--dir', dir, '--port', String(port)]);
assert.deepEqual([c.dir, c.world], [dir, `http://127.0.0.1:${port}/w/pond-village/`], 'its name holds no build');
assert.equal(soul(c, 'act', 'life:join', '--wait').phase, 'done');
const its = soul(c, 'status').soul, ground = open(c), done = (a) => { assert.ok(a.ok, JSON.stringify(a)); return a; };
const bench = done(god(c, 'place', 'eden:bench', '--at', '-6,0,-4', '--in', ground, '--title', 'Bench that stays')).names[1];
await sleep(1500); const before = Date.now(); await sleep(1500);
done(god(c, 'move', bench, '--at', '-9,0,-4'));
const hill = done(god(c, 'land', 'hill', '--at', '60,-60', '--height', '6', '--radius', '20')).names[1];
await sleep(1500); const after = Date.now();
// A second start beside it says where it is, and ends; the first and its Soul go on.
const twice = spawnSync('bash', [RUN, '--dir', dir], { encoding: 'utf8' });
assert.deepEqual([twice.status, twice.stdout.includes(`runs already, at ${c.world}`)], [0, true], twice.stdout + twice.stderr);
assert.equal(soul(c, 'act', 'bank-bench', '--wait').phase, 'done');
c.ids = running(dir);
process.kill(-c.p.pid, 'SIGINT'); await c.closed;
await over(c, 'Ctrl-C');

c = await begin(['--dir', dir, '--with-soul']);
assert.match(c.out, /^soul .*\(started: the client of the Soul it had/m);
console.log(`gone on with in ${c.took} s: ${/^folder .*: (.*)$/m.exec(c.out)?.[1]}`);
assert.match(c.out, /^folder .* MB, past back to /m);
const same = soul(c, 'status');
assert.deepEqual([c.world, same.soul, same.connected], [`http://127.0.0.1:${port}/w/pond-village/`, its, true], 'the same address, the same Soul');
const page = (id) => id.replace(/-(\d+)$/, '.$1'), metres = (n) => n?.pos.map((um) => um / 1e6);
// The minute that was open at the stop, which may hold both moments, is in the past again some seconds after a start.
let then;
for (const end = Date.now() + 20_000; !(then = await moment(c, after)).has(page(hill)) && Date.now() < end;) await sleep(1000);
const was = await moment(c, before);
assert.deepEqual([metres(was.get(page(bench))), was.has(page(hill))], [[-6, 0, -4], false], 'before the change');
assert.deepEqual([metres(then.get(page(bench))), then.has(page(hill))], [[-9, 0, -4], true], 'and after it, both from before the stop');
done(god(c, 'move', bench, '--at', '-12,0,-4'));
c.ids = running(dir);
process.kill(-c.p.pid, 'SIGKILL');
await over(c, 'killed');

// Let at by another engine (#10888), which writes in the folder and then cannot read it: the folder is as it was.
const bin = process.env.V2_BIN ?? join(import.meta.dirname, '../../target/debug');
const engine = (name, serve) => {
  const at = join(dir, '..', name);
  mkdirSync(at);
  for (const f of readdirSync(bin)) if (f !== 'worldd') symlinkSync(join(bin, f), join(at, f));
  writeFileSync(join(at, 'worldd'), `#!/bin/sh\n${serve}\nexec '${join(bin, 'worldd')}' "$@"\n`, { mode: 0o700 });
  return { V2_BIN: at };
};
const has = () => ['world/world.json', 'accounts.sqlite'].map((f) => readFileSync(join(dir, f), 'utf8')), held = has();
const refused = spawnSync('bash', [RUN, '--dir', dir], { encoding: 'utf8', env: { ...process.env, ...engine('other', `[ "$1" != serve ] || { echo x > '${dir}/world/world.json'; echo x > '${dir}/accounts.sqlite'; echo 'cannot read it' >&2; exit 1; }`) } });
assert.equal(refused.status, 1);
assert.match(refused.stdout + refused.stderr, /\/other cannot open this world: cannot read it\n  The folder is as it was; what was tried, with its logs, is in .*\/pond\.before\/2-programs-tried\n  To go on with /);
assert.deepEqual(has(), held);
console.log('an engine that cannot read it: the folder is as it was');

// Its past deleted: with the log whole, and, on a server that gives its log back early, with one that no longer begins at
// the world's beginning. Either way the world goes on and takes its creator's edits. Emptied by hand: a file the system
// keeps in a folder is still there.
for (const f of readdirSync(join(dir, 'store'))) rmSync(join(dir, 'store', f), { recursive: true });
writeFileSync(join(dir, 'store/.DS_Store'), '');
for (const [log, env] of [['whole', engine('early', '[ "$1" = serve ] && set -- "$@" --checkpoint-every 20000 --compact-after 4096')], ['trimmed', {}]]) {
  c = await begin(['--dir', dir], env);
  assert.match(c.out, /store is gone or emptied: the world goes on where it was, and saves no more of its past/);
  assert.match(c.out, /^folder .* and no more of it is saved$/m);
  assert.equal(existsSync(join(dir, 'world/log.cut')), log === 'trimmed');
  assert.equal(soul(c, 'status').soul, its);
  done(god(c, 'move', bench, '--at', log === 'whole' ? '-6,0,-5' : '-6,0,-6'));
  for (const end = Date.now() + 60_000; log === 'whole' && !existsSync(join(dir, 'world/log.cut'));) { assert.ok(Date.now() < end, 'the log was never trimmed'); soul(c, 'act', 'mother-duck', '--wait'); soul(c, 'act', 'bank-bench', '--wait'); }
  c.ids = running(dir);
  if (log === 'whole') {   // its programs built anew while it runs: a restart lets none of them at the folder (#10888)
    appendFileSync(join(env.V2_BIN, 'worldd'), '# built anew\n');
    process.kill(c.p.pid, 'SIGUSR1');
    for (const end = Date.now() + 15_000; !/^restart-refused worldd: .* Stop it and start it /m.test(c.out); await sleep(100)) assert.ok(Date.now() < end, c.out);
    assert.deepEqual([running(dir), soul(c, 'status').connected], [c.ids, true], 'it runs on as it is');
  }
  process.kill(-c.p.pid, 'SIGINT'); await c.closed;
  await over(c, `without its past, its log ${log}`);
}
assert.deepEqual(readdirSync(join(dir, 'store')), ['.DS_Store'], 'a world gets no second past');

// The world from before the first of those two engines, put back: the bench is where it was then.
const way = (...n) => { const r = spawnSync('bash', [RUN, '--dir', dir, '--back', ...n], { encoding: 'utf8' }); assert.equal(r.status, 0, r.stderr); return r.stdout; };
const number = /^  (\d+)  .* last run by /m.exec(way())?.[1];
assert.match(way(number), /the world is back as it was .* ago\. What was built since is not in it: that world is kept, as number /);
c = await begin(['--dir', dir]);
assert.deepEqual([soul(c, 'status').soul, god(c, 'describe').nodes.find((n) => n.id === bench).at], [its, [-12, 0, -4]]);
const stream = new URL(Object.values(JSON.parse(readFileSync(join(dir, 'routes.json'), 'utf8')).worlds)[0].stream, c.world).href;
assert.match((await fetch(`${stream}pointer`)).headers.get('cache-control'), /no-cache/, 'a browser asks again: the same address has other bytes now');
// A rule of its own, by the command that start wrote (#11578): the world starts again with it, and again without.
for (const [words, says] of [[['on', 'evening-rain'], /^on: evening_rain makes the weather: now (clear|rain); next /], [[], /^weather: evening_rain, used since /], [['off'], /^off: the world's own weather again$/m]]) {
  const r = spawnSync(join(dir, 'rule'), words, { encoding: 'utf8', timeout: 240_000 });
  assert.match(r.stdout, says, `rule ${words.join(' ')}: ${r.stderr}\n${c.out.slice(-2000)}`);
}

// Two Souls of its home with an act by the clock: a start says that they rest, and any command of the Soul's wakes both.
const asks = soul(c, 'pair', c.world, '--name', 'Moss'), yes = await fetch(new URL('/v1/pair/approve', c.world), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asks.code, confirm: true, test_person: 'Ada' }) });
assert.ok(yes.ok, `the approval answered ${yes.status}`);
const both = Object.keys(JSON.parse(readFileSync(join(dir, 'home/.souls/config.json'), 'utf8')).souls);
assert.deepEqual([both.length, both[0]], [2, its]);
for (const id of both) { assert.ok(soul(c, 'start', '--soul', id).started); done(soul(c, 'schedule', 'add', 'in 9h', 'bank-bench', '--soul', id)); }
const awake = () => { const args = running(dir).map((id) => spawnSync('ps', ['-ww', '-o', 'args=', '-p', String(id)], { encoding: 'utf8' }).stdout); return both.filter((id) => args.some((a) => a.includes(`--soul ${id}`))); };
c.ids = running(dir);
process.kill(-c.p.pid, 'SIGINT'); await c.closed;
await over(c, 'the world from before');
c = await begin(['--dir', dir]);
assert.match(c.out, /^rules {2}(Wren's rule and Moss's rule|Moss's rule and Wren's rule) rest until you wake them: \S+\/soul look --soul s_\S+$/m);
assert.deepEqual(awake(), []);
assert.equal(soul(c, 'status', '--soul', its).soul, its);
assert.deepEqual(awake(), both, 'one command, and both are awake');
c.ids = running(dir);
process.kill(-c.p.pid, 'SIGINT'); await c.closed;
await over(c, 'two Souls with rules');
c = await begin(['--dir', dir, '--with-soul']);
assert.match(c.out, /^rules .* are awake$/m);
assert.deepEqual(awake(), both);
c.ids = running(dir);
process.kill(-c.p.pid, 'SIGINT'); await c.closed;
await over(c, 'started with them');
rmSync(join(dir, '..'), { recursive: true });
