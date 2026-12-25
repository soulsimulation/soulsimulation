// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.arrival.test.ts
// A thing a creator's edit places on its own is seen arriving (it drops in onto its place, 0.6 s); many placed at once, a
// move and another colour are as the world has them in the first picture; a removal goes with the 0.6 s ease; with reduced
// motion things appear and go in place; a Soul's own ground work is drawn in place at once, as before.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary, applyBatch, type Entity } from '@souls/world-compiler';
import { setHandStep } from './v2-engine/hand-step.ts';

type Drawn = { inst?: string; shown?: boolean; removing?: boolean; t0: number; dur: number; obj: THREE.Object3D; from: { p: THREE.Vector3; s: number }; to: { p: THREE.Vector3; s: number } };
type Inner = { model: WorldModel; drawn: Map<string, Drawn>; now: number; seq: number; signal: AbortSignal };

async function fixture() {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('./gen-mesh/kit.mesh.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'arrival' }); model.library = coreLibrary();
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as Inner;
  inner.model = model; layer.active = true; inner.seq = 10; inner.now = 1000; inner.signal = new AbortController().signal;
  const scene = new THREE.Scene(); scene.add(layer.group);
  let now = 1000, seq = 10;
  const frame = (ms = 16) => { now += ms; layer.update(ms / 1000, now); scene.updateMatrixWorld(); };
  /** `n` things placed by `by` in one edit (the records, in the edit's order), then sent to the layer as one diff. */
  const place = (n: number, by: 'god' | 'engine', def = 'core/chair@2', handed = false, inPlace = false) => {
    const r = applyBatch(model, { ops: Array.from({ length: n }, (_, i) => ({ op: 'place', def, name: `t${seq}-${i}`, p: [(i % 10) * 2 - 10, 4 + Math.floor(i / 10) * 2] })) }, by, seq);
    assert.equal(r.result.accepted, true, JSON.stringify(r.result));
    const made = Array.from({ length: n }, (_, i) => structuredClone(model.get(`t${seq}-${i}`)!));
    for (const e of made) model.delete(e.id);
    layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: ++seq, by, ...(handed ? { handed: made.map((e) => e.id) } : {}), ...(inPlace ? { inPlace: made.map((e) => e.id) } : {}), diff: { upserts: made, removes: [], defs: [], tiles: [] } } as never]);
    return made;
  };
  const remove = (ids: string[], handed: string[] = []) => layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: ++seq, by: 'god', ...(handed.length ? { handed } : {}), diff: { upserts: [], removes: ids, defs: [], tiles: [] } } as never]);
  /** A thing taken into a hand on `tick`, as the stream's side answers on each frame (v2-engine/hand-step.ts); `log`: the
   *  page's log of diffs, given again with each picture's tick. */
  const handOver = (ids: string[], tick: number, log: object[] = []) => {
    let gone = false;
    setHandStep((_, at) => { if (gone || at < tick) return []; gone = true; return [{ type: 'edge', kind: 'world-diff', seq: 0, at: 0, by: 'engine', handed: ids, diff: { upserts: [], removes: ids, defs: [], tiles: [] } }]; });
    return (depicted: number) => layer.applyEdge(log as never, depicted);
  };
  /** Things of the world as an edit leaves them (moved, turned, another colour), sent to the layer as one diff. */
  const change = (es: Entity[]) => layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: ++seq, by: 'god', diff: { upserts: es, removes: [], defs: [], tiles: [] } } as never]);
  const d = (id: string) => inner.drawn.get(id);
  const shown = (x: Drawn) => (x.inst ? x.shown !== false : x.obj.visible);
  return { layer, model, frame, place, change, remove, handOver, d, shown };
}

test('a thing a creator places starts above its place and ends on it', async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose());
  const [e] = f.place(1, 'god'), d = f.d(e.id)!, at = f.model.worldPose(e);
  f.frame();
  assert.ok(f.shown(d), 'seen from the first frame');
  assert.ok(d.obj.position.y > at.y + 2 && d.obj.position.y < at.y + 4, `starts a little above its place (${d.obj.position.y})`);
  assert.ok(d.obj.scale.x < 0.7 * at.s, 'and smaller');
  for (let i = 0; i < 38; i++) f.frame();   // 0.6 s
  assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z]);
  assert.equal(d.obj.scale.x, at.s);
});

test('50 things placed at once stand on their places, whole, in the first picture', async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose());
  const made = f.place(50, 'god'); f.frame();
  for (const e of made) { const d = f.d(e.id)!, at = f.model.worldPose(e); assert.ok(f.shown(d)); assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z]); assert.equal(d.obj.scale.x, at.s); }
});

test('a thing that is moved, and one that gets another look, are so in the first picture', async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose());
  const [e] = f.place(1, 'god'); for (let i = 0; i < 60; i++) f.frame();
  const moved = { ...structuredClone(e), p: [3, 0, 5] } as Entity; f.change([moved]); f.frame();
  let d = f.d(e.id)!, at = f.model.worldPose(moved);
  assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z]);
  f.change([{ ...structuredClone(moved), params: { colour: '#c0392b' } } as Entity]); f.frame(); f.frame();
  d = f.d(e.id)!; at = f.model.worldPose(moved);
  assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z]); assert.equal(d.obj.scale.x, at.s); assert.ok(d.dur < 0.01, 'and at rest');
});

