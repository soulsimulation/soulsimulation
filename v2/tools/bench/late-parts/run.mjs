#!/usr/bin/env node
// Why the public stream's parts are named late (#8092): one served world, scripted Souls walking, every step of each
// part's way to its name on record, alone or beside a load that is the same every time. Linux; no model; loopback only.
//
//   cargo build --release -p worldd -p gatewayd -p driver            (in v2/)
//   node v2/tools/import-eden/export/export.ts --out <facts.json>     (from the root)
//   node v2/tools/bench/late-parts/run.mjs --facts <facts.json> --out <folder> [--bin v2/target/release]
//        [--seconds 600] [--souls 10] [--every 10] [--cpus 0-5] [--load none|busy] [--world-in <folder>] [--commits <file>]
//        [--store disk|memory] [--skip <text,...>]
//
// Each Soul is sent a walk every --every seconds. `--load busy` is load.mjs with its defaults on the same --cpus as the
// world. A served world of soul.game keeps the stream's backup in a store over the network; a world with none keeps it in
// a folder of its own, whose syncs are on the same disk: `--store memory` (the default) puts that folder in memory, so
// they are not counted here, `--store disk` leaves it. `--skip` is shim.c's LATE_SKIP. `--commits` plants a slow disk (shim.c): put the world in memory with --world-in. Writes world.log (the
// engine's own STREAM_TRACE), disk.log (shim.c), samples.jsonl (health.json, the machine's load and pressure, each world
// thread's time waiting for a processor, every 5 s) and split.json; split.mjs prints the table.
import { execFileSync, spawn } from 'node:child_process';
import { appendFileSync, closeSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { split, table } from './split.mjs';

const HERE = dirname(fileURLToPath(import.meta.url)), ROOT = resolve(HERE, '../../../..');
const argv = process.argv.slice(2), opt = (k, d) => { const i = argv.indexOf(`--${k}`); return i < 0 ? d : argv[i + 1]; };
if (!opt('facts') || !opt('out')) { console.error('run.mjs: --facts <facts.json> --out <folder>'); process.exit(2); }
if (process.platform !== 'linux') { console.error('run.mjs: Linux only'); process.exit(2); }
const out = resolve(opt('out')), bin = resolve(opt('bin', join(ROOT, 'v2/target/release'))), seconds = Number(opt('seconds', 600));
const souls = Number(opt('souls', 10)), every = Number(opt('every', 10)), cpus = opt('cpus', null), load = opt('load', 'none');
const worldIn = resolve(opt('world-in', out)), world = join(worldIn, 'world'), sock = join(worldIn, 'w.sock');
mkdirSync(out, { recursive: true }); mkdirSync(worldIn, { recursive: true });
if (existsSync(world)) { console.error('run.mjs: the folder holds a world already'); process.exit(2); }
// What the world's threads write for this bench goes to memory: a log on the busy disk would hold up the very threads it times.
const mem = mkdtempSync('/dev/shm/late-parts-');
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)), say = (m) => console.log(`${new Date().toISOString()} ${m}`);

const shim = join(out, 'shim.so');
execFileSync('cc', ['-O2', '-shared', '-fPIC', '-o', shim, join(HERE, 'shim.c'), '-ldl'], { stdio: 'inherit' });
const children = [];
function start(name, cmd, args, { env = {}, pinned = true, stdin = 'ignore' } = {}) {
  const fd = openSync(join(mem, `${name}.log`), 'a');
  const [c, a] = pinned && cpus ? ['taskset', ['-c', cpus, cmd, ...args]] : [cmd, args];
  const p = spawn(c, a, { stdio: [stdin, fd, fd], env: { ...process.env, ...env } });
  closeSync(fd); children.push(p); p.name = name;
  p.on('exit', (code, sig) => { if (!ending) say(`${name} ended early (${code ?? sig})`); });
  return p;
}
async function until(name, re) {
  for (let i = 0; i < 1200; i++) {
    const m = re.exec(readFileSync(join(mem, `${name}.log`), 'utf8'));
    if (m) return m;
    if (children.find((p) => p.name === name)?.exitCode != null) break;
    await sleep(100);
  }
  throw new Error(`${name} never said ${re}: ${readFileSync(join(mem, `${name}.log`), 'utf8').slice(-500)}`);
}
let ending = false;
async function end() {
  if (ending) return; ending = true;
  for (const p of children.reverse()) { if (p.exitCode == null && p.signalCode == null) { p.kill('SIGTERM'); await Promise.race([new Promise((ok) => p.on('exit', ok)), sleep(15_000)]); } }
}
for (const s of ['SIGINT', 'SIGTERM']) process.on(s, () => end().finally(() => { rmSync(mem, { recursive: true, force: true }); process.exit(143); }));

/** Every world thread's processor time and time waiting for one, by name, ns. */
function threads(pid) {
  const o = {};
  for (const t of readdirSync(`/proc/${pid}/task`)) {
    try {
      const name = readFileSync(`/proc/${pid}/task/${t}/comm`, 'utf8').trim(), [run, wait] = readFileSync(`/proc/${pid}/task/${t}/schedstat`, 'utf8').split(' ').map(Number);
      const e = o[name] ??= [0, 0]; e[0] += run; e[1] += wait;
    } catch { /* the thread ended */ }
  }
  return o;
}
const pressure = (k) => { try { return Object.fromEntries(readFileSync(`/proc/pressure/${k}`, 'utf8').trim().split('\n').map((l) => [l.split(' ')[0], Number(/avg10=([\d.]+)/.exec(l)[1])])); } catch { return null; } };

