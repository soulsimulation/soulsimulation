// Trial only (#8092): the ticks and the first answers during a change of generation, by the way it was made.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
const dir = process.argv[2], log = readFileSync(join(dir, 'world.log'), 'utf8').split('\n');
const q = (v, p) => { const s = [...v].sort((a, b) => a - b); return s.length ? s[Math.min(s.length - 1, Math.floor(s.length * p))] : NaN; };
const f = (v, d = 1) => `n ${v.length} mean ${(v.reduce((a, b) => a + b, 0) / (v.length || 1)).toFixed(d)} p50 ${q(v, 0.5)?.toFixed(d)} p95 ${q(v, 0.95)?.toFixed(d)} max ${q(v, 1)?.toFixed(d)}`;
const turns = [], ticks = [];
for (const l of log) {
  let m;
  if ((m = /^laps rollover (\w+) at=(\d+) (.*)$/.exec(l))) turns.push({ arm: m[1], at: Number(m[2]), v: Object.fromEntries([...m[3].matchAll(/([\w-]+)=([\d.]+)/g)].map((x) => [x[1], Number(x[2])])) });
  else if ((m = /^trial-tick (\d+) (-?\d+)$/.exec(l))) ticks.push([Number(m[1]), Number(m[2]) / 1000]);
}
const acts = (() => { try { return readFileSync(join(dir, 'acts.txt'), 'utf8'); } catch (e) { console.log('no acts:', e.message); return ''; } })().split('\n').flatMap((l) => { const m = /^first \d+ \d+ (\d+) (\d+) /.exec(l); return m ? [[Number(m[1]), Number(m[2])]] : []; });
turns.shift();   // the first is made while the world starts
const from = turns[0].at - 2000, to = turns.at(-1).at + 2000, busy = turns.map((t) => [t.at, t.at + t.v.ALL]);
const spare = ([a, b]) => busy.every(([x, y]) => b < x - 100 || a > y + 100);
console.log('quiet ticks late, ms:', f(ticks.filter(([t]) => t > from && t < to && spare([t, t])).map((x) => x[1]), 2));
console.log('quiet first answers, ms:', f(acts.filter((a) => a[0] > from && a[1] < to && spare(a)).map(([a, b]) => b - a)));
for (const arm of ['main', 'none', 'one']) {
  const mine = turns.filter((t) => t.arm === arm), at = (t) => [t.at, t.at + (arm === 'four' ? t.v.MAKE : t.v.ALL)];
  const col = (k) => mine.map((t) => t.v[k]).filter((x) => x !== undefined);
  console.log(`${arm}: ${mine.length} changes; ` + ['ALL', 'MAKE', 'words', 'baseline', 'digest', 'tree', 'seed', 'put-seed', 'go-on'].filter((k) => col(k).length).map((k) => `${k} ${q(col(k), 0.5).toFixed(0)} (${Math.min(...col(k)).toFixed(0)}-${Math.max(...col(k)).toFixed(0)})`).join('; '));
  console.log('   ticks late:', f(ticks.filter(([t]) => mine.some((m) => { const [a, b] = at(m); return t >= a && t <= b + 5; })).map((x) => x[1]), 2));
  console.log('   first answers:', f(acts.filter(([a, b]) => mine.some((m) => { const [x, y] = at(m); return a <= y && b >= x; })).map(([a, b]) => b - a)));
}
