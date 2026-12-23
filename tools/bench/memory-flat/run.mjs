#!/usr/bin/env node
// A busy world and everything that serves it, its memory sampled (#8107; the nightly's short row, #8111). Linux only:
// proportional set size is read from /proc. Fake minds, loopback only, everything under --out.
//
//   node tools/bench/memory-flat/run.mjs --out <folder> [--minutes 120] [--warm 20] [--restart 60] [--souls 20]
//        [--clients 2] [--hosted 2] [--readers 5] [--page yes|no] [--view 1280x720] [--template worlds/templates/eden-2026.json]
//        [--soul <a soul checkout>] [--bin <folder>] [--slope-mb-h 5[,world=5]] [--end-pct 10] [--snapshots yes|<minute>,<minute>...]
//        --snapshots is for finding a cause: a Node process keeps two to three times its size from the first one on
//        [--leak <MB a minute>]    a stand-in process that leaks so much beside the rest: the run must then fail, naming it
//
// What runs, as on soul.game: old-page.mjs's world (worldd, gatewayd, directoryd, the origin, the front door, the
// launcher and the page), and beside it the machine's other long-lived units of v2/tools/ops/units: the agents' relay,
// the alarm daemon, the host agent, the watcher's look and the MCP endpoint. The units that start, do one thing and end
// (cost, place, usage, watch-ask, watch-hear) hold nothing between runs and are not here.
//
// The load: --souls scripted Souls through the agents' relay (v2/tools/driver, 2 to 5 acts a minute each, uneven,
// speech on), every one signed in anew each ten minutes; --clients Souls each run by a real Soul client that looks,
// finds, walks, speaks and gets its owner's messages; --hosted Souls played through the MCP endpoint; a visitor who
// pairs, joins, looks and leaves every ten minutes; --readers readers of the public stream; one page left open; and the
// asks the directory, the watcher and people's browsers make. At minute --restart the world is stopped and started.
//
// Every 15 s one line a service goes to <out>/samples.jsonl: the world's own bytes in use (health.json) less its
// archive's open object (slope.mjs worldSize), proportional set size for the others, each service's processes summed;
// the page's JS heap after a collection and its live GL objects each minute; the machine's load.
// slope.mjs reads it. Exits 1 when a process is over the bar or never seen, or when the world's history archive was not
// running all through: a world without it is about 220 MB smaller, and its slope says nothing (#9795).
import { spawn, execFileSync } from 'node:child_process';
import { appendFileSync, closeSync, copyFileSync, existsSync, mkdirSync, openSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { randomBytes } from 'node:crypto';
import { connect } from 'node:net';
import { cpus, loadavg } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { dumpMemory } from './page-memory.mjs';
import { ours, processes, services, sum, tree } from './procs.mjs';
import { barOf, failed, judge, ownHealth, readSamples, table, worldSize } from './slope.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2), opt = (k, d) => { const i = argv.indexOf(`--${k}`); return i < 0 ? d : argv[i + 1]; };
const num = (k, d) => Number(opt(k, d)), yes = (k, d) => opt(k, d) === 'yes';
if (!opt('out')) { console.error('run.mjs: --out <folder>'); process.exit(2); }
const out = resolve(opt('out')), minutes = num('minutes', 120), warm = num('warm', 20), restartAt = num('restart', 60);
const souls = num('souls', 20), clients = num('clients', 2), hosted = num('hosted', 2), readers = num('readers', 5);
const page = yes('page', 'yes'), snapshotsAt = opt('snapshots', 'no') === 'no' ? [] : opt('snapshots') === 'yes' ? [warm / 2, minutes] : opt('snapshots').split(',').map(Number), template = opt('template', 'worlds/templates/eden-2026.json');
const soulRepo = opt('soul') ? resolve(opt('soul')) : null, bin = resolve(opt('bin', process.env.V2_BIN ?? join(REPO_ROOT, 'v2/target/release')));
const [viewW, viewH] = opt('view', '1280x720').split('x').map(Number);
const bar = barOf(opt('slope-mb-h', 5)), leak = num('leak', 0);
const pkg = process.env.SOULS_REPLICA_PKG ?? join(REPO_ROOT, 'v2/target/wasm-load/pkg');
if (process.platform !== 'linux') { console.error('run.mjs: Linux only (/proc/<pid>/smaps_rollup)'); process.exit(2); }

for (const d of ['logs', 'node', 'driver', 'clients', 'visitors', 'mcp-sessions', 'home']) mkdirSync(join(out, d), { recursive: true });
rmSync(join(out, 'samples.jsonl'), { force: true });
const say = (m) => { const l = `${new Date().toISOString()} ${m}`; console.log(l); appendFileSync(join(out, 'run.log'), `${l}\n`); };
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const counts = {}, count = (k, n = 1) => { counts[k] = (counts[k] ?? 0) + n; };

// What every process of the run gets: a home of its own, its V8 figures written, a heap snapshot on SIGUSR2.
const nodeOptions = `--import ${join(HERE, 'node-gauge.mjs')} --heapsnapshot-signal=SIGUSR2 --diagnostic-dir=${join(out, 'node')}`;
Object.assign(process.env, { HOME: join(out, 'home'), SOULS_HOME: join(out, 'home/.souls'), BRAIN_MODE: 'fake', MEMFLAT_NODE: join(out, 'node'), NODE_OPTIONS: nodeOptions,
  ORIGIN_PROCESSES: process.env.ORIGIN_PROCESSES ?? '2', ORIGIN_ALARMS: join(out, 'machine/alarms.sock'), SOULS_REPLICA_PKG: pkg,
  ...(soulRepo ? { SOUL_CLIENT_SRC: join(soulRepo, 'src') } : {}) });

const children = [];
/** One service of ours: its output in logs/<name>.log; → once `ready` shows there, or it has run a second without one. */
async function service(name, cmd, args, { ready = null, env = {} } = {}) {
  const log = join(out, 'logs', `${name}.log`), fd = openSync(log, 'a');
  const p = spawn(cmd, args, { cwd: out, env: { ...process.env, ...env }, stdio: ['ignore', fd, fd] });
  closeSync(fd); children.push(p);
  p.on('exit', (code, signal) => { if (!ending) { say(`${name} ended (${code ?? signal})`); count(`ended:${name}`); } });
  for (let i = 0; i < 300; i++) {
    if (p.exitCode != null) throw new Error(`${name} ended before it was ready: ${readFileSync(log, 'utf8').slice(-400)}`);
    if (ready ? ready.test(readFileSync(log, 'utf8')) : i >= 10) return p;
    await sleep(100);
  }
  throw new Error(`${name} was not ready in 30 s`);
}
let ending = false, stage = null, browser = null;
const stops = [];
async function end() {
  if (ending) return; ending = true;
  for (const f of stops.reverse()) await Promise.race([Promise.resolve().then(f).catch(() => {}), sleep(20_000)]);
  await Promise.race([browser?.close().catch(() => {}), sleep(10_000)]);
  for (const p of children) { try { p.kill('SIGTERM'); } catch { /* gone */ } }
  await stage?.stop().catch(() => {});
  await sleep(3000);
  // Nothing is signalled by its name or folder: a process still there is only told of.
  const left = ours(processes(), { root: process.pid, dir: out });
  if (left.length) say(`still running after the stop: ${left.map((p) => `${p.pid} ${p.args.slice(0, 120)}`).join('; ')}`);
}
for (const s of ['SIGINT', 'SIGTERM']) process.on(s, () => { say(`stopped by ${s}`); end().finally(() => process.exit(143)); });
/** `f` again and again, `every` ms (up to a half more) between, each failure counted and never fatal. */
const loop = (name, every, f) => { (async () => { await sleep(Math.random() * every); while (!ending) { try { await f(); count(name); } catch (e) { count(`${name}:failed`); lastError[name] = String(e?.message ?? e).slice(0, 300); } await sleep(every * (1 + Math.random() / 2)); } })(); };
const lastError = {};
const json = async (url, { body, headers = {}, method = body === undefined ? 'GET' : 'POST', ms = 30_000 } = {}) => {
  const r = await fetch(url, { method, headers: { ...(body === undefined ? {} : { 'content-type': 'application/json' }), ...headers }, ...(body === undefined ? {} : { body: JSON.stringify(body) }), signal: AbortSignal.timeout(ms) });
  const text = await r.text();
  if (r.status >= 500) throw new Error(`${r.status} ${text.slice(0, 200)}`);
  try { return JSON.parse(text); } catch { return { status: r.status }; }
};

let exit = 1;
try {
  const { startOldPage } = await import('../../playtest/arena/new-engine/old-page.mjs');
  const { pairSeat, seatClient, seatEnv, seatOf } = await import('../../playtest/arena/new-engine/seat.mjs');
  const { freePorts } = await import('../../playtest/arena/new-engine/world.mjs');
  stage = await startOldPage({ template, dir: join(out, 'stage'), pkg, bin, timeoutMs: 600_000, log: say });
  const { world, slug, base } = stage;
  say(`stage up: /w/${slug}/`);
  const routesFile = join(world.dir, 'routes.json'), routes = JSON.parse(readFileSync(routesFile, 'utf8'));
  const port = await freePorts(28_400 + Math.floor(Math.random() * 200) * 4);

  // The machine's other units, over one folder laid out as a machine's worlds root.
  const root = join(out, 'machine'), worldName = `${randomBytes(16).toString('hex')}-${randomBytes(16).toString('hex')}-0`, key = randomBytes(32).toString('hex');
  for (const d of [`worlds/${worldName}`, 'health', 'placement/status', 'routes', 'directory']) mkdirSync(join(root, d), { recursive: true });
  writeFileSync(join(root, `health/${worldName}.json`), JSON.stringify({ state: 'running' }));
  copyFileSync(routesFile, join(root, 'routes/worlds.json'));
  await service('agents', process.execPath, [join(REPO_ROOT, 'v2/tools/origin/agents.mjs'), String(port), '127.0.0.1'], { ready: /^agents \d+/m, env: { SOULS_WORLD_ROUTES: routesFile, AGENTS_STATS: join(out, 'agents-stats.json') } });
  await service('alarms', join(bin, 'supervisor'), ['alarms'], { ready: /^alarms: /m, env: { WORLDS_ROOT: root, SUPERVISOR_WAKE: '/bin/true' } });
  await service('host', process.execPath, [join(HERE, 'host.mjs'), root, String(port + 1), key], { ready: /listening/ });
  await service('look', process.execPath, [join(REPO_ROOT, 'v2/tools/ops/watch/look.mjs'), '--root', root, '--port', String(port + 2), '--host', '127.0.0.1', '--no-services']);
  if (leak) await service('leak', process.execPath, [join(HERE, 'leak.mjs'), String(leak)], { ready: /leaking/ });
  const gatewayWs = `ws://127.0.0.1:${port}/w/${slug}/v2/ws`;
  if (hosted && soulRepo) {
    writeFileSync(join(out, 'mcp-worlds.json'), JSON.stringify({ [slug]: { gateway: gatewayWs, directory: world.directory, site: base } }));
    await service('mcp', process.execPath, [join(soulRepo, 'src/mcp/server.mjs'), '--listen', `127.0.0.1:${port + 3}`, '--worlds', join(out, 'mcp-worlds.json'), '--root', join(out, 'mcp-sessions'), '--pkg', pkg, '--origin', base], { ready: /listening/ });
  }

  // The scripted Souls, paired as test Souls: the driver's first, then the MCP endpoint's.
  execFileSync(process.execPath, [join(REPO_ROOT, 'v2/tools/ops/test-soul'), 'pair', world.world, String(souls + hosted), '--directory', world.directory, '--out', join(out, 'souls.tokens')], { stdio: ['ignore', 'ignore', 'pipe'], timeout: 300_000 });
  const tokens = readFileSync(join(out, 'souls.tokens'), 'utf8').trim().split('\n');
  const bare = (l) => l.trim().split(/\s+/).at(-1);
  writeFileSync(join(out, 'driver.tokens'), `${tokens.slice(0, souls).join('\n')}\n`, { mode: 0o600 });
  const seats = [];
  const directory = (path, body) => json(new URL(path, world.directory), { body });
  // as the relay's agents reach the world, not the gateway's own port
  const near = { ...world, gateway: gatewayWs, page: `${base}/w/${slug}/` };
  for (let i = 1; i <= clients; i++) {
    const paired = await pairSeat({ world: near, dir: join(out, 'clients'), label: `client-${i}`, pkg });
    await paired.stop();   // started again with its V8 figures written, as the run's other Node processes write theirs
    const env = { ...seatEnv(paired.home, pkg), NODE_OPTIONS: nodeOptions, MEMFLAT_NODE: join(out, 'node') };
    const seat = seatOf({ label: paired.label, folder: paired.folder, home: paired.home, soul: paired.soul, env, log: join(paired.folder, 'commands.jsonl') });
    seat.env = env;
    const { answer } = await seat.join();
    say(`client-${i} joined: ${JSON.stringify(answer).slice(0, 160)}`);
    seats.push(seat);
    stops.push(() => seat.stop());
  }

  const t0 = Date.now(), minute = () => (Date.now() - t0) / 60_000;
  writeFileSync(join(out, 'start.json'), JSON.stringify({ t0, minutes, warm, restartAt, souls, clients, hosted, readers, page, template, cpus: cpus().length, load: loadavg() }));
  say(`load begins: ${souls} scripted, ${clients} real clients, ${hosted} hosted, ${readers} readers, page ${page}`);

  // The driver: ten minutes at a time, so every Soul's socket ends and is signed in anew.
  const stream = `${world.origin}${routes.worlds[slug]?.stream ?? routes.worlds.dev.stream}`;
  const drive = async () => {
    for (let k = 0; !ending && minute() < minutes; k++) {
      const d = join(out, 'driver', `d${String(k).padStart(3, '0')}`), secs = Math.max(60, Math.min(600, Math.ceil((minutes - minute()) * 60)));
      mkdirSync(d, { recursive: true });
      execFileSync(process.execPath, [join(REPO_ROOT, 'v2/tools/driver/loads.mjs'), `mix-${souls}-uneven-gene42`, '--agents', String(souls), '--seconds', String(secs), '--seed', String(k + 1), '--out', join(d, 'schedule.txt')], { stdio: 'ignore' });
      const fd = openSync(join(d, 'driver.out'), 'a');
      const p = spawn(join(bin, 'driver'), ['--schedule', join(d, 'schedule.txt'), '--dir', d, '--tokens', join(out, 'driver.tokens'), '--remote', gatewayWs, '--speech', '--reconnect', '--stream', stream], { stdio: ['ignore', fd, fd] });
      closeSync(fd); children.push(p);
      const code = await new Promise((ok) => { p.on('exit', (c, s) => ok(c ?? s)); p.on('error', () => ok('no driver')); });
      children.splice(children.indexOf(p), 1);
      count('driver runs'); if (code !== 0) count('driver runs not clean');
      say(`driver ${k}: exit ${code}; ${readFileSync(join(d, 'driver.out'), 'utf8').split('\n').find((l) => /^Acts/.test(l))?.slice(0, 200) ?? ''}`);
      if (code !== 0) await sleep(10_000);
    }
  };
  if (souls) drive().catch((e) => say(`driver: ${e.message}`));
  if (readers) spawnReaders();
  function spawnReaders() {
    const p = spawn(process.execPath, [join(REPO_ROOT, 'v2/tools/readers/readers.mjs'), `${world.origin}/`, stream.slice(world.origin.length + 1), String(readers), String(minutes * 60)], { stdio: ['ignore', openSync(join(out, 'logs/readers.log'), 'a'), 'inherit'] });
    children.push(p);
  }

  // Real clients: what an agent does, a command every 10 to 20 s, and its owner writes every few minutes.
  /** The held `stream` an agent keeps open, started again whenever it ends; each owner message is answered and closed. */
  const listen = async (seat) => {
    const { cli } = await seatClient();
    while (!ending) {
      const p = spawn(process.execPath, [cli, 'stream', '--soul', seat.soul], { cwd: seat.folder, env: { ...seat.env, NODE_OPTIONS: '' }, stdio: ['ignore', 'pipe', 'ignore'] });
      children.push(p); count('streams held');
      let text = '';
      p.stdout.on('data', (d) => {
        const lines = (text + d).split('\n'); text = lines.pop();
        for (const l of lines) { let m; try { m = JSON.parse(l); } catch { continue; } count(`heard ${m.kind}`); if (m.kind === 'mail' && m.id) seat.cli('ack', m.id, 'All well.', '--close', 'done').catch(() => {}); }
      });
      await new Promise((ok) => { p.on('exit', ok); p.on('error', ok); });
      children.splice(children.indexOf(p), 1);
      await sleep(3000);
    }
  };
  const WORDS = ['bench', 'tree', 'table', 'chair', 'lamp', 'path', 'door', 'book'], pick = (xs) => xs[Math.floor(Math.random() * xs.length)];
  for (const seat of seats) {
    let k = 0, near1 = null;
    listen(seat);
    loop(`${seat.label} commands`, 10_000, async () => {
      const turn = [['look'], ['find', pick(WORDS)], ['act', near1 ? `walk:${near1}` : 'wave'], ['look'], ['say', `the ${pick(WORDS)} is number ${k}`], ['act', 'wave'], ['events'], ['next', '--now']][k++ % 8];
      const a = await seat.cli(...turn);
      if (a.found) near1 = pick(a.found.map((x) => x.id).filter(Boolean)) ?? near1;
      if (a.ok === false) count(`${seat.label} refused ${a.code ?? 'no code'}`);
    });
    // its own heap, beside its size: told, not judged (a collector's sawtooth)
    loop(`${seat.label} figures`, 60_000, async () => { const a = await seat.cli('status'); appendFileSync(join(out, 'clients.jsonl'), `${JSON.stringify({ m: minute(), client: seat.label, pid: a.pid, heapMb: (a.heapBytes ?? 0) / 1048576, rssMb: (a.rssBytes ?? 0) / 1048576 })}\n`); });
    loop('owner messages', 180_000, () => directory('/v1/mailbox/put', { soul: String(seat.soul).replace(/^s_/, 'soul-'), text: `How is it at the ${pick(WORDS)}?`, test_person: seat.label }));
  }
  // Trial only (#10063): Souls that come for a moment and go, then the CPU of the world's sync thread and of the gateway.
  if (process.env.GONE_KIND) (async () => {
    let come = 0, gone = 0, bad = 0;
    const until = async (n) => { await Promise.all([1, 2, 3, 4, 5, 6].map(async () => { while (come < n) {
      const k = ++come; let seat = null;
      try { seat = await pairSeat({ world: near, dir: join(out, 'visitors'), label: `visitor-${k}`, pkg }); await seat.join(); await seat.cli('act', 'wave'); if (process.env.GONE_KIND === 'leave') await seat.cli('act', 'life:leave'); await sleep(1500); gone++; }
      catch (e) { bad++; if (bad < 4) say(`visitor-${k}: ${String(e.message).slice(0, 200)}`); if (bad > 40) return; come--; } finally { await seat?.stop().catch(() => {}); }
    } })); };
    const ticks = (file) => { const f = readFileSync(file, 'utf8').split(') ').pop().split(' '); return Number(f[11]) + Number(f[12]); };
    const read = () => { const o = {}; for (const [name, pids] of services(ours(processes(), { root: process.pid, dir: out }))) if (/world \(worldd|gateway/.test(name)) for (const pid of pids) {
      o[name] = (o[name] ?? 0) + ticks(`/proc/${pid}/stat`);
      if (/worldd/.test(name)) for (const t of readdirSync(`/proc/${pid}/task`)) if (readFileSync(`/proc/${pid}/task/${t}/comm`, 'utf8').trim() === 'sync') o.sync = (o.sync ?? 0) + ticks(`/proc/${pid}/task/${t}/stat`);
    } return o; };
    const measure = async (label) => { await sleep(45_000); const a = read(), from = Date.now(); await sleep(75_000); const b = read(), s = (Date.now() - from) / 1000;
      say(`MEASURED ${process.env.GONE_WHICH} ${process.env.GONE_KIND} ${label}: gone ${gone}, ${s.toFixed(0)} s, ${Object.keys(b).map((k) => `${k} ${((b[k] - (a[k] ?? 0)) / s).toFixed(1)} %`).join(', ')}`); };
    await measure('none'); await until(16); await measure('16'); await until(128); say(`visitors ${come}, ${bad} tried again`); await measure('128');
    await end(); process.exit(0);
  })().catch((e) => { say(`gone: ${e.stack}`); process.exit(3); });
  let visit = 0;
  if (clients) loop('visits', 600_000, async () => {
    const seat = await pairSeat({ world: near, dir: join(out, 'visitors'), label: `visitor-${++visit}`, pkg });
    try { await seat.join(); await seat.cli('look'); await seat.cli('act', 'wave'); await sleep(60_000); await seat.cli('act', 'life:leave'); } finally { await seat.stop(); }
  });
  if (hosted && soulRepo) {
    tokens.slice(souls, souls + hosted).map(bare).forEach((token, i) => {
      let id = 0, near1 = null;
      const tool = (name, args) => json(`http://127.0.0.1:${port + 3}/w/${slug}/mcp`, { body: { jsonrpc: '2.0', id: ++id, method: 'tools/call', params: { name, arguments: args } }, headers: { authorization: `Bearer ${token}`, accept: 'application/json, text/event-stream' }, ms: 90_000 })
        .then((a) => { if (a.error || a.result?.isError) { count('hosted refused'); lastError[`hosted ${i + 1}`] = JSON.stringify(a).slice(0, 300); } else { try { near1 = pick(JSON.parse(a.result.content[0].text).found.map((x) => x.id)) ?? near1; } catch { /* no list in this answer */ } } });
      loop(`hosted ${i + 1} calls`, 12_000, async () => [() => tool('eden_look', {}), () => tool('eden_find', { words: pick(WORDS) }), () => tool('eden_act', { verbs: [near1 ? `walk:${near1}` : 'wave'] }), () => tool('eden_messages', {})][id % 4]());
    });
  }

  // What browsers, the directory, the gateways and the watcher ask.
  loop('home asks', 5000, async () => { for (const p of ['/', '/__sim/worlds.json', '/__sim/healthz', `/w/${slug}/`, `/w/${slug}/v1/config`, `/w/${slug}/v1/bootstrap`]) await fetch(base + p, { signal: AbortSignal.timeout(30_000) }).then((r) => r.arrayBuffer()); });
  let person = 0;
  loop('sign-ins', 20_000, async () => { const name = `person-${++person}`; await directory('/v1/account/test-sign-in', { name }); await directory('/v1/account/souls', { test_person: name }); await json(new URL('/v1/worlds', world.directory)); });
  loop('watcher\'s looks', 20_000, () => json(`http://127.0.0.1:${port + 2}/ops/watch`));
  const grant = tokens[0].trim().split(/\s+/).find((w) => /^soul-/.test(w))?.split('.')[0] ?? `soul-${'0'.repeat(32)}-0`;
  loop('host asks', 5000, async () => { for (const [verb, body] of [['souls', { world: worldName }], ['presence', { world: worldName, grant }], ['status', { name: 'none', lineage: '0'.repeat(32) }], ['tokens', { world: worldName, tokens: 'x\n' }], ['facts', {}]]) await json(`http://127.0.0.1:${port + 1}/v1/${verb}`, { body, headers: { authorization: `Bearer ${key}` } }).catch(() => count('host refused')); });
  const alarm = (line) => new Promise((ok, no) => { const s = connect(join(root, 'alarms.sock')); s.setTimeout(5000, () => { s.destroy(); no(new Error('no answer')); }); s.on('error', no); s.once('data', () => { s.destroy(); ok(); }); s.write(`${line}\n`); });
  loop('alarm asks', 5000, async () => { const due = (Date.now() + 3600_000) * 1000; for (const l of [`agents ${worldName} 1`, `alarm ${worldName} ${due}`, `watched ${worldName}`, `awake ${worldName} 500000`]) await alarm(l); });
  const health = join(world.dir, 'world/health.json');
  loop('health copies', 3000, async () => { const to = join(root, 'worlds', worldName, 'health.json'); copyFileSync(health, `${to}.tmp`); renameSync(`${to}.tmp`, to); });

  // The page, left open: a hardware renderer where there is one, its live GL objects counted from its first context.
  let cdp = null, tab = null;
  if (page) {
    const { browsersPath, launchArgs, resolvePlaywright } = await import('../../playtest/lib/platform.mjs');
    if (!process.env.PLAYWRIGHT_BROWSERS_PATH) browsersPath({ home: opt('browser-home', execFileSync('sh', ['-c', 'getent passwd "$(id -u)" | cut -d: -f6'], { encoding: 'utf8' }).trim()) });
    const pw = resolvePlaywright(), gpu = launchArgs();
    if (!pw) throw new Error('no playwright');
    browser = await pw.chromium.launch({ headless: true, args: [...gpu.args, '--enable-precise-memory-info'] });
    tab = await browser.newPage({ viewport: { width: viewW, height: viewH } });
    await tab.addInitScript(() => {
      const live = (window.__memflat = { frames: 0, renderer: null });
      const tick = () => { live.frames++; requestAnimationFrame(tick); };
      requestAnimationFrame(tick);
      for (const P of [window.WebGL2RenderingContext, window.WebGLRenderingContext]) {
        for (const what of ['Texture', 'Buffer', 'Program', 'Framebuffer', 'Renderbuffer', 'VertexArray']) {
          const c = P?.prototype[`create${what}`], d = P?.prototype[`delete${what}`];
          if (!c) continue;
          const have = new WeakSet(); live[what] ??= 0;
          P.prototype[`create${what}`] = function (...a) { const o = c.apply(this, a); if (o) { have.add(o); live[what]++; } live.renderer ??= (() => { const x = this.getExtension('WEBGL_debug_renderer_info'); return x ? this.getParameter(x.UNMASKED_RENDERER_WEBGL) : 'unknown'; })(); return o; };
          P.prototype[`delete${what}`] = function (o) { if (o && have.delete(o)) live[what]--; return d.call(this, o); };
        }
      }
    });
    tab.on('pageerror', (e) => { count('page errors'); lastError.page = String(e.message).slice(0, 300); });
    tab.on('crash', () => { say('the page crashed'); count('page crashed'); });
    await tab.goto(`${stage.page}${stage.page.includes('?') ? '&' : '?'}renderStats=1`, { waitUntil: 'domcontentloaded', timeout: 120_000 });
    cdp = await tab.context().newCDPSession(tab);
    say(`page open (${gpu.gpu})`);
    setTimeout(() => tab.screenshot({ path: join(out, 'page-2.png') }).catch(() => {}), 120_000).unref();
  }

  // The samples.
  const write = (o) => appendFileSync(join(out, 'samples.jsonl'), `${JSON.stringify(o)}\n`);
  const expected = new Set(), seen = new Map();
  let frames = 0, framesAt = Date.now();
  const pageSample = async () => {
    await cdp.send('HeapProfiler.collectGarbage');
    const { usedSize } = await cdp.send('Runtime.getHeapUsage'), live = await tab.evaluate(() => window.__memflat);
    const fps = (live.frames - frames) / ((Date.now() - framesAt) / 1000); frames = live.frames; framesAt = Date.now();
    write({ m: minute(), name: 'page: JS heap after a collection', mb: usedSize / 1048576, n: 1, fps: Math.round(fps * 10) / 10, gl: live });
  };
  if (page) loop('page samples', 45_000, pageSample);
  const sample = () => {
    const m = Math.round(minute() * 100) / 100, load = loadavg()[0];
    for (const [name, pids] of services(ours(processes(), { root: process.pid, dir: out }))) {
      const s = sum(pids); if (!s) continue;
      expected.add(name);
      if (name === 'world (worldd)') {
        let h = null; try { h = ownHealth(JSON.parse(readFileSync(health, 'utf8')), pids[0], Date.now(), seen); } catch { /* being written, or down */ }
        write({ m, name, ...worldSize(h), held: h?.memory ? h.memory.held_bytes / 1048576 : null, pss: s.mb, files: s.files, threads: s.threads, n: s.n, pid: pids[0], souls: h?.souls ?? null, activities: h?.activities ?? null });
      } else write({ m, name, ...s, pids });
    }
    write({ m, name: null, load, counts: { ...counts } });
  };
  // Signalled by pid only: the processes under this one that take the signal. A Soul client's own process does not (its
  // environment is its own), and an unheard SIGUSR2 ends a process.
  const snapshot = async (why) => {
    const mine = new Set(tree(processes(), process.pid));
    for (const p of processes()) if (mine.has(p.pid) && existsSync(join(out, 'node', `${p.pid}.jsonl`)) && services([p]).size) { try { process.kill(p.pid, 'SIGUSR2'); } catch { /* gone */ } }
    if (cdp) {
      await Promise.race([dumpMemory(browser, join(out, 'node', `page-${why}.memory.json`)), sleep(60_000).then(() => { throw new Error('no answer in 60 s'); })]).catch((e) => say(`page's allocators: ${e.message}`));
      const file = join(out, 'node', `page-${why}.heapsnapshot`), chunk = ({ chunk: c }) => appendFileSync(file, c);
      cdp.on('HeapProfiler.addHeapSnapshotChunk', chunk);
      await cdp.send('HeapProfiler.takeHeapSnapshot', { reportProgress: false }).catch((e) => say(`page snapshot: ${e.message}`)).finally(() => cdp.off('HeapProfiler.addHeapSnapshotChunk', chunk));
      // A snapshot leaves its table of objects in the page's process (about 200 MB for 3 million) until this.
      await cdp.send('HeapProfiler.disable').catch((e) => say(`page snapshot: ${e.message}`));
    }
    say(`heap snapshots: ${why}`);
  };
  let restarted = restartAt <= 0, taken = 0;
  while (minute() < minutes) {
    sample();
    if (minute() >= snapshotsAt[taken]) snapshot(`minute-${snapshotsAt[taken++]}`);
    if (!restarted && minute() >= restartAt) { restarted = true; say('world restart'); process.kill(world.pid, 'SIGUSR1'); }
    await sleep(15_000);
  }
  sample();
  if (page) await tab.screenshot({ path: join(out, 'page-end.png') }).catch(() => {});
  if (taken < snapshotsAt.length) await snapshot(`minute-${snapshotsAt.at(-1)}`);
  if (snapshotsAt.length) await sleep(60_000);
  say(`counts ${JSON.stringify(counts)}`); say(`last errors ${JSON.stringify(lastError)}`);
  if (existsSync(join(world.dir, 'logs/worldd.log'))) say(`world log: ${readFileSync(join(world.dir, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /panic|stopped for a restart/.test(l)).slice(-5).join(' | ')}`);
  writeFileSync(join(out, 'expected.json'), JSON.stringify([...expected]));
  const { rs, whole, archive } = judge(readSamples(out), { expected: [...expected], warm, minutes, slopeMbH: bar, endPct: num('end-pct', 10) });
  const text = table([...rs, ...whole], { from: warm, to: minutes });
  writeFileSync(join(out, 'table.md'), `${text}\n`); console.log(text);
  const bad = failed(rs);
  // The nightly report names a red run by these lines (.github/scripts/nightly-report.mjs `failedTests`).
  bad.forEach((r, k) => console.log(`not ok ${k + 1} - memory of ${r.name}: ${r.verdict}`));
  archive.forEach((why, k) => console.log(`not ok ${bad.length + k + 1} - the world's history archive: ${why}`));
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `### Memory over ${minutes} minutes, ${souls} Souls\n\n${text}\n${archive.map((why) => `\nThe world's history archive: ${why}.\n`).join('')}`);
  exit = bad.length || archive.length ? 1 : 0;
} catch (e) { say(`failed: ${e.stack ?? e}`); exit = 2; } finally { await end(); }
process.exit(exit);
