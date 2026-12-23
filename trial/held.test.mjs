// Trial only: two Souls use each of 19 kinds whose old entry the live worlds keep. A world is born on 0.196's programs
// with those texts, its things placed, stopped; then ARM=old starts it again on 0.196, ARM=new takes it to the release's
// entries (`worldd entries stage`) and starts it on the release's programs. The pinned client plays; fake minds.
import { strict as assert } from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { appendFileSync, chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pinnedClient } from '../v2/client/test/compat/pinned/source.mjs';

const client = await pinnedClient();
console.log('client', client.version);
const { request } = await client.module('daemon/client.mjs'), { runtimeOf } = await client.module('home/home.mjs');
const { ARM, OLDBIN, NEWBIN, OLDLIB, NEWLIB, OLDKINDS, NEWKINDS, HELD } = process.env;
const SOULS = client.cli, GOD = join(client.src, 'creator/souls-god.mjs');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const dir = mkdtempSync(join(tmpdir(), 'held-')), world = join(dir, 'world'), HOME = join(dir, 'h');
mkdirSync(HOME);
let PKG = OLDLIB, procs = [];
function run(path, args, ready) {
  const p = spawn(path, args, { stdio: ['ignore', 'pipe', 'pipe'], env: { PATH: process.env.PATH, HOME, BRAIN_MODE: 'fake' } });
  if (ready) procs.push(p);
  return new Promise((ok, fail) => {
    let out = ''; const take = (d) => { out += d; const m = ready?.exec(out); if (m) ok({ p, m }); };
    p.stdout.on('data', take); p.stderr.on('data', take); p.tail = () => out.slice(-2500);
    p.on('exit', (c) => (ready ? fail(new Error(`${path} ended (${c}): ${out.slice(-2000)}`)) : ok({ code: c, out })));
  });
}
async function waitFor(f, ms = 30_000) {
  for (const until = Date.now() + ms; ; await sleep(250)) { const v = await f(); if (v) return v; if (Date.now() > until) return null; }
}
let quiet = false;
const cli = (path, home, args) => {
  const r = spawnSync(process.execPath, [path, ...args.map(String)], { env: { PATH: process.env.PATH, HOME, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG }, encoding: 'utf8', timeout: 90_000, maxBuffer: 64e6 });
  const last = (r.stdout ?? '').trim().split('\n').at(-1) ?? '';
  if (!quiet) console.log(`$ ${path === GOD ? 'god' : 'souls'} ${args.join(' ').slice(0, 200)}\n   ${last.slice(0, 700)}`);
  try { return JSON.parse(last); } catch { return { ok: false, code: 'no-answer', detail: (r.stderr || last).slice(-300) }; }
};

// The world of 0.196, with the nineteen old texts in the place of its own.
const flat = join(dir, 'kinds'); cpSync(OLDKINDS, flat, { recursive: true });
const held = new Map(readdirSync(HELD).map((f) => JSON.parse(readFileSync(join(HELD, f), 'utf8'))).map((e) => [e.kind, e]));
let put = 0;
const walk = (d) => { for (const f of readdirSync(d, { withFileTypes: true })) { const p = join(d, f.name); if (f.isDirectory()) walk(p); else if (f.name.endsWith('.json')) { const k = JSON.parse(readFileSync(p, 'utf8')).kind; if (held.has(k)) { writeFileSync(p, JSON.stringify(held.get(k))); put++; } } } };
walk(flat); assert.equal(put, 19, `old texts put in place: ${put}`);
const creator = `${randomBytes(16).toString('hex')}-1`;
const made = await run(join(OLDBIN, 'testworld'), ['--seed', '1', '--things', '0', '--out', dir]);
assert.equal(made.code, 0, made.out);
const seeded = await run(join(OLDBIN, 'worldd'), ['seed', '--facts', join(dir, 'testworld-s1-t0.facts.json'), '--dir', world, '--souls', '2', '--at', '5,5', '--entries', flat, '--creator', creator]);
assert.equal(seeded.code, 0, seeded.out);
const tokens = readFileSync(join(world, 'souls.tokens'), 'utf8').trim().split('\n'), godToken = `creator-${creator}.${randomBytes(32).toString('hex')}`;
appendFileSync(join(world, 'tokens'), `creator-${creator} ${createHash('sha256').update(godToken).digest('hex')}\n`);

