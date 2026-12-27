// #11075: a Soul asleep on the ground, on the actual rig: it sits down, sleeps and gets up on the ground, within the room it is given, without a jump.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { templateFromGltf } from './people.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { bodyShape, SITS_DOWN } from '../../../../apps/web/src/v2-engine/asleep-ground.ts';

const root = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
const loader = new GLTFLoader();
loader.register(() => ({ name: 'asleep-test-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
const read = async (name: string) => { const b = await readFile(`${root}/${name}`); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
const mesh = await read('animated-casual.mesh.glb');
mesh.animations = (await read('clips-ual.glb')).animations;
const people = () => { const v = new HumanViews(); v.setTemplates([templateFromGltf('casual', mesh)]); return v; };
const sample = (id: string, activity: string, age: number, from: string): SampledHuman => ({ id, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity, activityAge: age, ...(age < 6 ? { prevActivity: from, prevActivityDuration: from === 'idle' ? 60 : 30 } : {}) });
const bones = (views: HumanViews, id: string) => {
  const out = new Map<string, THREE.Vector3>(), body = views.bodyObject(id)!;
  body.updateMatrixWorld(true);
  body.traverse((o) => { if ((o as THREE.Bone).isBone && !/\d|^PT/.test(o.name)) out.set(o.name, o.getWorldPosition(new THREE.Vector3())); });
  return out;
};
/** Every point of the drawn skin. */
const skin = (views: HumanViews, id: string, each: (p: THREE.Vector3) => void) => {
  const p = new THREE.Vector3(); views.bodyObject(id)!.updateMatrixWorld(true);
  views.bodyObject(id)!.traverse((o) => { const m = o as THREE.SkinnedMesh; if (m.isSkinnedMesh && !m.userData.bodyDraw) for (let i = 0; i < m.geometry.attributes.position.count; i++) each(m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld)); });
};

test('it is on the ground, level or sloping, as it sits down, sleeps and gets up, and stays in the room it is given', () => {
  const rooms = { down: bodyShape([0, 0], 0, SITS_DOWN), asleep: bodyShape([0, 0], 0) }, wide = { down: 0, asleep: 0 };
  for (const slope of [0, .2]) {
    const ground = (x: number) => x * slope, views = people(); setHumanGround(ground);
    for (const [activity, from, to, was] of [['sleep', .35, 2.9, 'idle'], ['sleep', 20, 24, 'idle'], ['get-up', 0, 1.3, 'sleep']] as const) for (let age = from; age < to; age += .1) {
      views.setFrame([sample('Mina', activity, age, was)], 100 + age); views.render(1);
      let low = Infinity, out = 0; const when = activity === 'sleep' && age > 2.25 ? 'asleep' : 'down', [a, b] = rooms[when].at;
      skin(views, 'Mina', (p) => { low = Math.min(low, p.y - ground(p.x)); if (p.y - ground(p.x) < .7) out = Math.max(out, Math.hypot(p.x - Math.max(a[0], Math.min(b[0], p.x)), p.z)); });
      assert.ok(low > -.03 && low < .014, `slope ${slope}, ${activity} ${age.toFixed(1)} s: ${(low * 1000).toFixed(1)} mm`);
      wide[when] = Math.max(wide[when], out); if (process.env.WIDE) console.log(slope, activity, age.toFixed(1), out.toFixed(2));
    }
    views.clear();
  }
  for (const when of ['down', 'asleep'] as const) assert.ok(wide[when] <= rooms[when].r!, `${when} it reaches ${wide[when].toFixed(2)} m`);
});

test('sitting down, waking and walking off at once are drawn without a jump, also when it wakes before it sat', () => {
  setHumanGround(() => 0);
  const views = people(); let last = new Map<string, THREE.Vector3>();
  const run = (id: string, activity: string, was: string, from: number, seconds: number, slept = 60) => {
    for (let k = Math.round(from * 60); k < (from + seconds) * 60; k++) {
      views.setFrame([{ ...sample(id, activity, k / 60, was), prevActivityDuration: slept }], 200 + k / 60); views.render(1);
      const now = bones(views, id);
      for (const [n, p] of now) if (last.has(n)) assert.ok(p.distanceTo(last.get(n)!) < .1, `${id}: ${was} to ${activity}, ${(k / 60).toFixed(2)} s: ${n} ${(p.distanceTo(last.get(n)!) * 100).toFixed(1)} cm`);
      last = now;
    }
  };
  run('long', 'sleep', 'idle', 0, 3.4); run('long', 'get-up', 'sleep', 0, 1.7, 3.4); run('long', 'idle', 'get-up', 0, .5, 1.7); last = new Map();
  run('off', 'sleep', 'idle', 3.3, .1); run('off', 'walk', 'sleep', 0, .8, 3.4); last = new Map();
  run('new', 'walk', 'sleep', 0, .3, 60); last = new Map(); // first drawn in the picture in which it wakes
  run('short', 'sleep', 'idle', 0, .8); run('short', 'idle', 'sleep', 0, .6, .8); last = new Map();
  run('nearly', 'sleep', 'idle', 0, 1.3); run('nearly', 'get-up', 'sleep', 0, 1.7, 1.3);
  views.clear();
});

test('asleep its seat lies on the ground, broad, and both soles stand on it, level or sloping: no part of the three hovers', () => {
  for (const slope of [0, .2]) for (const id of ['Wren', 'Juno', 'Otis']) {
    setHumanGround((x) => x * slope);
    const v = people(), on = new Map<string, THREE.Vector3[]>(), low = new Map<string, number>(), p = new THREE.Vector3(); v.setFrame([sample(id, 'sleep', 20, 'idle')], 100); v.render(1); v.bodyObject(id)!.updateMatrixWorld(true);
    v.bodyObject(id)!.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || m.userData.bodyDraw) return; const si = m.geometry.attributes.skinIndex, sw = m.geometry.attributes.skinWeight;
      for (let i = 0; i < si.count; i++) { let k = 0; for (let j = 1; j < 4; j++) if (sw.getComponent(i, j) > sw.getComponent(i, k)) k = j; const n = m.skeleton.bones[si.getComponent(i, k)].name.replace(/^(Body|Hips|UpperLeg[LR])$/, 'seat').replace(/^(LowerLeg|Foot)/, 'sole');
        m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld); const y = p.y - p.x * slope; low.set(n, Math.min(low.get(n) ?? 9, y)); if (y < .02) on.set(n, [...on.get(n) ?? [], p.clone()]); } });
    v.clear();
    const span = (of: (p: THREE.Vector3) => number) => { const x = (on.get('seat') ?? []).map(of); return Math.max(...x) - Math.min(...x); };
    assert.ok(span((q) => q.x) > .1 && span((q) => q.z) > .15, `slope ${slope}, ${id} sits on ${(span((q) => q.x) * 100).toFixed(0)} x ${(span((q) => q.z) * 100).toFixed(0)} cm`); assert.ok(low.get('seat')! > -.03, `${low.get('seat')}`);
    for (const n of ['soleL', 'soleR']) assert.ok(low.get(n)! > 0 && low.get(n)! < .016, `slope ${slope}, ${id}: ${n} ${(low.get(n)! * 1000).toFixed(0)} mm`);
  }
});

test('asleep: on the ground, the feet flat before it, the head down over the knees', () => {
  setHumanGround(() => 0);
  for (const id of ['Wren', 'Juno', 'Otis']) {
    const v = people(); v.setFrame([sample(id, 'sleep', 20, 'idle')], 100); v.render(1); const b = bones(v, id), at = (n: string) => b.get(n)!; v.clear();
    const hips = at('UpperLegL').clone().add(at('UpperLegR')).multiplyScalar(.5), knees = at('LowerLegL').clone().add(at('LowerLegR')).multiplyScalar(.5);
    assert.ok(hips.y < .25, `${id} sits: ${hips.y.toFixed(2)}`); assert.ok(knees.y > hips.y + .2, 'its knees up');
    assert.ok(at('Head').y < .7 && Math.hypot(at('Head').x - knees.x, at('Head').z - knees.z) < .25, `its head over them: ${at('Head').toArray().map((x) => x.toFixed(2))}, ${knees.toArray().map((x) => x.toFixed(2))}`);
    for (const s of ['L', 'R']) assert.ok(at(`Foot${s}`).x > hips.x + .25 && at(`Foot${s}`).y < .2, 'a foot before it on the ground');
  }
});
