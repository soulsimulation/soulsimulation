import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE } from './character-wire.ts';
import { clipsAnew } from './clips-anew.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { createRig, templateFromGltf } from './people.ts';

async function template(name: 'casual' | 'woman') {
  const dir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
  const loader = new GLTFLoader(); loader.register(() => ({ name: 'clips-anew-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const load = async (file: string) => { const b = await readFile(dir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name], mesh = await load(wire.mesh), clips = await load(wire.clips); mesh.animations = clips.animations; return templateFromGltf(name, mesh);
}
type Side = ReturnType<typeof side>;
function side(source: Awaited<ReturnType<typeof template>>) {
  const rig = createRig(source), bones: THREE.Object3D[] = []; rig.model.traverse((o) => { if ((o as THREE.Bone).isBone) bones.push(o); });
  return { rig, bones, reference: bones.map((o) => ({ o, p: o.position.clone(), q: o.quaternion.clone(), s: o.scale.clone() })) };
}
/** As humans.ts `pose` began a body's clips before. */
const theLongWay = ({ rig, reference }: Side) => { rig.mixer.stopAllAction(); for (const s of reference) { s.o.position.copy(s.p); s.o.quaternion.copy(s.q); s.o.scale.copy(s.s); } rig.idle.play(); rig.walk.play(); };
const state = ({ bones }: Side) => bones.flatMap((o) => [...o.position.toArray(), ...o.quaternion.toArray(), ...o.scale.toArray(), o.rotation.x, o.rotation.y, o.rotation.z]);

test('#8116: clips begun anew leave every bone as stopping and playing them did, to the bit, whatever ran and was turned before', async () => {
  for (const name of ['casual', 'woman'] as const) {
    const source = await template(name), a = side(source), b = side(source), extras = Object.keys(a.rig.extra) as (keyof typeof a.rig.extra)[];
    let seed = 7, kept = 0; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    assert.ok(extras.length > 0, 'the rig has other clips');
    for (let n = 0; n < 400; n++) {
      const anew = n === 0 || rnd() < 0.8, w = rnd(), wt = rnd() * 0.9, it = rnd() * 2, extra = rnd() < 0.4 ? extras[Math.floor(rnd() * extras.length)] : null, ew = rnd(), turned = Math.floor(rnd() * a.bones.length), by = rnd();
      const running = (b.rig.mixer as unknown as { _nActiveActions: number })._nActiveActions >= 2; if (anew && running) kept++;
      if (anew) { theLongWay(a); clipsAnew(b.rig.mixer, b.rig.idle, b.rig.walk, b.reference); }
      for (const s of [a, b]) {
        if (anew && extra) { const x = s.rig.extra[extra]!; x.play(); x.time = ew * x.getClip().duration; x.setEffectiveWeight(ew * 0.6); }
        s.rig.walk.time = wt; s.rig.idle.time = it; s.rig.walk.setEffectiveWeight(w); s.rig.idle.setEffectiveWeight(n % 3 ? 1 - w : (1 - w) * 0.5); s.rig.mixer.update(0);
      }
      assert.deepEqual(state(b), state(a), `${name}, step ${n}`);
      // what is drawn over the clips turns and moves bones; the next beginning has to take that back
      for (const s of [a, b]) { s.bones[turned].rotateX(by); s.bones[turned].position.x += by / 10; }
    }
    assert.ok(kept > 200, 'the short way was taken');
  }
});

test('#8116: beginning anew neither lets go of a bone nor takes one up while the two clips run', async () => {
  const b = side(await template('casual')); clipsAnew(b.rig.mixer, b.rig.idle, b.rig.walk, b.reference); b.rig.mixer.update(0);
  const m = b.rig.mixer as unknown as { _bindings: { saveOriginalState(): void; restoreOriginalState(): void }[]; _nActiveBindings: number }; let taken = 0;
  assert.ok(m._nActiveBindings > 20);
  for (const k of m._bindings) { const save = k.saveOriginalState, back = k.restoreOriginalState; k.saveOriginalState = function () { taken++; save.call(this); }; k.restoreOriginalState = function () { taken++; back.call(this); }; }
  clipsAnew(b.rig.mixer, b.rig.idle, b.rig.walk, b.reference); assert.equal(taken, 0);
  const extra = Object.values(b.rig.extra)[0]!; extra.play(); taken = 0; clipsAnew(b.rig.mixer, b.rig.idle, b.rig.walk, b.reference); b.rig.mixer.update(0);
  assert.equal((b.rig.mixer as unknown as { _nActiveActions: number })._nActiveActions, 2, 'another clip is stopped');
});

// The whole pose, with its feet fitted to the ground from where they were a picture before: two crowds of the same bodies through the
// same pictures, one of them always the long way (its bones behind stand-ins, which the short way does not know).
test('#8116: bodies that walk, run, wave and sit on uneven ground are posed the same, to the bit, picture after picture', async () => {
  setHumanGround((x, z) => 0.15 * Math.sin(x * 1.7) * Math.cos(z * 1.3));
  try {
    const source = [await template('casual'), await template('woman')], crowds = [new HumanViews(), new HumanViews()]; for (const c of crowds) c.setTemplates(source);
    const ACTS = ['walk', 'walk', 'walk', 'jog', 'idle', 'wave', 'sit', 'talk', 'dance', 'reach'], drawn = new Set<string>();
    let seed = 11, long = 0, short = 0; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const who = Array.from({ length: 8 }, (_, i) => ({ id: `body-${i}`, x: i * 2, z: 0, yaw: i, act: 'walk', since: 0, dist: 0 }));
    type Inner = { views: Map<string, { rig: ReturnType<typeof createRig>; clipReference: { o: THREE.Object3D }[] }> };
    const views = crowds.map((c) => (c as unknown as Inner).views);
    for (let n = 0; n < 500; n++) {
      const t = 100 + n / 30, frame = who.map((w) => {
        if (rnd() < 0.02) { w.act = ACTS[Math.floor(rnd() * ACTS.length)]; w.since = t; }
        const goes = w.act === 'walk' || w.act === 'jog', speed = w.act === 'jog' ? 2.6 : goes ? 1.3 : 0;
        w.yaw += (rnd() - 0.5) * 0.1; w.x += Math.cos(w.yaw) * speed / 30; w.z += Math.sin(w.yaw) * speed / 30; w.dist += speed / 30; drawn.add(w.act);
        const y = 0.15 * Math.sin(w.x * 1.7) * Math.cos(w.z * 1.3);
        return { id: w.id, p: [w.x, y, w.z], yaw: w.yaw, walk: goes ? 1 : 0, walkDist: w.dist, speed, activity: w.act, activityAge: t - w.since, ...(w.act === 'sit' ? { seatHeight: 0.45 } : {}) } as SampledHuman;
      });
      for (const [i, c] of crowds.entries()) {
        c.setFrame(structuredClone(frame), t);
        if (n === 0 && i === 0) for (const v of views[0].values()) v.clipReference = v.clipReference.map((s) => ({ ...s, o: { position: { copy: (x: THREE.Vector3) => s.o.position.copy(x) }, quaternion: { copy: (x: THREE.Quaternion) => s.o.quaternion.copy(x) }, scale: { copy: (x: THREE.Vector3) => s.o.scale.copy(x) } } as unknown as THREE.Object3D }));
        if (n === 1) for (const v of views[i].values()) { const m = v.rig.mixer, stop = m.stopAllAction; m.stopAllAction = function () { if (i) short++; else long++; return stop.call(this); }; }
        c.render(1);
      }
      for (const [id, v] of views[1]) {
        const all = (x: typeof v) => { const l = [...x.rig.holder.position.toArray(), x.rig.holder.rotation.y]; x.rig.model.traverse((o) => { l.push(...o.position.toArray(), ...o.quaternion.toArray(), ...o.scale.toArray()); }); return l; };
        assert.deepEqual(all(v), all(views[0].get(id)!), `${id}, picture ${n}`);
      }
    }
    assert.ok(drawn.size >= 7, `${[...drawn]}`); assert.ok(long > 1500 && short < long / 4, `clips let go of ${long} times the long way, ${short} the short`);
    for (const c of crowds) c.clear();
  } finally { setHumanGround(() => 0); }
});
