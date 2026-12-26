#!/usr/bin/env node
// An outing by car with real agents (#4932): a throwaway local world of a template with one open car near where Souls arrive, and
// one live Claude Code session for each Soul, set up as a person's own is (its own home, the client the world serves, one
// process that stays open, so what its listener prints wakes it). Each is told only what a person would type. The runner sends
// nothing else, helps nobody and drives nothing; it writes down what each agent read and did, and where everybody was.
//
//   node tools/playtest/outing/outing.mjs --out <new folder> --ask <file: one plain request> [--names Wren,Moss,Juno]
//        [--template worlds/templates/mars-bombay-beach.json] [--model claude-opus-5-6] [--minutes 45] [--quiet 180] [--client <a built client, soul's served/build.mjs --out>]
//   --roads: the highway and the streets, the paved roads, say in this world's own copy of the template that cars drive on them both ways, so that a
//   car keeps to them; no template says so yet.
//   --world <folder>: a stopped world's own folder, with its car in it, in the template's place: it is copied, the copy runs, nothing is placed.
//   --page <a world's page> [--car <the car's id>]: Souls of their own join a world that runs already, in the throwaway world's place: each home gets
//   the client that page serves, asks to be paired, and its code is written to <out>/codes.txt (`<Name> <code>`); whoever may lets it in, as an operator
//   with v2/tools/ops/test-soul (v2/docs/runbook/test-souls.md), and takes it out again after the run. The runner approves nothing and retires nobody. A name
//   somebody there has already is refused before any code is asked for.
//   --fake: scripted minds (fake.mjs) in the agents' place, to try everything but the agents: no model, no login.
//   V2_BIN, V2_REPLICA_PKG: the engine's programs and replica (v2/tools/dev/run.sh); without them they are built.
//
// While it runs, a line added to <out>/owner.txt goes out as the owner's next line: `all: <words>` or `<Name>: <words>`; `end`
// ends the run. It ends by itself after --minutes, or when nobody has said, done or been anywhere new for --quiet seconds.
// Written to <out>: said.jsonl (each owner line and each agent's answer), <Name>.jsonl (the session's events), track.jsonl
// (once a second: the car, who sits in it, where each Soul is), car.jsonl (ten times a second: [world time µs, x, z, yaw, y],
// for a film's camera), made.json (what the world was made from), heard.jsonl (what was said in the world), world/ (its folder,
// with its history: a span of it can be filmed afterwards).
//
// Only runs that test the agents use this: it is live. It uses the login the tester's Claude Code has, and no key.
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, constants, copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { parseArgs } from 'node:util';
import { AGENT_FLAGS, liveSession, personEnv, seatSettings, walkHome } from '../../first-day/agent.mjs';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { worldOf } from '../../launch-video/scene.mjs';
import * as L from '../../worlds/bombay-beach/layout.mjs';
import { startWorld, stopWorld } from '../arena/new-engine/world.mjs';
import { servedRun } from '../lib/served-run.mjs';
import { closeViewers, pageKey, streamViewer } from '../observer/new-engine/stream.mjs';
import { fakeMind } from './fake.mjs';

const { values: o } = parseArgs({ options: { out: { type: 'string' }, ask: { type: 'string' }, names: { type: 'string', default: 'Wren,Moss,Juno' }, template: { type: 'string', default: 'worlds/templates/mars-bombay-beach.json' },
  model: { type: 'string', default: 'claude-opus-5-6' }, minutes: { type: 'string', default: '45' }, quiet: { type: 'string', default: '180' }, client: { type: 'string' }, homes: { type: 'string' }, fake: { type: 'boolean', default: false }, world: { type: 'string' }, page: { type: 'string' }, car: { type: 'string' }, roads: { type: 'boolean', default: false } } });
if (!o.out || !o.ask) { console.error('outing.mjs --out <new folder> --ask <file>'); process.exit(2); }
const dir = resolve(o.out);
if (existsSync(dir)) { console.error(`${dir} exists: name a new folder`); process.exit(2); }
mkdirSync(dir, { recursive: true, mode: 0o700 });
const ask = readFileSync(o.ask, 'utf8').trim(), NAMES = o.names.split(','), t0 = Date.now(), secs = () => +((Date.now() - t0) / 1000).toFixed(1);
const put = (file, rec) => appendFileSync(join(dir, file), JSON.stringify({ at: secs(), ...rec }) + '\n');
const say = (what, facts = {}) => { console.log(JSON.stringify({ at: secs(), what, ...facts })); put('run.jsonl', { what, ...facts }); };
const text = (c) => (typeof c === 'string' ? c : (c ?? []).map((x) => x.text ?? '').join('\n'));

