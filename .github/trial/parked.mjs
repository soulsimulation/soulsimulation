// TRIAL, never merged (#10926): a car parked in the bus's next stop, what does the bus do?  From the film driver: a bus with nobody at its wheel stands at its stop; one Soul with a scripted mind gets on, one
// takes the wheel, and they ride; filmed from the world's own history on the page, frame by frame.
//   node .github/trial/film/wheel.mjs bus [--no-film]
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { pairCreator } from '../../tools/playtest/rack-bay/rack-bay.mjs';
import { createRequire } from 'node:module';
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
  const extra = [], ride = rides[0], other = rides[1] ?? rides[0], seen = new Map();
  const viewer = await streamViewer({ world: page.world, onPart: (v) => { for (const id of new Set([ride, other, ...extra])) { const n = v.nodes.get(pageKey(id)); if (n) seen.set(id, { course: n.course ?? null, pos: n.pos }); } } });
  await viewer.until(() => seen.size > 0, 60_000);
  const { courseAt } = await import('replica');
  const now = (id = ride) => { const r = seen.get(id); if (r.course) { try { const v = courseAt(r.course, BigInt(Date.now() * 1000)); return { p: [Number(v[0]) / 1e6, Number(v[2]) / 1e6], still: [3, 4, 5].every((i) => Number(v[i]) === 0), yaw: v[6] === undefined ? null : Number(v[6]) }; } catch (e) { return { p: r.pos.map((x) => x / 1e6), still: true, not: String(e) }; } } return { p: [r.pos[0] / 1e6, r.pos[2] / 1e6], still: true, course: false }; };
  const by = ([x, z], r = 14) => { const n = now(); return n.still && Math.hypot(n.p[0] - x, n.p[1] - z) < r; };
  const until = async (what, so, ms) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) if (so()) return true; bad = 1; say(`never: ${what}`, now()); return false; };
  say('it is', now());
  await until('it stands at the stop', () => by(scene.stop), 200_000); say('it stands at the stop', now());
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir });
  let ground = null; for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  const put = await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:open_car', in: ground, at: [-50, 0, 66], yaw: 0 }])); say('a car put down on the road in the next stop', { put: JSON.stringify(put).slice(0, 500) });
  let car; for (let i = 0; i < 40 && !car; i++) { car = ((await ada.cli('find', 'car')).found ?? []).find((r) => /open_car/.test(r.kind))?.id; if (!car) await sleep(1000); } say('car', { car }); extra.push(car);
  say('bo gets on', { a: JSON.stringify(await bo.cli('act', `board:${ride}`, '--wait')).slice(0, 300) });
  say('ada takes the wheel', { a: JSON.stringify(await ada.cli('act', `take_the_wheel:${ride}`, '--wait')).slice(0, 300) });
  // Both boxes on the ground: the bus 10 m by 2.6, the car 3.7 by 1.7, each about its own middle; the least way between the bus's middle line and the car's box.
  const gap = () => { const b = now(), c = now(car), a = (b.yaw ?? 0) / 180000 * Math.PI; let g = 1e9; for (let l = -5; l <= 5; l += 0.25) for (let w = -1.3; w <= 1.3; w += 0.26) { const x = b.p[0] + w * Math.cos(a) + l * Math.sin(a), z = b.p[1] - w * Math.sin(a) + l * Math.cos(a); g = Math.min(g, Math.hypot(Math.max(0, Math.abs(x - c.p[0]) - 0.85), Math.max(0, Math.abs(z - c.p[1]) - 1.85))); } return +g.toFixed(2); };
  const br = createRequire(process.cwd() + '/apps/web/package.json')('@playwright/test').chromium, B = await br.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const p = await (await B.newContext({ viewport: { width: 960, height: 540 } })).newPage(); mkdirSync(process.env.LATE_OUT, { recursive: true });
  await p.goto(`${page.page}?hour=12:00&weather=clear&eye=-34,5,66&at=-50,1,66`, { waitUntil: 'domcontentloaded' }).catch((x) => say('page', { why: String(x).slice(0, 200) }));
  const watch = async (name, secs) => { let least = 1e9, last = ''; const from = Date.now(); while (Date.now() - from < secs * 1000) { const n = now(), g = gap(); least = Math.min(least, g); const s = `${n.still} ${n.p.map((v) => v.toFixed(0))}`; if (s !== last && (n.still || Date.now() % 5 === 0 || g < 12)) say(name, { still: n.still, bus: n.p, gap: g }); last = s; await sleep(500); } say(`${name}: least gap`, { least, end: now(), car: now(car) }); await p.screenshot({ path: join(process.env.LATE_OUT, `${name.replaceAll(' ', '-')}.png`), timeout: 90_000 }).catch(() => {}); };
  await watch('car in the stop', 40); await told(bo, 'with a car in the stop');
  say('bo rises', { a: JSON.stringify(await bo.cli('act', 'rise', '--wait')).slice(0, 400) });
  say('the car is taken away', { a: JSON.stringify(await god('batch', JSON.stringify([{ op: 'remove', node: car }]))).slice(0, 300) });
  await watch('after the car is gone', 60);
  // A Soul on the road, where the bus comes by on its way: Bo, off the bus, walks onto the line between two stops and stands there.
  const goes = await bo.cli('walk', '-5,86', '--wait'); say('bo walks onto the road', { a: JSON.stringify(goes).slice(0, 400) });
  const him = () => { const f = seen.get(body.bo); return f?.pos ?? null; }; extra.push(body.bo);
  const until2 = Date.now() + 200_000; let least = 1e9, held = 0, lastAt = null;
  while (Date.now() < until2) { const n = now(), a = (n.yaw ?? 0) / 180000 * Math.PI, dx = -5 - n.p[0], dz = 86 - n.p[1], l = dx * Math.sin(a) + dz * Math.cos(a), w = dx * Math.cos(a) - dz * Math.sin(a), g = Math.hypot(Math.max(0, Math.abs(l) - 5), Math.max(0, Math.abs(w) - 1.3)); if (g < least) least = g; if (n.still && g < 20) { if (!held) { held = Date.now(); say('it stands near bo', { bus: n.p, gap: +g.toFixed(2) }); say('ada is told', { a: JSON.stringify(await ada.cli('look')).slice(0, 700) }); } } else if (held) { say('it goes again', { stood: +((Date.now() - held) / 1000).toFixed(0), gap: +g.toFixed(2) }); held = 0; } lastAt = n; await sleep(400); }
  say('a Soul on the road: least gap to where it was asked to stand', { least: +least.toFixed(2), end: lastAt, bo: JSON.stringify(him()) , look: JSON.stringify(await bo.cli('look')).slice(0, 500) });
  await p.screenshot({ path: join(process.env.LATE_OUT, 'soul-on-the-road.png'), timeout: 90_000 }).catch(() => {}); await B.close().catch(() => {});
} catch (e) { if (e !== null) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 900) }); } }
finally { closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
