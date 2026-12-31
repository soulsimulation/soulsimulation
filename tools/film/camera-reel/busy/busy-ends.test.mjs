// How a recording ends (#10942), with a stand-in for run.sh: whatever it started is gone afterwards, by its process id, and
// a recording is there only when it is whole. No world, no port, no client.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { startWorld } from '../../../playtest/arena/new-engine/world.mjs';
import { record, WORLD_ENV } from './busy.mjs';
import { generations, streamFault, takeEnd } from './generations.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const pidsIn = (dir) => { try { return readFileSync(join(dir, 'pids'), 'utf8').trim().split('\n').map(Number); } catch { return []; } };
async function until(what, ms = 15_000) { for (const end = Date.now() + ms; Date.now() < end; await sleep(50)) if (what()) return true; return false; }

/** Canonical CBOR of a small map of whole numbers and bytes, as the world's stream records are. */
const head = (major, n) => { if (n < 24) return Buffer.from([major << 5 | n]); if (n < 256) return Buffer.from([major << 5 | 24, n]); const b = Buffer.alloc(9); b[0] = major << 5 | 27; b.writeBigUInt64BE(BigInt(n), 1); return b; };
const cbor = (o) => Buffer.concat([head(5, Object.keys(o).length), ...Object.entries(o).flatMap(([k, v]) => [head(0, Number(k)), typeof v === 'number' ? head(0, v) : Buffer.concat([head(2, v.length), v])])]);
/** A world's folder with the stream records of generations, each a list of its parts' [from, to] in µs. */
function stream(dir, gens) {
  const at = join(dir, 'store/stream-recovery/w/w-0/0/objects'); mkdirSync(at, { recursive: true });
  gens.forEach((parts, g) => parts.forEach(([from, to], n) => {
    const part = Buffer.alloc(32, 16 * (g + 1) + n), bytes = cbor({ 1: n, 2: from, 3: to });
    writeFileSync(join(at, part.toString('hex')), bytes);
    writeFileSync(join(at, `record-${g}-${n}`), cbor({ 1: Buffer.alloc(32, g + 1), 4: n, 5: part, 6: Buffer.alloc(0), 7: Buffer.alloc(0) }));
  }));
}

/** A folder in run.sh's place: it says its own pid and its program's, and `ready` when `ready`. */
function standIn({ ready }) {
  const dir = mkdtempSync(join(tmpdir(), 'busy-ends-')), sh = join(dir, 'checkout/v2/tools/dev'); mkdirSync(sh, { recursive: true });
  writeFileSync(join(sh, 'run.sh'), `trap 'kill $P 2> /dev/null' EXIT; trap 'exit 0' INT TERM\nsleep 600 & P=$!\nprintf '%s' "$SOULS_STREAM_GENERATION_PARTS" > '${dir}/env'\nprintf '%s\\n' $$ $P > '${dir}/pids.part'; mv '${dir}/pids.part' '${dir}/pids'\n${ready ? 'echo "ready http://x"' : ''}\nwait $P\n`);
  writeFileSync(join(dir, 'facts.json'), '{"kinds":[],"things":[]}');
  return dir;
}
/** What `record` is given instead of a world and its clients: `more` over it. */
const using = (dir, more = {}) => ({
  start: (o) => startWorld({ ...o, checkout: join(dir, 'checkout'), port: 7999 }), facts: () => join(dir, 'facts.json'), settleMs: 0, covering: async () => {},
  pair: async () => ({ join: async () => ({ body: 'b-1' }), cli: async () => ({ ok: true }), stop: async () => {} }), readUp: async () => ({ numbers: { poor: [] } }), ...more });
const timetable = { name: 'x', length: '0:01', template: 'none.json', cast: [{ name: 'Ada', home: [0, 0] }], scenes: [{ id: 'go', play: 'move', from: '0:00', to: '0:01', who: ['Ada'], path: [[1, 1]] }] };

/** The tool in a process of its own, over a stand-in; `begin`: what its onBegin does. */
const tool = (dir, begin = '') => spawn(process.execPath, ['--input-type=module', '-e', `
  import { record } from ${JSON.stringify(pathToFileURL(join(import.meta.dirname, 'busy.mjs')).href)};
  import { startWorld } from ${JSON.stringify(pathToFileURL(join(import.meta.dirname, '../../../playtest/arena/new-engine/world.mjs')).href)};
  import { join } from 'node:path';
  const dir = ${JSON.stringify(dir)}, using = ${using.toString()};
  await record({ timetable: ${JSON.stringify(timetable)}, file: 'x.json', out: join(dir, 'out'), work: join(dir, 'work'), use: using(dir), onBegin: () => { ${begin} } });`],
{ stdio: 'ignore' });
const ended = (p) => new Promise((ok) => { if (p.exitCode !== null) ok(p.exitCode); else p.on('exit', (code) => ok(code)); });

