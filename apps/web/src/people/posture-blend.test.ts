// #11334: from lying on the ground to its feet, on the actual rig: the body goes over in one piece. It does not swing up into the air on the way, its feet stay on
// its legs, and no part of a leg jumps. (One pose lies by tipping the whole figure, the other by turning its bones.)
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { templateFromGltf } from './people.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { ACT_BLEND, LIE_DOWN } from './posture-transition.ts';

const root = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
const loader = new GLTFLoader();
loader.register(() => ({ name: 'posture-test-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
const read = async (name: string) => { const b = await readFile(`${root}/${name}`); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
const mesh = await read('animated-casual.mesh.glb');
mesh.animations = (await read('clips-ual.glb')).animations;

const HIPS = ['UpperLegL', 'UpperLegR'], LEGS = [...HIPS, 'LowerLegL', 'LowerLegR', 'FootL', 'FootR'];
for (const was of ['situps', 'stargaze', 'lie', 'nap']) for (const next of ['idle', 'walk']) for (const yaw of [0, 2.1]) test(`${was}, then ${next}, turned ${yaw}: it gets up from the ground, not from the air`, () => {
  setHumanGround(() => 0);
  const views = new HumanViews(); views.setTemplates([templateFromGltf('casual', mesh)]);
  const sample = (o: Partial<SampledHuman>): SampledHuman => ({ id: 'Wren', p: [3, 0, -2], yaw, walk: 0, walkDist: 0, activity: 'idle', activityAge: 60, ...o });
  const lies = sample({ activity: was, activityAge: 30 });
  const at = () => { const body = views.bodyObject('Wren')!, m = new Map<string, THREE.Object3D>(); body.updateMatrixWorld(true); body.traverse((o) => { if ((o as THREE.Bone).isBone) m.set(o.name, o); }); return m; };
  const place = (m: Map<string, THREE.Object3D>, name: string) => m.get(name)!.getWorldPosition(new THREE.Vector3());
  // the end of each shin, in its own frame, as it stands
  views.setFrame([sample({})], 90); views.render(1);
  const stands = at(), ends = ['L', 'R'].map((s) => stands.get('LowerLeg' + s)!.worldToLocal(place(stands, 'Foot' + s)));
  views.setFrame([lies], 99.999); views.render(1);
  const start = Math.max(...HIPS.map((n) => place(at(), n).y));
  let last: Map<string, THREE.Vector3> | null = null, hips = 0, loose = 0, step = 0;
  for (let k = 0; k <= 90; k++) {
    const t = k / 60, d = next === 'walk' ? Math.max(0, t - .1) * 1.3 : 0;
    views.setFrame([sample({ activity: next, activityAge: t, prevActivity: was, prevActivityDuration: 30, clipOrigin: { age: t, sample: lies }, postureChange: { from: was, to: next, age: t, fromAge: 30 },
      p: [3 + d * Math.cos(yaw), 0, -2 + d * Math.sin(yaw)], ...(next === 'walk' ? { walk: Math.min(1, t / .2), walkDist: d } : {}) })], 100 + t);
    views.render(1);
    const m = at(), now = new Map(LEGS.map((n) => [n, place(m, n)]));
    // while it goes over from the one way of lying into the other: twice ACT_BLEND, a little more
    if (t < ACT_BLEND * 2 - .05) hips = Math.max(hips, ...HIPS.map((n) => now.get(n)!.y));
    ['L', 'R'].forEach((s, i) => { loose = Math.max(loose, now.get('Foot' + s)!.distanceTo(m.get('LowerLeg' + s)!.localToWorld(ends[i].clone()))); });
    if (last) for (const n of LEGS) step = Math.max(step, now.get(n)!.distanceTo(last.get(n)!));
    last = now;
  }
  assert.ok(hips < start + .06, `its hips rise to ${(hips * 100).toFixed(1)} cm while it still lies; they were at ${(start * 100).toFixed(1)}`);
  assert.ok(loose < .07, `a foot is ${(loose * 100).toFixed(1)} cm off the end of its shin`);
  assert.ok(step < .09, `a part of a leg moves ${(step * 100).toFixed(1)} cm in one picture`);
  views.clear();
});

// One lying by a clip has no second frame of its own beside it: with both, the body tipped over twice and stood up again as soon as it had lain down.
for (const next of ['lie', 'nap', 'stargaze']) for (const bench of [0, .1]) test(`${next}, ${bench ? 'on a mat' : 'on the ground'}: once down it stays down`, () => {
  setHumanGround(() => 0);
  const views = new HumanViews(); views.setTemplates([templateFromGltf('casual', mesh)]);
  const sample = (o: Partial<SampledHuman>): SampledHuman => ({ id: 'Wren', p: [3, 0, -2], yaw: 0, walk: 0, walkDist: 0, activity: 'idle', activityAge: 60, ...(bench ? { seatHeight: bench } : {}), ...o });
  views.setFrame([sample({})], 99.999); views.render(1);
  let up = 0;
  for (let k = 0; k <= (LIE_DOWN + 1.6) * 60; k++) {
    const t = k / 60;
    views.setFrame([sample({ activity: next, activityAge: t, prevActivity: 'idle', prevActivityDuration: 30, postureChange: { from: 'idle', to: next, age: t, fromAge: 30 } })], 100 + t);
    views.render(1); views.bodyObject('Wren')!.updateMatrixWorld(true);
    if (t > LIE_DOWN - .1) views.bodyObject('Wren')!.traverse((o) => { if (HIPS.includes(o.name)) up = Math.max(up, o.getWorldPosition(new THREE.Vector3()).y); });
  }
  assert.ok(up < bench + .3, `its hips come up again to ${(up * 100).toFixed(1)} cm`);
  views.clear();
});
