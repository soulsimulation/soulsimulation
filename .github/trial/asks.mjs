// TRIAL, never merged (#4932): how long the world takes to say yes to a drive in the town (asked until accepted, by the world's own
// hours in the receipt), with the streets marked as roads (MARKS=both) and as main has them (MARKS=none). One Soul, one car.
//   OUT, CLIENT, V2_BIN, V2_REPLICA_PKG, MARKS
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startWorld, stopWorld } from '../../tools/playtest/arena/new-engine/world.mjs';
import { worldOf } from '../../tools/launch-video/scene.mjs';

const dir = resolve(process.env.OUT), MARKS = process.env.MARKS; rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), r1 = (v) => +v.toFixed(1), REPO = resolve(import.meta.dirname, '../..');
const say = (what, facts = {}) => console.log(JSON.stringify({ at: r1((Date.now() - t0) / 1000), marks: MARKS, what, ...facts }));
const town = JSON.parse(readFileSync(join(REPO, 'worlds/templates/mars-bombay-beach.json'), 'utf8'));
if (MARKS === 'both') for (const b of town.batches) for (const o of b.ops) if (o.op === 'place' && ['core/street@1', 'core/road@1'].includes(o.def) && (o.name === 'highway-111' || o.about?.kind === 'street')) o.params = { ...o.params, drive: 'both' };
writeFileSync(join(dir, 'template.json'), JSON.stringify(town));
const world = { template: join(dir, 'template.json'), map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }], add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: [-93.5, 29], r: +(178 * Math.PI / 180).toFixed(4) }] };
const seat = {};
const last = (s) => { for (const l of String(s).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };
let w, over = false;
const cli = (k, words, onText) => new Promise((ok) => {
  const p = spawn(process.execPath, [join(seat[k].souls, 'soul.mjs'), ...words], { cwd: seat[k].home, env: seat[k].env, stdio: ['ignore', 'pipe', 'pipe'] }); let out = '';
  const t = setTimeout(() => p.kill('SIGKILL'), 130_000);
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { out += d; onText?.(out); });
  p.on('close', (c) => { clearTimeout(t); ok({ code: c, out }); });
});
/** One command of a Soul, its words and the client's whole answer kept in <name>.jsonl. */
const run = async (k, ...words) => { const t = Date.now(), r = await cli(k, words), a = last(r.out) ?? { ok: false, raw: r.out.slice(-600) }; writeFileSync(join(dir, `${k}.jsonl`), JSON.stringify({ at: r1((t - t0) / 1000), ms: Date.now() - t, words, code: r.code, out: r.out.slice(0, 6000) }) + '\n', { flag: 'a' }); return a; };
async function pair(k) {
  const home = join(dir, 'homes', k), souls = join(home, '.souls'); mkdirSync(souls, { recursive: true });
  copyFileSync(join(w.dir, 'client/soul.mjs'), join(souls, 'soul.mjs'));
  seat[k] = { home, souls, env: { PATH: process.env.PATH, HOME: home, LANG: 'C.UTF-8', BRAIN_MODE: 'fake' } };
  let asked = null;
  const r = await cli(k, ['pair', w.page, '--name', k, '--wait'], (s) => {
    const m = /\bcode"?\W{1,4}([A-Z0-9]{4}-[A-Z0-9]{4})\b/.exec(s); if (!m || asked) return; asked = m[1];
    fetch(new URL('/v1/pair/approve', w.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked, confirm: true, test_person: 'owner', name: k }) }).then((x) => say('approved', { name: k, status: x.status }));
  });
  if (r.code !== 0) throw Error(`${k} did not pair (${r.code}): ${r.out.slice(-600)}`);
  const s = await cli(k, ['status']); seat[k].body = /"body"\s*:\s*"([^"]+)"/.exec(s.out)?.[1] ?? null;
  say('paired', { name: k, body: seat[k].body, client: /"(?:client|version)"\s*:\s*"([^"]+)"/.exec(s.out)?.[1] ?? null });
}

let bad = 0;
const stopAll = async () => { if (seat.Ada) await cli('Ada', ['quit']).catch(() => {}); if (w) await stopWorld(w).catch(() => {}); };
setTimeout(async () => { say('TIME IS UP'); await Promise.race([stopAll(), sleep(20_000)]); process.exit(1); }, 22 * 60_000);
for (const sig of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(sig, async () => { await Promise.race([stopAll(), sleep(20_000)]); process.exit(1); });
try {
  const { facts } = worldOf(world, dir); w = await startWorld({ facts, dir: join(dir, 'world') }); cpSync(resolve(process.env.CLIENT), join(w.dir, 'client'), { recursive: true });
  await pair('Ada'); const id = (await run('Ada', 'find', 'open car')).found?.find((r) => /open.car/.test(`${r.kind} ${r.name}`))?.id;
  for (let n = 0; n < 5; n++) { const a = await run('Ada', 'act', `ride:${id}`, '--wait'); if (a.phase === 'done') break; say('not in yet', { a: JSON.stringify(a).slice(0, 300) }); await sleep(1000); if (n === 4) throw Error('not at the wheel'); }
  for (const [to, whole] of [['-1472,1127.5', true], ['the pier', true], ['-1472,1127.5', true], ['the pier', false], ['-93.5,29', false], ['the inn', false]]) {
    const a = await run('Ada', 'act', `drive:${to}`); if (!a.sequence) { say('refused', { to, a: JSON.stringify(a).slice(0, 400) }); continue; }
    let r = null; for (const end = Date.now() + 40_000; Date.now() < end; await sleep(500)) { r = (await run('Ada', 'receipt', String(a.sequence))).receipt; if (r?.answers?.length) break; }
    const yes = r?.answers?.[0], ms = yes ? Date.parse(yes.at) - Date.parse(r.sentAt) : null; say('ASKED', { to, from: whole ? 'standing' : 'standing or under way', metres: a.drive?.metres, about_s: a.drive?.about_s, first: yes?.answer, saidAfterS: ms === null ? null : r1(ms / 1000) });
    if (whole) for (const end = Date.now() + 700_000; Date.now() < end; ) { const e = await run('Ada', 'receipt', String(a.sequence), '--wait'); if (e.phase !== 'running') { say('ended', { to, phase: e.phase, reason: e.reason }); break; } }
    else { await sleep(4000); await run('Ada', 'act', `carrier:stop:${id}`, '--wait'); await sleep(8000); }
  }
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).slice(0, 1200) }); }
await stopAll(); process.exit(bad);
