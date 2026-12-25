// TRIAL, never merged (#4932): which spans of an outing to film, from its own record (track.jsonl, heard.jsonl, facts.json), as
// outing-film.mjs's PIECES: everybody getting in and setting off; the highway; and at each stop in the town the arrival, the
// getting out and what is said, then the getting in again. A still camera where they stand, one behind the car where it drives.
//   node .github/trial/outing-pieces.mjs <run folder> <pieces.json>
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { judge, waysOf } from '../../tools/playtest/outing/judge.mjs';

const [dir, out] = process.argv.slice(2), lines = (f) => { try { return readFileSync(join(dir, f), 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)); } catch { return []; } };
const rows = lines('track.jsonl').filter((r) => r.car), heard = lines('heard.jsonl'), j = judge(rows, waysOf(JSON.parse(readFileSync(join(dir, 'facts.json'), 'utf8')))), pieces = [];
const at = (s) => rows.reduce((a, b) => (Math.abs(b.at - s) < Math.abs(a.at - s) ? b : a)), us = (s) => { const r = at(s); return Math.round(r.us + (s - r.at) * 1e6); };
const first = rows[0].at, last = rows.at(-1).at, clip = (s) => Math.max(first + 1, Math.min(last - 1, s));
const add = (name, from, to, camera, track = null) => { [from, to] = [clip(from), clip(to)]; if (to - from >= 6) pieces.push({ name, from: us(from), to: us(to), track, camera, said: heard.filter((h) => h.at >= from && h.at <= to).map((h) => `${+(h.at - from).toFixed(1)} s ${h.who}: ${h.words}`) }); };
const behind = { back: 11, up: 4.2, side: 2.5, ahead: 6, fov: 48 }, car = lines('car.jsonl');
/** From 12 m beside the car, 4.5 m above where it stands. */
const beside = ([x, z], s) => { const t = us(clip(s)), y = car.length ? car.reduce((a, b) => (Math.abs(b[0] - t) < Math.abs(a[0] - t) ? b : a))[4] : 0; return { eye: [x + 9, y + 4.5, z + 8], at: [x, y + 1, z], fov: 46 }; };
const go = j.firstMoveAt;
if (go != null) add('0-get-in', go - 28, go + 6, beside(at(go - 1).car, go - 1));
const road = rows.find((r) => r.at > (go ?? 0) + 20 && r.goes && waysOf(JSON.parse(readFileSync(join(dir, 'facts.json'), 'utf8'))).some((w) => w.name === 'highway-111' && w.floors.some((f) => near(f, r.car))));
if (road) add('1-highway', road.at + 15, road.at + 40, behind, 'car.jsonl');
j.stands.filter((s) => s.town && s.out.length > 1).forEach((s, i) => {
  add(`${2 + i}-stop-arrives`, s.at - 14, s.at + 2, behind, 'car.jsonl'); add(`${2 + i}-stop-out`, s.at, s.at + Math.min(35, s.seconds), beside(s.place, s.at + 4));
  if (!s.last && s.seconds > 45) add(`${2 + i}-stop-back-in`, s.at + s.seconds - 22, s.at + s.seconds + 5, beside(s.place, s.at + 4));
});
writeFileSync(out, JSON.stringify(pieces, null, 1)); let sum = 0;
for (const p of pieces) { const s = (p.to - p.from) / 1e6; sum += s; console.log(`${p.name} ${s.toFixed(0)} s, said in it: ${p.said.length}`); } console.log(`${pieces.length} pieces, ${Math.round(sum)} s`);
/** Whether `[x, z]` lies in the polygon. */
function near(f, [x, z]) { let is = false; for (let i = 0, k = f.length - 1; i < f.length; k = i++) if ((f[i][1] > z) !== (f[k][1] > z) && x < ((f[k][0] - f[i][0]) * (z - f[i][1])) / (f[k][1] - f[i][1]) + f[i][0]) is = !is; return is; }
