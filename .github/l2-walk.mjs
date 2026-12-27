// Doors and gates open in passing (#11383), in a served copy of pond-village: node passwalk.mjs <repo>, with V2_BIN and V2_REPLICA_PKG.
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { chmodSync, copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
const R = process.argv[2], TOP = process.env.TOP ?? '/dev/shm/l2-pass', D = join(TOP, 'world'), PORT = process.env.PORT ?? '7810';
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
const where = (t) => /"at":\[([-\d.]+),([-\d.]+),([-\d.]+)\]/.exec(t)?.slice(1).map(Number);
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
  door: { far: [35.2, 22.5], far2: [35.2, 23.6], out: [38.4, 21.5], in: [35.2, 15.2], in2: [34.2, 14.6], stop: [35.2, 18.5], leaf: 17.89, reach: 1.3 },
};
rmSync(TOP, { recursive: true, force: true }); mkdirSync(TOP, { recursive: true });
try {
  let w = await up('--copy', 'pond-village'); await second(); const a = await joined('soul'), b = await joined('other'); console.log('bodies', a, b);
  const hedge = idOf(say('god', 'place', 'eden:hedge', '--path', '[[-34,-44],[-26,-44],[-26,-36],[-34,-36],[-34,-44]]', '--width', '1')), gateSaid = say('god', 'place', 'eden:garden_gate', '--in', hedge.replace(/-\d+$/, '-1'), '--at', '-30,-36');
  const v = say('god', 'select', '--kind', 'eden:door', '--near', '35.175,17.89', '--radius', '2'), ids = { gate: idOf(gateSaid), door: v.ids?.[0]?.id ?? v.ids?.[0] ?? idOf(v) }; console.log('ids', show(ids));
  for (const [name, P] of Object.entries(PLACES)) {
    const door = ids[name], near = (s) => s.at.some((p) => p && Math.abs(p[2] - P.leaf) < 0.45 && Math.abs(p[0] - P.stop[0]) < 0.8);
    const shutThrough = (seen) => seen.filter((s) => near(s) && !s.open).length;
    await going('other', ...P.out); await going('soul', ...P.far); if (open(await describe(door))) say('soul', 'act', `close:${door}`, '--wait'); await going('soul', ...P.far); await sleep(2500);
    check(`${name}: shut at first`, !open(await describe(door)));
    let s = await watch(door, [a], async () => { await going('soul', ...P.in); await sleep(3000); }), t = turns(s);
    check(`${name}: one: open before it is there, shut behind it`, t.length === 2 && t[0].open && !t[1].open && !shutThrough(s) && t[0].at[0] && Math.abs(t[0].at[0][2] - P.leaf) > P.reach, show(t, 400));
    await going('soul', ...P.far); await sleep(2500);
    s = await watch(door, [a], async () => { const one = going('soul', ...P.in); for (const until = Date.now() + 8000; !open(await describe(door)) && Date.now() < until;); await going('soul', ...P.far); await one; await sleep(3000); }); t = turns(s);
    check(`${name}: one that turns back: it shuts again`, t.length === 2 && t[0].open && Math.abs(s.at(-1).at[0][2] - P.far[1]) < 1, show(t, 300) + show(s.at(-1)));
    await going('soul', ...P.far); await going('other', ...P.far2); await sleep(2500);
    s = await watch(door, [a, b], async () => { const one = going('soul', ...P.in); await sleep(150); await Promise.all([one, going('other', ...P.in2)]); await sleep(3000); }); t = turns(s);
    check(`${name}: two: opens once and shuts once behind both`, t.length === 2 && t[0].open && !shutThrough(s) && s.at(-1).at.every((p) => Math.abs(p[2] - P.in[1]) < 1.5), show(t, 500));
    await going('other', ...P.out); await sleep(2500);
    s = await watch(door, [a], async () => { await going('soul', ...P.stop); await sleep(6000); }); t = turns(s);
    check(`${name}: one that stops in it: it stays open`, t.length === 1 && t[0].open && s.at(-1).open && !shutThrough(s), show(t, 300) + show(s.at(-1)));
    if (name === 'gate') { await down(w); w = await up(); await joined('soul'); await joined('other'); await sleep(2000); check('gate: after a start it is open while that one stands there', open(await describe(door)), show(where(await describe(a)))); }
    s = await watch(door, [a], async () => { await going('soul', ...P.far); await sleep(3000); }); check(`${name}: and shuts once it has gone`, !s.at(-1).open, show(s.at(-1)));
    await going('soul', P.stop[0], P.stop[1] + (P.far[1] > P.stop[1] ? 0.4 : -0.4)); console.log('INFO open:', show(say('soul', 'act', `open:${door}`, '--wait'), 500)); await going('soul', ...P.in); await going('soul', ...P.far); await sleep(2500);
    check(`${name}: one that somebody opened stays open`, open(await describe(door)));
    if (name === 'door') {
      console.log('INFO close:', show(say('soul', 'act', `close:${door}`, '--wait'), 300)); const l = say('god', 'batch', JSON.stringify([{ op: 'set', node: door, field: 'locked', value: true }])); console.log('INFO lock:', show(l)); await going('soul', ...P.far); await sleep(2000);
      s = await watch(door, [a], async () => { await going('soul', ...P.in); await sleep(2000); }); check('door: a locked one stays shut, and the walk goes as before', s.every((x) => !x.open) && Math.abs(s.at(-1).at[0][2] - P.in[1]) < 1, show(s.at(-1)));
    }
  }
  const log = readFileSync(join(D, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /in passing|panick/.test(l)); check('nothing of it was refused', !log.length, log.slice(0, 5).join(' | '));
  await down(w);
} catch (e) { check('the walk', false, String(e?.stack ?? e).slice(0, 600)); }
rmSync(TOP, { recursive: true, force: true });
console.log(wrong ? `${wrong} WRONG` : 'all of it right'); process.exit(wrong ? 1 : 0);
