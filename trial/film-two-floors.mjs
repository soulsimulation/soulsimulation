// TRIAL, never merged (#9142): six real clients with fake minds build the rack of two bays and two floors, one join each,
// with no browser at all; the world keeps its own record. Afterwards the page plays pieces of that record at real speed
// and they are filmed uncut: a beam handed up, a 2x4 slid in above, a sheet onto the second floor, the finished rack.
//   node trial/film-two-floors.mjs --repo . --out <folder> [--until <minutes>]
// N32's way: the world stands on after the build, and asks laid into <out>/asks are filmed out of its record.
import { appendFile, mkdir, mkdtemp, readFile, readdir, rename, writeFile, rm } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
import { parseArgs } from 'node:util';

const { values: o } = parseArgs({ options: { repo: { type: 'string' }, out: { type: 'string' }, turns: { type: 'string' }, window: { type: 'string' }, stub: { type: 'boolean', default: false }, until: { type: 'string', default: '80' } } });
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

await mkdir(o.out, { recursive: true });
const dir = await mkdtemp(join(resolve(o.out), 'w-')), harness = await simulatedHarness(dir, undefined, { history: true });
let code = 1, seen = false, busy = false; const lines = [];
/** While the world stands: every file <out>/asks/<name>.json is a list of takes (n32-take.mjs), done in turn, one browser. */
function asks({ page, worldDir }) {
  const url = new URL(page); url.searchParams.set('weather', 'clear');
  const folder = join(resolve(o.out), 'asks');
  void (async () => {
    await mkdir(folder, { recursive: true });
    for (;; await sleep(1000)) {
      const name = (await readdir(folder)).filter(f => f.endsWith('.json')).sort()[0]; if (!name) continue;
      busy = true;
      try {
        const ask = JSON.parse(await readFile(join(folder, name), 'utf8')); await rename(join(folder, name), join(folder, `${name}.done`)); say('ask', { name, takes: ask.takes?.length ?? 0 });
        if (ask.read) { const { placesIn } = await from('tools/launch-video/v2-history.mjs'); const got = await placesIn({ history: join(worldDir, 'history'), fromUs: ask.read.from * 1000, toUs: ask.read.to * 1000 }); await writeFile(join(o.out, `${name}.places`), JSON.stringify(got, (k, v) => (typeof v === 'bigint' ? Number(v) : v instanceof Map ? [...v] : v))); say('read', { places: got.places.length }); }
        if (ask.takes?.length) { const { takes } = await import('./n32-take.mjs'); await takes(ask.takes, { url: url.href, out: resolve(o.out), say, ...ask.options }); }
      } catch (e) { say('ask failed', { name, why: String(e.message ?? e).split('\n')[0] }); await rename(join(folder, name), join(folder, `${name}.bad`)).catch(() => {}); }
      busy = false;
    }
  })();
}
try {
  const { god, addSeat, page, worldDir } = await harness.start();
  seen = true; const site = await placeSite({ list, plan: PLAN, at: AT, god, dir }); say('the parts lie');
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
  const opened = Date.now(); say('six have joined', { opened });
  const marks = extra => writeFile(join(o.out, 'marks.json'), JSON.stringify({ at: AT, opened, filled, bodies: seats.map(x => id(x.body)), ...extra }, null, 1));
  asks({ page, worldDir });
  // Every place as it is filled; for each part when it last lay still before that, and on which side it went up.
  const stock = new Map(Object.entries(site.stock).map(([place, n]) => [n, { place, at: null, still: Date.now(), side: 0 }])), filled = [];
  for (let last = Date.now(); filled.length < names.length;) {
    const now = Date.now();
    for (const n of await describe()) {
      const part = stock.get(id(n.id)); if (!part || part.done) continue;
      const moved = part.at && Math.hypot(...n.at.map((v, k) => v - part.at[k])) > 0.02;
      if (id(n.parent) === site.planId && n.slot != null) {
        part.done = true; const place = names[n.slot - 1]; filled.push({ place, stock: part.place, lifted: part.still, filled: now, side: part.side || 1 }); last = now;
        void marks({}); say('filled', { n: filled.length, place, took: +((now - part.still) / 1000).toFixed(1) });
      } else if (!moved) part.still = now;
      else if (n.at[1] > 1.2) part.side = Math.sign(n.at[0] - AT.x);
      if (moved) lines.push(JSON.stringify([now, part.place, ...n.at, n.parent === undefined ? null : id(n.parent)]));
      part.at = n.at;
    }
    if (lines.length) await appendFile(join(o.out, 'moves.jsonl'), lines.splice(0).join('\n') + '\n');
    if (now - last > 240_000) { say('stopped', { at: filled.length, of: names.length }); break; }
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
  await marks({ done, TAKES });
  for (const t of TAKES) say('piece', { name: t.name, place: t.place, seconds: (t.to - t.from) / 1000, fromMinute: +((t.from - opened) / 60_000).toFixed(1) });

  // The record is written a stretch at a time: wait until it reaches past the last piece, reading it as the page does.
  const { placesIn } = await from('tools/launch-video/v2-history.mjs');
  const read = t => placesIn({ history: join(worldDir, 'history'), fromUs: t.from * 1000, toUs: t.to * 1000 });
  for (const end = Date.now() + 300_000; ;) {
    const got = await read(TAKES[3]).catch(e => ({ why: e.message }));
    if (got.next || (got.start ?? 0) + (got.length ?? 0) >= TAKES[3].to * 1000) break;
    if (Date.now() > end) throw Error(`the record does not reach the end: ${got.why ?? 'too short'}`.replaceAll(repo, '.'));
    await sleep(5000);
  }
  const bodies = new Set(seats.map(x => id(x.body))), back = [];
  for (const t of TAKES) { const got = await read(t), who = new Set(got.places.map(p => id(p.id)).filter(b => bodies.has(b)));
    back.push({ name: t.name, places: got.places.length, bodies: who.size }); }
  say('read back from the record', { back });
  if (back.some(b => b.bodies < 6 || b.places < 20)) throw Error('a piece is not in the record');

  say('the record is whole');
  code = 0; say('ok');
} catch (e) { say('failed', { why: String(e.message ?? e).split('\n')[0].replaceAll(repo, '.') }); }
finally {
  // the world stands for more takes until <out>/end or --until (minutes after the start)
  const there = async () => (await readdir(resolve(o.out))).includes('end');
  while (seen && (busy || !(await there()) && Date.now() - t0 < Number(o.until) * 60_000)) await sleep(1000);
  say('closing'); await harness.close().catch(() => say('something of the world could not be stopped')); }
process.exit(code);
