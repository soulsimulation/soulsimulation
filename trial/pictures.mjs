// TRIAL: the page of a local copy, twice: as it is now, and at noon. node pictures.mjs <page> <folder>
import { createRequire } from 'node:module';
import { join } from 'node:path';
const need = createRequire(new URL('../tools/world-launcher/package.json', import.meta.url)), { chromium } = need('playwright');
const [page, out] = process.argv.slice(2), browser = await chromium.launch({ args: ['--use-angle=metal', '--ignore-gpu-blocklist'] });
for (const [name, more] of [['now', ''], ['noon', '&hour=12:00']]) {
  const p = await browser.newPage({ viewport: { width: 1280, height: 800 } }), errors = []; p.on('pageerror', (e) => errors.push(e.message.slice(0, 160)));
  await p.goto(`${page}?shot&eye=14,9,24&at=0,1,0${more}`);
  const ready = await p.waitForFunction(() => window.__shotReady === true, null, { timeout: 90_000 }).then(() => true, () => false);
  await p.waitForTimeout(3000); await p.screenshot({ path: join(out, `${name}.png`) });
  console.log(name, JSON.stringify({ ready, errors, souls: await p.evaluate(() => window.__soulsEntity?.residents?.().length ?? null) })); await p.close();
}
await browser.close();
