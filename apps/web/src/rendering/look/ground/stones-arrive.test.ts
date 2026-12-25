// #10830: stones never stand up from one picture to the next: not at the opening, not after a cut to another place, and nothing
// that stands shrinks or pulses while one walks or flies.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CLASSES, GROW_MS, GroundStones, smooth } from './stones.ts';
import type { GroundMap } from './map.ts';

type Square = { x: number; z: number; size: number; base: number };
type Laid = { spec: { reach: number; tail: boolean }; meshes: THREE.InstancedMesh[]; shade: THREE.InstancedMesh | null };
/** Open ground as far as its square goes; like the real map it knows everything past its edge, where nothing is. */
const ground = () => { const map = { ready: true, version: 1, region: { x: 0, z: 0, size: 256, base: 0 } as Square, ahead: false, knows: () => true, mark: () => 0, tint: (_x: number, _z: number, c: THREE.Color) => c.set(1, 1, 1),
  height: (x: number, z: number) => Math.max(Math.abs(x - map.region.x), Math.abs(z - map.region.z)) < map.region.size / 2 ? 0 : null }; return map; };
const FRAME = 1000 / 60;
function page() {
  const map = ground(), stones = new GroundStones(new THREE.MeshBasicMaterial()), laid = (stones as unknown as { laid: Laid[] }).laid, eye = new THREE.Vector3(0, 1.7, 0); let now = 1000;
  // what the card is told: the uniforms that the material itself puts into its shader
  const told = laid.map((l) => { const shader = { uniforms: {} as Record<string, THREE.IUniform>, vertexShader: '#include <common>\n#include <begin_vertex>', fragmentShader: '' }; (l.meshes[0].material as THREE.Material).onBeforeCompile(shader as never, null as never); assert.match(shader.vertexShader, /s \*= \( distance\( uStoneWas\.xyz, o \)/); return shader.uniforms; });
  const m = new THREE.Matrix4();
  /** Every stone's half length as it is drawn now, by its place. */
  const seen = (whole = false) => laid.map((l, k) => { const out = new Map<string, number>(), was = told[k].uStoneWas.value as THREE.Vector4, within = told[k].uStoneIn.value as THREE.Vector3, { reach } = l.spec;
    for (const mesh of l.meshes) for (let i = 0; i < mesh.count; i++) { mesh.getMatrixAt(i, m); const e = m.elements, x = e[12], y = e[13], z = e[14], there = Math.hypot(x - was.x, y - was.y, z - was.z) < reach && Math.max(Math.abs(x - within.x), Math.abs(z - within.y)) < within.z;
      out.set(`${x.toFixed(2)},${z.toFixed(2)}`, Math.hypot(e[0], e[1], e[2]) * (1 - smooth(reach * 0.72, reach, Math.hypot(x - eye.x, y - eye.y, z - eye.z))) * (there || whole ? 1 : was.w)); }
    return out; });
  const frame = (atOnce = false) => { now += FRAME; stones.grow(now, atOnce); stones.update(map as unknown as GroundMap, eye, 1, [], 0); return seen(); };
  return { map, stones, eye, frame, whole: () => seen(true), shares: () => told.map((t) => (t.uStoneWas.value as THREE.Vector4).w) };
}
const all = (s: Map<string, number>[]) => s.reduce((n, c) => n + [...c.values()].reduce((a, v) => a + v, 0), 0);
/** The most by which one stone grew, or one that stood shrank, from one picture to the next, as a share of the largest of its class. */
const steps = (a: Map<string, number>[], b: Map<string, number>[]) => { let up = 0, down = 0; b.forEach((c, k) => { for (const [key, v] of c) { const d = (v - (a[k].get(key) ?? 0)) / CLASSES[k].most; up = Math.max(up, d); down = Math.max(down, -d); } }); return { up, down }; };

test('the opening: they grow in over their time, and all stand at its end', () => {
  const p = page(); let last = p.frame(), most = 0; assert.equal(all(last), 0);
  for (let t = 0; t < GROW_MS + 200; t += FRAME) { const now = p.frame(), s = steps(last, now); most = Math.max(most, s.up); assert.equal(s.down, 0); last = now; }
  assert.ok(most > 0 && most < 0.06, `${most}`); assert.deepEqual(p.shares(), [1, 1, 1, 1]); assert.ok(all(last) > 1);
});
test('a still picture, and behind the loading screen: there at once, as before', () => {
  const p = page(); for (let i = 0; i < 4; i++) p.frame(true); const q = page(); q.stones.grow(0, true); assert.deepEqual(q.shares(), [1, 1, 1, 1]);
  const still = p.frame(true); assert.ok(all(still) > 1); assert.deepEqual(p.shares(), [1, 1, 1, 1]);
});
test('a cut to another place: bare where there is no map yet, then the same soft growth, at its edge too', () => {
  for (const [x, late] of [[600, 40], [90, 40], [90, 5]] as const) {
    const p = page(); for (let i = 0; i < 80; i++) p.frame();
    p.eye.x = x; let last = p.frame(), most = 0; if (x === 600) for (const c of last) for (const v of c.values()) assert.ok(v < 0.003, `a cut to ${x}: ${v}`);
    for (let i = 0; i < 140; i++) { if (i === late) { p.map.region = { x, z: 0, size: 256, base: 0 }; p.map.version++; } const now = p.frame(), s = steps(last, now); most = Math.max(most, s.up); assert.ok(s.down < 1e-9, `${s.down}`); last = now; }
    assert.ok(most > 0 && most < 0.06, `a cut to ${x}, the map ${late} pictures later: ${most}`); assert.ok(p.stones.settled); assert.deepEqual(p.shares(), [1, 1, 1, 1]);
  }
});
test('from high above straight down to the ground: they are laid there, and grow', () => {
  const p = page(); p.eye.y = 300; for (let i = 0; i < 20; i++) p.frame(); assert.equal(p.stones.count, 0);
  p.eye.y = 1.7; let last = p.frame(), most = 0; for (let i = 0; i < 60; i++) { const now = p.frame(); most = Math.max(most, steps(last, now).up); last = now; }
  assert.ok(all(last) > 1); assert.ok(most < 0.06, `${most}`);
});
for (const speed of [1.4, 5, 20]) test(`at ${speed} m/s: what stands goes on standing, and nothing begins anew`, () => {
  const p = page(); for (let i = 0; i < 80; i++) p.frame();
  /** How far each stone has grown: its size beside the one it would have at once. */
  const share = () => { const now = p.frame(), w = p.shares(), l = p.whole(); return now.map((c, k) => { const out = new Map<string, number>(); for (const [key, v] of c) { const all = l[k].get(key)!; if (all > 1e-5) out.set(key, v / all); } return { out, w: w[k] }; }); };
  let last = share(), near = 1, seen = 0;
  for (let i = 0; i < 180; i++) {
    p.eye.x += speed / 60; if (i === 90) p.map.version++; const now = share();
    now.forEach(({ out }, k) => { for (const [key, v] of out) { const had = last[k].out.get(key); if (had !== undefined) { seen++; assert.ok(v >= had - 1e-6, `class ${k}: ${had} to ${v}`); } if (k > 0) { const [x, z] = key.split(',').map(Number); if (Math.hypot(x - p.eye.x, z) < CLASSES[k].reach * 0.5) near = Math.min(near, v); } } }); last = now;
  }
  assert.ok(seen > 1000); if (speed < 10) assert.equal(near, 1, 'near the camera all of them stand');
});
