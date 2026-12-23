// Trial only (soulsimulation/soulsimulation#9515): what a Soul whose client is on is told of a burst of words when its
// gateway or its world restarts in it. A real `worldd serve`, a real `gatewayd` with its kept inbox, the client as it
// ships. Prints line numbers and times, no words. node client-on.mjs <gw|gk|w|both|none>, from the client's checkout.
import { spawn, spawnSync } from 'node:child_process';
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { networkInterfaces } from 'node:os';
import { join, resolve } from 'node:path';
const root = process.cwd(), what = process.argv[2];
const { TEST_HOME } = await import(join(root, 'test/home.mjs'));
const { request, DEFAULT_PKG } = await import(join(root, 'src/daemon/client.mjs'));
const { runtimeOf } = await import(join(root, 'src/home/home.mjs'));
const PKG = process.env.SOULS_REPLICA_PKG ?? DEFAULT_PKG, KINDS = resolve(root, 'kit/share/content/kinds');
const LOOP = Object.values(networkInterfaces()).flat().find(({ internal, family }) => internal && family === 'IPv4').address;
const { WORLDD, GATEWAYD, SPEAK } = process.env, LINES = 96, BEFORE = 20;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const d = mkdtempSync('/tmp/on-'), folder = join(d, 'w'), sock = join(d, 's');
const procs = new Set(), tail = {};
const start = (name, path, args, env, ready) => {
  const p = spawn(path, args, { stdio: ['ignore', 'pipe', 'pipe'], env: { PATH: process.env.PATH, HOME: TEST_HOME, ...env } });
  procs.add(p); tail[name] = '';
  p.on('exit', () => procs.delete(p));
  return new Promise((ok, fail) => {
    const take = (b) => { tail[name] = (tail[name] + b).slice(-4000); if (!ready || ready.test(tail[name])) ok(p); };
    p.stdout.on('data', take); p.stderr.on('data', take);
    p.on('exit', (c) => fail(new Error(`${name} ended (${c}): ${tail[name]}`)));
    if (!ready) ok(p);
  });
};
const end = (p, signal) => new Promise((ok) => { if (p.exitCode !== null || p.signalCode) return ok(); p.on('exit', ok); p.kill(signal); });
const until = async (say, f, ms = 90_000) => { for (const t = Date.now() + ms; ;) { const v = await f(); if (v) return v; if (Date.now() > t) throw new Error(`timed out: ${say}\n${JSON.stringify(tail)}`); await sleep(50); } };
const port = await new Promise((ok) => { const s = createServer().listen(0, LOOP, () => { const { port } = s.address(); s.close(() => ok(port)); }); });
const world = () => start('world', WORLDD, ['serve', '--dir', folder, '--socket', sock, '--checkpoint-every', '8388608'], {}, /listening /);
const gate = () => start('gateway', GATEWAYD, ['--listen', `${LOOP}:${port}`, '--world', sock, '--tokens', join(folder, 'tokens'), '--build', `1220${'ab'.repeat(32)}`,
  '--entries', join(folder, 'entries'), '--inbox-dir', join(folder, 'inbox')], {}, /listening (\S+)\n/);
