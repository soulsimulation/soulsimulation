// TRIAL, never merged (#10182): two Souls with scripted minds get on a thing that goes from stop to stop beside a camp and
// one gets off at the next stop; filmed from the world's own history on the page, frame by frame.
//   node .github/trial/film/line.mjs bus|train [seconds at most]
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../../tools/playtest/arena/new-engine/seat.mjs';
import { closeViewers, pageKey, streamViewer } from '../../../tools/playtest/observer/new-engine/stream.mjs';
import { capture } from '../../../tools/launch-video/capture.mjs';
import { historyCovering, namedShot, worldOf } from '../../../tools/launch-video/scene.mjs';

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
  if (by(scene.stop)) await until('it leaves the stop', () => !by(scene.stop), 60_000);
  // In the Soul's own lines, word for word: waiting, getting on, on the way, asking for the stop, getting off.
  const words = (what, a) => say(`WORDS ${what}`, { words: JSON.stringify(a).slice(0, 1500) });
  words('ada waits at the stop and asks to get on', await ada.cli('act', `board:${ride}`, '--wait'));
  await until('it stands at the stop', () => by(scene.stop), 400_000);
  say('it stands at the stop', now());
  await sleep(what === 'bus' ? 6000 : 4000);
  const from = Date.now();
  await sleep(1000);
  const on = await Promise.all([ada.cli('act', `board:${ride}`, '--wait'), bo.cli('act', `board:${other}`, '--wait')]);
  say('both get on', { answers: on.map(code) }); bad ||= on.some((a) => a?.ok !== true) ? 1 : 0;
  await until('it leaves the stop', () => !now().still, 60_000);
  const left = Date.now(); say('it leaves', now());
  words('ada got on', on[0]);
  const way = await told(ada, 'under way'), told_s = Number(way.join(' ').match(/next stop [^;]*? in (\d+) s/)?.[1] ?? NaN), asked = Date.now();
  must('under way the next stop is named with its time', Number.isFinite(told_s));
  const looks = await ada.cli('look'); say('WORDS ada looks round on the way', { doing: looks?.doing ?? null, ride: looks?.ride ?? null });
  must('look says the next stop, when, and how to get off', /next stop \S+ in \d+ s: rise there to get off/.test(looks?.ride ?? ''));
  const early = await ada.cli('act', 'rise', '--wait'); words('ada asks to get off on the way', early);
  must('between two stops nobody gets off, and it says at which stop and when', early?.ok !== true && /\d+ ?s/.test(JSON.stringify(early)));
  await until('it stands at the next stop', () => by(scene.next), 90_000);
  say('it stands at the next stop', { afterItLeft: (Date.now() - left) / 1000, asTold: told_s, afterItSaid: (Date.now() - asked) / 1000 });
  must('it comes when it said, to 3 s', Math.abs((Date.now() - asked) / 1000 - told_s) < 3);
  await sleep(700);
  await told(ada, 'at the next stop');
  must('at the stop it says that she can get off', (await ada.cli('can', 'rise'))?.verdict === 'yes');
  const off = await ada.cli('act', 'rise', '--wait'); words('ada gets off at the stop', off); say('ada gets off', { answer: code(off), at: now() }); bad ||= off?.ok !== true ? 1 : 0;
  must('off it, she is told where she stands and that it goes on', /on the ground at \S+; it (goes on|waits)/.test(off?.off ?? ''));
  await sleep(3000);
  const to = Date.now(), fromUs = from * 1000, toUs = to * 1000;
  say('the ride is over', { seconds: (to - from) / 1000 });
  await until('it leaves that stop', () => !now().still, 60_000);
  await sleep(1500);
  must('bo is still aboard as it goes on', (await told(bo, 'under way again')).some((w) => /^aboard .*under way/.test(w)));
  must('ada is not', (await told(ada, 'under way again, off it')).length === 0);
  await sleep(4000);
  const again = await ada.cli('act', `board:${ride}`, '--wait');
  say('ada asks for a place in it while it is away', { answer: code(again), next: JSON.stringify(again?.next ?? again?.try ?? again?.hint ?? null).slice(0, 300) });
  must('she is refused with when it is back', again?.ok !== true && /\d+ ?s/.test(JSON.stringify(again)));
  if (process.argv.includes('--no-film')) { say(bad ? 'red' : 'green'); throw null; }
  await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs, toUs });
  const shots = { follow: { follow: body.ada } };
  for (const [name, cam] of Object.entries(shots)) {
    const clip = await capture({ url: page.page, out: join(dir, `${what}-${name}.mp4`), size: '1280x720', fps: 60, hour: '16:30', preset: 'veryfast', step: true, shot: namedShot(cam, { fromUs, toUs }), log: (s) => say('film', { note: String(s).replace(/https?:\S+/g, '<page>') }) });
    say('filmed', { name, seconds: clip.seconds, frames: clip.pacing?.frames, ticksShown: clip.pacing?.ticksShown, black: clip.blackFrames?.black ?? null, pageErrors: clip.pageErrors?.length });
  }
} catch (e) { if (e !== null) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 900) }); } }
finally { closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
