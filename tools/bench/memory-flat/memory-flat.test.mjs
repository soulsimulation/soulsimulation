// The memory run's own parts, no world: the bar over made-up samples, which process is which, and (Linux) the bar over
// two real stand-in processes, one that keeps a list growing and one that does not (#8111 A2).
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { archiveFaults, barOf, failed, fit, judge, medians, ownHealth, row, rows, table, wholeRow, worldSize, OPEN_MOST_MB } from './slope.mjs';
import { sizes } from './page-memory.mjs';
import { nameOf, ours, services, sizeOf, sum } from './procs.mjs';

const every = (minutes, mb, name = 'x') => Array.from({ length: minutes * 4 }, (_, i) => ({ m: i / 4, name, mb: mb(i / 4, i) }));
const saw = (i) => (i % 9) * 2 - 8;   // a collector's sawtooth, 16 MB high

test('a process that holds flat under a sawtooth passes; 6 MB an hour under the same sawtooth does not', () => {
  assert.equal(row('flat', every(120, (m, i) => 300 + saw(i))).verdict, 'flat');
  const r = row('grows', every(120, (m, i) => 300 + (m / 60) * 6 + saw(i)));
  assert.match(r.verdict, /slope/); assert.ok(Math.abs(r.slope - 6) < 0.5, String(r.slope));
});

test('the warm-up is not judged, and a small process that grows by a fifth is over by its end', () => {
  assert.equal(row('warms', every(120, (m) => (m < 20 ? m * 10 : 200))).verdict, 'flat');
  const r = row('small', every(120, (m) => 10 + Math.max(0, m - 20) * 0.02));
  assert.equal(r.verdict, 'over (end)');
});

test('a process never seen, or seen too briefly for a line, is not measured: never a pass', () => {
  const rs = rows(every(24, () => 5, 'brief'), { expected: ['missing', 'brief'] });
  assert.deepEqual(rs.map((r) => r.verdict), ['not measured', 'not measured']);
  assert.equal(failed(rs).length, 2);
  assert.match(table(rs), /\| missing \| - \| - \|/);
});

test('a bar of its own for a process by the start of its name; a bar that is no number is refused', () => {
  const samples = [...every(40, (m) => 400 + (m / 60) * 40, 'world (worldd)'), ...every(40, (m) => 400 + (m / 60) * 40, 'origin')];
  assert.deepEqual(rows(samples, { slopeMbH: barOf('300,world=25'), endPct: 50 }).map((r) => r.verdict), ['over (slope)', 'flat']);
  assert.equal(barOf(5)('origin'), 5);
  for (const bad of ['x', '5,world', '0', '5,world=x']) assert.throws(() => barOf(bad), /a slope bar/);
});

test('the world is measured less its archive\'s open object: that saw passes, the same climb beside it does not (#9795)', () => {
  const MiB = 1048576, open = (m) => (m * 0.55) % 64, world = (grows) => every(40, (m) => 0).map((s) => ({ ...s, name: 'world (worldd)', ...worldSize({
    memory: { in_use_bytes: (680 + open(s.m) + grows(s.m)) * MiB, held_bytes: 0 }, archive: { state: 'current', open_records: 1, open_bytes: open(s.m) * MiB } }) }));
  const verdict = (xs) => rows(xs, { from: 10, slopeMbH: barOf('100,world=25'), endPct: Infinity })[0].verdict;
  assert.equal(verdict(world(() => 0)), 'flat');
  assert.equal(verdict(world((m) => m * 0.55)), 'over (slope)');
  const [whole] = wholeRow(world(() => 0), { from: 10 });
  assert.ok(whole.slope > 30 && whole.verdict === 'not judged', 'and the table shows the world with it, not judged');
  assert.deepEqual(wholeRow([{ m: 1, name: 'origin', mb: 1 }]), []);
  assert.equal(worldSize({ memory: { in_use_bytes: 5 * MiB } }).mb, 5, 'an older world says no open object');
  assert.equal(worldSize(null).mb, null);
});

