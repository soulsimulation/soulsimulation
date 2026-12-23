import assert from 'node:assert/strict';
import test from 'node:test';
import { RecordedCarry } from './recorded-carry.ts';

// #9718: where a sample or a record goes in its list is sought from the end, and a pose is compared field by field.
const Q = 2 ** 30, S = 1_000_000, turned = [0, 0, Q, 0];
const node = (more: object = {}) => ({ id: 'x.1', kind: 'eden:crate@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: 0, slots: [[1, 0, 0, 0, 0, 1]], ...more });
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, slots: [[1, 0, 2000, 0, 0, 1], [2, 0, 3000, 0, 0, 1]] };
const other = { ...world, id: 'w.2', parent: 'w.0' };
const sample = (s: number, x: number) => ['x.1', 'w.0', null, s * S, x * S, 0, 0, [Q, 0, 0, 0]];
const start = () => { const c = new RecordedCarry(); c.receive({ t: 'snapshot', s: { nodes: [world, other, node()], removed: [] } } as never); return c; };
const part = (c: RecordedCarry, from: number, to: number, p: object) => c.receive({ t: 'part', p: { from: from * S, to: to * S, nodes: [], removed: [], samples: [], ...p } } as never);
const x = (c: RecordedCarry, s: number) => c.pose('x.1', s * S)?.p[0];

test('samples that come late, twice or out of order stand in the order of time, the last of one moment kept', () => {
  const c = start();
  part(c, 0, 5, { samples: [sample(1, 1), sample(5, 5), sample(3, 30), sample(2, 2), sample(3, 3), sample(5, 7), sample(0.5, 0.5)] });
  assert.deepEqual([0.5, 1, 1.5, 2, 3, 4, 5].map((s) => x(c, s)), [0.5, 1, 1.5, 2, 3, 5, 7]);
  assert.deepEqual(c.evidence('x.1', 3 * S)!.frames[0].bracket.map((r) => [r[3] / S, r[4] / S]), [[3, 3], [5, 7]]);
});
test('changes that come late or twice for one moment stand in the order of time, the last kept', () => {
  const c = start(), to = (s: number, m: number) => ({ at: s * S, node: 'x.1', pose: { parent: 'w.0', slot: null, pos: [m * S, 0, 0], rot: [Q, 0, 0, 0] } });
  part(c, 0, 5, { nodes: [node({ pos: [4 * S, 0, 0] })], carryChanges: [to(4, 4), to(2, 20), to(1, 1), to(2, 2)] });
  assert.deepEqual([0.5, 1, 1.5, 2, 3, 4, 5].map((s) => x(c, s)), [0, 1, 1, 2, 2, 4, 4]);
});
for (const [what, more, moved] of [['another parent', { parent: 'w.2' }, true], ['another slot', { slot: 2 }, true], ['another place', { pos: [0, 0, 1] }, true], ['another turn', { rot: turned }, true], ['only another name', { name: 'Crate' }, false]] as const)
  test(`a record with ${what} ${moved ? 'ends' : 'goes on with'} the motion before it`, () => {
    const c = start(), was = c.nodes.get('x.1')!;
    part(c, 0, 1, { nodes: [{ ...was, slot: 1 }] }); // stands in a slot from second 1
    part(c, 1, 2, { samples: [['x.1', 'w.0', 1, 1.5 * S, 9 * S, 0, 0, [Q, 0, 0, 0]]] });
    part(c, 2, 3, { nodes: [{ ...was, slot: 1, ...more }] });
    const f = c.evidence('x.1', 3 * S);
    assert.equal(f ? f.frames[0].bracket[0][3] >= f.frames[0].recordAt : false, !moved);
  });
test('the ground’s record come again is no new one while its terrain is the same, and is one when a single byte differs', () => {
  const tiles = (more: { size?: number; other?: number; from?: number } = {}) => { // `from`: where in its buffer the array starts
    const { size = 4099, other = -1, from = 0 } = more, h = new Uint8Array(new ArrayBuffer(size + from), from, size).map((_, i) => i % 251);
    const at = new Uint8Array(new ArrayBuffer(size + from), from, size); at.set(h); if (other >= 0) at[other] ^= 1;
    return [[0, 0, at, new Uint8Array(4)]];
  };
  const kept = (more: object) => {
    const c = new RecordedCarry(), ground = { ...world, id: 'w.1', parent: 'w.0' };
    c.receive({ t: 'snapshot', s: { nodes: [world, { ...ground, tiles: tiles() }], removed: [] } } as never);
    part(c, 0, 1, { nodes: [{ ...ground, tiles: tiles() }] });
    const first = c.nodeAt('w.1', S);
    part(c, 1, 2, { nodes: [{ ...ground, tiles: tiles(more) }] });
    return c.nodeAt('w.1', 2 * S) === first;
  };
  assert.deepEqual([{}, { from: 1 }, { from: 4 }].map(kept), [true, true, true], 'the same, wherever it lies');
  assert.deepEqual([{ other: 0 }, { other: 2050 }, { other: 4095 }, { other: 4098 }, { other: 4098, from: 1 }, { size: 4098 }, { size: 4100 }].map(kept), Array(7).fill(false), 'first, middle, the last of four, the last, and another length');
});
