// TRIAL, never merged: three Souls with a scripted mind get in a car, are driven to places by name and by point, change their
// mind on the way, get off, get in again and lose their driver. Every command and the client's whole answer is printed, so its
// words can be read as an agent reads them. Counts nothing; ends red only when the world or the pairing fails.
import { mkdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startWorld, stopWorld } from '../../tools/playtest/arena/new-engine/world.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { worldOf } from '../../tools/launch-video/scene.mjs';
import * as L from '../../tools/worlds/bombay-beach/layout.mjs';

const dir = resolve(process.env.OUT); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), MOST = Number(process.env.MOST ?? 2600), at = {};
const line = (s) => console.log(`[${((Date.now() - t0) / 1000).toFixed(1)}] ${s}`);
const run = async (who, ...words) => { const t = Date.now(), a = await at[who].cli(...words); line(`${who}> ${words.join(' ')}   (${Date.now() - t} ms)\n    ${JSON.stringify(a.raw ?? a).slice(0, MOST)}`); return a; };
const middle = L.CAR_WAY.map(([x, z]) => [x, z]), lane = L.right(middle, 1.75);
const along = (a, b, m) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1]); return [a[0] + (b[0] - a[0]) * m / l, a[1] + (b[1] - a[1]) * m / l].map((v) => +v.toFixed(2)); };
const START = along(lane[0], lane[1], 14), yaw = Math.atan2(lane[1][0] - lane[0][0], lane[1][1] - lane[0][1]);
const world = { template: 'worlds/templates/mars-bombay-beach.json', map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }],
  add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: START, r: +yaw.toFixed(4) }] };
let w, bad = 0;
const late = setTimeout(() => { line('TIME IS UP'); process.exit(1); }, 25 * 60_000);
try {
  w = await startWorld({ facts: worldOf(world, dir).facts, dir: join(dir, 'world') });
  for (const k of ['ada', 'bo', 'cy']) { at[k] = await pairSeat({ world: w, dir: join(dir, 'seats'), label: k, name: k[0].toUpperCase() + k.slice(1) }); await at[k].join(); }
  line(`joined; the car stands at ${START}`);
  const only = (process.env.PARTS ?? 'find,in,far,go,mind,off,again,left').split(',');
  const has = (p) => only.includes(p);
  const beside = { ada: [START[0] - 2.8, START[1]], bo: [START[0] + 2.6, START[1] - 0.6], cy: [START[0] - 2.6, START[1] + 1.6] };
  if (has('find')) for (const q of [['find', 'car'], ['find', 'a car we can drive'], ['help', 'car'], ['help', 'drive'], ['help', 'acts'], ['find', 'Bombay Beach'], ['find', 'highway'], ['find', 'Avenue A'], ['find', 'the inn'], ['find', 'the café'], ['find', 'the pier']]) await run('ada', ...q);
  await Promise.all(Object.entries(beside).map(async ([k, p]) => { for (let n = 0; n < 4; n++) { const a = await at[k].cli('walk', p.map((v) => v.toFixed(1)).join(','), '--wait'); if (a.ok) break; } }));
  const car = ((await at.ada.cli('find', 'car')).found ?? []).find((r) => /open.car/.test(`${r.kind} ${r.name}`))?.id;
  const id = async (q) => (await at.ada.cli('find', q)).found?.[0]?.id;
  line(`car ${car}`);
  // The outing as an owner says it: to the inn, out, in again, on to the pier, another mind on the way, a stop, another driver.
  if (has('outing')) {
    const spot = async () => { const r = (await at.ada.cli('inspect', car)); line(`the car: ${JSON.stringify(r.thing ?? r).slice(0, 500)}`); };
    await run('ada', 'help', 'drive'); await run('ada', 'act', 'drive:the inn'); await run('ada', 'act', 'drive:open car', '--wait'); await run('bo', 'act', `board:${car}`, '--wait'); await run('cy', 'act', `board:${car}`, '--wait');
    await run('ada', 'look'); await run('bo', 'look'); await run('bo', 'act', 'drive:the inn'); await run('ada', 'act', 'drive:the moon');
    const d = await run('ada', 'act', 'drive:the', 'inn'); await sleep(20_000); await run('ada', 'look'); await run('bo', 'look'); await run('bo', 'act', 'rise', '--wait'); await run('ada', 'receipt', String(d.sequence));
    const heard = at.bo.cli('next', '--wait', '600').catch((e) => ({ error: String(e) }));
    for (let n = 0; n < 12; n++) { const a = await run('ada', 'receipt', String(d.sequence), '--wait'); if (!/running|accepted/.test(String(a.phase ?? a.receipt?.answers?.at(-1)?.answer))) break; }
    await spot(); line(`bo heard: ${JSON.stringify((await Promise.race([heard, sleep(20_000).then(() => 'nothing in 20 s')])).raw ?? null)}`);
    await run('bo', 'look'); await run('bo', 'events');
    for (const k of ['bo', 'cy', 'ada']) await run(k, 'act', 'rise', '--wait'); await run('ada', 'look');
    await run('ada', 'act', `ride:${car}`, '--wait'); await run('bo', 'act', `board:${car}`, '--wait'); await run('cy', 'act', `board:${car}`, '--wait');
    await run('ada', 'act', 'drive:the pier'); await sleep(15_000); await run('ada', 'act', 'drive:the café'); await sleep(12_000); await run('bo', 'act', `carrier:stop:${car}`, '--wait'); await run('ada', 'events'); await spot();
    await run('ada', 'act', 'drive:the café'); await sleep(8000); await run('ada', 'stop'); await sleep(5000); await run('ada', 'look');
    await run('ada', 'act', 'rise', '--wait'); await sleep(3000); await run('bo', 'look'); await run('bo', 'act', 'drive:the café');
    await run('bo', 'plan', "act rise", `act ride:${car}`, 'act drive:the café', 'act rise', 'wait 5s', `act ride:${car}`, 'act drive:the beach');
    for (let n = 0; n < 30; n++) { await sleep(10_000); const p = await at.bo.cli('plan'); if (n % 6 === 5 || !/running/.test(JSON.stringify(p.plan?.status ?? p))) line(`bo's plan: ${JSON.stringify(p.raw ?? p).slice(0, 900)}`); if (!/running/.test(JSON.stringify(p.plan?.status ?? p))) break; }
    await spot(); await run('bo', 'look'); await run('cy', 'look'); await run('bo', 'events');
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
    for (let n = 0; n < 40 && /under way/.test(JSON.stringify((await at.bo.cli('look')).me ?? '')); n++) await sleep(1000);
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
process.exit(bad);