const idOf = (t) => `s_${t.split('.')[0].slice('soul-'.length)}`;
const people = [{ name: 'a', id: idOf(tokens[0]), token: tokens[0] }, { name: 'b', id: idOf(tokens[1]), token: tokens[1] }, { name: 'god', id: `c_${creator}`, token: godToken }];
let a, b, god;
async function serve(bin, lib, home) {
  PKG = lib; procs = [];
  await run(join(bin, 'worldd'), ['serve', '--dir', world], /listening /);
  await waitFor(() => existsSync(join(world, 'activities.json')), 20_000);
  const { m } = await run(join(bin, 'gatewayd'), ['--listen', '127.0.0.1:0', '--world', join(world, 'gateway.sock'), '--tokens', join(world, 'tokens'), '--build', `1220${'ab'.repeat(32)}`, '--entries', join(world, 'entries')], /listening (\S+)\n/);
  [a, b, god] = people.map((p) => {
    const at = join(dir, home, p.name, '.souls'); mkdirSync(join(at, 'kinds'), { recursive: true });
    writeFileSync(join(at, 'config.json'), JSON.stringify({ worlds: { local: { url: 'http://127.0.0.1/', gateway: `ws://${m[1]}/v2/ws` } } }));
    writeFileSync(join(at, 'credentials.json'), JSON.stringify({ souls: { [p.id]: { local: { token: p.token } } } }), { mode: 0o600 }); chmodSync(join(at, 'credentials.json'), 0o600);
    return { ...p, home: at, rt: runtimeOf(at, p.id) };
  });
  for (const s of [a, b, god]) { cli(s === god ? GOD : SOULS, s.home, ['status']); assert.ok(await waitFor(async () => { const r = await request(s.rt.socket, { op: 'status' }).catch(() => ({})); return r.connected && !r.syncing; }, 90_000), `${s.name} connected`); }
}
async function stop() {
  for (const s of [a, b, god]) await request(s.rt.socket, { op: 'stop' }).catch(() => {});
  const codes = [];
  for (const p of [...procs].reverse()) { const was = p.exitCode; p.kill('SIGTERM'); await waitFor(() => p.exitCode !== null || p.signalCode, 20_000); codes.push([was, p.exitCode, p.signalCode]); }
  return codes;
}
const soul = (s, ...w) => cli(SOULS, s.home, w);

await serve(OLDBIN, OLDLIB, 'h0');
for (const s of [a, b]) { s.body = soul(s, 'status').body; if (!s.body) { soul(s, 'act', 'life:join'); s.body = await waitFor(() => soul(s, 'status').body, 20_000); } }
const bodies = [a.body, b.body]; assert.ok(bodies.every(Boolean), 'both have a body');
const describe = () => { quiet = true; const n = cli(GOD, god.home, ['describe']).nodes ?? []; quiet = false; return n; };
const ground = await waitFor(() => describe().find((n) => /:ground/.test(n.kind))?.id, 60_000); assert.ok(ground);
const THINGS = [['eden:dance_floor', '-8,0,20'], ['eden:hall_lecture', '-20,0,8'], ['eden:screen_lecture', '-20,0,-14'], ['eden:petanque_piste', '18,0,8'], ['eden:sailboat', '26,0,-12'], ['eden:shared_meal', '8,0,-10'],
  ['eden:bench', '-20,0,5'], ['eden:bench', '-18,0,5'], ['eden:bench', '-21,0,-10'], ['eden:bench', '-19,0,-10']];
