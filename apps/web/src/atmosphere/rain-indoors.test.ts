// #5990: camera-local rain is hidden for a camera under a roof (node --test apps/web/src/atmosphere/rain-indoors.test.ts).
// A god world's atmosphere asks the cover probe (world-env.ts CoverProbe, an upward ray into the drawn things) whether the
// camera is indoors; WorldAtmosphere then hides the rain. Eden 2026's classroom (core/hall@2, eden-classroom-1) is drawn
// with `roof: "none"`: open-topped walls with the sky above, so rain falls into it. The same hall with a roof covers the
// camera; outside it, nothing does.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GENERATORS, type Value } from '@souls/generators';
import { CORE_KIT, WorldModel, type Entity } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from '../gen-mesh/registry.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import '../gen-mesh/building.mesh.ts';
import { CoverProbe } from '../light/world-env.ts';
import { LEAVES, MOTES, RAIN_DROPS, RAIN_FAR, Rain } from './rain.ts';
import { COVER_A, COVER_B, COVER_MAP } from './rain-cover.ts';

// eden-classroom-1's params in worlds/templates/eden-2026.json, with its roof as given
function classroom(roof: string) {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'c1' });
  for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  const def = w.def('core/hall@2')!;
  const params: Record<string, unknown> = Object.fromEntries(Object.entries({ ...GENERATORS['building/1'].params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default]));
  Object.assign(params, { w: 16, d: 19, floorHeight: 2.6, roof, windows: 0, plan: { floors: [{ rooms: [{ id: 'classroom', name: 'Classroom', rect: [0, 0, 16, 19] }],
    exterior: [{ room: 'classroom', wall: 's', kind: 'door', at: 0.5, width: 1.5, leaf: false }, { room: 'classroom', wall: 'n', kind: 'door', at: 0.5, width: 1.5, leaf: false }] }], stairs: [] } });
  const e = { id: 'c1', def: def.ref, in: { parent: 'world' }, by: 'c1', born: 0, v: 1, params } as Entity;
  const ctx = { def, entity: e, params, args: def.make.kind === 'gen' ? def.make.args ?? {} : {}, baked: w.bake(def, params as Record<string, Value>, 7), model: w, materials: new MaterialLib(), tint: (_k: string, f: string) => f } as unknown as MeshCtx;
  const root = new THREE.Group(); root.add(meshFor(def)!.build(ctx)!); root.updateMatrixWorld(true);
  return root;
}
const covered = (root: THREE.Object3D, x: number, y: number, z: number) => new CoverProbe(() => [root]).test(x, y, z);
/** Camera spots over the room's floor at sitting and standing eye height, a metre apart (off the room's centre line, where
 *  the hanging lights are: a camera right under one reads as covered in either hall). */
const spots: [number, number, number][] = [];
for (let x = -7.5; x <= 7.5; x += 1) for (let z = -9; z <= 9; z += 1.5) for (const y of [1.2, 1.7]) spots.push([x, y, z]);

test('a camera inside the roofed hall is under cover everywhere in the room; outside it is not', () => {
  const hall = classroom('gable');
  for (const [x, y, z] of spots) assert.equal(covered(hall, x, y, z), true, `inside at (${x}, ${y}, ${z})`);
  for (const [x, z] of [[0, 14], [12, 0], [-12, -3]]) assert.equal(covered(hall, x, 1.7, z), false, `outside at (${x}, ${z})`);
});

test("Eden 2026's classroom has no roof: a camera inside it is under open sky, so rain is drawn there", () => {
  const hall = classroom('none');
  for (const [x, y, z] of spots) assert.equal(covered(hall, x, y, z), false, `inside at (${x}, ${y}, ${z})`);
});