/** Where the car stands: in the right-hand lane of the road out of the camp, 14 m along it, facing the way out. */
const [a, b] = L.right(L.CAR_WAY.map(([x, z]) => [x, z]), 1.75), l = Math.hypot(b[0] - a[0], b[1] - a[1]);
const at = [a[0] + (b[0] - a[0]) * 14 / l, a[1] + (b[1] - a[1]) * 14 / l].map((v) => +v.toFixed(2)), yaw = +Math.atan2(b[0] - a[0], b[1] - a[1]).toFixed(4);
let template = o.template;
if (o.roads) {
  const t = JSON.parse(readFileSync(resolve(REPO_ROOT, o.template), 'utf8')), names = [];
  for (const b of t.batches) for (const q of b.ops) if (q.op === 'place' && ['core/street@1', 'core/road@1'].includes(q.def) && (q.name === 'highway-111' || q.about?.kind === 'street')) { q.params = { ...q.params, drive: 'both' }; names.push(q.name); }
  writeFileSync(template = join(dir, 'template.json'), JSON.stringify(t)); say('marked as roads for cars', { names: names.join(' ') });
}
const made = { template, map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }],
  add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: at, r: yaw }] };

if (o.page && (o.world || o.roads || o.client)) { console.error('--page: the world is there already, with its own things and its own client'); process.exit(2); }
if (o.world && !existsSync(join(o.world, 'world/world.json'))) { console.error(`${o.world}: no world's folder (world/world.json)`); process.exit(2); }
writeFileSync(join(dir, 'made.json'), JSON.stringify(o.page ? { page: true } : o.world ? { world: true } : { ...made, template: o.roads ? 'template.json' : template }));

const run = servedRun({ log: (s) => say('run', { s }) }), seats = [];
let world, viewer, busy = 0, lastNews = Date.now(), over = null, newest = null;
const cut = (s, n = 300) => String(s ?? '').replace(/\s+/g, ' ').slice(0, n);

/** One Soul with the client the world serves in a home of its own, paired by the client's own `pair`, approved by its owner. */
async function pair(name) {
  const home = walkHome(REPO_ROOT, o.homes ?? dir, o.fake ? { keychains: null } : {}), souls = join(home, '.souls'), cwd = join(home, 'chat'), env = { ...personEnv(process.env, { home }), BRAIN_MODE: 'fake' };
  mkdirSync(souls, { recursive: true }); mkdirSync(cwd);
  if (o.page) {   // as the start page gives it, checked against the hash served beside it
    const get = async (f) => { const x = await fetch(new URL(f, world.page), { signal: AbortSignal.timeout(30_000) }); if (!x.ok) throw Error(`${f}: ${x.status}`); return Buffer.from(await x.arrayBuffer()); };
    const client = await get('soul.mjs'), sum = String(await get('soul.mjs.sha256')).trim().split(/\s+/)[0];
    if (createHash('sha256').update(client).digest('hex') !== sum) throw Error('soul.mjs is not the one its published hash names');
    writeFileSync(join(souls, 'soul.mjs'), client);
  } else copyFileSync(join(world.dir, 'client/soul.mjs'), join(souls, 'soul.mjs'));
  const cli = (words, onText) => new Promise((ok) => { const p = spawn(process.execPath, [join(souls, 'soul.mjs'), ...words], { cwd, env, stdio: ['ignore', 'pipe', 'pipe'] }); let out = ''; p.stdout.on('data', (d) => { out += d; onText?.(out); }); p.stderr.on('data', (d) => { out += d; onText?.(out); }); p.on('close', (code) => ok({ code, out })); });
  run.home(souls, () => cli(['quit']));
  let code = null;
  const r = await cli(['pair', world.page, '--name', name, '--wait'], (s) => {
    const m = /\bcode"?\W{1,4}([A-Z0-9]{4}-[A-Z0-9]{4})\b/.exec(s); if (!m || code) return; code = m[1];
    if (o.page) { appendFileSync(join(dir, 'codes.txt'), `${name} ${code}\n`); say('waits to be let in', { name, code }); return; }
    fetch(new URL('/v1/pair/approve', world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code, confirm: true, test_person: 'owner', name }) }).then(async (x) => say('approved', { name, status: x.status, said: x.ok ? undefined : cut(await x.text()) }), (e) => say('the approval failed', { name, why: e.message }));
  });
  if (r.code !== 0) throw Error(`${name} did not pair (${r.code}): ${r.out.slice(-600)}`);
  const status = await cli(['status']);
  const body = /"body"\s*:\s*"([^"]+)"/.exec(status.out)?.[1] ?? null;
  await cli(['listening', 'yes']);
  say('paired', { name, body });
  return { name, home, cwd, env, body, cli };
}

