// What the page's 200 ms step costs (picture-hands.ts `wireHands`), part by part, in Node: a stretch of Eden with 12, 50
// and 200 Souls (step-stretch.ts) goes through the page's own pieces, and each part's time a step is printed; `a hand` is what a frame pays when something is taken or set down on it.
//   node --import=./tools/test-harness/web-loader.mjs tools/bench/page-step/step.mjs [--souls 12,50,200] [--seconds 30]
//     [--code <another checkout's apps/web/src/v2-engine>]
// `--code` times that copy of the code on the same stretch: run once for each and compare `answer`, which is a hash of
// every diff the step made, in order. A real page's number is another matter: tools/bench/capacity/page.
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const opt = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const HERE = new URL('../../../apps/web/src/v2-engine/', import.meta.url), CODE = opt('--code', '') ? pathToFileURL(`${resolve(opt('--code', ''))}/`) : HERE;
const { edenModel, contentKinds, stretch, plainLayer } = await import(new URL('step-stretch.ts', HERE));
const [{ CreatorKinds }, { WorldState, EdgeLog, setKindFields }, { CarriedParts }, { wireHands }, { entryLooks }, { handStep, setHandStep }] = await Promise.all(
  ['creator-kinds.ts', 'world-state.ts', 'take-parts.ts', 'picture-hands.ts', 'source/stream-scene.ts', 'hand-step.ts'].map((f) => import(new URL(f, CODE))));
const seconds = +opt('--seconds', 30), content = contentKinds(), enc = new TextEncoder();
setKindFields(content.state);

function play(souls) {
  const s = stretch(edenModel(), souls, seconds), layer = plainLayer(edenModel());
  const kinds = new CreatorKinds(), world = new WorldState(), parts = new CarriedParts(kinds, entryLooks(content.bounds)), edges = new EdgeLog();
  const step = wireHands(parts, world, kinds, edges, () => []), ms = {}, hands = [], answer = createHash('sha256');
  const timed = (o, name, label) => { const f = o[name].bind(o); o[name] = (...a) => { const t = performance.now(); try { return f(...a); } finally { if (stepping) ms[label] = (ms[label] ?? 0) + performance.now() - t; } }; };
  const read = (m) => { parts.receive(m); world.receive(m); if (m.t === 'part') kinds.apply(m.p.nodes, m.p.removed.filter((id) => !kinds.keeps(id))); else kinds.apply(m.s.nodes, m.s.removed); };
  read({ t: 'snapshot', s: s.first });
  parts.addLooks(new Map(Object.entries(content.looks).map(([k, e]) => [k, enc.encode(JSON.stringify(e))]))); kinds.addFollows(content.looks);
  const from = s.parts[0].from, said = [], all = [];
  let steps = 0, diffs = 0, changed = 0, stepping = false;
  const tick = (t, measured) => {
    stepping = measured;
    const at = performance.now(), log = step(layer, t, Math.round(t / 1000), said, false);
    stepping = false;
    if (measured) { all.push(performance.now() - at); steps++; }
    const before = layer.seq;
    // the layer asks for what is in a hand on the frame, then takes the log
    for (const again of [false, true]) {
      const h = performance.now(), due = handStep(layer, t / 50_000, again);
      if (measured && due.length) hands.push(performance.now() - h);
      for (const d of due) { answer.update(JSON.stringify(d)); layer.put(d, layer.seq); } if (!again) layer.take(log);
    }
    for (const d of log) if (d.seq > before) { answer.update(JSON.stringify(d)); diffs++; changed += d.diff.upserts.length + d.diff.removes.length; }
  };
  for (let i = 0; i < 5; i++) tick(from, false); // the page has opened: the first diffs are drawn
  timed(parts, 'frames', 'parts.frames'); timed(world, 'frames', 'world.frames'); timed(world, 'next', 'world.next'); timed(kinds, 'apply', 'kinds.apply'); timed(kinds, 'next', 'kinds.next');
  s.parts.forEach((p, k) => {
    read({ t: 'part', p });
    if (k >= 2) for (let i = 0; i < 5; i++) tick(from + (k - 1) * 1e6 + i * 2e5, true);
  });
  setHandStep(null); all.sort((a, b) => a - b);
  const each = Object.fromEntries(Object.entries(ms).map(([k, v]) => [k, +(v / steps).toFixed(3)]));
  return { souls, nodes: s.first.nodes.length, things: layer.model.entities.size, steps, diffs, changed, 'ms a step': +(all.reduce((a, b) => a + b, 0) / steps).toFixed(3), half: +all[steps >> 1].toFixed(3), most: +all.at(-1).toFixed(2), ...each, 'a hand': +(hands.reduce((a, b) => a + b, 0) / (hands.length || 1)).toFixed(2), answer: answer.digest('hex').slice(0, 16) };
}
play(12); // warm
console.table(opt('--souls', '12,50,200').split(',').map((n) => play(+n)));