test('one thing placed with what stands on it lands as one; a thing placed beside one that is moved still drops in', async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose());
  const [a, b] = f.place(2, 'god').map((e) => structuredClone(e)); f.remove([a.id, b.id]); for (let i = 0; i < 60; i++) f.frame();
  const on = { ...b, p: [0, 1, 0], in: { ...b.in, parent: a.id } } as Entity; f.change([a, on]); f.frame();
  const over = (e: Entity) => f.d(e.id)!.obj.position.y - f.model.worldPose(e).y;
  assert.ok(over(a) > 2, 'it drops in'); assert.ok(Math.abs(over(a) - over(on)) < 1e-9, 'both are as high over their places');
  assert.equal(f.d(on.id)!.obj.scale.x, f.model.worldPose(on).s, 'neither grows away from the other');
  for (let i = 0; i < 38; i++) f.frame();
  assert.equal(over(a), 0); assert.equal(over(on), 0);
  const c = { ...structuredClone(b), id: 'e_other1', name: 'other', p: [8, 0, 8] } as Entity, far = { ...structuredClone(a), p: [-6, 0, 9] } as Entity;
  f.change([far, c]); f.frame();
  assert.ok(over(c) > 2); assert.equal(over(far), 0);
});

test('a removal (undo, remove) goes with the 0.6 s ease', async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose());
  const [e] = f.place(1, 'god'); for (let i = 0; i < 170; i++) f.frame();
  const d = f.d(e.id)!; f.remove([e.id]);
  assert.equal(d.removing, true); assert.equal(d.dur, 0.6);
  f.frame(300); assert.ok(f.d(e.id), 'still leaving at 0.3 s'); assert.ok(d.obj.scale.x < 1 && d.obj.scale.x > 0.01);
  f.frame(400); assert.equal(f.d(e.id), undefined, 'gone after 0.6 s');
});

test('with reduced motion a placed thing is on its place in the first frame, and a removed one goes at once', async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose()); f.layer.reducedMotion = () => true;
  const made = f.place(3, 'god');
  f.frame();
  for (const e of made) { const d = f.d(e.id)!, at = f.model.worldPose(e); assert.ok(f.shown(d)); assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z]); assert.equal(d.obj.scale.x, at.s); }
  f.remove([made[0].id]); f.frame(); assert.equal(f.d(made[0].id), undefined);
});

test("a Soul's own ground work is drawn in place at once, as before", async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose());
  const [e] = f.place(1, 'engine'), d = f.d(e.id)!, at = f.model.worldPose(e);
  assert.ok(d.dur < 0.01); assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z]); assert.equal(d.obj.scale.x, at.s);
  f.frame(); assert.ok(f.shown(d)); assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z]);
});

// #8364: a hand takes a thing (the diff's `handed`): the layer lets go of it at once, so the hand has it the next frame
// (humans.ts draws a held thing only once the layer draws it no more); one a hand sets down is drawn on its place at once
test('a thing a hand takes is gone the next frame, and one a hand sets down is on its place from its first frame', async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose());
  const [e] = f.place(1, 'god');
  for (let i = 0; i < 170; i++) f.frame();
  f.remove([e.id], [e.id]);
  f.frame();
  assert.equal(f.d(e.id), undefined, 'not drawn rising and shrinking while the hand holds it');
  const [down] = f.place(1, 'god', 'core/chair@2', true), d = f.d(down.id)!, at = f.model.worldPose(down);
  f.frame();
  assert.ok(f.shown(d), 'seen from its first frame');
  assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z], 'on its place, not dropping in');
  assert.equal(d.obj.scale.x, at.s, 'at its whole size');
});

test('a hand\'s diff waits for the tick the world hands the thing over on, as the bodies draw the hand then', async (t) => {
  const f = await fixture(); t.after(() => { setHandStep(null); f.layer.dispose(); });
  const [e] = f.place(1, 'god');
  for (let i = 0; i < 170; i++) f.frame();
  const show = f.handOver([e.id], 500);
  for (const tick of [480, 499.5]) { show(tick); f.frame(); assert.ok(f.d(e.id) && !f.d(e.id)!.removing, `still drawn where it rests at tick ${tick}`); }
  show(500); f.frame();
  assert.equal(f.d(e.id), undefined, 'gone on the take\'s own tick');
  assert.equal((f.layer as unknown as Inner).seq, 11, 'outside the log of diffs: its place in that is kept');
});

test('#8653: a thing made in a place of a thing already there (`inPlace`) is on its place from its first frame, with no drop', async (t) => {
  const f = await fixture(); t.after(() => f.layer.dispose());
  const [e] = f.place(1, 'engine', 'core/chair@2', false, true), d = f.d(e.id)!, at = f.model.worldPose(e);
  f.frame();
  assert.ok(f.shown(d)); assert.deepEqual(d.obj.position.toArray(), [at.x, at.y, at.z]); assert.equal(d.obj.scale.x, at.s);
});

test('what stood in the world before the visitor came stands there when the cover goes; what is placed while they watch falls (#10759)', async (t) => {
  const { planEager } = await import('./gen-mesh/lazy-assets.ts'), { arrivalMark } = await import('./arrival-marks.ts');
  const f = await fixture(); t.after(() => f.layer.dispose()); planEager({ entities: [] }, () => undefined, () => null); // a page at its start, its cover up
  const before = f.place(30, 'god').map((e) => ({ id: e.id, at: f.model.worldPose(e), d: f.d(e.id)! })); f.frame();
  for (const { at, d } of before) { assert.ok(f.shown(d), 'none hidden until its turn'); assert.ok(d.obj.position.distanceTo(new THREE.Vector3(at.x, at.y, at.z)) < 1e-3, `on its place, not at ${d.obj.position.y}`); assert.equal(d.obj.scale.x, at.s); }
  arrivalMark('card-done'); await Promise.resolve();
  f.remove([before[0].id]); // room for the next
  const [e] = f.place(1, 'god'), d = f.d(e.id)!; f.frame(); assert.ok(d.obj.position.y > f.model.worldPose(e).y + 2, 'seen falling');
});
