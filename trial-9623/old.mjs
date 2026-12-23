// The world of an older release, served by its own kit, with a kind and things its creator made: exported to $2.
import { spawn, spawnSync } from 'node:child_process';
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const [old, out, port = '7700'] = process.argv.slice(2), dir = join(out, 'world'), home = join(out, 'home'); mkdirSync(home, { recursive: true });
const p = spawn('bash', [join(old, 'v2/tools/dev/run.sh'), '--port', port, '--dir', dir, '--facts', join(old, 'worlds/templates/pond-village/facts.json')], { stdio: ['ignore', 'pipe', 'inherit'] });
let said = ''; p.stdout.on('data', (d) => { said += d; process.stdout.write(d); });
process.on('exit', () => p.kill('SIGTERM'));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (let k = 0; !/^ready /m.test(said); k++) { if (k > 600 || p.exitCode !== null) throw new Error('not up'); await sleep(500); }
const world = /(http\S+\/w\/\S+?\/)/.exec(said)[1];
writeFileSync(join(home, 'soul.mjs'), Buffer.from(await (await fetch(new URL('soul.mjs', world))).arrayBuffer()));
const cli = (...a) => { const r = spawnSync(process.execPath, [join(home, 'soul.mjs'), ...a], { encoding: 'utf8', cwd: home, timeout: 200_000, env: { PATH: process.env.PATH, HOME: home, SOULS_HOME: join(home, '.souls'), SOULS_REPLICA_PKG: process.env.V2_REPLICA_PKG, BRAIN_MODE: 'fake' } });
  console.log('$', a.join(' ').slice(0, 200)); console.log((r.stdout + r.stderr).slice(-700)); for (const l of r.stdout.trim().split('\n').reverse()) try { return JSON.parse(l); } catch {} return {}; };
const asked = cli('god', 'pair', world, '--creator', `creator-${readFileSync(join(dir, 'creator'), 'utf8').trim()}`);
await fetch(new URL('/v1/pair/approve', world), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
cli('god', 'start'); for (let k = 0; k < 240 && !cli('god', 'status').connected; k++) await sleep(500);
for (const c of JSON.parse(readFileSync(new URL('made.json', import.meta.url)))) cli(...c);
await sleep(1000);
const did = cli('god', 'export', join(out, 'old.souls.json')); cli('god', 'quit');
process.exit(did.ok ? 0 : 1);
