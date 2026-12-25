import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { arrivalMark } from '../../arrival-marks.ts';
import { EntityInstancer } from '../../EntityInstancer.ts';
import { packed, partOf, type GrownKind } from './growth/plan.ts';
import { grownPlants } from './grown-plants.ts';
import type { LookFrameContext } from './registry.ts';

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
  const undo = look.start!(ctx) as () => void, run = (x = 0) => { camera.position.set(x, 2, 6); look.frame!(ctx); (ctx as { changed: boolean }).changed = false; };
  const drawn = () => { const m = instancer.group.children.find((o) => o.name === 'grown forms') as THREE.BatchedMesh | undefined; return m; };
  const [clay, glass] = instancer.group.children as THREE.InstancedMesh[];
  return { scene, instancer, stand, run, undo, drawn, clay, glass, ctx };
}
/** The feature begun anew for what `ctx` says now. */
function grownPlantsOn(ctx: LookFrameContext) { const look = grownPlants(), undo = look.start!(ctx) as () => void; return { frame: () => look.frame!(ctx), end: undo }; }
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
/** `with` a Worker that never answers: what each was asked, and how many were ended. */
function withWorker(run: (asked: unknown[], ended: () => number) => void) {
  const had = Object.getOwnPropertyDescriptor(globalThis, 'Worker'), asked: unknown[] = []; let ended = 0;
  Object.defineProperty(globalThis, 'Worker', { configurable: true, value: class { postMessage(m: { args: unknown }) { asked.push(m.args); } terminate() { ended++; } } });
  try { run(asked, () => ended); } finally { if (had) Object.defineProperty(globalThis, 'Worker', had); else delete (globalThis as { Worker?: unknown }).Worker; }
}
/** A page whose world is read and whose things are to come. */
function toCome(tier: string, kinds: readonly GrownKind[] = [kind]) {
  const scene = new THREE.Scene(), instancer = new EntityInstancer(), look = grownPlants(), ctx = { scene, tier, shot: false, changed: true, record: { plants: { kinds } } } as unknown as LookFrameContext; scene.add(instancer.group);
  instancer.coming = () => [undefined, { name: 'other', make: def.make }, def, { name: 'made-up', make: { kind: 'gen', args: { v: 9 } } }];
  return { look, ctx, before: () => look.beforeLink!(ctx) as (() => void) | undefined };
}
void test('a worker begins on a kind that is to come, before any stands; not on a phone, and not on what nobody named', () => {
  withWorker((asked, ended) => {
    const p = toCome('desktop'), undo = p.before()!; assert.deepEqual(asked, [def.make.args]);
    assert.equal(p.before(), undefined, 'the first link asks once more'); (p.look.start!(p.ctx) as () => void)(); assert.deepEqual(asked, [def.make.args]);
    undo(); assert.equal(ended(), 1); toCome('desktop').before()!(); assert.equal(asked.length, 2, 'the look on again');
    assert.equal(toCome('phone').before(), undefined); assert.equal(toCome('desktop', []).before(), undefined); assert.equal(asked.length, 2);
  });
});
void test('a ?shot page begins nothing before its frames, which grow the plants at once', () => {
  const had = Object.getOwnPropertyDescriptor(globalThis, 'location'); Object.defineProperty(globalThis, 'location', { configurable: true, value: { search: '?look=next&shot=1' } });
  try { withWorker((asked) => { assert.equal(toCome('desktop').before(), undefined); assert.equal(asked.length, 0); }); } finally { if (had) Object.defineProperty(globalThis, 'location', had); else delete (globalThis as { location?: unknown }).location; }
});
void test('what a worker has grown is drawn by the very frame that finds its plants', () => {
  const had = Object.getOwnPropertyDescriptor(globalThis, 'Worker'), made: { onmessage?: (e: unknown) => void; asked: { args: unknown; rule: GrownKind; levels: number[] } }[] = [];
  Object.defineProperty(globalThis, 'Worker', { configurable: true, value: class { asked: unknown; constructor() { made.push(this as never); } postMessage(m: unknown) { this.asked = m; } terminate() {} } });
  try {
    const scene = new THREE.Scene(), instancer = new EntityInstancer(), look = grownPlants(), camera = new THREE.PerspectiveCamera(45, 1.8, 0.1, 500), sun = new THREE.DirectionalLight(); scene.add(instancer.group); instancer.coming = () => [def]; camera.position.set(0, 2, 6);
    const ctx = { scene, camera, tier: 'desktop', dt: 0.016, light: { sun }, renderer: { domElement: { clientHeight: 1080 } }, shot: false, changed: true, record: { plants: { kinds: [kind], through: 1, relief: 1, wax: 1, dust: 1, dustColour: '#a85f38', dustHigh: 0.5, strayPx: 0.7 } } } as unknown as LookFrameContext;
    const undo = look.beforeLink!(ctx) as () => void; assert.equal(made.length, 1); const { args, rule, levels } = made[0].asked; made[0].onmessage!({ data: { plants: packed(args, rule, levels) } });
    const proto = new THREE.Group(); { const m = new THREE.Mesh(new THREE.SphereGeometry(1, 8, 6), new THREE.MeshStandardMaterial()); m.name = 'kit:ceramic:0 foliage'; proto.add(m); } instancer.ensure('k', proto, def); instancer.set('k', 'e', new THREE.Vector3(), 0, 1);
    look.frame!(ctx); const mesh = instancer.group.children.find((o) => o.name === 'grown forms') as THREE.BatchedMesh; assert.ok(mesh?.visible && mesh.instanceCount > 0); assert.equal(copies(instancer.group.children[0] as THREE.InstancedMesh), 0); assert.equal(made.length, 1); undo();
  } finally { if (had) Object.defineProperty(globalThis, 'Worker', had); else delete (globalThis as { Worker?: unknown }).Worker; }
});
void test('behind the cover a grown plant is in the first link and the first picture; in the open it waits for its programs', async () => {
  const grown = () => { const v = view(2); (v.ctx as { shot: boolean }).shot = false; for (let i = 0; i < 2000 && !v.drawn(); i++) v.run(); return v; };
  const behind = grown(); assert.equal(behind.drawn()!.visible, true); for (let i = 0; i < 2000 && copies(behind.clay); i++) behind.run(); assert.equal(copies(behind.clay), 0);
  const phone = view(2); Object.assign(phone.ctx, { shot: false, tier: 'phone' }); phone.undo(); const stop = grownPlantsOn(phone.ctx); for (let i = 0; i < 2000 && !phone.drawn(); i++) stop.frame();
  assert.equal(phone.drawn()!.visible, false, 'on a phone the card does not wait for it'); await new Promise((r) => { setTimeout(r, 30); }); assert.equal(phone.drawn()!.visible, true); stop.end();
  arrivalMark('card-done');   // the last test of this file: a mark stays
  const open = grown(); assert.equal(open.drawn()!.visible, false); assert.equal(copies(open.clay), 2, 'the published one until then'); await new Promise((r) => { setTimeout(r); }); assert.equal(open.drawn()!.visible, true);
  behind.undo(); open.undo();
});
