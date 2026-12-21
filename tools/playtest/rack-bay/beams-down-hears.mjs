#!/usr/bin/env node
// A trial, not for main, and no film: four clients with fake minds build a bay's two frames and four beams by one join each
// and leave; then the four join the taking apart of it, once each, and the world takes the beams down and lays each
// where it lay. node beams-down-film.mjs <new folder>
import { mkdir, rm, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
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
  // What each of the four hears, from here on: the answer to its join, each new event of its `wait`, and `look`'s own line
  const T = Date.now(), at_s = () => ((Date.now() - T) / 1000).toFixed(1), names = ['Ada', 'Bo', 'Cy', 'Di'];
  const flat = v => String(typeof v === 'string' ? v : JSON.stringify(v)).replaceAll(/[0-9a-f]{32}(-\d+)/g, 'id$1');
  const hear = (who, how, words) => say('HEARS', at_s(), who, how, flat(words).slice(0, 700));
  await Promise.all(seats.slice(1).map(async (s, i) => { const a = await s.cli('join', apart); hear(names[i], 'join', { ok: a.ok, code: a.code, detail: a.detail, role: a.role, next: a.next, step: a.step, note: a.note }); }));
  let listening = true;
  const ears = seats.slice(1).map(async (s, i) => {
    const last = new Map();
    const once = (how, words) => { if (words !== undefined && last.get(how) !== flat(words)) { last.set(how, flat(words)); hear(names[i], how, words); } };
    while (listening) {
      const w = await s.cli('wait', '3');
      for (const e of w.events ?? []) hear(names[i], 'wait', { kind: e.kind, what: e.what, who: e.who, note: e.note, next: e.next, try: e.try, why: e.why, over: e.over });
      if (w.ok !== true) once('wait refused', { code: w.code, detail: w.detail });
      const l = await s.cli('look');
      once('look.in', l.in); once('look.work', l.work);
    }
  });
  const t0 = Date.now(), down = new Set(), beams = Object.entries(site.stock).filter(([k]) => k.startsWith('beam'));
  // Where the four stand, what each crew is, and where the beams are: every 2 s, only what has changed
  const was = new Map(), r2 = v => v?.map(x => Math.round(x * 100) / 100);
  const seen2 = (k, v) => { const j = flat(v); if (was.get(k) !== j) { was.set(k, j); say('WHERE', at_s(), k, j.slice(0, 900)); } };
  let next = 0;
  while (down.size < beams.length && Date.now() - t0 < 200_000) {
    const m = await nodes();
    if (Date.now() >= next) {
      next = Date.now() + 2000;
      seats.slice(1).forEach((x, i) => { const b = m.get(cid(x.body)); seen2(names[i], { at: r2(b?.at), rot: r2(b?.rot), parent: b?.parent, slot: b?.slot }); });
      for (const [k, id] of beams) { const b = m.get(id); seen2(k, { at: r2(b?.at), parent: b?.parent, slot: b?.slot }); }
      const crews = [...m.values()].filter(x => /^mars:(carry|take_apart|hold)\w*activity/.test(String(x.kind)));
      for (const c of crews) { const { at: _a, rot: _r, ...rest } = c; seen2(`crew ${cid(c.id).slice(-6)}`, rest); }
      for (const k of was.keys()) if (k.startsWith('crew ') && !crews.some(c => k === `crew ${cid(c.id).slice(-6)}`) && was.get(k) !== 'gone') { was.set(k, 'gone'); say('WHERE', at_s(), k, 'gone'); }
    }
    for (const [k, id] of beams) {
      const b = m.get(id);
      if (down.has(k) || cid(b.parent) === cid(site.planId) || b.slot != null || lay.get(id)[1].some((v, i) => i !== 1 && Math.abs(v - b.at[i]) > 0.3)) continue;
      if ([...m.values()].some(x => String(x.kind).startsWith('mars:carry') && cid(b.parent) === cid(x.id))) continue;
      down.add(k); say('down', k, b.at, 'lay', lay.get(id)[1], ((Date.now() - t0) / 1000).toFixed(1));
    }
    await sleep(250);
  }
  if (down.size < beams.length) for (const [k, id] of beams) say('still', k, (await nodes()).get(id));
  await sleep(8000);
  listening = false; await Promise.all(ears);
  for (const [i, s] of seats.slice(1).entries()) { const a = await s.cli('leave', apart); hear(names[i], 'leave', { ok: a.ok, phase: a.phase, code: a.code, detail: a.detail, next: a.next, leave: a.leave }); }
} catch (e) { say('STOPPED', String(e.stack ?? e)); process.exitCode = 1; } finally {
  await writeFile(join(out, 'film.log'), lines.join('\n'));
  await harness.close().catch(e => say('close', String(e)));
  await rm(dir, { recursive: true, force: true });
}
