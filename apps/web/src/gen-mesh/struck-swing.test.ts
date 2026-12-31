// #11231: a rung thing is seen to move: what hangs on its rope swings from the moment of the stroke and comes to rest, by the world
// time shown, live and looking back. The entity layer's own drawing of the wind chime, as the page draws a placed one.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import type * as THREE from 'three';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { placedDef } from '../v2-engine/source/stream-scene.ts';
import { setV2History } from '../v2-engine/history.ts';
import { setLinkEnds } from './link-ends.ts';
import type { Struck } from './struck.ts';
import { strokesTold } from './struck-swing.ts';

const DT = .05, sounds = [{ sound: 'chime', reach_mm: 10_000, volume_permille: 350 }] as unknown as Struck['sounds'];
const ring = (s: number, x = 4): Struck => ({ at: s * 1e6, place: [x, 0, 2], sounds });
const live = (list: readonly Struck[]) => setLinkEnds({ struck: () => list, ends: () => [], holders: () => [], at: () => null } as never);
const past = (list: readonly Struck[] | null) => setV2History(list && { stop() {}, struck: () => list } as never);

/** A chime at x 4 and one at x 8, drawn by the layer; `at(s)`: how far each one's pendant is turned at world second s. */
async function garden() {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('./index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export {meshFor} from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('../world/WorldEntityLayer.ts').finally(() => hook.deregister()); await import('./kit.mesh.ts'); await strokesTold();
  const def = placedDef('eden:wind_chime@9')!, model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'rung' }); model.library = coreLibrary();
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as { model: WorldModel; seq: number; now: number; draw(e: unknown, ease: boolean): void; drawn: Map<string, { obj: THREE.Object3D; frozen?: unknown }>; freezeSettled: boolean };
  (model as unknown as { resolvedDef(ref: string): unknown }).resolvedDef = () => def;
  inner.model = model; layer.active = true; inner.seq = 0; inner.now = 1000;
  for (const [id, x] of [['a', 4], ['b', 8]] as const) { const e = { id, def: def.ref, in: { parent: 'world' }, p: [x, 0, 2], yaw: 0, s: 1, state: {} }; model.entities.set(id, e as never); inner.draw(e, false); }
  const pendant = (id: string) => inner.drawn.get(id)!.obj.getObjectByName('role:rope')!;
  const at = (s: number) => { layer.drawHandActuators({}, s / DT, DT); return [pendant('a').rotation.x + 0, pendant('b').rotation.x + 0] as const; };
  return { layer, inner, pendant, at };
}
const none = () => { live([]); past(null); };

test('a rung chime\'s pendant swings from the moment of the sound, to both sides, and comes to rest; the one beside it is still', async () => {
  const g = await garden();
  try {
    live([ring(3.3)]);
    for (let s = 0; s <= 3.3; s += DT) assert.deepEqual(g.at(s), [0, 0], `nothing moves before the stroke (${s.toFixed(2)} s)`);
    assert.ok(Math.abs(g.at(3.35)[0]) > .01, 'it moves on the first picture after it');
    const turned: number[] = []; for (let s = 3.3; s < 9; s += DT) { const [a, b] = g.at(s); turned.push(a); assert.equal(b, 0, 'nobody rang the other one'); }
    assert.ok(Math.max(...turned) > .15 && Math.min(...turned) < -.08, `both ways: ${Math.min(...turned).toFixed(2)} to ${Math.max(...turned).toFixed(2)}`);
    for (let i = 1; i < turned.length; i++) assert.ok(Math.abs(turned[i] - turned[i - 1]) < .12, 'without a jump, also at its end');
    assert.equal(turned.at(-1), 0, 'at rest');
  } finally { none(); }
});

test('looking back it swings the same, by the strokes of the time shown; a second ring swings it anew', async () => {
  const g = await garden();
  try {
    live([ring(3.3)]); const seen = [3.4, 3.7, 4.2, 5].map((s) => g.at(s)[0]);
    live([]); past([ring(3.3), ring(20)]);
    assert.deepEqual([3.4, 3.7, 4.2, 5].map((s) => g.at(s)[0]), seen);
    assert.deepEqual(g.at(15), [0, 0]); assert.ok(g.at(20.3)[0] !== 0); assert.deepEqual(g.at(1), [0, 0], 'back before it, at once');
    past([]); live([ring(30)]); assert.ok(g.at(30.3)[0] !== 0, 'live again, though a kept window knows of no ring');
  } finally { none(); }
});

