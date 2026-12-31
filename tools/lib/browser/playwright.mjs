// Finds a Playwright package for a tool that draws with a browser: beside the tool, in apps/web, or in npx's own cache.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export function findPlaywright({ timeoutMs = 60_000 } = {}) { // first fetch of playwright-core (~10 MB) on a fresh or busy machine
  const here = (() => { try { return dirname(fileURLToPath(import.meta.url)); } catch { return process.cwd(); } })();
  const bases = [process.env.EDEN_GOD_PLAYWRIGHT_FROM, process.cwd(), here, resolve(here, '../..'), resolve(here, '../../..'), resolve(here, '../../../apps/web'), resolve(here, '../../apps/web'), resolve(here, '../apps/web')].filter(Boolean);
  for (const b of bases) {
    const pkg = existsSync(resolve(b, 'package.json')) ? resolve(b, 'package.json') : resolve(b, 'noop.js');
    for (const name of ['playwright-core', 'playwright', '@playwright/test']) {
      try { const m = createRequire(pkg)(name); if (m?.chromium) return m; } catch { /* next */ }
    }
  }
  // none installed: npx's own cache, fetched once (~10 MB, no browser; Google Chrome draws). The folder is remembered in
  // the environment, so a child process skips this.
  if (process.env.EDEN_GOD_NO_NPX) return null;
  try {
    const r = spawnSync('npx', ['-y', '-p', 'playwright-core@1', '-c', 'echo "$PATH"'], { encoding: 'utf8', timeout: Math.max(1, Math.min(60_000, timeoutMs)), killSignal: 'SIGKILL', stdio: ['ignore', 'pipe', 'pipe'] });
    const bin = (r.stdout ?? '').trim().split(':').find((d) => /[\\/]_npx[\\/][^\\/]+[\\/]node_modules[\\/]\.bin$/.test(d));
    if (bin) {
      const base = resolve(bin, '../..'), m = createRequire(resolve(base, 'noop.js'))('playwright-core');
      if (m?.chromium) { process.env.EDEN_GOD_PLAYWRIGHT_FROM = base; return m; }
    }
  } catch { /* no npx */ }
  return null;
}
