// #11741: whoever lies in a place with ends, a slope and an edge above it lies inside it, their head on its slope, and gets in and out over its edge,
// not through it. The place is the one the bathtub's entry says, its walls the ones that entry draws.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { templateFromGltf } from './people.ts';
import { insideReady } from './lie-in.ts';
import { HumanViews, setHumanGround, type LayGlide, type SampledHuman } from './humans.ts';

await insideReady(); // drawn with it here, as on a page that has seen somebody lie down once

async function template(height: number) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'lying-test-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const root = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
  const read = async (name: string) => { const b = await readFile(root + '/' + name); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const mesh = await read('animated-casual.mesh.glb'), clips = await read('clips-ual.glb');
  mesh.animations = clips.animations; mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf('casual', mesh);
}
const entry = JSON.parse(readFileSync(new URL('../../../../content/kinds/washing/bathtub.json', import.meta.url), 'utf8'));
const { at_mm: [x, y, z], length_mm: [toFeet, toHead], slope_mdeg, edge_mm } = entry.slots.soak, stand = entry.points[entry.slots.soak.stand].at_mm as number[];
// the walls stand round the floor: everything of their colour between their own outer side and it
type Drawn = { kind: string; tint: string; at: number[]; h: number; polygon: number[][] };
const most = (q: Drawn[], k: number) => Math.max(...q.flatMap((s) => s.polygon.map((c) => c[k]))) / 1000, sides = (entry.looks.shape.shapes as Drawn[]).filter((q) => q.kind === 'extrude'), floor = sides.filter((q) => q.tint === 'inside');
const walls = [...new Set(sides.filter((q) => q.tint === 'porcelain').map((q) => q.at[1]))].map((low) => {
  const ring = sides.filter((q) => q.tint === 'porcelain' && q.at[1] === low); return { from: low / 1000, to: (low + ring[0].h) / 1000, x: most(ring, 0), z: most(ring, 1), inX: most(floor, 0), inZ: most(floor, 1) };
}), [across, , long] = entry.geometry.bounds_mm.map((v: number) => v / 2000);
const slope = slope_mdeg / 180_000 * Math.PI, within = [toFeet / 1000, toHead / 1000, slope] as const, up = y / 1000, edge = edge_mm / 1000;
// the thing stands unturned with its middle at (1, 0): one lies there facing its -z, the feet that way
const P: [number, number, number] = [1 + x / 1000, 0, z / 1000], yaw = -Math.PI / 2, by: [number, number, number] = [1 + stand[0] / 1000, 0, stand[2] / 1000], from = Math.atan2(P[2] - by[2], P[0] - by[0]);

type Point = { p: THREE.Vector3; bone: string };
function skin(views: HumanViews): Point[] {
  const out: Point[] = [];
  views.bodyObject('bather')!.traverse((o) => {
    const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || m.userData.bodyDraw) return;
    const pos = m.geometry.getAttribute('position'), si = m.geometry.getAttribute('skinIndex'), sw = m.geometry.getAttribute('skinWeight'); if (!si || !sw) return;
    for (let i = 0; i < pos.count; i++) {
      let k = 0; for (let j = 1; j < 4; j++) if (sw.getComponent(i, j) > sw.getComponent(i, k)) k = j;
      out.push({ p: m.getVertexPosition(i, new THREE.Vector3()).applyMatrix4(m.matrixWorld).sub(new THREE.Vector3(1, 0, 0)), bone: m.skeleton.bones[si.getComponent(i, k)]?.name ?? '' });
    }
  });
  assert.ok(out.length > 2000, 'the skin is measured'); return out;
}
/** How deep a point is in the walls, m. */
const inWall = ({ x: a, y: b, z: c }: THREE.Vector3) => Math.max(0, ...walls.map((w) => {
  const dx = Math.abs(a), dz = Math.abs(c); if (b >= w.to || b <= w.from || dx >= w.x || dz >= w.z || dx <= w.inX && dz <= w.inZ) return 0;
  return Math.min(w.to - b, w.x - dx, w.z - dz, Math.max(dx - w.inX, dz - w.inZ));
}));
/** Below this only the feet of who still stands beside it are, m: where one stands is the world's to say, not the way over the edge. */
const SHOD = 0.2;
const LEG = /^(Foot|Toe|LowerLeg|UpperLeg)/;
const lying = (age: number, more: Partial<SampledHuman> = {}): SampledHuman => ({ id: 'bather', p: P, yaw, walk: 0, walkDist: 0, activity: 'lie', activityAge: age, seatHeight: up, layIn: within, ...more });

