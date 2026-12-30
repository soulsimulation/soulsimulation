// The crowd gate's nightly check (#8114): it fails on a run that is not whole or got worse, and hides no missed bar.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { BARS, check, page, record, stood } from './check.mjs';

const here = (f) => fileURLToPath(new URL(f, import.meta.url));
const SCENES = ['mingle-24', 'event-60', 'indoors-12', 'gather-50'];
/** A report whose every figure is `n`, bars 4 and 5 missed; its three seeds from `from`, each figure `each`. */
const report = (n, from = 0, each = 1) => ({ format: 'souls-crowd-gate/1', verdict: 'FAIL', scenes: SCENES.map((scene) => ({
  scene, seeds: 3, faults: 0, panicked: 0,
  by_seed: [0, 1, 2].map((k) => ({ seed: from + k, figures: BARS.map((bar) => (bar === 6 ? [each + k, each + k + 1] : [each + k])) })),
  bars: BARS.map((bar) => ({ bar, what: `what ${bar}`, measured: `${n}`, figures: bar === 6 ? [n, n + 1] : [n], limit: { 2: '3', 6: '1.3 / 7', 8: 'same' }[bar] ?? '0', pass: bar !== 4 && bar !== 5, fails: [] })),
})) });
/** Seeds of 1 to 3 and of 2 to 4: the three worst are 4, 3 and 3. */
const limits = record([report(3), report(5, 3, 2)], 'a'.repeat(40));
const bar = (r, scene, n) => r.scenes.find((s) => s.scene === scene).bars.find((b) => b.bar === n);

test('a limit is what the worst seeds of all give together, as many as a night runs; main is the first report', () => {
  const { seeds, recorded, bars } = limits.scenes['event-60'];
  assert.deepEqual([seeds, recorded], [3, 6]);
  assert.deepEqual(bars[5], { main: [3], limit: [10] }, 'a count adds up');
  assert.deepEqual(bars[3], { main: [3], limit: [3.33] }, 'a share is the mean');
  assert.deepEqual([bars[2], bars[6]], [{ main: [3], limit: [4] }, { main: [3, 4], limit: [4, 7] }], 'a longest stall and a way are the worst seed\'s');
  assert.equal(bars[8].limit[0], 10, 'the word of bar 8 is no figure');
  assert.throws(() => record([report(3), report(3)], 'a'), /a seed is in two reports/);
  // The night's reports hold different scenes: the same limits, whichever report a scene is in.
  const only = (r, f) => ({ ...r, scenes: r.scenes.filter((s) => f(s.scene === 'event-60')) });
  assert.deepEqual(record([only(report(3), (e) => !e), only(report(3), (e) => e), report(5, 3, 2)], limits.commit).scenes, limits.scenes);
});

test('a figure over main\'s worst but within its bar is no fault: the limit is never under the bar', () => {
  const r = report(3);
  bar(r, 'event-60', 6).figures = [3, 6.9];
  assert.deepEqual(check(r, limits).faults, []);
  bar(r, 'event-60', 6).figures = [3, 7.1];
  assert.equal(check(r, limits).faults.length, 1);
});

test('a run within the limits passes, and its missed bars are listed as missed', () => {
  const r = check(report(3), limits);
  assert.deepEqual(r.faults, []);
  assert.equal(r.missed.length, 8);
  assert.match(page(r, { commit: 'b'.repeat(40) }), /Bars not met: 8/);
  assert.equal(r.rows.length, 4);
  assert.ok(r.rows.every((row) => row.length === 10 && row[4].endsWith('✗')));
});

test('one figure over its limit, a bar met or not, is a fault that names the scene and the bar', () => {
  for (const n of [2, 5, 6]) {
    const r = report(3);
    bar(r, 'gather-50', n).figures[n === 6 ? 1 : 0] = 10.5;
    const { faults } = check(r, limits);
    assert.equal(faults.length, 1);
    assert.match(faults[0], new RegExp(`^gather-50 bar ${n} .*over the limit`));
  }
});

test('a missing scene, a missing bar, a figure that is no number, other seeds, a panic: each a fault', () => {
  const without = report(3); without.scenes = without.scenes.filter((s) => s.scene !== 'gather-50');
  assert.match(check(without, limits).faults[0], /gather-50: the scene is missing/);
  const noBar = report(3); noBar.scenes[0].bars.pop();
  assert.match(check(noBar, limits).faults[0], /mingle-24 bar 9: no figure/);
  const nan = report(3); bar(nan, 'event-60', 5).figures = [null];
  assert.match(check(nan, limits).faults[0], /event-60 bar 5: no figure/);
  const seeds = report(3); seeds.scenes[1].seeds = 1;
  assert.match(check(seeds, limits).faults[0], /1 seeds run, the limits are for 3/);
  const panic = report(3); panic.scenes[2].panicked = 1;
  assert.match(check(panic, limits).faults[0], /indoors-12: 0 faults and 1 panics/);
});

