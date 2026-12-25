#!/usr/bin/env node
// A day on the clock for the things the world itself moves (#10179): one served world on this machine for `--hours`
// hours, twelve of them in it, outdoors, in halls and upstairs, and eight Souls who walk to and fro among them, each by
// the client the world serves, from a script (no model). Halfway the world's server is stopped and started again. Two
// pages play the public stream (viewer.mjs): A from the first minute to the last, B opened anew every hour, as a visitor
// who comes by. Every hour what they saw is counted into <out>/hours.md, which needs nothing else to be read.
//
//   node tools/playtest/clock-day/day.mjs run --out <dir> [--hours 24] [--hour-ms 3600000] [--restart <hour, default the middle>] [--port 7900] [--client <dir>]
//   node tools/playtest/clock-day/day.mjs count <dir>          hours.md again, from what was written down
//
// `--client`: the client the world serves, in place of the pinned one, as run.sh takes it: the world's page draws with its
// replica, and one from before such things walked leaves them standing in a browser.
// V2_BIN and V2_REPLICA_PKG name the engine's programs and the replica, as for run.sh. Fake minds, loopback only. `touch
// <out>/STOP` ends it and everything it started; so does SIGTERM.
import { execFile, spawn } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { isMain } from '../../lib/is-main.mjs';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { streamUrl } from '../observer/new-engine/stream.mjs';
import { report } from './count.mjs';

const KIND = 'eden:bugbot', TEMPLATE = 'pond-village';
const NAMES = ['Alder', 'Birch', 'Cedar', 'Elm', 'Hazel', 'Linden', 'Rowan', 'Willow'];
/** Where the twelve live: on the open ground `[x, z]` m, or in a building, on its floor `level`, `[x, y, z]` m of it. */
const HOMES = [
  { say: 'the street, west', at: [40, 21.5] }, { say: 'the street, east', at: [57, 21.5] }, { say: 'the plaza, west', at: [70.5, 19] }, { say: 'the plaza, east', at: [79.5, 19] },
  { say: 'the village path', at: [5, 10] }, { say: 'the lawn by the pavilion', at: [14, 2] }, { say: 'the pond\'s bank', at: [-42, 2] }, { say: 'before the library', at: [74, 1] },
  { say: 'the library, by the door', in: 'eden-library-1', level: 0, at: [2, 0.1, 1] }, { say: 'the library, at the back', in: 'eden-library-1', level: 0, at: [-2.5, 0.1, -1.5] },
  { say: 'the third house, downstairs', in: 'eden-house-3', level: 0, at: [-3, 0.1, 1] }, { say: 'the third house, upstairs', in: 'eden-house-3', level: 1, at: [0, 2.9, -1] },
];
/** Elsewhere the Souls go, `[x, z]` m. */
const PLACES = [[0, 0], [75, 16.5], [75, 21.5], [66, 21], [30, 21.5], [48, 21.5], [-20, 4.5], [20, 0], [-39, 6], [62, 5], [9, 0], [84, 19]];

