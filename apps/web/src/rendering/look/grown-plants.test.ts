import { arrivalMark } from '../../start/arrival-marks.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { EntityInstancer } from '../../drawing/EntityInstancer.ts';
import { ScatterPools } from '../../drawing/ScatterPools.ts';
import type { GrownKind } from './growth/plan.ts';
import { partOf } from './growth/shapes.ts';
import { grownPlants, growHere } from './grown-plants.ts';
import { leavingAs, shapedAbout } from './grown-swap.ts';
import { surfaceUniforms } from './plant-surface.ts';
import { sortScene } from './ground-light.ts';
import { setTextureRenderer } from '../../gen-mesh/texture-budget.ts';
import type { LookFrameContext } from './registry.ts';

await growHere();   // no worker here: the page grows them itself

const kind: GrownKind = { of: 'made-up*', part: 'kit:ceramic:0*', variants: 2, lean: 2, stray: 0, size: 0.1, rules: [{ from: { kind: 'sphere' }, as: 'crown', extra: 0 }, { from: { kind: 'sweep' }, as: 'stem' }] };
const def = { name: 'made-up', make: { kind: 'gen', args: { v: 2, shapes: [{ kind: 'sphere', at: [0, 2, 0], r: 1, scale: [1, 0.3, 1], color: '#86a271', material: 'ceramic' }, { kind: 'sweep', path: [[0, 0, 0], [0, 1, 0.1], [0, 2, 0]], r: 0.1, color: '#a8b994', material: 'ceramic' }] } } };

/** A scene with one pool of `n` of the kind, 10 m apart; `run` draws a frame from `x` metres. */
function view(n: number, of: unknown = def) {
  const scene = new THREE.Scene(), instancer = new EntityInstancer(), proto = new THREE.Group(), camera = new THREE.PerspectiveCamera(45, 1.8, 0.1, 500), look = grownPlants();
  for (const name of ['kit:ceramic:0 foliage', 'kit:glass:2']) { const m = new THREE.Mesh(new THREE.SphereGeometry(1, 8, 6), new THREE.MeshStandardMaterial()); m.name = name; proto.add(m); }
  scene.add(instancer.group); instancer.ensure('k', proto, of);
  const stand = (i: number, s = 1) => instancer.set('k', `e_${i}`, new THREE.Vector3(i * 10, 0, 0), 0.3, s); for (let i = 0; i < n; i++) stand(i);
  const sun = new THREE.DirectionalLight(); sun.position.set(1, 2, 3);
  const plants = { kinds: [kind], through: 1, relief: 1, wax: 1, dust: 1, dustColour: '#a85f38', dustHigh: 0.5, strayPx: 0.7 }, record = { plants };
  const ctx = { scene, camera, record, light: { sun }, renderer: { domElement: { clientHeight: 1080 } }, shot: true, changed: true } as unknown as LookFrameContext;
  const undo = look.start!(ctx) as () => void, run = (x = 0, z = 6) => { camera.position.set(x, 2, z); look.frame!(ctx); (ctx as { changed: boolean }).changed = false; };
  const drawn = () => { const m = instancer.group.children.find((o) => o.name === 'grown forms') as THREE.BatchedMesh | undefined; return m; };
  const [clay, glass] = instancer.group.children as THREE.InstancedMesh[];
  return { scene, instancer, stand, run, undo, drawn, clay, glass, ctx };
}
const nothing = [null, null, null, null, null, null] as unknown as Parameters<THREE.Object3D['onBeforeRender']>;
/** How many copies three would draw of a mesh. */
const copies = (m: THREE.InstancedMesh) => { m.onBeforeRender(...nothing); const n = m.count; m.onAfterRender(...nothing); return n; };