test('a run whose archive is not current all through is refused, with the minute and the fault (#9795)', () => {
  const run = (state, pid = 1) => every(30, () => 1).map((s) => ({ ...s, pid, ...worldSize({ archive: state(s.m) }) }));
  const is = (state, fault) => ({ state, ...(fault && { fault }) });
  assert.deepEqual(archiveFaults(run((m) => is(m < 1 ? 'recovering' : 'current'))), []);
  assert.deepEqual(archiveFaults(run((m) => (m < 8 ? is('current') : is('stopped', 'store-error: x')))), ['stopped at minute 8 (store-error: x)']);
  assert.deepEqual(archiveFaults(run((m) => is(m > 20 && m < 21 ? 'behind' : 'current'))), ['behind at minute 20.25']);
  assert.deepEqual(archiveFaults(run(() => is('recovering'))), ['recovering at minute 29.75']);
  assert.deepEqual(archiveFaults(run((m) => is(m < 12 ? 'recovering' : 'current'))), ['current only at minute 12']);
  assert.deepEqual(archiveFaults(run(() => undefined)), ['not there at minute 29.75']);
  assert.deepEqual(archiveFaults([{ m: 0, name: 'origin', mb: 1 }]), ['its state was never read']);
  const again = [...run(() => is('current')), ...run((m) => is(m < 2 ? 'recovering' : 'current'), 2)];
  assert.deepEqual(archiveFaults(again), [], 'a restart starts it again');
});

test('an open object past the packer\'s own limit is refused, however current its archive: subtracted, it would hide a leak (#9795)', () => {
  const world = (open) => every(30, () => 1).map((s) => ({ ...s, pid: 1, ...worldSize({ memory: { in_use_bytes: 9e8 }, archive: { state: 'current', open_bytes: open(s.m) * 1048576 } }) }));
  assert.deepEqual(archiveFaults(world((m) => (m * 4) % 64)), []);
  assert.deepEqual(archiveFaults(world((m) => m * 4)), ['its open object held 119.0 MB at minute 29.75, over its 64, and first at minute 16.25']);
  const target = readFileSync(new URL('../../../v2/crates/archive/src/lib.rs', import.meta.url), 'utf8').match(/pub const TARGET: usize = (\d+) << 20;/);
  assert.equal(Number(target?.[1]), OPEN_MOST_MB, 'the limit is the packer\'s target');
});

test('a reading after the run\'s last minute decides nothing (#9795)', () => {
  const run = (grows, last) => [...every(30, (m) => 680 + grows * m).map((s) => ({ ...s, name: 'origin' })), { m: 30.1, name: 'origin', mb: last }];
  const verdict = (xs) => judge(xs, { warm: 10, minutes: 30, slopeMbH: 25, endPct: Infinity }).rs[0].verdict;
  assert.equal(verdict(run(0, 800)), 'flat');
  assert.equal(verdict(run(0.6, 650)), 'over (slope)');
});

test('a process gone or unread before the run\'s end is not measured, however flat it was: a world killed for its memory is no pass (#9795)', () => {
  const world = (read) => every(75, () => 680).map((s) => ({ ...s, name: 'world (worldd)', pid: 1, ...(read(s.m) ? {} : { mb: null }) }));
  const verdict = (xs) => judge(xs, { expected: ['world (worldd)'], warm: 10, minutes: 75, slopeMbH: 20, endPct: Infinity }).rs[0].verdict;
  assert.equal(verdict(world(() => true)), 'flat');
  assert.equal(verdict(world((m) => m < 28).filter((s) => s.m < 28)), 'not measured (no reading from minute 27.75 to 75)', 'gone');
  assert.equal(verdict(world((m) => m < 28)), 'not measured (no reading from minute 27.75 to 75)', 'its health not to be read');
  assert.equal(verdict(world((m) => m < 71)), 'not measured (no reading from minute 70.75 to 75)', 'gone inside the last five minutes');
  assert.equal(verdict(world((m) => m < 40 || m > 44)), 'not measured (no reading from minute 39.75 to 44.25)');
  assert.equal(verdict(world((m) => m < 60 || m > 62)), 'flat', 'a restart');
});

