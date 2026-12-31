// things/catalog/entity-list.ts: the list is exactly Object.values' list, and entitiesById is that list sorted by id.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { emptyWorld, human, addAll, component } from './factory.ts';
import { entitiesById, listEntities } from './entity-list.ts';
import type { SpatialScene } from '../../../../../packages/protocol/src/spatial.ts';
import type { Entity, WorldState } from './types.ts';

const open = (half: number): SpatialScene => ({
  bounds: [-half, -half, half, half],
  levels: [{ id: 0, y: 0, label: 'ground' }],
  surfaces: [{ id: 'ground', level: 0, y: 0, obb: { c: [0, 0], half: [half, half], yaw: 0 } }],
  obstacles: [],
  links: [],
});
const fixtures = (n: number): Entity[] =>
  Array.from({ length: n }, (_, i) => ({ ...component(`f${(i * 7919) % n}`, 'test-wall', [-15 + (i % 30), 0, 12 + Math.floor(i / 30)], 0, { phase: 'stored' }), kind: 'fixture' as const }));
/** A world that breaks several invariants at once: overlapping people, an unsupported part, a part held by nobody. */
function world(): WorldState {
  return addAll(
    emptyWorld('open', open(30)),
    ...fixtures(120),
    human('p1', 0, 0), human('p2', 0.2, 0), human('p3', 5, 5),
    component('loose', 'beam-12ft', [8, 0, -8], 0, { phase: 'staged', support: { kind: 'none' } }),
    component('ghost-held', 'beam-12ft', [-8, 0, -8], 0, { phase: 'staged', support: { kind: 'held', by: ['nobody'] } }),
  );
}

test('listEntities is Object.values: integer-like keys first (ascending), then insertion order, own keys only', () => {
  const proto = { inherited: { id: 'x' } } as unknown as WorldState['entities'];
  const ents = Object.assign(Object.create(proto), { b: { id: 'b' }, '10': { id: '10' }, a: { id: 'a' }, '2': { id: '2' }, '-1': { id: '-1' }, '01': { id: '01' } }) as WorldState['entities'];
  delete (ents as Record<string, unknown>).a; (ents as Record<string, unknown>).a = { id: 'a2' };
  assert.deepEqual(listEntities(ents), Object.values(ents));
  assert.deepEqual(listEntities(ents).map((e) => e.id), ['2', '10', 'b', '-1', '01', 'a2']);
  const w = world();
  assert.deepEqual(listEntities(w.entities), Object.values(w.entities));
  assert.deepEqual(entitiesById(w).map((e) => e.id), Object.keys(w.entities).sort());
  assert.deepEqual(Object.values(w.entities).map((e) => e.id), Object.keys(w.entities), 'sorting by id leaves the world alone');
});
