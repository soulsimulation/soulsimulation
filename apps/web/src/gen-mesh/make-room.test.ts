// #11851: an edit that lays a path, a floor or a house over a wood takes the plants it covers and moves no other.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/make-room.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import { makeRoom } from './ecology.mesh.ts';
import { meshFor, type MeshCtx } from './registry.ts';

const kit = (name: string, box: number[]) => ({ schema: 'def/1', name, size: { box }, layer: 'decor', make: { kind: 'gen', gen: 'kit/2', args: { v: 2, shapes: [{ kind: 'box', at: [0, box[1]! / 2, 0], size: box }] } } }) as unknown as DefInput;
function world() {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'room' }), have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...(terrainKit as unknown as DefInput[]).filter((d) => !have.has(d.name)), kit('court', [6, 0.1, 14]), kit('basket', [0.6, 0.1, 0.6])]) w.defineDef(d, 'core', 0);
  return w;
}
const add = (w: WorldModel, ...ops: unknown[]) => { const r = applyBatch(w, { ops } as never, 'god', 0) as { result: { accepted: boolean } }; assert.equal(r.result.accepted, true, JSON.stringify(r.result)); };
const wood = { op: 'place', def: 'core/woodland@1', name: 'wood', shape: { area: [[0, 0], [60, 0], [60, 60], [0, 60]] } };
/** Where the wood's plants are drawn, `x,z` to a centimetre. */
function drawn(w: WorldModel): string[] {
  const entity = w.get('wood')!, def = w.resolvedDef(entity.def)!, params: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(def.params)) if ((v as { default?: unknown }).default !== undefined) params[k] = (v as { default?: unknown }).default;
  const o = meshFor(def)!.build({ entity, def, params: { ...params, ...entity.params }, args: {}, baked: w.bake(def, {}, 0, entity.shape), model: w, tint: (_k: unknown, f: string) => f } as unknown as MeshCtx), out = new Set<string>(), m = new THREE.Matrix4(), p = new THREE.Vector3();
  o?.traverse((c) => { const i = c as THREE.InstancedMesh; if (i.isInstancedMesh) for (let k = 0; k < i.count; k++) { i.getMatrixAt(k, m); p.setFromMatrixPosition(m); out.add(`${p.x.toFixed(2)},${p.z.toFixed(2)}`); } });
  return [...out].sort();
}
const at = (s: string) => s.split(',').map(Number) as [number, number];

for (const [what, op, over] of [
  ['a path', { op: 'place', def: 'core/footpath@1', name: 'new', shape: { path: [[-5, 30], [65, 30]] } }, ([, z]: [number, number]) => Math.abs(z - 30) < 0.7],
  ['a court', { op: 'place', def: 'court@1', name: 'new', p: [30, 30] }, ([x, z]: [number, number]) => Math.abs(x - 30) < 3 && Math.abs(z - 30) < 7],
] as const) test(`${what} laid over a wood takes the plants under it and moves no other`, () => {
  const w = world(); add(w, wood); const before = drawn(w), under = before.filter((s) => over(at(s)));
  assert.ok(under.length > 0, `plants stand there: ${under.length} of ${before.length}`);
  add(w, op); const again = makeRoom(w, [w.get('new')!]);
  assert.deepEqual(again.map((e) => e.name), ['wood'], 'the wood is drawn again');
  const after = drawn(w), stay = new Set(before);
  assert.deepEqual(after.filter((s) => over(at(s))), [], 'nothing stands on it'); assert.ok(after.every((s) => stay.has(s)), 'no other plant came or moved');
  assert.ok(before.length - after.length >= under.length && after.length > before.length / 2, `${before.length} to ${after.length}`);
  assert.deepEqual(makeRoom(w, [w.get('new')!]), [], 'said once'); assert.deepEqual(drawn(w), after, 'and the same when it is drawn once more');
});

test('a small thing set down in a wood, or a path beside it, leaves the wood alone', () => {
  const w = world(); add(w, wood); const before = drawn(w), [x, z] = at(before[0]!);
  add(w, { op: 'place', def: 'basket@1', name: 'basket', p: [x + 0.2, z] }, { op: 'place', def: 'core/footpath@1', name: 'beside', shape: { path: [[-20, -20], [80, -20]] } });
  assert.deepEqual(makeRoom(w, [w.get('basket')!, w.get('beside')!]), []);
});
