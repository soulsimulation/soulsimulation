// What each part's walkers have walked before it (RecordedGaitContinuity), and that a part's metres are worked out once
// however often the page asks: it asks for every part it keeps each time it shows a new one.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { Take } from '../../engine/take/types.ts';
import { RecordedGaitContinuity } from './recorded-gait-continuity.ts';

const TICKS = 20, STEP = 70; // mm a tick
type Walk = { id: string; from?: number; steps?: number };
/** Part `i`: each walker goes `steps` ticks of it along x, from its first tick (`from`: it comes later in the part). */
function part(i: number, walks: Walk[], before = `s${i}`, seen: { reads: number } | null = null) {
  const tracks: Record<string, number[][]> = {}, entities: Record<string, unknown> = {};
  for (const { id, from = 0, steps = TICKS } of walks) {
    const track = Array.from({ length: TICKS + 1 - from }, (_, k) => [from + k, Math.min(k, steps) * STEP, 0, 0]);
    // its second sample is read by nothing but the sum of its metres
    tracks[id] = seen ? new Proxy(track, { get: (t, k, r) => { if (k === '1') seen.reads++; return Reflect.get(t, k, r); } }) : track;
    entities[id] = { kind: 'human' };
  }
  const take = { id: `t${i}`, startTick: i * TICKS, ticks: TICKS, baselineStateHash: before, finalStateHash: `s${i + 1}`, rulesVersion: 'test/1', dt: 0.05, tracks, finalState: { entities } };
  return { fromTick: i * TICKS, toTick: (i + 1) * TICKS, take: take as unknown as Take };
}
const metres = (steps: number) => steps * STEP / 1000;
const near = (is: Record<string, number>, want: Record<string, number>, what: string) => {
  assert.deepEqual(Object.keys(is).sort(), Object.keys(want).sort(), what);
  for (const id in want) assert.ok(Math.abs(is[id] - want[id]) < 1e-9, `${what}: ${id} ${is[id]}, not ${want[id]}`);
};

test('a walker carries its metres from part to part; one who comes begins at none, one who goes is not in it', () => {
  const gait = new RecordedGaitContinuity();
  const parts = [
    part(0, [{ id: 'ann' }, { id: 'bo', steps: 5 }]),
    part(1, [{ id: 'ann', steps: 8 }, { id: 'bo' }, { id: 'cy', from: 6 }]),
    part(2, [{ id: 'ann' }, { id: 'cy' }]),
    part(3, [{ id: 'ann' }, { id: 'bo' }, { id: 'cy' }]),
  ];
  // as the page asks: at each new part, with all it keeps
  near(gait.offsets(parts.slice(0, 1), parts[0]), {}, 'the first part');
  near(gait.offsets(parts.slice(0, 2), parts[1]), { ann: metres(20), bo: metres(5), cy: 0 }, 'the second');
  near(gait.offsets(parts.slice(0, 3), parts[2]), { ann: metres(28), cy: metres(14) }, 'the third');
  // the oldest is dropped, and the rest keep their count
  near(gait.offsets(parts.slice(1, 4), parts[3]), { ann: metres(48), bo: 0, cy: metres(34) }, 'the fourth');
  near(gait.offsets(parts.slice(1, 4), parts[1]), { ann: metres(20), bo: metres(5), cy: 0 }, 'back to the second');
});

test('after a gap everybody begins at none', () => {
  const gait = new RecordedGaitContinuity(), parts = [part(0, [{ id: 'ann' }]), part(1, [{ id: 'ann' }], 'not what the first ended with'), part(2, [{ id: 'ann' }])];
  near(gait.offsets(parts, parts[2]), { ann: metres(20) }, 'one part after the gap');
});

test('a part made again under the same name is counted by its own track', () => {
  const gait = new RecordedGaitContinuity(), first = part(0, [{ id: 'ann' }]), next = part(1, [{ id: 'ann' }]);
  near(gait.offsets([first, next], next), { ann: metres(20) }, 'as it came');
  const again = part(0, [{ id: 'ann', steps: 3 }]);
  near(gait.offsets([again, next], next), { ann: metres(3) }, 'made again, shorter');
});

test('each part is added up once, though the page asks for all it keeps at every new one', () => {
  const gait = new RecordedGaitContinuity(), seen = { reads: 0 }, parts = Array.from({ length: 16 }, (_, i) => part(i, [{ id: 'ann' }], undefined, seen));
  for (let i = 0; i < parts.length; i++) gait.offsets(parts.slice(Math.max(0, i - 11), i + 1), parts[i]);
  const once = { reads: 0 }, one = part(0, [{ id: 'ann' }], undefined, once), two = part(1, [{ id: 'ann' }]);
  new RecordedGaitContinuity().offsets([one, two], two);
  assert.ok(once.reads > 0, 'the count works');
  assert.equal(seen.reads, parts.length * once.reads);
});

test('#8116: a new part is counted on from the last one: the parts that are kept are not gone through again', () => {
  const gait = new RecordedGaitContinuity(), seen = { reads: 0 }, parts = Array.from({ length: 12 }, (_, i) => {
    const p = part(i, [{ id: 'ann' }, { id: 'bo', steps: i }]), all = p.take.finalState.entities;
    (p.take.finalState as { entities: unknown }).entities = new Proxy(all, { get: (t, k, r) => { seen.reads++; return Reflect.get(t, k, r); } });
    return p;
  });
  const reads = parts.slice(0, 11).map((p, i) => { seen.reads = 0; gait.offsets(parts.slice(0, i + 1), p); return seen.reads; });
  seen.reads = 0;
  near(gait.offsets(parts, parts[11]), { ann: metres(20 * 11), bo: metres(55) }, 'all twelve');
  assert.equal(seen.reads, reads[2], `the twelfth part costs as many looks as the third: ${reads}`);
  near(gait.offsets(parts, parts[4]), { ann: metres(80), bo: metres(6) }, 'an earlier one, after');
});