test('a world\'s health is read only when that process wrote it: not the one before its restart (#9795)', () => {
  const seen = new Map(), at = (t) => ({ at_unix_ms: t });
  assert.equal(ownHealth(at(90), 1, 100, seen), null, 'written before it was seen');
  assert.deepEqual(ownHealth(at(110), 1, 115, seen), at(110));
  assert.equal(ownHealth(at(190), 2, 200, seen), null, 'the old process\'s');
  assert.equal(ownHealth(at(190), 2, 215, seen), null);
  assert.deepEqual(ownHealth(at(214), 2, 230, seen), at(214));
  assert.equal(ownHealth(null, 2, 245, seen), null);
  assert.deepEqual(ownHealth(at(300), 2, 30_300, seen), at(300));
  assert.equal(ownHealth(at(300), 2, 30_301, seen), null, 'no longer written');
});

test('medians fall in their buckets and a line needs three points', () => {
  assert.deepEqual(medians(every(30, (m) => m), { from: 20 }).map((p) => p.m), [22.5, 27.5]);
  assert.equal(fit([{ x: 0, y: 1 }, { x: 1, y: 2 }]), null);
});

test('this run\'s processes only, each by its service', () => {
  const all = [
    { pid: 10, ppid: 1, args: 'node run.mjs --out /r/a' },
    { pid: 11, ppid: 10, args: '/b/worldd serve --dir /r/a/stage/world/world --socket s' },
    { pid: 12, ppid: 1, args: 'node /s/soul/src/daemon/daemon.mjs --home /r/a/clients/client-1/.souls --soul s_1 --pkg p' },
    { pid: 13, ppid: 1, args: '/b/worldd serve --dir /r/other/world --socket s' },
    { pid: 14, ppid: 11, args: 'node /c/v2/tools/origin/origin.mjs /r/a/public 1' },
    { pid: 15, ppid: 14, args: 'node /c/v2/tools/origin/origin.mjs /r/a/public 1' },
    { pid: 16, ppid: 1, args: 'node /s/daemon.mjs --home /r/a/visitors/visitor-1/.souls --soul s_2 --pkg p' },
  ];
  const by = services(ours(all, { root: 10, dir: '/r/a' }));
  assert.deepEqual([...by], [['world (worldd)', [11]], ['Soul client', [12]], ['origin', [14, 15]]]);
  assert.equal(nameOf('vim worldd.rs'), null);
  assert.deepEqual(sum([1, 2, 3], (p) => (p === 3 ? null : { mb: p, anon: p, files: 1, threads: 1 })), { mb: 3, anon: 3, swap: 0, files: 2, threads: 2, n: 2 });
});

test('memory swapped out is still the process\'s', () => {
  const proc = mkdtempSync(join(tmpdir(), 'memory-flat-'));
  try {
    mkdirSync(join(proc, '9'));
    writeFileSync(join(proc, '9/smaps_rollup'), 'Rss: 40960 kB\nPss: 30720 kB\nPss_Anon: 20480 kB\nSwap: 61440 kB\nSwapPss: 51200 kB\n');
    writeFileSync(join(proc, '9/status'), 'Threads:\t4\n');
    assert.deepEqual(sizeOf(9, proc), { mb: 80, anon: 20, swap: 50, files: null, threads: 4 });
  } finally { rmSync(proc, { recursive: true, force: true }); }
});

