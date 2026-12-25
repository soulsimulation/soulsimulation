// TRIAL, never merged (#4932): a Soul with a scripted mind drives an open car with two others from the camp by the highway into
// Bombay Beach and about in it, without a browser: the steers a client gives, and what the world made of them, counted from its own
// record: how much of the way is on a road, on which side of it, and how long it took. MARK=1: the highway and the streets say that
// they are driven both ways.
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startWorld, stopWorld } from '../../tools/playtest/arena/new-engine/world.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { closeViewers, pageKey, streamViewer } from '../../tools/playtest/observer/new-engine/stream.mjs';
import { worldOf } from '../../tools/launch-video/scene.mjs';

const dir = resolve(process.env.OUT); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), say = (what, facts = {}) => console.log(JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), what, ...facts }));
const code = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.receipt?.reason ?? a?.reason ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.raw ?? '').slice(0, 220)}`);
const r1 = (v) => +v.toFixed(1), REPO = resolve(import.meta.dirname, '../..');
const town = JSON.parse(readFileSync(join(REPO, 'worlds/templates/mars-bombay-beach.json'), 'utf8')), ROADS = [];
for (const b of town.batches) for (const o of b.ops) if (o.op === 'place' && ['core/street@1', 'core/road@1'].includes(o.def) && (o.name === 'highway-111' || o.about?.kind === 'street')) {
  if (process.env.MARK === '1') o.params = { ...o.params, drive: 'both' };
  ROADS.push({ name: o.name, line: o.shape.path, wide: o.shape.width ?? o.params.width });
}
writeFileSync(join(dir, 'template.json'), JSON.stringify(town)); writeFileSync(join(dir, 'roads.json'), JSON.stringify(ROADS));
const START = [-93.5, 29], yaw = 178 * Math.PI / 180;
const world = { template: join(dir, 'template.json'), map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }],
  add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: START, r: +yaw.toFixed(4) }] };
// Each drive's steers, as the client gives them (its route.mjs) for these places.
const DRIVES = readFileSync(process.env.ROWS, 'utf8').trim().split('\n').map((l) => l.split(' ')).filter((w) => w[0] === (process.env.ARM ?? 'marked') && (process.env.DRIVES ?? 'camp-inn,inn-cafe,cafe-pier,pier-market').split(',').includes(w[1])).map((w) => ({ name: w[1], goals: w[3].split(';').map((p) => p.split(',').map((v) => v / 1000)) }));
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
    // Each place against every road: how far off its middle, and how far right of it as the car faces.
    const by = (p) => ROADS.map((r) => { let best = null; for (let i = 0; i + 1 < r.line.length; i++) { const [a, b] = [r.line[i], r.line[i + 1]], d = [b[0] - a[0], b[1] - a[1]], l = Math.hypot(...d) || 1, u = Math.max(0, Math.min(l, ((p.x - a[0]) * d[0] + (p.z - a[1]) * d[1]) / l)), o = [p.x - a[0] - d[0] / l * u, p.z - a[1] - d[1] / l * u], off = Math.hypot(...o); if (!best || off < best.off) best = { off, right: -Math.cos(p.yaw) * o[0] + Math.sin(p.yaw) * o[1], wide: r.wide }; } return best; });
    let on = 0, right = 0, inLane = 0, beyond = 0, most = 0, mostAt = null; const all = rows.map((p) => { const w = by(p), n = w.find((x) => x.off <= x.wide / 2); return { p, w, n }; }), first = all.findIndex((x) => x.n), last = all.findLastIndex((x) => x.n);
    all.forEach(({ p, w, n }, i) => { const d = p.v * step / 1e6; if (n) { on += d; if (w.some((x) => x.off <= x.wide / 2 && x.right > 0)) right += d; if (Math.abs(n.right - n.wide / 4) < 0.5) inLane += d; } else if (i > first && i < last) { beyond += d; const e = Math.min(...w.map((x) => x.off - x.wide / 2)); if (e > most) { most = e; mostAt = [r1(p.x), r1(p.z)]; } } });
    const v = rows.map((p) => p.v), rid = aboard.filter((a) => a.at >= from + 1e6 && a.at <= to - 1e6).map((a) => a.in);
    say('COUNTED', { drive: name, seconds: r1((to - from) / 1e6), metres: Math.round(v.reduce((s, x) => s + x * step / 1e6, 0)), fastest: r1(Math.max(...v)), mean: r1(v.reduce((s, x) => s + x, 0) / v.length), stands: stands.length, standsWithin2mOfAGoal: stands.filter((q) => near(q[0]).from < 2).length, standingSeconds: r1(stands.reduce((s, q) => s + S(q), 0)), onARoadM: Math.round(on), rightOfTheMiddleM: Math.round(right), inItsLaneM: Math.round(inLane), offBetweenRoadsM: Math.round(beyond), offAtMostM: r1(most), offAt: mostAt, longestAnswerMs: Math.max(...legs.map((l) => l.answeredMs)), fewestAboard: Math.min(...rid), biggestStepMm: Math.round(Math.max(...rows.slice(1).map((p, i) => Math.hypot(p.x - rows[i].x, p.z - rows[i].z))) * 1000), records: recs.length, streamErrors: viewer.errors.length });
    writeFileSync(join(dir, `${name}.json`), JSON.stringify(rows));
  };
  await getIn();
  for (const d of DRIVES) { if (bad > 1) break; await drives(d.name, d.goals, 60); }
  await Promise.all(NAMES.map(async (k) => { const a = code(await at[k].cli('act', 'rise', '--wait')); bad ||= a !== 'ok'; say(`${k} gets off`, { answer: a }); }));
  await sleep(4000);
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).slice(0, 1200) }); }
finally {
  closeViewers(); clearTimeout(TOO_LONG); for (const s of seats) await s.stop().catch(() => {});
  if (w) await stopWorld(w).catch(() => {});
  const logs = join(dir, 'world/logs'); if (existsSync(logs)) for (const f of readdirSync(logs)) for (const l of readFileSync(join(logs, f), 'utf8').split('\n')) if (/no way round|does not go|panick|behind|overrun/i.test(l)) console.log(`LOG ${f}: ${l.slice(0, 240)}`);
}
process.exit(bad ? 1 : 0);