void test('the published part is not drawn any more, the others are, and rays still meet it', () => {
  const v = view(3), before = v.instancer.revision; assert.equal(copies(v.clay), 3);
  v.run();
  assert.ok(v.drawn()); assert.equal(copies(v.clay), 0); assert.equal(copies(v.glass), 3); assert.equal(v.clay.count, 3); assert.ok(v.clay.visible);
  assert.ok(v.instancer.revision > before, 'the kept sun shadow is drawn again');
  v.scene.updateMatrixWorld(true);
  const hits = new THREE.Raycaster(new THREE.Vector3(10, 0, 9), new THREE.Vector3(0, 0, -1)).intersectObject(v.scene, true);
  assert.equal(hits[0]?.object, v.clay); assert.equal(hits[0]?.instanceId, 1);
  v.undo(); assert.equal(copies(v.clay), 3); assert.equal(v.drawn(), undefined);
});
void test('a pass that runs only one hook of a pair does not lose the published plant', () => {
  const v = view(3); v.run();
  v.clay.onAfterRender(...nothing); assert.equal(v.clay.count, 3);   // inside-mirror.ts draws without the first hook
  v.clay.onBeforeRender(...nothing); v.undo(); assert.equal(v.clay.count, 3); assert.equal(copies(v.clay), 3);
  assert.ok(!Object.hasOwn(v.clay, 'onBeforeRender') && !Object.hasOwn(v.clay, 'onAfterShadow') && !v.clay.userData.undrawn);
});
void test('plants stand where the pool has them, near ones finer; one that goes or hides is not drawn', () => {
  const v = view(4); v.run();
  const m = v.drawn()!, at = new THREE.Matrix4(), xs = () => Array.from({ length: m.instanceCount }, (_, i) => { m.getMatrixAt(i, at); return Math.round(at.elements[12]); }).sort((a, b) => a - b);
  assert.deepEqual(xs(), [0, 0, 10, 10, 20, 20, 30, 30]);
  const size = (i: number) => m.getGeometryRangeAt(m.getGeometryIdAt(i))!.count;
  v.run(0); const near = size(0); v.run(400); assert.ok(size(0) < near / 4, `${near} ${size(0)}`);
  v.instancer.remove('k', 'e_1'); v.stand(2, 0); v.run();
  assert.equal(m.instanceCount, 6); const shown = [...Array(8).keys()].filter((i) => { try { return m.getVisibleAt(i); } catch { return false; } }); assert.equal(shown.length, 4);
});
void test('a pool that grows stays covered, and finds room', () => {
  const v = view(2); v.run(); for (let i = 2; i < 40; i++) v.stand(i); v.run();
  const meshes = v.instancer.group.children.filter((o): o is THREE.InstancedMesh => (o as THREE.InstancedMesh).isInstancedMesh), clay = meshes.find((m) => String(m.userData.part).includes('ceramic'))!;
  assert.notEqual(clay, v.clay); assert.equal(copies(clay), 0); assert.equal(v.drawn()!.instanceCount, 80);
});
void test('a kind nobody named, or one whose shapes cannot be read, is left as published', () => {
  for (const other of [null, { ...def, name: 'other' }, { name: 'made-up', make: { args: { shapes: [{ kind: 'sphere', at: [0, 0, 0], r: '$r' }] } } }]) { const v = view(2, other); v.run(); assert.equal(v.drawn(), undefined); assert.equal(copies(v.clay), 2); }
});
void test('shadows are cast by a coarse level, and the picture keeps its own', () => {
  const v = view(1); v.run(); const m = v.drawn()!, ids = () => [m.getGeometryIdAt(0), m.getGeometryIdAt(1)], size = () => ids().map((i) => m.getGeometryRangeAt(i)!.count), own = ids(), fine = size();
  const sun = new THREE.OrthographicCamera(-50, 50, 50, -50, 0.1, 100); sun.position.set(0, 40, 0); sun.lookAt(0, 0, 0); sun.updateMatrixWorld();
  const pass = [{ getContext: () => ({}) }, m, sun, sun, m.geometry, m.material, null] as unknown as Parameters<THREE.Object3D['onBeforeShadow']>;
  m.onBeforeShadow(...pass); const cast = size();
  m.onAfterShadow(...pass);
  assert.ok(cast.every((n, i) => n < fine[i] / 2), `${cast} ${fine}`); assert.deepEqual(ids(), own);
});
void test('a ball that is part of the kind is drawn round, in its own material and place, until the look goes', () => {
  const ball = { kind: 'sphere', at: [0.3, 0.5, 0], r: 0.09, color: '#ffb35c', material: 'glass' }, shapes = [...def.make.args.shapes, ball];
  const v = view(1, { ...def, make: { ...def.make, args: { v: 2, shapes } } }), old = v.glass.geometry, part = partOf(ball as never); v.glass.userData.part = `instances:${part}`;
  (v.ctx.record as unknown as { plants: { kinds: GrownKind[] } }).plants.kinds = [{ ...kind, round: part }];
  v.run(); const g = v.glass.geometry; assert.notEqual(g, old); g.computeBoundingSphere(); const { center, radius } = g.boundingSphere!;
  assert.ok(center.distanceTo(new THREE.Vector3(0.3, 0.5, 0)) < 1e-3 && Math.abs(radius - 0.09) < 1e-3); assert.equal(copies(v.glass), 1);
  v.undo(); assert.equal(v.glass.geometry, old);
});
void test('a worker begins on a kind that is to come, before any stands; not on a phone, and not on what nobody named', () => {
  const had = Object.getOwnPropertyDescriptor(globalThis, 'Worker'); let asked: unknown[] = [];
  Object.defineProperty(globalThis, 'Worker', { configurable: true, value: class { postMessage(m: { args: unknown }) { asked.push(m.args); } terminate() {} } });
  try {
    const at = (tier: string) => { asked = []; const scene = new THREE.Scene(), instancer = new EntityInstancer(), look = grownPlants(); scene.add(instancer.group); instancer.coming = () => [undefined, { name: 'other', make: def.make }, def, { name: 'made-up', make: { kind: 'gen', args: { v: 9 } } }];
      (look.start!({ scene, tier, shot: false, record: { plants: { kinds: [kind] } } } as unknown as LookFrameContext) as () => void)(); return asked; };
    assert.deepEqual(at('desktop'), [def.make.args]); assert.deepEqual(at('phone'), []);
  } finally { if (had) Object.defineProperty(globalThis, 'Worker', had); else delete (globalThis as { Worker?: unknown }).Worker; }
});

