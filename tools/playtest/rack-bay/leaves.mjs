// Trial only (#6499): the staged bay with one of the four builders leaving, before the first lift, in the middle of a
// carry it is in, or first once the bay stands. Red by itself when the one who leaves does not get away, a part is
// left in the air or in a crew nobody works in, or the bay neither finishes nor says why.
//   node leaves.mjs <before|carry|end> <1..4>…
// again, fifth: leaves in the middle of a carry; the same one joins again, or a fifth in its place. Red too when the bay is
// not finished then, or one of the four cannot leave it.
//   node leaves.mjs <again|fifth> <1..4>…
// holder: one who holds a standing frame asks to leave while a beam is carried; 30 s later a fifth joins, answered or not.
// killed-back, killed-fifth: a carrier's client program is killed in the middle of a carry (no leave); a minute later it
// comes back, or a fifth joins. Red when the bay is not finished, something hangs, or one whose client runs cannot leave.
// killed-stays: it stays away and nobody joins. Each killed case writes down who is on the build's list and when that
// changes, and at a standstill the crews, the last parts, the bodies, and what everyone is told.
//   node leaves.mjs <holder|killed-back|killed-fifth|killed-stays> <1..4>…
import { readFile, rm } from 'node:fs/promises';
import { appendFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { answersOf, finalBySequence } from '../observer/new-engine/receipts.mjs';
import { placeSite, simulatedHarness, scratchDir, occupied, jointCount, nearbyActivity } from './site.mjs';
import { setupParts } from './build-setup.mjs';
import { readPlan } from './v1-build-plan.mjs';

const PLAN = 'mars:deck_single', AT = { x: 4, z: 8.5 }, NAMES = ['Foreman', 'Ada', 'Bo', 'Cy', 'Di', 'Eve'];
const LEAVE_S = 120, STILL_S = 100, BUILD_S = 660;
const cid = (id) => String(id).replace(/\.(\d+)$/, '-$1'), flat = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2]);
const must = (r, what) => { if (r?.ok !== true) throw Error(`${what}: ${r?.code ?? r?.reason ?? 'no answer'}`); return r; };
const noIds = (v) => String(JSON.stringify(v)).replace(/[0-9a-f]{32}[-.]\d+/g, 'ID');

