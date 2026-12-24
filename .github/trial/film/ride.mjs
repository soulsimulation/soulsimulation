// TRIAL, never merged (#4932): a Soul with a scripted mind rides a bicycle past a camp while another steps in its way; the
// ride is filmed from the world's own history on the page, frame by frame, and once a second the page's own numbers are
// printed beside what the world says. The clip stays in this run's artifact. No picture goes through the log.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../../tools/playtest/arena/new-engine/seat.mjs';
import { closeViewers, pageKey, streamViewer } from '../../../tools/playtest/observer/new-engine/stream.mjs';
import { capture } from '../../../tools/launch-video/capture.mjs';
import { historyCovering, namedShot, worldOf } from '../../../tools/launch-video/scene.mjs';
import { entityId } from '../../../apps/web/src/v2-engine/entity-id.ts';

const dir = resolve('.local/film-ride'), entry = JSON.parse(readFileSync('content/kinds/vehicles/bicycle.json', 'utf8'));
rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const NUMBERS = readFileSync(new URL('./numbers.js', import.meta.url), 'utf8').replace(/^\/\/.*\n/gm, '').trim().replace(/;$/, '');
const t0 = Date.now(), say = (what, facts = {}) => console.log(JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), what, ...facts }));
const code = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.receipt?.reason ?? a?.reason ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.raw ?? '').slice(0, 160)}`);
const START = [40, 29.5], WAY = [12, 29.5], FIRST = [-14, 29.5], LAST = [4, 11];
const world = { template: 'worlds/templates/mars-camp.json', map: 'content/worlds/mars/map.json', rows: [{ def: 'core/bicycle@1', entry: 'eden:bicycle', forms: 'own' }],
  add: [{ op: 'place', def: 'core/bicycle@1', name: 'camp-bicycle', p: START, r: -1.5708 }] };
let page, bad = 0; const seats = [];
try {
  const { add, facts } = worldOf(world, dir);
  page = await startOldPage({ template: world.template, add, facts, dir: join(dir, 'world'), pinnedArtifacts: true, timeoutMs: 400_000, log: () => {} });
  say('the world and its page run');
  const [ada, bo] = [await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: 'ada' }), await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: 'bo' })];
  seats.push(ada, bo);
  const body = {}; for (const s of seats) body[s.label] = (await s.join()).body;
  say('two Souls joined', { ada: !!body.ada, bo: !!body.bo });
  say('ada walks to it', { answer: code(await ada.cli('walk', `${START[0]},${START[1] + 2}`, '--wait')) });
  say('bo walks beside the way', { answer: code(await bo.cli('walk', `${WAY[0]},${WAY[1] + 3}`, '--wait')) });
  const found = ((await ada.cli('find', 'bicycle')).found ?? []).find((r) => !String(r.kind).startsWith('souls:body')), bike = found?.id;
  if (!bike) throw Error('no bicycle is found');
  // what every copy of the world has of it, part by part: its course, or where it was put
  const seen = [];
  const viewer = await streamViewer({ world: page.world, onPart: (v) => {
    const n = v.nodes.get(pageKey(bike)); if (!n) return;
    const key = JSON.stringify([n.course ? Buffer.from(n.course).toString('hex') : null, n.pos, n.rot]);
    if (seen.at(-1)?.key !== key) seen.push({ key, until: v.played, course: n.course ?? null, pos: n.pos, rot: n.rot });
  } });
  await viewer.until(() => seen.length > 0, 60_000);
  const { courseAt } = await import('replica');
  const placed = (r, t) => {
    if (r.course) { try { const v = courseAt(r.course, BigInt(Math.floor(t))); return { p: [0, 1, 2].map((i) => Number(v[i]) / 1e6), yaw: Number(v[6]) / 180_000 * Math.PI }; } catch { /* not yet under way */ } }
    return { p: r.pos.map((x) => x / 1e6), yaw: 2 * Math.atan2(r.rot[2], r.rot[0]) };
  };
  const now = () => { const r = seen.at(-1); return placed(r, Date.now() * 1000).p; };
  const near = async (to, ms, r = 1.5) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) { const p = now(); if (Math.hypot(p[0] - to[0], p[2] - to[1]) < r) return true; } return false; };
  const from = Date.now();
  await sleep(1500);
  say('ada gets on', { answer: code(await ada.cli('act', `ride:${bike}`, '--wait')) });
  say('ada steers', { answer: code(await ada.cli('act', `carrier:steer:${bike}`, `x=${FIRST[0]}`, `z=${FIRST[1]}`)) });
  if (!await near([WAY[0] + 18, WAY[1]], 40_000, 4)) { bad = 1; say('it did not come near', { is: now() }); }
  say('bo steps in its way', { answer: code(await bo.cli('walk', `${WAY[0]},${WAY[1]}`, '--wait')) });
  await sleep(3000);
  say('bo goes on', { answer: code(await bo.cli('walk', `${WAY[0]},${WAY[1] - 3}`, '--wait')) });
  const there = await near(FIRST, 60_000); say('it is there', { there, is: now() }); bad ||= !there;
  await sleep(1500);
  say('ada steers on', { answer: code(await ada.cli('act', `carrier:steer:${bike}`, `x=${LAST[0]}`, `z=${LAST[1]}`)) });
  const end = await near(LAST, 60_000); say('it is at the end', { end, is: now() }); bad ||= !end;
  await sleep(1500);
  say('ada gets off', { answer: code(await ada.cli('act', 'rise', '--wait')) });
  await sleep(2500);
  const to = Date.now(), fromUs = from * 1000, toUs = to * 1000;
  say('the ride is over', { seconds: (to - from) / 1000, records: seen.length, streamErrors: viewer.errors.length });
  await sleep(3000);
  await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs, toUs });
  const angle = (a) => Math.round(Math.atan2(Math.sin(a), Math.cos(a)) * 180 / Math.PI), saddle = entry.slots.saddle.at_mm.map((x) => x / 1000);
  const ask = { thing: null, rider: entityId(pageKey(body.ada)), bar: { at: entry.points.handlebar.at_mm.map((x) => x / 1000), half: 0.25 } };
  const rows = [];
  const each = async (p, i) => {
    if (i % 60) return;
    const n = await p.evaluate(`(${NUMBERS})(${JSON.stringify(ask)})`).catch((e) => ({ missing: String(e.message ?? e).split('\n')[0] }));
    ask.thing = n.id ?? ask.thing;
    if (n.missing || !n.thing) { rows.push({ s: i / 60, ...n }); return console.log(`NUMBERS ${JSON.stringify(rows.at(-1))}`); }
    const t = n.tick * n.dt * 1e6, k = seen.findIndex((r) => r.until >= t), known = [seen[k < 0 ? seen.length - 1 : k], seen[Math.max(0, (k < 0 ? seen.length : k) - 1)]];
    // a record's part says only which half second it came in: of the two it may be, the nearer
    const gap = (r) => Math.hypot(...placed(r, t).p.map((v, j) => v - n.thing.p[j])), w = placed(known.reduce((a, b) => (gap(b) < gap(a) ? b : a)), t);
    const turn = [Math.cos(w.yaw), Math.sin(w.yaw)], on = [w.p[0] + saddle[0] * turn[0] + saddle[2] * turn[1], w.p[1] + saddle[1], w.p[2] - saddle[0] * turn[1] + saddle[2] * turn[0]];
    const r = n.rider, row = { s: i / 60, bicycle: n.thing.p, faces: angle(n.thing.yaw), fromWorldMm: Math.round(gap({ course: null, pos: w.p.map((v) => v * 1e6), rot: [1, 0, 0, 0] }) * 1000), turnedOffDeg: angle(n.thing.yaw - w.yaw),
      rider: r?.p, riderDoes: r ? `${r.activity}/${typeof r.pose === 'string' ? r.pose : ''}` : null, seated: r?.seatHeight ?? null, riderFromSaddleMm: r?.seatHeight ? Math.round(Math.hypot(r.p[0] - on[0], r.p[1] + r.seatHeight - on[1], r.p[2] - on[2]) * 1000) : null,
      handsFromBarMm: n.hands ?? null, feetInItsFrame: n.feet ?? null, hipsUp: n.hips ?? null, others: n.others };
    rows.push(row); console.log(`NUMBERS ${JSON.stringify(row)}`);
  };
  const clip = await capture({ url: page.page, out: join(dir, 'ride.mp4'), size: '1280x720', fps: 60, hour: '16:30', preset: 'veryfast', step: true, shot: namedShot({ follow: body.ada }, { fromUs, toUs }), onStep: each, log: (s) => say('film', { note: String(s).replace(/https?:\S+/g, '<page>') }) });
  writeFileSync(join(dir, 'numbers.json'), JSON.stringify(rows));
  say('filmed', { seconds: clip.seconds, frames: clip.pacing?.frames, ticksShown: clip.pacing?.ticksShown, black: clip.blackFrames?.black ?? null, pageErrors: clip.pageErrors?.length });
  const ride = rows.filter((r) => r.seated), worst = (f) => Math.max(...ride.map(f).filter(Number.isFinite));
  say('WORST while seated', { rows: ride.length, bicycleFromWorldMm: worst((r) => r.fromWorldMm), riderFromSaddleMm: worst((r) => r.riderFromSaddleMm), handFromBarMm: worst((r) => Math.max(...Object.values(r.handsFromBarMm ?? {}))), pedals: 'the entry declares none' });
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 900) }); }
finally { closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