void test('scattered things named by a kind are stood in for: same draw, own place and size; they stay for rays and come back', () => {
  const v = view(1), world = new THREE.Group(), thing = new THREE.Group(), field = new THREE.Group(), many = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 6, 4), new THREE.MeshStandardMaterial(), 3);
  world.name = 'entity-world'; field.name = 'scatter wood'; many.name = 'scatter:made-up'; many.userData.scatter = true; for (let i = 0; i < 3; i++) many.setMatrixAt(i, new THREE.Matrix4().makeTranslation(0, 0, 20 + i * 10));
  v.scene.add(world.add(thing.add(field.add(many)))); (kind as { also?: unknown }).also = [{ of: 'scatter:made*', size: 0.5 }];
  try {
    v.run(); v.run(); const m = v.drawn()!; assert.equal(m.instanceCount, 8); assert.equal(copies(many), 0); assert.equal(many.count, 3);
    const at = new THREE.Matrix4(), size = (i: number) => { m.getMatrixAt(i, at); return at.getMaxScaleOnAxis(); }, near = size(0), there = [2, 4, 6].map(size); for (const s of there) assert.ok(s > near * 0.4 && s < near * 0.62, `${near} ${s}`);
    const calm = v.instancer.revision; for (let i = 0; i < 50; i++) v.run(); assert.equal(v.instancer.revision, calm, 'nothing moved, nothing is placed again');
    thing.remove(field); for (let i = 0; i < 30; i++) v.run(); assert.equal(m.instanceCount, 2); v.undo(); assert.equal(copies(many), 3);
  } finally { delete (kind as { also?: unknown }).also; }
});

void test('a wood that is drawn anew, with as many parts, takes its grown plants along', () => {
  const v = view(1), world = new THREE.Group(), things = new THREE.Group(), leaf = new THREE.SphereGeometry(1, 6, 4), bark = new THREE.MeshStandardMaterial(), at = new THREE.Matrix4();
  const wood = (x: number) => { const f = new THREE.Group(), m = new THREE.InstancedMesh(leaf, bark, 3); f.name = 'wood'; m.name = 'scatter:made-up'; m.userData.scatter = true; for (let i = 0; i < 3; i++) m.setMatrixAt(i, new THREE.Matrix4().makeTranslation(x, 0, 20 + i * 10)); return f.add(m); };
  const stand = () => { const m = v.drawn()!, xs: number[] = []; for (let i = 0; i < m.instanceCount; i++) { m.getMatrixAt(i, at); xs.push(Math.round(at.elements[12])); } return xs.filter((x) => x === 40 || x === 160).sort((a, b) => a - b); };
  const first = wood(40), moved = wood(160), other = wood(300); world.name = 'entity-world'; v.scene.add(world.add(things.add(first, other))); (kind as { also?: unknown }).also = [{ of: 'scatter:made*', size: 0.5 }];
  try {
    v.run(); v.run(); assert.deepEqual(stand(), Array(6).fill(40));
    things.remove(first); things.add(moved); for (let i = 0; i < 30; i++) v.run();
    assert.deepEqual(stand(), Array(6).fill(160)); assert.equal(copies(moved.children[0] as THREE.InstancedMesh), 0, 'and the published ones there are covered');
    v.undo();
  } finally { delete (kind as { also?: unknown }).also; }
});

void test('a wood that drops in takes its grown plants down with it, picture by picture', () => {
  const v = view(1), world = new THREE.Group(), things = new THREE.Group(), wood = new THREE.Group(), many = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 6, 4), new THREE.MeshStandardMaterial(), 1), at = new THREE.Matrix4();
  wood.name = 'wood'; many.name = 'scatter:made-up'; many.userData.scatter = true; many.setMatrixAt(0, new THREE.Matrix4().makeTranslation(70, 0, 20)); world.name = 'entity-world'; v.scene.add(world.add(things.add(wood.add(many)))); (kind as { also?: unknown }).also = [{ of: 'scatter:made*', size: 0.5 }];
  const height = () => { const m = v.drawn()!; for (let i = 0; i < m.instanceCount; i++) { m.getMatrixAt(i, at); if (Math.round(at.elements[12]) === 70) return at.elements[13]; } return NaN; };
  try {
    wood.position.y = 3; v.run(); assert.ok(height() > 2.9);
    for (let y = 2.9; y > 0; y -= 0.1) { wood.position.y = y; v.run(); assert.ok(Math.abs(height() - y) < 0.01, `${height()} at ${y}`); }
    wood.position.y = 0; v.run(); assert.ok(Math.abs(height()) < 0.01); v.run(); const calm = v.instancer.revision; for (let i = 0; i < 50; i++) v.run(); assert.equal(v.instancer.revision, calm, 'it stands: nothing is placed again');
    wood.position.y = 2; for (let i = 0; i < 30; i++) v.run(); assert.ok(Math.abs(height() - 2) < 0.01, 'and when it is lifted later'); v.undo();
  } finally { delete (kind as { also?: unknown }).also; }
});

