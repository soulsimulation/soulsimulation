// A name said with its id is that thing or none, in a served copy of pond-village: node lockwalk.mjs <repo>, with V2_BIN and V2_REPLICA_PKG.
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
  await going('soul', 24, 26); await going('other', 25.2, 26);
  const at = async () => where(await describe(a)), dist = (p, q) => Math.hypot(p[0] - q[0], p[2] - q[2]);
  const all = say('soul', 'find', 'bench').found ?? [], one = all[0], gone = one.id.replace(/-\d+$/, '-99999999'), other = all.find((r) => r.name !== one.name);
  console.log('INFO benches', show(all.map((r) => [r.name, r.id, r.metres]), 700));
  // 1. an id that is not here: nothing is done, by an act or by any other command
  const from = await at();
  for (const words of [`walk to ${one.name} (${gone})`, `walk:${one.name} (${gone}, 4 m NE)`, `sit:${one.name} (${gone})`, ...(other ? [`walk to ${one.name} (${other.id})`] : [])]) {
    const v = say('soul', 'act', words); console.log(`INFO ${words} => ${show(v, 600)}`);
    check('refused, with the thing of that name and its id', v.ok === false && JSON.stringify(v).includes(one.id), words);
  }
  for (const words of [['follow', `Bo (${gone})`], ['inspect', `${one.name} (${gone})`], ['together', 'offer', 'hug', `Bo (${gone})`], ['say', '--to', `Bo (${gone})`, 'hello'], ['give', `${one.name} (${gone})`, '--to', 'Bo']]) {
    const v = say('soul', ...words); console.log(`INFO ${words.join(' ')} => ${show(v, 500)}`); check('refused', v.ok === false && JSON.stringify(v).includes(gone), words[0]);
  }
  await sleep(5000); const still = await at(); check('it has not moved', dist(from, still) < 0.2, show([from, still]));
  // 2. the id that is here, as a list prints it
  const v = say('soul', 'act', `walk to ${one.name} (${one.id}, 4 m NE)`, '--wait'); console.log('INFO walk', show(v, 500)); check('it walks to that very bench', v.ok !== false && JSON.stringify(v).includes(one.id), show(v.phase ?? v.code));
  const i1 = say('soul', 'inspect', `${one.name} (${one.id}, 4 m NE)`); check('inspect reads that bench', i1.id === one.id, show(i1, 200));
  const me = say('soul', 'status').name ?? say('soul', 'inspect', a).name, i2 = say('soul', 'inspect', me); check('inspect with its own name reads its own body', i2.id === a, show([me, i2.id, i2.code, i2.detail]));
  // 3. a creator's command
  const g1 = say('god', 'describe', `${one.name} (${one.id}, 4 m NE)`); check('god describe takes the printed form', g1.id === one.id, show(g1, 200));
  const g2 = say('god', 'remove', `${one.name} (${gone})`); console.log('INFO god remove', show(g2, 500)); check('god remove with an id not here is refused', g2.ok === false && g2.code === 'nothing-by-that-name', show(g2.code));
  // 4. an invitation, answered by its own word only
  await going('soul', 24, 26); const o = say('other', 'together', 'offer', 'hug', a); console.log('INFO offer', show(o, 400)); await sleep(3000);
  const t1 = say('soul', 'together', 'accept', 'together'); check('the word every offer goes by answers none', t1.code === 'together-no-offer', show(t1));
  const t2 = say('soul', 'together', 'accept', 'hug'); check('its own word does', t2.ok !== false && !t2.code, show(t2));
  await sleep(8000); const o2 = say('other', 'together', 'offer', 'partner-dance', a); check('the help\'s dance word is known', o2.code !== 'together-unknown', show(o2, 400));
  // 5. words and a thing to a Soul said with its id
  const t3 = say('soul', 'say', '--to', `Bo (${b}, 1 m E)`, 'hello'); check('say --to takes the printed form', t3.ok !== false && !t3.code, show(t3, 400));
  const cup = idOf(say('god', 'place', 'eden:cup', '--at', '24.4,26.4')); console.log('INFO cup', cup, show(say('soul', 'act', `take:${cup}`, '--wait'), 400)); await sleep(2000);
  const t4 = say('soul', 'give', `cup (${cup}, 1 m E)`, '--to', `Bo (${b}, 1 m E)`); check('give takes both in the printed form', t4.ok !== false && !t4.code, show(t4, 500)); await sleep(3000);
  const t5 = say('other', 'together', 'decline', 'together'); check('a given thing is not answered by the general word', t5.code === 'together-no-offer', show(t5));
  // 6. an owner's message that says an id: that very thing is the one meant
  const far = all[all.length - 1], soulId = say('soul', 'status').soul, dir = new URL(/https?:\/\/[^'"\s]+\/w\//.exec(readFileSync(join(D, 'soul'), 'utf8'))[0]); dir.port = Number(dir.port) + 1; dir.pathname = '/v1/mailbox/put';
  const mail = async (text) => { const r = await fetch(dir, { method: 'POST', body: JSON.stringify({ soul: `soul-${soulId}`, text }) }); return r.json(); };
  const put = await mail(`please go and sit on ${far.name} (${far.id})`); console.log('INFO put', show(put), 'soul', soulId, 'named', far.name, far.id); await sleep(4000);
  const got = say('soul', 'pending'), said = JSON.stringify(got), msg = (got.open ?? []).find?.((x) => x.id === put.id); console.log('INFO pending', said.slice(0, 1500));
  const ids = (msg?.meant ?? []).map((x) => x.id); check('the owner\'s message means that very thing, and only it', ids.length === 1 && ids[0] === far.id, show(msg ?? said, 900));
  const log = readFileSync(join(D, 'logs/worldd.log'), 'utf8').split('\n').filter((x) => /panick/.test(x)); check('no panic', !log.length, log.slice(0, 3).join(' | '));
  await down(w);
} catch (e) { check('the walk', false, String(e?.stack ?? e).slice(0, 600)); }
rmSync(TOP, { recursive: true, force: true });
console.log(wrong ? `${wrong} WRONG` : 'all of it right'); process.exit(wrong ? 1 : 0);
