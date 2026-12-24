// What a part of the live stream costs the page, through EVERY listener the page has on it and not the bridge alone
// (part.mjs): the reader's message read back from its bytes, the camera's facts, the carried parts, the world's state,
// the creators' kinds, the first scene, then the bridge, and last the page's look at the new list of chunks. In Node.
//   node --import=./tools/test-harness/web-loader.mjs tools/bench/page-part/watched.mjs [--souls 50,200] [--seconds 60]
//     [--parts <recording>]
// Made-up walkers over the committed Eden, two parts a second, a place every 0.2 s, and each part carries every walker's
// record, as the reader's worker posts it. `--parts`: a recorded stream instead (v8.serialize of [snapshot, part, …]).
import { readFileSync } from 'node:fs';
import { deserialize, serialize } from 'node:v8';

const opt = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const code = (f) => import(new URL(`../../../apps/web/src/${f}`, import.meta.url));
const { sampleTake } = await import('../../../mars/viewer/engine/take/replay.ts');
const [{ V2Bridge }, { seededLooksReady }, { edenModel, edenNodes, contentKinds }, { CreatorKinds }, { WorldState, setKindFields }, { CarriedParts }, { entryLooks, SceneFromStream }, { WorldFacts }, { forMap }, { loadOf, setCarryPage, setNativeBodyEntities }, { validChunks }] = await Promise.all(
  ['v2-engine/bridge.ts', 'v2-engine/take-bodies.ts', 'v2-engine/step-stretch.ts', 'v2-engine/creator-kinds.ts', 'v2-engine/world-state.ts', 'v2-engine/take-parts.ts', 'v2-engine/source/stream-scene.ts', 'camera/world-facts.ts', 'camera/space-map/client.ts', 'v2-engine/carry-page.ts', 'WorldGeometry.ts'].map(code));
await seededLooksReady();
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, STEP = 200_000, WARM = 20, seconds = +opt('--seconds', 60), content = contentKinds(), enc = new TextEncoder();
setKindFields(content.state);

/** The stream as messages: a snapshot, then a part each half second in which every Soul walks its own lane. */
function madeUp(souls) {
  const ids = Array.from({ length: souls }, (_, i) => `b.${i + 1}`);
  // up and down a lane of its own at 1.2 m a second, turning after 5 to 12 s: µm at world time t
  const at = (i, t) => { const leg = (5 + i % 8) * 1_000_000, k = Math.floor((t - T0) / leg), u = (t - T0) % leg; return [Math.round((k % 2 ? leg - u : u) * 1.2), 0, i * 1_500_000]; };
  const way = (i, t) => (Math.floor((t - T0) / ((5 + i % 8) * 1_000_000)) % 2 ? [0, 0, Q, 0] : [Q, 0, 0, 0]);
  const body = (id, i, t) => ({ id, kind: 'souls:body@1', parent: 'w.0', slot: null, pos: at(i, t), rot: way(i, t), at: t, soul: `soul-abc-${i + 1}`, name: `Soul ${i + 1}`, description: null });
  const out = [{ t: 'snapshot', s: { nodes: [...edenNodes(edenModel()), ...ids.map((id, i) => body(id, i, T0))], removed: [] } }];
  for (let n = 0; n < seconds * 2; n++) {
    const from = T0 + n * PART, to = from + PART, times = [];
    for (let t = Math.ceil(from / STEP) * STEP; t < to; t += STEP) times.push(t);
    out.push({ t: 'part', p: { number: n, from, to, hash: null, removed: [], carryChanges: [], nodes: ids.map((id, i) => body(id, i, times.at(-1))), samples: ids.flatMap((id, i) => times.map((t) => [id, 'w.0', null, t, ...at(i, t)])) } });
  }
  return out;
}

/** One picture's reading of the recording at its moment (`sampleTake`): ms, and how much of it is the copy of each body's state. */
function pictures(chunks) {
  const take = chunks.at(-2).take, end = take.ticks * take.dt, own = globalThis.structuredClone, run = () => { const all = []; for (let k = 0; k < 400; k++) { const t = performance.now(); sampleTake(take, (k % 50) / 50 * end); if (k >= 100) all.push(performance.now() - t); } all.sort((x, y) => x - y); return +all[all.length >> 1].toFixed(2); };
  const whole = run(); let copies = 0, size = 0; globalThis.structuredClone = (x) => { copies++; if (copies < 400) size += JSON.stringify(x).length; return x; }; const without = run(); globalThis.structuredClone = own;
  return { 'a picture reads, ms': whole, 'without the copies, ms': without, 'copies a picture': copies / 400, 'bytes a copy': Math.round(size / 399) };
}
function play(messages, label) {
  const bytes = messages.map((m) => serialize(m)), ms = {}, all = [];
  let measured = false;
  const timed = (name, f) => { const t = performance.now(); try { return f(); } finally { if (measured) ms[name] = (ms[name] ?? 0) + performance.now() - t; } };
  const kinds = new CreatorKinds(), world = new WorldState(), parts = new CarriedParts(kinds, entryLooks(content.bounds)), scene = new SceneFromStream('bench', (held) => world.knows(held)), facts = new WorldFacts();
  setCarryPage(parts); parts.addLooks(new Map(Object.entries(content.looks).map(([k, e]) => [k, enc.encode(JSON.stringify(e))]))); kinds.addFollows(content.looks);
  const listeners = [
    ['camera facts', (m) => { if (m.t === 'snapshot') facts.snapshot(m.s); else facts.part(m.p); }], ['camera map', (m) => forMap(m)],
    ['carried parts', (m) => parts.receive(m)], ['world state', (m) => world.receive(m)],
    ['creator kinds', (m) => (m.t === 'part' ? kinds.apply(m.p.nodes, m.p.removed.filter((id) => !kinds.keeps(id))) : kinds.apply(m.s.nodes, m.s.removed))], ['first scene', (m) => scene.receive(m)]];
  const b = new V2Bridge({ rulesVersion: 'bench/1' }); b.loadOf = (body, at) => loadOf(parts.recorded, body, at);
  let seen = 0;
  b.onTakes = () => { setNativeBodyEntities(b.nativeBodies); seen++; };
  bytes.forEach((raw, k) => {
    measured = k > WARM;
    const t = performance.now(), m = timed('message read', () => deserialize(raw));
    for (const [name, f] of listeners) timed(name, () => f(m));
    timed('bridge', () => b.receive(m));
    timed('look at chunks', () => validChunks(b.view.takes.chunks));
    if (measured) all.push(performance.now() - t);
  });
  setCarryPage(null);
  const picture = pictures(b.view.takes.chunks);
  all.sort((x, y) => x - y);
  const n = all.length, r = (v) => +v.toFixed(2);
  return { world: label, parts: n, 'KB a part': r(bytes.slice(WARM + 1).reduce((x, y) => x + y.length, 0) / n / 1024), 'mean ms': r(all.reduce((x, y) => x + y, 0) / n), 'middle ms': r(all[n >> 1]), 'p95 ms': r(all[Math.floor(n * 0.95)]), ...Object.fromEntries(Object.entries(ms).map(([k, v]) => [k, r(v / n)])), chunks: b.view.takes.chunks.length, lists: seen, ...picture };
}
const recording = opt('--parts', ''), rows = recording ? [play(deserialize(readFileSync(recording)), 'recorded')] : opt('--souls', '50,200').split(',').map((n) => play(madeUp(+n), `${n} Souls`));
for (const row of rows) console.log(JSON.stringify(row));
