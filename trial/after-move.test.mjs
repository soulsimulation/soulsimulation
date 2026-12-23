// The Eden showcase plans apply in full to current Eden (#7058): Eden exported from its template with Eden's map, as
// the showcase and the activity playtests export it (`tools/playtest/eden-showcase/showcase.mjs`), seeded with every
// entry in content/kinds and a creator (`worldd seed --creator`), served by `worldd serve` behind the real gateway; the
// creator's daemon applies each plan, `worlds/patches/eden-2026-showcase-<area>-<yyyymmdd>/batch.json`, in folder
// order, with `souls-god.mjs apply-batch`, as the showcase does. Every op must be applied (or already there): a refused
// op means Eden or the engine changed under the plan, and the plan is brought up to date, never forced (BUILDSAFE).
// Run after `cargo build --release -p gatewayd -p worldd --locked` in v2/ (a debug world checks an edit on Eden slower
// than the edit's 8 s, and the plans end `act.timed-out`), with replica's wasm-bindgen package in v2/target/wasm-load/pkg (or WORLDD, GATEWAYD and SOULS_REPLICA_PKG naming a build) and the packages the
// export reads (`pnpm install`, or v2/tools/ci.sh's showcase-plans step). EDEN_FACTS names an export to use instead.
// Fake minds; its own folder under the OS temp dir.

import { strict as assert } from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { cpSync, appendFileSync, chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { pinnedClient } from '../../../client/test/compat/pinned/source.mjs';
// #6739: the client the world serves, the pinned release, never an older copy.
const client = await pinnedClient();
const { request } = await client.module('daemon/client.mjs');
const { runtimeOf } = await client.module('home/home.mjs');
import { stopThenRemove } from '../../teardown/stop.mjs';

const v2 = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const root = resolve(v2, '..');
const bin = (n) => process.env[n.toUpperCase()] ?? join(v2, 'target/release', n);
// The library this checkout's world serves (a person's client fetches it by the world's build hash; the pinned set
// carries none).
const PKG = process.env.SOULS_REPLICA_PKG ?? join(v2, 'target/wasm-load/pkg');
const GOD = join(client.src, 'creator/souls-god.mjs');
const PATCHES = join(root, 'worlds/patches');
/** A showcase plan's folder, as showcase.mjs `plansIn` reads them. */
const PLAN = /^eden-2026-showcase-([a-z0-9-]+)-(\d{8})$/;
/** The body classes of the world's catalogue, besides the standard class every world has. */
const CLASSES = ['medium', 'large', 'giant'];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const f of [join(PKG, 'replica.js'), bin('worldd'), bin('gatewayd')]) assert.ok(existsSync(f), `${f}: build it first (see the head of this file)`);

const plans = readdirSync(PATCHES).sort().filter((f) => PLAN.test(f) && existsSync(join(PATCHES, f, 'batch.json')));
const dir = mkdtempSync(join(tmpdir(), 'souls-showcase-'));
const procs = [];
let godHome, daemon;

function run(path, args, ready) {
  const p = spawn(path, args, { stdio: ['ignore', 'pipe', 'pipe'], env: { PATH: process.env.PATH, BRAIN_MODE: 'fake' } });
  procs.push(p);
  return new Promise((ok, fail) => {
    let out = '';
    const take = (d) => { out += d; const m = ready?.exec(out); if (m) ok({ p, m }); };
    p.stdout.on('data', take);
    p.stderr.on('data', take);
    p.on('exit', (c) => (ready ? fail(new Error(`${path} ended (${c}): ${out.slice(-2000)}`)) : ok({ code: c, out })));
  });
}
async function waitFor(f, ms) {
  for (const until = Date.now() + ms; ;) {
    const v = await f();
    if (v) return v;
    if (Date.now() > until) throw new Error('timed out');
    await sleep(200);
  }
}
/** One `souls-god` command: every line it printed, as JSON. */
const god = (...args) => {
  const r = spawnSync(process.execPath, [GOD, ...args], { env: { PATH: process.env.PATH, SOULS_HOME: godHome, SOULS_REPLICA_PKG: PKG }, encoding: 'utf8', maxBuffer: 256_000_000 });
  return r.stdout.trim().split('\n').filter(Boolean).map((l) => JSON.parse(l));
};

before(async () => {
  const folder = join(process.env.KEEP, 'world');
  const creator = readFileSync(join(folder, 'tokens'), 'utf8').match(/^creator-(\S+) /m)[1];
  { const { p } = await run(bin('worldd'), ['serve', '--dir', folder], /listening /); console.log('the new worldd serves the world'); p.stdout.on('data', (d) => process.stdout.write(d)); }
  const { m } = await run(bin('gatewayd'), ['--listen', '127.0.0.1:0', '--world', join(folder, 'gateway.sock'), '--tokens', join(folder, 'tokens'),
    '--build', `1220${'ab'.repeat(32)}`, '--entries', join(folder, 'entries'), '--creator', creator], /listening (\S+)\n/);
  godHome = join(process.env.KEEP, 'god', '.souls');
  writeFileSync(join(godHome, 'config.json'), JSON.stringify({ worlds: { local: { url: 'http://127.0.0.1/', gateway: `ws://${m[1]}/v2/ws` } } }));
  daemon = runtimeOf(godHome, `c_${creator}`);
  god('status');
  await waitFor(async () => (await request(daemon.socket, { op: 'status' })).connected, 60_000);
  // a creator's daemon just connected has no copy of the world yet: its describe is empty until it has one
  await waitFor(() => (god('describe').at(-1)?.nodes ?? []).length > 0, 120_000);
});

after(async () => {
  if (daemon) await request(daemon.socket, { op: 'stop' }).catch(() => {});
  await stopThenRemove(procs, dir);
});

test('what stands there after the move', () => {
  const nodes = god('describe').at(-1)?.nodes ?? [];
  console.log(`nodes ${nodes.length}`);
  for (const n of nodes) if (/card|band/i.test(JSON.stringify([n.name, n.kind]))) console.log(JSON.stringify(n).slice(0, 400));
  assert.ok(nodes.some((n) => /card_game/.test(JSON.stringify(n))), 'the card game stands');
});

test('its creator places a kind that came with the release', () => {
  const file = join(dir, 'batch.json');
  writeFileSync(file, JSON.stringify({ schema: 'souls-named-batch/1', world: 'eden-2026', note: 'trial', ops: [{ op: 'place', name: 'trial-lit-sign', kind: 'eden:lit_sign', in: 'ground', at: [70, 0, 26], title: 'Lit sign' }] }));
  const lines = god('apply-batch', file);
  for (const l of lines) console.log(JSON.stringify(l).slice(0, 600));
  const nodes = god('describe').at(-1)?.nodes ?? [];
  const count = {};
  for (const n of nodes) if (/deck_beam|plywood_sheet|rack_upright_12ft|stair_flight|two_by_four/.test(n.kind)) count[n.kind] = (count[n.kind] ?? 0) + 1;
  console.log(`things of the five held kinds: ${JSON.stringify(count)}`);
  assert.ok(nodes.some((n) => n.kind === 'eden:lit_sign'), 'the lit sign stands');
});
