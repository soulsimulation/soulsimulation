// The page's real 200 ms step, log and scene layer. A fixed stream gives the layer time to settle.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { readFileSync } from 'node:fs';
import { WorldModel, coreLibrary, type Entity } from '@souls/world-compiler';
import { CreatorKinds } from './creator-kinds.ts';
import { CarriedParts } from './take-parts.ts';
import { WorldState, EdgeLog, setKindFields, type WorldDiff, type LayerLike } from './world-state.ts';
import { wireHands } from './picture-hands.ts';
import { setHandStep } from './hand-step.ts';
import { SceneFromStream } from './source/stream-scene.ts';
import type { NodeRec } from './source/source.ts';
import { ThingsPast, type PastWindow } from './things-then.ts';

const entry = JSON.parse(readFileSync(new URL('../../../../content/kinds/garden/planter.json', import.meta.url), 'utf8'));
const id = 'e_abcd1234', def = 'core-planter-box@1';
const palette = { wood: '#8a6040', rim: '#6e4a30', leaf: '#4f7f3a', leaf2: '#5f9142' };
const root: NodeRec = { id: 'w', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], slot: null, at: null };
const ground: NodeRec = { ...root, id: 'g', kind: 'eden:ground@1', parent: root.id, origin: 'ground' };
const bed: NodeRec = { ...root, id: 't.1', parent: ground.id, kind: 'eden:planter_box@1220abcd', origin: id, def, params: palette,
  pos: [68_000_000, 0, 34_100_000], fields: { 27: entry.kind, 29: 'eden:bare' } };
const nodes = (n: NodeRec) => [root, ground, n];

