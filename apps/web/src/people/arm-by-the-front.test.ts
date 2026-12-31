// A hand that lets go of a thing, or reaches for one, with far to go: overhead to hanging is nearly half a turn of the arm, and the
// shortest turn of each bone took it round by the side, stretched out at the shoulder's height. It goes by the front, the elbow bent.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_CLIPS, CHARACTER_WIRE } from './character-wire.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { templateFromGltf } from './people.ts';

const dir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: 'woman' | 'casual') {
  const loader = new GLTFLoader(), wire = CHARACTER_WIRE[name];
  const load = async (file: string, hash: string) => { const b = await readFile(`${dir}/${file}`); assert.equal(createHash('sha256').update(b).digest('hex'), hash); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer, ''); };
  const mesh = await load(wire.mesh, wire.meshSHA256); mesh.animations = (await load(wire.clips, CHARACTER_CLIPS[wire.clips].sha256)).animations; return templateFromGltf(name, mesh);
}

/** Where the hands are held, m: how far in front, how high, how far to each side. */
const HOLDS = { 'over the head': [.15, 2, .15], 'over the head, close together': [.1, 2.05, .06], 'at the chest': [.4, 1.3, .2], 'at the hip': [.35, .95, .2], 'low down': [.35, .5, .2] } as const;
const PICTURES = 18; // 0.3 s

for (const who of ['woman', 'casual'] as const) test(`${who}: hands come down and go up in front of the body, not out to the side`, async () => {
  const t = await template(who); setHumanGround(() => 0);
  try {
    for (const [name, [front, high, half]] of Object.entries(HOLDS)) for (const up of [false, true]) {
      const v = new HumanViews(); v.setTemplates([t]); v.setBodyTemplates(new Map([[t.name, t]]));
      const last = new Map<string, THREE.Vector3>();
      for (let k = -2; k <= PICTURES + 2; k++) {
        const gone = Math.max(0, Math.min(1, k / PICTURES)), held = up ? gone : 1 - gone;
        v.setFrame([{ id: 'a', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, restAge: 10, activity: 'idle', bodyModel: who, ...(held > 0 ? { hands: { left: [front, high, -half], right: [front, high, half] }, carryWeight: held } : {}) } as SampledHuman], 100 + k / 60); v.render(1);
        for (const side of ['left', 'right'] as const) {
          const palm = new THREE.Vector3(), what = `${name}, ${up ? 'up' : 'down'}, ${side} hand, picture ${k}`; assert.ok(v.palmOf('a', side, palm));
          assert.ok(Math.abs(palm.z) < .4, `${what}: ${Math.abs(palm.z).toFixed(2)} m to the side`);
          const was = last.get(side); if (was) assert.ok(was.distanceTo(palm) < .14, `${what}: ${was.distanceTo(palm).toFixed(2)} m in one picture`); last.set(side, palm);
          if (held === 1) assert.ok(palm.distanceTo(new THREE.Vector3(front, high, side === 'left' ? -half : half)) < .02, `${what}: off its hold`);
        }
      }
      v.clear();
    }
  } finally { setHumanGround(null); }
});
