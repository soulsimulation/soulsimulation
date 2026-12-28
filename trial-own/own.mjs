// #10888: a world begun with the published release 0.201, with a kind, a rule and a past of its own, opened by this checkout's
// engine; then a rule that cannot go on, one that 0.201 does not know, and the way back. Trial, never merged.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { appendFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const [old] = process.argv.slice(2), root = process.cwd(), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const say = (s) => { console.log(s); if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, s + '\n\n'); };
const code = (s) => '```\n' + s.trim() + '\n```';
mkdirSync('/tmp/w', { recursive: true });
const dir = '/tmp/w/pond', json = (f) => JSON.parse(readFileSync(join(dir, f), 'utf8'));
async function up(cwd, args, env = {}) {
  const t0 = Date.now(), p = spawn('bash', ['v2/tools/dev/run.sh', ...args], { cwd, env: { ...process.env, ...env }, detached: true, stdio: ['ignore', 'pipe', 'pipe'] }), c = { p, out: '' };
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { c.out += d; });
  c.closed = new Promise((ok) => p.on('close', ok));
  while (!/^end /m.test(c.out) && p.exitCode === null) { assert.ok(Date.now() - t0 < 1_800_000, c.out); await sleep(200); }
  if (p.exitCode !== null) await c.closed;
  c.up = p.exitCode === null; c.s = ((Date.now() - t0) / 1000).toFixed(0); c.world = /^world (\S+)/m.exec(c.out)?.[1];
  console.log(`---- run.sh ${args.join(' ')} (${cwd === old ? 'the checkout of 0.201' : 'this one'}), ${c.s} s\n${c.out}`); return c;
}
const stop = async (c) => { process.kill(-c.p.pid, 'SIGINT'); await c.closed; };
const run = (who, ...words) => { const r = spawnSync(join(dir, who), words, { encoding: 'utf8', timeout: 180_000 }); try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { return { ok: false, said: (r.stdout + r.stderr).trim(), status: r.status }; } };
let heard, seq = 0;
async function moment(c, ms) {
  if (!heard) { const { hookOnce } = await import('../tools/playtest/observer/new-engine/stream.mjs'); hookOnce(json('stays').engine.pkg); globalThis.self = { postMessage: (m) => heard(m) }; heard = () => {}; await import('../apps/web/src/v2-engine/history-worker.ts'); }
  const base = new URL(Object.values(json('routes.json').worlds)[0].history, c.world).href;
  const m = await new Promise((ok) => { heard = (m) => m.t !== 'ahead' && ok(m); globalThis.self.onmessage({ data: { base, seq: ++seq, at: ms * 1000, now: Date.now() * 1000 } }); });
  if (m.t !== 'seeked') return { why: m.message };
  const now = new Map(m.s.nodes.map((n) => [n.id, n]));
  for (const t of m.s.timeline.transitions.filter((t) => t.at <= ms * 1000)) { for (const n of t.nodes) now.set(n.id, n); for (const id of t.removed) now.delete(id); }
  return now;
}
const page = (id) => id.replace(/-(\d+)$/, '.$1'), metres = (n) => n?.pos.map((um) => um / 1e6);
const node = (id) => run('god', 'describe').nodes?.find((n) => n.id === id), where = (id) => node(id)?.at;
const told = (c) => c.out.split('\n').filter((l) => /^(engine|folder|kinds|rule|time|run\.sh: (the|your|kit|a ))/.test(l) || /cannot open|go on|as it was/.test(l)).join('\n');
const rules = (c) => c.out.split('\n').filter((l) => /^rule  (?!\S+\/rule on )/.test(l));   // not the hint how to switch one on
const state = async () => { const w = join(json('stays').engine.bin, 'worldd'); await sleep(4000); const r = spawnSync(w, ['addon', '--dir', join(dir, 'world'), '--state'], { encoding: 'utf8' }); return (r.stdout + r.stderr).trim(); };

// ---- 1. begun with 0.201
let c = await up(old, ['--copy', 'pond-village', '--dir', dir, '--port', '7400']);
assert.ok(c.up, 'begun on 0.201');
assert.equal(run('soul', 'act', 'life:join', '--wait').phase, 'done');
const its = run('soul', 'status').soul, ground = run('god', 'describe').nodes.find((n) => n.kind === 'eden:ground').id;
writeFileSync('/tmp/w/kit.json', JSON.stringify({ name: 'birdbath', box: [1, 1.2, 1], shapes: [{ kind: 'cyl', at: [0, 0.4, 0], r: 0.18, h: 0.8, material: 'stone' }] }));
const made = run('god', 'define-kit', '/tmp/w/kit.json', '--ns', 'garden'); assert.ok(made.ok, JSON.stringify(made));
const bath = run('god', 'place', 'garden:birdbath', '--in', ground, '--at', '-6,0,-8', '--title', 'The old birdbath'); assert.ok(bath.ok, JSON.stringify(bath));
const bathId = Object.values(bath.names)[0], bench = run('god', 'place', 'eden:bench', '--at', '-6,0,-4', '--in', ground).names[1];
await sleep(1500); const before = Date.now(); await sleep(1500);
assert.ok(run('god', 'move', bench, '--at', '-9,0,-4').ok);
const { bin: bin201, pkg: pkg201, name: name201 } = json('stays').engine;
const r = spawnSync(join(bin201, 'worldd'), ['addon', '--dir', join(dir, 'world'), '--weather', join(old, 'v2/addons/evening-rain/evening_rain.wasm')], { encoding: 'utf8' });
assert.equal(r.status, 0, r.stderr); console.log(r.stdout);
process.kill(json('run').pid, 'SIGUSR1');
for (const end = Date.now() + 60_000; !/^restarted worldd/m.test(c.out); await sleep(200)) assert.ok(Date.now() < end, c.out.slice(-800));
const was201 = await state(); assert.match(was201, /^weather: evening_rain, used since/); await sleep(70_000); await stop(c);
say(`RIGHT begun with 0.201 (${name201}): a Soul, a bench moved, a birdbath of its creator's own kind, and the weather by its own rule: \`${was201}\``);