void test('a scattered thing that came to rest is drawn from the shared pools: never both crowns, however often it wakes', () => {
  const v = view(1), world = new THREE.Group(), things = new THREE.Group(), pools = new ScatterPools(), old = new THREE.SphereGeometry(1, 6, 4), bark = new THREE.MeshStandardMaterial();
  const field = (id: string, n: number, geometry: THREE.BufferGeometry, name: string) => { const f = new THREE.Group(), m = new THREE.InstancedMesh(geometry, bark, n); f.name = id; m.name = name; m.userData.scatter = true; for (let i = 0; i < n; i++) m.setMatrixAt(i, new THREE.Matrix4().makeTranslation(i * 9, 0, 20)); things.add(f.add(m)); return f; };
  const wood = field('wood', 5, old, 'scatter:made-up'), more = field('more', 40, old, 'scatter:made-up'), rocks = field('rocks', 7, new THREE.BoxGeometry(), 'scatter:rock');
  /** Every copy of a shape that three would draw. */
  const drawn = (g: THREE.BufferGeometry) => { let n = 0; world.traverseVisible((o) => { const m = o as THREE.InstancedMesh; if (m.isInstancedMesh && m.geometry === g) n += copies(m); }); return n; };
  const box = (rocks.children[0] as THREE.InstancedMesh).geometry;
  world.name = 'entity-world'; v.scene.add(world.add(things, pools.group)); (kind as { also?: unknown }).also = [{ of: 'scatter:made*', size: 0.5 }];
  try {
    pools.add('wood', wood); pools.add('rocks', rocks); pools.updateBounds(); assert.equal(drawn(old), 45);
    v.run(); v.run(); assert.equal(v.drawn()!.instanceCount, 2 * 46); assert.equal(drawn(old), 0); assert.equal(drawn(box), 7, 'what nothing stands in for is drawn');
    pools.add('more', more); pools.updateBounds(); v.run(); assert.equal(drawn(old), 0, 'the pool grew: it has a new mesh');
    pools.remove('wood'); pools.updateBounds(); v.run(); assert.equal(drawn(old), 0, 'its own mesh shows again'); pools.add('wood', wood); v.run(); assert.equal(drawn(old), 0);
    assert.equal(v.drawn()!.instanceCount, 2 * 46); v.undo(); assert.equal(drawn(old), 45, 'all is given back');
  } finally { delete (kind as { also?: unknown }).also; }
});

void test('woods that come at rest, and are drawn from the shared pools in the next picture, are never gone', () => {
  const v = view(1), world = new THREE.Group(), things = new THREE.Group(), pools = new ScatterPools(), leaf = new THREE.SphereGeometry(1, 6, 4), bark = new THREE.MeshStandardMaterial();
  const wood = (id: string, n: number) => { const f = new THREE.Group(), m = new THREE.InstancedMesh(leaf, bark, n); f.name = id; m.name = 'scatter:made-up'; m.userData.scatter = true; for (let i = 0; i < n; i++) m.setMatrixAt(i, new THREE.Matrix4().makeTranslation(i * 9, 0, 20)); things.add(f.add(m)); return f; };
  const published = () => { let n = 0; world.traverseVisible((o) => { const m = o as THREE.InstancedMesh; if (m.isInstancedMesh && m.geometry === leaf) n += copies(m); }); return n; }, grown = () => v.drawn()!.instanceCount / 2 - 1;
  world.name = 'entity-world'; v.scene.add(world.add(things, pools.group)); (kind as { also?: unknown }).also = [{ of: 'scatter:made*', size: 0.5 }];
  try {
    pools.add('first', wood('first', 5)); pools.updateBounds(); v.run(); v.run(); assert.deepEqual([published(), grown()], [0, 5]);
    for (let wait = 0; wait < 23; wait++) {   // whenever the scene was last asked
      for (let i = 0; i < wait; i++) v.run(); const had = grown(), two = [wood(`a${wait}`, 3), wood(`b${wait}`, 4)];
      for (let i = 0; i < 4; i++) { if (i === 1) { two.forEach((w) => pools.add(w.name, w)); pools.updateBounds(); } v.run(); assert.equal(published() + grown(), had + 7, `picture ${i}, ${wait} after the last`); }
    }
    v.undo();
  } finally { delete (kind as { also?: unknown }).also; }
});

