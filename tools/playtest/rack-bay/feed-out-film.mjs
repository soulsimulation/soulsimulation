#!/usr/bin/env node
// A trial's film, not for main: four clients with fake minds build the bay by one join each until its five joists are
// in and leave; then two of them take one joist back out. The world, served with WORLDD_WAY_REFUSES=1, refuses the
// take-out until each stands where it says. node feed-out-film.mjs <new folder>
import { execFileSync } from 'node:child_process';
import { copyFile, mkdir, rm, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { capture } from '../../launch-video/capture.mjs';
import { cameraShot } from '../../launch-video/scene.mjs';
import * as S from './site.mjs';
import { setupParts } from './build-setup.mjs';
import { readPlan } from './v1-build-plan.mjs';

const out = resolve(process.argv[2]);
await mkdir(out, { recursive: true });
const t00 = Date.now(), lines = [];
const say = (...a) => { const l = [((Date.now() - t00) / 1000).toFixed(1), ...a.map(x => typeof x === 'string' ? x : JSON.stringify(x))].join(' '); lines.push(l); console.log(l); };
const cid = id => String(id).replace(/\.(\d+)$/, '-$1');
const must = (a, what) => { if (a?.ok !== true) throw Error(`${what}: ${JSON.stringify(a).slice(0, 900)}`); return a; };
const at = { x: 4, z: 8.5 }, plan = 'mars:deck_single', list = setupParts(plan);
if (process.env.FILM_SHEETS === '0') list.find(r => r.place === 'sheet_1_1').op.at = [at.x - 2.5, 0, at.z + 5.5]; // clear of the way out
const JOIST = process.env.FILM_JOIST ?? 'joist_1_2';
const dir = await S.scratchDir();
const harness = await S.simulatedHarness(dir);
let takes = [], end;
try {
  const { god, addSeat, page } = await harness.start();
  const site = await S.placeSite({ list, plan, at, god, dir });
  say('stock', Object.keys(site.stock));
  const seats = [];
  for (const [i, label] of ['Foreman', 'Ada', 'Bo', 'Cy', 'Di'].entries()) {
    const s = await addSeat(label), p = [site.foreman, ...site.stations][i];
    seats.push(s);
    must(await s.cli('walk', `${p[0]},${p[2]}`, '--wait'), `walk ${label}`);
  }
  const nodes = async () => new Map(must(await god('describe'), 'describe').nodes.map(n => [cid(n.id), n]));
  must(await seats[0].cli('act', '--request-json', JSON.stringify(site.open)), 'open');
  let act;
  for (let i = 0; i < 100 && !act; i++, await sleep(200)) act = [...(await nodes()).values()].find(n => cid(n.parent) === site.planId && String(n.kind).startsWith('mars:carry_activity'));
  act = cid(act.id);
  for (const s of seats.slice(1)) { must(await s.cli('look'), 'look'); must(await s.cli('join', act), 'join'); }
  say('joined');
  const joists = Object.keys(site.stock).filter(k => k.startsWith('joist'));
  const seen = new Set(), began = Date.now();
  for (;;) {
    const n = await nodes();
    for (const [k, id] of Object.entries(site.stock)) if (!seen.has(k) && cid(n.get(id)?.parent) === site.planId && n.get(id).slot != null) { seen.add(k); say('placed', k, n.get(id).at); }
    if (joists.every(k => seen.has(k))) break;
    if (Date.now() - began > 420_000) throw Error(`the bay did not get its joists: ${[...seen]}`);
    await sleep(250);
  }
  for (const s of seats.slice(1)) say('leave', (await s.cli('leave', act)).ok);
  await sleep(3000);
  const n = await nodes();
  // Any of the five 2x4s may lie in any of their places: the piece that lies in this one, by the number of its place.
  const numbers = joists.map(k => n.get(site.stock[k]).slot).sort((p, q) => p - q), places = Object.keys(readPlan(plan).slots).filter(k => k.startsWith('joist')).sort();
  const lies = joists.find(k => n.get(site.stock[k]).slot === numbers[places.indexOf(JOIST)]);
  say('in', JOIST, 'lies', lies, places, numbers);
  const j = site.stock[lies], [sx, sy, sz] = readPlan(plan).slots[JOIST].at_mm, jx = at.x + sx / 1000, jy = sy / 1000, jz = at.z + sz / 1000;
  say('the joist', jx, jy, jz);
  for (const [k, id] of Object.entries(site.stock)) say('at', k, n.get(id).at, n.get(id).yaw ?? null, n.get(id).slot ?? null);
  for (const s of seats) say('body', n.get(cid(s.body))?.at);
  // the foreman and two of the builders stand off, out of the picture; the other two are free
  const [, a, b, c, d] = seats;
  const off = [[seats[0], jx - 9, jz - 9], [c, jx - 8, jz - 9], [d, jx - 7, jz - 9]];
  await Promise.all(off.map(([s, x, z]) => s.cli('walk', `${x},${z}`, '--wait')));
  await Promise.all([[a, jx + 4.4, jz + 0.6], [b, jx - 4.0, jz + 0.6]].map(([s, x, z]) => s.cli('walk', `${x},${z}`, '--wait')));
  const until = new Promise(done => { end = done; });
  const view = (name, position, target, fov) => new Promise(play => takes.push(capture({ url: page + (page.includes('?') ? '&' : '?') + 'weather=clear', out: join(out, `${name}.mp4`), seconds: 300, size: '1280x720', hour: '12:00',
    shot: cameraShot({ fixed: { position, target, fov } }, 300, 16 / 9), fps: 30, mbps: 8, preset: 'veryfast', until, log: () => {}, onPlay: play }).catch(e => { play(); return { failed: String(e.message ?? e) }; })));
  await Promise.all([view('south', [jx + 1.3, 1.9, jz + 7.5], [jx + 1.3, 1.2, jz], 50), view('north', [jx + 1.3, 1.9, jz - 7.5], [jx + 1.3, 1.2, jz], 50)]);
  say('filming');
  await sleep(1500);
  await Promise.all([a.cli('walk', `${jx + 1.082},${jz}`, '--wait'), b.cli('walk', `${jx - 1.082},${jz}`, '--wait')]);
  const crew = must(await a.cli('carry', 'offer', cid(b.body)), 'offer').crew;
  must(await b.cli('carry', 'accept', crew), 'accept');
  say('crew', crew);
  const ask = () => a.cli('part', 'unseat', crew, j);
  let got = await ask();
  for (let i = 0; i < 5 && got.ok !== true; i++) {
    say('refused', got);
    const text = String(got.detail), who = /(Ada|Bo) \([0-9a-f.-]+\) stands/.exec(text)?.[1], p = /next: stand at \((-?\d+), (-?\d+)\) mm/.exec(text);
    if (!who || !p) throw Error('nobody or no place named');
    const s = who === 'Bo' ? b : a;
    say('walks', who, p[1], p[2], (await s.cli('walk', `${p[1] / 1000},${p[2] / 1000}`, '--wait')).ok);
    got = await ask();
  }
  say('unseat', got);
  must(got, 'unseat');
  for (let i = 0; i < 50; i++) { const m = await nodes(); say('track', m.get(cid(crew))?.at, cid(m.get(j).parent) === cid(crew), m.get(cid(a.body)).at, m.get(cid(b.body)).at); await sleep(400); }
  say('set down', await a.cli('carry', 'set-down', crew));
  const last = await nodes(); say('crew node', last.get(cid(crew)), 'part', last.get(j), 'plan part', (await a.cli('look')));
  await sleep(4000);
} catch (e) { say('STOPPED', String(e.stack ?? e)); process.exitCode = 1; } finally {
  end?.();
  for (const t of takes) say('take', JSON.stringify(await t).slice(0, 700));
  await writeFile(join(out, 'film.log'), lines.join('\n'));
  await harness.close().catch(e => say('close', String(e)));
  for (const [k, f] of execFileSync('find', [dir, '-name', 'worldd.log'], { encoding: 'utf8' }).split('\n').filter(Boolean).entries()) await copyFile(f, join(out, `worldd-${k}.log`));
  await rm(dir, { recursive: true, force: true });
}
