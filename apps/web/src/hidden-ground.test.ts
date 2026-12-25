import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { HiddenGround } from './hidden-ground.ts';
import { drapeArea, layerOf, Soup, soupMesh } from './gen-mesh/soup.ts';

const hill = (x: number, z: number) => Math.sin(x / 9) * 0.7 + Math.cos(z / 13) * 0.5;
type Poly = [number, number][];
const box = (x0: number, z0: number, x1: number, z1: number): Poly => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]];
function land(high = hill) {
  const n = 64, p: number[] = [], I: number[] = []; for (let k = 0; k <= n; k++) for (let i = 0; i <= n; i++) p.push(i * 2 - 64, high(i * 2 - 64, k * 2 - 64), k * 2 - 64);
  for (let k = 0; k < n; k++) for (let i = 0; i < n; i++) { const a = k * (n + 1) + i, b = a + 1, c = a + n + 1; I.push(a, c, b, b, c, c + 1); }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(p, 3)); g.setIndex(I); const m = new THREE.Mesh(g, new THREE.MeshStandardMaterial()); m.name = 'entity-terrain 0,0'; return m;
}
const paint = (poly: Poly, born: number, high = hill) => { const s = new Soup(true); drapeArea(s, poly, 2, high, 0.02, () => [1, 1, 1]); return soupMesh(s, 'lawn', { shadow: false, layer: layerOf(poly, born) })!; };
const scene = (...m: THREE.Mesh[]) => { const g = new THREE.Group(); g.add(...m); g.updateMatrixWorld(true); return g; };
const settle = (h: HiddenGround, root: THREE.Object3D) => { const made = h.stats.made; for (let i = 0; i < 2000 && h.stats.made === made; i++) h.follow(root); assert.equal(h.stats.made, made + 1); };
/** What the picture gets: for each point the order and height of what is seen from straight above, in the order it is drawn. */
function seen(root: THREE.Object3D, h?: HiddenGround) {
  h?.apply(); const out: string[] = [], meshes: THREE.Mesh[] = []; root.traverse((o) => { if ((o as THREE.Mesh).isMesh && o.visible) meshes.push(o as THREE.Mesh); }); let tris = 0;
  const ray = new THREE.Raycaster(); for (const m of meshes) { tris += m.geometry.index!.count / 3; (m.material as THREE.Material).side = THREE.DoubleSide; }
  for (let x = -61.3; x < 62; x += 3.7) for (let z = -61.7; z < 62; z += 3.9) { ray.set(new THREE.Vector3(x, 50, z), new THREE.Vector3(0, -1, 0)); let best = -Infinity, order = -1; for (const m of [...meshes].sort((a, b) => a.renderOrder - b.renderOrder)) { const hit = ray.intersectObject(m, false)[0]; if (hit && hit.point.y >= best - 1e-6) { best = hit.point.y; order = m.renderOrder; } } out.push(`${order} ${best.toFixed(5)}`); }
  h?.restore(); return { out, tris };
}

test('ground under other ground is left out of the picture and nothing seen changes, #10581', () => {
  const ground = land(), wide = paint(box(-50, -50, 50, 50), 3), lawn = paint([[-21, -30], [33.5, -20], [20, 25], [-30, 17]], 5), later = paint(box(-10, -10, 11, 11), 9), root = scene(ground, wide, lawn, later), whole = seen(root), geometry = [ground, wide, lawn, later].map((m) => m.geometry);
  const h = new HiddenGround(); h.follow(root); assert.equal(seen(root, h).tris, whole.tris, 'until it is worked out all of it is drawn');
  settle(h, root); const less = seen(root, h); assert.deepEqual(less.out, whole.out);
  assert.ok(less.tris < whole.tris * 0.62, `${less.tris} of ${whole.tris}`); assert.equal(h.stats.left, whole.tris - less.tris);
  assert.deepEqual([ground, wide, lawn, later].map((m) => m.geometry), geometry, 'who picks or builds sees all of it'); h.dispose(); assert.equal(seen(root, h).tris, whole.tris);
});

test('what a sheet covered is back in the picture in which the sheet goes, #10581', () => {
  for (const [how, go, back] of [
    ['taken away', (m: THREE.Mesh) => m.removeFromParent(), null], ['hidden', (m: THREE.Mesh) => { m.visible = false; }, (m: THREE.Mesh) => { m.visible = true; }],
    ['seen through', (m: THREE.Mesh) => { m.material = new THREE.MeshStandardMaterial({ transparent: true }); }, null], ['moved', (m: THREE.Mesh) => { m.position.y = 3; }, null],
    ['its corners moved', (m: THREE.Mesh) => { m.geometry.attributes.position.needsUpdate = true; }, null],
  ] as const) {
    const ground = land(), lawn = paint(box(-40, -40, 40, 40), 5), root = scene(ground, lawn), h = new HiddenGround(), whole = ground.geometry.index!.count; settle(h, root);
    const drawn = () => { h.apply(); const n = ground.geometry.index!.count; h.restore(); return n; }; assert.ok(drawn() < whole, how);
    go(lawn); h.follow(root); assert.equal(drawn(), whole, how); if (back) { back(lawn); settle(h, root); assert.ok(drawn() < whole, `${how}, and back`); } h.dispose();
  }
});

