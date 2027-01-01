// What hangs from a ceiling gives way to the page's own camera right beside it, and nothing else does.
// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/hangs-near.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import * as THREE from 'three';
import { GENERATORS, type Value } from '@souls/generators';
import { CORE_KIT, WorldModel, type Entity } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from '../gen-mesh/registry.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import '../gen-mesh/building.mesh.ts';
import { HANGS, type RoomHere } from './hangs-near.ts';

const g = globalThis as { location?: unknown }; g.location ??= new URL('http://offline.invalid/w/fixture');
const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
const hooks = registerHooks({ load(url, context, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, context); } });
const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hooks.deregister());

/** A hall of one room, turned and set off from the middle of the world, as the page draws it. */
function hall() {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'b1' }); for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  const def = w.def('core/hall@1')!, params = Object.fromEntries(Object.entries({ ...GENERATORS['building/1'].params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default]));
  Object.assign(params, { w: 8, d: 6, floorHeight: 3, plan: { floors: [{ rooms: [{ id: 'room', name: 'Room', rect: [0, 0, 8, 6] }], exterior: [{ room: 'room', wall: 's', kind: 'door', at: .5, width: 1.5 }] }], stairs: [] } });
  const e = { id: 'b1', def: def.ref, in: { parent: 'world' }, by: 'b1', born: 0, v: 1, params } as Entity;
  const ctx = { def, entity: e, params, args: def.make.kind === 'gen' ? def.make.args ?? {} : {}, baked: w.bake(def, params as Record<string, Value>, 7), model: w, materials: new MaterialLib(), tint: (_k: string, f: string) => f } as unknown as MeshCtx;
  const obj = meshFor(def)!.build(ctx)! as THREE.Object3D; obj.position.set(40, 2, -7); obj.rotation.y = .6; obj.updateMatrixWorld(true); return obj;
}
type Put = { obj: THREE.Object3D }; type Inner = { drawn: Map<string, object>; thingsGroup: THREE.Group; model: unknown };
function room(things: Record<string, [at: [number, number, number], size: [number, number, number]]>, held = true) {
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as Inner, scene = new THREE.Scene(), house = hall(); layer.active = true; layer.freezeSettled = true; scene.add(layer.group);
  const put = (id: string, obj: THREE.Object3D): Put => { inner.thingsGroup.add(obj); const p = obj.position.clone(); inner.drawn.set(id, { settled: true, obj, from: { p, s: 1 }, to: { p: p.clone(), s: 1 }, t0: 0, dur: .001, defHash: id }); return { obj }; };
  put('house', house); const out: Record<string, THREE.Object3D> = {}, at = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z).applyMatrix4(house.matrixWorld);
  for (const [id, [p, s]] of Object.entries(things)) { const o = new THREE.Group(), m = new THREE.Mesh(new THREE.BoxGeometry(...s)); m.position.y = s[1] / 2; o.add(m); o.position.copy(at(...p)); o.rotation.y = .6; out[id] = put(id, o).obj; }
  inner.model = { entities: new Map<string, object>([['house', { id: 'house', def: 'x@1', in: { parent: 'world' } }], ...Object.keys(things).map((id) => [id, { id, def: 'x@1', in: held ? { parent: 'house', slot: 'room' } : { parent: 'world' } }] as const)]) };
  let now = 1000; const look = (eye: [number, number, number] | null) => { now += 16; layer.update(.016, now); scene.updateMatrixWorld(); layer.giveWay(eye && at(...eye), now); return Object.keys(out).filter((id) => !out[id].visible); };
  look(null); look(null); return { look, house, at };
}

test('a building says which room a point is in, in the world\'s heights', () => {
  const { house, at } = room({}), of = (x: number, y: number, z: number) => (house.userData.interior as { roomAt(p: THREE.Vector3): RoomHere | null }).roomAt(at(x, y, z));
  const r = of(1, 1.6, 1)!; assert.equal(r.id, 'room'); assert.ok(r.low > 2 && r.low < 2.2 && r.high - r.low > 2.7 && r.high - r.low < 3, `${r.low} to ${r.high}`);
  assert.ok(Math.abs(r.wall(at(0, 1, 0)) - 3) < .35, 'the middle is three metres from the long walls'); assert.equal(r.wall(at(0, 1, 9)), 0);
  assert.equal(of(0, 1.6, 9), null, 'the garden is no room'); assert.equal(of(0, 9, 0), null, 'nor is the air over the roof');
});

test('a lamp hung beside the camera gives way in the very picture, and comes back when the camera has gone', () => {
  for (const held of [true, false]) {
  const { look } = room({ lamp: [[0, 2, 0], [.6, .9, .6]], far: [[3, 2, 0], [.6, .9, .6]], stand: [[.5, .1, .5], [.3, 2.8, .3]], cupboard: [[0, 1.7, -2.8], [.8, 1.1, .3]], bowl: [[.3, 1, .3], [.3, .2, .3]] }, held); // (on the new engine a thing stands in the world itself, not in its house)
  assert.deepEqual(look([0, 1.7, 2.6]), [], 'from across the room it hangs there');
  assert.deepEqual(look([0, 1.7, .9]), ['lamp'], 'beside it: it alone, not what stands on the floor or a table');
  assert.deepEqual(look([0, 1.7, 1.5]), ['lamp'], 'a little farther off it does not come and go');
  assert.deepEqual(look([0, 1.7, 2.6]), []);
  assert.deepEqual(look([0, 1.9, -2.2]), [], 'a cupboard on the wall stays');
  assert.deepEqual(look([0, 1.7, .9]), ['lamp']); assert.deepEqual(look(null), [], 'the viewer\'s own camera sees all of it');
  }
  assert.ok(HANGS.back > 1);
});
