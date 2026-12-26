// TRIAL, never merged (#4932): the whole of an outing as one uncut film at real speed, from its own record. One camera goes through it all:
// behind the car while it drives; where it stands, to its side, as far off as it takes to keep the car and whoever is out in view.
// The film is cut into spans that one browser turn can draw; each begins where the last ended, on the same camera path.
//   node .github/trial/outing-whole.mjs <run folder> <pieces.json> [--span 105] [--lead 30] [--tail 20]
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const { values: o, positionals: [dir, out] } = parseArgs({ allowPositionals: true, options: { span: { type: 'string', default: '105' }, lead: { type: 'string', default: '30' }, tail: { type: 'string', default: '20' } } });
const lines = (f) => readFileSync(join(dir, f), 'utf8').split('\n').filter(Boolean).flatMap((l) => { try { return [JSON.parse(l)]; } catch { return []; } });
const car = lines('car.jsonl'), track = lines('track.jsonl').filter((r) => r.car), names = Object.keys(track[0].souls), mix = (a, b, u) => a + (b - a) * u;
const find = (l, t, us) => { let a = 0, b = l.length - 1; while (b - a > 1) { const m = (a + b) >> 1; if (us(l[m]) <= t) a = m; else b = m; } return [l[a], l[b], Math.max(0, Math.min(1, (t - us(l[a])) / (us(l[b]) - us(l[a]) || 1)))]; };
const carAt = (t) => { const [a, b, u] = find(car, t, (r) => r[0]), turn = Math.atan2(Math.sin(b[3] - a[3]), Math.cos(b[3] - a[3])); return { x: mix(a[1], b[1], u), z: mix(a[2], b[2], u), yaw: a[3] + turn * u, y: mix(a[4], b[4], u) }; };
const outAt = (t) => { const [a, b, u] = find(track, t, (r) => r.us); const near = (p) => Array.isArray(p) && Math.hypot(p[0] - a.car[0], p[1] - a.car[1]) < 60; // a Soul in a room or a chair has its place told from there: not one on the ground
  return names.flatMap((n) => { const p = a.souls[n], q = b.souls[n]; return near(p) && near(q) ? [[mix(p[0], q[0], u), mix(p[1], q[1], u)]] : near(p) ? [p] : []; }); };

const firstIn = track.find((r) => names.some((n) => r.souls[n] === 'in the car')), lastIn = track.findLast((r) => names.some((n) => r.souls[n] === 'in the car'));
if (!firstIn) throw Error('nobody ever sat in the car');
const from = Math.max(track[0].us, car[0][0], firstIn.us - o.lead * 1e6), to = Math.min(track.at(-1).us, car.at(-1)[0], lastIn.us + o.tail * 1e6), STEP = 0.25e6;
// what the camera wants at each quarter of a second
const want = []; let side = 1;
for (let t = from; t <= to + 1; t += STEP) {
  const c = carAt(t), ago = carAt(t - 0.5e6), soon = carAt(t + 0.5e6), goes = Math.hypot(soon.x - ago.x, soon.z - ago.z) > 0.3;
  let sx = 0, sz = 0; for (let d = -14; d <= 14; d++) { const q = carAt(t + d * 1e5); sx += Math.sin(q.yaw); sz += Math.cos(q.yaw); } const yaw = Math.atan2(sx, sz), f = [Math.sin(yaw), Math.cos(yaw)], r = [-f[1], f[0]];
  const souls = goes ? [] : outAt(t), pts = [[c.x, c.z], ...souls], cx = pts.reduce((s, p) => s + p[0], 0) / pts.length, cz = pts.reduce((s, p) => s + p[1], 0) / pts.length, wide = Math.max(...pts.map((p) => Math.hypot(p[0] - cx, p[1] - cz)));
  want.push({ t, goes: goes ? 1 : 0, c, f, r, cx, cz, far: Math.max(9.5, Math.min(48, 7 + wide * 1.9)) });
}
/** Evened over `s` seconds to each side, so that nothing jerks. */
const even = (g, s) => { const k = Math.round(s / 0.25), sum = [0]; for (const w of want) sum.push(sum.at(-1) + g(w)); return want.map((_, i) => { const a = Math.max(0, i - k), b = Math.min(want.length, i + k + 1); return (sum[b] - sum[a]) / (b - a); }); };
const go = even((w) => w.goes, 2.5), cx = even((w) => w.cx, 2), cz = even((w) => w.cz, 2), far = even((w) => w.far, 3), smooth = (u) => u * u * (3 - 2 * u);
const path = want.map((w, i) => {
  const u = smooth(go[i]), { c, f, r } = w, h = far[i], drive = { eye: [c.x - f[0] * 11 + r[0] * 2.5, c.y + 4.2, c.z - f[1] * 11 + r[1] * 2.5], at: [c.x + f[0] * 6, c.y + 1, c.z + f[1] * 6] };
  // standing: from the car's left and a little behind, where the road is open
  const d = [-r[0] * 0.8 - f[0] * 0.6, -r[1] * 0.8 - f[1] * 0.6], stand = { eye: [cx[i] + d[0] * h, c.y + 1.5 + h * 0.36, cz[i] + d[1] * h], at: [cx[i], c.y + 0.9, cz[i]] };
  return { eye: drive.eye.map((v, k) => +mix(stand.eye[k], v, u).toFixed(3)), at: drive.at.map((v, k) => +mix(stand.at[k], v, u).toFixed(3)) };
});
const N = Math.round(o.span * 4), pieces = [];
for (let a = 0, n = 1; a < path.length - 8; a += N, n++) { const b = Math.min(path.length - 1, a + N); pieces.push({ name: `w${String(n).padStart(2, '0')}`, from: Math.round(from + a * STEP), to: Math.round(from + b * STEP), path: path.slice(Math.max(0, a - 2), b + 4).map((p, i) => ({ at: (i - Math.min(2, a)) * 0.25, position: p.eye, target: p.at, fov: 47 })) /* past both ends: a path starts and ends at rest */ }); }
writeFileSync(out, JSON.stringify(pieces));
let jump = 0; for (let i = 1; i < path.length; i++) jump = Math.max(jump, Math.hypot(...path[i].eye.map((v, k) => v - path[i - 1].eye[k])) * 4);
console.log(JSON.stringify({ seconds: Math.round((to - from) / 1e6), spans: pieces.length, fastestCameraMPerS: +jump.toFixed(1), standsShare: +(1 - go.reduce((a, b) => a + b, 0) / go.length).toFixed(2) }));