void test('a plant that is only scattered brings its shapes: no kind of its name stands there, it is one draw, and not on a phone', () => {
  const v = view(0), world = new THREE.Group(), thing = new THREE.Group(), many = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 6, 4), new THREE.MeshStandardMaterial(), 30), all = () => v.instancer.group.children.filter((o) => o.name === 'grown forms') as THREE.BatchedMesh[];
  world.name = 'entity-world'; many.name = 'scatter:made-up'; many.userData.scatter = true; for (let i = 0; i < 30; i++) many.setMatrixAt(i, new THREE.Matrix4().makeTranslation(0, 0, 20 + i * 10)); const more = many.clone(); more.count = 2; thing.name = 'scatter wood'; v.scene.add(world.add(thing.add(many, more)));   // one drawing in two meshes
  const own: GrownKind = { of: 'tall one', part: '*', variants: 3, lean: 2, stray: 0.05, size: 0.1, also: [{ of: 'scatter:made*', size: 1 }], shapes: [{ kind: 'sphere', at: [0, 2, 0], r: 1, color: '#5d8f3c' }, { kind: 'cyl', at: [0, 0.6, 0], r: 0.1, h: 1.2, color: '#6b4a30' }], rules: [{ from: { kind: 'sphere' }, as: 'foliage' }, { from: { kind: 'cyl' }, as: 'stem' }] };
  const plants = (v.ctx.record as unknown as { plants: { kinds: GrownKind[] } }).plants;
  plants.kinds = []; v.run(); assert.equal(all().length, 0); assert.equal(copies(many), 30);   // a phone's list
  plants.kinds = [own]; (v.ctx as { changed: boolean }).changed = true; v.run(); v.run();
  assert.equal(all().length, 1); const m = all()[0]; assert.equal(m.instanceCount, 64); assert.equal(copies(many), 0); assert.equal(copies(more), 0);
  const at = new THREE.Matrix4(), turned = new Set<string>(), forms = new Set<number>(); for (let i = 0; i < 64; i += 2) { m.getMatrixAt(i, at); turned.add(at.elements.slice(0, 11).map((x) => x.toFixed(4)).join()); forms.add(m.getGeometryIdAt(i)); } assert.equal(turned.size, 32, 'no two alike'); assert.ok(forms.size >= 3);
  const calm = v.instancer.revision; for (let i = 0; i < 50; i++) v.run(); assert.equal(v.instancer.revision, calm);
  v.undo(); assert.equal(copies(many), 30); assert.equal(all().length, 0);
});

void test('of a kind that stands in woods the far ones leave the big draw and are drawn as copies, each in its place and shade; near ones come back', () => {
  const v = view(30), plants = (v.ctx.record as unknown as { plants: { kinds: GrownKind[] } }).plants; plants.kinds = [{ ...kind, woods: true }];
  const afar = () => v.instancer.group.children.filter((o): o is THREE.InstancedMesh => o.name === 'grown forms, far'), at = new THREE.Matrix4();
  const big = () => { const m = v.drawn()!, xs = new Set<number>(); for (let i = 0; i < 60; i++) if (m.getVisibleAt(i)) { m.getMatrixAt(i, at); xs.add(Math.round(at.elements[12] / 10)); } return xs; };
  const copied = () => afar().flatMap((m) => Array.from({ length: m.count }, (_, i) => { m.getMatrixAt(i, at); return Math.round(at.elements[12] / 10); }));
  v.run(5000); assert.equal(big().size, 0, 'all are far'); assert.deepEqual(copied().sort((a, b) => a - b), [...Array(30).keys()]); assert.equal(afar().length, 2, 'one draw a form');
  v.run(0); const near = big(), far = copied(); assert.ok(near.has(0) && !far.includes(0), 'the one before the eye has its leaves'); assert.ok(far.length > 0); assert.equal(near.size + far.length, 30); for (const x of far) assert.ok(!near.has(x), 'never drawn twice');
  for (const m of [v.drawn()!, ...afar()]) assert.ok(m.renderOrder < 0, 'before the solid things behind it, or those are painted for nothing');
  // the same place and shade in both draws
  const m = v.drawn()!, big0 = new THREE.Matrix4(), one = new THREE.Color(), other = new THREE.Vector4(); m.getMatrixAt(0, big0); m.getColorAt(0, other as never); v.run(5000);
  const hit = afar().some((f) => Array.from({ length: f.count }, (_, i) => i).some((i) => { f.getMatrixAt(i, at); f.getColorAt(i, one); return at.elements.every((e, k) => Math.abs(e - big0.elements[k]) < 1e-4) && Math.abs(one.r - other.x) + Math.abs(one.g - other.y) + Math.abs(one.b - other.z) < 1e-5; })); assert.ok(hit);
  for (let i = 30; i < 90; i++) v.stand(i); v.run(5000); assert.equal(copied().length, 90, 'more than there was room for');
  v.instancer.remove('k', 'e_3'); v.run(5000); assert.equal(copied().length, 89); v.undo(); assert.equal(afar().length, 0);
});

