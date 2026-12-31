// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.past-word.test.ts
// #11064: a page opened in the recording. Its first picture has every door shut, and what the world says of them comes as a change
// of today, whose time the moment shown never reaches. The layer with the page's work on the past, frame by frame as LiveWorld has it.
import test, { type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary, applyBatch, type Entity } from '@souls/world-compiler';
import type { NodeRec } from '../v2-engine/source/source.ts';
import { ThingsPast, type PastWindow, type ThenHost } from '../v2-engine/things-then.ts';

type Inner = { model: WorldModel; draw: (e: Entity, ease: boolean) => void; now: number; seq: number; drawn: Map<string, { obj: THREE.Object3D }> };
const TICK = 5000, THEN = 1000; // today's tick, and the one shown

/** Three doors: `then` and `today`, whether each stands open. */
async function page(t: TestContext, then: boolean[], today: boolean[], ms = 16) {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('../gen-mesh/kit.mesh.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'doors' }); model.library = coreLibrary();
  const r = applyBatch(model, { ops: [['core/door@2', 'd0', 0], ['core/door@2', 'd1', 3], ['core/door@2', 'd2', 6], ['core/flower-vase@1', 'vase', 12]].map(([def, name, x]) => ({ op: 'place', def, name, p: [x, 0] })) }, 'god', 1);
  assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as Inner;
  inner.model = model; layer.active = true; layer.freezeSettled = true; inner.seq = 10; inner.now = 1000;
  const scene = new THREE.Scene(); scene.add(layer.group);
  let now = 1000; const frames = (n: number) => { for (let i = 0; i < n; i++) { now += ms; inner.now = now; layer.update(ms / 1000, now); scene.updateMatrixWorld(); } };
  for (const e of model.entities.values()) inner.draw(e, false);
  frames(4);
  const ids = [0, 1, 2].map((k) => model.get(`d${k}`)!.id), Q = 2 ** 30;
  const root = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null } as unknown as NodeRec;
  const door = (k: number, open: boolean) => { const p = model.worldPose(model.entities.get(ids[k])!); return { id: `n.${k}`, kind: 'eden:door', origin: ids[k], parent: 'root', pos: [p.x, p.y, p.z].map((v) => Math.round(v * 1e6)), rot: [Q, 0, 0, 0], slot: null, fields: { 6: open ? 1 : 0 } } as unknown as NodeRec; };
  const world = (open: boolean[]) => new Map([root, ...open.map((o, k) => door(k, o))].map((n) => [n.id, n]));
  const vase = model.get('vase')!.id, stands = (x: number) => { const p = model.worldPose(model.entities.get(vase)!); return [`n.vase`, { id: 'n.vase', kind: 'eden:vase', origin: vase, parent: 'root', pos: [x, p.y, p.z].map((v) => Math.round(v * 1e6)), rot: [Q, 0, 0, 0], slot: null } as unknown as NodeRec] as const; };
  let vaseX = 12, nodes = world(today).set(...stands(12)), looking = true, seq = 10;
  const log: unknown[] = [], was = world(then).set(...stands(12)), from = { changes: [], parts: { recorded: { nodesAt: () => was.values(), hasSamples: () => false } } } as unknown as PastWindow;
  const past = new ThingsPast(() => nodes, () => ({ stateOf: (n: NodeRec) => ({ open: n.fields?.[6] === 1 }) }) as never);
  t.mock.method(Date, 'now', () => now);
  const L = layer as unknown as ThenHost & { nativeTransportPoses(p: object): void; pastThings(o: object, upTo: number): void; applyEdge(m: never[], tick: number): void };
  /** How far each door that is seen is turned; NaN: no door is seen there. */
  const seen = () => {
    const at = new Map<number, number>();
    layer.group.traverse((o) => {
      if (o.userData.role !== 'door') return;
      for (let p: THREE.Object3D | null = o; p; p = p.parent) if (!p.visible) return;
      at.set(Math.round(new THREE.Vector3().setFromMatrixPosition(o.matrixWorld).x / 3), Math.abs(new THREE.Euler().setFromQuaternion(new THREE.Quaternion().setFromRotationMatrix(o.matrixWorld), 'YXZ').y));
    });
    return [0, 1, 2].map((k) => (at.has(k) ? +at.get(k)!.toFixed(2) : NaN));
  };
  /** `n` pictures of the page, and all that was seen in them. */
  const run = (n: number) => Array.from({ length: n }, () => {
    L.nativeTransportPoses({}); L.pastThings(past.at(looking ? THEN * 1e5 : null, L, looking ? from : null, {}, {}, () => now), past.upTo);
    L.applyEdge(log as never[], looking ? THEN : TICK + 1); frames(1);
    return seen();
  });
  /** What the world says of its doors today, as world-state.ts puts it into a change. */
  const says = (open: boolean[]) => {
    nodes = world(open).set(...stands(vaseX));
    log.push({ type: 'edge', kind: 'world-diff', seq: ++seq, at: now, tick: TICK, by: 'engine', diff: { upserts: ids.map((id, k) => { const e = model.entities.get(id)!; return { ...e, state: { ...e.state, open: open[k] } }; }), removes: [], defs: [], tiles: [] } });
  };
  /** The vase is moved today, and where it is seen. */
  const moves = (x: number) => { const e = model.entities.get(vase)!; vaseX = x; nodes = new Map(nodes).set(...stands(x)); log.push({ type: 'edge', kind: 'world-diff', seq: ++seq, at: now, tick: TICK, by: 'engine', diff: { upserts: [{ ...e, p: [x, e.p![1], e.p![2]].slice(0, e.p!.length) }], removes: [], defs: [], tiles: [] } }); };
  const vaseAt = () => +inner.drawn.get(vase)!.obj.position.x.toFixed(2);
  return { run, seen, says, moves, vaseAt, back: () => { looking = false; } };
}
const OPEN = 1.51;

for (const late of [0, 5, 100]) test(`the first word on the doors comes ${late} pictures late: each is drawn as it was then`, async (t) => {
  // open then and now; shut then, open today; open then, shut today
  const w = await page(t, [true, false, true], [true, true, false]);
  w.run(late); w.says([true, true, false]); w.run(100);
  assert.deepEqual(w.seen(), [OPEN, 0, OPEN]);
  w.back(); w.run(100);
  assert.deepEqual(w.seen(), [OPEN, OPEN, 0], 'and back in the present as it is today');
});

test('a door opened, and one shut, today while somebody looks back are not seen in their picture', async (t) => {
  const w = await page(t, [false, true, false], [false, true, false]);
  w.says([false, true, false]); w.run(100); assert.deepEqual(w.seen(), [0, OPEN, 0]);
  w.says([true, false, false]);
  for (const s of w.run(100)) assert.deepEqual(s, [0, OPEN, 0]);
  w.back(); w.run(100); assert.deepEqual(w.seen(), [OPEN, 0, 0]);
});

test('a vase moved today while somebody looks back stays where it stood then, and the doors after it still get their word', async (t) => {
  const w = await page(t, [true, false, false], [true, false, false]);
  w.run(60); w.moves(20); w.run(60); w.says([true, false, false]); w.run(100);
  assert.deepEqual([w.vaseAt(), w.seen()], [12, [OPEN, 0, 0]]);
  w.back(); w.run(200); assert.equal(w.vaseAt(), 20);
});
