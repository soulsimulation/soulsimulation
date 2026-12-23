// Trial only, never merged (#6499): one joined build with the released client and fake minds, watched on the public
// stream: who holds what from when to when, how long each stands with nothing in hand, how near two bodies come.
//   node watch-build.mjs <plan kind>
import { rehearseLocal } from '../../../tools/playtest/rack-bay/site.mjs';
import { streamViewer, closeViewers } from '../../../tools/playtest/observer/new-engine/stream.mjs';
import { RecordedCarry } from '../../../apps/web/src/v2-engine/recorded-carry.ts';
const plan = process.argv[2], STEP = 100_000, plain = k => String(k ?? '').split('@')[0];
const seen = new Map(), loads = new Map(), rec = new RecordedCarry(); let t0 = null, last = null, viewer, faults = 0;
const marks = {};
const sample = to => {
  for (let t = last ?? to; t <= to; t += STEP) {
    last = t + STEP; t0 ??= t;
    const holds = new Map();
    for (const o of rec.observations(t)) {
      if (o.grips.phase === 'souls:released' || o.grips.untilUs !== undefined && t >= o.grips.untilUs) continue;
      for (const h of o.grips.holds) holds.set(h.body, o.grips.load);
      if (!loads.has(o.grips.load)) loads.set(o.grips.load, `${plain(rec.nodeAt(o.grips.load, t)?.kind)}#${loads.size + 1}`);
    }
    for (const n of rec.nodesAt(t)) {
      if (!n.kind.startsWith('souls:body')) continue;
      const p = rec.pose(n.id, t); if (!p) { faults++; continue; }
      if (!seen.has(n.id)) seen.set(n.id, []);
      seen.get(n.id).push([(t - t0) / 1e6, p.p[0], p.p[2], holds.get(n.id) ?? null]);
    }
  }
};
const now = () => (last - t0) / 1e6;
const result = await rehearseLocal({ plan, onError: e => console.log('error', e.step ?? '', e.code ?? e.name, e.detail ?? '', e.place ?? ''),
  async onReady({ page }) {
    const stream = /"v2Stream"\s*:\s*"([^"]+)"/.exec(await (await fetch(page)).text())?.[1];
    viewer = await streamViewer({ stream: new URL(stream, page).href });
    await viewer.until(v => [...v.nodes.values()].some(n => plain(n.kind) === plan), 60_000);
    rec.receive({ t: 'snapshot', s: { nodes: [...viewer.nodes.values()], removed: [] } });
    const real = globalThis.self.postMessage;
    globalThis.self.postMessage = m => { real(m); try { rec.receive(m); if (m.t === 'part') sample(m.p.to - 1_000_000); } catch (e) { faults++; if (faults < 4) console.log('reader', String(e.message ?? e).slice(0, 200)); } };
    await new Promise(r => setTimeout(r, 4000));
    marks.opened = now();
  },
  async onBuilt() { marks.built = now(); await new Promise(r => setTimeout(r, 8000)); },
  async onLeft() { marks.left = now(); await new Promise(r => setTimeout(r, 6000)); },
});
for (const [crew, h] of rec.grips) {
  const tail = h.slice(-4).map(r => `${((r.at - t0) / 1e6).toFixed(1)} ${r.value.phase}${r.value.untilUs === undefined ? '' : ` until ${((r.value.untilUs - t0) / 1e6).toFixed(1)}`} holds ${r.value.holds.length}`);
  console.log(`crew of ${loads.get(h.at(-1).value.load) ?? 'nothing seen'}: ${tail.join(' | ')}`);
}
console.log('stream says', JSON.stringify((viewer?.errors ?? []).map(e => String(e).replace(/https?:\S+/g, '<address>').slice(0, 160))));
console.log(JSON.stringify(result)); console.log('marks', JSON.stringify(marks), 'reader faults', faults, 'stream errors', viewer?.errors.length);
const bodies = [...seen].sort((a, b) => Number(a[0].split('.').at(-1)) - Number(b[0].split('.').at(-1)));
const name = i => i === 0 ? 'foreman' : `builder ${i}`, f = x => x.toFixed(1);
const held = bodies.flatMap(([, r]) => r.filter(x => x[3]).map(x => x[0])), lift = Math.min(...held), end = Math.max(...held);
console.log(`first hold ${f(lift)} s, last let go ${f(end)} s, all counted from the start of the reading`);
for (const [i, [, r]] of bodies.entries()) {
  const spells = []; let from = null, at = null, still = [0, 0, 0];
  for (const [t, x, z, load] of r) {
    const s = spells.at(-1); if (s && s[2] === load) { s[1] = t; s[3] = [x, z]; } else spells.push([t, t, load, [x, z]]);
    if (t < lift || t > end) continue;
    if (load || !at || Math.hypot(x - at[0], z - at[1]) >= .2) { from = t; at = load ? null : [x, z]; }
    else if (t - from > still[0]) still = [t - from, from, t];
  }
  const e = r.at(-1);
  const step = r.filter(x => x[0] > marks.built && x[0] < marks.built + 8.5 && Math.abs(x[0] * 1 - Math.round(x[0])) < .06).map(x => `${x[1].toFixed(1)},${x[2].toFixed(1)}`);
  console.log(`${name(i)} after the last part, each second: ${step.join(' ')}`);
  console.log(`${name(i)}: ${spells.filter(s => s[2]).map(s => `${loads.get(s[2])} ${f(s[0])}-${f(s[1])} (let go at ${s[3].map(v => v.toFixed(1))})`).join(', ') || 'holds nothing'} | longest stand ${f(still[0])} s (${f(still[1])}-${f(still[2])}) | ends at ${e[1].toFixed(2)},${e[2].toFixed(2)}`);
}
for (let a = 1; a < bodies.length; a++) for (let b = a + 1; b < bodies.length; b++) {
  const B = new Map(bodies[b][1].map(x => [x[0], x])); let near = [9, 0];
  for (const x of bodies[a][1]) { const y = B.get(x[0]); if (!y || x[0] < lift) continue; const d = Math.hypot(x[1] - y[1], x[2] - y[2]); if (d < near[0]) near = [d, x[0]]; }
  console.log(`${name(a)} and ${name(b)}: nearest ${near[0].toFixed(2)} m at ${f(near[1])} s`);
}
closeViewers(); process.exit(result.ok ? 0 : 1);
