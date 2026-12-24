// TRIAL, never merged (#10190): a world made from the template of Bombay Beach; its train goes there and back, and a Soul with a
// scripted mind gets on at one stop and off at another. Read from the world's public stream; nothing is drawn.
import { mkdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { exportFacts, startWorld, stopWorld } from '../../../tools/playtest/arena/new-engine/world.mjs';
import { pairSeat } from '../../../tools/playtest/arena/new-engine/seat.mjs';
import { closeViewers, pageKey, streamViewer } from '../../../tools/playtest/observer/new-engine/stream.mjs';
import { RAILWAY as BUS_ROUND, HALTS as STOPS } from '../../../tools/worlds/bombay-beach/layout.mjs';

const dir = resolve('.local/train-lap'); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), say = (what, facts = {}) => console.log(JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), what, ...facts }));
const code = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.reason ?? 'no'}: ${String(a?.detail ?? a?.message ?? '').slice(0, 240)}`);
const ON = process.env.ON ?? 'camp', OFF = process.env.OFF ?? 'town';
let world, bad = []; const seats = [];
const need = (ok, what) => { if (!ok) bad.push(what); say(ok ? 'PROVED' : 'NOT PROVED', { what }); };
const fromLine = ([x, z]) => { let best = Infinity; for (let i = 1; i < BUS_ROUND.length; i++) { const [ax, az] = BUS_ROUND[i - 1], [bx, bz] = BUS_ROUND[i], dx = bx - ax, dz = bz - az, l = dx * dx + dz * dz || 1, t = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / l)); best = Math.min(best, Math.hypot(ax + dx * t - x, az + dz * t - z)); } return best; };
try {
  const facts = exportFacts('worlds/templates/mars-bombay-beach.json', join(dir, 'facts.json'), null, { timeoutMs: 600_000 });
  world = await startWorld({ facts, dir: join(dir, 'world') }); say('the world runs');
  const ada = await pairSeat({ world, dir: join(dir, 'seats'), label: 'ada' }); seats.push(ada);
  const body = (await ada.join()).body; say('a Soul joined', { body: !!body });
  // `bus`: the first wagon, which stands abreast of a halt; the engine and the second wagon are read beside it
  let bus = null, train = null; const seen = [], others = new Map();
  const viewer = await streamViewer({ world, onPart: (v) => {
    if (!train) { const all = [...v.nodes.values()], loco = all.find((n) => n.kind.split('@')[0] === 'eden:locomotive'); if (!loco) return; const far = (n) => Math.hypot(n.pos[0] - loco.pos[0], n.pos[2] - loco.pos[2]); const cars = all.filter((n) => n.kind.split('@')[0] === 'eden:rail_wagon' && far(n) < 30e6).sort((a, b) => far(a) - far(b)); train = [loco.id, ...cars.map((n) => n.id)]; bus = train[1]; }
    for (const id of train) { const n = v.nodes.get(id); if (n) others.set(id, { course: n.course ?? null, pos: n.pos }); }
    const n = bus && v.nodes.get(bus); if (!n) return;
    const key = JSON.stringify([n.course ? Buffer.from(n.course).toString('hex') : null, n.pos]);
    if (seen.at(-1)?.key !== key) seen.push({ key, course: n.course ?? null, pos: n.pos });
  } });
  const { courseAt } = await import('replica');
  await viewer.until(() => seen.length > 0, 120_000); say('the train is there', { of: train.length, stands: seen[0].pos.map((x) => x / 1e6) });
  const at = (r = seen.at(-1)) => { const t = BigInt(Date.now()) * 1000n; if (r.course) try { const v = courseAt(r.course, t); return [Number(v[0]) / 1e6, Number(v[2]) / 1e6]; } catch { /* not yet under way */ } return [r.pos[0] / 1e6, r.pos[2] / 1e6]; };
  let apart = [Infinity, 0, Infinity, 0]; const gaps = () => { const p = train.map((id) => at(others.get(id))); for (let i = 0; i < 2; i++) { const d = Math.hypot(p[i][0] - p[i + 1][0], p[i][1] - p[i + 1][1]); apart[2 * i] = Math.min(apart[2 * i], d); apart[2 * i + 1] = Math.max(apart[2 * i + 1], d); } };
  // every half second: where it is, whether it stands, at which stop
  const calls = []; let last = at(), gone = 0, off = 0, still = 0, stop = null, done = false;
  const watch = (async () => { while (!done) { await sleep(500); gaps(); const p = at(), d = Math.hypot(p[0] - last[0], p[1] - last[1]); last = p; gone += d; off = Math.max(off, fromLine(p)); still = d < 0.02 ? still + 1 : 0;
    const near = STOPS.find((s) => Math.hypot(s.at[0] - p[0], s.at[1] - p[1]) < 7) ?? null;
    stop = still >= 2 ? near?.id ?? null : null;
    if (stop && (calls.at(-1)?.stop !== stop || gone - calls.at(-1).gone > 50)) { calls.push({ stop, gone: Math.round(gone), at: Math.round((Date.now() - t0) / 1000) }); say('it stands at a stop', calls.at(-1)); }
    if (still === 180) say('IT HAS STOOD FOR 90 s', { at: p, said: viewer.node(bus) && JSON.stringify(viewer.node(bus), (k, v) => typeof v === 'bigint' ? String(v) : v instanceof Uint8Array ? `${v.length} bytes` : v).slice(0, 900) }); } })();
  const until = async (ok, ms, what) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(250)) if (ok()) return true; bad.push(`waited in vain: ${what}`); say('waited in vain', { what }); return false; };
  const on = STOPS.find((s) => s.id === ON), step = [on.at[0] + on.dir[1] * -0.2 - on.dir[0] * 2.4, on.at[1] - on.dir[0] * 0.2 - on.dir[1] * 2.4].map((x) => +x.toFixed(1));
  say('ada walks to the stop', { stop: ON, answer: code(await ada.cli('walk', step.join(','), '--wait')) });
  const me = () => viewer.node(body), me2 = () => { const n = me(); return n && { parent: n.parent === bus ? 'the wagon' : 'the ground', pos: n.pos.map((x) => +(x / 1e6).toFixed(1)) }; };
  await until(() => { const n = me(); return n && Math.hypot(n.pos[0] / 1e6 - step[0], n.pos[2] / 1e6 - step[1]) < 6; }, 1_500_000, 'she is at the stop'); say('ada is', me2());
  // she takes a seat while it stands there; one it refuses she asks again for, at its next stand
  let aboard = false;
  for (let i = 0; i < 6 && !aboard; i++) { if (!await until(() => stop === ON, 1_100_000, `it stands at ${ON}`)) break; const a = await ada.cli('act', `board:${pageKey(bus).replace(/\.(\d+)$/, '-$1')}`, '--wait'); say('ada boards', { answer: code(a), raw: JSON.stringify(a).slice(0, 400) }); await sleep(1500); aboard = me()?.parent === bus; if (!aboard) await sleep(4000); }
  need(aboard, `she gets on at ${ON}`); const from = calls.length - 1, startGone = gone, startAt = Date.now();
  await until(() => gone - startGone > 60, 200_000, 'it goes'); need(me()?.parent === bus && gone - startGone > 60, 'it goes with her in it'); say('ada is', me2());
  await until(() => stop === OFF, 700_000, `it stands at ${OFF}`); const r = await ada.cli('act', 'rise', '--wait'); say('ada rises', { answer: code(r), raw: JSON.stringify(r).slice(0, 400) });
  await until(() => me() && me().parent !== bus, 60_000, 'she is out of it'); const there = STOPS.find((s) => s.id === OFF), n = me();
  need(n && n.parent !== bus && Math.hypot(n.pos[0] / 1e6 - there.at[0], n.pos[2] / 1e6 - there.at[1]) < 12, `she gets off at ${OFF}`); say('ada is', me2());
  await until(() => calls.length - 1 >= from + STOPS.length, 1_100_000, 'there and back'); done = true; await watch;
  const lap = calls.slice(from, from + STOPS.length + 1); say('the lap', { stops: lap.map((c) => c.stop), seconds: Math.round((Date.now() - startAt) / 1000), metres: lap.at(-1).gone - lap[0].gone, farthestFromItsLine: +off.toFixed(2), apart: apart.map((x) => +x.toFixed(2)) });
  need(lap.length === STOPS.length + 1 && lap.at(-1).stop === ON && new Set(lap.map((c) => c.stop)).size === STOPS.length, 'there and back by both halts');
  need(train.length === 3 && Math.abs(apart[0] - 6.35) < 0.15 && Math.abs(apart[1] - 6.35) < 0.15 && Math.abs(apart[2] - 4.34) < 0.15 && Math.abs(apart[3] - 4.34) < 0.15, 'both wagons keep behind the engine');
  need(off < 0.6, 'it keeps to its line'); need(me()?.parent !== bus, 'she stayed behind');
} catch (e) { bad.push('failed'); say('failed', { why: String(e.stack ?? e).slice(0, 1500) }); }
finally { closeViewers(); for (const s of seats) await s.stop().catch(() => {}); if (world) await stopWorld(world).catch(() => {}); }
say(bad.length ? 'RED' : 'GREEN', { bad }); process.exit(bad.length ? 1 : 0);
