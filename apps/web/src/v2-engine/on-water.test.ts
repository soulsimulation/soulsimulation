// #11249: a boat that a creator puts down with Build lies on the water, not on the bed.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { BuildNode } from './creator-build.ts';
import { floats, movedTo, restsAt } from './on-water.ts';

const entry = (file: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${file}.json`, import.meta.url), 'utf8')) as Record<string, unknown>;
const boats = ['sailboat', 'rowing_boat', 'canoe', 'motorboat', 'narrowboat'].map((k) => entry(`vehicles/${k}`)), bus = entry('vehicles/open_bus');
const bytes = (e: unknown) => new TextEncoder().encode(JSON.stringify(e)), OWN = 'mine:skiff@1220ab', RAFT = 'mine:crate@1220cd';
type Node = BuildNode & { waterLevel?: number; entry?: Uint8Array; line?: number[][]; lineWidth?: number };
const node = (id: string, kind: string, more: Partial<Node> = {}): [string, Node] => [id, { id, kind, parent: 'w.1', pos: [0, 0, 0], rot: [1 << 30, 0, 0, 0], ...more }];
/** A pond with its water at -0.2 m and a river 6 m wide at 0.5 m, in millimetres; a room's pool; two kinds the world defined. */
const nodes = new Map<string, Node>([
  node('w.0', 'eden:world', { parent: null }), node('w.1', 'eden:ground', { parent: 'w.0' }),
  node('w.2', 'eden:place', { waterLevel: -200, outline: [[-10_000, -10_000], [10_000, -10_000], [10_000, 10_000], [-10_000, 10_000]] }),
  node('w.3', 'eden:place', { waterLevel: 500, line: [[50_000, 0], [50_000, 100_000]], lineWidth: 6_000 }),
  node('w.4', 'eden:room', { outline: [[90_000, 0], [99_000, 0], [99_000, 9_000]] }), node('w.5', 'eden:place', { parent: 'w.4', waterLevel: 3_000, outline: [[90_000, 0], [99_000, 0], [99_000, 9_000]] }),
  node('w.6', 'souls:kind', { parent: 'w.0', defines: OWN, entry: bytes({ format: 'souls-entry/1', kind: 'mine:skiff', looks: { shape: { tags: ['boat'], shapes: [] } } }) }),
  node('w.7', 'souls:kind', { parent: 'w.0', defines: RAFT, entry: bytes({ format: 'souls-entry/1', kind: 'mine:crate', looks: { shape: { shapes: [] } } }) }),
]);

test('what floats is what its entry says: the library\'s boats, and a boat the world defined; nothing else, and nothing unknown', () => {
  for (const b of boats) assert.ok(floats(nodes, `${String(b.kind)}@1220ff`, [...boats, bus]), String(b.kind));
  assert.ok(floats(nodes, OWN, [])); assert.ok(floats(nodes, OWN, null), 'its own record is enough');
  assert.ok(!floats(nodes, `${String(bus.kind)}@1220ff`, [...boats, bus])); assert.ok(!floats(nodes, RAFT, boats));
  assert.ok(!floats(nodes, 'eden:sailboat@1220ff', null), 'no entries here yet: as before');
});

test('it rests on a pond\'s or a river\'s water, on the ground beside it and where the water is too shallow to float it', () => {
  assert.equal(restsAt(nodes, { x: 0, z: 0, ground: -1.4 }), -.2);
  assert.equal(restsAt(nodes, { x: 52, z: 40, ground: -1 }), .5); assert.equal(restsAt(nodes, { x: 54, z: 40, ground: .7 }), .7);
  assert.equal(restsAt(nodes, { x: 9.5, z: 0, ground: -.3 }), -.3, '10 cm deep'); assert.equal(restsAt(nodes, { x: 30, z: 0, ground: .3 }), .3);
  assert.equal(restsAt(nodes, { x: 97, z: 2, ground: 0 }), 0, 'a room\'s pool is no open water');
});

test('moved, it rests again: from the bed or the water onto land, and back; one that hangs over the ground keeps its height over it', () => {
  const pond = { x: 0, z: 0, ground: -1.4 }, bank = { x: 30, z: 0, ground: .3 }, river = { x: 50, z: 40, ground: -1 };
  assert.equal(movedTo(nodes, -.2, pond, bank), .3); assert.equal(movedTo(nodes, .3, bank, pond), -.2); assert.equal(movedTo(nodes, -.2, pond, river), .5);
  assert.equal(movedTo(nodes, -1.4, pond, river), .5, 'one that was put on the bed before comes up');
  assert.ok(Math.abs(movedTo(nodes, 2.3, bank, pond) - 1.8) < 1e-9, 'two metres over the ground, then over the water');
  assert.equal(movedTo(nodes, -.6, pond, bank), .3, 'one the water has risen over since comes up');
  assert.equal(movedTo(nodes, -.2, { ...pond, ground: .4 }, bank), .3, 'and one the ground was filled up round');
});

test('what lies in a water by its entry (#12300) lies so far under the surface, in the shallows on the bed, and on dry land on the ground', () => {
  for (const [k, under] of [['lilypad', 0], ['duck', .106], ['swan', .145], ['koi', .14]] as const) {
    const e = entry(`scenery/${k}`), lies = floats(nodes, `${String(e.kind)}@1220ff`, [e]); assert.equal(lies?.under, under, k);
    assert.ok(Math.abs(restsAt(nodes, { x: 0, z: 0, ground: -1.4 }, lies!) - (-.2 - under)) < 1e-9, k);
    assert.equal(restsAt(nodes, { x: 9.5, z: 0, ground: -.21 }, lies!), under ? -.21 : -.2, k); assert.equal(restsAt(nodes, { x: 30, z: 0, ground: .3 }, lies!), .3);
    assert.ok(Math.abs(movedTo(nodes, -.2 - under, { x: 0, z: 0, ground: -1.4 }, { x: 30, z: 0, ground: .3 }, lies!) - .3) < 1e-9, k);
  }
});
