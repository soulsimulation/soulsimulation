// #9623: `run.sh --copy pond-village` with real local programs and no mind: a Soul walks in the copy, every answer names
// the copy and its build, nothing of the shell's environment is in its programs, nothing listens off this machine, and
// however it ends (stopped, killed, a program of it fallen over) no process and no folder is left. The second copy is of
// the first one's world as its creator exported it, its kinds named as another release would name them.
// Run as pair.smoke.mjs is; V2_BIN, V2_REPLICA_PKG and V2_WEB name prebuilt ones.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { networkInterfaces, tmpdir } from 'node:os';
import { join } from 'node:path';
import { freePorts } from '../../../tools/playtest/arena/new-engine/world.mjs';
import { running } from './copy.mjs';
import { kept } from './export-file.mjs';

const PLANTED = 'folder:/planted-by-the-smoke';
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const started = [];
process.on('exit', () => { for (const p of started) if (p.exitCode === null && p.signalCode === null) p.kill('SIGTERM'); });

async function copy(...of) {
  const port = await freePorts(undefined, undefined, 5), t0 = Date.now();
  const p = spawn('bash', [join(import.meta.dirname, 'run.sh'), '--copy', ...(of.length ? of : ['pond-village']), '--port', String(port)],
    { env: { ...process.env, WORLDD_STORE: PLANTED, SOULS_BACKUP_URL: PLANTED }, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  started.push(p);
  const c = { p, port, out: '' };
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { c.out += d; });
  c.closed = new Promise((ok) => p.on('close', ok));
  while (!/^end /m.test(c.out)) { assert.ok(p.exitCode === null && Date.now() - t0 < 210_000, c.out); await sleep(100); }
  c.dir = /^soul {2}(\S+)\/soul look/m.exec(c.out)?.[1];
  assert.ok(c.dir, `no test Soul:\n${c.out}`);
  c.world = /^world (\S+)/m.exec(c.out)[1];
  c.build = /build (1220[0-9a-f]{64})/.exec(c.out)[1];
  c.ids = running(c.dir);
  assert.ok(c.ids.length >= 6, `its five programs and its Soul's client: ${c.ids}`);
  console.log(`a copy of ${of[0] ? 'an export' : 'pond-village'} in ${((Date.now() - t0) / 1000).toFixed(1)} s, ${c.ids.length} processes`);
  return c;
}
const soul = (c, ...words) => JSON.parse(spawnSync(join(c.dir, 'soul'), words, { encoding: 'utf8', timeout: 120_000 }).stdout.trim().split('\n').at(-1));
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
const alive = (id) => { try { process.kill(id, 0); return true; } catch { return false; } };
async function nothingLeft(c, how) {
  for (const end = Date.now() + 20_000; existsSync(c.dir) || c.ids.some(alive);) { assert.ok(Date.now() < end, `${how}: left ${c.ids.filter(alive)} ${existsSync(c.dir) ? c.dir : ''}`); await sleep(100); }
  console.log(`${how}: no process and no folder left`);
}

// The first is drawn too (`--page`, #9856): what is held of a copy here is held of its page's program.
let c = await copy('pond-village', '--page');
assert.ok(c.ids.length >= 7, `the page's launcher is one more: ${c.ids}`);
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
const status = soul(c, 'status');
assert.deepEqual([status.world, status.build, status.connected], [slug, c.build, true], 'the Soul\'s own answer names the copy and its build');
assert.equal(soul(c, 'act', 'life:join', '--wait').phase, 'done');
const t0 = Date.now(), walked = soul(c, 'act', 'bank-bench', '--wait');
assert.equal(walked.phase, 'done', JSON.stringify(walked).slice(0, 500));
console.log(`the Soul walked ${walked.resolved?.metres} m to ${walked.resolved?.name} in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
// Its creator's commands, ready with it: a thing put into the copy is there for its Soul, and they pair no other world.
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
assert.deepEqual(kept(second).at, [2000, -1500], 'Souls arrive where the file has it');
assert.deepEqual(things(second), things(first), 'the copy holds what the file holds, each where it stood');
assert.deepEqual(kept(second).names, kept(first).names);
assert.ok(!JSON.stringify(second).includes(letter));
const holding = (text) => spawnSync('grep', ['-rlaF', text, c.dir], { encoding: 'utf8' }).stdout.trim();
assert.deepEqual([holding(letter), /souls:conversation|_activity/.test(readFileSync(join(c.dir, 'facts.json'), 'utf8'))], ['', false], 'none of it is in the folder or in the log');
assert.notEqual(holding('bank-bench'), '', 'what is in the copy is found so');
assert.match(c.out, /^from .* 1 load laid back where it first lay; left out: 4 Souls and what they held, 3 things under way between Souls, the contents of 1 closed thing; came along, closed or not, for want of an entry here: what is in eden:plaza, eden:street$/m);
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