let code = 1, rt = null;
try {
  const speak = start('speakers', SPEAK, ['speak', '--exact', '--ignored', '--nocapture'], { SPEAK_ROOT: d, SPEAK_SOCKET: sock, SPEAK_LINES: String(LINES) });
  let spoken = null; speak.then((p) => p.on('exit', (c) => { spoken = c; })).catch(() => {});
  const ada = await until('the seed', () => existsSync(join(d, 'ada')) && readFileSync(join(d, 'ada'), 'utf8'));
  const token = readFileSync(join(folder, 'souls.tokens'), 'utf8').trim().split('\n').find((t) => t.startsWith(`${ada}.`));
  writeFileSync(join(folder, 'tokens.souls'), `words ${ada} ${Buffer.from('Ada').toString('hex')} -\n`);
  let w = await world();
  writeFileSync(join(d, 'walk'), '');
  await until('the walk', () => existsSync(join(d, 'walked')));
  let g = await gate();
  const id = `s_${ada.slice('soul-'.length)}`, home = join(d, 'ada-home', '.souls');
  mkdirSync(join(home, 'kinds'), { recursive: true });
  writeFileSync(join(home, 'config.json'), JSON.stringify({ worlds: { local: { url: `http://${LOOP}/`, gateway: `ws://${LOOP}:${port}/v2/ws` } } }));
  writeFileSync(join(home, 'credentials.json'), JSON.stringify({ souls: { [id]: { local: { token } } } }), { mode: 0o600 });
  chmodSync(join(home, 'credentials.json'), 0o600);
  for (const f of readdirSync(KINDS, { withFileTypes: true }).filter((e) => e.isDirectory())) for (const k of readdirSync(join(KINDS, f.name)).filter((e) => e.endsWith('.json'))) cpSync(join(KINDS, f.name, k), join(home, 'kinds', `${f.name}-${k}`));
  rt = runtimeOf(home, id);
  const first = spawnSync(process.execPath, [join(root, 'src/cli/souls.mjs'), 'status'], { env: { PATH: process.env.PATH, HOME: TEST_HOME, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake' }, encoding: 'utf8' });
  await until(`the client: ${first.stdout.slice(-600)} ${first.stderr.slice(-600)}`, async () => { const s = await request(rt.socket, { op: 'status' }).catch(() => null); return s?.connected && !s.syncing; });
  await sleep(6000); // the inbox has begun, and its first `heard` is written
  const t0 = Date.now(), live = new Map(), kept = new Map(), marks = [];
  let reading = true, coverage = null, losses = null;
  const no = (s) => { const m = /line (\d+)\./.exec(s); return m && Number(m[1]); };
  const read = async () => {
    const a = await request(rt.socket, { op: 'pending', list: true, within: 0 }).catch((e) => ({ err: String(e.message ?? e) }));
    const now = Date.now();
    for (const e of a.events ?? []) {
      if (e.kind === 'heard') { const n = no(JSON.stringify(e)); if (n !== null) { if (live.has(n)) marks.push([now, `line ${n} live TWICE`]); live.set(n, now); } }
      else if (/connect|sync/.test(e.kind)) marks.push([now, `client: ${e.kind}${e.gap_ms ? ` after ${e.gap_ms} ms` : ''}${e.why ? ` ${e.why}` : ''}`]);
    }
    for (const i of a.inbox?.items ?? []) { const n = no(i.words ?? ''); if (n !== null && !kept.has(n)) kept.set(n, now); }
    if (a.inbox) ({ coverage, losses } = a.inbox);
  };
  const reader = (async () => { while (reading) { await read(); await sleep(60); } })();
  const said = () => (existsSync(join(d, 'said')) ? readFileSync(join(d, 'said'), 'utf8').trim().split('\n').filter(Boolean).map((l) => { const [n, how, sent, answered] = l.split(' '); return { n: Number(n), how, sent: Number(sent), answered: Number(answered) }; }) : []);
  const mark = (s) => marks.push([Date.now(), s]);
  writeFileSync(join(d, 'go'), '');
  await until('the first lines', () => said().length >= BEFORE);
  if (what === 'gw' || what === 'gk') { mark('the gateway stops'); await end(g, what === 'gk' ? 'SIGKILL' : 'SIGTERM'); mark('the gateway is gone'); await sleep(1000); g = await gate(); mark('a gateway listens'); }
  if (what === 'w' || what === 'both') { mark('the world stops'); await end(w, 'SIGTERM'); w = await world(); mark('the world listens'); }
  if (what === 'both') { await sleep(1000); mark('the gateway stops'); await end(g, 'SIGTERM'); mark('the gateway is gone'); g = await gate(); mark('a gateway listens'); }
  await until('the last line', () => spoken !== null || existsSync(join(d, 'spoke')));
  mark('the last line is said');
  await sleep(12_000);
  reading = false; await reader;
  const all = said().sort((a, b) => a.n - b.n);
  const by = (l) => (live.has(l.n) ? (kept.has(l.n) ? 'both' : 'live only') : kept.has(l.n) ? 'inbox only' : 'NEITHER');
  console.log(`[${what}] ${all.length} lines said; the inbox says complete ${coverage?.complete}, losses ${JSON.stringify(losses)}`);
  for (const how of ['whisper', 'named', 'aloud']) {
    const of = all.filter((l) => l.how === how), count = {};
    for (const l of of) count[by(l)] = (count[by(l)] ?? 0) + 1;
    console.log(`[${what}]   ${how}: ${of.length} said: ${Object.entries(count).map(([k, v]) => `${v} ${k}`).join(', ')}`);
  }
  for (const [at, s] of marks.sort((a, b) => a[0] - b[0])) console.log(`  ${String(at - t0).padStart(6)} ms  ${s}`);
  for (const l of all.filter((l) => by(l) !== 'both' && !(l.how === 'aloud' && by(l) === 'live only'))) console.log(`  line ${l.n} ${l.how} ${by(l)}: sent ${l.sent - t0} ms, answered ${l.answered - t0} ms, reached the client ${(live.get(l.n) ?? kept.get(l.n) ?? t0 - 1) - t0} ms`);
  if (all.length !== LINES) throw new Error(`${all.length} of ${LINES} lines were said`);
  code = 0;
} catch (e) {
  console.log(`[${what}] FAILED: ${String(e.stack ?? e).slice(0, 3000)}`);
  if (rt) console.log(existsSync(rt.log) ? readFileSync(rt.log, 'utf8').slice(-2500) : 'no daemon log');
} finally {
  if (rt) await request(rt.socket, { op: 'stop' }).catch(() => {});
  for (const p of [...procs]) p.kill('SIGKILL');
}
process.exit(code);
