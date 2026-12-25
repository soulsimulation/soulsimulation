// TRIAL, never merged: three Souls with a scripted mind get in a car, are driven to places by name and by point, change their
// mind on the way, get off, get in again and lose their driver. Every command and the client's whole answer is printed, so its
// words can be read as an agent reads them. Counts nothing; ends red only when the world or the pairing fails.
import { mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startWorld, stopWorld } from '../../tools/playtest/arena/new-engine/world.mjs';
import { worldOf } from '../../tools/launch-video/scene.mjs';
import * as L from '../../tools/worlds/bombay-beach/layout.mjs';

// Two clients side by side: NEW and OLD are soul checkouts with their own kits; SEATS says who runs which (`bo=old`); default new.
const { NEW, OLD } = process.env, seats = new Map((process.env.SEATS ?? '').split(',').filter(Boolean).map((x) => x.split('=')));
const pairers = {};
for (const [k, soul] of Object.entries({ new: NEW, old: OLD })) {
  if (!soul) continue;
  process.env.SOUL_CLIENT_SRC = join(soul, 'src');
  const m = await import(`../../tools/playtest/arena/new-engine/seat.mjs?${k}`); await m.seatClient();
  pairers[k] = (o) => m.pairSeat({ ...o, pkg: join(soul, 'kit/lib') });
}
const pairSeat = (o) => pairers[seats.get(o.label) ?? 'new'](o);
const dir = resolve(process.env.OUT); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), MOST = Number(process.env.MOST ?? 2600), at = {};
const line = (s) => console.log(`[${((Date.now() - t0) / 1000).toFixed(1)}] ${s}`);
const wrong = [], check = (ok, what) => { line(`${ok ? 'CHECK ok' : 'CHECK FAILED'}: ${what}`); if (!ok) wrong.push(what); };
const run = async (who, ...words) => { const t = Date.now(), a = await at[who].cli(...words); line(`${who}> ${words.join(' ')}   (${Date.now() - t} ms)\n    ${JSON.stringify(a.raw ?? a).slice(0, MOST)}`); return a; };
const middle = L.CAR_WAY.map(([x, z]) => [x, z]), lane = L.right(middle, 1.75);
const along = (a, b, m) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1]); return [a[0] + (b[0] - a[0]) * m / l, a[1] + (b[1] - a[1]) * m / l].map((v) => +v.toFixed(2)); };
const START = along(lane[0], lane[1], 14), yaw = Math.atan2(lane[1][0] - lane[0][0], lane[1][1] - lane[0][1]);
const world = { template: 'worlds/templates/mars-bombay-beach.json', map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }],
  add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: START, r: +yaw.toFixed(4) }] };
