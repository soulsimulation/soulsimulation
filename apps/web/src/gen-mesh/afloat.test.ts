// A floating thing lies in the water by its own hull; on land it stands where it was put; no water is seen inside it.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/afloat.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import transportKit from '../../../../packages/world-compiler/src/core-kit/transport.json' with { type: 'json' };
import { floatOf } from './afloat.ts';
import { buildKit } from './kit.mesh.ts';
import { MaterialLib } from './materials.ts';
import { animate, bindMotionModel, isBoat } from './motion.ts';

const LEVEL = -0.3, SINK = 0.03; // still water is drawn 3 cm below its level (WorldEntityLayer.ts)
const kits = [...terrainKit, ...transportKit] as unknown as DefInput[];
const shape = (def: { make: unknown }) => { const o = new THREE.Group(); o.add(buildKit({ v: 2, ...(def.make as { args: object }).args }, { materials: new MaterialLib(), tint: (_k, f) => f, params: {}, state: {} })); return o; };

function world() {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'afloat' }), have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...kits.filter((d) => !have.has(d.name) && (have.add(d.name), true))]) w.defineDef(d, 'core', 0);
  const r = applyBatch(w, { ops: [
    { op: 'place', def: 'core/lake@1', name: 'lake', shape: { area: [[-60, -60], [60, -60], [60, 60], [-60, 60]] }, params: { level: LEVEL } },
    { op: 'place', def: 'core/rowing-boat@1', name: 'boat', p: [10, 10] },
  ] } as never, 'god', 0) as { result: { accepted: boolean } };
  assert.equal(r.result.accepted, true, JSON.stringify(r.result).slice(0, 400));
  return w;
}
const lowest = (o: THREE.Object3D) => { o.updateWorldMatrix(true, true); return new THREE.Box3().setFromObject(o, true); };

test('every boat of the kit lies with about a third of its hull under water, by its own shape', () => {
  const said: Record<string, number> = {};
  for (const def of transportKit as unknown as { name: string; tags: string[]; anchor?: string; make: { gen?: string } }[]) {
    if (!isBoat(def as never) || def.make.gen !== 'kit/2') continue;
    const h = floatOf(shape(def))!, under = h.sinks - h.bottom; said[def.name] = +h.sinks.toFixed(3);
    assert.ok(h.rim > h.bottom && under >= (h.rim - h.bottom) / 3 - 1e-9, `${def.name}: ${JSON.stringify(h)}`);
    if (h.bottom < 0) assert.ok(h.sinks < 0.1, `${def.name} has its depth in its shape already`);
  }
  console.log(said);
  assert.ok(Object.keys(said).length >= 3);
});

test('afloat it goes down and up with the swell, never lifting out; on land and on a deck over the water it stays', () => {
  const w = world(), e = w.get('boat')!, def = w.resolvedDef(e.def)!; bindMotionModel(w);
  const at = (x: number, z: number, y: number, t: number) => { const o = shape(def as never); o.position.set(x, y, z); animate(o, e, def, 1e9 + t, { y, yaw: 0 }); return o; };
  let hi = -Infinity, lo = Infinity;
  for (let t = 0; t < 60; t += 0.25) { const b = lowest(at(10, 10, LEVEL, t)).min.y - (LEVEL - SINK); hi = Math.max(hi, b); lo = Math.min(lo, b); }
  assert.ok(hi < -0.03 && lo > -0.35, `its lowest point from the drawn water: ${lo.toFixed(3)} to ${hi.toFixed(3)} m`);
  for (const [x, z, y] of [[200, 200, 0], [10, 10, 1.2]]) { let mid = 0, n = 0; for (let t = 0; t < 78.2; t += 0.1) { mid += at(x, z, y, t).position.y - y; n++; } assert.ok(Math.abs(mid / n) < 0.02, `at ${x},${z} on ${y}: ${mid / n}`); }
});

