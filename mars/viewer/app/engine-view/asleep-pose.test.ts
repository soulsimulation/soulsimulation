// #11075: a Soul asleep on the ground, on the actual rig: it sits down, sleeps and gets up on the ground, within the room it is given, without a jump.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { templateFromGltf } from './people.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { HumanoidKit } from '../../../../apps/web/src/humanoid/compose.ts';
import { BODIES } from '../../../../apps/web/src/humanoid/look.ts';
import { bodyShape, SITS_DOWN } from '../../../../apps/web/src/v2-engine/asleep-ground.ts';
import { roomOf } from '../../../../apps/web/src/v2-engine/sleeper-room.ts';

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

// #11333
test('walking off or talking as it wakes, sitting down and getting up, its feet stay on its legs: no further off than the clips have them', () => {
  setHumanGround(() => 0);
  const views = people(), end = new Map<string, THREE.Vector3>(), apart = { off: 0, talks: 0, curls: 0, wakes: 0 };
  const feet = (each: (side: string, shin: THREE.Object3D, foot: THREE.Vector3) => void) => { const body = views.bodyObject('Wren')!, bone = new Map<string, THREE.Object3D>(); body.updateMatrixWorld(true); body.traverse((o) => { if ((o as THREE.Bone).isBone) bone.set(o.name, o); }); for (const s of ['L', 'R']) each(s, bone.get(`LowerLeg${s}`)!, bone.get(`Foot${s}`)!.getWorldPosition(new THREE.Vector3())); };
  views.setFrame([sample('Wren', 'idle', 60, 'idle')], 50); views.render(1); feet((s, shin, foot) => end.set(s, shin.worldToLocal(foot)));
  for (const [how, was, act, from, to] of [['off', 'sleep', 'walk', 0, .8], ['talks', 'sleep', 'talk', 0, .6], ['curls', 'idle', 'sleep', 1.3, 3], ['wakes', 'sleep', 'get-up', 0, .5]] as const) for (let k = Math.round(from * 60); k < to * 60; k++) {
    const t = k / 60, gone = act === 'walk' ? 1.3 * Math.max(0, t - .1) : 0;
    views.setFrame([{ ...sample('Wren', act, t, was), prevActivityDuration: 60, p: [gone, 0, 0], ...(act === 'walk' ? { walk: Math.min(1, t / .2), walkDist: gone } : {}) }], 100 + t); views.render(1);
    feet((s, shin, foot) => { apart[how] = Math.max(apart[how], foot.distanceTo(shin.localToWorld(end.get(s)!.clone()))); });
  }
  views.clear();
  for (const [how, far] of Object.entries(apart)) assert.ok(far < .07, `${how}: a foot is ${(far * 100).toFixed(1)} cm from its shin`);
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
    assert.ok(span((q) => q.x) > .09 && span((q) => q.z) > .15, `slope ${slope}, ${id} sits on ${(span((q) => q.x) * 100).toFixed(0)} x ${(span((q) => q.z) * 100).toFixed(0)} cm`); assert.ok(low.get('seat')! > -.03, `${low.get('seat')}`);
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

const media = fileURLToPath(new URL('../../public/modular/', import.meta.url)), kit = new HumanoidKit(new GLTFLoader(), 'humanoid/', async (url) => { const b = await readFile(url.startsWith('humanoid/') ? media + url : `${root}/${url.split('/').pop()}`); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
// #11343: the room was one size for everybody, and a woman's shoes and a pack stood in the wall
test('whatever its build and whatever it carries, it stays in the room that is kept for it', async () => {
  setHumanGround(() => 0);
  const broad = { height: 2, build: 1.1, weight: 1.5, hips: 1.15, chest: 1.15 }, pack = { bag: 'backpack' };
  const builds = { average: {}, 'with a pack': pack, tallest: { height: 2 }, 'smallest, with a pack': { height: 1.5, ...pack }, 'broadest, with a pack': { ...broad, ...pack }, 'with a satchel': { bag: 'satchel' },
    woman: { frame: 'fem' }, 'woman by name': { preset: 'woman' }, 'smallest woman': { frame: 'fem', height: 1.5 }, 'tall woman': { frame: 'fem', height: 2 }, 'tall woman with a pack': { frame: 'fem', height: 2, ...pack }, 'tall woman with a satchel': { frame: 'fem', height: 2, bag: 'satchel' }, 'heavy, with a satchel': { ...BODIES.heavy, height: 2, bag: 'satchel' }, 'curvy, with a satchel': { ...BODIES.curvy, height: 2, bag: 'satchel' }, 'heavy woman with a satchel': { frame: 'fem', ...BODIES.heavy, height: 2, bag: 'satchel' }, 'broad woman with a pack': { frame: 'fem', ...broad, ...pack } };
  for (const [name, look] of Object.entries(builds)) {
    const own = roomOf({ family: 'humanoid', params: look }, 'x'), v = new HumanViews(); v.setTemplates([await kit.template(look as never)]);
    for (const [when, activity, was, ages] of [['asleep', 'sleep', 'idle', [20, 22]], ['down', 'sleep', 'idle', [.5, .8, 1.1, 1.4, 1.7, 2]], ['down', 'get-up', 'sleep', [.2, .5, .8, 1.1]]] as const) for (const age of ages) {
      v.setFrame([sample('Mina', activity, age, was)], 100 + age); v.render(1); let out = 0; const { at: [a, b], r } = bodyShape([0, 0], 0, own[when]);
      skin(v, 'Mina', (p) => { if (p.y < .7) out = Math.max(out, Math.hypot(p.x - Math.max(a[0], Math.min(b[0], p.x)), p.z)); });
      if (process.env.WIDE) console.log(name, activity, age, out.toFixed(3), r);
      assert.ok(out <= r! + (when === 'down' ? .015 : 0), `${name}, ${activity} ${age} s: ${((out - r!) * 100).toFixed(1)} cm out of its room`);
    }
    v.clear();
  }
});

// its knees stood behind its shoulders and higher than they, beside its back: from the side they grew out of it
test('asleep, whatever its build, its knees are up before its chest: before its shoulders, under them, no wider, and no thigh in its trunk', async () => {
  setHumanGround(() => 0);
  const builds = { average: {}, tallest: { height: 2 }, smallest: { height: 1.5, build: .88 }, broadest: { height: 1.95, build: 1.1, weight: 1.5, hips: 1.15, chest: 1.15, shoulders: 1.06 }, thinnest: { build: .94, weight: .86 }, woman: { frame: 'fem' }, 'broad woman': { frame: 'fem', hips: 1.18, weight: 1.1, chest: 1.12 }, 'in a long skirt': { frame: 'fem', skirt: 'maxi' } };
  for (const [name, look] of Object.entries(builds)) for (const id of ['Wren', 'Juno']) {
    const v = new HumanViews(); v.setTemplates([await kit.template(look as never)]); v.setFrame([sample(id, 'sleep', 20, 'idle')], 100); v.render(1);
    const b = bones(v, id), at = (n: string) => b.get(n)!, mid = (n: string) => at(`${n}L`).clone().add(at(`${n}R`)).multiplyScalar(.5), hips = mid('UpperLeg'), up = mid('UpperArm').sub(hips), high = up.length(), across = new THREE.Vector3(0, 0, 1), fore = across.clone().cross(up.normalize()).negate();
    // its trunk, in slices 3 cm high from its hips to its shoulders: from where to where it reaches forward, and how far sideways; and what is lowest
    const cut = new Map<number, [number, number, number]>(), low = new Map<string, number>(), p = new THREE.Vector3(), slice = (q: THREE.Vector3) => { const d = q.clone().sub(hips); return [Math.floor(d.dot(up) / .03), d.dot(fore), d.dot(across)]; };
    v.bodyObject(id)!.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || m.userData.bodyDraw || !m.visible) return; const si = m.geometry.attributes.skinIndex, sw = m.geometry.attributes.skinWeight;
      for (let i = 0; i < si.count; i++) { let k = 0; for (let j = 1; j < 4; j++) if (sw.getComponent(i, j) > sw.getComponent(i, k)) k = j; const n = m.skeleton.bones[si.getComponent(i, k)].name; m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld);
        const part = /^(Body|Hips|UpperLeg)/.test(n) ? 'seat' : /^(Foot|LowerLeg)/.test(n) ? `sole${n.at(-1)}` : ''; if (part) low.set(part, Math.min(low.get(part) ?? 9, p.y));
        if (/^(Hips|Abdomen|Torso|Chest)/.test(n)) { const [c, f, w] = slice(p), x = cut.get(c) ?? [9, -9, 0]; cut.set(c, [Math.min(x[0], f), Math.max(x[1], f), Math.max(x[2], Math.abs(w))]); } } });
    v.clear();
    const cm = (x: number) => `${(x * 100).toFixed(1)} cm`, say = (what: string) => `${name}, ${id}: ${what}`, wide = (n: string) => Math.abs(at(`${n}L`).z - at(`${n}R`).z);
    if (process.env.WIDE) console.log(say(['L', 'R'].map((s) => `before ${cm(at(`LowerLeg${s}`).x - at(`UpperArm${s}`).x)}, under ${cm(at(`UpperArm${s}`).y - at(`LowerLeg${s}`).y)}, in the trunk from ${[...Array(21).keys()].filter((k) => { const [c, f, w] = slice(at(`UpperLeg${s}`).clone().lerp(at(`LowerLeg${s}`), k / 20)), x = cut.get(c); return x && f > x[0] && f < x[1] && Math.abs(w) < x[2]; }).join(' ')}`).join('; ')), `wide ${cm(wide('LowerLeg'))} of ${cm(wide('UpperArm'))}`, [...low].map(([n, y]) => `${n} ${cm(y)}`).join(', '));
    for (const s of ['L', 'R']) {
      const knee = at(`LowerLeg${s}`), shoulder = at(`UpperArm${s}`), hip = at(`UpperLeg${s}`);
      assert.ok(knee.x > shoulder.x + .04, say(`a knee is ${cm(knee.x - shoulder.x)} before its shoulder`)); assert.ok(knee.y < shoulder.y - .02, say(`a knee is ${cm(shoulder.y - knee.y)} under its shoulder`));
      // (a broad belly lies on its thighs, as it does when it sits there awake)
      for (let k = name.startsWith('broad') ? 18 : 10; k <= 20; k++) { const [c, f, w] = slice(hip.clone().lerp(knee, k / 20)), x = cut.get(c); assert.ok(!x || c * .03 > high || f < x[0] || f > x[1] || Math.abs(w) > x[2], say(`its thigh runs through its trunk, ${k * 5} % of the way to the knee`)); }
      assert.ok(low.get(`sole${s}`)! > -.005 && low.get(`sole${s}`)! < .02, say(`a sole at ${cm(low.get(`sole${s}`)!)}`));
    }
    assert.ok(wide('LowerLeg') < wide('UpperArm') + .1, say(`its knees ${cm(wide('LowerLeg'))} apart`)); assert.ok(low.get('seat')! > -.045 && low.get('seat')! < .01, say(`its seat at ${cm(low.get('seat')!)}`));
  }
});