// ---- 2. this engine on it
c = await up(root, ['--dir', dir]); assert.ok(c.up, 'opened by this engine'); say('This engine on it said:\n' + code(told(c)));
assert.deepEqual([run('soul', 'status').soul, where(bench), node(bathId)?.kind.split('@')[0]], [its, [-9, 0, -4], 'garden:birdbath']);
assert.deepEqual(run('soul', 'find', 'birdbath').found?.map((f) => [f.name, f.kind]), [['The old birdbath', 'garden:birdbath']]);
const second = run('god', 'place', 'garden:birdbath', '--in', ground, '--at', '-3,0,-11'); assert.ok(second.ok, JSON.stringify(second));
let was; for (const end = Date.now() + 60_000; !((was = await moment(c, before)) instanceof Map) && Date.now() < end;) await sleep(1000);
assert.ok(was instanceof Map, was.why); assert.deepEqual(metres(was.get(page(bench))), [-6, 0, -4]); assert.ok(was.has(page(bathId)));
assert.deepEqual(rules(c), ['rule  evening_rain makes the weather']);
say(`RIGHT it opens (${c.s} s, this checkout's engine built in it): the same Soul, the bench where it was left and in the past where it stood before, the creator's own kind there and to be used again, and the start says its rule counts`);
await stop(c);

// ---- 3. a rule that cannot go on
const file = join(dir, 'world/addons', readdirSync(join(dir, 'world/addons'))[0]), bytes = readFileSync(file);
writeFileSync(file, bytes.subarray(0, 100));
c = await up(root, ['--dir', dir]); assert.ok(c.up, 'a broken rule does not keep its world shut'); say('With the rule\'s file broken the start says:\n' + code(rules(c).join('\n')));
assert.equal(rules(c).length, 1); assert.match(rules(c)[0], /^rule  evening_rain: skipped since .*, because .*; the world's own weather instead\. Mend it and switch it on again, or \S+\/rule off weather\. The world as it was before another engine ran it is kept too: \S+run\.sh --dir \S+ --back$/);
assert.deepEqual(where(bench), [-9, 0, -4]);
let on = run('rule', 'on', 'evening-rain'); say('`rule on evening-rain` then says:\n' + code(on.said)); assert.equal(on.status, 0);
on = run('rule', 'on', 'rain-hurry'); say('and `rule on rain-hurry`:\n' + code(on.said)); assert.equal(on.status, 0);
await stop(c);
c = await up(root, ['--dir', dir]); assert.deepEqual(rules(c), ['rule  evening_rain makes the weather', 'rule  rain_hurry sets how fast Souls go']);
say('RIGHT the world opens with a broken rule, says which, why and what to do; mended with one command, and both rules count at the next start');
await stop(c);

// ---- 4. the older engine on it afterwards
c = await up(root, ['--dir', dir], { V2_BIN: bin201, V2_REPLICA_PKG: pkg201 });
say(`0.201's programs on it afterwards: ${c.up ? `open it in ${c.s} s, the bench at ${where(bench)}` : `refused, exit ${c.p.exitCode}`}:\n` + code(told(c).slice(-2500)));
if (c.up) { say('its own word on the rules: `' + await state() + '`'); await stop(c); }
const back = (...n) => { const r = spawnSync('bash', ['v2/tools/dev/run.sh', '--dir', dir, '--back', ...n], { cwd: root, encoding: 'utf8' }); return r.stdout + r.stderr; };
const list = back(); say('--back says:\n' + code(list));
const first = [...list.matchAll(/^  (\d+)  .*/gm)].map((m) => Number(m[1])).sort((a, b) => a - b)[0];
say(`--back ${first}:\n` + code(back(String(first))));
c = await up(old, ['--dir', dir]); assert.ok(c.up, 'the old copy opens with the old release');
assert.deepEqual([run('soul', 'status').soul, where(bench), node(bathId)?.kind.split('@')[0]], [its, [-9, 0, -4], 'garden:birdbath']);
const again = await state(); assert.match(again, /^weather: evening_rain, used since/); await stop(c);
say(`RIGHT the world from before, put back, opens with the release 0.201 itself, as it was then: \`${again}\``);