const swapFree = () => { try { return Number(/^SwapFree:\s+(\d+)/m.exec(readFileSync('/proc/meminfo', 'utf8'))[1]) / 1024; } catch { return 0; } };
test('a real process whose pages the system swapped out reads the same size', { skip: swapFree() < 200 && 'needs Linux with 200 MB of swap free' }, async () => {
  // 64 MB written, then given to the system to page out (MADV_PAGEOUT, 21), as a machine short of memory does
  const p = spawn('python3', ['-c', `import mmap,sys
m = mmap.mmap(-1, 64 << 20, flags=mmap.MAP_PRIVATE | mmap.MAP_ANONYMOUS)
for i in range(0, 64 << 20, 4096): m[i:i + 8] = i.to_bytes(8, 'little')
print('in', flush=True); sys.stdin.readline(); m.madvise(21); print('out', flush=True); sys.stdin.readline()`], { stdio: ['pipe', 'pipe', 'inherit'] });
  const said = () => new Promise((ok, no) => { p.stdout.once('data', (d) => ok(String(d).trim())); p.once('exit', (c) => no(new Error(`python3 ended (${c})`))); });
  try {
    assert.equal(await said(), 'in'); const before = sizeOf(p.pid);
    const out = said(); p.stdin.write('\n'); assert.equal(await out, 'out'); const after = sizeOf(p.pid);
    assert.ok(after.swap > 50, `paged out: ${JSON.stringify(after)}`);
    assert.ok(Math.abs(after.mb - before.mb) < 5, `${JSON.stringify(before)} then ${JSON.stringify(after)}`);
  } finally { p.kill(); }
});

test('what is new between two heap snapshots is named by kind and by what holds it', () => {
  const dir = mkdtempSync(join(tmpdir(), 'memory-flat-'));
  try {
    execFileSync(process.execPath, ['-e', `const v8 = require('v8'); class Thing { constructor(i) { this.list = [i, i + 0.5]; } }
      globalThis.kept = new Map(); for (let i = 0; i < 1e4; i++) kept.set(i, new Thing(i)); v8.writeHeapSnapshot('a.heapsnapshot');
      globalThis.leak = { inner: [] }; (() => { for (let i = 0; i < 3e4; i++) leak.inner.push(new Thing(i)); })(); setTimeout(() => v8.writeHeapSnapshot('b.heapsnapshot'), 50); // once this script's own stack holds nothing`], { cwd: dir });
    const said = execFileSync(process.execPath, [fileURLToPath(new URL('./heap.mjs', import.meta.url)), join(dir, 'b.heapsnapshot'), '5', '--since', join(dir, 'a.heapsnapshot')], { encoding: 'utf8' });
    const fresh = said.slice(said.indexOf('new since'));
    assert.match(fresh, / 30000 object:Thing/); assert.match(fresh, /inner<Array> \[\]<Thing>/); assert.doesNotMatch(fresh, /<Map>/);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('a page\'s memory by allocator, each process under its name', () => {
  const size = (mb) => ({ attrs: { size: { type: 'scalar', units: 'bytes', value: (mb * 1048576).toString(16) } } });
  assert.deepEqual(sizes([{ name: 'process_name', pid: 7, args: { name: 'Renderer' } }, { name: 'periodic_interval', pid: 7, args: { dumps: { allocators: { v8: size(12), 'v8/workers': size(8), tiny: size(0.1) } } } }]),
    { 'Renderer 7': { v8: 12, 'v8/workers': 8 } });
});

test('A2: the bar catches a real process whose list grows and passes one whose list is bounded', { skip: process.platform !== 'linux' && 'reads /proc' }, async () => {
  // 1 MB each quarter second, kept or the last eight kept: a quarter second stands for a minute, so 60 MB an "hour"
  const stand = (keep) => spawn(process.execPath, ['-e', `const l=[];setInterval(()=>{l.push(Buffer.alloc(1048576,1));if(l.length>${keep})l.shift()},250);process.stdout.write('up')`], { stdio: ['ignore', 'pipe', 'ignore'] });
  const leaks = stand(1e9), holds = stand(8), samples = [];
  try {
    await Promise.all([leaks, holds].map((p) => new Promise((ok) => p.stdout.once('data', ok))));
    const t0 = Date.now();
    for (let m = 0; m < 40; m = (Date.now() - t0) / 250) {
      for (const [name, p] of [['leaks', leaks], ['holds', holds]]) samples.push({ m, name, mb: sizeOf(p.pid).mb });
      await new Promise((ok) => setTimeout(ok, 60));
    }
  } finally { leaks.kill(); holds.kill(); }
  const [a, b] = rows(samples, { from: 15, bucket: 5, slopeMbH: 20, endPct: 25 });
  assert.match(a.verdict, /slope/, JSON.stringify(a)); assert.equal(b.verdict, 'flat', JSON.stringify(b));
});
