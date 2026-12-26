// TRIAL, never merged (#10926): a bus with nobody at its wheel stands at its stop; one Soul with a scripted mind gets on, one
// takes the wheel, and they ride; filmed from the world's own history on the page, frame by frame.
//   node .github/trial/film/wheel.mjs bus [--no-film]
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../../tools/playtest/arena/new-engine/seat.mjs';
import { closeViewers, pageKey, streamViewer } from '../../../tools/playtest/observer/new-engine/stream.mjs';
import { capture } from '../../../tools/launch-video/capture.mjs';
import { historyCovering, rangeShot, worldOf } from '../../../tools/launch-video/scene.mjs';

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
  const [brief, can] = [await seat.cli('brief'), await seat.cli('can', 'rise')];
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
  const stoodFrom = Date.now(), stood = now().p;
  await sleep(90_000);   // four times its own time at a stop
  must('after a minute and a half it stands where it did, with nobody at its wheel', now().still && Math.hypot(now().p[0] - stood[0], now().p[1] - stood[1]) < 0.01);
  words('what the act says of itself', await ada.cli('can', `take_the_wheel:${ride}`));
  const pieces = [{ name: 'stands', from: Date.now() - 4000, to: Date.now(), cam: { fixed: { position: [-1.2, 2.1, 35.2], target: [5.2, 1.2, 41.6], fov: 42 } } }];
  // Bo gets on: not refused; Ada takes the wheel.
  const begun = Date.now(); await sleep(500);
  const on = await bo.cli('act', `board:${ride}`, '--wait'); words('bo gets on with nobody at the wheel', on);
  must('bo is not refused', on?.ok === true);
  await told(bo, 'aboard, nobody at the wheel');
  const wheel = await ada.cli('act', `take_the_wheel:${ride}`, '--wait'); words('ada takes the wheel', wheel);
  must('ada is at the wheel', wheel?.ok === true);
  pieces.push({ name: 'gets-on', from: begun, to: Date.now() + 2500, cam: { fixed: { position: [-1.2, 2.1, 35.2], target: [5.2, 1.4, 41.6], fov: 48 } } });
  await until('it leaves the stop', () => !now().still, 60_000);
  const left = Date.now(), track = []; say('it leaves', now());
  await told(ada, 'at the wheel, under way');
  for (const end = left + 90_000; Date.now() < end && !by(scene.next, 30);) { track.push([Date.now(), now()]); await sleep(100); }
  must('it comes to the next stop', by(scene.next, 30)); say('it stands at the next stop', now());
  // Beside the driver as it goes, in the bus's own frame: ahead of it on its open side.
  const cos = (a) => Math.cos(a), sin = (a) => Math.sin(a), at = (n, [x, y, z]) => { const a = n.yaw / 180000 * Math.PI; return [n.p[0] + x * cos(a) + z * sin(a), y, n.p[1] - x * sin(a) + z * cos(a)]; };
  const ways = track.filter(([, n], k) => k % 5 === 0 && Number.isFinite(n.yaw));
  const t1 = ways[0][0];
  pieces.push({ name: 'drives', from: t1, to: ways.at(-1)[0], cam: { smooth: true, path: ways.map(([t, n]) => ({ at: (t - t1) / 1000, position: at(n, [-3.6, 2.35, 7.6]), target: at(n, [0.35, 1.5, 3.9]), fov: 44 })) } });
  await sleep(700);
  const arrived = Date.now() - 2500, off = await bo.cli('act', 'rise', '--wait'); words('bo gets off at another stop', off); must('bo is off', off?.ok === true);
  pieces.push({ name: 'gets-off', from: arrived, to: Date.now() + 1500, cam: { fixed: { position: [-60.5, 2.2, 75.5], target: [-52.6, 1.2, 66.5], fov: 48 } } });
  await until('it leaves that stop with ada', () => !now().still, 90_000);
  say('it goes on', now());
  await until('it stands at the third stop', () => by([-5, 90]), 120_000);
  await sleep(1500);
  const leaves = await ada.cli('act', 'rise', '--wait'); words('ada gets off', leaves); must('the driver is off', leaves?.ok === true);
  const third = now().p; await sleep(45_000);
  must('with its driver off it stays at that stop', now().still && Math.hypot(now().p[0] - third[0], now().p[1] - third[1]) < 0.01);
  words('ada looks at it', await ada.cli('look'));
  if (process.argv.includes('--no-film')) { say(bad ? 'red' : 'green'); throw null; }
  const { take } = await import(join(process.env.LOOKS_ROOT, 'bin/line.mjs')), OUT = process.env.LOOKS_OUT ?? dir;
  for (const { name, from, to, cam } of pieces) {
    const fromUs = from * 1000, toUs = to * 1000;
    await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs, toUs });
    const turn = await take({ who: 'n9', run: process.env.LOOKS_RUN ?? '' }); process.env.LOOKS_CARD = String(turn.card);
    try {
      const fps = Number(process.env.FILM_FPS ?? 60);
      const clip = await capture({ url: page.page, out: join(OUT, `${name}.mp4`), size: '1280x720', fps, hour: name === 'stands' ? '19:30' : '16:30', preset: 'veryfast', step: true, shot: rangeShot(cam, { fromUs, toUs, aspect: 1280 / 720 }), log: (t) => say('film', { note: String(t).replace(/https?:\S+/g, '<page>') }) });
      say('filmed', { name, seconds: clip.seconds, frames: clip.pacing?.frames, ticksShown: clip.pacing?.ticksShown, black: clip.blackFrames?.black ?? null, pageErrors: clip.pageErrors?.length });
    } catch (e) { bad = 1; say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn.release(); }
  }
} catch (e) { if (e !== null) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 900) }); } }
finally { closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
