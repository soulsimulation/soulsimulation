// The page's reading of the same minutes told both ways: the same ground at each moment, and the one that was dug.
import { readFileSync, readdirSync } from 'node:fs';
const root = process.cwd(), dir = process.argv[2];
const { decode } = await import(`${root}/apps/web/src/v2-engine/source/profile.ts`);
const { GroundSender, GroundPast, groundsOf, changed } = await import(`${root}/apps/web/src/v2-engine/ground-versions.ts`);
const { groundTime } = await import(`${root}/apps/web/src/v2-engine/ground-time.ts`);
const files = readdirSync(dir), tales = files.filter((f) => f.endsWith('.json')).map((f) => f.slice(0, -5));
let moments = 0, wrong = [], some = 0, tiles = { new: 0, old: 0 }, apart = 0, ignored = 0, jumps = 0;
const upOf = (h) => { const o = {}; for (const [k, v] of h) o[k] = Math.round(v[0] * 1000); return o; };
const sameAs = (a, b) => { const k = Object.keys(a); return k.length === Object.keys(b).length && k.every((x) => a[x] === b[x]); };
let seed = 7; const chance = (n) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
for (const tale of tales) {
  const done = JSON.parse(readFileSync(`${dir}/${tale}.json`)), late = tale.startsWith('late');
  const parts = files.filter((f) => f.startsWith(`${tale}-`) && f.endsWith('-new.cbor')).map((f) => f.slice(0, -9));
  const page = { new: [new GroundSender(), new GroundPast()], old: [new GroundSender(), new GroundPast()] };
  // the present ground is another than any of the past's, then the last one
  groundTime.now = null;
  // forwards, then anywhere: each bundle is told against the last one the worker sent
  const order = [...parts, ...Array.from({ length: 6 }, () => parts[chance(parts.length)])];
  for (const [n, part] of order.entries()) {
    const span = {}; if (n) jumps++;
    let said;
    for (const tag of ['new', 'old']) {
      const t = decode(new Uint8Array(readFileSync(`${dir}/${part}-${tag}.cbor`)));
      // the test's land is a room: the page looks for a ground
      for (const nodes of [t.get(2), ...t.get(3).map((m) => m.get(2))]) for (const n of nodes) if (n.get(6)?.has?.(25)) n.set(2, 'eden:ground@1');
      if (tag === 'new') { said = t; for (const m of t.get(3)) for (const [, f] of m.get(4) ?? []) if (Number(f) === 25) some++; else ignored++; }
      const [sender, past] = page[tag], news = sender.news(groundsOf(t));
      for (const s of news?.steps ?? []) tiles[tag] += s.tiles.length;
      span[tag] = past.told(news);
    }
    if (!span.new !== !span.old) { wrong.push(`${part}: one says nothing`); continue; }
    if (!span.new) continue;
    const from = Number(said.get(1)), to = Number(said.get(6));
    const at = (s, us) => upOf(changed(s.base, s.steps.filter((x) => x.at <= us).flatMap((x) => x.tiles)));
    const times = [...new Set([from, to, ...span.new.steps.map((s) => s.at), ...span.old.steps.map((s) => s.at)])];
    for (const us of times) {
      moments++; const a = at(span.new, us), b = at(span.old, us);
      if (!sameAs(a, b)) { apart++; wrong.push(`${part} at ${us}: the two differ`); continue; }
      if (late) continue;
      const d = done.filter((x) => x[0] <= us).at(-1);
      if (d && us < to && !sameAs(a, d[1])) wrong.push(`${part} at ${us}: not the ground that was dug`);
    }
  }
}
console.log(`RD page: ${tales.length} tales, ${moments} moments, ${jumps} bundles after another; ${some} moments told by rows, ${ignored} by another field's rows; tiles sent ${tiles.new} and the old way ${tiles.old}; the two differ at ${apart}; wrong ${wrong.length}: ${wrong.slice(0, 6).join('; ')}`);
if (wrong.length || !some || !moments) process.exit(1);