for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) test(`${signal} while the world is still starting ends run.sh and what it started`, async (t) => {
  const dir = standIn({ ready: false }), p = tool(dir); t.after(() => { p.kill('SIGKILL'); for (const x of pidsIn(dir)) if (alive(x)) process.kill(x, 'SIGKILL'); rmSync(dir, { recursive: true, force: true }); });
  assert.ok(await until(() => pidsIn(dir).length === 2), 'run.sh runs');
  const pids = pidsIn(dir); assert.ok(pids.every(alive));
  p.kill(signal);
  assert.equal(await ended(p), 1);
  assert.ok(await until(() => !pids.some(alive), 3000), 'both are gone');
  assert.equal(readFileSync(join(dir, 'env'), 'utf8'), '0', 'the live stream is kept in one piece');
  assert.deepEqual(readdirSync(dir).filter((f) => f.startsWith('out')), [], 'nothing that looks like a recording');
  assert.deepEqual(readdirSync(join(dir, 'work')), []);
});

test('a promise nobody waits for that breaks ends everything too, and the world it had made is kept', async (t) => {
  const dir = standIn({ ready: true }), p = tool(dir, "Promise.reject(Error('nobody waits for this'));"); t.after(() => { p.kill('SIGKILL'); for (const x of pidsIn(dir)) if (alive(x)) process.kill(x, 'SIGKILL'); rmSync(dir, { recursive: true, force: true }); });
  assert.equal(await ended(p), 1);
  assert.equal(pidsIn(dir).length, 2); assert.ok(await until(() => !pidsIn(dir).some(alive), 3000));
  assert.ok(!existsSync(join(dir, 'out'))); assert.equal(readdirSync(join(dir, 'work')).length, 1);
});

test('a recording takes its name only when it is whole; until then the world is kept, and a rerun is free to go', async (t) => {
  const dir = standIn({ ready: true }); t.after(() => { for (const x of pidsIn(dir)) if (alive(x)) process.kill(x, 'SIGKILL'); rmSync(dir, { recursive: true, force: true }); });
  const out = join(dir, 'out'), run = (more, gens = 1) => record({ timetable, file: 'x.json', out, work: join(dir, 'work'), use: using(dir, more),
    onBegin: ({ world, fromUs }) => { mkdirSync(join(world.dir, 'world/history'), { recursive: true }); writeFileSync(join(world.dir, 'world/history/header'), 'x'); const mid = fromUs + 5e5, end = fromUs + 5e6; stream(world.dir, gens === 1 ? [[[fromUs - 1e6, mid], [mid, end]]] : [[[fromUs - 1e6, mid]], [[mid, end]]]); } });
  const worlds = () => readdirSync(join(dir, 'work')).filter((f) => existsSync(join(dir, 'work', f, 'world/world/history/header'))).length, gone = async () => assert.ok(await until(() => !pidsIn(dir).some(alive), 3000));

  await assert.rejects(run({ covering: async () => { throw Error('the history does not cover it'); } }), /does not cover/);
  assert.ok(!existsSync(out)); assert.equal(worlds(), 1); await gone();
  assert.match(readdirSync(join(dir, 'work'))[0], /^busy-x-\d{8}T\d{6}-\w{6}$/, 'a kept world says which recording and when');
  assert.ok(readdirSync(dir).some((f) => /^out\.part-x-\d{8}T\d{6}-\w{6}$/.test(f)));
  await assert.rejects(run({ copy: () => { throw Error('no space left'); } }), /no space left/);
  assert.ok(!existsSync(out)); assert.equal(worlds(), 2); await gone();
  await assert.rejects(run({ copy: (from, to) => mkdirSync(to) }), /the copy of the world lacks \d+ files/);
  assert.ok(!existsSync(out)); assert.equal(worlds(), 3); await gone();
  await assert.rejects(run({}, 2), /2 generations, not one/);
  assert.ok(!existsSync(out), 'a live stream in pieces is refused'); assert.equal(worlds(), 3, 'its copy was whole, so the first may go'); await gone();
  assert.deepEqual(await run({}), { poor: [] });
  assert.ok(existsSync(join(out, 'world/world/history/header')) && existsSync(join(out, 'cast.json'))); assert.equal(worlds(), 3); await gone();
  await assert.rejects(run({}), /already holds something/);
});

