// both.mjs <repository> <out>: each template walked by both programs on the same facts; per template the totals before
// and after, and each name that is new in any list of the report.
import { writeFileSync, mkdirSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const [root, out] = process.argv.slice(2);
const w = await import(pathToFileURL(`${root}/v2/tools/walk-gate/walk.mjs`));
const first = ['mars-bombay-beach', 'mars-two', 'unified-mars-live-proof-20261027', 'mars-camp', 'littlemartians-two', 'littlemartians-garden'];
const rank = (n) => (first.indexOf(n) + 1 || 99);
const list = w.templates(root).sort((a, b) => rank(a.name) - rank(b.name));
console.log(`templates ${list.length}: ${list.map((t) => t.name).join(', ')}`);
mkdirSync(`${out}/facts`, { recursive: true });
let worse = 0, failed = 0;
for (const t of list) {
  const t0 = Date.now();
  try {
    const facts = w.factsOf(t, `${out}/facts`, root), r = {};
    for (const side of ['main', 'new']) { r[side] = w.walk(`${out}/walk-gate-${side}`, t.name, facts, t.entry, root); writeFileSync(`${out}/${t.name}.${side}.json`, r[side].text); }
    const a = r.main.report, b = r.new.report, news = [], gone = [];
    for (const m of w.METRICS) {
      const was = new Set((a[m] ?? []).map((i) => JSON.stringify(i))), now = new Set((b[m] ?? []).map((i) => JSON.stringify(i)));
      for (const i of now) if (!was.has(i)) news.push(`${m} ${i}`);
      for (const i of was) if (!now.has(i)) gone.push(`${m} ${i}`);
    }
    worse += news.length;
    console.log(`RESULT ${t.name}: ${w.METRICS.map((m) => `${m} ${a.totals[m] ?? 0} -> ${b.totals[m] ?? 0}`).join(', ')}; new ${news.length}, gone ${gone.length}; reports ${r.main.text === r.new.text ? 'the same to the byte' : 'DIFFER'} (${Math.round((Date.now() - t0) / 1000)} s)`);
    for (const n of news) console.log(`  NEW ${n}`);
    for (const n of gone) console.log(`  GONE ${n}`);
  } catch (e) { failed++; console.log(`RESULT ${t.name}: NOT WALKED: ${String(e.message ?? e).slice(0, 600)}`); }
}
console.log(`DONE new ${worse}, not walked ${failed}`);
process.exit(worse || failed ? 1 : 0);