for (const tall of [1.5, 1.75, 2]) {
  test(`somebody of ${tall} m lies inside the place: head on its slope, feet inside its end, no part through a wall or the floor`, async () => {
    setHumanGround(() => 0); const views = new HumanViews(); views.setTemplates([await template(tall)]);
    views.setFrame([lying(5)], 5); views.render(1); const all = skin(views), floorAt = (q: THREE.Vector3) => up + Math.max(0, q.z - z / 1000) * Math.tan(slope);
    let wall = 0, through = 0, out = 0; for (const { p } of all) { wall = Math.max(wall, inWall(p)); through = Math.max(through, floorAt(p) - p.y); out = Math.max(out, Math.abs(p.x) - across, Math.abs(p.z) - long); }
    const head = all.filter((q) => /^Head/.test(q.bone)), feet = all.filter((q) => /^(Foot|Toe)/.test(q.bone)), rests = Math.min(...head.map(({ p }) => p.y - floorAt(p)));
    const said = `${tall} m: ${(wall * 1000).toFixed(0)} mm into a wall, ${(through * 1000).toFixed(0)} through the floor, ${(out * 1000).toFixed(0)} outside, head ${(rests * 1000).toFixed(0)} over the slope at z ${Math.max(...head.map((q) => q.p.z)).toFixed(2)}, soles at ${Math.min(...feet.map((q) => q.p.z)).toFixed(2)}, knees ${Math.max(...all.filter((q) => LEG.test(q.bone)).map((q) => q.p.y)).toFixed(2)}`;
    assert.ok(wall <= 0.01, said); assert.ok(through <= 0.02, said); assert.ok(out <= 0, said); assert.ok(rests > -0.01 && rests < 0.03, said);
    assert.ok(Math.min(...head.map((q) => q.p.z)) > z / 1000 && Math.max(...feet.map((q) => q.p.z)) < 0, said);
    views.clear(); setHumanGround(null);
  });
  test(`somebody of ${tall} m gets in and out over the edge: no leg more than 10 mm inside it`, async () => {
    setHumanGround(() => 0); const views = new HumanViews(); views.setTemplates([await template(tall)]);
    const deep: string[] = [];
    for (const kind of ['lie', 'rise'] as const) {
      const on = kind === 'lie'; let worst = 0, what = '';
      for (let age = 0; age <= (on ? 2 : 1.3) + 1e-9; age += 0.05) {
        const layGlide: LayGlide = { kind, key: `${kind}${tall}`, age, up, edge, within, by, lies: yaw, stand: { p: by, yaw: from }, place: { p: P, yaw } };
        views.setFrame([{ ...(on ? lying(age) : { ...lying(age), seatHeight: undefined, layIn: undefined, p: by, yaw: from, activity: 'idle' }), postureChange: { from: on ? 'idle' : 'lie', to: on ? 'lie' : 'idle', age }, layGlide } as SampledHuman], 5 + age); views.render(1);
        for (const { p, bone } of skin(views)) if (LEG.test(bone) && p.y > SHOD) { const d = inWall(p); if (d > worst) { worst = d; what = `${bone} at ${age.toFixed(2)} s, (${p.x.toFixed(2)}, ${p.y.toFixed(2)}, ${p.z.toFixed(2)})`; } }
      }
      if (worst > 0.01) deep.push(`${kind}: ${(worst * 1000).toFixed(0)} mm, ${what}`);
    }
    assert.deepEqual(deep, []);
    views.clear(); setHumanGround(null);
  });
}