void test('only the nearest plants of woods have leaves, however fine the others could be; other kinds keep theirs', () => {
  const v = view(30), plants = (v.ctx.record as unknown as { plants: { kinds: GrownKind[]; leafy?: number } }).plants; plants.kinds = [{ ...kind, woods: true }]; plants.leafy = 4;
  const copied = () => { const at = new THREE.Matrix4(); return v.instancer.group.children.filter((o): o is THREE.InstancedMesh => o.name === 'grown forms, far').flatMap((m) => Array.from({ length: m.count }, (_, i) => { m.getMatrixAt(i, at); return Math.round(at.elements[12] / 10); })); };
  const leafy = () => { const far = new Set(copied()); return [...Array(30).keys()].filter((i) => !far.has(i)); };
  v.run(0); const first = leafy(); assert.ok(first.length >= 3 && first.length <= 5, `${first}`); first.forEach((i, n) => assert.equal(i, n)); v.run(150); assert.ok(leafy().length >= 3 && leafy().length <= 5, `${leafy()}`); assert.ok(leafy().includes(15));
  // a turn of the head changes none of them
  const before = leafy(); v.ctx.camera.rotation.y = Math.PI; v.run(150); assert.deepEqual(leafy(), before);
  plants.leafy = 0; v.run(150); assert.deepEqual(leafy(), []); plants.leafy = 100; v.run(150); assert.ok(leafy().length > 6, `${leafy()}`); v.undo();
  const w = view(30), all = (w.ctx.record as unknown as { plants: { kinds: GrownKind[]; leafy?: number } }).plants; w.run(0); const m = w.drawn()!, levels = () => Array.from({ length: 60 }, (_, i) => m.getGeometryIdAt(i)), fine = levels(); all.leafy = 0; w.run(0.1); assert.deepEqual(levels(), fine, 'a kind that stands alone is not asked'); w.undo();
});

void test('of the far ones the page draws those it can see, and every other eye all of them', () => {
  const v = view(30), plants = (v.ctx.record as unknown as { plants: { kinds: GrownKind[] } }).plants; plants.kinds = [{ ...kind, woods: true }];
  const camera = v.ctx.camera as THREE.PerspectiveCamera, sun = new THREE.OrthographicCamera(-500, 500, 500, -500, 0.1, 900), at = new THREE.Matrix4(), scene = v.scene;
  const afar = () => v.instancer.group.children.filter((o): o is THREE.InstancedMesh => o.name === 'grown forms, far');
  const by = (eye: THREE.Camera) => afar().flatMap((m) => { m.onBeforeRender(null!, scene, eye, m.geometry, m.material as THREE.Material, null!); const xs = Array.from({ length: m.count }, (_, i) => { m.getMatrixAt(i, at); return Math.round(at.elements[12] / 10); }); m.onAfterRender(null!, scene, eye, m.geometry, m.material as THREE.Material, null!); return xs; }).sort((a, b) => a - b);
  const all = [...Array(30).keys()], from = (x: number, z: number, turn: number) => { camera.rotation.y = turn; v.run(x, z); };
  from(5000, 0, Math.PI / 2); assert.deepEqual(by(camera), all, 'looking at them'); from(5000, 0, -Math.PI / 2); assert.deepEqual(by(camera), [], 'they are behind the eye');
  assert.deepEqual(by(sun), all); assert.equal(afar().reduce((n, m) => n + m.count, 0), 30, 'at rest it holds all');
  // across the row from far off: a part of it
  from(0, 200, 0); const seen = by(camera), planes = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)), inside = all.filter((i) => planes.planes.slice(0, 4).every((p) => p.distanceToPoint(new THREE.Vector3(i * 10, 1, 0)) > 0));
  assert.ok(inside.length > 5 && seen.length < 30, `${inside} ${seen}`); for (const i of inside) assert.ok(seen.includes(i), `${i} is in the picture`);
  // a step to the side, as a walk makes it: never one missing
  for (let x = -120; x < 400; x += 7) { from(x, 200, 0); const now = by(camera); for (const i of all) if (Math.abs(i * 10 - x) < 200 * Math.tan(THREE.MathUtils.degToRad(22.5)) * 1.8) assert.ok(now.includes(i), `${x}: ${i}`); }
  camera.position.x += 5; camera.updateMatrixWorld(); assert.deepEqual(by(camera), all, 'the eye moved after they were sorted: all are drawn');
  v.undo();
});

