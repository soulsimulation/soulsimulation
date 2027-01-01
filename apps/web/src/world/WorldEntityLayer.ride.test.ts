// Offline: node --test --test-concurrency=1 apps/web/src/world/WorldEntityLayer.ride.test.ts
// BALLOON-BODY: a god's ride balloon is ONE balloon: whenever its Core twin exists (grounded or aloft) the drawn entity takes
// the twin's position, height and yaw, and it never hovers/bobs on its own (Core's vehicle owns its motion).
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { rideMotionDef } from '../gen-mesh/kits/ride-balloon.ts';
import { arrivalMark } from '../start/arrival-marks.ts';
import { isDriven } from '../v2-engine/driven-things.ts';

arrivalMark('card-done');  // motion runs (it is held under the arrival card)

const balloonDef = { tags: ['balloon', 'carrier'], components: { hover: { amp: 0.2, period: 4 } }, make: { kind: 'kit' } };

async function layerWithBalloon(name: string | null = 'eden-balloon') {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hooks = registerHooks({ load(url, context, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, context); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hooks.deregister());
  const layer = new WorldEntityLayer((p) => p);
  layer.active = true;
  const entity = { id: 'e1', ...(name ? { name } : {}), def: 'd1', in: { parent: 'world' }, seed: 1 };
  const inner = layer as unknown as { model: unknown; drawn: Map<string, unknown>; thingsGroup: THREE.Group };
  inner.model = { entities: new Map([['e1', entity]]), resolvedDef: () => balloonDef, ground: () => ({ extent: [0, 0, 0, 0] }) };
  const obj = new THREE.Group(); obj.position.set(-20, 0, -9); inner.thingsGroup.add(obj);
  const p = new THREE.Vector3(-20, 0, -9);
  // what the layer's build draws for this def: motion from rideMotionDef (the hover dropped)
  const mdef = rideMotionDef(balloonDef as never) as typeof balloonDef;
  inner.drawn.set('e1', { settled: true, obj, from: { p, s: 1 }, to: { p: p.clone(), s: 1 }, t0: 0, dur: 0.001, defHash: 'e1',
    world: true, motion: { entity, def: mdef, yaw: 0, glowOnly: false } });
  let now = 30_000;
  const frame = () => { now += 16; layer.update(0.016, now); };
  return { layer, obj, frame };
}

test('ride balloon: the hover bob is dropped from its motion def (Core owns its motion); other defs keep theirs', () => {
  assert.equal('hover' in rideMotionDef(balloonDef).components, false);
  const lamp = { tags: ['lamp'], components: { hover: { amp: 1 } } };
  assert.equal(rideMotionDef(lamp as never), lamp);
});

test('ride balloon: the drawn entity follows a moving Core twin, grounded then aloft, with its yaw and no hover offset', async () => {
  const { layer, obj, frame } = await layerWithBalloon();
  const twin: [number, number, number][] = [[-20, 0, -9], [-21.5, 0, -8.4], [-30, 12.3, -6], [-36.58, 39.55, -3.32]];
  for (const [i, p] of twin.entries()) {
    const yaw = -2.841 + i * 0.1;
    for (let f = 0; f < 3; f++) { layer.poseOverride('eden-balloon', p, yaw); frame(); }
    assert.deepEqual(obj.position.toArray().map((v) => +v.toFixed(3)), p.map((v) => +v.toFixed(3)), `pose ${i}`);
    assert.ok(Math.abs(obj.rotation.y - -yaw) < 1e-6, `yaw ${i}: ${obj.rotation.y}`);
  }
  layer.poseOverride('eden-balloon', null); frame(); frame();
  assert.deepEqual(obj.position.toArray(), [-20, 0, -9], 'back at its own pose when the twin is gone');
});

test('ride balloon: one with no name (a new-engine world records it under its id) is a ride by its id and follows its twin', async () => {
  const { layer, obj, frame } = await layerWithBalloon(null);
  assert.deepEqual(layer.rideNames(), ['e1']);
  const aloft: [number, number, number] = [-105.5, 83.8, -278.8];
  for (let f = 0; f < 3; f++) { layer.poseOverride('e1', aloft, 0); frame(); }
  assert.deepEqual(obj.position.toArray().map((v) => +v.toFixed(3)), aloft);
  layer.poseOverride('e1', null); frame(); frame();
  assert.deepEqual(obj.position.toArray(), [-20, 0, -9], 'home when the twin is gone');
});

test('#4932: a thing driven over the ground, whatever its kind and its name, is drawn where the take has it, turned as it goes', async () => {
  const { layer, obj, frame } = await layerWithBalloon('bicycle');
  const m = (layer as unknown as { model: { resolvedDef: () => unknown } }).model;
  m.resolvedDef = () => ({ tags: ['transport'], components: {}, make: { kind: 'kit' } });
  assert.deepEqual(layer.rideNames(), [], 'one that only stands there is drawn where it stands');
  isDriven('e1'); isDriven('gone');
  assert.deepEqual(layer.rideNames(), ['e1'], 'by its id: two things may have one name');
  for (const [x, yaw] of [[-18, 0.2], [-10, 1.4]]) {
    for (let f = 0; f < 3; f++) { layer.poseOverride('e1', [x, 0, -9], yaw); frame(); }
    assert.deepEqual([+obj.position.x.toFixed(3), +obj.rotation.y.toFixed(3)], [x, -yaw]);
  }
});

test('#11015: what stands high up in a driven thing is drawn at the height the take has it, not raised by it again', async () => {
  const { layer, obj, frame } = await layerWithBalloon('loaf'), inner = layer as unknown as { model: { resolvedDef: () => unknown }; drawn: Map<string, { to: { p: THREE.Vector3 } }> };
  inner.model.resolvedDef = () => ({ tags: [], components: {}, make: { kind: 'kit' } }); inner.drawn.get('e1')!.to.p.y = 0.96; isDriven('e1');
  for (let f = 0; f < 3; f++) { layer.poseOverride('e1', [-10, 0.96, -9], 0); frame(); }
  assert.deepEqual([obj.position.x, +obj.position.y.toFixed(3)], [-10, 0.96]);
});

test('#11169: a thing that stood by its whole pose, whichever way it faced, sets off facing that way', async () => {
  for (const [stood, first] of [[3, 'drop'], [3, 'drive'], [-Math.PI / 2, 'drop'], [-Math.PI / 2, 'drive'], [-2.8, 'drop']] as const) for (const name of ['cart', 'boat']) {
    const { layer, obj, frame } = await layerWithBalloon(name), inner = layer as unknown as { model: { resolvedDef: () => unknown }; drawn: Map<string, { motion: { yaw: number } }> };
    inner.model.resolvedDef = () => ({ tags: ['transport'], components: {}, make: { kind: 'kit' } }); inner.drawn.get('e1')!.motion.yaw = stood; isDriven('e1');
    for (let f = 0; f < 3; f++) { layer.nativeTransportPoses({ e1: { p: [-20, 0, -9], q: [Math.cos(stood / 2), 0, Math.sin(stood / 2), 0] } }); frame(); }
    for (let f = 0; f < 4; f++) {
      if (first === 'drop') layer.nativeTransportPoses({});
      layer.poseOverride('e1', [-20, 0, -9 + f * 0.02], -stood); layer.nativeTransportPoses({}); frame();
      const ahead = new THREE.Vector3(0, 0, 1).applyQuaternion(obj.quaternion);
      assert.ok(ahead.distanceTo(new THREE.Vector3(Math.sin(stood), 0, Math.cos(stood))) < 1e-3, `${name}, ${stood}, ${first} first, picture ${f}: it faces ${ahead.toArray().map((v) => v.toFixed(2))}`);
    }
  }
});

test('#11169: a boat that comes to be, looking back, lies turned as it was put down, and does not come round to it', async () => {
  const { layer, obj, frame } = await layerWithBalloon('boat'), inner = layer as unknown as { model: { resolvedDef: () => unknown }; drawn: Map<string, { motion: { yaw: number } }> };
  inner.model.resolvedDef = () => ({ tags: ['transport'], components: {}, make: { kind: 'kit' } }); inner.drawn.get('e1')!.motion.yaw = -1.5; isDriven('e1');
  obj.visible = false; obj.rotation.y = 0; layer.poseOverride('e1', [-20, 0, -9], 1.5); obj.visible = true; frame();
  assert.equal(+obj.rotation.y.toFixed(3), -1.5);
});

test('#4932: the wheels of a thing the take drives turn by the way it goes, and stand still with it', async () => {
  const { layer, obj, frame } = await layerWithBalloon('bicycle');
  (layer as unknown as { model: { resolvedDef: () => unknown } }).model.resolvedDef = () => ({ tags: ['transport'], components: {}, make: { kind: 'kit' } });
  const wheel = new THREE.Group(); wheel.position.y = 0.33; Object.assign(wheel.userData, { role: 'wheel', pivoted: true });
  wheel.add(new THREE.Mesh(new THREE.TorusGeometry(0.31, 0.02, 4, 12).rotateY(Math.PI / 2))); obj.add(wheel);
  isDriven('e1');
  const to = (x: number) => { layer.poseOverride('e1', [x, 0, -9], -Math.PI / 2); frame(); return +wheel.rotation.x.toFixed(3); };   // it faces +x
  to(-20);
  assert.equal(to(-19.9), +(0.1 / 0.33).toFixed(3)); assert.equal(to(-19.8), +(0.2 / 0.33).toFixed(3));
  for (let f = 0; f < 30; f++) assert.equal(to(-19.8), +(0.2 / 0.33).toFixed(3), 'it stands: no clock turns them');
  assert.equal(to(-20), 0, 'pushed back');
});

test('#10758: a boat that is rowed is drawn on its water, as deep as its bed may lie', async () => {
  const { layer, obj, frame } = await layerWithBalloon('boat'), inner = layer as unknown as { model: { resolvedDef: () => unknown }; drawn: Map<string, { to: { p: THREE.Vector3 } }>; groundAt: () => number };
  inner.model.resolvedDef = () => ({ tags: ['transport'], components: {}, make: { kind: 'kit' } });
  inner.drawn.get('e1')!.to.p.set(16, -.55, 166); inner.groundAt = () => -4;
  isDriven('e1');
  for (let f = 0; f < 3; f++) { layer.poseOverride('e1', [16, -.55, 170], 0); frame(); }
  assert.deepEqual(obj.position.toArray().map((v) => +v.toFixed(3)), [16, -.55, 170]);
});

test('#10758: a boat that had drifted on the page glides onto the world\'s course as it casts off, with no jump', async () => {
  const { layer, obj, frame } = await layerWithBalloon('boat'), inner = layer as unknown as { model: { resolvedDef: () => unknown }; drawn: Map<string, { settled: boolean }> };
  inner.model.resolvedDef = () => ({ tags: ['transport'], components: {}, make: { kind: 'kit' } });
  isDriven('e1');
  obj.position.set(-21.7, 0, -8.2); obj.rotation.y = 0.3; // where the page alone had let it drift: 1.9 m from its place
  let last = obj.position.clone(), most = 0, x = -20;
  for (let f = 0; f < 200; f++) { x += 0.024; layer.poseOverride('e1', [x, 0, -9], 0); frame(); most = Math.max(most, obj.position.distanceTo(last)); last = obj.position.clone(); }
  assert.ok(most < 0.06, `at most ${most.toFixed(3)} m from one picture to the next`);
  assert.deepEqual([+obj.position.x.toFixed(3), obj.position.z, +obj.rotation.y.toFixed(3)], [+x.toFixed(3), -9, 0], 'then it is where the world has it');
  const wide = await layerWithBalloon('boat'); isDriven('e1'); wide.obj.position.set(-26, 0, -9); last = wide.obj.position.clone(); most = 0; x = -20;
  for (let f = 0; f < 450; f++) { x += 0.024; wide.layer.poseOverride('e1', [x, 0, -9], 0); wide.frame(); most = Math.max(most, wide.obj.position.distanceTo(last)); last = wide.obj.position.clone(); }
  assert.ok(most < 0.06, `from the widest drift too: ${most.toFixed(3)} m`); assert.equal(+wide.obj.position.x.toFixed(3), +x.toFixed(3));
  const far = await layerWithBalloon('boat'); isDriven('e1'); far.obj.position.set(-21.7, 0, -8.2);
  far.layer.poseOverride('e1', [10, 0, -9], 0); far.frame(); assert.equal(far.obj.position.x, 10, 'a page that opens in the middle of its way draws it there at once');
});

test('#10758: a boat that had drifted past half a turn comes back the short way round', async () => {
  const { layer, obj, frame } = await layerWithBalloon('boat'), inner = layer as unknown as { model: { resolvedDef: () => unknown }; drawn: Map<string, { motion: { yaw: number } }> };
  inner.model.resolvedDef = () => ({ tags: ['transport'], components: {}, make: { kind: 'kit' } });
  isDriven('e1'); inner.drawn.get('e1')!.motion.yaw = 3.1;
  obj.position.set(-20, 0, -9); obj.rotation.y = -3.1; // 0.08 rad past it, over the seam
  const off = () => Math.abs(Math.atan2(Math.sin(obj.rotation.y - 3.1), Math.cos(obj.rotation.y - 3.1))); let most = 0;
  for (let f = 0; f < 200; f++) { layer.poseOverride('e1', [-20 + f * 0.024, 0, -9], -3.1); frame(); most = Math.max(most, off()); }
  assert.ok(most < 0.09, `never further than it had drifted: ${most.toFixed(2)} rad`); assert.ok(off() < 0.001, 'then as the world has it');
});

test('#10758: a jump in time to a boat\'s casting off draws it there at once, however far off it lay before', async () => {
  const rowed = async () => { const l = await layerWithBalloon('boat'), inner = l.layer as unknown as { model: { resolvedDef: () => unknown }; drawn: Map<string, { to: { p: THREE.Vector3 } }> };
    inner.model.resolvedDef = () => ({ tags: ['transport'], components: {}, make: { kind: 'kit' } }); isDriven('e1'); return { ...l, berth: inner.drawn.get('e1')!.to.p }; };
  // looking back: it was under way by the far shore, and the next moment shown is the start of a crossing
  const back = await rowed();
  for (let f = 0; f < 3; f++) { back.layer.poseOverride('e1', [20, 0, -9], 0); back.frame(); }
  back.layer.poseOverride('e1', null); back.layer.poseOverride('e1', [-19.9, 0, -9], 0); back.frame();
  assert.deepEqual([+back.obj.position.x.toFixed(3), back.obj.position.z], [-19.9, -9], 'the skip while looking back');
  // back to now: it lay at the far shore then, and casts off from this one now
  const now = await rowed(); now.berth.set(20, 0, -9); now.obj.position.set(20.5, 0, -8.6);
  now.berth.set(-20, 0, -9); now.layer.poseOverride('e1', [-19.9, 0, -9], 0); now.frame();
  assert.deepEqual([+now.obj.position.x.toFixed(3), now.obj.position.z], [-19.9, -9], 'the return to now');
});

test('#10758: a boat that swings on the page as it drifts does not swing twice as it casts off', async (t) => {
  Object.defineProperty(performance, 'timeOrigin', { value: 0, configurable: true }); t.after(() => { delete (performance as { timeOrigin?: number }).timeOrigin; }); // its swing goes by the clock
  const { layer, obj, frame } = await layerWithBalloon('boat'), def = { tags: ['transport', 'boat'], anchor: 'float', components: {}, make: { kind: 'kit' } };
  const inner = layer as unknown as { model: { resolvedDef: () => unknown }; drawn: Map<string, { motion: { def: unknown } }> };
  inner.model.resolvedDef = () => def; inner.drawn.get('e1')!.motion.def = def; isDriven('e1');
  frame(); assert.ok(Math.abs(obj.rotation.y) < 0.051, `it lies as the world has it, but for its swell (#11067): ${obj.rotation.y}`);
  obj.rotation.y = 0.4;   // however far it is drawn turned as it casts off, it comes round without a jump
  let last = obj.rotation.y, most = 0, z = -9;
  for (let f = 0; f < 200; f++) { z += Math.min(0.024, f * 0.001); layer.poseOverride('e1', [-20, 0, z], 0); frame(); most = Math.max(most, Math.abs(obj.rotation.y - last)); last = obj.rotation.y; }
  assert.ok(most < 0.01, `turned at most ${most.toFixed(3)} rad from one picture to the next`); assert.ok(Math.abs(last) < 0.051, 'then as the world has it, but for its swell');
});