async function page(mode: string, late: boolean) {
  (globalThis as { location?: unknown }).location ??= new URL('https://offline.invalid/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('../WorldEntityLayer.ts').finally(() => hook.deregister());
  await import('../gen-mesh/kit.mesh.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'growth' }); model.library = coreLibrary();
  const layer = new WorldEntityLayer(p => p);
  Object.assign(layer, { model, seq: 1, fromStream: mode === 'stream', now: 1000, signal: new AbortController().signal });
  layer.active = true;
  const ws = new WorldState(), kinds = new CreatorKinds(), parts = new CarriedParts(kinds), log = new EdgeLog();
  const step = wireHands(parts, ws, kinds, log, () => []);
  SceneFromStream.of('sample', ws);
  setKindFields({ [entry.kind]: { stage: [29, 'enum', 'bare', entry.state.stage.values], tray: [32, 'int', 1], weeds: [33, 'bool', 1], compost: [34, 'int', 0] } });
  const channels: ((event: MessageEvent) => void)[] = [];
  const reader = { addEventListener(_: string, f: (event: MessageEvent) => void) { channels.push(f); } };
  kinds.watch(ws.watch(parts.watch(reader as never)) as never);
  const send = (data: unknown) => channels.forEach(f => f({ data } as MessageEvent));
  const first = { ...bed, def: mode === 'alias' ? 'core/planter-box@1' : bed.def };
  const original: Entity = { id, def, in: { parent: 'world' }, by: 'v2', born: 0, v: 1, p: [68, 0, 34.1], r: 0,
    params: mode === 'drift' ? { ...palette, leaf: '#000000' } : palette };
  const firstCopy = structuredClone(first), keep = structuredClone(original);
  layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: 2, by: 'engine', handed: [id], diff: { upserts: [original], removes: [], defs: [], tiles: [] } } as never]);
  send({ t: 'snapshot', s: { nodes: nodes(first), removed: [] } });
  const attach = () => kinds.addFollows({ [entry.kind]: entry });
  if (!late) attach();
  let at = 0;
  const live = layer as unknown as LayerLike;
  const drawnGrowth = () => layer['drawn'].get(id)?.obj.userData.lookGrowth ?? null;
  const frame = () => {
    const edges = step(live, at * 1000, at, [], false) as WorldDiff[];
    at += 200;
    const pending = edges.filter(d => d.seq > Number(live.seq));
    layer.applyEdge(edges as never, at / 50);
    const e = model.entities.get(id)!;
    assert.equal(layer.stats.lastError ?? '', '');
    assert.deepEqual([e.id, e.p, e.r, e.in], [id, original.p, original.r, original.in]);
    assert.deepEqual(original, keep);
    return { updates: pending.length, ref: e.def, marker: drawnGrowth(), stage: e.state?.stage ?? null, drawn: layer.draws(id) };
  };
  if (late) { for (let i = 0; i < 6; i++) frame(); attach(); }
  const frames = () => Array.from({ length: 20 }, frame);
  const bare = frames();
  const bloom = { ...first, fields: { ...first.fields, 29: 'eden:flowering' } };
  send({ t: 'part', p: { nodes: [bloom], removed: [], samples: [], from: 2e6, to: 3e6, number: 1 } });
  const flower = frames();
  const past = new ThingsPast(() => new Map(nodes(bloom).map(n => [n.id, n])), () => kinds);
  const from = { changes: [3e6], parts: { recorded: {
    *nodesAt(us: number) { yield* nodes(us < 3e6 ? first : bloom); }, hasSamples: () => false,
  } } } as unknown as PastWindow;
  const seeks = [2e6, 4e6, 2e6, 4e6].map(us => {
    const replay = past.at(us, layer, from, {}, {}, () => at);
    const then = replay[id + '@then'];
    return [(then?.e ?? model.entities.get(id))?.state?.stage ?? null,
      then ? then.made?.object.children[0]?.userData.lookGrowth ?? null : drawnGrowth()];
  });
  past.at(null, layer, null);
  assert.deepEqual(first, firstCopy);
  const back = frames();
  const summary = (a: typeof bare) => ({ updates: a.reduce((sum, f) => sum + f.updates, 0), tail: a.slice(-10).filter(f => f.updates).length,
    switches: a.filter((f, i) => i && a[i - 1].ref !== f.ref).length, shown: a.filter(f => f.drawn).length, last: a.at(-1)?.stage, marker: a.at(-1)?.marker });
  const custom = { ...bloom, params: { ...palette, leaf: '#114466' } };
  const update = (n: NodeRec) => {
    send({ t: 'part', p: { nodes: [n], removed: [], samples: [], from: at * 1000 - 2e5, to: at * 1000, number: at / 200 } });
    return summary(frames());
  };
  const paint = update(custom), painted = model.entities.get(id)!;
  const undo = update(bloom);
  const other = update({ ...bloom, def: 'core-flower-pot@1', params: undefined }), changed = model.entities.get(id)!;
  const restored = update(bloom);
  const report = { mode, late, bare: summary(bare), flower: summary(flower), seeks, back: summary(back), paint, undo, other, restored };
  console.log(JSON.stringify(report));
  assert.deepEqual([report.bare.tail, report.flower.tail, report.back.tail], [0, 0, 0], 'no recurring updates');
  assert.deepEqual([report.bare.last, report.flower.last, report.back.last], ['bare', 'flowering', 'flowering']);
  assert.deepEqual(seeks, [['bare', null], ['flowering', 3000], ['bare', null], ['flowering', 3000]]);
  assert.deepEqual([report.bare.marker, report.flower.marker, report.back.marker, paint.marker, undo.marker], [null, 3000, 3000, null, 3000]);
  assert.equal(changed.def, 'core-flower-pot@1');
  assert.deepEqual([other.tail, restored.tail, other.marker, restored.marker], [0, 0, null, 3000]);
  assert.equal(painted.params?.leaf, '#114466');
  assert.ok(painted.def === def || painted.def === 'core/planter-box@1');
  assert.deepEqual([paint.tail, undo.tail, undo.last], [0, 0, 'flowering']);
}
for (const mode of ['stream', 'aligned', 'drift', 'alias']) for (const late of [false, true]) {
  test('growth projection settles and survives replay, ' + mode + (late ? ', late entry' : ''), async () => {
    try { await page(mode, late); } finally { setHandStep(null); }
  });
}
