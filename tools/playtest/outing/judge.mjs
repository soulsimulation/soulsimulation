#!/usr/bin/env node
// What happened on an outing (outing.mjs), from the run's own record, never from what an agent said of it.
//   node tools/playtest/outing/judge.mjs <run folder>
// → the times, each stand of the car with who was out of it, how far it left the paved ways, and the verdict:
//   all aboard, over the highway, along Avenue A, at least three stops in the town where all it brought got out, driven on after each, and everyone back in the end.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';
import { inside } from '../../template-clear/clear.mjs';

const near = ([x, z], [ax, az], [bx, bz]) => { const d = [bx - ax, bz - az], l = d[0] ** 2 + d[1] ** 2 || 1, u = Math.max(0, Math.min(1, ((x - ax) * d[0] + (z - az) * d[1]) / l)); return Math.hypot(x - ax - d[0] * u, z - az - d[1] * u); };
const rim = (f, p) => Math.min(...f.map((a, i) => near(p, a, f[(i + 1) % f.length])));
const far = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]), r1 = (v) => Math.round(v * 10) / 10;

/** The ways a car may use, by name, from a world's facts: [{name, floors: [polygon in metres]}]. */
export const waysOf = (facts) => facts.things.filter((t) => /^core-(street|road|track|railway)@/.test(t.def) && t.floors?.length).map((t) => ({ name: t.name, floors: t.floors.map((f) => f.polygon.map(([x, z]) => [x / 1000, z / 1000])) }));

/** `rows`: track.jsonl's, once a second or so ({at, car: [x, z], souls: {name: 'in the car' | [x, z] | 'gone'}}). */
export function judge(rows, ways, { town = [-1985, 440, -1000, 1950], stand = 8 } = {}) {
  rows = rows.filter((r) => r.car);
  const names = Object.keys(rows[0]?.souls ?? {}), out = (r) => names.filter((n) => r.souls[n] !== 'in the car'), inTown = ([x, z]) => x >= town[0] && x <= town[2] && z >= town[1] && z <= town[3];
  const on = (p) => ways.filter((w) => w.floors.some((f) => inside(f, ...p))).map((w) => w.name);
  const aboard = rows.find((r) => !out(r).length) ?? null, route = [], stands = [], offs = [], thrown = [];
  let metres = 0, off = null;
  for (let i = 1, from = 0; i <= rows.length; i++) {
    const a = rows[i - 1], b = rows[i];
    if (b && far(a.car, b.car) < 0.3) continue;
    const q = rows.slice(from, i), s = q.at(-1).at - q[0].at;
    if (s >= stand && aboard && q.at(-1).at > aboard.at) {
      const brought = names.filter((n) => q[0].souls[n] === 'in the car'), left = brought.filter((n) => q.some((r) => r.souls[n] !== 'in the car'));
      stands.push({ at: r1(q[0].at), seconds: Math.round(s), place: q[0].car, on: on(q[0].car), brought, out: left, missing: out(b ?? q.at(-1)), last: !b, town: inTown(q[0].car) });
    }
    from = i;
    if (!b) break;
    metres += far(a.car, b.car);
    const w = on(b.car);
    for (const n of w.length ? w : ['open ground']) if (route.at(-1) !== n && !(route.length > 1 && w.includes(route.at(-1)))) { route.push(n); break; }
    // out while it drives: whoever was in at the row before
    for (const n of names) if (a.souls[n] === 'in the car' && b.souls[n] !== 'in the car' && far(a.car, b.car) > 2) thrown.push({ at: b.at, who: n, place: b.car, now: b.souls[n] });
    const by = w.length ? 0 : Math.min(...ways.flatMap((x) => x.floors.map((f) => rim(f, b.car))));
    if (by > 1) { if (!off || b.at - off.to > 4) offs.push(off = { at: b.at, to: b.at, place: b.car, by: 0 }); off.to = b.at; off.by = Math.max(off.by, r1(by)); }
  }
  // everybody it brought got out there, at once or one after another, and it drove on; whoever stayed is in `missing`, and must be fetched
  const stops = stands.filter((s) => s.town && s.brought.length > 1 && s.out.length === s.brought.length && !s.last);
  const allIn = rows.findLast((r) => !out(r).length)?.at ?? null, lastStop = stops.at(-1);
  const verdict = { aboard: !!aboard, highway: route.includes('highway-111'), avenueA: route.includes('avenue-a'), stops: stops.length, drivenOn: !!lastStop, allBack: !!lastStop && allIn > lastStop.at + lastStop.seconds, stayedBehind: stops.filter((s) => s.missing.length).map((s) => ({ at: s.at, who: s.missing })), thrown: thrown.length };
  return { souls: names, aboardAt: aboard?.at ?? null, firstMoveAt: rows.find((r, i) => i && far(r.car, rows[i - 1].car) > 0.5)?.at ?? null, seconds: r1(rows.at(-1).at - rows[0].at), metres: Math.round(metres), route, stands, offTheWays: offs, thrown, end: rows.at(-1),
    verdict: { ...verdict, passed: verdict.aboard && verdict.highway && verdict.avenueA && verdict.stops >= 3 && verdict.allBack && !verdict.thrown } };
}

if (isMain(import.meta.url)) {
  const dir = process.argv[2], rows = readFileSync(join(dir, 'track.jsonl'), 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
  const j = judge(rows, waysOf(JSON.parse(readFileSync(join(dir, 'facts.json'), 'utf8'))));
  for (const k of ['stands', 'offTheWays', 'thrown']) { console.log(`${k}:`); for (const r of j[k]) console.log(`  ${JSON.stringify(r)}`); delete j[k]; }
  console.log(JSON.stringify(j, null, 1));
}