test('a bar counted over more seeds than a night\'s three takes them from the parts, and is a fault when one is missing', () => {
  const own = structuredClone(limits);
  own.scenes['event-60'].bars[4] = { main: [9], limit: [17], seeds: 9, why: 'by hand' };
  const part = (from, each) => ({ scenes: [report(0, from, each).scenes[1]] });
  // Three seeds of 1 to 3 each: 6 a report.
  assert.deepEqual(check(report(3), own, [part(3, 1), part(6, 1)]).faults, ['event-60 bar 4 (what 4): 18, over the limit 17 (main was 9 at aaaaaaaaa)']);
  const quiet = [part(3, 0), part(6, 0)];
  // The scene may be in the parts alone: its other bars are read in the first of them.
  const three = part(0, 1), others = report(0); others.scenes = others.scenes.filter((x) => x.scene !== 'event-60');
  assert.deepEqual(check(others, own, [three, ...quiet]), check(report(0, 0, 1), own, quiet));
  assert.deepEqual(check(report(3), own, quiet).faults, []);
  assert.match(check(report(3), own, quiet).missed.join(), /event-60 bar 4 \(what 4\): 12 over 9 seeds, the bar is 0/);
  for (const parts of [[], [part(3, 1)], [part(3, 1), part(3, 1)], [part(3, 1), null]])
    assert.match(check(report(3), own, parts).faults[0], /event-60 bar 4: its limit is for 9 seeds/);
  const fell = part(6, 0); Object.assign(fell.scenes[0], { faults: 0, panicked: 1 });
  assert.deepEqual(check(report(3), own, [part(3, 0), fell]).faults, ['event-60, part 2: 0 faults and 1 panics in the world']);
  own.scenes['event-60'].bars[4].commit = 'b'.repeat(40);
  assert.match(check(report(3), own, [part(3, 1), part(6, 1)]).faults[0], /main was 9 at bbbbbbbbb/);
  const rested = part(3, 1); rested.scenes[0].by_seed.forEach((e) => { e.rest_s = 1.25; });
  assert.ok(stood([report(3), rested]).includes('event-60: 12 pairs at rest too near over 6 seeds, 3.75 s in all'));
});

test('of the first bar\'s figures over many seeds the third is the latest walk alone, the others add up', () => {
  const own = structuredClone(limits), part = (from) => ({ scenes: [report(0, from).scenes[1]] });
  own.scenes['event-60'].bars[1] = { main: [0, 6, 4, 2], limit: [0, 20, 8, 3], seeds: 6, why: 'by hand' };
  const [a, b] = [part(0), part(3)], others = report(0); others.scenes = others.scenes.filter((x) => x.scene !== 'event-60');
  const late = (latest) => {
    for (const p of [a, b]) for (const e of p.scenes[0].by_seed) e.figures[0] = [0, 0, 0, 0];
    for (const p of [a, b]) bar({ scenes: p.scenes }, 'event-60', 1).figures = [0, 0, 0, 0];
    a.scenes[0].by_seed[0].figures[0] = [0, 5, 5, 1];
    b.scenes[0].by_seed[2].figures[0] = [0, latest, latest, 1];
    return check(others, own, [a, b]).faults;
  };
  assert.deepEqual(late(8), []);
  assert.match(late(9).join(), /^event-60 bar 1 .*: 0 \/ 14 \/ 9 \/ 2, over the limit 0 \/ 20 \/ 8 \/ 3/);
});

test('the command: exit 0 and no `not ok` within the limits; exit 1 and a `not ok` line when worse or with no report', () => {
  const dir = mkdtempSync(join(tmpdir(), 'crowd-gate-check-'));
  try {
    writeFileSync(join(dir, 'limits.json'), JSON.stringify(limits));
    const run = (name, r) => {
      if (r) writeFileSync(join(dir, name), JSON.stringify(r));
      return spawnSync(process.execPath, [here('check.mjs'), join(dir, name), '--limits', join(dir, 'limits.json'), '--summary', join(dir, 'sum.md')], { encoding: 'utf8' });
    };
    const good = run('good.json', report(3));
    assert.equal(good.status, 0, good.stderr);
    assert.doesNotMatch(good.stdout, /^not ok/m);
    const bad = run('bad.json', report(11));
    assert.equal(bad.status, 1);
    assert.match(bad.stdout, /^not ok 1 - crowd-gate mingle-24 bar 1/m);
    const none = run('none.json', null);
    assert.equal(none.status, 1);
    assert.match(none.stdout, /^not ok 1 - crowd-gate the run left no report/m);
    assert.match(readFileSync(join(dir, 'sum.md'), 'utf8'), /### Crowd gate/);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('the committed limits hold every scene the gate runs and every bar', () => {
  const src = readFileSync(here('../../../crates/worldd/tests/acts/crowd_gate.rs'), 'utf8');
  const scenes = [.../const SCENES: \[&str; \d+\] = \[([^\]]*)\]/.exec(src)[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
  const kept = JSON.parse(readFileSync(here('limits.json'), 'utf8'));
  assert.deepEqual(Object.keys(kept.scenes).sort(), scenes.sort());
  for (const s of Object.values(kept.scenes)) assert.deepEqual(Object.keys(s.bars).map(Number), BARS);
  // run.sh's parts run the seeds two bars are counted over, the first part those its other bars are for, and what the
  // parts leave are the other scenes.
  const sh = readFileSync(here('run.sh'), 'utf8'), { seeds, bars } = kept.scenes['event-60'];
  const parts = [...sh.matchAll(/gate part-\d (\d+) (\d+) \$event/g)].map((m) => [Number(m[1]), Number(m[2])]);
  assert.deepEqual(parts[0], [0, seeds]);
  assert.equal(bars[1].seeds, bars[4].seeds);
  assert.deepEqual(parts.flatMap(([from, n]) => Array.from({ length: n }, (_, i) => from + i)), Array.from({ length: bars[4].seeds }, (_, i) => i));
  assert.equal(bars[9].seeds, bars[4].seeds, 'both bars of bodies too close at rest are read from the same runs');
  for (const s of Object.values(kept.scenes)) assert.deepEqual(s.bars[9].limit, [0], 'nobody stays inside another');
  assert.deepEqual([...sh.match(/gate \. 0 3 CROWD_GATE_SCENES=(\S+)/)[1].split(','), 'event-60'].sort(), Object.keys(kept.scenes).sort());
});
