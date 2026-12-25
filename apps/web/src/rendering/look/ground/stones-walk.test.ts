// #10212: who walks or runs over stony ground sees stones come far off and small, never standing up before their feet.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GroundStones, smooth } from './stones.ts';
import type { GroundMap } from './map.ts';

/** Open ground; `near`: how much lies gathered there, which is where stones lie thickest. */
const ground = (near: number) => ({ ready: true, version: 1, region: { x: 0, z: 0, size: 1e6, base: 0 }, knows: () => true, height: () => 0, mark: (_x: number, _z: number, k: number) => (k === 1 ? near : 0), tint: (_x: number, _z: number, c: THREE.Color) => c.set(1, 1, 1) }) as unknown as GroundMap;
type Laid = { spec: { reach: number }; meshes: THREE.InstancedMesh[] };
/** For each class, in points of a 1080-line picture: `worst`, the most by which a new laying made a stone taller at once, one that came
 *  counting from nothing. `pieces`: of the work, in one picture. */
function walk(speed: number, metres: number, pieces: number, near = 0) {
  const open = ground(near);
  const stones = new GroundStones(new THREE.MeshBasicMaterial()), laid = (stones as unknown as { laid: Laid[] }).laid, eye = new THREE.Vector3(0, 1.7, 0), m = new THREE.Matrix4(), p = new THREE.Vector3(), q = new THREE.Quaternion(), s = new THREE.Vector3();
  const real = performance.now; let clock = 0; performance.now = () => clock++; // it is asked once after each piece of the work
  const lay = (until: number) => stones.update(open, eye, 1, [], 0, until), read = (l: Laid) => { const all = new Map<string, [half: number, tall: number]>(); for (const mesh of l.meshes) for (let i = 0; i < mesh.count; i++) { mesh.getMatrixAt(i, m); m.decompose(p, q, s); const d = p.distanceTo(eye); all.set(`${p.x.toFixed(3)},${p.z.toFixed(3)}`, [s.x, p.x < eye.x ? 0 : 2 * 1304 / d * (1 - smooth(l.spec.reach * 0.72, l.spec.reach, d))]); } return all; };
  try {
    for (let i = 0; i < 4; i++) lay(Infinity);
    let had = laid.map(read); const worst = laid.map(() => 0), sent = laid.map((l) => l.meshes[0].instanceMatrix.version), times = laid.map(() => 0);
    for (let t = 0; t * speed < metres; t += 1 / 60) {
      eye.x = t * speed; lay(clock + pieces);
      had = had.map((old, k) => { const v = laid[k].meshes[0].instanceMatrix.version; if (v === sent[k]) return old; sent[k] = v; times[k]++; const now = read(laid[k]); for (const [key, [half, tall]] of now) worst[k] = Math.max(worst[k], (half - (old.get(key)?.[0] ?? 0)) * tall); return now; });
    }
    return { worst, times };
  } finally { performance.now = real; stones.dispose(); }
}
for (const near of [0, 0.3, 0.6]) test(`walking: no stone comes or grows by more than 6 points at once; ${near} gathered`, () => {
  const { worst } = walk(3, 40, 30, near);
  for (const [k, px] of worst.entries()) assert.ok(px > 0 && px < 6, `class ${k}: ${px.toFixed(1)}`);
});
test('running: every size gets its turn, not the finest alone', () => {
  const { times } = walk(9, 60, 8); for (const [k, n] of times.entries()) assert.ok(n >= 2, `class ${k} laid ${n} times, all: ${times}`);
});