async function one(when, who) {
  const dir = await scratchDir(), list = setupParts(PLAN), slots = readPlan(PLAN).slots, out = { when, who: NAMES[who], bad: [] };
  const back = when === 'again' || when === 'fifth', killed = when.startsWith('killed'), holder = when === 'holder', midway = when === 'carry' || back || killed;
  const extra = ['fifth', 'holder', 'killed-fifth'].includes(when); let dead = 0;
  const harness = await simulatedHarness(dir, undefined);
  try {
    const { god, addSeat } = await harness.start();
    const site = await placeSite({ list, plan: PLAN, at: AT, god, dir });
    const stock = new Map(Object.entries(site.stock).map(([place, id]) => [id, place]));
    const seats = [], cursors = [];
    for (const [i, name] of NAMES.slice(0, extra ? 6 : 5).entries()) {
      const s = await addSeat(name); seats.push(s);
      const p = i === 5 ? [9.5, 0, -3.5] : [site.foreman, ...site.stations][i]; // the fifth waits south of the bay
      must(await s.cli('walk', `${p[0]},${p[2]}`, '--wait'), `walk ${name}`);
      cursors.push(must(await s.cli('events'), 'events').cursor);
    }
    const t0 = Date.now(), clock = () => Math.round((Date.now() - t0) / 100) / 10;
    // the world as the creator's copy has it: the seated parts, and every other part with the height it is at
    const world = async () => {
      const d = must(await god('describe'), 'describe'), at = new Map((d.nodes ?? []).map((n) => [cid(n.id), n]));
      const placed = occupied(d, site, slots), parts = [];
      for (const [id, place] of stock) {
        const n = at.get(id); if (!n || placed.has(place)) continue;
        const up = at.get(cid(n.parent)), crew = /_activity$/.test(String(up?.kind).split('@')[0]);
        parts.push({ place, crew: crew ? cid(up.id) : null, at: crew ? up.at : n.at, own: n.at, up: up ? cid(up.id) : null, upKind: String(up?.kind).split('@')[0], upAt: up?.at, off: Math.max(up?.at?.[1] ?? 0, n.at?.[1] ?? 0) });
      }
      return { d, at, placed, parts };
    };
    // the final answer to the one act a seat sent since its cursor, or null after `s` seconds
    const settled = async (i, s) => {
      for (const end = Date.now() + s * 1000; Date.now() < end; await sleep(300)) {
        const a = [...finalBySequence(answersOf(must(await seats[i].cli('events', '--since', String(cursors[i])), 'events'))).values()].at(-1);
        if (a && a.outcome !== 'accepted') return a;
      }
      return null;
    };
    const mark = async (i) => { cursors[i] = must(await seats[i].cli('events'), 'events').cursor; };
    must(await seats[0].cli('act', '--request-json', JSON.stringify(site.open)), 'propose');
    let build;
    while (!build) { build = nearbyActivity((await world()).d, site)[0]; if (clock() > 60) throw Error('no build'); await sleep(200); }
    build = cid(build.id);
    for (let i = 1; i < 5; i++) {
      await mark(i); must(await seats[i].cli('join', build), `join ${i}`);
      const a = await settled(i, 60); if (!a || a.outcome === 'refused') throw Error(`join ${i}: ${a?.reason ?? 'no answer'}`);
    }
    const listening = [...cursors];
    const leave = async (i) => {
      await mark(i);
      const from = Date.now(), said = await seats[i].cli('leave', build), a = await settled(i, LEAVE_S);
      return { said: said?.ok === true, code: said?.code, outcome: a?.outcome ?? 'no answer', reason: a?.reason ?? null, seconds: Math.round((Date.now() - from) / 100) / 10 };
    };
    const body = (w, i) => w?.at.get(cid(seats[i].body))?.at;
    let w = await world(), prior, last, still = Date.now();
    const num = (id) => Number(cid(id).split('-')[1]), of = new Map(seats.map((x, i) => [num(x.body), NAMES[i]]));
    const roster = []; let looked = 0;
    const members = async () => {
      if (!killed || Date.now() - looked < 2000) return; looked = Date.now();
      const f = (await god('describe', build))?.fields?.[4] ?? [], now = f.map((m) => `${of.get(m?.[1]?.[1]) ?? m?.[1]?.[1]} ${m?.[0]}`).join(', ');
      if (now !== roster.at(-1)?.[1]) roster.push([clock(), now]);
    };
    // on until every part is in place, `stop` says so, nothing has moved for STILL_S, or the time is up
    // moving: it has no place in the creator's copy, or another one than at the last look
    const was = new Map(), moves = (p) => !p.upAt || (was.has(p.place) && was.get(p.place) !== JSON.stringify(p.upAt));
    const go = async (stop) => {
      for (;; await sleep(150)) {
        w = await world();
        const m = JSON.stringify([[...w.placed], w.parts, [1, 2, 3, 4, 5].map((i) => seats[i] && body(w, i))]);
        if (m !== last) { last = m; still = Date.now(); }
        if (w.placed.size === stock.size) return 'finished';
        await members();
        if (await stop?.()) return 'moment';
        prior = w; was.clear(); for (const p of w.parts) if (p.upAt) was.set(p.place, JSON.stringify(p.upAt));
        if (Date.now() - still > STILL_S * 1000) return 'still';
        if (clock() > BUILD_S) return 'time';
      }
    };
    if (when === 'before') {
      if (w.placed.size || w.parts.some((p) => p.crew || p.off > 0.3)) out.bad.push('a part was up before the leave: not the case asked for');
    } else if (midway) {
      // carrying: a part in the hands of a crew this body is a member of, at two looks running and under way (while the
      // creator's copy has a thing moving it gives it no place), so that the leave comes in the middle
      const [bodyA, bodyB] = cid(seats[who].body).split('-'), mine = JSON.stringify([bodyA, Number(bodyB)]), log = []; let looks = 0, seen = null, now = null;
      const got = await go(async () => {
        looks++; now = null;
        for (const p of w.parts.filter((x) => x.crew && x.crew !== build)) {
          const c = JSON.stringify(await god('describe', p.crew)), member = c.includes(mine);
          if (log.length < 40) log.push(`${clock()} ${p.place} member ${member} crew at ${JSON.stringify(p.upAt)} body at ${JSON.stringify(body(w, who))}`);
          if (member && moves(p)) now = p;
        }
        if (!now) { seen = null; return false; }
        if (seen !== now.place) { seen = now.place; return false; }
        Object.assign(out, { part: now.place }); return true;
      });
      console.log(`${looks} looks in ${clock()} s; parts in a crew's hands:\n${log.map(noIds).join('\n')}`);
      if (got !== 'moment') throw Error(`never seen carrying: ${got} with ${w.placed.size} placed`);
    } else if (holder) {
      const [bodyA, bodyB] = cid(seats[who].body).split('-'), mine = JSON.stringify([bodyA, Number(bodyB)]); let crews = [];
      const got = await go(async () => {
        const beam = w.parts.find((p) => p.crew && p.crew !== build && /beam/.test(p.place) && moves(p));
        if (!beam || ![...w.placed.values?.() ?? w.placed].length) return false;
        crews = [];
        for (const n of w.d.nodes) if (/_activity$/.test(String(n.kind).split('@')[0]) && cid(n.id) !== build && JSON.stringify(await god('describe', cid(n.id))).includes(mine)) crews.push(cid(n.id) === beam.crew ? 'the beam' : 'another');
        out.part = `a frame, while ${beam.place} is carried`; return crews.includes('another') && !crews.includes('the beam');
      });
      if (got !== 'moment') throw Error(`never seen holding a frame during a carry: ${got} with ${w.placed.size} placed`);
      out.crews = crews;
    } else { const got = await go(); if (got !== 'finished') throw Error(`the bay did not finish: ${got} with ${w.placed.size} placed`); }
    out.at = clock(); out.placedAt = w.placed.size;
    const free = [1 + who * 1.6, -3.5]; // open grass south of the bay
    let pending = null;
    if (killed) {
      const pid = (await seats[who].cli('status')).pid; if (!Number.isInteger(pid) || pid < 2) throw Error('no program to end');
      process.kill(pid, 'SIGKILL'); await sleep(1000); let runs = true; try { process.kill(pid, 0); } catch { runs = false; }
      if (runs) throw Error('its program still runs'); dead = who;
      const from = clock(); await go(async () => clock() - from > 60); out.minuteLater = `${out.placedAt} to ${w.placed.size}`;
    } else if (holder) {
      await mark(who); pending = { from: clock() }; const said = await seats[who].cli('leave', build), a = await settled(who, 30);
      out.leave = { said: said?.ok === true, code: said?.code, outcome: a?.outcome ?? 'no answer', reason: a?.reason ?? null, seconds: Math.round((clock() - pending.from) * 10) / 10, first: a ? 'answered' : 'no answer in 30 s' };
      if (a) { pending = null; await seats[who].cli('walk', free.join(','), '--wait'); }
    } else {
      out.leave = await leave(who);
      const walk = await seats[who].cli('walk', free.join(','), '--wait'); await sleep(500);
      w = await world(); const b = body(w, who);
      out.walkSaid = walk?.code ?? 'ok'; out.away = walk?.ok === true && !!b && Math.hypot(b[0] - free[0], b[2] - free[1]) < 0.3;
    }
    // the holder's leave may be answered while the others build on
    let asked = 0;
    const answered = async () => {
      if (!pending || Date.now() - asked < 3000) return false;
      asked = Date.now(); const a = await settled(who, 0.2);
      if (a) { Object.assign(out.leave, { outcome: a.outcome, reason: a.reason ?? null, seconds: Math.round((clock() - pending.from) * 10) / 10, withPlaced: w.placed.size }); pending = null; const walk = await seats[who].cli('walk', free.join(',')); out.walkSaid = walk?.code ?? 'ok'; }
      return false;
    };
    let team = [1, 2, 3, 4].filter((i) => i !== who);
    if (when === 'killed-back') { // its owner's agent speaks again: the first command starts the program anew
      out.joinsAt = clock(); out.placedThen = w.placed.size; const l = await seats[who].cli('look'); dead = 0; team.push(who);
      out.join = { who: `${NAMES[who]}'s client`, look: noIds(l).slice(0, 700), in: noIds(l?.in ?? '').slice(0, 300) };
      if (l?.ok !== true) out.bad.push(`${NAMES[who]}'s client does not come back: ${l?.code ?? 'no answer'}`);
    }
    if (back || extra) {
      if (back) await sleep(20_000); w = await world(); // what was in hand is laid down or set in by the others
      const i = extra ? 5 : who; out.placedThen = w.placed.size; out.joinsAt = clock();
      await mark(i); const said = await seats[i].cli('join', build), a = await settled(i, 60);
      out.join = { who: NAMES[i], said: said?.ok === true, code: said?.code, outcome: a?.outcome ?? 'no answer', reason: a?.reason ?? null };
      if (!out.join.said || !a || a.outcome === 'refused') (killed ? (out.notes ??= []) : out.bad).push(`${NAMES[i]} cannot join: ${out.join.outcome} ${out.join.reason ?? out.join.code ?? ''}`); else team.push(i);
    }
    still = Date.now(); out.end = await go(answered); out.placed = w.placed.size; out.endAt = clock();
    if (holder) {
      if (pending) { const a = await settled(who, 60); if (a) { Object.assign(out.leave, { outcome: a.outcome, reason: a.reason ?? null, seconds: Math.round((clock() - pending.from) * 10) / 10, withPlaced: w.placed.size }); pending = null; } }
      const walk = pending ? null : await seats[who].cli('walk', free.join(','), '--wait'); w = await world(); const b = body(w, who); out.away = walk?.ok === true && !!b && Math.hypot(b[0] - free[0], b[2] - free[1]) < 0.3;
    }
    if (killed) out.members = roster.map(([t, m]) => `${t} s: ${m}`);
    if (killed && out.end !== 'finished') {
      const S = out.standstill = { at: clock(), crews: [], parts: [], bodies: [], told: [] }, p3 = (v) => v?.map?.((x) => Math.round(x * 100) / 100);
      for (const n of w.d.nodes) if (/_activity$/.test(String(n.kind).split('@')[0])) {
        const c = await god('describe', cid(n.id));
        S.crews.push({ id: num(n.id), kind: n.kind, parent: num(n.parent), at: p3(n.at), theBuild: cid(n.id) === build, fields: JSON.stringify(c.fields ?? null).replace(/[0-9a-f]{32}/g, 'ID').slice(0, 1500), holds: JSON.stringify(c.holds ?? null).replace(/[0-9a-f]{32}/g, 'ID').slice(0, 900) });
      }
      for (const p of w.parts) { const n = w.at.get([...stock].find(([, q]) => q === p.place)[0]), d = await god('describe', cid(n.id)); S.parts.push({ place: p.place, id: num(n.id), parent: `${p.upKind} ${num(n.parent)}`, own: p3(n.at), up: p3(p.upAt), slot: n.slot ?? null, facts: JSON.stringify(d).replace(/[0-9a-f]{32}/g, 'ID').slice(0, 900) }); }
      for (const [i, x] of seats.entries()) { const n = w.at.get(cid(x.body)); S.bodies.push({ who: NAMES[i], id: num(x.body), at: p3(n?.at), rot: n?.rot, parent: num(n?.parent ?? '-0'), facts: JSON.stringify(await god('describe', cid(x.body))).replace(/[0-9a-f]{32}/g, 'ID').slice(0, 900) }); }
      for (let i = 1; i < seats.length; i++) if (i !== dead) {
        const l = await seats[i].cli('look'), e = await seats[i].cli('events', '--since', String(listening[i] ?? cursors[i])).catch(() => null);
        S.told.push({ who: NAMES[i], in: noIds(l?.in ?? ''), work: noIds(l?.work ?? ''), doing: l?.doing, last: (e?.events ?? []).slice(-6).map((x) => noIds(x).slice(0, 420)) });
      }
      S.siteAt = AT; S.stations = site.stations;
      await god('export', join(dir, 'standstill.json')); const x = JSON.parse(await readFile(join(dir, 'standstill.json'), 'utf8'));
      S.exported = x.nodes.filter((n) => /_activity|body/.test(String(n.kind)) || S.parts.some((p) => num(n.id) === p.id)).map((n) => JSON.stringify(n).replace(/[0-9a-f]{32}/g, 'ID').slice(0, 1400));
    }
    if ((back || holder || killed) && out.end !== 'finished') out.bad.push(`not finished: ${out.end} at ${out.placed} of ${stock.size}`);
    // why it stands still, as those who stay hear and read it
    const heard = new Map();
    for (let i = 1; i < 5; i++) if (i !== dead) for (const e of (await seats[i].cli('events', '--since', String(listening[i])).catch(() => null))?.events ?? []) {
      const t = noIds(e); if (/waiting|member\.|passed over|part\./.test(t)) heard.set(t.replace(/"(n|at|cursor|t|tick|ago)":[^,}]*,?/g, '').slice(0, 420), NAMES[i]);
    }
    out.heard = [...heard].map(([t, n]) => `${n}: ${t}`).slice(-16);
    out.look = noIds(await seats[who === 1 ? 2 : 1].cli('look')).slice(0, 2500);
    out.build = noIds(await god('describe', build)).slice(0, 1500);
    if (out.end === 'finished') {
      const file = join(dir, 'assembled.json'); must(await god('export', file), 'export');
      const snap = JSON.parse(await readFile(file, 'utf8'));
      try { out.joints = jointCount(snap, occupied({ nodes: snap.nodes.map((n) => ({ ...n, slot: n.pose?.slot })) }, site, slots), slots); } catch (e) { out.joints = `${e.code} ${e.place ?? ''}`; }
    }
    out.held = w.parts.filter((p) => p.crew).map((p) => `${p.place} ${p.off.toFixed(2)} m`);
    out.others = [];
    for (const i of team.sort()) out.others.push({ who: NAMES[i], ...(await leave(i)) });
    const up = (w) => w.parts.filter((p) => p.crew || p.off > 0.3);
    let end = await world();
    for (const until = Date.now() + 60_000; Date.now() < until && up(end).length;) { await sleep(1000); end = await world(); }
    out.hanging = up(end).map((p) => `${p.place} ${p.off.toFixed(2)} m${p.crew ? ' in a crew' : ''}`); out.placedAtEnd = end.placed.size;
    const ok = (l) => l.said && !['no answer', 'refused', 'unread'].includes(l.outcome) && (l.outcome !== 'resolved' || l.reason === 'completed');
    if (out.leave && !ok(out.leave)) out.bad.push(`the leave: ${out.leave.outcome} ${out.leave.reason ?? out.leave.code ?? ''}`);
    if (dead) out.deadStillIn = JSON.stringify(await god('describe', build)).includes(JSON.stringify([cid(seats[who].body).split('-')[0], Number(cid(seats[who].body).split('-')[1])]));
    if (!killed && !out.away) out.bad.push(`does not get away: ${out.walkSaid}`);
    for (const o of out.others) if (!ok(o)) out.bad.push(`${o.who}'s leave: ${o.outcome} ${o.reason ?? o.code ?? ''}`);
    if (out.hanging.length) out.bad.push(`left hanging: ${out.hanging.join(', ')}`);
    if (out.end === 'finished' && out.joints !== 24) out.bad.push(`joints ${out.joints}`);
    if (out.end !== 'finished' && !heard.size) out.bad.push(`stands still (${out.end}) with ${out.placed} of 13 and says no reason`);
    if (dead) { const l = await seats[who].cli('look'); out.backAtTheEnd = noIds({ stale: l?.stale ?? null, age: l?.age ?? null, at: l?.at ?? null, in: l?.in, near: l?.souls_near }); await sleep(5000); const m = await seats[who].cli('look'); out.fiveLater = noIds({ stale: m?.stale ?? null, age: m?.age ?? null, at: m?.at ?? null, in: m?.in, near: m?.souls_near }); }
  } catch (e) { out.bad.push(`broke off: ${String(e.message ?? e).slice(0, 300)}`); } finally {
    try { await harness.close(); } catch { out.bad.push('clean-up failed'); }
    await rm(dir, { recursive: true, force: true });
  }
  return out;
}

