#!/usr/bin/env node
// A trial's film, not for main: four clients with fake minds build a bay's two frames and four beams by one join each
// and leave; then the four join the taking apart of it, once each, and the world takes the beams down and lays each
// where it lay. node beams-down-film.mjs <new folder>
import { mkdir, rm, writeFile } from 'node:fs/promises';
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
list.find(r => r.place === 'sheet_1_1').op.at = [at.x - 2.5, 0, at.z + 5.5]; // clear of where the four stand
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
  const wanted = Object.keys(site.stock).filter(k => /^(frame|beam)/.test(k));
  const seen = new Set(), began = Date.now();
  for (;;) {
    const n = await nodes();
    for (const [k, id] of Object.entries(site.stock)) if (!seen.has(k) && cid(n.get(id)?.parent) === site.planId && n.get(id).slot != null) { seen.add(k); say('placed', k, n.get(id).at); }
    if (wanted.every(k => seen.has(k))) break;
    if (Date.now() - began > 420_000) throw Error(`the bay did not get its beams: ${[...seen]}`);
    await sleep(250);
  }
  for (const s of seats.slice(1)) say('leave', (await s.cli('leave', act)).ok);
  await sleep(3000);
  const lay = new Map(Object.entries(site.stock).map(([k, id]) => [id, [k, list.find(r => r.place === k).op.at]]));
  // The four stand west of the bay, the one who proposes well behind them.
  must(await seats[0].cli('walk', `${at.x - 9},${at.z - 6}`, '--wait'), 'walk');
  await Promise.all(seats.slice(1).map((s, i) => s.cli('walk', `${at.x - 3},${at.z - 1.2 + 0.8 * i}`, '--wait')));
  const n = await nodes();
  for (const s of seats) say('body', n.get(cid(s.body))?.at);
  const pins = Object.keys((await god('describe')).kinds ?? {}).filter(k => k.startsWith('mars:take_apart_activity@'));
  say('pins', pins);
  must(await seats[0].cli('look'), 'look');
  must(await seats[0].cli('act', '--request-json', JSON.stringify({ op: 'act', verb: 'activity:propose', target: cid(site.planId), params: { 1: pins[0] } })), 'propose');
  let apart;
  for (let i = 0; i < 100 && !apart; i++, await sleep(200)) apart = [...(await nodes()).values()].find(n => cid(n.parent) === cid(site.planId) && String(n.kind).startsWith('mars:take_apart_activity'));
  apart = cid(apart.id);
  for (const s of seats.slice(1)) must(await s.cli('look'), 'look');
  const until = new Promise(done => { end = done; });
  const view = (name, position, target, fov) => new Promise(play => takes.push(capture({ url: page + (page.includes('?') ? '&' : '?') + 'weather=clear', out: join(out, `${name}.mp4`), seconds: 300, size: '1280x720', hour: '12:00',
    shot: cameraShot({ fixed: { position, target, fov } }, 300, 16 / 9), fps: 30, mbps: 8, preset: 'veryfast', until, log: () => {}, onPlay: play }).catch(e => { play(); return { failed: String(e.message ?? e) }; })));
  await Promise.all([view('west', [at.x - 8, 2.4, at.z + 2.5], [at.x + 1.2, 0.9, at.z], 46), view('southwest', [at.x - 4.5, 2.6, at.z + 7.5], [at.x + 1.2, 0.9, at.z], 46)]);
  say('filming');
  await sleep(2000);
  await Promise.all(seats.slice(1).map(async (s, i) => say('join', i + 1, (await s.cli('join', apart)).ok)));
  const t0 = Date.now(), down = new Set(), beams = Object.entries(site.stock).filter(([k]) => k.startsWith('beam'));
  while (down.size < beams.length && Date.now() - t0 < 200_000) {
    const m = await nodes();
    for (const [k, id] of beams) {
      const b = m.get(id);
      if (down.has(k) || cid(b.parent) === cid(site.planId) || b.slot != null || lay.get(id)[1].some((v, i) => i !== 1 && Math.abs(v - b.at[i]) > 0.3)) continue;
      if ([...m.values()].some(x => String(x.kind).startsWith('mars:carry') && cid(b.parent) === cid(x.id))) continue;
      down.add(k); say('down', k, b.at, 'lay', lay.get(id)[1], ((Date.now() - t0) / 1000).toFixed(1));
    }
    await sleep(250);
  }
  if (down.size < beams.length) for (const [k, id] of beams) say('still', k, (await nodes()).get(id));
  await sleep(4000);
} catch (e) { say('STOPPED', String(e.stack ?? e)); process.exitCode = 1; } finally {
  end?.();
  for (const t of takes) say('take', JSON.stringify(await t).slice(0, 700));
  await writeFile(join(out, 'film.log'), lines.join('\n'));
  await harness.close().catch(e => say('close', String(e)));
  await rm(dir, { recursive: true, force: true });
}