test('no water is seen inside the hull, from above and from the side, at the top and the foot of the swell', () => {
  const o = shape((transportKit as unknown as { name: string; make: unknown }[]).find((d) => d.name === 'core-rowing-boat')!), h = floatOf(o)!; o.updateWorldMatrix(true, true);
  const lid = o.getObjectByName('hull-lid') as THREE.Mesh, hull = o.children[0], ray = new THREE.Raycaster(); assert.ok(lid); assert.equal(lid.renderOrder, 1); delete (lid as { raycast?: unknown }).raycast;
  let inside = 0, seen = 0;
  for (const water of [h.sinks - SINK - 0.07, h.sinks - SINK, h.sinks - SINK + 0.07]) for (const eye of [[0, 6, 0.01], [3, 3, 0], [0, 2, 5], [4, 1.2, 2]]) for (let x = -0.6; x <= 0.6; x += 0.1) for (let z = -1.5; z <= 1.5; z += 0.15) {
    const from = new THREE.Vector3(...eye as [number, number, number]), to = new THREE.Vector3(x, water, z); ray.set(from, to.clone().sub(from).normalize());
    const wet = from.distanceTo(to), solid = ray.intersectObject(hull, true)[0]?.distance ?? Infinity; if (solid < wet) continue; // behind the hull's side
    const under = new THREE.Raycaster(to, new THREE.Vector3(0, -1, 0)).intersectObject(hull, true).length > 0; if (!under) continue; // beside the hull
    inside++; if (!((ray.intersectObject(lid)[0]?.distance ?? Infinity) < wet)) seen++;
  }
  assert.ok(inside > 100, `${inside}`); assert.ok(seen <= inside * 0.01, `${seen} of ${inside} looks see water in the hull`);
});

test('the lid covers the hull and nothing beside it: the lake is drawn between a boat and its oars', () => {
  for (const def of transportKit as unknown as { name: string; tags: string[]; anchor?: string; make: { gen?: string } }[]) {
    if (!isBoat(def as never) || def.make.gen !== 'kit/2') continue;
    const o = shape(def); floatOf(o); o.updateWorldMatrix(true, true); const lid = o.getObjectByName('hull-lid') as THREE.Mesh | undefined; if (!lid) continue; delete (lid as { raycast?: unknown }).raycast;
    const box = new THREE.Box3().setFromObject(o, true), ray = new THREE.Raycaster(), down = new THREE.Vector3(0, -1, 0), up = new THREE.Vector3(0, 1, 0); let on = 0, bare = 0;
    for (let x = box.min.x; x <= box.max.x; x += 0.03) for (let z = box.min.z; z <= box.max.z; z += 0.03) {
      ray.set(new THREE.Vector3(x, 9, z), down); const hit = ray.intersectObject(lid)[0]; if (!hit) continue; on++;
      ray.set(new THREE.Vector3(x, -9, z), up); if (!((ray.intersectObject(o.children[0], true)[0]?.point.y ?? Infinity) < hit.point.y)) bare++; // seen from below
    }
    assert.ok(on > 100 && bare <= on * 0.01, `${def.name}: ${bare} of ${on} places of the lid have no hull under them`);
  }
});

test('in 0.10 m of water the hull lies still on the bed, from the first picture on', () => {
  const w = world(), e = w.get('boat')!, def = w.resolvedDef(e.def)!, o = shape(def as never); bindMotionModel(w);
  w.terrain.peek = w.terrain.sample = () => LEVEL - 0.1;
  for (let t = 0; t < 3; t += 1 / 30) { o.position.set(10, LEVEL, 10); animate(o, e, def, 2e9 + t, { y: LEVEL, yaw: 0 }); assert.ok(Math.abs(o.position.y - (LEVEL - 0.1)) < 1e-6, `its foot ${o.position.y - (LEVEL - 0.1)} m over the bed at ${t}`); }
});

