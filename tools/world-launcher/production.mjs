// Production mode for the world launcher (lane P3): what changes when the launcher serves
// sim.eden.art from eden2 instead of a laptop. Plain functions, no I/O beyond reading
// /proc/meminfo; launcher.mjs calls them.
//
//   - slugs never collide with the worlds the existing release serves (EXISTING_WORLDS);
//   - a cap on registered worlds; the running cap and the free-memory floor of a host's settings are taken as they are;
//   - either dev auth (staging on localhost only) or Clerk from the --auth-env file, which is only named here, never read.
import { existsSync, readFileSync } from 'node:fs';
import { freemem } from 'node:os';
import { isAbsolute } from 'node:path';

/**
 * World keys the existing release answers under /w/<key> on sim.eden.art (the laptop proxy
 * `tools/core/multiworld/proxy.mjs` KEYS, deleted, see git history, and the server's KNOWN_WORLD_KEYS). Caddy keeps
 * `/w/<key>*` for that release, so a launcher slug may neither equal nor start with one of them.
 */
export const EXISTING_WORLDS = Object.freeze(['eden', 'mars', 'littlemartians', 'toy']);

/**
 * Root paths already used by the site (proxy, app and launcher): a --base may not be one.
 * `/w` holds worlds; `/ops` the private overview; the rest app/static content, snapshots and redirects.
 */
export const TAKEN_PREFIXES = Object.freeze(['/w', '/l', '/assets', '/__sim', '/v1', '/mcp', '/ws', '/browser', '/modular', '/engine', '/models',
  '/history', '/2020', '/data', '/mars-assets', '/world-assets', '/lab', '/studio', '/buildings', '/skill.md', '/healthz', '/ops',
  '/docs', '/changelog', '/llms.txt', '/llms-full.txt', '/robots.txt', '/sitemap.xml']);   // #894/#896: the public site's own paths

/** True when a slug could be routed to the existing release by a `/w/<key>*` path glob. */
export const shadowsExisting = (slug) => EXISTING_WORLDS.some((k) => slug === k || slug.startsWith(k));

/** Free memory the kernel could hand out now, in MB (Linux MemAvailable; elsewhere os.freemem()). */
export function memAvailableMb() {
  try {
    const m = readFileSync('/proc/meminfo', 'utf8').match(/^MemAvailable:\s+(\d+)\s+kB/m);
    if (m) return Math.round(Number(m[1]) / 1024);
  } catch { /* not Linux */ }
  return Math.round(freemem() / 2 ** 20);
}

/**
 * Normalise and check the launcher's production settings. Throws with a reason a human can act on.
 * @param {{ devAuth?: boolean, publicOrigin?: string, authEnvFile?: string, maxWorlds?: number, maxRunning?: number,
 *           minFreeMb?: number, worldHeapMb?: number, range?: [number, number] }} cfg
 */
export function productionSettings(cfg, origin) {
  const devAuth = cfg.devAuth ?? !cfg.authEnvFile;
  const publicOrigin = (cfg.publicOrigin ?? origin).replace(/\/+$/, '');
  if (!/^https?:\/\/[^/]+$/.test(publicOrigin)) throw new Error(`launcher: public origin must be scheme://host[:port], got ${publicOrigin}`);
  if (devAuth && publicOrigin.startsWith('https://')) throw new Error('launcher: dev auth on a public https origin is refused (staging stays on localhost)');
  if (devAuth && cfg.authEnvFile) throw new Error('launcher: choose dev auth or an auth env file, not both');
  if (!devAuth && !cfg.authEnvFile) throw new Error('launcher: without dev auth an --auth-env file is required (the Clerk settings)');
  if (cfg.authEnvFile && (!isAbsolute(cfg.authEnvFile) || !existsSync(cfg.authEnvFile))) throw new Error(`launcher: auth env file must be an existing absolute path: ${cfg.authEnvFile}`);
  const range = cfg.range ?? [0, -1];
  const ports = range[1] - range[0] + 1;
  const maxRunning = cfg.maxRunning ?? ports;
  const maxWorlds = cfg.maxWorlds ?? 200;
  for (const [k, v] of Object.entries({ maxRunning, maxWorlds })) if (!Number.isInteger(v) || v < 1) throw new Error(`launcher: ${k} must be a positive integer`);
  if (cfg.worldsMemMb !== undefined && !(Number.isInteger(cfg.worldsMemMb) && cfg.worldsMemMb >= 0)) throw new Error('launcher: worldsMemMb must be a whole number of MB');
  if (ports > 0 && maxRunning > ports) throw new Error(`launcher: maxRunning ${maxRunning} exceeds the ${ports} child ports`);
  const base = (cfg.base ?? '').replace(/\/+$/, '');
  if (base && !/^\/[a-z][a-z0-9-]{0,31}$/.test(base)) throw new Error(`launcher: base must be one path segment like /worlds, got ${cfg.base}`);
  if (base && TAKEN_PREFIXES.includes(base)) throw new Error(`launcher: base ${base} belongs to the existing release`);
  return {
    base, devAuth, publicOrigin, authEnvFile: cfg.authEnvFile ?? null, maxWorlds, maxRunning,
    minFreeMb: cfg.minFreeMb ?? 0, worldHeapMb: cfg.worldHeapMb ?? 0, worldsMemMb: cfg.worldsMemMb ?? 0,   // #2233 A1: 0, no memory figure
  };
}
