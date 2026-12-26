// Trial, never merged (#10932): who is asked reads what an activity does, on a served world, from the real client; once
// offered by it in the role the world names for asking, once by a client that offers in the other role.
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { execFile } from 'node:child_process';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startWorld, stopWorld } from './world.mjs';
const src = resolve(process.env.SOUL), dir = resolve('.local/offer'), other = join(dir, 'other-client');
mkdirSync(dir, { recursive: true });
cpSync(src, other, { recursive: true, filter: (f) => !f.includes('/.git') });
const f = join(other, 'src/together/together.mjs'), was = readFileSync(f, 'utf8'), now = was.replace('2: a.role, 3: to', "2: a.role.replace(/one$/, 'other'), 3: to");
if (now === was) throw Error('the other client is not changed');
writeFileSync(f, now);
process.env.SOUL_CLIENT_SRC = join(src, 'src');
const { pairSeat, seatClient, seatEnv, pairArgs, lastJson } = await import('./seat.mjs'); await seatClient();
process.env.SOUL_CLIENT_SRC = join(other, 'src');
const second = await import('./seat.mjs?other'); await second.seatClient();
const say = (what, a) => console.log(`## ${what}: ${typeof a === 'string' ? a : JSON.stringify(a)}`);
const keys = (hands) => ({ at_permille: hands[0], hands: [null, hands[1]] });
const greet = (kind, one, two) => ({ format: 'souls-entry/1', kind, owner: 'thing',
  links: Object.fromEntries(['one', 'other'].map((n, k) => [n, { n: k + 1, from: 'body', most: 1, audience: { rule: 'everyone' } }])),
  geometry: { bounds_mm: [600, 40, 600] },
  moves: { salute: { claims: ['manipulator', 'gaze'], blocks: ['manipulator', 'gaze'], cancels_on: ['claim_taken'], effector: 'hand', reach_mm: 700, phases: { start_up_us: 700000, slide_us: 2000000, recovery_us: 700000 },
    draw: { keys: [keys([0, [60, 20, -600]]), keys([220, 'brow']), keys([780, 'brow']), keys([1000, [60, 20, -600]])] } } },
  forms: {}, roles: { one: { need: 'required', moves: one, places: { in: 'here', within_mm: 6000 } }, other: { need: 'required', moves: two, places: { in: 'here', within_mm: 6000 } } },
  motion: { how: 'fixed' }, loose: { ever: true }, text: { card: 'A greeting for two.' }, card: { text: 'card' } });
let world, bad = 0; const seats = [];
try {
  const t = JSON.parse(readFileSync('worlds/templates/mars-camp.json', 'utf8')); delete t.hidden; writeFileSync(join(dir, 'template.json'), JSON.stringify(t));
  world = await startWorld({ template: join(dir, 'template.json'), dir: join(dir, 'w'), env: { V2_BIN: process.env.V2_BIN, V2_REPLICA_PKG: process.env.V2_REPLICA_PKG, V2_WEB: process.env.V2_WEB } });
  say('the world runs', world.page ?? 'yes');
  const client = await seatClient(), folder = join(dir, 'seats/creator'), env = seatEnv(join(folder, '.souls'), process.env.V2_REPLICA_PKG); mkdirSync(folder, { recursive: true });
  let text = '', asked;
  const done = new Promise((ok, no) => { const c = execFile(process.execPath, [client.pair, ...pairArgs(world, 'creator'), '--creator', `creator-${readFileSync(join(dir, 'w/creator'), 'utf8').trim()}`], { cwd: folder, env, timeout: 60_000, maxBuffer: 4 << 20 }, (e, o) => (e ? no(Error(`${o} ${e.message}`)) : ok(lastJson(o)))); c.stdout.on('data', (d) => { text += d; asked ??= text.split('\n').map(lastJson).find((r) => r?.step === 'approve'); }); });
  done.catch(() => {});
  for (const end = Date.now() + 30_000; !asked && Date.now() < end;) await sleep(50);
  await fetch(new URL('/v1/pair/approve', world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked?.code, confirm: true, test_person: 'Ada' }) });
  if ((await done)?.ok !== true) throw Error('the creator is not paired');
  const god = (...words) => new Promise((ok) => execFile(process.execPath, [client.god, ...words], { cwd: folder, env, timeout: 90_000, maxBuffer: 16 << 20 }, (e, o, er) => ok(lastJson(o) ?? { ok: false, raw: `${o.slice(-300)} ${er.slice(-300)}` })));
  let ground; for (const end = Date.now() + 60_000; !ground && Date.now() < end; await sleep(500)) ground = (await god('describe')).nodes?.find((n) => /:ground(@|$)/.test(n.kind))?.id;
  for (const [i, [pair, name]] of [[pairSeat, 'Ada'], [pairSeat, 'Bo'], [second.pairSeat, 'Cy']].entries()) {
    const s = await pair({ world, dir: join(dir, 'seats'), label: name.toLowerCase(), name, pkg: process.env.V2_REPLICA_PKG }); seats.push(s);
    const j = await s.join(); if (!j.body) throw Error(`${name} has no body: ${JSON.stringify(j.answer).slice(0, 400)}`);
    say(`${name} walks`, (await s.cli('walk', `${3 + i * 1.2},27`, '--wait')).ok);
  }
  const [ada, bo, cy] = seats;
  for (const [word, one, two] of [['greeting', ['wave', 'salute'], ['bow', 'clap']], ['farewell', ['wave', 'hug'], ['bow', 'hug']]]) {
    const file = join(dir, `${word}.json`); writeFileSync(file, JSON.stringify(greet(`test:${word}`, one, two)));
    const d = await god('define', file); say(`${word} is defined`, d.ok === true ? d.defines : d);
    if (d.ok !== true) { bad = 1; continue; }
    const placed = await god('place', `test:${word}`, '--in', ground, '--at', word === 'greeting' ? '9,31' : '12,34'); say(`${word} is placed`, placed.ok === true ? 'yes' : placed);
    await sleep(2500);
    say(`${word}, together kinds`, (await bo.cli('together', 'kinds', word)).activities?.filter((a) => a.word === word).map((a) => a.does) ?? 'none');
    for (const [who, from] of [['from our client', ada], ['in the other role', cy]]) {
      const since = Date.now(), a = await from.cli('together', 'offer', word, 'Bo'); say(`${word}, offered ${who}`, a.ok === true ? 'ok' : a);
      await sleep(2500);
      const seen = await bo.cli('events'), told = (seen.events ?? []).filter((e) => e.what === 'offered').at(-1);
      say(`${word}, Bo is told (${who})`, told ? { does: told.does, word: told.touch ?? told.word, from: told.from } : JSON.stringify(seen).slice(-900));
      if (!told?.does) bad = 1;
      say(`${word}, Bo says no`, (await bo.cli('together', 'decline', word)).ok); await sleep(1500);
    }
  }
} finally { for (const s of seats) await s.cli('quit').catch(() => null); if (world) await stopWorld(world); }
process.exit(bad);