const [when, ...whos] = process.argv.slice(2);
if (!['before', 'carry', 'end', 'again', 'fifth', 'holder', 'killed-back', 'killed-fifth', 'killed-stays'].includes(when) || !whos.length || !whos.every((w) => /^[1-4]$/.test(w))) throw Error('leaves.mjs <before|carry|end> <1..4>…');
let red = 0;
const row = (s) => { console.log(s); if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, s + '\n'); };
row('| leaves | who | part | leave took | gets away | placed | end | result |'); row('|---|---|---|---|---|---|---|---|');
for (const w of whos) {
  const r = await one(when, Number(w)); if (r.bad.length) red++;
  row(`| ${when} | ${r.who} | ${r.part ?? '-'} | ${r.leave?.seconds ?? '-'} s | ${r.away ?? '-'} | ${r.placedAtEnd ?? r.placed ?? '-'} | ${r.end ?? '-'}${r.minuteLater ? `, a minute without its client: ${r.minuteLater} placed` : ''}${r.join ? `, ${r.join.who} ${r.join.outcome ?? 'back'} at ${r.joinsAt} s with ${r.placedThen}, end at ${r.endAt} s` : ''} | ${r.bad.length ? `FAIL: ${r.bad.join('; ')}` : 'pass'} |`);
  console.log(JSON.stringify(r, null, 1));
}
console.log(`${red} of ${whos.length} failed`); process.exitCode = red ? 1 : 0;
