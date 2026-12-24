// Local worlds for the trial: a world from facts, its creator's seat, test Souls (fake minds), the client 0.6.37.
import { mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { spawn } from 'node:child_process';
const here = import.meta.dirname, root = process.env.ROOT ?? resolve(here, '../..');
const engine = process.env.ENGINE ?? join(import.meta.dirname, 'engine');
export const PKG = process.env.V2_REPLICA_PKG ?? (existsSync(join(engine, 'pkg')) ? join(engine, 'pkg') : join(engine, 'lib'));
mkdirSync(join(here, 'home'), { recursive: true });
process.env.HOME = join(here, 'home'); process.env.BRAIN_MODE = 'fake'; process.env.SOULS_REPLICA_PKG = PKG;
export const { startWorld, stopWorld } = await import(join(root, 'tools/playtest/arena/new-engine/world.mjs'));
export const seat = await import(join(root, 'tools/playtest/arena/new-engine/seat.mjs'));
export const env = { V2_BIN: process.env.V2_BIN ?? join(engine, 'bin'), V2_REPLICA_PKG: PKG, ...(process.env.WEB ? { V2_WEB: process.env.WEB } : {}) };
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export const client = await seat.seatClient();
export const daemon = await import(join(client.src, 'daemon/client.mjs'));
export const node = (args, { env, cwd, ms = 120_000, onText } = {}) => new Promise((ok) => { const p = spawn(process.execPath, args, { cwd, env, stdio: ['ignore', 'pipe', 'pipe'] }); let out = '', err = ''; const t = setTimeout(() => p.kill('SIGKILL'), ms); p.stdout.on('data', (d) => { out += d; onText?.(out); }); p.stderr.on('data', (d) => { err += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, out, err }); }); });
const creators = [];
/** Stops the clients of the creators this program paired. */
export const stopCreators = async () => { for (const c of creators) await daemon.stopSoul(c.home, c.id).catch(() => null); };
/** The world's creator, paired once in `dir`/god: { id, home, god(...words), call(req, ms) }. */
export async function creatorOf(world, dir) {
  const folder = join(dir, 'god'), home = join(folder, '.souls'), kept = join(folder, 'id.txt'); mkdirSync(folder, { recursive: true });
  const e = seat.seatEnv(home, PKG); let id = existsSync(kept) ? readFileSync(kept, 'utf8') : null;
  if (!id) {
    const grant = `creator-${readFileSync(join(world.dir, 'creator'), 'utf8').trim()}`, person = existsSync(join(world.dir, 'creator-name')) ? readFileSync(join(world.dir, 'creator-name'), 'utf8').trim() : 'Ada';
    let asked = null; const asking = node([client.pair, ...seat.pairArgs(world, 'creator'), '--creator', grant], { cwd: folder, env: e, onText: (t) => { asked ??= t.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve') ?? null; } });
    for (let k = 0; k < 600 && !asked; k++) await sleep(100);
    if (!asked) throw new Error(`the creator got no code: ${JSON.stringify(await asking).slice(0, 600)}`);
    const yes = await fetch(new URL('/v1/pair/approve', world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: person }) });
    const done = seat.lastJson((await asking).out); if (!yes.ok || !done?.ok) throw new Error(`the creator was not paired: ${yes.status} ${JSON.stringify(done)}`);
    id = done.soul; writeFileSync(kept, id);
  }
  const god = async (...words) => { const r = await node([client.god, ...words], { cwd: folder, env: e, ms: 600_000 }); return seat.lastJson(r.out) ?? { ok: false, raw: (r.out + r.err).slice(-900) }; };
  creators.push({ home, id }); return { id, home, god, call: (req, ms = 300_000) => daemon.call(home, id, req, { pkg: PKG, ms }) };
}
export const health = (world) => { try { return JSON.parse(readFileSync(join(world.dir, 'world/health.json'), 'utf8')); } catch { return null; } };
export const short = (o, k = 500) => JSON.stringify(o ?? null).slice(0, k);
