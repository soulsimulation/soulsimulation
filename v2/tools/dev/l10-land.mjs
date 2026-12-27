// Trial, never merged (#11240): places of the land set down by hand at a point: what boxes they have in the world, and whether a Soul walks to their middle.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
const [client, port] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', 'empty', '--port', port, '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
process.on('exit', () => { if (p.exitCode === null) p.kill('SIGTERM'); });
let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
const dir = /^soul {2}(\S+)\/soul look/m.exec(said)[1], last = (r) => { try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { return { raw: (r.stdout + r.stderr).slice(-600) }; } };
const run = (w) => (...a) => last(spawnSync(join(dir, w), a, { encoding: 'utf8', timeout: 120_000, maxBuffer: 1 << 28 })), soul = run('soul'), god = run('god'), short = (a, n = 500) => JSON.stringify(a)?.slice(0, n);
const at = () => god('describe').nodes.find((n) => n.kind.split('@')[0] === 'souls:body').at.map(Number), ground = god('describe').nodes.find((n) => /ground/.test(n.kind)).id;
for (const [kind, x, z] of [['eden:woodland', 40, 0], ['eden:rock_field', -40, 0], ['eden:football_pitch', 0, 50], ['eden:pond', 0, -50], ['eden:deck', 60, 40], ['eden:bridge', -60, 40], ['eden:hill', 45, 45]]) {
  soul('walk', '1,0', '--wait'); const r = god('place', kind, '--in', ground, '--at', `${x},0,${z}`); await sleep(800);
  const id = Object.values(r.names ?? {})[0], d = id ? god('describe', id) : null;
  const w = soul('walk', `${x},${z}`, '--wait'); await sleep(400); const a = at(), off = Math.hypot(a[0] - x, a[2] - z);
  console.log(`LAND ${kind}: placed ${short([r.ok, r.code, r.detail], 300)}; ${off < 1 ? 'WALKED to its middle' : `NOT there, ${off.toFixed(1)} m off`} ${short([w.ok, w.code, w.detail], 260)}`); console.log(`LAND ${kind} fields ${short(d?.fields ?? d, 700)}`);
  if (r.ok) god('undo');
}
p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); process.exit(0);
