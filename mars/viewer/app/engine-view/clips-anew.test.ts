import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE } from './character-wire.ts';
import { clipsAnew } from './clips-anew.ts';
import { createRig, templateFromGltf } from './people.ts';

async function template(name: 'casual' | 'woman') {
  const dir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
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
