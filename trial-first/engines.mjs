// #10888 with the published release: a world begun on 0.199's engine, gone on with on 0.200's, then given to older ones.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { appendFileSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { hookOnce } from '../tools/playtest/observer/new-engine/stream.mjs';
const [kits] = process.argv.slice(2), root = process.cwd(), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const say = (s) => { console.log(s); if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, s + '\n\n'); };
const engine = (kit) => ({ V2_BIN: join(kits, kit, 'bin/linux-x64'), V2_REPLICA_PKG: join(kits, kit, 'lib') });
const E199 = engine('2.50'), E200 = engine('2.51'), E197 = engine('2.48');
mkdirSync('/tmp/w', { recursive: true });
const dir = '/tmp/w/pond';
async function up(args, env) {
  const t0 = Date.now(), p = spawn('bash', ['v2/tools/dev/run.sh', ...args], { cwd: root, env: { ...process.env, ...env }, detached: true, stdio: ['ignore', 'pipe', 'pipe'] }), c = { p, out: '' };
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { c.out += d; });
  c.closed = new Promise((ok) => p.on('close', ok));
  while (!/^end /m.test(c.out) && p.exitCode === null) { assert.ok(Date.now() - t0 < 600_000, c.out); await sleep(200); }
  if (p.exitCode !== null) await c.closed;
  c.up = p.exitCode === null; c.s = ((Date.now() - t0) / 1000).toFixed(0); c.world = /^world (\S+)/m.exec(c.out)?.[1];
  console.log(c.out); return c;
}
const stop = async (c) => { process.kill(-c.p.pid, 'SIGINT'); await c.closed; };
const run = (who, ...words) => { const r = spawnSync(join(dir, who), words, { encoding: 'utf8', timeout: 120_000 }); try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { return { ok: false, said: r.stdout + r.stderr }; } };
let heard, seq = 0;
async function moment(c, ms) {
  if (!heard) { hookOnce(E200.V2_REPLICA_PKG); globalThis.self = { postMessage: (m) => heard(m) }; heard = () => {}; await import('../apps/web/src/v2-engine/history-worker.ts'); }
  const base = new URL(Object.values(JSON.parse(readFileSync(join(dir, 'routes.json'), 'utf8')).worlds)[0].history, c.world).href;
  const m = await new Promise((ok) => { heard = (m) => m.t !== 'ahead' && ok(m); globalThis.self.onmessage({ data: { base, seq: ++seq, at: ms * 1000, now: Date.now() * 1000 } }); });
  if (m.t !== 'seeked') return { why: m.message };
  const now = new Map(m.s.nodes.map((n) => [n.id, n]));
  for (const t of m.s.timeline.transitions.filter((t) => t.at <= ms * 1000)) { for (const n of t.nodes) now.set(n.id, n); for (const id of t.removed) now.delete(id); }
  return now;
}
const page = (id) => id.replace(/-(\d+)$/, '.$1'), metres = (n) => n?.pos.map((um) => um / 1e6);
const where = () => run('god', 'describe').nodes?.find((n) => n.id === bench)?.at;
const kinds = (c) => c.out.split('\n').filter((l) => /^(folder|kinds|time|run\.sh|before|engine)/.test(l) || /aside|back|engine/.test(l)).join('\n');

let c = await up(['--copy', 'pond-village', '--dir', dir, '--port', '7400'], E199);
assert.ok(c.up, 'begun on 0.199');
assert.equal(run('soul', 'act', 'life:join', '--wait').phase, 'done');
const its = run('soul', 'status').soul, ground = run('god', 'describe').nodes.find((n) => n.kind === 'eden:ground').id;
const bench = run('god', 'place', 'eden:bench', '--at', '-6,0,-4', '--in', ground).names[1];
await sleep(1500); const before = Date.now(); await sleep(1500);
assert.ok(run('god', 'move', bench, '--at', '-9,0,-4').ok); await sleep(70_000); await stop(c);
say(`RIGHT a world is begun on 0.199's programs, its Soul ${its ? 'in it' : 'MISSING'}, a bench built and moved`);

c = await up(['--dir', dir], E200);
assert.ok(c.up, 'opened by 0.200'); say('0.200 on it said:\n```\n' + kinds(c) + '\n```');
assert.deepEqual([run('soul', 'status').soul, where()], [its, [-9, 0, -4]]);
let was; for (const end = Date.now() + 30_000; !((was = await moment(c, before)) instanceof Map) && Date.now() < end;) await sleep(1000);
assert.ok(was instanceof Map, was.why); assert.deepEqual(metres(was.get(page(bench))), [-6, 0, -4]);
say(`RIGHT 0.200 opens it in ${c.s} s: the same Soul, the bench where it was left, and in its past where it stood before`);
assert.ok(run('god', 'move', bench, '--at', '-12,0,-4').ok); await sleep(3000); await stop(c);

for (const [name, env] of [['0.199', E199], ['0.197', E197]]) {
  c = await up(['--dir', dir], env);
  say(`${name} on it afterwards: ${c.up ? `OPENS in ${c.s} s, the bench at ${where()}` : `refused, exit ${c.p.exitCode}`}:\n\`\`\`\n${kinds(c).slice(-1800)}\n\`\`\``);
  if (c.up) await stop(c);
  else { const on = await up(['--dir', dir], E200); assert.deepEqual([on.up, where()], [true, [-12, 0, -4]], 'as it was'); say(`RIGHT refused by ${name}, the world is as it was: 0.200 goes on with it`); await stop(on); }
}
const back = (...n) => { const r = spawnSync('bash', ['v2/tools/dev/run.sh', '--dir', dir, '--back', ...n], { encoding: 'utf8', env: { ...process.env, ...E200 } }); return r.stdout + r.stderr; };
const list = back(); say('--back says:\n```\n' + list + '\n```');
const first = [...list.matchAll(/^  (\d+)  .*/gm)].map((m) => Number(m[1])).sort((a, b) => a - b)[0];
const put = back(String(first)); say('--back ' + first + ':\n```\n' + put + '\n```');
c = await up(['--dir', dir], E199);
assert.deepEqual([c.up, run('soul', 'status').soul, where()], [true, its, [-9, 0, -4]]); await stop(c);
say('RIGHT the world from before 0.200, put back, opens on 0.199: the bench where it was then');
