// export-of.mjs <facts> <name>: a throwaway world from facts, its creator's export of it, and the world stopped again.
import { resolve, join } from 'node:path'; import { copyFileSync } from 'node:fs';
import { startWorld, stopWorld, creatorOf, health, short, env } from './lib.mjs';
const [facts, name] = process.argv.slice(2), dir = join(import.meta.dirname, 'w', name), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a);
let world; try { world = await startWorld({ facts: resolve(facts), dir, env, readyMs: 600_000 }); say('ready', world.base);
  const c = await creatorOf(world, join(dir, 'seats')); say('creator', c.id);
  let a; for (let k = 0; k < 30; k++) { a = await c.call({ op: 'export', file: join(import.meta.dirname, 'w', `${name}.world.json`) }); if (a.ok) break; await new Promise((r) => setTimeout(r, 2000)); } say('export', short(a));
  say('health', short(health(world), 3000)); await c.call({ op: 'stop' }).catch(() => {});
} catch (e) { say('ENDS', String(e.stack ?? e).slice(0, 1500)); process.exitCode = 1; } finally { if (world) await stopWorld(world); say('stopped'); process.exit(process.exitCode ?? 0); }