// a pack set down beside who lies stood there with its straps stiff in the air, 20 cm before it, like the legs of a stool
test('the straps of a pack stand round the shoulders while it is worn, and lie against its front while it is off', async () => {
  setHumanGround(() => 0);
  for (const frame of ['masc', 'fem']) {
    const v = new HumanViews(); v.setTemplates([await kit.template({ bag: 'backpack', frame } as never)]);
    const out = () => { // how far the straps reach before the front of the pack, m, and whether the pack itself is as it was
      const by: Record<string, THREE.Vector3[]> = {}, body = v.bodyObject('Mina')!; let m: THREE.SkinnedMesh | undefined; body.updateMatrixWorld(true);
      body.traverse((o) => { const x = o as THREE.SkinnedMesh; if (x.isSkinnedMesh && !x.userData.bodyDraw) m = x; });
      const { bones: all } = m!.skeleton, pack = all.find((b) => b.name === 'Pack')!, at = m!.geometry.attributes.skinIndex, inv = new THREE.Matrix4().copy(pack.matrixWorld).multiply(new THREE.Matrix4().fromArray(pack.userData.rest.bind).invert()).invert();
      for (let i = 0; i < at.count; i++) { const n = all[at.getX(i)].name; if (n.startsWith('Pack')) (by[n] ??= []).push(m!.getVertexPosition(i, new THREE.Vector3()).applyMatrix4(m!.matrixWorld).applyMatrix4(inv)); }
      const box = (n: string) => new THREE.Box3().setFromPoints(by[n]); return { reach: box('PackStraps').max.z - pack.userData.rest.front, low: box('PackStraps').min.y, bottom: box('Pack').min.y };
    };
    v.setFrame([sample('Mina', 'idle', 20, 'idle')], 100); v.render(1); const worn = out();
    v.setFrame([sample('Mina', 'stargaze', 20, 'idle')], 200); v.render(1); const off = out();
    if (process.env.WIDE) console.log(frame, worn, off);
    assert.ok(worn.reach > .15, `${frame}, worn: ${(worn.reach * 100).toFixed(1)} cm before it`);
    assert.ok(off.reach > .01 && off.reach < .04, `${frame}, off: ${(off.reach * 100).toFixed(1)} cm before it`);
    assert.ok(off.low > off.bottom, 'above the ground it stands on'); v.clear();
  }
});