test('rung again while it still swings, it swings on without a jump; one ring told by the past and live counts once', async () => {
  const g = await garden();
  try {
    live([ring(3)]); const once = [3.3, 3.6, 4.1].map((s) => g.at(s)[0]);
    past([ring(3)]); assert.deepEqual([3.3, 3.6, 4.1].map((s) => g.at(s)[0]), once, 'told twice');
    past(null); live([ring(3), ring(3.4), ring(4.3)]);
    let was = g.at(3)[0], most = 0; for (let s = 3 + DT; s < 10; s += DT) { const is = g.at(s)[0]; most = Math.max(most, Math.abs(is - was)); was = is; }
    assert.ok(most < .16, `no jump: ${most.toFixed(3)} rad at most from one picture to the next`); assert.equal(was, 0, 'at rest');
  } finally { none(); }
});

// Each ring changes a chime's state, and a thing whose state was another then is drawn by a second picture, today's one hidden (things-then.ts).
test('looking back at a ring before the last one, the picture of then swings, whichever of them is shown', async () => {
  const g = await garden(), { layer } = g, model = g.inner.model, def = model.resolvedDef('')!, pose = (p: number[] | null) => p && { p, q: [1, 0, 0, 0] } as never;
  const then = (rung: number) => { const e = { ...model.entities.get('a')!, id: `a then ${rung}`, state: { rung } }, made = layer.pictureThen({ e, defs: [def] })!; return { e, made, rope: made.object.getObjectByName('role:rope')! }; }, before = then(1), after = then(2);
  /** The page shows one of them, or today's. */
  const at = (s: number, shown: typeof before | null) => {
    layer.pastThings({ ...(shown ? { a: { pose: null } } : {}), ...Object.fromEntries([before, after].map((x) => [x.e.id, { pose: pose(shown === x ? [4, 0, 2] : null), made: x.made, e: x.e, inPlaceOf: 'a' }])) } as never);
    g.at(s); return [before.rope.rotation.x + 0, after.rope.rotation.x + 0, g.pendant('a').rotation.x + 0, g.pendant('b').rotation.x + 0];
  };
  try {
    past([ring(3), ring(6), ring(9)]);
    assert.deepEqual(at(2.9, before), [0, 0, 0, 0]);
    const [b, c, a, o] = at(3.3, after); assert.ok(Math.abs(c) > .1, `the one that is shown: ${c}`); assert.deepEqual([b, a, o], [0, 0, 0], 'and no other');
    assert.deepEqual(at(8.99, before).slice(1), [0, 0, 0], 'one that is hidden again hangs as it did');
    const today = at(9.3, null); assert.ok(Math.abs(today[2]) > .1); assert.deepEqual([today[0], today[1], today[3]], [0, 0, 0], 'today\'s own, when that is shown');
  } finally { none(); }
});

test('on a phone, where still things are frozen, it swings too and rests where it hung', async () => {
  const g = await garden(); g.inner.freezeSettled = true; let now = 1000;
  const frame = (s: number) => { (g.layer as unknown as { update(dt: number, now: number): void }).update(DT, now += 50); g.at(s); g.inner.drawn.get('a')!.obj.updateMatrixWorld(); return g.pendant('a').matrixWorld.elements[9]; };
  try {
    for (let s = 0; s < 2; s += DT) frame(s);
    assert.ok(g.inner.drawn.get('a')!.frozen, 'frozen before the ring'); const rest = frame(2);
    live([ring(3)]); assert.notEqual(frame(3.3), rest); for (let s = 3.35; s < 9; s += DT) frame(s);
    assert.equal(frame(9), rest); assert.ok(g.inner.drawn.get('a')!.frozen, 'and frozen again after it');
  } finally { none(); }
});