test('a Soul with no body yet is asked in again, and what the world refuses ends it at once with its reason', async (t) => {
  const dir = standIn({ ready: true }); t.after(() => { for (const x of pidsIn(dir)) if (alive(x)) process.kill(x, 'SIGKILL'); rmSync(dir, { recursive: true, force: true }); });
  const said = []; for (const to of ['log', 'error']) t.mock.method(console, to, (...a) => said.push(a.join(' ')));
  let asked = 0; const sent_ = [], sent = { ok: true, phase: 'running', arriving: true }, refused = { ok: false, phase: 'refused', receipt: { answers: [{ reason: 'birth-off-surface', detail: 'no ground here' }] } };
  const run = (join_, more) => { asked = 0; return record({ timetable, file: 'x.json', out: join(dir, 'out'), work: join(dir, 'work'),
    use: using(dir, { againMs: 10, pair: async () => ({ join: async () => { asked++; return join_(); }, cli: async (...w) => { sent_.push(w.join(' ')); return { ok: true }; }, stop: async () => {} }), ...more }),
    onBegin: ({ world, fromUs }) => { mkdirSync(join(world.dir, 'world'), { recursive: true }); stream(world.dir, [[[fromUs - 1e6, fromUs + 5e6]]]); } }); };
  await assert.rejects(run(() => ({ answer: refused, body: null })), /not in the world: Ada \(birth-off-surface: no ground here\)/);
  assert.equal(asked, 1);
  await assert.rejects(run(() => ({ answer: sent, body: null }), { enterMs: 200 }), /not in the world: Ada \(no body yet, the join is running/);
  assert.ok(asked > 2); assert.ok(!sent_.some((w) => /wave/.test(w)));
  const full = { ok: false, phase: 'refused', receipt: { answers: [{ reason: 'birth-no-free-place', detail: 'act life:join again' }] } };
  assert.deepEqual(await run(() => (sent_.includes('act life:wave --wait') ? { answer: sent, body: 'b-1' } : { answer: full, body: null })), { poor: [] }, 'a full arrival place can pass');
  rmSync(join(dir, 'out'), { recursive: true });
  assert.deepEqual(await run(() => ({ answer: sent, body: asked > 2 ? 'b-1' : null })), { poor: [] });
  assert.equal(asked, 3); assert.ok(said.some((l) => /Ada is not in the world: no body yet.*asking again/.test(l)), said.join('\n'));
});

test('the world runs on until its live stream has passed the end too', async (t) => {
  const dir = standIn({ ready: true }); t.after(() => { for (const x of pidsIn(dir)) if (alive(x)) process.kill(x, 'SIGKILL'); rmSync(dir, { recursive: true, force: true }); });
  let written = null, stoppedAt = null;
  await record({ timetable, file: 'x.json', out: join(dir, 'out'), work: join(dir, 'work'), use: using(dir, { copy: (from, to, o) => { stoppedAt = Date.now(); cpSync(from, to, o); } }), onBegin: ({ world, fromUs }) => {
    mkdirSync(join(world.dir, 'world'), { recursive: true });
    stream(world.dir, [[[fromUs - 1e6, fromUs + 6e5]]]);   // it ends before the take's 1 s; its next part comes late
    // and is half written for a while: a record that names a part which is not there yet
    writeFileSync(join(world.dir, 'store/stream-recovery/w/w-0/0/objects/record-0-1'), cbor({ 1: Buffer.alloc(32, 1), 4: 1, 5: Buffer.alloc(32, 17), 6: Buffer.alloc(0), 7: Buffer.alloc(0) }));
    assert.throws(() => generations(world.dir));
    setTimeout(() => { stream(world.dir, [[[fromUs - 1e6, fromUs + 6e5], [fromUs + 6e5, fromUs + 5e6]]]); written = Date.now(); }, 3000);
  } });
  assert.ok(written && stoppedAt > written, 'stopped only after the last part was there');
});

test('one generation that holds the whole time is a recording\'s live stream, anything else is named', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'busy-gens-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  assert.deepEqual(WORLD_ENV, { SOULS_STREAM_GENERATION_PARTS: '0' });
  assert.match(streamFault(generations(dir), 0, 1), /0 generations/);
  stream(join(dir, 'one'), [[[1e6, 2e6], [2e6, 9e6]]]);
  const one = generations(join(dir, 'one')); assert.deepEqual(one, [{ parts: 2, whole: true, from: 1e6, to: 9e6 }]);
  assert.equal(streamFault(one, 2e6, 8e6), null); 
  assert.equal(streamFault(one, 2e6, 9.8e6), null, 'under 5 s short: trimmed');
  assert.deepEqual([takeEnd(one, 9.8e6), takeEnd(one, 8e6), takeEnd(one, 15e6)], [{ toUs: 9e6, trimmed_s: 0.8 }, { toUs: 8e6, trimmed_s: 0 }, { toUs: 15e6, trimmed_s: 0 }]);
  assert.match(streamFault(one, 2e6, 14.1e6), /goes from -1 to 7 s, not from 0 to 12 s/, '5 s and more: refused');
  stream(join(dir, 'two'), [[[1e6, 2e6]], [[2e6, 9e6]]]); assert.match(streamFault(generations(join(dir, 'two')), 2e6, 8e6), /2 generations, not one/);
});
