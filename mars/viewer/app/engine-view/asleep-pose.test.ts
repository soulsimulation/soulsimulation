// #11075: a Soul asleep on the ground, on the actual rig: it rests on the ground, and goes into its pose and out of it without a jump.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { templateFromGltf } from './people.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';

const root = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
const loader = new GLTFLoader();
loader.register(() => ({ name: 'asleep-test-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
const read = async (name: string) => { const b = await readFile(`${root}/${name}`); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
const mesh = await read('animated-casual.mesh.glb');
mesh.animations = (await read('clips-ual.glb')).animations;
const people = () => { const v = new HumanViews(); v.setTemplates([templateFromGltf('casual', mesh)]); return v; };
const sample = (id: string, activity: string, age: number, from: string): SampledHuman => ({ id, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity, activityAge: age, ...(age < 6 ? { postureChange: { from, to: activity, age } } : {}) });
const bones = (views: HumanViews, id: string) => {
  const out = new Map<string, THREE.Vector3>(), body = views.bodyObject(id)!;
  body.updateMatrixWorld(true);
  body.traverse((o) => { if ((o as THREE.Bone).isBone && !/\d/.test(o.name)) out.set(o.name, o.getWorldPosition(new THREE.Vector3())); });
  return out;
};
/** The lowest point of the drawn skin over the ground, m. */
const over = (views: HumanViews, id: string, ground: (x: number, z: number) => number) => {
  let low = Infinity; const p = new THREE.Vector3();
  views.bodyObject(id)!.updateMatrixWorld(true);
  views.bodyObject(id)!.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || m.userData.bodyDraw) return; for (let i = 0; i < m.geometry.attributes.position.count; i++) { m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld); low = Math.min(low, p.y - ground(p.x, p.z)); } });
  return low;
};

for (const way of ['sleep', 'sleep-sit']) test(`${way}: it rests on the ground, level or sloping, for as long as it sleeps`, () => {
  for (const slope of [0, .2]) {
    const ground = (x: number) => x * slope, views = people(); setHumanGround(ground);
    try {
      for (let k = 0; k < 40; k++) { views.setFrame([sample('Mina', way, 20 + k / 8, 'idle')], 100 + k / 8); views.render(1); const low = over(views, 'Mina', ground); assert.ok(Math.abs(low - .008) < .004, `slope ${slope}, ${k / 8} s: ${(low * 1000).toFixed(1)} mm`); }
    } finally { views.clear(); setHumanGround(null); }
  }
});

test('falling asleep and waking are drawn without a jump, also when it wakes just after it fell asleep', () => {
  setHumanGround(() => 0);
  const last = new Map<string, Map<string, THREE.Vector3>>(), views = people();
  // one stretch of frames; the page's own way down and up moves a wrist 21 cm in a sixtieth of a second: nothing a sleeper adds may go beyond it
  const run = (id: string, from: string, to: string, seconds: number, most: number, slept?: number) => {
    for (let k = 0; k < seconds * 60; k++) {
      const s = sample(id, to, k / 60, from);
      views.setFrame([slept === undefined ? s : { ...s, prevActivity: from, prevActivityDuration: slept, postureChange: { from, to, age: k / 60, fromAge: slept, before: { from: 'idle', to: from, age: slept + k / 60 } } }], 200 + (slept ?? 0) + k / 60); views.render(1);
      const now = bones(views, id), was = last.get(id);
      if (was) for (const [n, p] of now) assert.ok(p.distanceTo(was.get(n)!) < most, `${id}, ${from} to ${to}, ${(k / 60).toFixed(2)} s: ${n} ${(p.distanceTo(was.get(n)!) * 100).toFixed(1)} cm`);
      last.set(id, now);
    }
  };
  for (const [way, most] of [['sleep', .22], ['sleep-sit', .07]] as const) {
    run(`${way}, long`, 'idle', way, 2.1, most); last.clear();
    run(`${way}, long`, way, 'idle', 1.2, most); last.clear();
    run(`${way}, short`, 'idle', way, 1.2, most); run(`${way}, short`, way, 'idle', .8, most, 1.2); last.clear();
  }
  views.clear();
});

test('curled: on one side, the knees drawn up, the hands by the head; which side is the Soul’s own', () => {
  setHumanGround(() => 0);
  const sides = new Set<number>();
  for (const id of ['Wren', 'Juno', 'Otis', 'Mina', 'Theo', 'Lark', 'Iris', 'Bram']) {
    const pose = () => { const v = people(); v.setFrame([sample(id, 'sleep', 20, 'idle')], 100); v.render(1); const b = bones(v, id); v.clear(); return b; };
    const b = pose(), at = (n: string) => b.get(n)!;
    for (const [n, p] of pose()) assert.ok(p.distanceTo(at(n)) < 1e-6, `${id}: the same on every page (${n})`);
    const hips = at('UpperLegL').clone().add(at('UpperLegR')).multiplyScalar(.5), high = at('UpperLegL').y - at('UpperLegR').y;
    assert.ok(Math.abs(high) > .1, `${id} lies on a side: ${high.toFixed(2)}`); sides.add(Math.sign(high));
    for (const s of ['L', 'R']) {
      assert.ok(at(`Wrist${s}`).distanceTo(at('Head')) < .35, `${id}: hand ${s} by the head`);
      assert.ok(at(`LowerLeg${s}`).distanceTo(at('Head')) < hips.distanceTo(at('Head')) + .25, `${id}: knee ${s} drawn up`);
    }
  }
  assert.equal(sides.size, 2, 'some on the left, some on the right');
});
