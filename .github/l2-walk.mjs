// A locked house door (#11442), in a served copy of pond-village: node lockwalk.mjs <repo>, with V2_BIN and V2_REPLICA_PKG.
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { chmodSync, copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
const R = process.argv[2], TOP = process.env.TOP ?? '/dev/shm/l2-lock', D = join(TOP, 'world'), PORT = process.env.PORT ?? '7810';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let wrong = 0; const check = (what, ok, more = '') => { console.log(`${ok ? 'OK   ' : 'WRONG'} ${what} ${more}`); if (!ok) wrong++; };
async function up(...args) {
  const w = { out: '' }, p = w.p = spawn('bash', [join(R, 'v2/tools/dev/run.sh'), ...args, '--dir', D, ...(process.env.CLIENT ? ['--client', process.env.CLIENT] : [])], { env: { ...process.env, PORT }, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { w.out += d; process.stdout.write(d); });
  for (const t = Date.now(); !/^end /m.test(w.out); await sleep(200)) if (p.exitCode !== null || Date.now() - t > 6 * 60_000) { try { process.kill(-p.pid, 'SIGTERM'); } catch {} throw Error('it did not start'); }
  return w;
}
async function down(w) { w.p.kill('SIGTERM'); for (const t = Date.now(); w.p.exitCode === null && w.p.signalCode === null; await sleep(200)) if (Date.now() - t > 60_000) throw Error('it does not end'); }
const last = (out) => { for (const l of out.trim().split('\n').reverse()) try { return JSON.parse(l); } catch { /* not it */ } return {}; };
const say = (who, ...words) => last(spawnSync(join(D, who), words, { encoding: 'utf8', timeout: 120_000 }).stdout ?? '');
const show = (v, n = 300) => (JSON.stringify(v) ?? '').slice(0, n);
const idOf = (v) => v.id ?? v.placed?.[0]?.id ?? /"([0-9a-f]{32}-\d+)"/.exec(JSON.stringify(v))?.[1];
const going = (who, x, z) => new Promise((done) => { const q = spawn(join(D, who), ['act', `walk:${x},${z}`, '--wait'], { stdio: ['ignore', 'pipe', 'ignore'] }); let o = ''; q.stdout.on('data', (d) => { o += d; }); q.on('close', () => { const v = last(o); console.log(`walk ${who} to ${x},${z}: ${v.phase ?? v.code} ${v.reason ?? ''} ${(v.detail ?? '').slice(0, 200)}`); done(v); }); });
const describe = (id) => new Promise((done) => { const q = spawn(join(D, 'god'), ['describe', id], { stdio: ['ignore', 'pipe', 'ignore'] }); let o = ''; q.stdout.on('data', (d) => { o += d; }); q.on('close', () => done(JSON.stringify(last(o)))); });
const where = (t) => { const p = /"at":\[([-\d.]+),([-\d.]+),([-\d.]+)\]/.exec(t)?.slice(1).map(Number); return p && Math.abs(p[0]) < 12 && Math.abs(p[2]) < 12 ? [p[0] + 34, p[1], p[2] + 15] : p; }; // in the house its own frame
const open = (t) => /"open":(true|1)\b/.test(t);
/** What the record says of the door while `what` goes on, each look with where the bodies are then. */
async function watch(door, bodies, what) { const seen = []; let on = true; const w = (async () => { while (on) { const [d, ...b] = await Promise.all([door, ...bodies].map(describe)); seen.push({ t: Date.now(), open: open(d), at: b.map(where) }); } })(); await what(); on = false; await w; return seen; }
const turns = (seen) => seen.filter((s, i) => i && s.open !== seen[i - 1].open);
async function second() {
  const world = /https?:\/\/[^'"\s]+\/w\/[^/'"\s]+\//.exec(readFileSync(join(D, 'soul'), 'utf8'))[0], base = new URL(world).origin;
  const home = join(D, 'home2'); mkdirSync(join(home, 'tmp'), { recursive: true }); copyFileSync(join(D, 'home/soul.mjs'), join(home, 'soul.mjs'));
  const env = Object.entries({ PATH: process.env.PATH, HOME: home, TMPDIR: join(home, 'tmp'), SOULS_HOME: join(home, '.souls'), SOULS_REPLICA_PKG: process.env.V2_REPLICA_PKG, BRAIN_MODE: 'fake' }).map(([k, v]) => `${k}='${v}'`).join(' ');
  writeFileSync(join(D, 'other'), `#!/bin/sh\ncd '${home}'\nc='${home}/.souls/bin/eden.mjs'; [ -f "$c" ] || c='${home}/soul.mjs'\nexec env -i ${env} '${process.execPath}' "$c" "$@"\n`); chmodSync(join(D, 'other'), 0o700);
  const asked = say('other', 'pair', world, '--name', 'Bo'); if (!asked.code) throw Error(`no code: ${show(asked)}`);
  const yes = await fetch(new URL('/v1/pair/approve', base), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: readFileSync(join(D, 'creator-name'), 'utf8').trim() }) });
  if (!yes.ok) throw Error(`the approval answered ${yes.status}`); say('other', 'start');
}
const joined = async (who) => { for (const t = Date.now(); !say(who, 'status').connected && Date.now() - t < 60_000; await sleep(500)); say(who, 'act', 'life:join', '--wait'); const st = say(who, 'status'); return st.body ?? st.body_id; };
const PLACES = {
  gate: { far: [-30, -31], far2: [-30, -29.9], out: [-26.4, -32], in: [-30, -40], in2: [-31.2, -40.4], stop: [-30, -35.05], leaf: -36, reach: 1.4 },
  door: { far: [35.2, 22.5], far2: [35.2, 23.6], out: [38.4, 21.5], in: [35.2, 16], in2: [34.2, 14.6], stop: [35.2, 18.5], leaf: 17.89, reach: 1.3 },
};
rmSync(TOP, { recursive: true, force: true }); mkdirSync(TOP, { recursive: true });
try {
  let w = await up('--copy', 'pond-village'); await second(); const a = await joined('soul'), b = await joined('other'); console.log('bodies', a, b);
  const P = PLACES.door, v = say('god', 'select', '--kind', 'eden:door', '--near', '35.175,17.89', '--radius', '2'), door = v.ids?.[0]?.id ?? v.ids?.[0] ?? idOf(v); console.log('ids', door);
  const lock = async (value) => { console.log(`INFO locked ${value}:`, show(say('god', 'batch', JSON.stringify([{ op: 'set', node: door, field: 'locked', value }])))); await sleep(1500); };
  const at = async (who) => where(await describe(who)), out = (p) => p && p[2] > P.leaf + 0.3, inside = (p) => p && p[2] < P.leaf - 0.3 && Math.abs(p[0] - 35) < 5;
  const no = (r) => /walk\.door-locked/.test(JSON.stringify(r)) && JSON.stringify(r).includes(door) && /Knock/.test(JSON.stringify(r));
  const act = (who, what) => { const r = say(who, 'act', what, '--wait'); console.log(`INFO ${who} ${what}: ${r.phase ?? r.code} ${r.reason ?? ''} ${(r.detail ?? '').slice(0, 200)}`); return r.phase === 'done'; };
  const locked = async () => /"locked":(true|1)\b/.test(await describe(door));
  await going('other', ...P.in2); await going('soul', ...P.far); if (open(await describe(door))) act('soul', `close:${door}`); await going('soul', ...P.far); await sleep(2500);
  check('shut, one outside and one inside', !open(await describe(door)) && out(await at(a)) && inside(await at(b)), show([await at(a), await at(b)]));
  // The first is the owner: its Soul is one of the ids its status names.
  const st = say('soul', 'status'); console.log('INFO status:', show(st, 700));
  const souls = [...new Set(JSON.stringify([st, JSON.parse(await describe(a))]).match(/[0-9a-f]{32}-\d+/g) ?? [])].filter((x) => x !== a && x !== b && x !== door).slice(0, 8);
  let owner = null; for (const x of [...souls, a]) { const l = say('god', 'batch', JSON.stringify([{ op: 'link', name: 1, type: 'souls:owns', ends: [door, x], owner: 0 }])); if (l.ok) { owner = x; if (act('soul', `lock:${door}`)) break; const id = idOf(l); say('god', 'batch', JSON.stringify([{ op: 'unlink', link: l.names?.[1] ?? id }])); owner = null; } else console.log('INFO no owner:', x, show(l, 300)); }
  check('its owner locks it', !!owner && await locked(), String(owner)); if (!await locked()) await lock(true);
  let r, s = await watch(door, [b], async () => { r = await going('other', ...P.far2); await sleep(3000); }); let t = turns(s);
  check('one who is inside gets out: it opens and shuts for them and stays locked', out(await at(b)) && t.length === 2 && t[0].open && await locked(), show(t, 400) + show(await at(b)));
  s = await watch(door, [b], async () => { r = await going('other', ...P.in); }); check('and not in again: told which door and what to do', no(r) && out(await at(b)) && s.every((x) => !x.open), show(r, 200));
  check('a visitor knocks from outside', act('other', `knock:${door}`) && await locked() && out(await at(b)), show(await at(b)));
  await going('other', 35.2, 6); console.log('INFO behind the house:', show(await at(b))); check('and from behind the house', act('other', `knock:${door}`) && await locked(), show(await at(b)));
  await going('other', ...P.far2); await sleep(2500);
  s = await watch(door, [a], async () => { await going('soul', ...P.in); await sleep(3000); }); t = turns(s); check('its owner goes in through it', inside(await at(a)) && t.length === 2 && await locked(), show(t, 300));
  s = await watch(door, [a], async () => { await going('soul', ...P.far); await sleep(3000); }); t = turns(s); check('and out', out(await at(a)) && t.length === 2 && await locked(), show(t, 300));
  check('its owner unlocks it', act('soul', `unlock:${door}`) && !await locked()); await going('other', ...P.in2); await sleep(2500); check('in once it is unlocked', inside(await at(b)), show(await at(b)));
  const floor = JSON.parse(await describe(b)); const on = (typeof floor === 'string' ? JSON.parse(floor) : floor).in?.[0]?.id; let mat = null;
  for (const p of ['-0.6,-1.2', '0.8,-1.2', '-1,0.4', '0.9,0.6', '0,-1.6', '-1.4,-0.6', '0.2,0.2']) { const m = say('god', 'place', 'eden:sleeping_mat', '--in', on, '--at', p); console.log('INFO mat', p, show(m, 200)); if (m.ok) { mat = idOf(m); break; } }
  check('one lies down to sleep inside', !!mat && act('other', `sleep:${mat}`)); await sleep(2000); if (!act('soul', `lock:${door}`)) await lock(true);
  await down(w); w = await up(); await joined('soul'); await joined('other'); await sleep(2000);
  r = await going('soul', ...P.in); console.log('INFO the owner after a restart:', show(await at(a))); await going('soul', ...P.far); await sleep(2500); check('locked over a restart', await locked());
  console.log('INFO the sleeper:', show(await describe(b), 500)); r = await going('other', ...P.far2); check('one who slept inside gets out', out(await at(b)), show(r, 300) + show(await at(b)));
  await lock(false); const go = going('other', ...P.in); await sleep(600); await lock(true); r = await go; check('locked before one who is on the way: told, and out', no(r) && out(await at(b)), show(r, 300));
  const log = readFileSync(join(D, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /in passing|panick/.test(l)); check('nothing of it was refused', !log.length, log.slice(0, 5).join(' | '));
  await down(w);
} catch (e) { check('the walk', false, String(e?.stack ?? e).slice(0, 600)); }
rmSync(TOP, { recursive: true, force: true });
console.log(wrong ? `${wrong} WRONG` : 'all of it right'); process.exit(wrong ? 1 : 0);