/** #9934: the answer as the probe worked it out before: every triangle over the camera, then whether any hit counts. */
function everyTriangle(root: THREE.Object3D, x: number, y: number, z: number): boolean {
  const ray = new THREE.Raycaster(new THREE.Vector3(x, y, z), new THREE.Vector3(0, 1, 0), 0, 40); ray.camera = new THREE.PerspectiveCamera();
  return ray.intersectObjects([root], true).some((h) => h.object.visible && !(h.object as THREE.Sprite).isSprite && !h.object.userData.cameraTransparent);
}
/** A dome of one large mesh with a doorway cut out of it, as a scanned one is. */
function dome(r: number, side: THREE.Side) {
  const g = new THREE.SphereGeometry(r, 96, 32, 0, 2 * Math.PI, 0, Math.PI / 2), p = g.attributes.position, ix = g.index!, keep: number[] = [];
  for (let t = 0; t < ix.count; t += 3) { const v = [0, 1, 2].map((k) => ix.getX(t + k)), y = Math.max(...v.map((i) => p.getY(i))), a = Math.atan2(p.getZ(v[0]!), p.getX(v[0]!)); if (!(y < 4 && Math.abs(a) < 0.25)) keep.push(...v); }
  g.setIndex(keep);
  return new THREE.Mesh(g, new THREE.MeshBasicMaterial({ side }));
}
test('#9934 a roof is found by the cells of large meshes just as by every triangle, at 4,000 camera places', () => {
  const root = new THREE.Group(), slab = (x: number, z: number) => { const m = new THREE.Mesh(new THREE.BoxGeometry(12, 0.3, 12, 8, 1, 8), new THREE.MeshBasicMaterial()); m.position.set(x, 9, z); return m; };
  const hall = classroom('gable');
  const big = dome(18, THREE.DoubleSide); big.position.set(45, -0.5, 0); big.rotation.set(0.1, 0.7, 0); big.scale.set(1, 0.6, 1.2);
  const inside = dome(9, THREE.BackSide); inside.position.set(45, 0, 30); inside.add(slab(12, 0));   // seen from within only; its child counts too
  const seeThrough = slab(0, 30), hidden = slab(14, 30), other = slab(28, -30); seeThrough.userData.cameraTransparent = true; hidden.visible = false; hidden.add(slab(4, 3)); other.layers.set(3);
  const many = new THREE.InstancedMesh(new THREE.SphereGeometry(3, 24, 16), new THREE.MeshBasicMaterial(), 5); for (let i = 0; i < 5; i++) many.setMatrixAt(i, new THREE.Matrix4().makeTranslation(-20 + i * 9, 12, -30));
  // rays of their own: one seen through that is met everywhere, one on another layer
  const own = (o: THREE.Object3D) => { o.raycast = (_r, hits) => { hits.push({ object: o, distance: 1, point: new THREE.Vector3() }); }; return o; };
  const veil = own(new THREE.Group()), elsewhere = own(new THREE.Group()); veil.userData.cameraTransparent = true; elsewhere.layers.set(3);
  const closed = new THREE.Group(); closed.raycast = () => false as unknown as void; closed.add(slab(-20, 20));   // keeps the ray from its children
  root.add(veil, elsewhere, hall, big, inside, seeThrough, hidden, other, many, closed); root.updateMatrixWorld(true);
  let seed = 9934; const next = (a: number, b: number) => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return a + (b - a) * seed / 2 ** 32; };
  let under = 0;
  for (let i = 0; i < 4000; i++) {
    const at = [next(-28, 66), next(0, 11), next(-36, 40)] as const, want = everyTriangle(root, ...at);
    assert.equal(covered(root, ...at), want, `at (${at.map((v) => v.toFixed(3)).join(', ')})`); if (want) under++;
  }
  assert.ok(under > 600 && under < 3400, `${under} of 4,000 places are under something`);
});
test('#9934 the probe does not go through a large mesh triangle by triangle', () => {
  const root = new THREE.Group(), big = dome(18, THREE.DoubleSide), aside = dome(18, THREE.DoubleSide), beside = dome(18, THREE.DoubleSide); let reads = 0;
  const watch = (m: THREE.Mesh) => { const ix = m.geometry.index!, array = ix.array; Object.defineProperty(ix, 'array', { get: () => { reads++; return array; } }); return ix; };
  aside.position.set(60, 0, 0); beside.position.set(-18.2, 0, 0); beside.geometry.computeBoundingBox();   // the ray passes one's sphere, and the other's box
  root.add(aside, beside, big); root.updateMatrixWorld(true); for (const m of [big, aside, beside]) m.geometry.computeBoundingSphere();   // as once drawn: a mesh without its sphere has no cells yet
  watch(aside); watch(beside); covered(root, 1, 1, 1); assert.equal(reads, 0, 'a mesh the ray passes is left alone');
  const ix = watch(big);
  assert.equal(everyTriangle(root, 2, 1, 1), true); assert.ok(reads > ix.count / 2, 'every triangle: the way before');
  reads = 0; assert.equal(covered(root, 2, 1, 1), true); assert.equal(reads, 0, 'by the cells, and a second probe (the sound has one) uses the ones already made');
});
test('#9934 a mesh changed after its cells were made is met as it is now, by a new probe too', () => {
  const root = new THREE.Group(), big = dome(18, THREE.DoubleSide), g = big.geometry, ix = g.index!, p = g.attributes.position; root.add(big); root.updateMatrixWorld(true);
  g.computeBoundingSphere(); const at = [2, 1, 1] as const, now = () => { const seen = covered(root, ...at); assert.equal(seen, everyTriangle(root, ...at)); return seen; };
  // the sphere stays as it is throughout, so that only the check of the cells can tell
  for (let i = 0; i < p.count; i++) p.setY(i, p.getY(i) - 40); p.needsUpdate = true; assert.equal(now(), false, 'its vertices below the camera');
  for (let i = 0; i < p.count; i++) p.setY(i, p.getY(i) + 40); p.needsUpdate = true; assert.equal(now(), true, 'moved up over it');
  const whole = ix.array.slice(), over = (t: number) => [0, 1, 2].every((k) => p.getY(ix.getX(t + k)) > 15);
  for (let t = 0; t < ix.count; t += 3) if (over(t)) for (let k = 0; k < 3; k++) ix.setX(t + k, 0); ix.needsUpdate = true; assert.equal(now(), false, 'a hole cut over the camera');
  ix.array.set(whole); ix.needsUpdate = true; assert.equal(now(), true, 'and closed');
  g.setDrawRange(ix.count / 2, ix.count / 2); assert.equal(now(), false, 'only its lower part drawn');
});
test('#9934 a roof that was never drawn, so without its sphere, is a roof', () => {
  const root = new THREE.Group(), big = dome(18, THREE.DoubleSide); root.add(big); root.updateMatrixWorld(true);
  assert.equal(big.geometry.boundingSphere, null); assert.equal(covered(root, 2, 1, 1), true);
});

