// TRIAL, never merged: every committed template walked by the engine before and after; what differs is printed.
import { mkdirSync, writeFileSync } from 'node:fs';
import { templates, factsOf, walk, compare, METRICS, ROOT } from '../../v2/tools/walk-gate/walk.mjs';
const out = '/tmp/late/walk'; mkdirSync(out, { recursive: true }); let bad = 0;
for (const t of templates()) {
  let f; try { f = factsOf(t, out); } catch (e) { bad = 1; console.log(`WALK ${t.name}: no facts, ${String(e).slice(0, 200)}`); continue; }
  const r = {}, ms = {};
  for (const w of ['old', 'new', 'old', 'new']) { const s = Date.now(); r[w] = walk(`/tmp/walk-gate.${w}`, t.name, f, t.entry, ROOT); (ms[w] ??= []).push(Date.now() - s); }
  const n = (x, m) => Array.isArray(x[m]) ? x[m].length : x[m], key = JSON.stringify, diff = [];
  for (const m of Object.keys(r.new.report)) {
    const [a, b] = [r.old.report[m], r.new.report[m]]; if (key(a) === key(b)) continue;
    if (Array.isArray(a) && Array.isArray(b)) { const A = new Set(a.map(key)), B = new Set(b.map(key)); diff.push(`${m} ${a.length} -> ${b.length}; gone ${a.filter((i) => !B.has(key(i))).slice(0, 6).map(key).join(' ')}; come ${b.filter((i) => !A.has(key(i))).slice(0, 6).map(key).join(' ')}`); }
    else diff.push(`${m} ${key(a)?.slice(0, 200)} -> ${key(b)?.slice(0, 200)}`);
  }
  if (diff.length) bad = 1;
  console.log(`WALK ${t.name}: ${METRICS.map((m) => `${m} ${n(r.old.report, m) ?? '-'}/${n(r.new.report, m) ?? '-'}`).join(', ')} | ms old ${ms.old} new ${ms.new}${diff.length ? ' | DIFFERS ' + diff.join(' || ') : ' | the same report'}`);
}
process.exitCode = bad;
