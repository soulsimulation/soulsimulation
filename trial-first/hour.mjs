// Trial, never merged (#10887): two worlds that stay, side by side on one machine for `minutes`, the same three Souls doing
// the same in both: one saves its past, the other's store was deleted before it began. Every minute a line goes to
// <out>/samples.jsonl and the log, and <out>/summary.md is written anew: each world's step times, and what its folder weighs.
//   node hour.mjs <minutes> <out>
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const [minutes, out] = [Number(process.argv[2]), resolve(process.argv[3])], RUN = resolve('v2/tools/dev/run.sh');
mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)), root = realpathSync(mkdtempSync(join(tmpdir().length > 40 ? '/tmp' : tmpdir(), 'hour-')));
const started = [];
process.on('exit', () => { for (const p of started) if (p.exitCode === null && p.signalCode === null) try { process.kill(-p.pid, 'SIGTERM'); } catch { /* ended */ } });
async function up(w, ...args) {
  const p = spawn('bash', [RUN, ...args], { stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  started.push(p); w.p = p; w.out = '';
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { w.out += d; });
  w.closed = new Promise((ok) => p.on('close', ok));
  while (!/^end /m.test(w.out)) { assert.ok(p.exitCode === null, w.out); await sleep(200); }
}
const down = async (w) => { process.kill(-w.p.pid, 'SIGINT'); await w.closed; };
// asynchronous: one world's command does not hold up the other's
const run = (file, words) => new Promise((ok) => { const p = spawn(file, words, { stdio: ['ignore', 'pipe', 'ignore'] }); let s = ''; p.stdout.on('data', (d) => { s += d; }); p.on('close', () => { try { ok(JSON.parse(s.trim().split('\n').at(-1))); } catch { ok({ ok: false, code: 'no-answer' }); } }); });

const worlds = [{ name: 'with its past', dir: join(root, 'a'), port: 7600 }, { name: 'without', dir: join(root, 'b'), port: 7700 }];
for (const w of worlds) {
  await up(w, '--copy', 'pond-village', '--dir', w.dir, '--port', String(w.port));
  // its Soul comes in by itself some seconds after the start; stopped before that, it never could (client 0.6.39)
  for (let i = 0; (await run(join(w.dir, 'soul'), ['act', 'life:join', '--wait'])).phase !== 'done'; i++) { assert.ok(i < 5); await sleep(2000); }
  await down(w);
  if (w.name === 'without') for (const d of ['store', 'world/history']) rmSync(join(w.dir, d), { recursive: true });
}
for (const w of worlds) {
  await up(w, '--dir', w.dir);
  console.log(w.out);
  w.page = `http://127.0.0.1:${w.port}/w/pond-village/`;
  w.god = (...a) => run(join(w.dir, 'god'), a);
  w.souls = [(...a) => run(join(w.dir, 'soul'), a)];
  const text = readFileSync(join(w.dir, 'soul'), 'utf8');
  for (const k of [1, 2]) {
    const file = join(w.dir, `soul-${k}`), say = (...a) => run(file, a);
    writeFileSync(file, text.replaceAll(`${w.dir}/home/.souls`, `${w.dir}/home-${k}/.souls`), { mode: 0o700 });
    mkdirSync(join(w.dir, `home-${k}`));
    const { code } = await say('pair', w.page, '--name', `Wren ${k + 1}`);
    assert.ok((await fetch(new URL('/v1/pair/approve', w.page), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code, confirm: true, test_person: 'Ada' }) })).ok);
    const began = await say('start');
    assert.ok(began.started, JSON.stringify(began));
    appendFileSync(join(w.dir, 'pids'), `${began.pid}\n`);
    w.souls.push(say);
  }
  for (const s of w.souls) for (let i = 0; ; i++) {
    const a = await s('act', 'life:join', '--wait');
    if (a.phase === 'done') break;
    console.log(`life:join, try ${i}: ${JSON.stringify(a).slice(0, 900)}`);
    assert.ok(i < 5); await sleep(2000);
  }
  w.ground = (await w.god('describe')).nodes.find((n) => n.kind === 'eden:ground').id;
  w.bench = (await w.god('place', 'eden:bench', '--at', '-6,0,-4', '--in', w.ground, '--title', 'The moved bench')).names[1];
  assert.ok(w.bench);
  w.worldd = spawnSync('pgrep', ['-f', `worldd serve --dir ${w.dir}/world`], { encoding: 'utf8' }).stdout.trim().split('\n')[0];
  Object.assign(w, { acts: 0, done: 0, edits: 0 });
}