test('#11832 the drops further off are made when it first rains, know what roofs shelter, and go when it stops; leaves and motes stay as they were', () => {
  const rain = new Rain(), cam = new THREE.PerspectiveCamera(), kinds = (g: THREE.BufferGeometry) => { const k = g.getAttribute('aKind'), n: Record<number, number> = {}; for (let i = 0; i < k.count; i += 6) n[k.getX(i)] = (n[k.getX(i)] ?? 0) + 1; return n; };
  assert.deepEqual(kinds(rain.lines.geometry), { 0: RAIN_DROPS, 1: LEAVES, 2: MOTES });
  rain.update2(50, 0, 1, 1, cam, 1, 0, 1, 1); assert.equal(rain.lines.visible, true); assert.equal(rain.far, null, 'no rain, none of them in memory');
  rain.update2(50, 1, 0, 1, cam, 1, 0, 0); const far = rain.far!; assert.deepEqual(kinds(far.geometry), { [-1]: RAIN_FAR }); assert.equal(far.parent, rain.lines); assert.equal(far.material, rain.lines.material, 'one program draws both');
  assert.deepEqual({ ...rain.lines.geometry.drawRange }, { start: 0, count: RAIN_DROPS * 6 });
  assert.ok(rain.uniforms.uEdenCoverMap === COVER_MAP && rain.uniforms.uEdenCoverA === COVER_A && rain.uniforms.uEdenCoverB === COVER_B);
  rain.update2(50, 0, 1, 1, cam, 1, 0, 1, 1); assert.equal(far.visible, false); rain.update2(50, 1, 0, 1, cam, 1, 0, 0); assert.equal(rain.far, far); assert.equal(far.visible, true);
  const hand = new Rain(); hand.update2(50, 1, 0, 1, cam, 1, 0, 0, 0, 0, true); assert.equal(hand.lines.visible, true); assert.equal(hand.far, null, 'a phone draws the near ones only'); hand.dispose();
  let gone = 0; far.geometry.addEventListener('dispose', () => gone++); rain.dispose(); assert.equal(gone, 1);
});
