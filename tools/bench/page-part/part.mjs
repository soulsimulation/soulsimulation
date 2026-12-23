// What a part of the live stream costs the page (v2-engine/bridge.ts `receive`), in Node: made-up Souls who walk, two
// parts a second, and of that what `bodies()` takes, which gives every body with its look (#9681). Drawing and the
// reader's worker are not in it, and a real page's number is another matter: tools/bench/capacity/page.
//   node --import=./tools/test-harness/web-loader.mjs tools/bench/page-part/part.mjs [--souls 50,200,500] [--seconds 60]
//     [--looks id | own] [--code <another checkout's apps/web/src/v2-engine>]
// `--looks id`: Souls with no look of their own, drawn in one picked from their id; `own`: each with its own. `--code`
// times that copy of the code on the same parts: run once for each and compare `answer`, a hash of every chunk made.
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const opt = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const CODE = opt('--code', '') ? pathToFileURL(`${resolve(opt('--code', ''))}/`) : new URL('../../../apps/web/src/v2-engine/', import.meta.url);
const [{ V2Bridge }, { seededLooksReady }] = await Promise.all(['bridge.ts', 'take-bodies.ts'].map((f) => import(new URL(f, CODE))));
await seededLooksReady();
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, WARM = 20, seconds = +opt('--seconds', 60), looks = opt('--looks', 'id');
if (!['id', 'own'].includes(looks)) throw Error('--looks is id or own');
const own = (i) => (looks === 'own' ? { look: JSON.stringify({ frame: i % 2 ? 'fem' : 'masc', hair: 'bob', skin: `#a0${(0x50 + i % 90).toString(16)}5a` }) } : {});
const node = (id, kind, parent, more) => ({ id, kind, parent, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: T0, ...more });

function play(souls) {
  const b = new V2Bridge({ rulesVersion: 'bench/1' }), times = [], answer = createHash('sha256'), ids = Array.from({ length: souls }, (_, i) => `b.${i + 1}`);
  // each walks up and down a lane of its own, 1.2 m a second, turning after 5 to 12 s: µm at world time t
  const at = (i, t) => { const leg = (5 + i % 8) * 1_000_000, k = Math.floor((t - T0) / leg), u = (t - T0) % leg; return [Math.round((k % 2 ? leg - u : u) * 1.2), 0, i * 1_500_000]; };
  let looking = 0, measured = false, last = null;
  const bodies = b.bodies.bind(b); b.bodies = () => { const t = performance.now(); try { return bodies(); } finally { if (measured) looking += performance.now() - t; } };
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', 'souls:place@1', null, { at: null }), ...ids.map((id, i) => node(id, 'souls:body@1', 'w.0', { soul: `soul-abc-${i + 1}`, name: `Soul ${i + 1}`, pos: at(i, T0), ...own(i) }))], removed: [] } });
  for (let n = 0; n < seconds * 2; n++) {
    const from = T0 + n * PART, samples = ids.flatMap((id, i) => [0, 250_000].map((d) => [id, 'w.0', null, from + d, ...at(i, from + d)]));
    measured = n >= WARM;
    const t = performance.now();
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, nodes: [], removed: [], samples } });
    if (measured) times.push(performance.now() - t);
    const chunk = b.view.takes.chunks.at(-1);
    if (chunk && chunk.fromTick !== last) { last = chunk.fromTick; answer.update(JSON.stringify(chunk)); }
  }
  times.sort((x, y) => x - y);
  const ms = (v) => +v.toFixed(2), mean = times.reduce((x, y) => x + y, 0) / times.length;
  return { souls, looks, parts: times.length, 'mean ms': ms(mean), 'middle ms': ms(times[times.length >> 1]), 'p95 ms': ms(times[Math.floor(times.length * 0.95)]), 'bodies() ms': ms(looking / times.length), answer: answer.digest('hex').slice(0, 16) };
}
console.table(opt('--souls', '50,200,500').split(',').map((n) => play(+n)));
