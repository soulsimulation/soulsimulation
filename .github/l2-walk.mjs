// A Soul moved and taken out by the creator (#11585), in a served copy of pond-village: node lockwalk.mjs <repo>, with V2_BIN and V2_REPLICA_PKG.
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
  writeFileSync(join(D, 'other'), `#!/bin/sh\ncd '${home}'\nc='${join(home, '.souls', 'bin', 'eden.mjs')}'; [ -f "$c" ] || c='${join(home, 'soul.mjs')}'\nexec env -i ${env} '${process.execPath}' "$c" "$@"\n`); chmodSync(join(D, 'other'), 0o700);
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
  const had = {}; // `events` keeps what it said: only what is newer than the last read counts
  const lines = (who) => { const l = (say(who, 'events').events ?? []).filter((e) => e.kind === 'creator' && e.n > (had[who] ?? 0)); had[who] = Math.max(had[who] ?? 0, ...l.map((e) => e.n)); return l; };
  const reads = (who) => { const q = spawnSync(join(D, who), ['next', '--now'], { encoding: 'utf8', timeout: 120_000 }); console.log(`INFO next --now of ${who}: exit ${q.status}, ${q.stdout.length} characters${q.stderr ? `, says ${q.stderr.slice(0, 300)}` : ''}`); return q.stdout; }; // all its agent gets, every line
  const text = (l) => JSON.stringify(l);
  await going('soul', 35.2, 22.5); await going('other', 38.2, 22.5); lines('soul'); lines('other');
  // Moved by an ordinary edit.
  let g = say('god', 'move', a, '--at', '20,26'); console.log('INFO move:', show(g, 500)); check('the creator moves it', g.ok === true, show(g, 200)); await sleep(5000);
  let mine = lines('soul'), theirs = lines('other'); console.log('INFO moved, told:', text(mine).slice(0, 700), 'the other:', text(theirs).slice(0, 400));
  check('its Soul is told once', mine.filter((e) => e.own === 'moved').length === 1, text(mine)); check('the other hears nothing of its own', !theirs.some((e) => e.own));
  const st = where(await describe(a)); console.log('INFO it stands at', show(st));
  let r = reads('soul'); for (const l of r.trim().split('\n')) console.log('INFO its agent reads:', l.slice(0, 700)); check('its agent reads the sentence', /The creator moved you/.test(r));
  // Undone, before it walks: it stands where it stood.
  g = say('god', 'undo'); console.log('INFO undo:', show(g, 500)); await sleep(5000); mine = lines('soul'); theirs = lines('other');
  const at = where(await describe(a)); console.log('INFO undone, it stands at', show(at), 'told:', text(mine).slice(0, 500));
  check('the undo puts it back', g.ok === true && !g.stays?.length && at && Math.hypot(at[0] - 35.2, at[2] - 22.5) < 0.6, show(at)); check('put back: told once, anew', mine.filter((e) => e.own === 'moved').length === 1, text(mine)); check('the other hears nothing of its own', !theirs.some((e) => e.own));
  // Its own walk: nothing.
  const went = await going('soul', 32, 24); await sleep(5000); mine = lines('soul'); check('its own walk is no news', went.phase === 'done' && !mine.some((e) => e.own), text(mine));
  // Taken out.
  g = say('god', 'remove', a); console.log('INFO remove:', show(g, 500)); check('the creator takes it out', g.ok === true, show(g, 200)); await sleep(5000);
  mine = lines('soul'); theirs = lines('other'); console.log('INFO taken out, told:', text(mine).slice(0, 500), 'the other:', text(theirs).slice(0, 400));
  check('its Soul is told once', mine.filter((e) => e.own).length === 1 && mine.some((e) => e.own === 'removed'), text(mine)); r = reads('soul'); for (const l of r.trim().split('\n')) console.log('INFO its agent reads:', l.slice(0, 700)); check('its agent reads the sentence', /The creator took you out of the world/.test(r)); check('the other hears nothing of its own', !theirs.some((e) => e.own));
  let l = say('soul', 'look'); console.log('INFO look:', show(l, 700)); check('a look says why', /The creator took you out of the world/.test(JSON.stringify(l)));
  await down(w); w = await up(); for (const t = Date.now(); !say('soul', 'status').connected && Date.now() - t < 60_000; await sleep(500)); await sleep(2000);
  l = say('soul', 'look'); check('and after a restart', /The creator took you out of the world/.test(JSON.stringify(l)), show(l));
  const back = await joined('soul'); await sleep(1500); l = say('soul', 'look'); check('it comes back in, and no look says it any more', Boolean(back) && !/took you out/.test(JSON.stringify(l)), show(l, 200));
  const log = readFileSync(join(D, 'logs/worldd.log'), 'utf8').split('\n').filter((x) => /panick/.test(x)); check('no panic', !log.length, log.slice(0, 3).join(' | '));
  await down(w);
} catch (e) { check('the walk', false, String(e?.stack ?? e).slice(0, 600)); }
rmSync(TOP, { recursive: true, force: true });
console.log(wrong ? `${wrong} WRONG` : 'all of it right'); process.exit(wrong ? 1 : 0);
