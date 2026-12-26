// TRIAL, never merged (#10926): a bus with nobody at its wheel stands at its stop; one Soul with a scripted mind gets on, one
// takes the wheel, and they ride; filmed from the world's own history on the page, frame by frame.
//   node .github/trial/film/wheel.mjs bus [--no-film]
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { closeViewers, pageKey, streamViewer } from '../../tools/playtest/observer/new-engine/stream.mjs';
import { capture } from '../../tools/launch-video/capture.mjs';
import { historyCovering, rangeShot, worldOf } from '../../tools/launch-video/scene.mjs';

const what = process.argv[2] ?? 'bus', dir = resolve(`.local/film-${what}`), Q = Math.PI / 2;
rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
let bad = 0;
const t0 = Date.now(), say = (note, facts = {}) => console.log(JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), note, ...facts }));
const code = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.receipt?.reason ?? a?.reason ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.raw ?? '').slice(0, 200)}`);

/** The bus's round, its corners on circles of 12 m, from before the first stop and back there. */
function round() {
  const [x0, x1, z0, z1, c] = [-50, 40, 42, 86, 12], out = [[34, z0]];
  for (const [x, z, from] of [[x0 + c, z0 + c, 270], [x0 + c, z1 - c, 180], [x1 - c, z1 - c, 90], [x1 - c, z0 + c, 0]]) {
    // the last corner ends where the way began: its points come before the first one
    for (let k = 0; k <= 6; k++) { const a = ((from - 15 * k) * Math.PI) / 180; out.push([+(x + c * Math.cos(a)).toFixed(2), +(z + c * Math.sin(a)).toFixed(2)]); }
  }
  out[0] = [28, z0]; out.push([28, z0]);
  return out;
}
/** What `seat` is told of the ride it is in, from its own client: by `brief`, and by `can rise`. */
async function told(seat, when) {
  const words = (a) => [...new Set(JSON.stringify(a ?? null).match(/aboard [^"]*/g) ?? [])];
  const [brief, can] = [await seat.cli('look'), await seat.cli('can', 'rise')];
  say(`${seat.label} is told, ${when}`, { brief: words(brief).slice(0, 3), can: [can?.verdict ?? can?.can ?? null, can?.reason ?? null, ...words(can).slice(0, 2)] });
  return [...words(brief), ...words(can)];
}
const must = (what, so) => { if (!so) { bad = 1; } say(`${so ? 'yes' : 'NO'}: ${what}`); };
const place = (def, name, p, r = 0, more = {}) => ({ op: 'place', def, name, p, r: +r.toFixed(4), ...more });
const SCENES = {
  bus: {
    first: { def: 'core/open-bus@1', entry: 'eden:open_bus', name: 'camp-bus' }, ride: 'camp-bus',
    add: [
      { op: 'place', def: 'core/road@1', name: 'camp-round', shape: { path: round() }, params: { width: 7 } },
      place('core/open-bus@1', 'camp-bus', [24, 42], -Q),
      place('core/tram-stop@1', 'camp-stop', [6, 38], Q), place('core/tram-stop@1', 'west-stop', [-54, 66], 2 * Q),
      place('core/tram-stop@1', 'south-stop', [-5, 90], -Q), place('core/tram-stop@1', 'east-stop', [44, 64], 0),
    ],
    stop: [6, 38], next: [-54, 66], wait: [[3.5, 39.2], [8.5, 39.2]],
  },
  train: {
    ride: 'camp-wagon-1', second: 'camp-wagon-2',
    add: [
      { op: 'place', def: 'core/railway@1', name: 'camp-railway', shape: { path: [[-95, 60], [0, 60], [50, 85], [115, 85]] } },
      place('core/locomotive@2', 'camp-engine', [-37, 60], Q),
      place('core/rail-wagon@2', 'camp-wagon-1', [-43.345, 60], Q), place('core/rail-wagon@2', 'camp-wagon-2', [-47.685, 60], Q),
      place('core/tram-stop@1', 'camp-halt', [-45, 56.8], Q), place('core/tram-stop@1', 'hill-halt', [90, 81.8], Q),
    ],
    stop: [-45, 56.8], next: [90, 81.8], wait: [[-45, 57.9], [-49.5, 57.9]],
  },
};
const scene = SCENES[what];
if (!scene) throw Error(`no scene ${what}`);

/** The camp without the stones and cacti where the way goes; some of them back beside it. */
function template() {
  const t = JSON.parse(readFileSync('worlds/templates/mars-camp.json', 'utf8'));
  for (const b of t.batches) for (const o of b.ops ?? []) {
    if (o.name === 'desert-scatter-2') o.shape = { area: what === 'bus' ? [[-34, 54], [24, 54], [24, 74], [-34, 74]] : [[-90, 66], [0, 66], [20, 90], [-90, 90]] };
    if (o.name === 'desert-scatter-4' && what === 'train') o.shape = { area: [[34, -32], [90, -32], [90, 30], [34, 30]] };
  }
  const f = join(dir, 'template.json'); writeFileSync(f, JSON.stringify(t)); return f;
}
const row = (def, entry) => ({ def, entry, forms: 'own' });
const rows = [row('core/open-bus@1', 'eden:open_bus'), row('core/tram-stop@1', 'eden:tram_stop'), row('core/locomotive@2', 'eden:locomotive'), row('core/rail-wagon@2', 'eden:rail_wagon')]
  .filter((r) => scene.add.some((o) => o.def === r.def));
const world = { template: template(), map: 'content/worlds/mars/map.json', rows, add: scene.add };
if (process.argv.includes('--facts')) {
  const { facts } = worldOf(world, dir), f = JSON.parse(readFileSync(typeof facts === 'string' ? facts : facts.file ?? join(dir, 'facts.json'), 'utf8'));
  for (const t of f.things.filter((x) => scene.add.some((o) => o.name === x.name))) console.log(JSON.stringify(t).slice(0, 420));
  process.exit(0);
}
let page; const seats = [];
try {
  const { add, facts } = worldOf(world, dir);
  page = await startOldPage({ template: world.template, add, facts, dir: join(dir, 'world'), pinnedArtifacts: true, timeoutMs: 400_000, log: () => {} });
  say('the world and its page run');
  const [ada, bo] = [await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: 'ada', name: 'Ada' }), await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: 'bo', name: 'Bo' })];
  seats.push(ada, bo);
  // Named as an owner's agent names its Soul: without one it does not come into the world.
  const body = {};
  for (const s of seats) {
    const named = await s.cli('profile', 'name', s.label === 'ada' ? 'Ada' : 'Bo');
    const joined = await s.join();
    body[s.label] = joined.body;
    if (!joined.body) throw new Error(`${s.label} has no body: ${JSON.stringify([named, joined.answer]).slice(0, 900)}`);
  }
  say('two Souls joined', { ada: !!body.ada, bo: !!body.bo });
  const walked = await Promise.all(seats.map((s, k) => s.cli('walk', scene.wait[k].join(','), '--wait')));
  say('both wait at the stop', { answers: walked.map(code) });
  const kind = what === 'bus' ? 'bus' : 'wagon';
  const all = ((await ada.cli('find', kind)).found ?? []).filter((r) => !String(r.kind).startsWith('souls:body'));
  say('found', { rows: all.map((r) => [r.id, r.kind, r.name, r.at]) });
  const rides = all.filter((r) => String(r.kind).includes(kind)).map((r) => r.id);
  if (!rides.length) throw Error(`no ${kind} is found`);
  const ride = rides[0], other = rides[1] ?? rides[0], seen = new Map();
  const viewer = await streamViewer({ world: page.world, onPart: (v) => { for (const id of new Set([ride, other])) { const n = v.nodes.get(pageKey(id)); if (n) seen.set(id, { course: n.course ?? null, pos: n.pos }); } } });
  await viewer.until(() => seen.size > 0, 60_000);
  const { courseAt } = await import('replica');
  const now = (id = ride) => { const r = seen.get(id); if (r.course) { try { const v = courseAt(r.course, BigInt(Date.now() * 1000)); return { p: [Number(v[0]) / 1e6, Number(v[2]) / 1e6], still: [3, 4, 5].every((i) => Number(v[i]) === 0), yaw: v[6] === undefined ? null : Number(v[6]) }; } catch (e) { return { p: r.pos.map((x) => x / 1e6), still: true, not: String(e) }; } } return { p: [r.pos[0] / 1e6, r.pos[2] / 1e6], still: true, course: false }; };
  const by = ([x, z], r = 14) => { const n = now(); return n.still && Math.hypot(n.p[0] - x, n.p[1] - z) < r; };
  const until = async (what, so, ms) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) if (so()) return true; bad = 1; say(`never: ${what}`, now()); return false; };
  say('it is', now());
  // Nobody at the wheel: put down between two stops, it has come to the next one and stands there.
  await until('it stands at the stop', () => by(scene.stop), 200_000);
  say('it stands at the stop', now());
  const words = (what, a) => say(`WORDS ${what}`, { words: JSON.stringify(a).slice(0, 1500) });
  // The client's own words for it (its branch: SOUL_CLIENT_SRC).
  const aboard = async (seat, when) => { const b = JSON.stringify(await seat.cli('look')); const w = /"[^"]*(?:aboard|wheel)(?:[^"\\]|\\.)*"/g; say(`TOLD ${seat.label} ${when}`, { words: [...new Set(b.match(w) ?? [])].slice(0, 4) }); return b; };
  const has = (what, text, re) => must(`${what}: ${re}`, re.test(typeof text === 'string' ? text : JSON.stringify(text)));
  let r = await bo.cli('act', `board:${ride}`, '--wait'); words('bo boards', r); must('bo is aboard', r?.ok === true);
  has('bo hears that nobody drives', await aboard(bo, 'aboard, nobody drives'), /nobody drives it/);
  r = await bo.cli('act', 'drive:40,64', '--wait'); words('bo asks to drive to a point', r); has('the wheel is free, and the stop nearest to the point', r, /wheel is free.*rise at east-stop/);
  // a) from another seat: told to rise first, with one command for both, and that command does it
  const bySeat = async (seat, r, name) => {
    has(`${name}: told to rise first`, r, /in another seat: rise at a stop, then take the wheel/);
    const parts = [...String(r?.try?.command ?? '').matchAll(/'([^']*)'/g)].map((m) => m[1]); must(`${name}: one command for both`, parts.length === 2);
    words(`${name}: the command`, await seat.cli('plan', ...parts));
    let sits = false; const t = Date.now(); while (!sits && Date.now() - t < 60_000) { await sleep(1000); sits = /you sit at its wheel/.test(JSON.stringify(await seat.cli('look'))); }
    must(`${name}: at the wheel by that one command, after ${Math.round((Date.now() - t) / 1000)} s`, sits); await aboard(seat, `after ${name}`);
  };
  r = await bo.cli('act', `drive:${ride}`, '--wait'); words('A: bo, seated, asks for the wheel', r); await bySeat(bo, r, 'A');
  r = await bo.cli('act', 'drive:40,64', '--wait'); words('bo, the driver, asks for a point', r); has('told it goes by itself', r, /goes from stop to stop/);
  r = await ada.cli('act', `board:${ride}`, '--wait'); words('ada boards', r); must('ada is aboard', r?.ok === true);
  await until('it leaves', () => !now().still, 60_000); await sleep(1500);
  // b) under way: a rider's way to the wheel; and the driver's to another seat
  await aboard(ada, 'under way, rider'); await aboard(bo, 'under way, driver');
  const t = Date.now(); r = await ada.cli('act', `take_the_wheel:${ride}`, '--wait'); words('B: ada asks for the wheel under way', r); must(`B: an answer within a minute, a refusal (${Math.round((Date.now() - t) / 1000)} s)`, Date.now() - t < 60_000 && r?.ok !== true);
  must('it stands at the west stop', await until('west', () => by(scene.next), 90_000)); await sleep(800);
  r = await bo.cli('act', 'rise', '--wait'); words('bo gets off', r); must('bo is off', r?.ok === true);
  const off = Date.now(); let heard = false; while (!heard && Date.now() - off < 15_000) { heard = /nobody drives it/.test(JSON.stringify(await ada.cli('look'))); if (!heard) await sleep(250); }
  must(`ada hears that nobody drives, ${((Date.now() - off) / 1000).toFixed(1)} s after bo got off`, heard); await aboard(ada, 'at the stop, the driver gone');
  r = await bo.cli('act', `board:${ride}`, '--wait'); words('bo gets on again', r); must('bo rides', r?.ok === true);
  r = await ada.cli('act', `drive:${ride}`, '--wait'); words('A again: ada, seated, asks for the wheel', r); await bySeat(ada, r, 'A again');
  must('it goes on with ada', await until('it leaves', () => !now().still, 60_000));
  // c) the driver's client is gone: the rider is told that she has the wheel and is away, never that it is free
  const gone = Date.now(); await ada.stop(); say('ada has gone: her client is ended');
  const lines = new Map(); let stood = null;
  while (!stood && Date.now() - gone < 420_000) {
    const text = JSON.stringify(await bo.cli('look')), said = [...new Set(text.match(/aboard (?:[^"\\]|\\.)*/g) ?? [])].join(' | ');
    const plain = said.replace(/\d+ s/g, 'n s'); if (!lines.has(plain)) { lines.set(plain, 1); say(`TOLD bo ${Math.round((Date.now() - gone) / 1000)} s after ada went`, { words: said }); }
    if (/nobody drives it/.test(said)) { must('bo is never told that nobody drives it, or to take the wheel', false); break; }
    if (/has its wheel and is away, so it stands here until they are back or leave it/.test(said)) stood = Date.now();
    else await sleep(1000);
  }
  must(`bo is told that ada is away, at the stop, ${stood ? Math.round((stood - gone) / 1000) : '-'} s after she went`, !!stood); say('it is', now());
  r = await bo.cli('act', `drive:${ride}`, '--wait'); words('C: bo asks for the wheel', r); has('C', r, /has the wheel of .* and is away, so it stands at its stop until they are back or leave it/); must('C: no advice to take the wheel', !/take_the_wheel|act drive:/.test(JSON.stringify(r?.try ?? '') + (r?.detail ?? '')));
  r = await bo.cli('act', 'drive:40,64', '--wait'); words('C: bo asks for a point', r); has('C', r, /is away, so it stands at its stop .*: rise at that stop and walk from there/);
  r = await bo.cli('can', 'rise'); words('C: bo asks whether it can rise', r);
  const back = await aboard(ada, 'just back'); must('ada, back, is told that she has the wheel and not that nobody drives', /you sit at its wheel/.test(back) && !/nobody drives it/.test(back));
  must('it goes on once ada is back', await until('it leaves', () => !now().still, 90_000));
  const again = await aboard(bo, 'ada is back'); must('bo is no longer told that she is away', !/is away|nobody drives/.test(again));
  const pieces = [];
  if (process.argv.includes('--no-film')) { say(bad ? 'red' : 'green'); throw null; }
  const { take } = await import(join(process.env.LOOKS_ROOT, 'bin/line.mjs')), OUT = process.env.LOOKS_OUT ?? dir;
  for (const { name, from, to, cam, hour } of pieces) {
    const fromUs = from * 1000, toUs = to * 1000;
    await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs, toUs });
    const turn = await take({ who: 'l8', only: 0, run: process.env.LOOKS_RUN ?? '' }); process.env.LOOKS_CARD = String(turn.card);
    try {
      const fps = Number(process.env.FILM_FPS ?? 60);
      const clip = await capture({ url: page.page, out: join(OUT, `${name}.mp4`), size: '1280x720', fps, hour: hour ?? (name === 'stands' ? '19:30' : '16:30'), preset: 'veryfast', step: true, shot: rangeShot(cam, { fromUs, toUs, aspect: 1280 / 720 }), log: (t) => say('film', { note: String(t).replace(/https?:\S+/g, '<page>') }) });
      say('filmed', { name, seconds: clip.seconds, frames: clip.pacing?.frames, ticksShown: clip.pacing?.ticksShown, black: clip.blackFrames?.black ?? null, pageErrors: clip.pageErrors?.length });
    } catch (e) { bad = 1; say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn.release(); }
  }
} catch (e) { if (e !== null) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 900) }); } }
finally { closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