test('only what is certain is left out: not where the heights differ, nor under a see-through, small or half-filled sheet, #10581', () => {
  const drawn = (...over: THREE.Mesh[]) => { const ground = land(), root = scene(ground, ...over), h = new HiddenGround(); settle(h, root); h.apply(); const n = ground.geometry.index!.count / 3; h.restore(); h.dispose(); return n; }, all = 64 * 64 * 2;
  assert.equal(drawn(paint(box(-40, -40, 40, 40), 5, (x, z) => hill(x, z) - 0.5)), all, 'the land came up through it');
  const glass = paint(box(-40, -40, 40, 40), 5); glass.material = new THREE.MeshStandardMaterial({ transparent: true, opacity: 0.5 }); assert.equal(drawn(glass), all);
  assert.equal(drawn(paint(box(-3, -3, 3, 3), 5)), all, 'one that may be drawn away for being small');
  assert.equal(drawn(paint(box(-41, -41, 41, 41), 5)), all - 38 * 38 * 2, 'its cut squares cover none, and under its rim the land goes on for a square');
  const soft = new Soup(); drapeArea(soft, box(-40, -40, 40, 40), 2, hill, 0.014, () => [1, 1, 1]); const edge = soupMesh(soft, 'soft ground', { shadow: false })!; edge.renderOrder = -1.06; assert.equal(drawn(edge), all, 'one with a soft edge (soft-ground.ts): the land shows through it');
  const far = paint(box(-40, -40, 40, 40), 5); far.name = 'x'; far.userData.laid = undefined; assert.equal(drawn(far), all, 'not known to be painted on the land');
});

test('one that is wholly under others is not drawn at all, #10581', () => {
  const low = paint(box(-20, -20, 20, 20), 2), high = paint(box(-40, -40, 40, 40), 5), root = scene(low, high), h = new HiddenGround(); settle(h, root); h.apply(); assert.equal(low.visible, false); assert.equal(high.visible, true); h.restore(); assert.equal(low.visible, true); h.dispose();
});

test('past the rim of a sheet no eye looks in under it at nothing, #10581', () => {
  // the outline runs on the squares, a few centimetres past them and one metre past them: from a Soul's eye and from farther up, across each side
  for (const past of [0, 0.03, 1]) {
    const e = 40 + past, ground = land(() => 0), lawn = paint(box(-e, -e, e, e), 5, () => 0), root = scene(ground, lawn), h = new HiddenGround(); settle(h, root); for (const m of [ground, lawn]) (m.material as THREE.Material).side = THREE.DoubleSide;
    h.apply(); assert.ok(ground.geometry.index!.count < 64 * 64 * 6); const ray = new THREE.Raycaster();
    for (const [high, far] of [[1.7, 5], [1.7, 15], [6, 20]]) for (const [sx, sz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) for (let y = 0.0005; y < 0.02; y += 0.0015) for (const along of [0.3, 7.1]) {
      const from = new THREE.Vector3(sx * (e + far) + (sx ? 0 : along), high, sz * (e + far) + (sz ? 0 : along)), to = new THREE.Vector3(sx * e + (sx ? 0 : along), y, sz * e + (sz ? 0 : along));   // through the gap between the land and the sheet
      ray.set(from, to.sub(from).normalize()); assert.ok(ray.intersectObjects([ground, lawn], false).length, `${past} m past the squares, eye ${high} m up, ${far} m away: nothing there`);
    }
    h.restore(); h.dispose();
  }
});

test('a change far away leaves the lists that stay equal as they are, #10581', () => {
  const ground = land(), low = paint(box(-60, -60, 10, 10), 2), high = paint(box(-60, -60, 0, 0), 5), root = scene(ground, low, high), h = new HiddenGround(), list = (m: THREE.Mesh) => { h.apply(); const g = m.geometry; h.restore(); return g; }; settle(h, root); const before = list(low); assert.notEqual(before, low.geometry);
  root.add(paint(box(20, 20, 60, 60), 9)); root.updateMatrixWorld(true); const was = list(ground); settle(h, root); assert.equal(list(low), before, 'not touched by it'); assert.notEqual(list(ground), was, 'more of the land lies under others now'); h.dispose();
});

test('a cut piece of a lower sheet goes only where the upper one lies on it, #10581', () => {
  const low = paint([[-31, -30.5], [30.5, -29], [29, 31], [-30, 29.5]], 2), high = paint(box(-40, -40, 40, 40), 5), root = scene(low, high), h = new HiddenGround(); settle(h, root); h.apply(); assert.equal(low.visible, false); h.restore(); h.dispose();
  const p = low.geometry.attributes.position as THREE.BufferAttribute; let bent = 0; for (let i = 0; i < p.count; i++) if (p.getX(i) % 2 || p.getZ(i) % 2) { p.setY(i, p.getY(i) + 0.05); bent++; } assert.ok(bent > 50);
  const again = new HiddenGround(); settle(again, root); again.apply(); assert.equal(low.visible, true, 'its rim stands out of the upper one'); again.restore(); again.dispose();
});

test('the corners on the card go with a sheet that was only ever drawn with its short list, and stay while the sheet is there, #10581', () => {
  for (const gone of [true, false]) {
    const low = paint(box(-60, -60, 10, 10), 2), high = paint(box(-60, -60, 0, 0), 5), root = scene(low, high), h = new HiddenGround(); settle(h, root); h.apply(); const short = low.geometry; h.restore(); assert.notEqual(short, low.geometry);
    let corners: boolean | null = null; short.addEventListener('dispose', () => { corners = !!short.attributes.position; }); (gone ? low : high).removeFromParent(); h.follow(root); assert.equal(corners, gone); h.dispose();
  }
});
