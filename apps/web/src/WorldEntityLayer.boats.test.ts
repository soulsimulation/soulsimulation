// #11074: a boat whose exact place its record gives (an own kind's) lies in the water, and goes to it and out of it with no jump.
import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three'; import { registerHooks } from 'node:module';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import terrainKit from '../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import transportKit from '../../../packages/world-compiler/src/core-kit/transport.json' with { type: 'json' };
import { arrivalMark } from './arrival-marks.ts';
import { buildKit } from './gen-mesh/kit.mesh.ts';
import { MaterialLib } from './gen-mesh/materials.ts';
import { bindMotionModel } from './gen-mesh/motion.ts';
arrivalMark('card-done');
const LEVEL = -0.3;

async function lake() {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href, h = registerHooks({ load(url, c, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export {meshFor} from './registry.ts';" } : next(url, c); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => h.deregister());
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'afloat' }), have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...([...terrainKit, ...transportKit] as unknown as DefInput[]).filter((d) => !have.has(d.name) && (have.add(d.name), true))]) w.defineDef(d, 'core', 0);
  applyBatch(w, { ops: [{ op: 'place', def: 'core/lake@1', name: 'lake', shape: { area: [[-60, -60], [60, -60], [60, 60], [-60, 60]] }, params: { level: LEVEL } }, { op: 'place', def: 'core/rowing-boat@1', name: 'boat', p: [10, 10] }] } as never, 'god', 0);
  bindMotionModel(w);
  const e = w.get('boat')!, def = w.resolvedDef(e.def)!, obj = new THREE.Group(); obj.add(buildKit({ v: 2, ...(def.make as unknown as { args: object }).args }, { materials: new MaterialLib(), tint: (_k: string, f: string) => f, params: {} } as never) as THREE.Object3D);
  const layer = new WorldEntityLayer((p) => p); layer.active = true; const a = layer as any; a.thingsGroup.add(obj);
  a.model = { entities: new Map([[e.id, e]]), resolvedDef: () => def, ground: () => ({ extent: [0, 0, 0, 0] }) };
  const at = new THREE.Vector3(10, LEVEL, 10); a.drawn.set(e.id, { obj, from: { p: at, s: 1 }, to: { p: at.clone(), s: 1 }, t0: 0, dur: 0.001, defHash: 'boat', world: true, settled: false, motion: { entity: e, def, yaw: 0.6, glowOnly: false } });
  let now = 1e6; const seat = new THREE.Vector3(10, LEVEL + 0.4, 10), dt = 1 / 60;
  /** One picture with the boat given at height `y`, tilted by `tilt`; → how far the hull's middle, its rim and a rider are from the picture before, over the way it was given. */
  let was: THREE.Vector3[] | null = null, wasX = 10;
  const picture = (y: number, tilt = 0, x = 10, given = true) => {
    const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(0, 0.6, tilt, 'YXZ')); layer.carrying(new Set([e.id])); layer.nativeTransportPoses(given ? { [e.id]: { p: [x, y, 10], q: [q.w, q.x, q.y, q.z] } } : {}); layer.update(dt, now += 1000 * dt); obj.updateMatrixWorld(true);
    const m = layer.drawnMoveOf(e.id), rider = seat.clone().setX(x).setY(y + 0.4), went = new THREE.Vector3(x - wasX, 0, 0); wasX = x; if (m) rider.applyMatrix4(m); const points = [new THREE.Vector3(), new THREE.Vector3(0.65, 0.5, 0)].map((p) => p.applyMatrix4(obj.matrixWorld)); points.push(rider);
    const step = was ? points.map((p, i) => p.clone().sub(went).distanceTo(was![i])) : [0, 0, 0]; was = points; return { step, y: obj.position.y, rider: rider.y };
  };
  return { layer, picture };
}

test('a boat of its own kind, given at rest on the water, lies in it from the first picture, and what sits in it goes with it', async () => {
  const { layer, picture } = await lake(); let low = Infinity, high = -Infinity, off = 0;
  for (let i = 0; i < 1800; i++) { const p = picture(LEVEL); low = Math.min(low, p.y); high = Math.max(high, p.y); if (i > 0) off = Math.max(off, Math.abs((p.rider - 0.4) - p.y)); }
  assert.ok(high < LEVEL - 0.05 && low > LEVEL - 0.35, `it lies ${low} to ${high}`); assert.ok(off < 0.03, `its rider is ${off} m off`); layer.dispose();
});

test('put down on the water, straightened, tilted and lifted off it, neither the boat nor its rider jumps', async () => {
  const { layer, picture } = await lake(), most = { boat: 0, rim: 0, rider: 0 }, see = (y: number, tilt: number) => { const { step } = picture(y, tilt); most.boat = Math.max(most.boat, step[0]); most.rim = Math.max(most.rim, step[1]); most.rider = Math.max(most.rider, step[2]); };
  for (let round = 0; round < 6; round++) {
    for (let i = 0; i < 30 + round * 37; i++) see(LEVEL, 0.05);                 // held, tilted
    for (let i = 0; i < 150; i++) see(LEVEL, 0);                               // let go, level
    for (let i = 0; i < 120; i++) see(LEVEL + i / 120, 0);                     // lifted, level, half a metre a second
    for (let i = 0; i < 120; i++) see(LEVEL + 1 - i / 120, 0.05);              // and lowered
  }
  console.log('the most from one picture to the next, m:', most);
  // it is lifted 8 mm a picture and rolls by itself; the hand that tilts it by 0.05 moves its rim by 3 cm in one
  assert.ok(most.boat < 0.02 && most.rider < 0.02 && most.rim < 0.055, JSON.stringify(most)); layer.dispose();
});

test('one that sets off, goes 15 m and stops keeps to its way on the water: nothing jumps when it starts or lands', async () => {
  const { layer, picture } = await lake(); let most = 0, rider = 0;
  for (let i = 0; i < 1500; i++) { const u = Math.max(0, Math.min(1, (i - 300) / 900)), { step } = picture(LEVEL, 0, 10 + 15 * u); most = Math.max(most, step[0], step[1]); rider = Math.max(rider, step[2]); }
  console.log('under way, the most from one picture to the next over its way, m:', most, rider); assert.ok(most < 0.01 && rider < 0.01, `${most} ${rider}`); layer.dispose();
});

test('nothing jumps when its place begins to be given, and when it is given no more', async () => {
  const { layer, picture } = await lake(); let most = 0;
  for (let i = 0; i < 1200; i++) { const { step } = picture(LEVEL, 0, 10, i % 300 >= 120); most = Math.max(most, ...step); }
  console.log('its place given or not, the most from one picture to the next, m:', most); assert.ok(most < 0.01, `${most}`); layer.dispose();
});