void test('nothing of a wood is made before the first picture stands; then its plants change a few a picture, the nearest first, and no picture lacks one', async () => {
  const asked: string[] = [], v = view(30), linked = new Set<string>(), wait = (ms: number) => new Promise((ok) => setTimeout(ok, ms)); (v.ctx as { shot: boolean }).shot = false;
  const town = { since: -Infinity }; (v.ctx as { dt: number }).dt = 0.03; (v.ctx.light as unknown as { baked: unknown }).baked = { userData: { townShadow: town } };
  (v.ctx.record as unknown as { plants: { kinds: GrownKind[] } }).plants.kinds = [{ ...kind, part: '*', woods: true }];
  const release = setTextureRenderer({ compile: (o: THREE.Object3D) => { o.traverse((x) => { const m = x as unknown as THREE.BatchedMesh & { _colorsTexture: unknown }; if (m.isBatchedMesh) assert.ok(m._colorsTexture, 'its shades are there when its program is asked for'); if (x.name) asked.push(x.name); }); return new Set(); }, properties: { get: (m: THREE.Material) => ({ currentProgram: { isReady: () => linked.has(m.name) } }) } } as never, v.scene, v.ctx.camera as THREE.Camera) as () => void;
  const at = new THREE.Matrix4(), wide = (m: THREE.InstancedMesh | THREE.BatchedMesh, i: number) => { m.getMatrixAt(i, at); return [Math.round(at.elements[12] / 10), Math.hypot(at.elements[0], at.elements[1], at.elements[2])] as const; };
  /** One picture: how wide each plant is drawn, as published and as grown, and as a copy. */
  const picture = () => {
    v.run(0); const old = Array<number>(30).fill(0), grown = Array<number>(30).fill(0), far = Array<number>(30).fill(0);
    for (const o of v.instancer.group.children) {
      if (!o.visible) continue; const m = o as THREE.InstancedMesh;
      if (o === v.clay || o.name === 'published plants, leaving' && m.material === v.clay.material) { const n = copies(m); for (let i = 0; i < n; i++) { const [who, w] = wide(m, i); if (w) old[who] = w; } }
      if (o.name === 'grown forms') { const b = o as THREE.BatchedMesh; for (let i = 0; i < b.instanceCount; i++) if (b.getVisibleAt(i)) { const [who, w] = wide(b, i); grown[who] = Math.max(grown[who], w); } }
      if (o.name === 'grown forms, far') for (let i = 0; i < m.count; i++) { const [who, w] = wide(m, i); far[who] = w; }
    }
    return { old, grown, far };
  }, all = [...Array(30).keys()];
  try {
    for (let i = 0; i < 20; i++) { const p = picture(); assert.ok(p.old.every((w) => w === p.old[0] && w > 0)); await wait(5); }
    assert.equal(v.drawn(), undefined, 'nothing is grown behind the card'); assert.deepEqual(asked, []);
    arrivalMark('first-live-frame');
    for (let i = 0; i < 30; i++) { assert.ok(picture().old.every((w) => w > 0)); await wait(5); } assert.deepEqual(asked, [], 'nor while the page does its own first work'); arrivalMark('ground-light-whole');
    for (let i = 0; i < 4000 && !asked.length; i++) { await wait(1); assert.ok(picture().old.every((w) => w > 0)); }
    await wait(60); assert.ok(picture().grown.every((w) => !w), 'not linked yet'); assert.equal(copies(v.clay), 30);
    // one far crown of no size goes first: the driver finishes most of the near ones' program with it
    linked.add('grown, plain'); const first = () => v.instancer.group.children.find((o) => o.name === 'grown forms, ahead') as THREE.InstancedMesh | undefined; for (let i = 0; i < 60; i++) { assert.ok(picture().grown.every((w) => !w)); await wait(5); }
    assert.ok(first() && !first()!.visible); linked.add('grown, far'); for (let i = 0; i < 400 && !first()!.visible; i++) { assert.ok(picture().grown.every((w) => !w)); await wait(5); }
    first()!.onAfterRender(...nothing as unknown as Parameters<THREE.Object3D['onAfterRender']>); assert.ok(picture().grown.every((w) => !w), 'not in the same picture'); assert.ok(!first()!.visible);
    const revision = v.instancer.revision, began: number[] = [], full = picture().old[0]; let last = all.map(() => 0), p = picture();
    for (let i = 0; i < 4000 && !p.old.every((w) => !w); i++) {
      p = picture(); const now = all.filter((k) => p.grown[k] && !began.includes(k)); assert.ok(now.length <= 8, `${now.length} began at once`); began.push(...now.sort((a, b) => a - b));
      for (const k of all) { assert.ok(p.old[k] === full || p.grown[k] > 0, `${k} is drawn`); assert.ok(p.old[k] < full ? p.grown[k] > 0.8 * last[k] && p.grown[k] >= last[k] : true); assert.ok(p.grown[k] >= last[k] - 1e-9); } last = p.grown;
      if (p.old.some((w) => w === full)) { if (began.length) assert.ok(v.clay.userData.undrawn, 'nobody draws copies of it either (in-view.ts)'); assert.equal(v.drawn()!.castShadow, false); assert.equal(v.instancer.revision, revision, 'the kept shadows stay while they change'); v.clay.onBeforeShadow(...nothing as unknown as Parameters<THREE.Object3D['onBeforeShadow']>); assert.equal(v.clay.count, 30, 'the published ones throw them'); }
      await wait(8);
    }
    assert.deepEqual(began, all, 'the nearest first'); assert.ok(v.drawn()!.castShadow); assert.ok(v.instancer.revision > revision, 'the kept shadows are told');
    for (let i = 0; i < 4000 && !(asked as string[]).includes('grown forms, far'); i++) { await wait(5); assert.ok(picture().grown.every((w) => w > 0)); }
    assert.ok(v.clay.userData.undrawn); assert.ok(!v.instancer.group.children.some((o) => o.name === 'published plants, leaving'));
    assert.equal(first(), undefined); for (let i = 0; i < 4000; i++) { p = picture(); assert.ok(all.every((k) => !!p.grown[k] !== !!p.far[k]), 'each once'); if (p.far.some((w) => w > 0)) break; await wait(1); }
    assert.ok(p.far[29] > 0 && p.grown[0] > 0);
    // their shade comes from the kept maps only when these hold them, and then bit by bit
    const shade = surfaceUniforms.uPlantNew; for (let i = 0; i < 30; i++) picture(); assert.equal(shade.value, 1, 'the town\'s map still has the published ones');
    town.since = performance.now(); let steps = 0; for (let was = 1; shade.value; was = shade.value) { picture(); assert.ok(shade.value < was && was - shade.value < 0.05); steps++; } assert.ok(steps > 20);
    picture(); assert.equal(shade.value, 0);
  } finally { release(); v.undo(); }
  assert.equal(surfaceUniforms.uPlantNew.value, 0);
  assert.equal(copies(v.clay), 30); assert.ok(!v.clay.userData.undrawn);
});

