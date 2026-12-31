// A thing placed on an outline has its entry's places on that outline, not about its own origin (import-eden's
// `OnOutline`): a Soul in a place of a tennis court or of a dance floor is drawn on it. The expected points are the
// world's: worldd's court_spots.rs has a court's players on it, outline_size.rs a dance floor's.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2Bridge } from './bridge.ts';
import { nodeRec } from './history-nodes.ts';
import { KIND_BOUNDS, KIND_SLOTS } from './source/kind-bounds.ts';
import { bodySlotsOf, defaultLookOf, entityWithLook, seededLooksReady } from './take-bodies.ts';
import { DT, TICK_US } from './takes.ts';
await seededLooksReady();

const Q = 2 ** 30, T0 = 1_000_000_000_000, E = entityWithLook('v2_b_7', defaultLookOf('b.7'));
type Entry = { kind: string; geometry: { bounds_mm: number[] }; slots: Record<string, object> };
const read = (path: string): Entry => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${path}.json`, import.meta.url), 'utf8'));
const floor = read('together/dance_floor');
/** A tennis court with its four places where this test puts them, two at each end (the entry may move its own). */
const court: Entry = { ...read('play/tennis_court'), slots: Object.fromEntries([[-12500, -2500], [-12500, 2500], [12500, -2500], [12500, 2500]].map(([x, z], i) => [`place_${i + 1}`, { admits: 'body', most: 1, at_mm: [x, 0, z] }])) };
const node = (id: string, parent: string | null, extra: object = {}) => ({ id, kind: 'souls:place@1', parent, slot: null, pos: [0, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
/** A box's corners, mm, from its least corner. */
const box = (x: number, z: number, w: number, d: number) => [[x, z], [x + w, z], [x + w, z + d], [x, z + d]];

/** Where the page draws a Soul in place `slot` of a thing of `entry`, metres, and its heading; the kind's entry comes
 *  with the world (`stream`) or with the page's build. */
function drawn(entry: Entry, slot: number, extra: object, stream = true): { p: number[]; yaw: number } {
  const kind = `${entry.kind}@fixture`;
  if (!stream) { KIND_SLOTS[entry.kind] = bodySlotsOf(entry); KIND_BOUNDS[entry.kind] = entry.geometry.bounds_mm; }
  const bridge = new V2Bridge({ rulesVersion: 'test/1' });
  delete KIND_SLOTS[entry.kind]; delete KIND_BOUNDS[entry.kind];
  bridge.receive({ t: 'snapshot', s: { nodes: [node('w.0', null), node('t.1', 'w.0', { kind, ...extra }),
    ...(stream ? [node('k.1', null, { kind: 'souls:kind@1', defines: kind, entry: new TextEncoder().encode(JSON.stringify(entry)) })] : []),
    node('b.7', 't.1', { kind: 'souls:body@1', soul: 'soul-abc-7', slot, at: T0 })], removed: [] } } as never);
  for (let n = 0; n < 10; n++) bridge.receive({ t: 'part', p: { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, nodes: [], removed: [], samples: [] } } as never);
  const tick = T0 / TICK_US + 2 / DT, c = bridge.view.takes.chunks.find((c) => c.fromTick <= tick && tick < c.toTick)!;
  const e = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E];
  return { p: [...e.p], yaw: e.yaw };
}
const near = (got: number[], want: number[], what: string) => got.forEach((v, i) => assert.ok(Math.abs(v - want[i]) < 0.002, `${what}: drawn at ${got.map((x) => x.toFixed(3))}, the world has it at ${want}`));
/** The way a drawn body faces, `[x, z]`. */
const faces = (yaw: number) => [Math.cos(yaw), Math.sin(yaw)];

test('players on a tennis court are drawn on it, two on each half', () => {
  // Eden's sports-tennis-1: 12 m across x, 18 m along z; its node is at the world's origin
  const outline = box(93500, 94500, 12000, 18000);
  for (const stream of [true, false]) for (const [slot, x, z] of [[1, 97.833, 109.75], [2, 101.167, 109.75], [3, 97.833, 97.25], [4, 101.167, 97.25]]) {
    const d = drawn(court, slot, { outline }, stream);
    near(d.p, [x, 0, z], `place ${slot}`);
    near(faces(d.yaw), [1, 0], `the way place ${slot} faces, its entry's front turned with the court`);
  }
});

test('a court that lies along x is not turned', () => {
  for (const [slot, x, z] of [[1, 70.5, -52], [4, 95.5, -47]]) near(drawn(court, slot, { outline: box(65000, -58500, 36000, 18000) }).p, [x, 0, z], `place ${slot}`);
});

test('the one who plays the music on a dance floor placed on an outline is drawn at its deck', () => {
  // the entry's floor is 10.8 by 13.8 m with the deck's place 6.4 m behind its middle
  near(drawn(floor, 1, { outline: box(20000, -8000, 5400, 6900) }).p, [22.7, 0, -7.75], 'half as large, not turned');
  near(drawn(floor, 1, { outline: box(-4000, 30000, 16000, 4000) }).p, [4 - 6.4 * 16 / 13.8, 0, 32], 'turned');
});

test('a square outline has no long side, so nothing on it is turned', () => {
  near(drawn(court, 1, { outline: box(-2000, -2000, 4000, 4000) }).p, [-12.5 * 4 / 36, 0, -2.5 * 4 / 18], 'a court, longer along x');
  near(drawn(floor, 1, { outline: box(-2000, -2000, 4000, 4000) }).p, [0, 0, -6.4 * 4 / 13.8], 'a dance floor, longer along z');
});

test('the thing\'s own places, and a thing with no outline, are as before', () => {
  near(drawn(court, 1, { outline: box(93500, 94500, 12000, 18000), slots: [[1, 98000, 0, 110000, 0, 1]] }).p, [98, 0, 110], 'the world\'s own row');
  near(drawn(court, 1, {}).p, [-12.5, 0, -2.5], 'no outline');
  near(drawn(court, 1, { outline: [[0, 0], [5000, 0]] }).p, [-12.5, 0, -2.5], 'a line is no outline');
});

test('a record of the world\'s history keeps the outline, so the past is drawn the same', () => {
  const outline = box(93500, 94500, 12000, 18000);
  const rec = nodeRec(new Map<number, unknown>([[1, [new Uint8Array(16), 9]], [2, court.kind], [6, new Map([[11, outline]])]]));
  assert.deepEqual(rec.outline, outline);
});
