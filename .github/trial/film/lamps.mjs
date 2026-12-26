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

const what = 'bus', town = process.argv[2] === 'town', dir = resolve(`.local/lamps-${process.argv[2]}`), Q = Math.PI / 2;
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

import { createRequire } from 'node:module';
const { chromium } = createRequire(process.cwd() + '/apps/web/package.json')('@playwright/test');
let page; const seats = [], OUT = process.env.LOOKS_OUT ?? dir;
try {
  const { add, facts } = town ? {} : worldOf(world, dir);
  page = await startOldPage({ template: town ? 'worlds/templates/mars-bombay-beach.json' : world.template, ...(town ? {} : { add, facts }), dir: join(dir, 'world'), pinnedArtifacts: true, timeoutMs: 400_000, log: () => {} });
  const ada = await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: 'ada', name: 'Ada' }); seats.push(ada);
  await ada.cli('profile', 'name', 'Ada'); say('joined', { body: (await ada.join()).body });
  const found = ((await ada.cli('find', 'bus')).found ?? []); say('found', { rows: found.map((r) => [r.id, r.kind, r.name, r.at]) });
  const ride = found.find((r) => String(r.kind).includes('open_bus'))?.id; if (!ride) throw Error('no bus');
  const seen = new Map(); const viewer = await streamViewer({ world: page.world, onPart: (v) => { const n = v.nodes.get(pageKey(ride)); if (n) seen.set('n', { ...n }); for (const [id, b] of v.nodes) if (b.soul) seen.set('b', { id, parent: b.parent, slot: b.slot, kind: b.kind }); } });
  await viewer.until(() => seen.size > 0, 60_000);
  const { courseAt } = await import('replica');
  const now = () => { const r = seen.get('n'); if (r.course) { const v = courseAt(r.course, BigInt(Date.now() * 1000)); return { p: [Number(v[0]) / 1e6, Number(v[2]) / 1e6], still: [3, 4, 5].every((i) => Number(v[i]) === 0), yaw: Number(v[6]) }; } return { p: [r.pos[0] / 1e6, r.pos[2] / 1e6], still: true }; };
  const n0 = seen.get('n'); say('the bus as the stream has it', { kind: n0.kind, origin: n0.origin ?? null, entry: !!n0.entry, at: now() });
  const { take } = await import(join(process.env.LOOKS_ROOT, 'bin/line.mjs')), turn = await take({ who: 'l8', only: 0, run: process.env.LOOKS_RUN ?? '' }); process.env.LOOKS_CARD = String(turn.card);
  try {
    const b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage'] });
    const pic = async (name) => { const n = now(), a = (Number.isFinite(n.yaw) ? n.yaw : 0) / 180000 * Math.PI, at = (x, y, z) => [n.p[0] + x * Math.cos(a) + z * Math.sin(a), y, n.p[1] - x * Math.sin(a) + z * Math.cos(a)].map((q) => q.toFixed(2)).join(',');
      const c = await b.newContext({ viewport: { width: 1280, height: 720 } }), p = await c.newPage(); await p.goto(`${page.page}?shot=1&eye=${at(-3, 2.2, 12)}&at=${at(0, 1.2, 4)}&hour=22:00&weather=clear`, { waitUntil: 'commit' });
      await p.waitForFunction(() => window.__shotReady === true, null, { timeout: 60000 }).catch(() => say('not settled')); await p.waitForTimeout(3000); await p.screenshot({ path: join(OUT, `${process.argv[2]}-${name}.png`) }); say('pictured', { name, at: now(), who: seen.get('b') }); return { c, p }; };
    const s0 = await pic('nobody');
    const on = await ada.cli('act', `take_the_wheel:${ride}`, '--wait'); say('takes the wheel', { answer: code(on) });
    await sleep(1500); await s0.p.screenshot({ path: join(OUT, `${process.argv[2]}-driven-same-page.png`) }); say('same page', { at: now(), who: seen.get('b') });
    await (await pic('driven-new-page')).c.close();
    await b.close();
  } finally { turn.release(); }
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).slice(0, 900) }); }
finally { closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
