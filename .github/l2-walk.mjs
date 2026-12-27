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
  const at = async (who) => where(await describe(who)), out = (p) => p && p[2] > P.leaf + 0.3, inside = (p) => p && p[2] < P.leaf - 0.3 && Math.abs(p[0] - 35) < 5;
  const no = (r) => /walk\.door-locked/.test(JSON.stringify(r)) && JSON.stringify(r).includes(door);
  const act = (who, what) => { const r = say(who, 'act', what, '--wait'); console.log(`INFO ${who} ${what}: ${r.phase ?? r.code} ${r.reason ?? ''} ${(r.detail ?? r.ask ?? '').slice(0, 300)}`); return r.phase === 'done'; };
  const locked = async () => /"locked":(true|1)\b/.test(await describe(door));
  const up1 = async (id) => JSON.parse(await describe(id)).in ?? []; const chain = await up1(door); console.log('INFO the door is in', show(chain, 500)); await going('other', ...P.in2); const cottage = (await up1(b)).find((n) => /cottage|house|building/.test(n.kind ?? ''))?.id; if (cottage) { console.log('INFO the cottage itself given:', cottage, show(say('god', 'own', cottage, b), 500)); say('god', 'own', cottage, 'none'); } const house = chain.find((n) => /building|house|cottage/.test(n.kind ?? ''))?.id ?? door;
  await going('soul', ...P.far); await going('other', ...P.far2);
  // By hand, by whoever stands near it: the village's doors stand open at first.
  const shutIt = async () => { for (let k = 0; k < 3 && open(await describe(door)); k++) { if (!act('other', `close:${door}`)) act('soul', `close:${door}`); await sleep(1500); } console.log(`INFO the door is ${open(await describe(door)) ? 'OPEN' : 'shut'}`); };
  await shutIt();
  check('nobody turns its lock yet', !act('other', `lock:${door}`) && !await locked());
  let g = say('god', 'own', house, b); console.log('INFO own:', show(g, 700)); check('own says who can lock what now', g.ok === true && g.can?.some((c) => c.id === door) && /lock and unlock/.test(g.say ?? ''), g.say);
  await shutIt(); await sleep(1500); check('they lock it', act('other', `lock:${door}`) && await locked());
  let r = await going('soul', ...P.in); check('another is kept out', no(r) && out(await at(a)), show(r)); check('and does not unlock it', !act('soul', `unlock:${door}`) && await locked());
  await going('soul', ...P.far); await going('other', ...P.in2); check('its owner goes in, and it stays locked', inside(await at(b)) && await locked(), show(await at(b))); await sleep(2500); check('shut behind them', !open(await describe(door)));
  g = say('god', 'own', house, a); console.log('INFO own:', show(g, 500)); await sleep(1500);
  r = await going('soul', ...P.in); check('given to the other: they go in by it, still locked', inside(await at(a)) && await locked(), show(await at(a)));
  await going('soul', ...P.far); r = await going('other', ...P.far2); check('the first gets out', out(await at(b)), show(await at(b))); await sleep(2500);
  r = await going('other', ...P.in); check('and not in again', no(r) && out(await at(b)), show(r)); check('nor unlocks it', !act('other', `unlock:${door}`));
  // An upper storey: one who is up there when the door is locked goes down and out.
  { const all = say('god', 'describe').nodes ?? [], here = new Set([house]); for (let k = 0; k < 6; k++) for (const n of all) if (here.has(n.parent)) here.add(n.id);
    const floors = all.filter((n) => here.has(n.id) && /floor/.test(n.kind)); console.log('INFO floors', show(floors, 900));
    const high = floors.filter((n) => (n.at?.[1] ?? 0) > 2).sort((x, y) => y.at[1] - x.at[1])[0];
    if (!high) console.log('INFO no upper storey here'); else {
      say('god', 'own', house, b); await sleep(1500); console.log('INFO up:', show(say('other', 'act', `walk:${high.id}`, '--wait'), 400)); const n = await up1(b); check('one is upstairs', n.some((x) => x.id === high.id), show(n, 300));
      say('god', 'own', house, a); await sleep(1500); r = await going('other', ...P.far2); check('locked, from upstairs to the street, arrives', out(await at(b)) && await locked(), show(r) + show(await at(b))); } }
  await down(w); w = await up(); await joined('soul'); await joined('other'); await sleep(2000);
  r = await going('other', ...P.in); check('over a restart: kept out', no(r), show(r)); await going('soul', ...P.far); check('and the owner unlocks it', act('soul', `unlock:${door}`) && !await locked());
  await sleep(500); g = say('god', 'own', house, 'none'); check('taken back', g.ok === true && !g.say, show(g)); await shutIt(); await sleep(1500); check('nobody has its key', !act('soul', `lock:${door}`));
  const log = readFileSync(join(D, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /in passing|panick/.test(l)); check('nothing of it was refused', !log.length, log.slice(0, 5).join(' | '));
  await down(w);
} catch (e) { check('the walk', false, String(e?.stack ?? e).slice(0, 600)); }
rmSync(TOP, { recursive: true, force: true });
console.log(wrong ? `${wrong} WRONG` : 'all of it right'); process.exit(wrong ? 1 : 0);