/** The agent's session, open for the whole run. Every event is kept; what it does between the owner's lines too. */
function open(seat) {
  const calls = new Map();
  const seen = (e) => {
    put(`${seat.name}.jsonl`, e); lastNews = Date.now();
    for (const c of Array.isArray(e.message?.content) ? e.message.content : []) {
      if (e.type === 'assistant' && c.type === 'text' && c.text.trim()) { put('said.jsonl', { who: seat.name, words: c.text }); console.log(`${secs()} ${seat.name}: ${cut(c.text, 700)}`); }
      if (e.type === 'assistant' && c.type === 'tool_use') { calls.set(c.id, cut(c.input?.command ?? JSON.stringify(c.input), 400)); console.log(`${secs()} ${seat.name} $ ${calls.get(c.id)}`); }
      if (e.type === 'user' && c.type === 'tool_result') console.log(`${secs()} ${seat.name} = ${cut(text(c.content), 500)}`);
    }
  };
  seat.chat = o.fake ? fakeMind({ seat, names: NAMES, row: () => newest, onBetween: seen }) : liveSession({ cwd: seat.cwd, model: o.model, settings: seatSettings({ home: seat.home, world: world.page }), env: seat.env, flags: AGENT_FLAGS, onBetween: seen, onSpawn: (p) => { seat.pid = p.pid; } });
  run.onStop(() => seat.chat.close());
  let line = Promise.resolve();
  seat.tell = (words) => (line = line.then(async () => {
    busy++; put('said.jsonl', { who: 'owner', to: seat.name, words }); console.log(`${secs()} owner -> ${seat.name}: ${words}`);
    const r = await seat.chat.say(words, { onEvent: seen, maxSec: 3000 });
    busy--; lastNews = Date.now(); say('answered', { name: seat.name, seconds: Math.round(r.ms / 1000), refused: r.refused ?? undefined, exit: r.exit ?? undefined, stderr: r.answered ? undefined : cut(r.stderr) });
    return r;
  }));
}

const theCar = (v) => (o.car ? v.node(o.car) : [...v.nodes.values()].find((n) => /open_car/.test(n.kind)));

/** The world as its visitors see it, by its public stream. */
async function look() {
  const stream = o.page ? new URL((await fetch(new URL('v1/bootstrap', world.page), { signal: AbortSignal.timeout(15_000) }).then((x) => x.json())).stream.replace(/\/?$/, '/'), world.page).href : null;
  const v = await streamViewer({ world, stream, pkg: process.env.V2_REPLICA_PKG, onPart: () => {} });
  if (!await v.until((x) => x.nodes.size > 0, 60_000)) throw Error(`the world's stream shows nothing: ${v.errors[0] ?? 'no copy in 60 s'}`);
  return v;
}

