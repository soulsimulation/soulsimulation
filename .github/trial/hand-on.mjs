// Trial, never merged: a creator defines an activity for several by a full record while the world runs; one scripted
// Soul hands a thing to another in it, with the released client. node .github/trial/hand-on.mjs   (in a built checkout)
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat, seatClient } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { pairCreator } from '../../tools/playtest/rack-bay/rack-bay.mjs';

const dir = resolve('.local/hand-on'); mkdirSync(dir, { recursive: true });
let bad = 0;
const say = (note, facts = {}) => console.log(JSON.stringify({ note, ...facts }));
const must = (what, ok, facts) => { say(`${ok ? 'as it should be' : 'WRONG'}: ${what}`, facts); if (!ok) bad = 1; };
const code = (a) => (a?.ok === true ? 'ok' : JSON.stringify(a ?? null).slice(0, 400));
let page; const seats = [];
try {
  const c = await seatClient();
  say('runs on', { client: JSON.parse(readFileSync(join(c.src, '../package.json'), 'utf8')).version, pinned: JSON.parse(readFileSync('v2/client/release.json', 'utf8')).version, own_client: process.env.SOUL_CLIENT_SRC ?? null });
  const t = JSON.parse(readFileSync('worlds/templates/mars-camp.json', 'utf8')); delete t.hidden;
  const template = join(dir, 'template.json'); writeFileSync(template, JSON.stringify(t));
  page = await startOldPage({ template, dir: join(dir, 'world'), timeoutMs: 400_000, log: (m) => say('start', { m: String(m).slice(0, 120) }) });
  const god = await pairCreator({ world: page.world, worldDir: join(dir, 'world/world'), dir });
  let ground;
  for (const end = Date.now() + 60_000; !ground && Date.now() < end; await sleep(500)) ground = (await god('describe')).nodes?.find((n) => /:ground(@|$)/.test(n.kind))?.id;
  if (!ground) throw Error('no open ground');
  for (const name of ['Ada', 'Bo']) {
    const s = await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: name.toLowerCase(), name }); seats.push(s);
    const j = await s.join(); if (!j.body) throw Error(`${name} has no body: ${JSON.stringify(j.answer).slice(0, 400)}`); s.body = j.body; say(`${name} is in`);
  }
  const [ada, bo] = seats, full = {};
  for (const f of ['tea-cup.json', 'tea-table.json']) {
    const e = JSON.parse(readFileSync(join('.github/trial', f), 'utf8'));
    for (const x of Object.values(e.forms ?? {})) for (const k of x.effects ?? []) if (k.change === 'create' && full[k.kind]) k.kind = full[k.kind]; // what an act makes is named in full
    const at = join(dir, f); writeFileSync(at, JSON.stringify(e));
    const a = await god('define', at); say(`god define ${f}`, { answer: code(a), defines: a?.defines }); if (a?.ok !== true) throw Error('not defined'); full[e.kind] = a.defines[0];
  }
  let id, at;
  for (const p of [[5, 27], [5.4, 27.4], [12, 34], [-3, 34]]) { const a = await god('place', 'test:tea_table', '--in', ground, '--at', p.join(',')); say('god place', { answer: code(a) }); if (a?.ok === true) { id = Object.values(a.names)[0]; at = p; break; } }
  if (!id) throw Error('not placed');
  await Promise.all(seats.map((s, i) => s.cli('walk', `${at[0]},${at[1] + (i ? -1.6 : 1.6)}`, '--wait')));
  const act = async (s, form) => { const a = await s.cli('act', `${form}:${id}`, '--wait'); say(`${s.label} ${form}`, { answer: code(a), phase: a?.phase }); if (a?.ok !== true) bad = 1; return a; };
  const seen = new Set();
  const asked = async (ms) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(200)) { const o = ((await bo.cli('events')).events ?? []).find((e) => e.kind === 'give' && e.what === 'offered' && e.offer && !seen.has(e.offer)); if (o) { seen.add(o.offer); return o; } } return null; };
  const holding = async (s) => { const h = (await s.cli('look')).holding; return (Array.isArray(h) ? h : []).filter((x) => /tea_cup/.test(JSON.stringify(x))).map((x) => x.id); };
  // who holds the cup: each Soul's own list, and the world's as its creator reads it
  const holder = async (cup, want) => { let r; for (const end = Date.now() + 8000; Date.now() < end; await sleep(300)) { const parent = (await god('describe', cup))?.parent; r = { parent, world: parent === ada.body ? 'Ada' : parent === bo.body ? 'Bo' : 'neither', ada: await holding(ada), bo: await holding(bo) }; if (want(r)) break; } return r; };
  await act(ada, 'be_the_host'); await act(bo, 'come_for_tea'); await act(ada, 'pour_a_cup');
  let cup; for (const end = Date.now() + 8000; !cup && Date.now() < end; await sleep(300)) [cup] = await holding(ada);
  if (!cup) throw Error('Ada holds no cup');
  await act(ada, 'hold_out_a_cup');
  const o = await asked(10_000); must('Bo is asked', !!o, { from: o?.from, line: o?.note ?? o?.say ?? o?.line });
  const b = await holder(cup, (r) => r.world === 'Ada' && r.ada.includes(cup) && !r.bo.includes(cup)); must('before the yes the cup is in Ada\'s hand', b.world === 'Ada' && !b.bo.includes(cup), { cup, ...b });
  say('Bo says yes', { answer: code(await bo.cli('give', 'accept', o?.offer)) });
  const h = await holder(cup, (r) => r.world === 'Bo' && r.bo.includes(cup) && !r.ada.includes(cup)); must('after the yes the same cup is in Bo\'s hand', h.world === 'Bo' && h.bo.includes(cup) && !h.ada.includes(cup), { cup, ...h });
  await act(ada, 'pour_a_cup'); let two; for (const end = Date.now() + 8000; !two && Date.now() < end; await sleep(300)) [two] = await holding(ada);
  await act(ada, 'hold_out_a_cup'); const p = await asked(10_000); must('Bo is asked for the second cup', !!p);
  say('Bo says no', { answer: code(await bo.cli('give', 'decline', p?.offer)) }); await sleep(2000);
  const n = await holder(two, (r) => r.world === 'Ada'); must('after the no it is still in Ada\'s hand', !!two && n.world === 'Ada' && !n.bo.includes(two), { cup: two, ...n });
} catch (e) { bad = 1; say('stopped', { why: String(e.stack ?? e).slice(0, 900) }); }
finally { for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
say(bad ? 'RED' : 'GREEN: the thing changed hands'); process.exit(bad);