if (process.env.PARTS === 'creature') {   // a library creature that walks by itself (#10179), 5 m beside the car
  world.rows.push({ def: 'core/bugbot@1', kind: 'eden:bugbot', entry: 'eden:bugbot', forms: 'own' });
  world.add.push({ op: 'place', def: 'core/bugbot@1', name: 'bugbot-one', p: [START[0] - 6, START[1] + 3], r: 0 });
}
// what a Soul's listener is told in `seconds` (a command here lives 120 s at most, so it listens again and again)
const hear = async (k, seconds) => { const told = [], until = Date.now() + seconds * 1000; while (Date.now() < until) { const a = await at[k].cli('next', '--within', `${Math.max(10, Math.min(60, Math.round((until - Date.now()) / 1000)))}s`).catch((e) => ({ error: String(e) })); told.push(JSON.stringify(a.raw ?? a).slice(0, 700)); if (/ride-stands|stands/.test(told.at(-1))) break; await sleep(500); } return told.join('\n      '); };
let w, bad = 0;
const late = setTimeout(() => { line('TIME IS UP'); process.exit(1); }, 25 * 60_000);
try {
  w = await startWorld({ facts: worldOf(world, dir).facts, dir: join(dir, 'world') });
  for (const k of ['ada', 'bo', 'cy', ...(process.env.PARTS?.match(/points|mixed|names|stands/) ? ['eye'] : [])]) { at[k] = await pairSeat({ world: w, dir: join(dir, 'seats'), label: k, name: k[0].toUpperCase() + k.slice(1) }); const name = k[0].toUpperCase() + k.slice(1);
    // the next client comes in once it has a name of its own; a Soul that isn't in the world after that ends the trial here
    if (seats.get(k) !== 'old') await run(k, 'profile', 'name', name);
    const joined = await at[k].join(); if (!joined.body) throw new Error(`${k} is not in the world: ${JSON.stringify(joined).slice(0, 400)}`); }
  line(`joined; the car stands at ${START}`);
  const only = (process.env.PARTS ?? 'find,in,far,go,mind,off,again,left').split(',');
  const has = (p) => only.includes(p);
  const beside = { ada: [START[0] - 2.8, START[1]], bo: [START[0] + 2.6, START[1] - 0.6], cy: [START[0] - 2.6, START[1] + 1.6] };
  if (has('find')) for (const q of [['find', 'car'], ['find', 'a car we can drive'], ['help', 'car'], ['help', 'drive'], ['help', 'acts'], ['find', 'Bombay Beach'], ['find', 'highway'], ['find', 'Avenue A'], ['find', 'the inn'], ['find', 'the café'], ['find', 'the pier']]) await run('ada', ...q);
  await Promise.all(Object.entries(beside).map(async ([k, p]) => { for (let n = 0; n < 4; n++) { const a = await at[k].cli('walk', p.map((v) => v.toFixed(1)).join(','), '--wait'); if (a.ok) break; } }));
  const car = ((await at.ada.cli('find', 'car')).found ?? []).find((r) => /open.car/.test(`${r.kind} ${r.name}`))?.id;
  const id = async (q) => (await at.ada.cli('find', q)).found?.[0]?.id;
  line(`car ${car}`);
  // The eye runs the new client and walks nowhere: how far the car is from it, before and after, says whether it moved at all.
  const off = async () => { const r = ((await at.eye.cli('find', 'open car')).found ?? []).find((x) => x.id === car) ?? {}; return `${r.metres} m`; };
  const point = async (n, what, f) => { const a = await off(); line(`POINT ${n} ${what}: car ${a} from the eye`); const v = await f(); await sleep(6000); line(`POINT ${n} END: car ${a} -> ${await off()} from the eye; ${v ?? ''}`); };
  // under way its place in the copy is where it set off, so whether it goes is asked of its offers: only a moving car offers a stop
  const goes = async () => /carrier:stop/.test(JSON.stringify((await at.eye.cli('inspect', car)).offers ?? ''));
  const still = async (most = 240) => { await sleep(1500); const t = Date.now(); while (await goes()) { if (Date.now() - t > most * 1000) { line(`it still goes after ${most} s`); return; } await sleep(1500); } };
  if (has('points')) {
    const inn = await id('the inn'), P = (m, i = 0) => along(lane[i], lane[i + 1], m), xz = ([x, z]) => [`x=${x.toFixed(1)}`, `z=${z.toFixed(1)}`];
    const steer = (who, q, ...more) => run(who, 'act', `carrier:steer:${car}`, ...xz(q), ...more);
    await point(1, 'get in, at the wheel and beside it', async () => { for (const q of ['car', 'drive', 'get in']) await run('ada', 'help', q); await run('ada', 'inspect', car); await run('ada', 'act', `sit:${car}`, '--wait'); await run('ada', 'look'); await run('ada', 'act', 'rise', '--wait');
      await run('ada', 'act', `ride:${car}`, '--wait'); await run('bo', 'act', `board:${car}`, '--wait'); await run('cy', 'act', `board:${car}`, '--wait'); await run('ada', 'look'); });
    await point(2, 'steer the car to a thing', () => run('ada', 'act', `steer:${car}`, `toward=${inn}`, '--wait').then(() => {})); await run('ada', 'stop'); await still();
    if (seats.get('ada') !== 'old') for (const f of [`steer:${car}`, `dev:steer:${car}`, `carrier:steer:${car}`]) { const r = await run('ada', 'act', f, '--wait'); check(r.ok === false && r.code === 'drive-where', `${f.replace(car, '<car>')} with no place is refused, never done: ${r.code}`); }
    await point(3, 'a place by its name, its id, a point', async () => { await run('ada', 'act', `carrier:steer:${car}`, `toward=${inn}`); await run('ada', 'stop'); await still(); await run('ada', 'find', 'the inn'); await steer('ada', P(60)); await still(); });
    await point(4, 'farther than 1.2 km', async () => { const far = lane.at(-1); line(`the end of the way is ${Math.round(Math.hypot(far[0] - START[0], far[1] - START[1]))} m off`); await steer('ada', far); await sleep(8000); await run('ada', 'look'); await run('ada', 'stop'); await run('ada', 'act', `carrier:stop:${car}`); await still(); });
    await point(5, 'who hears that it is there', async () => { const next = hear('bo', 70), t = Date.now(); const a = await off(); await steer('ada', P(30, 1), '--wait'); line(`the wait gave back after ${Date.now() - t} ms; car ${a} -> ${await off()}`); await run('ada', 'look'); await run('bo', 'look'); await still(); line(`it stood after ${Date.now() - t} ms; bo heard ${await next}`); await run('ada', 'events'); });
    await point(6, 'get out under way; the driver leaves; another takes the wheel', async () => { await steer('ada', P(160, 1)); await sleep(3000); { const r = JSON.stringify(await run('bo', 'act', 'rise', '--wait')); if (seats.get('bo') !== 'old') check(/a rider stops it anywhere with carrier:stop/.test(r) && !/your owner/.test(r), 'a rider who gets out on the way is told the world\'s words, never "tell your owner"'); } await run('ada', 'act', 'rise', '--wait'); await run('ada', 'act', `carrier:stop:${car}`, '--wait'); await still(); await run('ada', 'act', 'rise', '--wait'); await run('bo', 'look'); await steer('bo', P(200, 1), '--wait'); await run('bo', 'act', `ride:${car}`, '--wait'); await run('bo', 'act', 'rise', '--wait'); await run('bo', 'act', `ride:${car}`, '--wait'); await run('ada', 'act', `board:${car}`, '--wait'); });
    await point(7, 'a plan of two places', async () => { const v = (q) => `act carrier:steer:${car} ${xz(q).join(' ')}`; await run('bo', 'plan', v(P(190, 1)), 'wait 20s', v(P(260, 1))); await sleep(60_000); await run('bo', 'plan'); await still(); });
    await point(8, 'the word stop on the way', async () => { await steer('bo', P(20, 2)); await sleep(5000); const a = await off(); await run('bo', 'stop'); await sleep(8000); const b = await off(); await sleep(4000); line(`after stop: ${a} -> ${b} -> ${await off()}`); });
    throw Object.assign(new Error('the points are over'), { over: true });
  }
  // A creature the world itself moves: the new client says where it is now, the older one where it was put; both walk to it.
  if (has('creature')) {
    const row = async (k) => ((await at[k].cli('find', 'bugbot')).found ?? []).find((r) => /bugbot/.test(`${r.kind} ${r.name}`)) ?? {};
    await run('ada', 'find', 'bugbot'); await run('ada', 'find', 'creature'); await run('bo', 'find', 'bugbot'); const m = { ada: [], bo: [], cy: [] };
    for (let n = 0; n < 24; n++) { for (const k of ['ada', 'bo', 'cy']) m[k].push((await row(k)).metres ?? null); await sleep(2500); }
    for (const k of ['ada', 'bo', 'cy']) line(`${k} (${seats.get(k) ?? 'new'}) says it is off by, m: ${m[k].join(' ')}`);
    const span = (v) => Math.max(...v) - Math.min(...v), ok = (v) => v.every((x) => typeof x === 'number');
    for (const k of ['ada', 'cy']) check(ok(m[k]) && span(m[k]) > 0.3, `${k}, the next client, sees it walk: ${span(m[k]).toFixed(2)} m between nearest and farthest in a minute`);
    check(ok(m.bo) && span(m.bo) < 0.3, `bo, 0.6.37, has it at its home, nothing broken: ${span(m.bo).toFixed(2)} m`);
    const it = (await row('ada')).id; await run('ada', 'inspect', it);
    for (const k of ['ada', 'bo']) { const a = await run(k, 'walk', it, '--wait'); check(a.ok === true, `${k} walks to it: ${a.phase ?? a.code}`); await run(k, 'look'); }
    const near = (await row('ada')).metres; check(near < 6, `ada is by it: ${near} m`); await run('bo', 'say', 'What a lovely bug.'); await run('bo', 'status');
    throw Object.assign(new Error('the creature is over'), { over: true });
  }
  // One car, two clients: who runs the older one sees nothing broken?
  if (has('mixed')) {
    const xz = ([x, z]) => [`x=${x.toFixed(1)}`, `z=${z.toFixed(1)}`];
    await run('ada', 'act', `ride:${car}`, '--wait'); await run('bo', 'act', `board:${car}`, '--wait'); await run('cy', 'act', `board:${car}`, '--wait');
    for (const k of ['ada', 'bo', 'cy']) { await run(k, 'look'); await run(k, 'status'); }
    const next = hear('bo', 80), a = await off(); await run('ada', 'act', 'drive:the café'); await sleep(8000);
    for (const k of ['bo', 'cy']) { await run(k, 'look'); await run(k, 'here'); } await run('bo', 'act', 'rise', '--wait'); await run('bo', 'say', 'Are we there yet?'); await run('ada', 'stop'); await still(); line(`car ${a} -> ${await off()}`);
    line(`bo heard ${await next}`);
    for (const k of ['bo', 'ada']) await run(k, 'act', 'rise', '--wait'); await run('bo', 'look'); await run('bo', 'act', `ride:${car}`, '--wait'); await run('ada', 'act', `board:${car}`, '--wait');
    const b = await off(); await run('bo', 'act', `carrier:steer:${car}`, ...xz(along(lane[1], lane[2], 120)), '--wait'); await sleep(8000); for (const k of ['ada', 'bo', 'cy']) await run(k, 'look'); await still(); line(`the older client drove: ${b} -> ${await off()}`);
    for (const k of ['bo', 'cy', 'ada']) await run(k, 'act', 'rise', '--wait'); await run('bo', 'walk', START.map((v) => v.toFixed(1)).join(',')); await sleep(8000); for (const k of ['ada', 'bo', 'cy']) { await run(k, 'look'); await run(k, 'status'); }
    for (const k of ['ada', 'bo', 'cy']) line(`${k}'s daemon log, last lines: ${JSON.stringify(await at[k].cli('events')).slice(0, 700)}`);
    throw Object.assign(new Error('the mixed car is over'), { over: true });
  }
  // Does it stand on the way, and is anybody told to get out there, or left behind? Every stand between start and goal is counted.
  if (has('stands')) {
    const daemonLog = (k) => readdirSync(join(dir, 'seats'), { recursive: true }).filter((f) => f.endsWith('daemon.log') && f.includes(k)).flatMap((f) => readFileSync(join(dir, 'seats', f), 'utf8').split('\n')).filter((l) => /drive( \d+)?:/.test(l));
    const over = async (s) => { const a = JSON.stringify(await at.ada.cli('receipt', String(s))); return /"answer":"(resolved|refused|unread)"/.test(a) ? a : null; };
    const heardStand = async (k) => (JSON.stringify(await at[k].cli('events')).match(/"kind":"ride-stands"/g) ?? []).length;
    await run('ada', 'act', `ride:${car}`, '--wait'); for (const k of ['bo', 'cy']) await run(k, 'act', `board:${car}`, '--wait');
    // 1. Bo tries to get out all the way: only a stand lets a rider out. Nobody may be driven away from.
    const a = await run('ada', 'act', 'drive:highway-111'); await sleep(2000);
    let out = null, end = null;
    for (const t = Date.now(); Date.now() - t < 420_000 && !out && !end;) { const r = await at.bo.cli('act', 'rise', '--wait'); if (r.ok) out = r; else await sleep(300); end = await over(a.sequence); }
    for (let n = 0; out && !end && n < 10; n++) { await sleep(700); end = await over(a.sequence); } // the driver's end comes a beat or two after
    if (out && /completed/.test(end ?? '')) { line('NOT SHOWN: Bo got out at the place itself, there was no stand on the way'); await run('bo', 'act', `board:${car}`, '--wait'); }
    else if (out) {
      line('Bo got out at a stand between two pieces'); for (let n = 0; n < 40 && !end; n++) { await sleep(700); end = await over(a.sequence); }
      check(/stopped-short/.test(end ?? '') && /Bo got out/.test(end ?? ''), `the driver is told that Bo got out: ${(end ?? 'nothing').slice(-420)}`);
      await sleep(8000); const b = await run('bo', 'look'), m = Number(/camp-car \([^)]*?, ([\d.]+) m\)/.exec(JSON.stringify(b))?.[1]); check(m < 60 && !(await goes()), `the car waits near Bo, ${m} m off`);
      if (m > 3) await run('bo', 'act', `walk:${car}`, '--wait');
      const c = await run('bo', 'act', `board:${car}`, '--wait'); check(c.ok === true, 'Bo is in again');
    } else line('NOT SHOWN: there was no stand to get out at');
    // 2. On to the town's sign, a way with a highway of slight bends: how often does it stand, and who is told so?
    if (!out) for (let n = 0; n < 200 && !end; n++) { await sleep(1500); end = await over(a.sequence); }
    await sleep(16_000); const before = { bo: await heardStand('bo'), cy: await heardStand('cy') }; line(`the first drive's end: ${(end ?? 'none').slice(-260)}; told so far ${JSON.stringify(before)}`);
    const d = await run('ada', 'act', 'drive:welcome-sign'); let went = false, stands = [], since = null; end = null;
    for (const t = Date.now(); Date.now() - t < 600_000 && !end;) {
      const g = await goes(); if (g) { went = true; if (since) { stands.push(((Date.now() - since) / 1000).toFixed(1)); since = null; } }
      else if (went && !since) {
        since = Date.now(); const l = JSON.stringify(await at.ada.cli('look')), b = JSON.stringify(await at.bo.cli('look')); end = await over(d.sequence);
        if (!end) { line(`it stands on the way; ada: ${/"ride":"([^"]*)/.exec(l)?.[1]} | bo: ${/"ride":"([^"]*)/.exec(b)?.[1]}`); check(!/which stands/.test(/"ride":"([^"]*)/.exec(l)?.[1] ?? ''), 'the driver is not told that it stands while it drives on by itself'); }
      }
      end ??= await over(d.sequence); await sleep(400);
    }
    const told = { bo: await heardStand('bo') - before.bo, cy: await heardStand('cy') - before.cy };
    line(`the way to the sign: ${stands.length} stands between start and goal (${stands.join(', ')} s); its end: ${(end ?? 'none').slice(-300)}`);
    check(/completed/.test(end ?? ''), 'the sign is reached'); check(told.bo + told.cy === 0, `no rider is told to get out before the end: ${JSON.stringify(told)}`);
    check(stands.length === 0, `it does not stand between start and goal: ${stands.length}`);
    await sleep(16_000); const then = { bo: await heardStand('bo') - before.bo, cy: await heardStand('cy') - before.cy }; check(then.bo === 1 && then.cy === 1, `at the goal each rider is told once: ${JSON.stringify(then)}`);
    await run('bo', 'look'); for (const l of daemonLog('ada')) line(`log ${l.slice(0, 220)}`);
    throw Object.assign(new Error('the stands are counted'), { over: true });
  }
  // What a driver's words mean in this very town: each name is one place, and `can` says how far, with nothing sent.
  if (has('names')) {
    await run('ada', 'act', `ride:${car}`, '--wait');
    for (const n of ['Bombay Beach', 'bombay-beach', 'the inn', 'the pier', 'the café', 'the beach', 'Avenue A', 'the highway', 'Highway 111', 'the camp', 'the bus stop', 'the ski inn']) {
      const f = await at.ada.cli('find', n); line(`find ${n}: tied ${f.tied} ${JSON.stringify((f.found ?? []).slice(0, 4).map((r) => [r.id?.split('-')[1], r.name, r.kind, r.metres, r.in]))}`);
      const c = await run('ada', 'can', 'drive:' + n);
      if (n !== 'the bus stop' && n !== 'the ski inn' && n !== 'the camp') check(c.can === 'unknown' && c.drive?.metres > 100, `drive:${n} is one place, ${c.drive?.to} ${c.drive?.metres} m off`);
    }
    const d = await run('ada', 'act', 'drive:Bombay Beach'); await sleep(12_000); await run('ada', 'look');
    const r = await run('ada', 'act', 'rise', '--wait'); check(/carrier:stop/.test(JSON.stringify(r)) && !/your owner/.test(JSON.stringify(r)), 'getting out on the way says the world\'s words and never "tell your owner"');
    let end = null; for (let n = 0; n < 9 && !end; n++) { const a = await run('ada', 'receipt', String(d.sequence), '--wait'); if (a.phase !== 'running') end = a; }
    check(end?.reason === 'completed', `Bombay Beach is reached: ${end?.reason} ${end?.detail}`); await run('ada', 'look'); await run('ada', 'act', 'rise', '--wait');
    throw Object.assign(new Error('the names are over'), { over: true });
  }
  // The outing as an owner says it: to the inn, out, in again, on to the pier, another mind on the way, a stop, another driver.
  if (has('outing')) {
    const spot = async () => { const r = (await at.ada.cli('inspect', car)); line(`the car: ${JSON.stringify(r.thing ?? r).slice(0, 500)}`); };
    await run('ada', 'help', 'drive'); await run('ada', 'act', 'drive:the inn'); await run('ada', 'act', 'drive:open car', '--wait'); await run('bo', 'act', `board:${car}`, '--wait'); await run('cy', 'act', `board:${car}`, '--wait');
    await run('ada', 'look'); await run('bo', 'look'); await run('bo', 'act', 'drive:the inn'); await run('ada', 'act', 'drive:the moon');
    const d = await run('ada', 'act', 'drive:the', 'inn'); await sleep(20_000); await run('ada', 'look'); await run('bo', 'look'); await run('bo', 'act', 'rise', '--wait'); await run('ada', 'receipt', String(d.sequence));
    const heard = hear('bo', 420);
    for (let n = 0; n < 12; n++) { const a = await run('ada', 'receipt', String(d.sequence), '--wait'); if (!/running|accepted/.test(String(a.phase ?? a.receipt?.answers?.at(-1)?.answer))) break; }
    { const e = await at.ada.cli('receipt', String(d.sequence)); check(/"reason":"completed"/.test(JSON.stringify(e)), 'the drive to the inn ended there'); }
    await spot(); line(`bo heard: ${await Promise.race([heard, sleep(20_000).then(() => 'nothing in 20 s after it')])}`);
    await run('bo', 'look'); await run('bo', 'events');
    for (const k of ['bo', 'cy', 'ada']) await run(k, 'act', 'rise', '--wait'); await run('ada', 'look');
    await run('ada', 'act', `ride:${car}`, '--wait'); await run('bo', 'act', `board:${car}`, '--wait'); await run('cy', 'act', `board:${car}`, '--wait');
    await run('ada', 'act', 'drive:the pier'); await sleep(15_000); await run('ada', 'act', 'drive:the café'); await sleep(12_000); await run('bo', 'act', `carrier:stop:${car}`, '--wait'); await run('ada', 'events'); await spot();
    await run('ada', 'act', 'drive:the café'); await sleep(8000); await run('ada', 'stop');
    for (let n = 0; n < 20; n++) { await sleep(1500); if (!/carrier:stop/.test(JSON.stringify((await at.ada.cli('inspect', car)).offers ?? ''))) break; }
    await run('ada', 'look'); { const r = await run('ada', 'act', 'rise', '--wait'); check(r.ok === true, 'the driver gets out once the car stands'); } await sleep(3000); await run('bo', 'look'); await run('bo', 'act', 'drive:the café');
    await run('bo', 'plan', "act rise", `act ride:${car}`, 'act drive:the café', 'act rise', 'wait 5s', `act ride:${car}`, 'act drive:the beach');
    for (let n = 0; n < 30; n++) { await sleep(10_000); const p = await at.bo.cli('plan'); if (n % 6 === 5 || !/running/.test(JSON.stringify(p.plan?.status ?? p))) line(`bo's plan: ${JSON.stringify(p.raw ?? p).slice(0, 900)}`); if (!/running/.test(JSON.stringify(p.plan?.status ?? p))) break; }
    await spot(); await run('bo', 'look'); await run('cy', 'look'); await run('bo', 'events');
    { const p = await at.bo.cli('plan'); check(!/"status":"(paused|running)"/.test(JSON.stringify(p)), 'the plan of two places ran through'); }
    throw Object.assign(new Error('the outing is over'), { over: true });
  }
  if (has('in')) {
    await run('ada', 'inspect', car); await run('ada', 'look');
    await run('ada', 'act', `drive:${car}`, '--wait'); await run('ada', 'act', `get_in:${car}`, '--wait'); await run('ada', 'join', car); await run('ada', 'act', 'rise', '--wait');
    await run('cy', 'act', `sit:${car}`, '--wait'); await run('cy', 'inspect', car); await run('cy', 'act', 'rise', '--wait');
  }
  await run('ada', 'act', `ride:${car}`, '--wait'); await run('bo', 'act', `board:${car}`, '--wait'); await run('cy', 'act', `sit:${car}`, '--wait');
  for (const k of ['ada', 'bo']) await run(k, 'look');
  await run('ada', 'inspect', car);
  const inn = await id('the inn'), steer = (who, [x, z], ...more) => run(who, 'act', `carrier:steer:${car}`, `x=${x.toFixed(1)}`, `z=${z.toFixed(1)}`, ...more);
  if (has('far')) {
    await run('ada', 'act', `drive:${car}`, inn); await run('ada', 'act', `steer:${car}`, `toward=${inn}`); await run('ada', 'act', `carrier:steer:${car}`, inn); await run('ada', 'act', inn);
    await run('ada', 'act', `carrier:steer:${car}`); await steer('ada', lane.at(-1), '--wait'); await steer('bo', along(lane[0], lane[1], 60), '--wait');
  }
  if (has('go')) {
    const going = steer('ada', along(lane[0], lane[1], 150), '--wait'); await sleep(6000);
    await run('bo', 'look'); await run('ada', 'look'); await run('bo', 'act', 'rise', '--wait'); await run('bo', 'can', 'rise'); await going;
    for (let n = 0; n < 40 && /under way/.test(JSON.stringify((await at.bo.cli('look')).doing ?? '')); n++) await sleep(1000);
    await run('bo', 'look'); for (const k of ['ada', 'bo']) await run(k, 'next', '--now');
  }
  if (has('mind')) {
    await steer('ada', lane[1]); await sleep(5000); await steer('ada', along(lane[1], lane[2], 60)); await sleep(5000);
    await run('bo', 'act', `carrier:stop:${car}`, '--wait'); await sleep(6000); await run('ada', 'look'); await run('ada', 'events'); await run('ada', 'inspect', car);
  }
  if (has('off')) for (const k of ['ada', 'bo', 'cy']) await run(k, 'act', 'rise', '--wait');
  if (has('again')) { await run('bo', 'find', 'car'); await run('ada', 'act', `ride:${car}`, '--wait'); await run('bo', 'act', `ride:${car}`, '--wait'); await run('bo', 'act', `board:${car}`, '--wait'); await run('cy', 'act', `board:${car}`, '--wait'); }
  if (has('left')) {
    await steer('ada', along(lane[1], lane[2], 160)); await sleep(3000); await run('ada', 'act', 'rise', '--wait'); await run('ada', 'act', `carrier:stop:${car}`, '--wait'); await sleep(5000); await run('ada', 'act', 'rise', '--wait');
    await run('bo', 'look'); await steer('bo', along(lane[1], lane[2], 200), '--wait'); await run('bo', 'act', `ride:${car}`, '--wait'); await steer('bo', along(lane[1], lane[2], 200), '--wait'); await sleep(3000); await run('cy', 'look'); await run('ada', 'find', 'car');
  }
} catch (e) { if (e.over) line(e.message); else bad = 1; if (!e.over) line(`failed ${String(e.stack ?? e).slice(0, 1200)}`); }
finally { clearTimeout(late); for (const s of Object.values(at)) await s.stop().catch(() => {}); if (w) await stopWorld(w).catch(() => {}); }
if (wrong.length) line(`${wrong.length} checks failed: ${wrong.join('; ')}`); process.exit(bad || (wrong.length ? 1 : 0));
