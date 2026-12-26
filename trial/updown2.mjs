// TRIAL, never merged (#9142): six real clients with fake minds build the rack of two bays and two floors, one join each, leave
// it, and take it down again to nothing with one more join each, in one world. Every part is said as it goes in and comes out.
//   node updown.mjs --repo <checkout, film-two-floors.patch applied> --out <folder>
// From film-two-floors.mjs, whose stage it is:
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
  // Where it stops: what each Soul's own page says, as an agent would read it.
  const why = async () => { for (const [i, seat] of seats.entries()) { const l = await seat.cli('look').catch(e => ({ failed: e.message })); say('one stands there', { who: SOULS[i][0], doing: l.doing, holding: l.holding, in: l.in, work: l.work, note: l.note, code: l.code }); }
    for (const n of await describe()) if (id(n.parent) === site.planId && /_activity/.test(n.kind)) say('open work', { kind: kind(n.kind), text: n.text, fields: n.fields ? Object.keys(n.fields) : null }); };
  // After a quiet minute, and once a minute then: where everybody and every loose part is, what the crews say, and the world's own last words.
  let told = 0; const quiet = async (last) => { const now = Date.now(); if (now - last < 60_000 || now - told < 60_000) return; told = now;
   try {
    const nodes = await describe(), mm = n => n.at?.map(v => +v.toFixed(2));
    say('quiet', { since: Math.round((now - last) / 1000), bodies: nodes.filter(n => /humanoid|kweku|verdelis|nyx|pip|kalama|body/.test(n.kind)).map(n => [n.title ?? n.name ?? id(n.id), id(n.parent ?? ''), ...(mm(n) ?? [])].join(' ')), parts: nodes.filter(n => stockIds.has(id(n.id)) && !(id(n.parent) === site.planId && n.slot != null)).map(n => [names[[...stockIds].indexOf(id(n.id))] ?? '', ...(mm(n) ?? [])].join(' ')), crews: nodes.filter(n => /_activity/.test(n.kind)).map(n => JSON.stringify({ id: id(n.id), kind: kind(n.kind), text: n.text, fields: n.fields }).slice(0, 900)) });
    for (const [i, seat] of seats.entries()) if (i) { const l = await seat.cli('look').catch(e => ({ failed: e.message })); say('its page', { who: SOULS[i][0], doing: l.doing, in: l.in, news: JSON.stringify(l.news ?? l.events ?? l.heard ?? null).slice(0, 700) }); }
    const { execFileSync } = await import('node:child_process'); const { readFile } = await import('node:fs/promises');
    for (const f of execFileSync('find', [dir, '-name', '*worldd*.log'], { encoding: 'utf8' }).split('\n').filter(Boolean)) { const t = await readFile(f, 'utf8'); for (const l of t.trimEnd().split('\n').filter(l => !/carry\.check|start-up|memory/.test(l)).slice(-60)) say('the world says', { l: l.slice(0, 900) }); }
   } catch (e) { say('could not tell', { why: String(e.message).slice(0, 300) }); } };
  const stockIds = new Set(Object.values(site.stock).map(id));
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
    await quiet(last);
    if (now - last > 300_000) { await why(); throw Error(`stopped at ${filled.length} of ${names.length}`); }
    await sleep(1000);
  }
  const done = Date.now(); say('ALL 43 ARE IN', { minutes: +((done - opened) / 60_000).toFixed(1) });
  await sleep(6000);
  for (const seat of seats.slice(1)) ok(await seat.cli('leave', id(build.id)), 'leave');
  // The way down. The build is over once the last has left it; then one opens the take-down, and the six join it.
  const served = await god('describe'), pin = Object.keys(served.kinds ?? {}).filter(k => k.startsWith('mars:take_apart_activity@'));
  if (pin.length !== 1) throw Error(`the take-down's kind is served ${pin.length} times`);
  let down; for (const end = Date.now() + 60_000; !down;) {
    const asked = await seats[0].cli('act', '--request-json', JSON.stringify({ op: 'act', verb: 'activity:propose', target: site.planId, params: { 1: pin[0] } }));
    if (asked?.ok !== true) { say('not yet', { code: asked?.code ?? asked?.receipt?.reason, detail: asked?.detail ?? asked?.receipt?.detail }); if (Date.now() > end) throw Error('the take-down did not open'); await sleep(3000); continue; }
    for (let k = 0; k < 40 && !down; k++) { down = (await describe()).find(n => id(n.parent) === site.planId && kind(n.kind) === 'mars:take_apart_activity'); if (!down) await sleep(500); }
  }
  for (const seat of seats.slice(1)) { ok(await seat.cli('look'), 'look'); ok(await seat.cli('join', id(down.id)), 'join the take-down'); }
  const began = Date.now(); say('six have joined the take-down');
  let left = new Set(names), out = [];
  for (let last = Date.now(); left.size;) {
    const now = Date.now(), nodes = await describe(), stand = new Set(nodes.filter(n => id(n.parent) === site.planId && n.slot != null && !/_activity/.test(n.kind)).map(n => names[n.slot - 1]));
    for (const place of left) if (!stand.has(place)) { out.push({ place, at: now }); last = now; say('out', { n: out.length, place, minute: +((now - began) / 60_000).toFixed(1) }); }
    for (const place of stand) if (!left.has(place)) { last = now; out = out.filter(o => o.place !== place); say('back in its place', { place }); }
    left = stand;
    await quiet(last);
    if (now - last > 300_000) { await why(); throw Error(`the way down stopped at ${out.length} of ${names.length} out`); }
    await sleep(1000);
  }
  say('NOTHING STANDS', { minutes: +((Date.now() - began) / 60_000).toFixed(1) });
  // The last part is still in somebody's hands: until all lie on the ground, and nobody is in the air.
  const ground = id((await describe()).find(n => kind(n.kind) === 'eden:ground').id), parts = new Set(Object.values(site.stock));
  for (const end = Date.now() + 240_000; ;) { const nodes = await describe(), off = nodes.filter(n => parts.has(id(n.id)) && id(n.parent) !== ground); if (!off.length) break; if (Date.now() > end) { await why(); throw Error(`${off.length} parts do not lie on the ground`); } await sleep(1000); }
  say('ALL 43 LIE ON THE GROUND', { minutes: +((Date.now() - began) / 60_000).toFixed(1) });
  await writeFile(join(o.out, 'marks.json'), JSON.stringify({ opened, done, filled, began, out, end: Date.now() }, null, 1));
  code = 0; say('ok');
} catch (e) { say('failed', { why: String(e.message ?? e).split('\n')[0].replaceAll(repo, '.') }); }
finally { release(); await harness.close().catch(() => say('something of the world could not be stopped')); if (code === 0) await rm(dir, { recursive: true, force: true }); }
process.exit(code);
