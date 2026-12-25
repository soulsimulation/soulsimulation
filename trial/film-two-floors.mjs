// TRIAL, never merged (#9142): six real clients with fake minds build the rack of two bays and two floors, one join each,
// with no browser at all; the world keeps its own record. Afterwards the page plays pieces of that record at real speed
// and they are filmed uncut: a beam handed up, a 2x4 slid in above, a sheet onto the second floor, the finished rack.
//   node film-two-floors.mjs --repo <checkout, film-two-floors.patch applied> --out <folder> [--stub]
//        [--turns <folder of two-turns.mjs>] [--window <owner-window.mjs>] [--lapse]
// --stub: no browser and no turn: the build runs, the pieces are chosen, and each is read back from the record.
// --lapse: after the pieces a second turn, the whole build at eight times the speed (then six times more by ffmpeg).
import { mkdir, mkdtemp, writeFile, rm } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
import { parseArgs } from 'node:util';

const { values: o } = parseArgs({ options: { repo: { type: 'string' }, out: { type: 'string' }, turns: { type: 'string' }, window: { type: 'string' }, stub: { type: 'boolean', default: false }, lapse: { type: 'boolean', default: false } } });
const repo = resolve(o.repo), from = file => import(pathToFileURL(join(repo, file)).href);
const { placeSite, simulatedHarness } = await from('tools/playtest/rack-bay/site.mjs');
const { readPlan } = await from('tools/playtest/rack-bay/v1-build-plan.mjs');
const PLAN = 'mars:deck_row_2_storey_2', AT = { x: 4, z: 8.5 }, W = 1920, H = 1080;
const t0 = Date.now(), s = (t = Date.now()) => +((t - t0) / 1000).toFixed(1);
const say = (what, facts = {}) => console.log('FILM ' + JSON.stringify({ s: s(), what, ...facts }));
const id = v => String(v).replace(/\.(\d+)$/, '-$1'), kind = k => String(k).split('@')[0];

// Where each part lies, as in the served test of the same build (member_storeys.rs `lies`), m from the plan and mdeg.
function lies(label) {
  const [what, bayText, ...rest] = label.split('_'), bay = Number(bayText), upper = label.includes('upper'), out = bay === 1 ? -1 : 1, nth = Number(rest[0]);
  if (what === 'frame') return bay === 1 ? [2.9, -3.048, 270_000] : bay === 2 ? [-2.9, -3.048, 90_000] : [0, 6.5, 90_000];
  if (what === 'beam') return [(label.endsWith('_l') ? -1 : 1) * (4.9 + 1.3 * ['low', 'high', 'upper'].indexOf(rest[0])), out * 1.448, 0];
  if (what === 'joist') return [-out * (upper ? 5.6 : 2.7), 4 + (nth - 1), 0];
  return [out * (upper ? 5.9 : 3.1), -7.8 - 1.9 * (nth - 1), 0];
}
const slots = readPlan(PLAN).slots, names = Object.keys(slots);
const list = names.map((place, i) => { const [x, z, yaw] = lies(place); return { place, op: { op: 'place', name: i + 2, kind: slots[place].kinds[0], in: 'fixture-ground', at: [AT.x + x, 0, AT.z + z], ...(yaw ? { yaw } : {}), title: place.replaceAll('_', ' ') } }; });
const ok = (a, what) => { if (a?.ok !== true) throw Error(`${what}: ${a?.code ?? a?.receipt?.reason ?? 'failed'}`); return a; };