const until = Date.now() + minutes * 60_000, PLACES = ['bank-bench', 'mother-duck', 'lilypads', 'rowing-punt-1'];
/** One Soul's hour: walk, say something, walk on; the same in both worlds, by the same clock. */
async function live(w, say, k) {
  for (let i = 0; Date.now() < until; i++) {
    const next = Date.now() + 20_000, a = i % 4 === 3 ? await say('say', `round ${i} of ${k}`) : await say('act', PLACES[(i + k) % PLACES.length], '--wait');
    w.acts++; if (a.ok && (a.phase ?? 'done') === 'done') w.done++;
    await sleep(Math.max(0, Math.min(next, until) - Date.now()));
  }
}
async function build(w) {
  for (let i = 0; Date.now() < until; i++) {
    const next = Date.now() + 120_000;
    if ((await w.god('move', w.bench, '--at', `${-6 - (i % 5)},0,-4`)).ok) w.edits++;
    if (i % 8 === 4 && (await w.god('land', 'hill', '--at', `${60 + i},-60`, '--height', '6', '--radius', '20')).ok) w.edits++;
    await sleep(Math.max(0, Math.min(next, until) - Date.now()));
  }
}
const kb = (d) => (existsSync(d) ? Number(/^\d+/.exec(spawnSync('du', ['-sk', d], { encoding: 'utf8' }).stdout)?.[0]) : 0);
function sample(w, minute) {
  const h = JSON.parse(readFileSync(join(w.dir, 'world/health.json'), 'utf8')), [cpu, rss] = spawnSync('ps', ['-o', 'time=,rss=', '-p', w.worldd], { encoding: 'utf8' }).stdout.trim().split(/\s+/);
  const n = h.ticks.count, sum = n * h.ticks.mean_us, was = w.last ?? { n: 0, sum: 0 };
  w.last = { n, sum };
  const s = { minute, world: w.name, ticks: h.ticks, minute_mean_us: n > was.n ? Math.round((sum - was.sum) / (n - was.n)) : null, over_budget: h.over_budget, stalled: h.stalled, phases: h.phases, log_sync: h.parts?.['log.sync'], cpu, rss_kb: Number(rss),
    kb: { folder: kb(w.dir), store: kb(join(w.dir, 'store')), ...Object.fromEntries(['part', 'ckpt', 'h', 'stream-recovery'].map((d) => [`store/${d}`, kb(join(w.dir, 'store', d))])), history: kb(join(w.dir, 'world/history')), log: kb(join(w.dir, 'world/log')), world: kb(join(w.dir, 'world')), logs: kb(join(w.dir, 'logs')) }, acts: w.acts, done: w.done, edits: w.edits };
  appendFileSync(join(out, 'samples.jsonl'), `${JSON.stringify(s)}\n`);
  w.samples = [...(w.samples ?? []), s];
  console.log(`${minute} min, ${w.name}: step mean ${h.ticks.mean_us} us, p50 ${h.ticks.p50_us}, p99 ${h.ticks.p99_us}, max ${h.ticks.max_us}, over budget ${h.over_budget}; folder ${s.kb.folder} KB, store ${s.kb.store}, history ${s.kb.history}, log ${s.kb.log}; cpu ${cpu}, ${rss} KB; ${w.done}/${w.acts} acts, ${w.edits} edits`);
}
function summary() {
  const mb = (k) => (k / 1024).toFixed(1), row = (what, f) => `| ${what} | ${worlds.map((w) => f(w.samples.at(-1), w.samples[0])).join(' | ')} |`;
  writeFileSync(join(out, 'summary.md'), `After ${worlds[0].samples.at(-1).minute} minutes, three Souls in each world, side by side.\n\n| | ${worlds.map((w) => w.name).join(' | ')} |\n|---|---|---|\n${[
    row('step, mean us', (s) => s.ticks.mean_us), row('step, p50 us', (s) => s.ticks.p50_us), row('step, p99 us', (s) => s.ticks.p99_us), row('step, longest us', (s) => s.ticks.max_us), row('steps', (s) => s.ticks.count), row('steps over the budget', (s) => s.over_budget),
    row('processor time of worldd', (s) => s.cpu), row('memory of worldd, MB', (s) => mb(s.rss_kb)),
    ...['folder', 'store', 'store/part', 'store/ckpt', 'store/h', 'store/stream-recovery', 'history', 'log', 'world', 'logs'].map((d) => row(`${d}, MB (at the start)`, (s, first) => `${mb(s.kb[d])} (${mb(first.kb[d])})`)),
    row('acts done, of', (s) => `${s.done} of ${s.acts}`), row('edits', (s) => s.edits)].join('\n')}\n`);
}
const work = worlds.flatMap((w) => [build(w), ...w.souls.map((s, k) => live(w, s, k))]);
for (let minute = 0; minute <= minutes; minute++) {
  for (const w of worlds) sample(w, minute);
  summary();
  if (minute < minutes) await sleep(Math.max(0, until - (minutes - minute - 1) * 60_000 - Date.now()));
}
await Promise.all(work);
for (const w of worlds) await down(w);
const again = {};
await up(again, '--dir', worlds[0].dir);
appendFileSync(join(out, 'summary.md'), `\nThe next start says: ${/^folder +\S+ (.*)$/m.exec(again.out)?.[1]}\n`);
await down(again);
console.log(readFileSync(join(out, 'summary.md'), 'utf8'));