try {
  const entries = join(out, 'entries');
  cpSync(join(ROOT, 'content/kinds'), entries, { recursive: true });
  execFileSync(join(bin, 'worldd'), ['seed', '--facts', resolve(opt('facts')), '--dir', world, '--souls', String(souls), '--at', '0,0', '--entries', entries], { stdio: ['ignore', 'ignore', 'inherit'] });
  const commits = opt('commits', null), skip = opt('skip', null);
  if (opt('store', 'memory') === 'memory') { mkdirSync(join(mem, 'store')); symlinkSync(join(mem, 'store'), join(world, '.stream-recovery-store')); }
  if (opt('first', null)) {
    const a = start('first', join(bin, 'worldd'), ['serve', '--dir', world, '--socket', sock]);
    await until('first', /listening /); await sleep(Number(opt('first')) * 1000);
    const gone = new Promise((ok) => a.on('exit', ok)); a.kill('SIGTERM'); await gone;
  }
  const w = start('world', join(bin, 'worldd'), ['serve', '--dir', world, '--socket', sock], { env: { ...(opt('first', null) ? { SOULS_STREAM_UNNAMES: '1' } : {}), STREAM_TRACE: '1', LD_PRELOAD: shim, LATE_LOG: join(mem, 'disk.log'), ...(commits ? { LATE_COMMITS: resolve(commits) } : {}), ...(skip ? { LATE_SKIP: skip } : {}) } });
  await until('world', /listening /);
  // trial: the most memory the world held in each second, by the system's own mark, set back after each reading
  const watch = setInterval(() => { try { const t = readFileSync(`/proc/${w.pid}/status`, 'utf8'), kb = (k) => Number(new RegExp(`${k}:\\s+(\\d+)`).exec(t)[1]); appendFileSync(join(out, 'memory.txt'), `${Date.now()} ${kb('VmHWM')} ${kb('VmRSS')}\n`); writeFileSync(`/proc/${w.pid}/clear_refs`, '5'); } catch { clearInterval(watch); } }, 1000);
  start('gateway', join(bin, 'gatewayd'), ['--listen', '127.0.0.1:0', '--world', sock, '--tokens', join(world, 'tokens'), '--build', `1220${'0'.repeat(64)}`, '--entries', join(world, 'entries')]);
  const [, address] = await until('gateway', /listening (\S+)/);
  if (load !== 'none') start('load', process.execPath, [join(HERE, 'load.mjs'), '--dir', join(out, 'load'), ...(load === 'spin' ? ['--spin', '6', '--writers', '0'] : [])], { stdin: 'pipe' });
  const acts = [];
  for (let k = 0; k * every < seconds; k++) for (let a = 0; a < souls; a++) acts.push([Math.round((k + a / souls) * every * 1000), a]);
  writeFileSync(join(out, 'schedule.txt'), `# ${souls} Souls, a walk every ${every} s each, ${seconds} s\n${acts.map(([t, a]) => `${t} ${a} walk eden:walk`).join('\n')}\n`);
  mkdirSync(join(out, 'driver'), { recursive: true });
  const d = start('driver', join(bin, 'driver'), ['--schedule', join(out, 'schedule.txt'), '--dir', join(out, 'driver'), '--remote', `ws://${address}`, '--tokens', join(world, 'souls.tokens'), '--trace', join(out, 'acts.txt')]);
  say(`world up; ${souls} Souls, ${seconds} s, load ${load}, cpus ${cpus ?? 'any'}, ${commits ? 'planted disk' : 'the machine\'s disk'}`);
  // The measured time begins once parts are flowing: ten seconds after the driver starts.
  await sleep(10_000);
  const from = Date.now();
  let to = from;
  const done = new Promise((ok) => d.on('exit', ok));
  let over = false; done.then(() => { over = true; });
  const pid = w.pid;   // taskset replaces itself with the world
  while (!over && Date.now() - from < seconds * 1000 - 15_000) {
    let health = null; try { health = JSON.parse(readFileSync(join(world, 'health.json'), 'utf8')); } catch { /* being written */ }
    appendFileSync(join(out, 'samples.jsonl'), `${JSON.stringify({ t: Date.now(), load: loadavg(), cpu: pressure('cpu'), io: pressure('io'), threads: threads(pid), stream_named: health?.stream_named, tick_lag: health?.tick_lag, stream_files: health?.stream_files, stream_io: health?.stream_io })}\n`);
    await sleep(5000); to = Date.now();
  }
  try { copyFileSync(join(world, 'health.json'), join(out, 'health.json')); } catch { /* none */ }
  await Promise.race([done, sleep(60_000)]);   // trial: the driver writes its acts as it ends
  await end();
  for (const f of readdirSync(mem).filter((n) => n.endsWith('.log'))) copyFileSync(join(mem, f), join(out, f));
  const s = split({ world: readFileSync(join(out, 'world.log'), 'utf8'), disk: readFileSync(join(out, 'disk.log'), 'utf8'), samples: readFileSync(join(out, 'samples.jsonl'), 'utf8'), from, to });
  writeFileSync(join(out, 'split.json'), JSON.stringify({ arm: { load, souls, every, seconds, cpus, store: opt('store', 'memory'), commits: !!commits, skip }, ...s }));
  console.log(table(s));
  rmSync(world, { recursive: true, force: true });
} catch (e) { say(String(e?.stack ?? e)); await end(); process.exitCode = 1; } finally { rmSync(mem, { recursive: true, force: true }); }
