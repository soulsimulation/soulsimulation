// TRIAL, never merged (#4932): a Soul with a scripted mind drives an open car with two others from the camp to Bombay Beach and
// back, without a browser, and what happened is counted from the world's own record of it. There each goal is reached before
// the next is given; on the way back the next is given while the car is still 40 m from the last.
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startWorld, stopWorld } from '../../tools/playtest/arena/new-engine/world.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { closeViewers, pageKey, streamViewer } from '../../tools/playtest/observer/new-engine/stream.mjs';
import { worldOf } from '../../tools/launch-video/scene.mjs';
import { corners, factsOf, inside } from '../../tools/template-clear/clear.mjs';
import * as L from '../../tools/worlds/bombay-beach/layout.mjs';

const dir = resolve(process.env.OUT); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), say = (what, facts = {}) => console.log(JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), what, ...facts }));
const code = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.receipt?.reason ?? a?.reason ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.raw ?? '').slice(0, 220)}`);
const r1 = (v) => +v.toFixed(1), LANE = 1.75, middle = L.CAR_WAY.map(([x, z]) => [x, z]);
const lane = L.right(middle, LANE), home = L.right(middle.toReversed(), LANE);
// The points at which it is steered on: every straight between two of them stays on the road, and none is longer than 1.2 km.
// A goal lies as far before its corner as a bend on the car's tightest circle (4.5 m) takes, so it comes out of the bend in its lane.
const CIRCLE = 4.5, before = (pts) => pts.map((p, i) => { const a = pts[i - 1], b = pts[i + 1]; if (!a || !b) return p; const w = Math.atan2(b[0] - p[0], b[1] - p[1]) - Math.atan2(p[0] - a[0], p[1] - a[1]), by = CIRCLE * Math.tan(Math.abs(Math.atan2(Math.sin(w), Math.cos(w))) / 2), l = Math.hypot(a[0] - p[0], a[1] - p[1]); return [p[0] + (a[0] - p[0]) * by / l, p[1] + (a[1] - p[1]) * by / l]; });
const OUT = before([0, 1, 2, 3, 5, 6, 7, 8, 10].map((i) => lane[i])).slice(1), BACK = before([0, 2, 3, 4, 5, 7, 8, 9, 10].map((i) => home[i])).slice(1);
const along = (a, b, m) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1]); return [a[0] + (b[0] - a[0]) * m / l, a[1] + (b[1] - a[1]) * m / l]; };
const START = along(lane[0], lane[1], 14), yaw = Math.atan2(lane[1][0] - lane[0][0], lane[1][1] - lane[0][1]);
const ROADS = ['camp-road', 'north-road', 'highway-111', 'town-entry', 'avenue-a'];
const paved = factsOf('mars-bombay-beach').things.filter((t) => ROADS.includes(t.name)).flatMap((t) => t.floors.map((f) => f.polygon.map(([x, z]) => [x / 1000, z / 1000])));
const world = { template: 'worlds/templates/mars-bombay-beach.json', map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }],
  add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: START.map((v) => +v.toFixed(2)), r: +yaw.toFixed(4) }] };
const NAMES = ['ada', 'bo', 'cy'], SEATS = { bo: 'front', cy: 'back_left' }, seats = [];
let w, bad = 0;
const TOO_LONG = setTimeout(() => { say('TIME IS UP'); process.exit(1); }, 40 * 60_000);
try {
  const { facts } = worldOf(world, dir);
  w = await startWorld({ facts, dir: join(dir, 'world') });
  say('the world runs', { bootMs: w.bootMs });
  const at = {}, body = {};
  for (const k of NAMES) { at[k] = await pairSeat({ world: w, dir: join(dir, 'seats'), label: k }); seats.push(at[k]); body[k] = (await at[k].join()).body; }
  const { ada, bo, cy } = at;
  say('three Souls joined', { bodies: Object.values(body).filter(Boolean).length });
  const beside = { ada: [START[0] - 2.8, START[1]], bo: [START[0] + 2.6, START[1] - 0.6], cy: [START[0] - 2.6, START[1] + 1.6] };
  await Promise.all(NAMES.map(async (k) => { let a; for (let n = 0; n < 4; n++) { a = code(await at[k].cli('walk', beside[k].map(r1).join(','), '--wait')); if (a === 'ok') break; } say(`${k} walks to it`, { answer: a }); }));
  const found = ((await ada.cli('find', 'car')).found ?? []).filter((r) => !String(r.kind).startsWith('souls:body')), car = found.find((r) => /open.car/.test(`${r.kind} ${r.name}`))?.id;
  if (!car) throw Error(`no car is found: ${JSON.stringify(found).slice(0, 300)}`);
  const seen = [], aboard = [];
  const viewer = await streamViewer({ world: w, onPart: (v) => {
    const n = v.nodes.get(pageKey(car)); if (!n) return;
    const course = n.course?.length > 1 ? n.course : null, key = JSON.stringify([course ? Buffer.from(course).toString('hex') : null, n.pos, n.rot]);
    if (seen.at(-1)?.key !== key) seen.push({ key, until: v.played, course, pos: n.pos, rot: n.rot });
    aboard.push({ at: v.played, in: NAMES.filter((k) => v.nodes.get(pageKey(body[k]))?.parent === pageKey(car)).length });
  } });
  await viewer.until(() => seen.length > 0, 60_000);
  const { courseAt } = await import('replica');
  const placed = (r, t) => {
    if (r.course) { try { const v = courseAt(r.course, BigInt(Math.floor(t))); return { x: Number(v[0]) / 1e6, z: Number(v[2]) / 1e6, yaw: Number(v[6]) / 180_000 * Math.PI, goes: true }; } catch { /* not yet under way */ } }
    return { x: r.pos[0] / 1e6, z: r.pos[2] / 1e6, yaw: 2 * Math.atan2(r.rot[2], r.rot[0]), goes: false };
  };
  // Before a way begins it is still on the one before it, as the page draws it: never where it stood when that ride began.
  const begun = (r, t) => { try { courseAt(r.course, BigInt(Math.floor(t))); return true; } catch { return false; } };
  const placedOf = (rs, k, t) => { while (k > 0 && rs[k].course && rs[k - 1].course && !begun(rs[k], t)) k--; return placed(rs[k], t); };
  const now = () => placedOf(seen, seen.length - 1, Date.now() * 1000), off = (p, g) => Math.hypot(p.x - g[0], p.z - g[1]);
  const getIn = async () => {
    say('ada takes the wheel', { answer: code(await ada.cli('act', `ride:${car}`, '--wait')) });
    await Promise.all(['bo', 'cy'].map(async (k) => say(`${k} boards`, { answer: code(await at[k].cli('act', `board:${car}`, `seat=${SEATS[k]}`, '--wait')) })));
  };
  const steer = async (g, n) => {
    const sent = Date.now(), answer = code(await ada.cli('act', `carrier:steer:${car}`, `x=${g[0].toFixed(2)}`, `z=${g[1].toFixed(2)}`));
    const row = { goal: n, to: g.map(r1), far: r1(off(now(), g)), sent, answeredMs: Date.now() - sent, answer };
    if (answer !== 'ok') { bad = 1; say('steered', row); }
    return row;
  };
  /** Waits until it stands at `g` (or is `within` m of it, still under way); false after `ms`. */
  const comes = async (g, within, ms) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(50)) { const p = now(), r = seen.at(-1); if (off(p, g) < within && (within > 2 || !r.course)) return true; } return false; };
  const drives = async (name, goals, early) => {
    const from = Date.now(), legs = [];
    for (const [n, g] of goals.entries()) {
      let row = await steer(g, n); for (let k = 0; k < 6 && row.answer !== 'ok'; k++) { await sleep(2000); row = { ...(await steer(g, n)), again: k + 1 }; }
      legs.push(row);
      const there = await comes(g, early && n < goals.length - 1 ? early : 0.6, 60_000 + 200 * row.far);
      if (!there) { bad = 1; const p = now(); say('NOT THERE', { drive: name, goal: n, to: g.map(r1), is: [r1(p.x), r1(p.z)] }); if (!early) break; }
    }
    const to = Date.now(); await sleep(2500);
    count(name, goals, legs, from * 1000, to * 1000);
  };
  const count = (name, goals, legs, from, to) => {
    // a record holds from the part it came in until the next one's
    const recs = seen.map((r) => ({ ...r, since: r.until - 5e5 })), step = 50_000, rows = [];
    for (let t = from, k = 0; t <= to; t += step) { while (k + 1 < recs.length && recs[k + 1].since <= t) k++; rows.push({ t, ...placedOf(recs, k, t) }); }
    const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), deg = (a) => a * 180 / Math.PI;
    for (let i = 1; i < rows.length; i++) { const a = rows[i - 1], b = rows[i]; b.v = Math.hypot(b.x - a.x, b.z - a.z) / (step / 1e6); b.w = deg(wrap(b.yaw - a.yaw)) / (step / 1e6); }
    rows[0].v = 0; rows[0].w = 0;
    const runs = (is) => { const out = []; let i = 0; while (i < rows.length) { if (!is(rows[i])) { i++; continue; } let j = i; while (j + 1 < rows.length && is(rows[j + 1])) j++; out.push(rows.slice(i, j + 1)); i = j + 1; } return out; };
    const near = (p) => { const d = goals.map((g) => off(p, g)), n = d.indexOf(Math.min(...d)); return { goal: n, from: r1(d[n]) }; };
    const S = (q) => (q.at(-1).t - q[0].t) / 1e6 + step / 1e6, stands = runs((p) => p.v < 0.05).filter((q) => S(q) >= 0.3);
    stands.forEach((q) => say('stands', { drive: name, s: r1((q[0].t - from) / 1e6), for: r1(S(q)), at: [r1(q[0].x), r1(q[0].z)], ...near(q[0]) }));
    const starts = []; for (const r of recs) if (r.course) { let first = null; for (let t = r.since - 3e6; t < r.since + 3e6 && first === null; t += 10_000) { try { courseAt(r.course, BigInt(t)); first = t; } catch { /* before it begins */ } } if (first !== null && starts.at(-1) !== first) starts.push(first); }
    legs.forEach((l) => { const s = starts.find((x) => x >= l.sent * 1000); say('leg', { drive: name, goal: l.goal, to: l.to, far: l.far, answeredMs: l.answeredMs, setOffAfterMs: s ? Math.round(s / 1000 - l.sent) : null, answer: l.answer, again: l.again }); });
    for (const q of runs((p) => Math.abs(p.w) > 1.5 && p.v > 0.05)) {
      const turned = q.reduce((s, p) => s + p.w * step / 1e6, 0), gone = q.reduce((s, p) => s + p.v * step / 1e6, 0); if (Math.abs(turned) < 0.5) continue;
      say('bend', { drive: name, at: [r1(q[0].x), r1(q[0].z)], ...near(q[0]), turnedDeg: r1(turned), slowest: r1(Math.min(...q.map((p) => p.v))), fastest: r1(Math.max(...q.map((p) => p.v))), radius: r1(gone / Math.abs(turned * Math.PI / 180)) });
    }
    const out = (p) => corners({ x: p.x, z: p.z, a: p.yaw, hx: 0.85, hz: 1.85 }).some(([x, z]) => !paved.some((f) => inside(f, x, z)));
    // how far its outline is off the road's edge at most
    const edge = (f, x, z) => Math.min(...f.map(([ax, az], i) => { const [bx, bz] = f[(i + 1) % f.length], d = [bx - ax, bz - az], l = d[0] ** 2 + d[1] ** 2 || 1, u = Math.max(0, Math.min(1, ((x - ax) * d[0] + (z - az) * d[1]) / l)); return Math.hypot(x - ax - d[0] * u, z - az - d[1] * u); }));
    const by = (p) => Math.max(0, ...corners({ x: p.x, z: p.z, a: p.yaw, hx: 0.85, hz: 1.85 }).filter(([x, z]) => !paved.some((f) => inside(f, x, z))).map(([x, z]) => Math.min(...paved.map((f) => edge(f, x, z)))));
    const offs = runs(out); offs.forEach((q) => say('OFF THE ROAD', { drive: name, by: Math.round(Math.max(...q.map(by)) * 100) / 100, at: [r1(q[0].x), r1(q[0].z)], to: [r1(q.at(-1).x), r1(q.at(-1).z)], for: r1(S(q)), ...near(q[0]) }));
    const v = rows.map((p) => p.v), rid = aboard.filter((a) => a.at >= from + 1e6 && a.at <= to - 1e6).map((a) => a.in);
    say('COUNTED', { drive: name, seconds: r1((to - from) / 1e6), metres: Math.round(v.reduce((s, x) => s + x * step / 1e6, 0)), fastest: r1(Math.max(...v)), mean: r1(v.reduce((s, x) => s + x, 0) / v.length), stands: stands.length, standsWithin2mOfAGoal: stands.filter((q) => near(q[0]).from < 2).length, standingSeconds: r1(stands.reduce((s, q) => s + S(q), 0)), offRoadSeconds: r1(offs.reduce((s, q) => s + S(q), 0)), fewestAboard: Math.min(...rid), biggestStepMm: Math.round(Math.max(...rows.slice(1).map((p, i) => Math.hypot(p.x - rows[i].x, p.z - rows[i].z))) * 1000), records: recs.length, streamErrors: viewer.errors.length });
    writeFileSync(join(dir, `${name}.json`), JSON.stringify(rows));
  };
  await getIn();
  { const g = along(START, lane[1], 8), a = await steer(g, -1); await comes(g, 0.6, 20_000); say('a short way, to compare', { far: a.far, answeredMs: a.answeredMs }); }
  await drives('to town, the next goal 55 m early', OUT, 55);
  await Promise.all(NAMES.map(async (k) => { const a = code(await at[k].cli('act', 'rise', '--wait')); bad ||= a !== 'ok'; say(`${k} gets off in town`, { answer: a }); }));
  await sleep(3000);
  await getIn();
  await drives('to the camp, the next goal 55 m early', BACK, 55);
  await Promise.all(NAMES.map(async (k) => { const a = code(await at[k].cli('act', 'rise', '--wait')); bad ||= a !== 'ok'; say(`${k} gets off at the camp`, { answer: a }); }));
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).slice(0, 1200) }); }
finally {
  closeViewers(); clearTimeout(TOO_LONG); for (const s of seats) await s.stop().catch(() => {});
  if (w) await stopWorld(w).catch(() => {});
  const logs = join(dir, 'world/logs'); if (existsSync(logs)) for (const f of readdirSync(logs)) for (const l of readFileSync(join(logs, f), 'utf8').split('\n')) if (/no way round|does not go|panick|behind|overrun/i.test(l)) console.log(`LOG ${f}: ${l.slice(0, 240)}`);
}
process.exit(bad ? 1 : 0);
