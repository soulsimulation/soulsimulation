// Trial, never merged (#10888): the machine's clock is set forward while a copy runs, which is what every program sees
// when a laptop wakes: the clock hours on, the steady clock not. An hour, a night of ten, and ten hours stopped.
import { spawn, spawnSync } from 'node:child_process';
import { appendFileSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const [out, hours = '1,10,10'] = process.argv.slice(2), root = process.cwd();
mkdirSync(out, { recursive: true }); mkdirSync('/tmp/n', { recursive: true });
let dir;
const steady = () => performance.now(), t0 = steady(), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const say = (s) => { const l = `${((steady() - t0) / 1000).toFixed(0).padStart(5)} s  ${s}`; console.log(l); appendFileSync(join(out, 'summary.md'), l + '\n'); };
let jumped = 0;
const jump = (h) => { const to = Math.round(Date.now() / 1000 + h * 3600); const r = spawnSync('sudo', ['date', '-s', `@${to}`], { encoding: 'utf8' }); if (r.status) throw new Error(r.stderr); jumped += h; };
let log = '', p, closed;
async function up(...args) {
  const from = steady(); log = '';
  p = spawn('bash', ['v2/tools/dev/run.sh', ...args], { cwd: root, detached: true, stdio: ['ignore', 'pipe', 'pipe'] });
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { log += d; for (const l of String(d).split('\n')) if (/^(time|restart|run\.sh: .*ended|end |ready)/.test(l)) say(`run.sh said: ${l.replaceAll(dir, '<folder>').slice(0, 260)}`); });
  closed = new Promise((ok) => p.on('close', ok));
  while (!/^end /m.test(log)) { if (p.exitCode !== null || steady() - from > 1_500_000) throw new Error(log.slice(-3000)); await sleep(100); }
  say(`up in ${((steady() - from) / 1000).toFixed(1)} s`);
}
const run = (who, ...words) => { const r = spawnSync(join(dir, who), words, { encoding: 'utf8', timeout: 60_000 }); for (const l of (r.stdout ?? '').trim().split('\n').reverse()) try { return JSON.parse(l); } catch { /* not it */ } return { ok: false, words: `${r.stderr ?? ''}`.slice(0, 200) }; };
const lag = (st) => `${((Date.now() - st.worldUs / 1000) / 1000).toFixed(0)} s`;
const health = () => { try { return JSON.parse(readFileSync(join(dir, 'world/health.json'), 'utf8')); } catch { return null; } };
const kb = () => spawnSync('du', ['-sk', dir], { encoding: 'utf8' }).stdout.split('\t')[0];
/** Follows the world until it says it has caught up: how fast, when the Soul is there again and when its act is done. */
async function follow(name, most = Number(process.env.MOST ?? 1_500_000)) {
  const from = steady(); let last, connected, acted, edited, top = 0, tried = 0;
  while (steady() - from < most) {
    const h = health();
    if (h && h.at_unix_ms !== last?.at) {
      const r = last && h.ticks.count > last.count && h.at_unix_ms > last.at ? ((h.ticks.count - last.count) / (h.at_unix_ms - last.at)) * 1000 : 0;
      if (last && h.ticks.count >= last.count && h.at_unix_ms - last.at < 60_000) top = Math.max(top, r);
      writeFileSync(join(out, 'readings.jsonl'), JSON.stringify({ name, s: ((steady() - from) / 1000).toFixed(1), count: h.ticks.count, rate: Math.round(r), clock: h.clock }) + '\n', { flag: 'a' });
      last = { at: h.at_unix_ms, count: h.ticks.count };
    }
    const s = ((steady() - from) / 1000).toFixed(0);
    if (/^time  The world has caught up/m.test(log) && acted && edited) break;
    const slept = name.startsWith('asleep'), noticed = !slept || /^restarted worldd/m.test(log);
    if (noticed && (!connected || !acted || !edited)) {
      const st = run('soul', 'status');
      if (st.connected && !connected) { connected = s; say(`${name}: its Soul is connected after ${s} s, its world ${lag(st)} behind: ${JSON.stringify(st).slice(0, 700)}`); }
      if (st.connected && !acted && tried++ % 5 === 0) { const a = run('soul', 'act', tried % 2 ? 'bank-bench' : 'mother-duck', '--wait'); if (a.phase === 'done' || a.receipt?.phase === 'done') { acted = ((steady() - from) / 1000).toFixed(0); say(`${name}: an act is done after ${acted} s, the world ${lag(run('soul', 'status'))} behind`); } else say(`${name}: an act at ${s} s: ${JSON.stringify(a).slice(0, 500)}`); }
      if (!edited) { const e = run('god', 'place', 'eden:bench', '--at', `${-6 - jumped},0,-4`, '--in', ground); if (e.ok) { edited = ((steady() - from) / 1000).toFixed(0); say(`${name}: an edit is taken after ${edited} s`); } else if (!edited && Math.random() < 0.2) say(`${name}: an edit at ${s} s: ${JSON.stringify(e).slice(0, 300)}`); }
    }
    await sleep(1000);
  }
  say(`${name}: at the end its world is ${lag(run('soul', 'status'))} behind`);
  say(`${name}: over after ${((steady() - from) / 1000).toFixed(0)} s; most steps a second ${top.toFixed(0)}; steps since the start ${last?.count}; folder ${kb()} kB`);
}
let ground;
const stop = async () => { process.kill(-p.pid, 'SIGINT'); await closed; };
/** A world of its own for each step, a Soul in it that has walked. */
async function born(name) {
  dir = join(realpathSync('/tmp/n'), name);
  await up('--copy', 'pond-village', '--dir', dir, '--port', '7400');
  ground = run('god', 'describe').nodes.find((n) => n.kind === 'eden:ground').id;
  run('soul', 'act', 'life:join', '--wait'); run('soul', 'act', 'bank-bench', '--wait');
}
const [one, night, stopped] = hours.split(',').map(Number);
const steps = {
  async hour() {
    await born('a'); log = ''; say(`--- asleep ${one} h`); jump(one); await follow(`asleep ${one} h`);
    log = ''; jump(-jumped); say('--- the clock put back by as much, the world running on'); await sleep(35_000);
    say(`${/^restarted/m.test(log) ? 'WRONG: it was started again' : 'nothing was started again'}; clock ${JSON.stringify(health()?.clock)}; an act: ${run('soul', 'act', 'mother-duck', '--wait').ok}`); await stop();
  },
  async night() { await born('b'); log = ''; say(`--- asleep ${night} h`); jump(night); await follow(`asleep ${night} h`); say(`look: ${JSON.stringify(run('soul', 'look')).slice(0, 1200)}`); await stop(); },
  async stopped() { await born('c'); await stop(); say(`--- stopped ${stopped} h`); jump(stopped); await up('--dir', dir); await follow(`stopped ${stopped} h`); await stop(); },
};
for (const [name, step] of Object.entries(steps)) {
  try { await step(); } catch (e) { say(`FAILED ${name}: ${String(e.stack ?? e).replaceAll(dir, '<folder>').slice(0, 3000)}`); process.exitCode = 1; try { process.kill(-p.pid, 'SIGTERM'); await closed; } catch { /* ended */ } }
  if (jumped) jump(-jumped);   // the true time again: the runner's keys go by the clock
  for (const f of ['worldd', 'gatewayd', 'client']) try { writeFileSync(join(out, `${name}-${f}.log`), readFileSync(join(dir, `logs/${f}.log`))); } catch { /* none */ }
}