void test('a published plant goes into the middle of the grown crown, its lowest points too, and is small there when it goes', () => {
  const at = new THREE.Matrix4().makeTranslation(7, 0, -3), middle = new THREE.Vector3(7, 4, -3), low = new THREE.Vector3(), out = new THREE.Matrix4(); let last = Infinity;
  for (const come of [0.5, 0.7, 0.9, 0.999]) { low.set(1, 2, 0).applyMatrix4(shapedAbout(at, middle, leavingAs(come), out)); const far = low.distanceTo(middle); assert.ok(far <= last); last = far; }
  assert.ok(last < 0.35 * Math.hypot(1, 2), `${last}`); assert.deepEqual(leavingAs(1), [0, 0]);
});
void test('a draw that broke off half way leaves no old count of the far ones behind', () => {
  const v = view(24); (v.ctx.record as unknown as { plants: { kinds: GrownKind[] } }).plants.kinds = [{ ...kind, woods: true }];
  const afar = () => v.instancer.group.children.filter((o): o is THREE.InstancedMesh => o.name === 'grown forms, far'), hook = (m: THREE.InstancedMesh) => m.onBeforeRender(null!, v.scene, v.ctx.camera, m.geometry, m.material as THREE.Material, null!);
  for (let i = 20; i < 24; i++) v.instancer.remove('k', `e_${i}`); v.run(5000); for (const m of afar()) hook(m);   // and no second hook
  for (let i = 20; i < 24; i++) v.stand(i); v.run(5000); for (const m of afar()) m.onBeforeShadow(...nothing as unknown as Parameters<THREE.Object3D['onBeforeShadow']>);
  assert.equal(afar().reduce((n, m) => n + m.count, 0), 24); v.undo();
});

void test('a shadow map gets every plant from the one draw that stands still, and nothing moves there as one walks or turns', () => {
  const v = view(30), plants = (v.ctx.record as unknown as { plants: { kinds: GrownKind[] } }).plants; plants.kinds = [{ ...kind, woods: true }]; v.run(0);
  const m = v.drawn()!, afar = () => v.instancer.group.children.filter((o): o is THREE.InstancedMesh => o.name === 'grown forms, far'), there = () => Array.from({ length: 60 }, (_, i) => m.getVisibleAt(i)).filter(Boolean).length;
  const camera = v.ctx.camera as THREE.PerspectiveCamera, sun = new THREE.OrthographicCamera(-500, 500, 500, -500, 0.1, 900), scene = v.scene, version = () => (m as unknown as { _matricesTexture: THREE.Texture })._matricesTexture.version;
  const cast = () => { m.onBeforeShadow({} as never, scene as never, camera, sun, m.geometry, new THREE.MeshDepthMaterial(), null!); const n = there(); m.onAfterShadow({} as never, scene as never, camera, sun, m.geometry, new THREE.MeshDepthMaterial(), null!); return n; };
  const near = there(), still = version(); assert.ok(near > 0 && near < 60); assert.equal(cast(), 60, 'all cast'); assert.equal(there(), near, 'and the far ones are out of the draw again');
  for (const f of afar()) assert.equal(f.castShadow, false, 'never twice');
  const light = () => sortScene(v.scene).key, was = light();
  for (let x = 0; x < 300; x += 20) { camera.rotation.y = x; v.run(x, 40); assert.equal(cast(), 60); assert.equal(light(), was, 'and the light from the ground is not drawn anew'); } assert.equal(version(), still, 'no plant moved');
  v.stand(30); v.run(0); assert.notEqual(light(), was, 'one more is');
  v.undo();
});