const thing = {};
for (const [k, at] of THINGS) {
  const title = `T ${k.slice(5)} ${at.replaceAll(',', ' ')}`, r = cli(GOD, god.home, ['place', k, '--in', ground, '--at', at, '--title', title]);
  if (r.ok) thing[k] ??= await waitFor(() => describe().find((n) => n.name === title)?.id, 20_000); else console.log('NOT PLACED', k);
}
console.log('things', JSON.stringify(thing), 'stopped', JSON.stringify(await stop()));

if (ARM === 'new') {
  const e = spawnSync(join(NEWBIN, 'worldd'), ['entries', 'stage', '--dir', world, '--kinds', NEWKINDS], { encoding: 'utf8', maxBuffer: 64e6 });
  const lines = e.stdout.split('\n');
  console.log(`stage exit ${e.status}\n${lines.filter((l) => !/^(add|change|same)/.test(l)).slice(-60).map((l) => l.slice(0, 260)).join('\n')}\n${e.stderr.slice(-800)}`);
  // Read from the staged folder itself, not from the printed lines: which of the nineteen stay as they were.
  const by = (d) => new Map(readdirSync(d).filter((f) => f.endsWith('.json')).map((f) => readFileSync(join(d, f), 'utf8')).map((t) => [JSON.parse(t).kind, t]));
  const was = by(join(world, 'entries')), now = by(join(world, 'entries.next'));
  const same = [...held.keys()].filter((k) => was.get(k) === now.get(k));
  console.log(`of the 19 old texts ${same.length} are kept as they were; taken to the release's: ${[...held.keys()].filter((k) => !same.includes(k)).join(' ') || 'none'}`);
  renameSync(join(world, 'entries'), join(world, 'entries.before')); renameSync(join(world, 'entries.next'), join(world, 'entries'));
}
await serve(...(ARM === 'new' ? [NEWBIN, NEWLIB] : [OLDBIN, OLDLIB]), 'h1');
[a.body, b.body] = bodies;
for (const s of [a, b]) soul(s, 'status');
await waitFor(() => { quiet = true; const n = soul(a, 'together', 'kinds').activities?.length; quiet = false; return n; }, 30_000);
console.log('words:', JSON.stringify(soul(a, 'together', 'kinds').activities?.map((x) => x.word)));

const table = [], say = (r) => (r.ok ? 'ok' : r.code ?? 'refused');
/** The first of these that is taken; every one tried is in the log. */
const first = async (s, ...ways) => { let r; for (const w of ways) { r = soul(s, ...w); if (r.ok) break; } return r; };
const row = (kind, cells) => { table.push([kind, cells]); console.log(`ROW ${ARM} ${kind} ${Object.entries(cells).map(([k, v]) => `${k}: ${v}`).join(' | ')}`); };
const lines = async (s) => (await request(s.rt.socket, { op: 'next', listener: `w-${s.name}`, start: true, take: true, now: true, seconds: 0 }, 15_000).catch(() => ({}))).lines ?? [];

