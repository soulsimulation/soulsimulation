// #12072: whatever a body wears, it stands with its soles on the ground, and does what it does as one without it. A body is measured once to
// be set to its size and onto its feet (people.ts, `fit`); a worn thing on a bone of its own was measured where it isn't, under the feet, and
// lifted the whole body by 20 cm.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { HumanViews, keysReady, type SampledHuman } from '../../../mars/viewer/app/engine-view/humans.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';
import { HUMANOID_PARAMS } from '../src/humanoid/look.ts';

const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
await keysReady();
const FRAMES = ['masc', 'fem'], NEAR = .01, HEIGHTS = [1.5, 1.75, 2];
/** Every single thing a look can have on, beside its paint: the enumerated params whose values are shapes. */
const WORN = Object.entries(HUMANOID_PARAMS).filter(([k, f]) => f.type === 'enum' && !/^(preset|frame)$|pattern|hairT/i.test(k)).flatMap(([k, f]) => (f as unknown as { values: string[] }).values.map((v) => ({ [k]: v })));

const skins = (root: THREE.Object3D) => { const out: THREE.SkinnedMesh[] = []; root.traverse((o) => { if ((o as THREE.SkinnedMesh).isSkinnedMesh) out.push(o as THREE.SkinnedMesh); }); return out; };
const lowest = (root: THREE.Object3D) => { const p = new THREE.Vector3(); let low = Infinity; for (const m of skins(root)) for (let i = 0; i < m.geometry.attributes.position.count; i++) low = Math.min(low, m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld).y); return low; };
/** The body as the page draws it after a second of `doing` at the origin. */
async function drawn(look: object, doing: Partial<SampledHuman> = {}) {
  const people = new HumanViews(); people.setTemplates([await kit.template(look as never)]);
  for (let k = 0; k <= 6; k++) { const t = k / 6; people.setFrame([{ id: 'a', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle', activityAge: 10 + t, ...doing, ...(doing.walk ? { walkDist: 1.35 * t } : {}) } as SampledHuman], t); people.render(1); }
  const { rig } = (people as unknown as { views: Map<string, { rig: { holder: THREE.Object3D } }> }).views.get('a')!; rig.holder.updateMatrixWorld(true); return rig.holder;
}

for (const frame of FRAMES) test(`${frame}: whatever they wear, the soles are on the ground`, async (ctx) => {
  const own = new Map<string, object>(), off: string[] = []; let bones = Infinity;
  for (const [i, worn] of WORN.entries()) {
    const look = { frame, height: HEIGHTS[i % 3], ...worn }, body = await drawn(look), low = lowest(body), n = skins(body)[0].skeleton.bones.length, name = JSON.stringify(worn);
    if (Math.abs(low) > NEAR) off.push(`${name}, ${look.height} m tall: ${(low * 100).toFixed(1)} cm`);
    if (n < bones) { bones = n; own.clear(); } else if (n > bones) own.set(name, worn);
  }
  ctx.diagnostic(`${WORN.length} things worn, on a bone of their own: ${[...own.keys()].join(', ')}`);
  assert.deepEqual(off, []); assert.ok(own.size, 'at least one worn thing hangs on a bone of its own, so this looks at what was wrong');
  for (const [name, worn] of own) for (const height of HEIGHTS) { const low = lowest(await drawn({ frame, height, ...worn })); assert.ok(Math.abs(low) <= NEAR, `${name}, ${height} m tall: ${(low * 100).toFixed(1)} cm`); }
});

const DOING: Record<string, Partial<SampledHuman>> = { stands: {}, walks: { walk: 1 }, 'sits on a chair': { activity: 'sit', seatHeight: .45 }, waves: { activity: 'wave', activityAge: 0 } };
for (const frame of FRAMES) for (const [does, doing] of Object.entries(DOING)) test(`${frame}: with a backpack on one ${does} as without`, async () => {
  const joints = (root: THREE.Object3D) => new Map(skins(root)[0].skeleton.bones.map((b) => [b.name, b.getWorldPosition(new THREE.Vector3())]));
  const bare = joints(await drawn({ frame, height: 1.7 }, doing)), packed = joints(await drawn({ frame, height: 1.7, bag: 'backpack' }, doing));
  for (const [name, at] of bare) { const d = at.distanceTo(packed.get(name)!); assert.ok(d < .03, `${name} is ${(d * 100).toFixed(1)} cm from where it is without`); }
});
