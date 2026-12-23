// Trial only (soulsimulation/soulsimulation#9515): how often an agent that waits on `next` is handed each line said to its
// Soul, and how many turns that costs, when a gateway or a world restarts in it or not. A real `worldd serve`, a real `gatewayd` with its kept inbox, the client as it
// ships. Prints line numbers and times, no words. node agent.mjs <gw|gk|w|both|none>, from the client's checkout.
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
  const t0 = Date.now(), marks = [];
  let reading = true, coverage = null, losses = null;
  const no = (s) => { const m = /line (\d+)\./.exec(s); return m && Number(m[1]); };
  // The agent: `next`, and for each delivery a turn: `pending`, then a command of its own.
  const shown = new Map(), turns = { all: 0, byKept: 0, keptAlone: 0 };
  const show = (n) => { if (n !== null) shown.set(n, (shown.get(n) ?? 0) + 1); };
  const reader = (async () => {
    for (let first = true; ; ) {
      const a = await request(rt.socket, { op: 'next', listener: 'agent', ...(first ? { start: true, take: true } : {}), seconds: 1 }, 10_000).catch((e) => ({ err: String(e.message ?? e) }));
      first = Boolean(a.err || a.superseded || a.held);
      if (first) await sleep(50);
      if (!a.lines?.length) { if (!reading) return; continue; }
      const kept = a.lines.filter((l) => l.rule === 'kept-inbox').length;
      turns.all++; if (kept) turns.byKept++; if (kept === a.lines.length) turns.keptAlone++;
      for (const l of a.lines) if (l.words) show(no(l.words));
      const p = await request(rt.socket, { op: 'pending', list: true, within: 0 }, 10_000).catch(() => ({}));
      for (const e of p.events ?? []) if (e.kind === 'heard') show(no(e.words ?? ''));
      for (const i of p.inbox?.items ?? []) show(no(i.words ?? ''));
      if (p.inbox) ({ coverage, losses } = p.inbox);
      await request(rt.socket, { op: 'look' }, 10_000).catch(() => {});
    }
  })();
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
  const hers = all.filter((l) => l.how !== 'aloud'), times = {};
  for (const l of hers) { const n = shown.get(l.n) ?? 0; times[n] = (times[n] ?? 0) + 1; }
  console.log(`[${what}] ${hers.length} lines said to her; handed to the agent ${Object.entries(times).map(([n, c]) => `${n}x: ${c}`).join(', ')}`);
  console.log(`[${what}] turns ${turns.all}, of them charged for a kept copy ${turns.byKept}, caused by a kept copy alone ${turns.keptAlone}`);
  for (const [at, s] of marks.sort((a, b) => a[0] - b[0])) console.log(`  ${String(at - t0).padStart(6)} ms  ${s}`);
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
