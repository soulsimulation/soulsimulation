// #9623: `run.sh --copy pond-village` with real local programs and no mind: a Soul walks in the copy, every answer names
// the copy and its build, nothing of the shell's environment is in its programs, nothing listens off this machine, and
// however it ends (stopped, killed, a program of it fallen over) no process and no folder is left. The second copy is of
// the first one's world as its creator exported it, its kinds named as another release would name them.
// Run as pair.smoke.mjs is; V2_BIN, V2_REPLICA_PKG and V2_WEB name prebuilt ones.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { networkInterfaces, tmpdir } from 'node:os';
import { join } from 'node:path';
import { freePorts } from '../../../tools/playtest/arena/new-engine/world.mjs';
import { running } from './copy.mjs';

const PLANTED = 'folder:/planted-by-the-smoke';
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const started = [];
process.on('exit', () => { for (const p of started) if (p.exitCode === null && p.signalCode === null) p.kill('SIGTERM'); });

async function copy(...of) {
  const port = await freePorts(), t0 = Date.now();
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
/** The copy's world as its creator, the test person Ada, exports it to `file`. */
function exported(c, file) {
  const did = god(c, 'export', file);
  assert.ok(did.ok, JSON.stringify(did));
  return JSON.parse(readFileSync(file, 'utf8'));
}
/** A world's things, however their ids and kinds are named: how many of each kind, and where each stands. */
const things = (w) => w.nodes.map((n) => `${n.kind.split('@')[0]} ${n.pose?.slot ?? ''} ${n.pose?.at} ${n.pose?.orientation} ${Object.keys(n.fields).length} ${n.links?.length ?? 0}`).sort();
const alive = (id) => { try { process.kill(id, 0); return true; } catch { return false; } };
async function nothingLeft(c, how) {
  for (const end = Date.now() + 20_000; existsSync(c.dir) || c.ids.some(alive);) { assert.ok(Date.now() < end, `${how}: left ${c.ids.filter(alive)} ${existsSync(c.dir) ? c.dir : ''}`); await sleep(100); }
  console.log(`${how}: no process and no folder left`);
}

let c = await copy();
const slug = new URL(c.world).pathname.split('/')[2];
assert.equal(slug, `pond-village-copy-${c.build.slice(4, 12)}`);
if (process.env.V2_BIN) assert.equal(c.build, `1220${createHash('sha256').update(readFileSync(join(process.env.V2_BIN, 'worldd'))).digest('hex')}`);
for (const path of ['v1/config', 'v1/bootstrap', 'soul.mjs', 'v2/entries', 'no-such-page', '']) {
  const r = await fetch(new URL(path, c.world));
  await r.arrayBuffer();
  assert.equal(r.headers.get('x-souls-copy'), `pond-village; build=${c.build}`, `/${path} (${r.status}) does not say it is a copy`);
}
for (const id of c.ids) {
  const env = existsSync(`/proc/${id}/environ`) ? readFileSync(`/proc/${id}/environ`, 'utf8') : spawnSync('ps', ['eww', '-o', 'command=', '-p', String(id)], { encoding: 'utf8' }).stdout;
  assert.ok(env.length && !env.includes(PLANTED), `process ${id} has the shell's environment`);
}
const outside = Object.values(networkInterfaces()).flat().filter((a) => a.family === 'IPv4' && !a.internal).map((a) => a.address);
for (const host of outside) for (let k = 0; k < 4; k++) {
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
for (const words of [['god', 'pair'], ['soul', 'pair'], ['soul', 'god', 'pair']]) {
  const other = spawnSync(join(c.dir, words[0]), [...words.slice(1), 'https://world.invalid/w/other/'], { encoding: 'utf8' });
  assert.equal(other.status, 2, `${words}: ${other.stdout}`); assert.match(other.stderr, /for no other world/);
}
console.log('its creator set a bench in it, which its Soul finds');
const files = mkdtempSync(join(tmpdir(), 'export-')), first = exported(c, join(files, 'mine.souls.json'));
c.ids = running(c.dir);
process.kill(-c.p.pid, 'SIGINT'); await c.closed;   // to its whole group, as a terminal's Ctrl-C is
await nothingLeft(c, 'Ctrl-C');

first.nodes = first.nodes.map((n) => ({ ...n, kind: `${n.kind.split('@')[0]}@1220${'0'.repeat(64)}` }));
writeFileSync(join(files, 'mine.souls.json'), JSON.stringify(first));
c = await copy(join(files, 'mine.souls.json'));
assert.match(new URL(c.world).pathname, /^\/w\/pond-village-copy-[0-9a-f]{8}\/$/);
assert.equal(soul(c, 'act', 'life:join', '--wait').phase, 'done');
const again = soul(c, 'act', 'bank-bench', '--wait');
assert.equal(again.phase, 'done', JSON.stringify(again).slice(0, 500));
const second = exported(c, join(files, 'again.souls.json'));
assert.deepEqual(things(second), things(first), 'the copy holds what the file holds, each where it stood');
assert.deepEqual(second.names, first.names);
console.log(`a Soul walked to ${again.resolved?.name} in a copy of an export: ${/^from .*/m.exec(c.out)?.[0]}`);
rmSync(files, { recursive: true });
c.ids = running(c.dir);
process.kill(-c.p.pid, 'SIGKILL');   // everything but its watcher, which is in a session of its own, and the Soul's client
await nothingLeft(c, 'killed');

c = await copy();
const world = c.ids.find((id) => /worldd serve/.test(spawnSync('ps', ['-ww', '-o', 'args=', '-p', String(id)], { encoding: 'utf8' }).stdout));
process.kill(world, 'SIGKILL'); await c.closed;
assert.match(c.out, /worldd ended with exit status 137/);
assert.match(c.out, new RegExp(`listening ${c.dir}/w\\.sock`), 'the last of its log is printed');
await nothingLeft(c, 'its world killed');