await mkdir(join(repo, '.local'), { recursive: true }); await mkdir(o.out, { recursive: true });
const dir = await mkdtemp(join(repo, '.local', 'two-floors-')), harness = await simulatedHarness(dir, undefined, { history: true });
let release = () => {}, code = 1;
try {
  const { god, addSeat, page, worldDir } = await harness.start();
  const site = await placeSite({ list, plan: PLAN, at: AT, god, dir }); say('the parts lie');
  // Bodies of the released catalogue, all of the standard size; one the world does not know leaves the body as it is.
  const SOULS = [['Foreman', null], ['Ada', 'ada'], ['Bo', 'kweku'], ['Cy', 'verdelis'], ['Di', 'nyx'], ['Eli', 'pip'], ['Fay', 'kalama']];
  const seats = [];
  for (const [i, [label, body]] of SOULS.entries()) {
    const seat = await addSeat(label);
    if (body) { const wore = await seat.cli('wear', body); if (wore?.ok !== true) say('kept its own body', { label, code: wore?.code ?? wore?.receipt?.reason ?? null }); }
    ok(await seat.cli('walk', i ? `${AT.x - 9.5},${AT.z - 3.5 + i}` : `${AT.x - 11.5},${AT.z}`, '--wait'), `walk ${label}`);
    seats.push(seat);
  }
  say('seven stand by');
  const describe = async () => ok(await god('describe'), 'describe').nodes ?? [];
  ok(await seats[0].cli('act', '--request-json', JSON.stringify(site.open)), 'propose');
  let build;
  for (const end = Date.now() + 60_000; !build;) {
    build = (await describe()).find(n => id(n.parent) === site.planId && kind(n.kind) === 'mars:carry_activity');
    if (!build && Date.now() > end) throw Error('no build opened'); if (!build) await sleep(500);
  }
  for (const seat of seats.slice(1)) { ok(await seat.cli('look'), 'look'); ok(await seat.cli('join', id(build.id)), 'join'); }
  const opened = Date.now(); say('six have joined');
  // Every place as it is filled; for each part when it last lay still before that, and on which side it went up.
  const stock = new Map(Object.entries(site.stock).map(([place, n]) => [n, { place, at: null, still: Date.now(), side: 0 }])), filled = [];
  for (let last = Date.now(); filled.length < names.length;) {
    const now = Date.now();
    for (const n of await describe()) {
      const part = stock.get(id(n.id)); if (!part || part.done) continue;
      const moved = part.at && Math.hypot(...n.at.map((v, k) => v - part.at[k])) > 0.02;
      if (id(n.parent) === site.planId && n.slot != null) {
        part.done = true; const place = names[n.slot - 1]; filled.push({ place, stock: part.place, lifted: part.still, filled: now, side: part.side || 1 }); last = now;
        say('filled', { n: filled.length, place, took: +((now - part.still) / 1000).toFixed(1) });
      } else if (!moved) part.still = now;
      else if (n.at[1] > 1.2) part.side = Math.sign(n.at[0] - AT.x);
      part.at = n.at;
    }
    if (now - last > 240_000) throw Error(`stopped at ${filled.length} of ${names.length}`);
    await sleep(1000);
  }
  const done = Date.now(); say('all parts are in', { minutes: +((done - opened) / 60_000).toFixed(1) });
  await sleep(6000);
  for (const seat of seats.slice(1)) ok(await seat.cli('leave', id(build.id)), 'leave');
  await sleep(20_000);

  // The pieces: of each kind the part that went up the quickest, from 3 s before it was lifted to 4 s after it lay.
  const best = test => filled.filter(f => test(f.place)).sort((a, b) => (a.filled - a.lifted) - (b.filled - b.lifted))[0];
  const upper = p => p.includes('upper'), z = place => AT.z + slots[place].at_mm[2] / 1000;
  const piece = (name, f) => { const to = f.filled + 4000, start = Math.max(f.lifted - 3000, to - 55_000), end = Math.sign(z(f.place) - AT.z) || 1;
    return { name, place: f.place, from: start, to, camera: { fixed: { position: [AT.x + f.side * 8.2, 3.4, z(f.place) + end * 6.4], target: [AT.x + f.side * 1.2, 2.5, z(f.place)], fov: 42 } } }; };
  const wide = k => ({ position: [AT.x + 10.5 - k, 3.6, AT.z + 9.5], target: [AT.x, 2.9, AT.z], fov: 42 });
  const TAKES = [piece('1-beam', best(p => p.startsWith('beam') && upper(p))), piece('2-two-by-four', best(p => p.startsWith('joist') && upper(p))), piece('3-sheet', best(p => p.startsWith('sheet') && upper(p))),
    { name: '4-finished', from: done + 14_000, to: done + 26_000, camera: { path: [{ at: 0, ...wide(0) }, { at: 12, ...wide(1.5) }] } }];
  const lapse = { name: '5-lapse', from: opened - 5000, to: done + 10_000, speed: 8, camera: { fixed: wide(0) } };
  await writeFile(join(o.out, 'marks.json'), JSON.stringify({ opened, done, filled, TAKES }, null, 1));
  for (const t of TAKES) say('piece', { name: t.name, place: t.place, seconds: (t.to - t.from) / 1000, fromMinute: +((t.from - opened) / 60_000).toFixed(1) });

  // The record is written a stretch at a time: wait until it reaches past the last piece, reading it as the page does.
  const { placesIn } = await from('tools/launch-video/v2-history.mjs');
  const read = t => placesIn({ history: join(worldDir, 'history'), fromUs: t.from * 1000, toUs: t.to * 1000 });
  for (const end = Date.now() + (o.stub ? 60_000 : 300_000); ;) {
    const got = await read(TAKES[3]).catch(e => ({ why: e.message }));
    if (got.next || (got.start ?? 0) + (got.length ?? 0) >= TAKES[3].to * 1000) break;
    if (Date.now() > end) {
      // A world where nothing moves any more writes its record on seldom. Without a film it is only told.
      const why = `the record does not reach the last piece: ${got.why ?? `it ends ${((TAKES[3].to * 1000 - (got.start ?? 0) - (got.length ?? 0)) / 1e6).toFixed(1)} s before that`}`.replaceAll(repo, '.');
      if (!o.stub) throw Error(why);
      say('the record', { why }); break;
    }
    await sleep(5000);
  }
  const bodies = new Set(seats.map(x => id(x.body))), back = [];
  for (const t of TAKES) { const got = await read(t).catch(e => { if (!o.stub) throw e; return { places: [] }; }), who = new Set(got.places.map(p => id(p.id)).filter(b => bodies.has(b)));
    back.push({ name: t.name, places: got.places.length, bodies: who.size }); }
  say('read back from the record', { back });
  if (!o.stub && back.some(b => b.bodies < 6 || b.places < 20)) throw Error('a piece is not in the record');

  if (!o.stub) {
    const { capture } = await from('tools/launch-video/capture.mjs'), { rangeShot } = await from('tools/launch-video/scene.mjs'), { launchArgs } = await from('tools/playtest/lib/platform.mjs');
    process.env.LV_CHROME_ARGS ??= launchArgs().args.join(' ');
    const url = new URL(page); url.searchParams.set('weather', 'clear');
    const take = async t => { const began = Date.now(), fromUs = t.from * 1000, toUs = t.to * 1000;
      const clip = await capture({ url: url.href, out: resolve(o.out, `${t.name}.mp4`), size: `${W}x${H}`, hour: '15:00', fps: 60, mbps: 40, preset: 'veryfast', speed: t.speed ?? 1, shot: rangeShot(t.camera, { fromUs, toUs, aspect: W / H }) });
      say('taken', { name: t.name, wall: (Date.now() - began) / 1000, fps: clip.pacing?.fps, over25ms: clip.pacing?.over25ms, black: clip.blackFrames, gpu: clip.gpu, pageErrors: clip.pageErrors?.length }); };
    const turn = async work => {
      if (o.window) await (await import(pathToFileURL(resolve(o.window)).href)).untilClosed(text => say(text));
      if (!o.turns) throw Error('--turns: no browser without its turn');
      release = await (await import(pathToFileURL(join(resolve(o.turns), 'two-turns.mjs')).href)).alone({ say: text => say(String(text)) });
      const began = Date.now(); try { for (const t of work) { if (Date.now() - began + (t.to - t.from) / (t.speed ?? 1) + 25_000 > 290_000) { say('left out, the turn would be too long', { name: t.name }); continue; } await take(t); } } finally { release(); release = () => {}; }
    };
    await turn(TAKES);
    if (o.lapse) { await turn([lapse]); const f = n => resolve(o.out, n);
      const r = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', f('5-lapse.mp4'), '-an', '-vf', 'setpts=PTS/6,fps=60', '-c:v', 'libx264', '-crf', '16', '-pix_fmt', 'yuv420p', f('5-lapse-short.mp4')]); say('time-lapse', { ok: r.status === 0 }); }
  }
  code = 0; say('ok');
} catch (e) { say('failed', { why: String(e.message ?? e).split('\n')[0].replaceAll(repo, '.') }); }
finally { release(); await harness.close().catch(() => say('something of the world could not be stopped')); if (code === 0) await rm(dir, { recursive: true, force: true }); }
process.exit(code);
