import { readdirSync } from 'node:fs';
import path from 'node:path';

/** The page's and the packages' modules that keep to the engine core's rules (no host Math, no sun): what that core held when it was
 *  one folder. For the tests that read those files. */
const CORE = [
  ...['people/bodies', 'people/body', 'people/carry', 'people/social', 'people/runtime.ts', 'things/actions', 'things/activities', 'things/construction', 'things/games', 'things/items',
    'things/objects', 'things/vehicles', 'things/work', 'things/catalog', 'ground/spatial', 'light/env', 'replay/take'].map((p) => `apps/web/src/${p}`),
  ...['geom', 'occluders', 'plan', 'proving-ground', 'quality', 'samplers', 'shots', 'solve', 'track'].map((n) => `packages/camera/src/${n}.ts`),
  ...['action-profile', 'body-motion', 'hash', 'math', 'rng', 'spatial'].map((n) => `packages/protocol/src/${n}.ts`),
];

/** Their paths from the repository's root. */
export function coreModules(root: string): string[] {
  const files = CORE.flatMap((p) => p.endsWith('.ts') ? [p] : readdirSync(path.join(root, p), { recursive: true, encoding: 'utf8' }).map((f) => `${p}/${f.split(path.sep).join('/')}`));
  return files.filter((f) => /\.(ts|tsx|mts|js|mjs)$/.test(f) && !/\.test\.ts$/.test(f) && !f.endsWith('/core-modules.ts'));
}
