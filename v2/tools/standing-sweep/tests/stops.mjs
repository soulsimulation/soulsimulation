// MEASURE ONLY (#4932): where a car on its way from the camp to the town might be stopped, and where it is to go on to.
// One row each: x z yaw(mdeg) goal-x goal-z name, mm.
import * as L from '../../../../tools/worlds/bombay-beach/layout.mjs';
import { writeFileSync } from 'node:fs';
const EVERY = Number(process.env.EVERY ?? 12), OFF = 1.75;
const way = L.CAR_WAY.map(([x, z]) => [x, z]), there = L.right(way, OFF), back = L.right(way.slice().reverse(), OFF);
const along = (line) => { const out = []; let gone = 0; for (let i = 0; i + 1 < line.length; i++) { const [a, b] = [line[i], line[i + 1]], l = Math.hypot(b[0] - a[0], b[1] - a[1]); out.push({ a, b, from: gone, l }); gone += l; } return { out, all: gone }; };
const at = (w, d) => { const p = w.out.find((q) => d <= q.from + q.l) ?? w.out.at(-1), t = Math.min(1, Math.max(0, (d - p.from) / p.l)); return { p: [p.a[0] + (p.b[0] - p.a[0]) * t, p.a[1] + (p.b[1] - p.a[1]) * t], yaw: Math.atan2(p.b[0] - p.a[0], p.b[1] - p.a[1]) * 180000 / Math.PI }; };
const rows = [], T = along(there), B = along(back), mm = (v) => Math.round(v * 1000);
const X = L.AVENUES.map(([id]) => L.avenueX(id)), Z = L.STREETS.map(([id]) => L.streetZ(id));
let n = 0;
for (let d = 6; d < T.all; d += EVERY) {
  const s = at(T, d);
  const goals = [['on', at(T, Math.min(T.all, d + 600)).p], ['back', at(B, Math.min(B.all, B.all - d + 600)).p]];
  // Into the town, where that is near enough: a crossing of an avenue and a street, a little off its middle.
  const g = [X[(n * 5) % X.length] + 1.75, Z[(n * 3) % Z.length] + 20];
  if (Math.hypot(g[0] - s.p[0], g[1] - s.p[1]) < 1190) goals.push(['town', g]);
  for (const turn of [0, 20000, -20000, 180000]) for (const [name, to] of goals) rows.push([mm(s.p[0]), mm(s.p[1]), Math.round(s.yaw + turn + 720000) % 360000, mm(to[0]), mm(to[1]), name].join(' '));
  n++;
}
writeFileSync(process.argv[2], rows.join('\n') + '\n');
console.log(`${n} stops, ${rows.length} rows, the way ${T.all.toFixed(0)} m`);
