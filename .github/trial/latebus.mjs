// TRIAL, never merged: a page opened with the driver in a standing bus, and that opening's stream, whole. From: a car parked in the bus's next stop, what does the bus do?  From the film driver: a bus with nobody at its wheel stands at its stop; one Soul with a scripted mind gets on, one
// takes the wheel, and they ride; filmed from the world's own history on the page, frame by frame.
//   node .github/trial/film/wheel.mjs bus [--no-film]
import { appendFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
let bad = 0; const OUT = process.env.LATE_OUT, log = (l) => { console.log('LATE ' + l); appendFileSync(join(OUT, 'latebus.jsonl'), l + '\n'); };
const t0 = Date.now(), say = (note, facts = {}) => log(JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), note, ...facts }));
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
  const br = createRequire(process.cwd() + '/apps/web/package.json')('@playwright/test').chromium, B = await br.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const me = body.ada, ent = 'v2_' + String(me).replaceAll('-', '_');
  const where = () => { const n = now(), a = (n.yaw ?? 0) / 180000 * Math.PI; return (x, y, z) => [n.p[0] + x * Math.cos(a) + z * Math.sin(a), y, n.p[1] - x * Math.sin(a) + z * Math.cos(a)].map((q) => q.toFixed(2)).join(','); };
  const open = async (name, more = '') => {
    const at = where(), c = await B.newContext({ viewport: { width: 640, height: 360 }, serviceWorkers: 'block' }), p = await c.newPage(), t = Date.now(); let k = 0; mkdirSync(join(OUT, name), { recursive: true });
    c.on('response', async (r) => { const u = new URL(r.url()); if (!/\/(views|stream|v2)\//.test(u.pathname) || /\.(js|css|glb|wasm|png|jpg|ktx2)$/.test(u.pathname)) return; const i = k++; try { const b = await r.body(); writeFileSync(join(OUT, name, `${String(i).padStart(4, '0')}.bin`), b); appendFileSync(join(OUT, name, 'index.jsonl'), JSON.stringify({ i, ms: Date.now() - t, wall: Date.now(), status: r.status(), path: u.pathname, bytes: b.length }) + '\n'); } catch { /* the page went */ } });
    await p.goto(`${page.page}?hour=12:00&weather=clear&eye=${at(-3, 2.6, 13)}&at=${at(0, 1.2, 4)}${more}`, { waitUntil: 'domcontentloaded' }); say(`${name}: opened`, { bus: now() });
    await p.waitForFunction(() => !!window.__soulsV2?.souls?.size, null, { timeout: 120_000 }).catch(() => say(`${name}: no Souls`)); return p;
  };
  const look = async (p, name, i) => { say(name, { i, bus: now(), page: await p.evaluate((ent) => { const v = window.__soulsV2, c = v.takes?.chunks?.at(-1), t = c?.take; return { ready: window.__shotReady ?? null, server: v.takes?.serverTick, chunks: v.takes?.chunks?.length, last: c?.fromTick, unplaced: v.unplacedFrames, souls: [...v.souls.values()].map((s) => [s.name, s.doing, s.entityId]), track: t ? JSON.stringify(t.tracks?.[ent] ?? null).slice(0, 300) : null, keys: t ? Object.keys(t.tracks ?? {}).slice(0, 6) : null, changes: t ? JSON.stringify((t.changes ?? []).filter((x) => x[1] === ent)).slice(0, 700) : null, initial: t ? JSON.stringify(t.initial?.[ent] ?? t.entities?.[ent] ?? null).slice(0, 900) : null }; }, ent).catch((e) => ({ why: String(e).slice(0, 200) })) }); await p.screenshot({ path: join(OUT, `${name}-${i}.png`), timeout: 60_000 }).catch(() => {}); };
  const same = await open('same'); await look(same, 'same', 0);
  say('ada takes the wheel', { a: JSON.stringify(await ada.cli('act', `take_the_wheel:${ride}`, '--wait')).slice(0, 300), bus: now() });
  const [shot, plain] = await Promise.all([open('shot', '&shot=1'), open('plain')]);
  for (let i = 0; i < 6; i++) { await look(shot, 'shot', i); await look(plain, 'plain', i); await look(same, 'same', i + 1); await sleep(1500); }
  await until('it goes', () => !now().still, 60_000); await sleep(3000); say('it goes', now()); await shot.context().close(); await plain.context().close();
  const way = await open('way'); for (let i = 0; i < 4; i++) { await look(way, 'way', i); await sleep(1000); } await way.context().close();
  await until('it stands at the next stop', () => by(scene.next), 120_000); say('it stands at the next stop', now());
  const next = await open('next'); for (let i = 0; i < 5; i++) { await look(next, 'next', i); await look(same, 'same', i + 7); await sleep(1500); }
  await B.close().catch(() => {});
} catch (e) { if (e !== null) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 900) }); } }
finally { closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
