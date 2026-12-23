// Trial only (#8092): what each change of generation cost in a run: making, writing, the parts beside it, ticks, first answers.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { readTrace } from './split.mjs';
const [dir, name] = process.argv.slice(2), read = (f) => readFileSync(join(dir, f), 'utf8');
const s = JSON.parse(read('split.json')), rows = s.rows, { steps } = readTrace(read('world.log'));
const mean = (v) => v.reduce((a, b) => a + b, 0) / (v.length || 1), q = (v, p) => [...v].sort((a, b) => a - b)[Math.min(v.length - 1, Math.floor(v.length * p))] ?? NaN;
const f = (v) => `mean ${mean(v).toFixed(0)} (${Math.min(...v).toFixed(0)}-${Math.max(...v).toFixed(0)}), over 250: ${v.filter((x) => x > 250).length} of ${v.length}`;
const last = rows.filter((r) => r.generation), first = rows.filter((r, i) => i && rows[i - 1].generation), rest = rows.filter((r, i) => !r.generation && !(i && rows[i - 1].generation));
// a generation's steps, from its first object to its pointer
const turns = [];
for (let i = 1; i < steps.length; i++) if (steps[i].kind === 'object' && steps[i - 1].kind === 'part') { let j = i; while (j < steps.length && steps[j].kind !== 'pointer') j++; if (steps[j]) turns.push({ from: steps[i - 1].handed, made: steps[j].handed, named: steps[j].done, bytes: steps.slice(i, j).reduce((a, x) => a + x.bytes, 0) }); }
const inRun = turns.filter((t) => t.from >= rows[0].end && t.from <= rows.at(-1).end + 1000);
console.log(`${name}: ${rows.length} parts, ${inRun.length} changes; load ${Math.min(...s.load)}-${Math.max(...s.load)}, waits for the disk ${Math.max(...s.io.filter((x) => x != null))} %, for a processor ${Math.max(...s.cpu.filter((x) => x != null))} % at most`);
console.log(`  making: mean ${mean(inRun.map((t) => t.made - t.from)).toFixed(0)} (${Math.min(...inRun.map((t) => t.made - t.from))}-${Math.max(...inRun.map((t) => t.made - t.from))}) ms; then writing until named: mean ${mean(inRun.map((t) => t.named - t.made)).toFixed(0)} (${Math.min(...inRun.map((t) => t.named - t.made))}-${Math.max(...inRun.map((t) => t.named - t.made))}) ms; ${(mean(inRun.map((t) => t.bytes)) / 1e6).toFixed(1)} MB`);
console.log(`  making and writing: mean ${mean(inRun.map((t) => t.named - t.from)).toFixed(0)}, most ${Math.max(...inRun.map((t) => t.named - t.from))} ms; over 500: ${inRun.filter((t) => t.named - t.from > 500).length}`);
console.log(`  late, first parts: ${f(first.map((r) => r.late))}\n  late, last parts: ${f(last.map((r) => r.late))}\n  late, others: ${f(rest.map((r) => r.late))}\n  over 500 in all: ${s.over500}`);
let acts = []; try { acts = read('acts.txt').split('\n').flatMap((l) => { const m = /^first \d+ \d+ (\d+) (\d+) /.exec(l); return m ? [[Number(m[1]), Number(m[2])]] : []; }); } catch (e) { console.log(`  no acts: ${e.message}`); }
const near = (a) => inRun.some((t) => a[0] <= t.made && a[1] >= t.from), ms = (v) => `n ${v.length} p50 ${q(v, 0.5)} p95 ${q(v, 0.95)} most ${Math.max(...v)}`;
if (acts.length) console.log(`  first answers, during a making: ${ms(acts.filter(near).map(([a, b]) => b - a))}; else: ${ms(acts.filter((a) => !near(a)).map(([a, b]) => b - a))} ms`);
const ticks = read('world.log').split('\n').flatMap((l) => { const m = /^trial-tick (\d+) (-?\d+)$/.exec(l); return m ? [[Number(m[1]), Number(m[2]) / 1000]] : []; }).filter((t) => t[0] >= rows[0].end && t[0] <= rows.at(-1).end);
const during = (t) => inRun.some((x) => t[0] >= x.from && t[0] <= x.made + 5), late = (v) => `n ${v.length} mean ${mean(v).toFixed(2)} p95 ${q(v, 0.95).toFixed(2)} most ${Math.max(...v).toFixed(1)}`;
console.log(`  ticks late, during a making: ${late(ticks.filter(during).map((t) => t[1]))}; else: ${late(ticks.filter((t) => !during(t)).map((t) => t[1]))} ms`);
// memory: the most in any second from a second before a making to two seconds after its pointer, over the seconds before it
let mem = []; try { mem = read('memory.txt').trim().split('\n').map((l) => l.split(' ').map(Number)); } catch (e) { console.log(`  no memory: ${e.message}`); }
if (mem.length) {
  const mb = (k) => (k / 1024).toFixed(0), up = turns.filter((t) => t.from > mem[0][0]), of = (t) => { const at = mem.filter((m) => m[0] >= t.from && m[0] <= t.named + 2000), was = mem.filter((m) => m[0] < t.from).at(-1); return [Math.max(...at.map((m) => m[1])), was?.[2] ?? NaN]; };
  const peaks = up.map(of).filter(([a]) => Number.isFinite(a));
  if (peaks.length) console.log(`  memory at its most, MB: at the first change ${mb(peaks[0][0])} (${mb(peaks[0][0] - peaks[0][1])} over the second before); at the ${peaks.length - 1} others mean ${mb(mean(peaks.slice(1).map((p) => p[0])))}, most ${mb(Math.max(...peaks.slice(1).map((p) => p[0])))} (over the second before: mean ${mb(mean(peaks.slice(1).map((p) => p[0] - p[1])))}, most ${mb(Math.max(...peaks.slice(1).map((p) => p[0] - p[1])))}); held at the end ${mb(mem.at(-1)[2])}`);
}
const drops = read('world.log').split('\n').filter((l) => /panick|degraded|the public stream stopped|set aside/.test(l)); console.log(`  the log says nothing wrong: ${!drops.length}${drops.length ? ` ${drops.slice(0, 2).join(' | ').slice(0, 300)}` : ''}`);