for (const k of ['cheer_together', 'dance_together', 'group_chorus', 'group_jumping_jacks', 'group_jumps', 'group_push_ups', 'group_sit_ups', 'group_yoga', 'oral_story_circle', 'performer_acknowledgement', 'stargaze_together', 'stretch_together', 'wave_together'].filter((k) => !process.env.ONLY)) {
  const w = k.replaceAll('_', '-'); console.log(`\n=== ${k}`);
  soul(a, 'walk', '5,5', '--wait'); soul(b, 'walk', '6.4,5', '--wait');
  await lines(a); await lines(b);
  const offered = soul(a, 'together', 'offer', w, b.body);
  const accepted = offered.ok ? await waitFor(() => { const r = soul(b, 'together', 'accept', w); return r.ok ? r : null; }, 15_000) ?? { ok: false, code: 'not-accepted' } : { ok: false, code: '-' };
  await sleep(8000);
  const said = [await lines(a), await lines(b)]; console.log('   lines', JSON.stringify(said).slice(0, 1200));
  // Is each body doing its role's move, as the world holds it and as the other Soul's look tells it?
  const moves = Object.values(held.get(`eden:${k}`).roles).map((x) => x.move); quiet = true;
  const world_ = [a, b].map((s) => JSON.stringify(cli(GOD, god.home, ['describe', s.body]))), seen = [soul(b, 'inspect', a.body), soul(a, 'inspect', b.body)].map((x) => JSON.stringify(x)), looks = [a, b].map((s) => JSON.stringify(soul(s, 'look'))); quiet = false;
  console.log(`   moves ${moves.join(' ')}\n   world a ${world_[0].slice(0, 1800)}\n   world b ${world_[1].slice(0, 700)}\n   seen a ${seen[0].slice(0, 900)}\n   look a ${looks[0].slice(0, 1500)}`);
  const does = [0, 1].map((i) => { const m = moves[i] ?? moves[0], w = new RegExp(m.replaceAll('_', '[ _-]'), 'i'); return `${w.test(world_[i]) ? 'world' : '-'}+${w.test(seen[i]) || w.test(looks[1 - i]) ? 'seen' : '-'}`; });
  const la = await first(a, ['leave'], ['together', 'leave', w]); await sleep(1500); const lb = await first(b, ['leave'], ['together', 'leave', w]);
  await sleep(1500);
  const free = [soul(a, 'act', 'wave', '--wait'), soul(b, 'act', 'wave', '--wait')];
  row(k, { offer: say(offered), accept: say(accepted), moves: does.join('/'), leave: `${say(la)}/${say(lb)}`, 'own act after': free.map(say).join('/') });
}
const T = (k) => thing[`eden:${k}`];
const after = async () => { await sleep(1000); return [soul(a, 'walk', '5,5', '--wait'), soul(b, 'walk', '6.4,5', '--wait')].map(say).join('/'); };
const at = (k, f) => { if (process.env.ONLY && !process.env.ONLY.split(' ').includes(k)) return; console.log(`\n=== ${k}`); return T(k) ? f(T(k)) : row(k, { placed: 'no' }); };
await at('dance_floor', async (id) => {
  const j = await first(a, ['join', id, 'dj'], ['act', `play_the_deck:${id}`, '--wait']), d = await first(b, ['join', id], ['act', `join_the_dance:${id}`, '--wait']);
  await sleep(3000); const act = soul(b, 'act', 'dance', '--wait'); soul(a, 'inspect', id);
  const l = [soul(b, 'leave', id), soul(a, 'leave', id)]; row('dance_floor', { start: say(j), join: say(d), act: say(act), leave: l.map(say).join('/'), 'walks after': await after() }); });
for (const k of ['hall_lecture', 'screen_lecture']) await at(k, async (id) => {
  const j = await first(a, ['join', id, 'speaker'], ['act', `take_the_lectern:${id}`, '--wait']), d = await first(b, ['join', id, 'listener'], ['join', id], ['act', `attend:${id}`, '--wait']);
  await sleep(2000); const act = k === 'screen_lecture' ? soul(a, 'act', `show_slide:${id}`, 'slide=Hello', '--wait') : soul(a, 'say', 'Good evening, and welcome.'); soul(b, 'inspect', id);
  const l = [soul(b, 'leave', id), soul(a, 'leave', id)]; row(k, { start: say(j), join: say(d), act: say(act), leave: l.map(say).join('/'), 'walks after': await after() }); });