test('the water under a resting boat is looked up once a second, and an edit under it is seen', () => {
  const w = world(), e = w.get('boat')!, def = w.resolvedDef(e.def)!, o = shape(def as never); bindMotionModel(w);
  let asked = 0, bed = LEVEL - 2; w.terrain.peek = w.terrain.sample = () => { asked++; return bed; };
  const at = (t: number, x = 10) => { o.position.set(x, LEVEL, 10); animate(o, e, def, 3e9 + t, { y: LEVEL, yaw: 0 }); return o.position.y; };
  for (let t = 0; t < 0.95; t += 1 / 60) at(t); assert.equal(asked, 1);
  at(0.96, 10.2); assert.equal(asked, 2);
  bed = LEVEL - 0.1; assert.ok(Math.abs(at(2.6) - bed) < 1e-6, 'it lies on the raised bed');
});

test('equal boats are read once and share the lid\'s shape', () => {
  const def = (transportKit as unknown as { name: string; make: unknown }[]).find((d) => d.name === 'core-rowing-boat')!, a = shape(def), b = a.clone(true);
  floatOf(a); const g = (a.getObjectByName('hull-lid') as THREE.Mesh).geometry; floatOf(b);
  assert.equal((b.getObjectByName('hull-lid') as THREE.Mesh).geometry, g); assert.deepEqual(floatOf(a), floatOf(b));
});

test('a hull built of boxes, a floor and four walls, is one hull with a lid from wall to wall; of two hulls apart, one is', () => {
  const box = (w: number, h: number, d: number, x: number, y: number, z: number) => { const o = new THREE.Mesh(new THREE.BoxGeometry(w, h, d)); o.position.set(x, y, z); return o; };
  const lidOn = (...parts: THREE.Mesh[]) => { const o = new THREE.Group(); o.add(...parts); const hull = floatOf(o)!, size = new THREE.Box3().setFromObject(o.getObjectByName('hull-lid')!).getSize(new THREE.Vector3()); return { hull, size }; };
  const boxes = () => [box(1.3, 0.08, 2.9, 0, 0.04, 0), ...[-0.66, 0.66].map((x) => box(0.08, 0.56, 3, x, 0.28, 0)), ...[-1.46, 1.46].map((z) => box(1.3, 0.56, 0.08, 0, 0.28, z))];
  const tub = lidOn(...boxes(), box(1.24, 0.04, 0.3, 0, 0.37, 0.1));
  assert.ok(tub.size.x > 1.25 && tub.size.z > 2.8, `its lid is ${tub.size.x} by ${tub.size.z} m`); assert.ok(Math.abs(tub.hull.sinks - 0.56 / 3) < 0.01, `it sinks ${tub.hull.sinks} m`);
  const more = lidOn(...boxes(), box(0.06, 0.1, 2.6, 0, 0.05, 0), box(0.04, 0.56, 0.4, 0, 0.28, 1.7), box(0.12, 1.4, 0.12, 0.76, 0.7, 0));
  assert.ok(Math.abs(more.size.x - tub.size.x) < 0.01 && Math.abs(more.size.z - tub.size.z) < 0.01, 'a keel, a rudder and a post that touch it widen nothing');
  const planks = lidOn(...[-0.57, -0.38, -0.19, 0, 0.19, 0.38, 0.57].map((x) => box(0.18, 0.1, 3.25, x, 0.075, 0)), ...[-0.625, 0.625].flatMap((x) => [box(0.07, 0.41, 3.35, x, 0.285, 0), box(0.1, 0.05, 3.39, x, 0.51, 0)]), ...[-1.625, 1.625].map((z) => box(1.22, 0.4, 0.11, 0, 0.26, z)), box(2.6, 0.05, 0.05, 0, 0.45, 0.3));
  assert.ok(planks.hull.rim > 0.45 && planks.size.x > 1.2 && planks.size.x < 1.35, `walls that begin a little over a floor of planks are its hull, an oar across it is not: rim ${planks.hull.rim} m, lid ${planks.size.x} m wide`);
  const two = lidOn(box(0.5, 0.5, 4, -1, 0.25, 0), box(0.5, 0.5, 4, 1, 0.25, 0), box(2.5, 0.1, 2, 0, 0.6, 0));
  assert.ok(two.size.x < 0.6, `a lid ${two.size.x} m wide hides the water between two hulls`);
});