const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
/** One number in [0, 1) after another, the same for the same seed. */
function dice(seed) { let s = seed >>> 0; return () => { s = (s + 0x6d2b79f5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; }; }
const parse = (s) => { try { return JSON.parse(s); } catch { return null; } };
const lastJson = (text) => { for (const l of String(text).trim().split('\n').reverse()) { const v = parse(l); if (v && typeof v === 'object') return v; } return null; };

async function run(o) {
  const out = resolve(o.out), hours = Number(o.hours), hourMs = Number(o['hour-ms']), restart = o.restart === undefined ? Math.floor(hours / 2) : Number(o.restart), port = Number(o.port);
  if (existsSync(join(out, 'events.jsonl'))) throw Error(`${out} already holds a day`);
  mkdirSync(join(out, 'souls'), { recursive: true });
  const write = (f, line) => appendFileSync(join(out, f), `${JSON.stringify(line)}\n`);
  const ev = (ev, more = {}) => { write('events.jsonl', { wall: Date.now(), ev, ...more }); console.log(new Date().toISOString(), ev, JSON.stringify(more).slice(0, 300)); };
  const { V2_BIN, V2_REPLICA_PKG, PATH, HOME } = process.env, TMPDIR = process.env.TMPDIR ?? '/tmp';
  if (!V2_BIN || !V2_REPLICA_PKG) throw Error('V2_BIN and V2_REPLICA_PKG name the engine');

  let world = null, over = false;
  const souls = [], viewers = new Set();
  const down = async (why) => {
    if (over) return; over = true;
    ev('down', { why });
    for (const v of viewers) v.kill('SIGTERM');
    await Promise.all(souls.map((s) => command(s, ['quit'], 20_000).catch(() => null)));
    if (world && world.child.exitCode === null) { world.child.kill('SIGTERM'); for (let i = 0; i < 300 && world.child.exitCode === null && world.child.signalCode === null; i++) await sleep(100); }
    try { report(out); } catch (e) { ev('no-report', { why: String(e) }); }
    ev('ended', { why });
  };
  for (const s of ['SIGTERM', 'SIGINT']) process.on(s, () => void down(s).then(() => process.exit(143)));

  /** The world: run.sh's throwaway copy of the template, drawn by this checkout's page. */
  const serve = () => new Promise((ok, no) => {
    const child = spawn('bash', [join(REPO_ROOT, 'v2/tools/dev/run.sh'), '--copy', TEMPLATE, '--page', '--port', String(port), ...(o.client ? ['--client', resolve(o.client)] : [])], { cwd: REPO_ROOT, env: { PATH, HOME, TMPDIR, V2_BIN, V2_REPLICA_PKG }, stdio: ['ignore', 'pipe', 'pipe'] });
    let said = '';
    const hear = (d) => { said += d; appendFileSync(join(out, 'world.log'), d); };
    child.stdout.on('data', (d) => { hear(d); const word = (k) => new RegExp(`^${k} +(\\S+)`, 'm').exec(said)?.[1]; if (/^end /m.test(said) && word('god')) ok({ child, god: word('god'), page: word('page'), dir: dirname(word('god')), said: () => said }); });
    child.stderr.on('data', hear);
    child.on('exit', (code, signal) => { no(Error(`the world ended before it was up (${code ?? signal})`)); if (!over) { ev('world-ended', { code, signal }); void down('the world ended').then(() => process.exit(1)); } });
  });
  /** One client command in a Soul's own home → its last JSON line. */
  const command = (s, words, limitMs = 240_000) => new Promise((ok) => {
    const t = Date.now();
    execFile(process.execPath, [s.client, ...words], { cwd: s.folder, env: { PATH, HOME: s.folder, TMPDIR, SOULS_HOME: join(s.folder, '.souls'), SOULS_REPLICA_PKG: V2_REPLICA_PKG, BRAIN_MODE: 'fake' }, timeout: limitMs, killSignal: 'SIGKILL', maxBuffer: 1 << 26 },
      (e, so, se) => ok({ ...(lastJson(so) ?? { ok: false, code: e?.killed ? 'hung' : 'no-json', raw: (so + se).slice(-300) }), ms: Date.now() - t }));
  });

  world = await serve();
  ev('world', { page: world.page });
  const god = (...words) => new Promise((ok) => execFile(world.god, words, { timeout: 120_000, maxBuffer: 1 << 26 }, (e, so, se) => ok(parse(so) ?? lastJson(so) ?? { ok: false, raw: (so + se).slice(-300) })));
  let shown = [], ground = null;
  for (let i = 0; i < 60 && !(shown.length && ground); i++) { shown = (await god('map')).buildings?.shown ?? []; ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  if (!ground) throw Error('the creator sees no ground');
  const holds = {}, building = async (name) => (holds[name] ??= (await god('describe', shown.find((b) => b.name === name).id)).holds ?? []);
  const floorOf = async (name, level) => (await building(name)).filter((h) => h.kind === 'eden:floor').map((h) => h.id).sort((a, b) => a.split('-').pop() - b.split('-').pop())[level];
  const roll = dice(20261224), things = [];
  for (const h of HOMES) {
    const [where, y] = h.in ? [await floorOf(h.in, h.level), h.at[1]] : [ground, 0], x0 = h.at[0], z0 = h.at.at(-1);
    let got = null, at;
    const about = h.in ? [3.5, 2.5] : [1, 1];
    for (let i = 0; i < 60 && !got?.ok; i++) {
      at = [x0 + (i ? (roll() * 2 - 1) * about[0] : 0), y, z0 + (i ? (roll() * 2 - 1) * about[1] : 0)].map((v) => +v.toFixed(2));
      got = await god('place', KIND, '--in', where, '--at', at.join(','));
      if (!got.ok) continue;
      // One put between two desks has nowhere to go, and stands: such a one lives elsewhere. The places it goes to are the
      // first entry of the walk the world gave it (field 112); that it has none is said in field 113. Three or more, or in a
      // room where twenty tries found no such spot, two.
      let places = 0, no = null;
      for (let k = 0; k < 20 && !places && !no; k++) {
        await sleep(300);
        const f = (await god('describe', got.names[1])).fields ?? {};
        places = (f['112'] ?? []).find(([n]) => n === 1)?.[1].length ?? 0; no = (f['113'] ?? []).find(([n]) => n === 8)?.[1] ?? null;
      }
      if (places < (i < 20 ? 3 : 2)) { ev('elsewhere', { say: h.say, at, places, no }); await god('remove', got.names[1]); got = { ok: false, places, no }; } else got.places = places;
    }
    ev('placed', { say: h.say, at, in: where, ok: !!got.ok, id: got.names?.[1] ?? null, places: got.places, ...(got.ok ? {} : { got }) });
    if (!got.ok) throw Error(`nothing is placed at ${h.say}`);
    things.push({ id: got.names[1], say: h.say, at, ground: !h.in });
  }
  writeFileSync(join(out, 'things.json'), JSON.stringify(things, null, 1));
  // What the Souls go to indoors: furniture of three buildings, upstairs too.
  const inside = [];
  for (const b of ['eden-library-1', 'eden-house-3', 'eden-house-2']) for (const h of await building(b)) if (/sofa|table|shelf|armchair|bed$|piano$|dresser/.test(h.kind)) inside.push(h.id);

  const client = Buffer.from(await (await fetch(new URL('soul.mjs', world.page))).arrayBuffer());
  for (const name of NAMES) {
    const folder = join(out, 'souls', name.toLowerCase()), s = { name, folder, client: join(folder, 'soul.mjs') };
    mkdirSync(folder, { recursive: true }); writeFileSync(s.client, client);
    const asked = await command(s, ['pair', world.page, '--name', name], 60_000);
    if (!asked.code) throw Error(`${name}: the pairing gave no code: ${JSON.stringify(asked).slice(0, 300)}`);
    const yes = await fetch(new URL('/v1/pair/approve', world.page), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: `owner-of-${name.toLowerCase()}` }) });
    if (!yes.ok) throw Error(`${name}: the approval answered ${yes.status}`);
    souls.push(s);
    await command(s, ['start'], 90_000);
    for (let i = 0; i < 120 && !s.body; i++) { const st = await command(s, ['status'], 30_000); if (st.connected && !st.syncing && st.body) s.body = st.body; else await sleep(500); }
    ev('soul', { name, body: s.body ?? null });
    if (!s.body) throw Error(`${name} did not arrive`);
  }
  writeFileSync(join(out, 'souls.json'), JSON.stringify(souls.map(({ name, body }) => ({ name, body })), null, 1));

  const advert = await (await fetch(new URL('views/world.json', world.page))).json(), stream = streamUrl(world.page, advert);
  const look = (name, file, until, track) => {
    const v = spawn(process.execPath, ['--max-old-space-size=1024', join(import.meta.dirname, 'viewer.mjs'), '--stream', stream, '--pkg', V2_REPLICA_PKG, '--out', join(out, file), '--name', name, '--until', String(until), ...(track ? ['--track', join(out, track)] : [])], { cwd: REPO_ROOT, env: { PATH, HOME, TMPDIR }, stdio: ['ignore', 'pipe', 'pipe'] });
    for (const s of [v.stdout, v.stderr]) s.on('data', (d) => appendFileSync(join(out, 'viewers.log'), `${name}: ${d}`));
    viewers.add(v); v.on('exit', (code, signal) => { viewers.delete(v); if (!over && Date.now() < until - 1000) { ev('viewer-ended', { name, code, signal }); if (name === 'A') void sleep(1000).then(() => look('A', file, until, track)); } });
  };
  const t0 = Date.now(), end = t0 + hours * hourMs;
  ev('begun', { t0, hours, hourMs, restart, port, stream });
  look('A', 'a.jsonl', end + 90_000, 'track.jsonl');

  // Each Soul goes somewhere, stands a while and goes on.
  const outdoors = things.filter((t) => t.ground), walks = Promise.all(souls.map(async (s, k) => {
    const roll = dice(1000 + k), pick = (l) => l[Math.floor(roll() * l.length)];
    let wrong = 0;
    await sleep(k * 700);
    while (!over && Date.now() < end) {
      const r = roll(), near = pick(outdoors).at;
      const to = r < 0.45 ? `walk:${(near[0] + roll() * 4 - 2).toFixed(2)},${(near[2] + roll() * 4 - 2).toFixed(2)}` : r < 0.75 && inside.length ? `walk:${pick(inside)}` : `walk:${pick(PLACES).join(',')}`;
      const wall = Date.now(), a = await command(s, ['act', to, '--wait']), last = a.receipt?.answers?.at(-1) ?? {};
      const ok = a.ok !== false && !['refused', 'failed'].includes(last.answer);
      write('walks.jsonl', { wall, name: s.name, to, ms: a.ms, ok, ...(ok ? {} : { code: a.code ?? last.code ?? last.reason ?? last.answer ?? null, raw: a.raw }) });
      // a client that is not there any more is started again, and the day says so
      wrong = ok ? 0 : wrong + 1;
      if (wrong >= 4) { const st = await command(s, ['status'], 30_000); if (!st.connected) { ev('client-again', { name: s.name, status: st }); await command(s, ['start'], 90_000); } wrong = 0; }
      await sleep(ok ? 3_000 + roll() * 27_000 : 3_000);
    }
  }));

  for (let h = 0; h < hours && !over; h++) {
    look(`B${h + 1}`, 'b.jsonl', t0 + (h + 1) * hourMs + 75_000);
    if (h === restart) void (async () => {
      await sleep(hourMs / 2);
      if (over) return;
      const count = () => world.said().split('restarted worldd').length, had = count(), t = Date.now();
      ev('restart'); world.child.kill('SIGUSR1');
      while (count() === had && Date.now() - t < 300_000) await sleep(100);
      ev('restarted', { ms: Date.now() - t, ok: count() > had });
    })();
    const next = t0 + (h + 1) * hourMs;
    while (!over && Date.now() < next) {
      if (existsSync(join(out, 'STOP'))) { await down('STOP'); process.exit(0); }
      await sleep(Math.min(5_000, Math.max(1, next - Date.now())));
    }
    if (over) break;
    let health = null; try { health = JSON.parse(readFileSync(join(world.dir, 'world/health.json'), 'utf8')); } catch { /* none */ }
    const size = await new Promise((ok) => execFile('du', ['-sk', join(world.dir, 'world')], (e, so) => ok(parseInt(so) || null)));
    const rss = await new Promise((ok) => execFile('ps', ['-axo', 'rss=,comm=,args='], { maxBuffer: 1 << 26 }, (e, so) => ok(so.split('\n').filter((l) => l.includes(world.dir) && /\bworldd\b/.test(l.trim().split(/\s+/)[1] ?? '')).reduce((n, l) => n + parseInt(l), 0) || null)));
    write('hours.jsonl', { h: h + 1, from: t0 + h * hourMs, to: next, worldKb: size, worlddKb: rss, health });
    // the hour's last minute is written a little after it ended
    setTimeout(() => { if (!over) try { report(out); } catch (e) { ev('no-report', { why: String(e.stack).slice(0, 300) }); } }, 70_000);
  }
  if (!over) { await sleep(80_000); await down('the day is over'); }
  await Promise.race([walks, sleep(5_000)]);
}

if (isMain(import.meta.url)) {
  const [what, ...rest] = process.argv.slice(2);
  if (what === 'count' && rest[0]) console.log(report(resolve(rest[0])));
  else if (what === 'run') {
    const { values } = parseArgs({ args: rest, options: { out: { type: 'string' }, hours: { type: 'string', default: '24' }, 'hour-ms': { type: 'string', default: '3600000' }, restart: { type: 'string' }, port: { type: 'string', default: '7900' }, client: { type: 'string' } } });
    if (!values.out) throw Error('--out <dir>');
    await run(values).then(() => process.exit(0), (e) => { console.error(e.stack); process.emit('SIGTERM'); });
  } else { console.error('usage: day.mjs run --out <dir> [--hours 24] | count <dir>'); process.exit(2); }
}