await at('petanque_piste', async (id) => {
  const full = (r) => console.log('   whole answer', JSON.stringify(r).slice(0, 2500));
  const j = soul(a, 'join', id, 'player'); full(j); const d = soul(b, 'join', id, 'player'); full(d);
  // How long until the world has them as its players, where their bodies are meanwhile, and what the client says.
  const stand = () => { quiet = true; const out = { piste: JSON.stringify(cli(GOD, god.home, ['describe', id])).slice(0, 900), a: JSON.stringify(cli(GOD, god.home, ['describe', a.body])).slice(0, 500) }; quiet = false; return out; };
  console.log('   at once', JSON.stringify(stand())); let jack;
  for (let n = 0; n < 12; n++) { await sleep(5000); quiet = n % 3 !== 0; jack = soul(a, 'act', `throw_jack:${id}`, '--wait'); quiet = false; console.log(`   ${(n + 1) * 5} s: jack ${say(jack)} ${jack.detail ?? ''}`.slice(0, 300)); if (jack.ok) break; }
  console.log('   then', JSON.stringify(stand())); console.log('   lines', JSON.stringify([await lines(a), await lines(b)]).slice(0, 1500));
  const act = [jack, soul(b, 'act', `throw_boule:${id}`, '--wait'), soul(a, 'act', `gather:${id}`, '--wait')];
  const l = [await first(b, ['leave', id], ['act', `leave:${id}`, '--wait']), await first(a, ['leave', id], ['act', `leave:${id}`, '--wait'])]; row('petanque_piste', { start: say(j), join: say(d), act: act.map(say).join('/'), leave: l.map(say).join('/'), 'walks after': await after() }); });
await at('shared_meal', async (id) => {
  const j = await first(a, ['join', id, 'cook'], ['act', `join_cook:${id}`, '--wait']), d = await first(b, ['join', id, 'diner'], ['act', `join_diner:${id}`, '--wait']);
  const act = [soul(a, 'act', `serve:${id}`, '--wait'), soul(b, 'act', `pass:${id}`, '--wait')];
  const l = [soul(b, 'leave', id), soul(a, 'leave', id)]; row('shared_meal', { start: say(j), join: say(d), act: act.map(say).join('/'), leave: l.map(say).join('/'), 'walks after': await after() }); });
await at('sailboat', async (id) => {
  // The boat sails a lap of its own by the world's clock: `boarding-frame-away` says when it is back. Each asks again until then.
  const until = async (s, words, ms) => { let r, n = 0; for (const end = Date.now() + ms; Date.now() < end; await sleep(1500)) { quiet = n++ > 0 && r?.code === 'boarding-frame-away'; r = soul(s, ...words); quiet = false; if (r.ok || r.code !== 'boarding-frame-away') break; } console.log(`   ${s.name} ${words[1]} after ${n} asks: ${JSON.stringify(r).slice(0, 500)}`); return r; };
  const held_ = () => { quiet = true; const p = soul(a, 'inspect', id).parts ?? []; quiet = false; return p.filter((x) => x.state && x.state !== 'free').length; };
  for (const s of [a, b]) soul(s, 'walk', s === a ? '23,-12' : '23,-13', '--wait');
  const [j, d] = await Promise.all([until(a, ['act', `board:${id}`, '--wait'], 420_000), until(b, ['act', `sail:${id}`, '--wait'], 420_000)]);
  const both = await waitFor(() => held_() >= 2, 60_000); await sleep(20_000); const later = held_(); soul(a, 'inspect', id);
  const l = [await until(b, ['act', 'rise', '--wait'], 420_000), await until(a, ['act', 'rise', '--wait'], 420_000)];
  await sleep(3000); const left = held_();
  row('sailboat', { board: say(j), sail: say(d), 'both seated': both ? 'yes' : 'no', 'places held 20 s later': later, rise: l.map(say).join('/'), 'places held after': left, 'walks after': await after() }); });

await sleep(12_000);
console.log('health', existsSync(join(world, 'health.json')) ? readFileSync(join(world, 'health.json'), 'utf8').replace(/\s+/g, ' ').slice(0, 2500) : 'no health.json');
console.log('worldd said', procs[0].tail());
const alive = procs.map((p) => p.exitCode === null);
console.log(`WORLD ${ARM}: programs alive at the end ${alive.join('/')}, how they stopped ${JSON.stringify(await stop())}`);
console.log(`\nTABLE ${ARM}`); for (const [k, c] of table) console.log(`| ${k} | ${Object.entries(c).map(([n, v]) => `${n}: ${v}`).join(' | ')} |`);
process.exit(alive.every(Boolean) ? 0 : 1);