async function watch() {
  const v = viewer;
  const { courseAt } = await import('replica');
  const where = (n) => { if (!n) return null; if (n.course?.length > 1) { try { const c = courseAt(n.course, BigInt(Date.now() * 1000)); return { x: Number(c[0]) / 1e6, z: Number(c[2]) / 1e6, goes: true }; } catch { /* not under way */ } } return { x: n.pos[0] / 1e6, z: n.pos[2] / 1e6, goes: false }; };
  const r1 = (p) => p && [+p.x.toFixed(1), +p.z.toFixed(1)];
  let heard = 0, was = '', stood = null;
  // the car's pose, ten times a second; until a way begins it is where it was
  const pose = (n) => { if (n.course?.length > 1) { try { const c = courseAt(n.course, BigInt(Date.now() * 1000)); return [Number(c[0]) / 1e6, Number(c[2]) / 1e6, Number(c[6]) / 180_000 * Math.PI, Number(c[1]) / 1e6]; } catch { if (stood) return stood; } } return [n.pos[0] / 1e6, n.pos[2] / 1e6, 2 * Math.atan2(n.rot[2], n.rot[0]), n.pos[1] / 1e6]; };
  (async () => { while (!over) { const n = theCar(v); if (n) { stood = pose(n); appendFileSync(join(dir, 'car.jsonl'), JSON.stringify([Date.now() * 1000, ...stood.map((q) => +q.toFixed(4))]) + '\n'); } await sleep(100); } })();
  (async () => { while (!over) {
    const car = theCar(v), p = where(car), souls = {};
    for (const s of seats) { const n = v.node(s.body); souls[s.name] = !n ? 'gone' : car && n.parent === car.id ? 'in the car' : r1(where(n)); }
    const row = { car: r1(p), goes: p?.goes ?? null, souls }; newest = row; put('track.jsonl', { us: Date.now() * 1000, ...row });
    const key = JSON.stringify([r1(p)?.map((q) => Math.round(q / 3)), Object.values(souls).map((q) => (Array.isArray(q) ? q.map((w) => Math.round(w / 3)) : q))]);
    if (key !== was) { was = key; lastNews = Date.now(); }
    for (const s of v.said().slice(heard)) { heard++; const who = seats.find((x) => x.body === s.speaker)?.name ?? s.speaker; put('heard.jsonl', { who, words: s.words }); console.log(`${secs()} (in the world) ${who}: ${s.words}`); lastNews = Date.now(); }
    if (v.errors.length) { say('the viewer fails', { errors: v.errors.slice(0, 2) }); break; }
    await sleep(1000);
  } })();
  return v;
}

try {
  // a kept world: a copy of it (copy-on-write where the disk can), without the sockets and locks of the run it comes from
  if (o.world) cpSync(resolve(o.world), join(dir, 'world'), { recursive: true, mode: constants.COPYFILE_FICLONE, filter: (f) => !/\/(w\.sock|w\.views|ctl\.lock)$/.test(f) });
  if (o.page) { world = { page: o.page.replace(/\/*$/, '/') }; run.onStop(() => closeViewers()); }
  else {
    const facts = o.world ? null : worldOf(made, dir).facts;
    world = await startWorld({ facts, dir: join(dir, 'world'), history: true });
    run.onStop(async () => { closeViewers(); await stopWorld(world); });
  }
  if (o.client) cpSync(o.client, join(world.dir, 'client'), { recursive: true });   // the world serves it in the pinned one's place
  say('the world runs', { page: world.page, pid: world.pid, bootMs: world.bootMs, car: o.world || o.page ? 'its own' : at });
  viewer = await look();
  if (!theCar(viewer)) throw Error(`no open car${o.car ? ` ${o.car}` : ''} in this world`);
  if (o.page) for (const n of viewer.nodes.values()) if (NAMES.some((x) => x.toLowerCase() === String(n.name ?? '').toLowerCase())) throw Error(`${n.name} is a name in this world already: choose another`);
  for (const n of NAMES) seats.push(await pair(n));
  await watch();
  seats.forEach(open);
  // What the chat already holds when a person has just paired a Soul in it: which Soul, which client, and the guide.
  await Promise.all(seats.map((s) => s.tell(`You look after my Soul ${s.name}. It is already paired, with the Souls client in ~/.souls on this computer. Run \`node ~/.souls/soul.mjs help skill\` to learn how, then carry on with ${s.name} and listen for my messages. I'll tell you here what I'd like.`)));
  say('ready');
  seats.forEach((s) => s.tell(ask));
  writeFileSync(join(dir, 'owner.txt'), '');
  let read = 0;
  while (!over) {
    await sleep(500);
    const lines = readFileSync(join(dir, 'owner.txt'), 'utf8').split('\n').slice(0, -1);
    for (const line of lines.slice(read)) {
      read++; const m = /^(\w+):\s*(.+)$/.exec(line);
      if (line.trim() === 'end') over = 'ended by hand';
      else if (m) seats.filter((s) => m[1] === 'all' || m[1] === s.name).forEach((s) => s.tell(m[2]));
    }
    if (secs() > +o.minutes * 60) over = 'time is up';
    else if (!busy && Date.now() - lastNews > +o.quiet * 1000) over = 'quiet';
  }
  say('over', { why: over });
} catch (e) { say('failed', { why: String(e.stack ?? e).slice(0, 1500) }); process.exitCode = 1; }
finally { over ??= 'failed'; await run.stop(); say('closed'); process.exit(process.exitCode ?? 0); }
