// TRIAL, never merged: pictures of the far road's ends, on a ground larger than the template's and on its own.  node pics.mjs <label>
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createRequire } from 'node:module';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
const { chromium } = createRequire(process.cwd() + '/apps/web/package.json')('@playwright/test');
const label = process.argv[2], OUT = join(process.env.LATE_OUT, label); mkdirSync(OUT, { recursive: true });
const t0 = Date.now(), say = (note, f = {}) => console.log('PICS ' + JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), label, note, ...f }));
const CAMS = [['west-high', '-2000,180,900', '-2080,0,530'], ['west-ground', '-1950,3,482', '-2176,0,552'], ['north-high', '-150,180,-550', '-290,0,-765'], ['north-ground', '-420,3,-664', '-207,0,-832'], ['west-join', '-1973,2,491', '-1987,0,497.5'], ['north-join', '-375,2,-695', '-363,0,-706.5']];
let bad = 0;
for (const [world, bounds] of [['large', [-2176, -800, 700, 2176]], ['own', null]]) {
  const dir = resolve(`.local/pics-${label}-${world}`); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
  const t = JSON.parse(readFileSync('worlds/templates/mars-bombay-beach.json', 'utf8')); if (bounds) for (const b of t.batches) for (const o of b.ops) if (o.op === 'expand') o.bounds = bounds;
  const template = join(dir, 'template.json'); writeFileSync(template, JSON.stringify(t)); let page, b;
  try {
    page = await startOldPage({ template, dir: join(dir, 'world'), pinnedArtifacts: true, timeoutMs: 900_000, log: () => {} }); say('world stands', { world });
    b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
    // the join from low down, nearer and nearer: two surfaces that fight for the same place show it from one place to the next
    if (world === 'large' && label === 'new') for (let k = 0; k < 26; k++) { const d = 44 - 1.6 * k, c = await b.newContext({ viewport: { width: 1280, height: 720 } }), p = await c.newPage(); await p.goto(`${page.page}?shot=1&eye=${(-1984 + 0.922 * d).toFixed(2)},1.5,${(496 - 0.388 * d).toFixed(2)}&at=-1988,0,497.7&hour=12:00&weather=clear`, { waitUntil: 'commit' }); await p.waitForFunction(() => window.__shotReady === true, null, { timeout: 240_000 }).catch(() => say('not settled', { k })); await p.waitForTimeout(1200); await p.screenshot({ path: join(OUT, `move-${String(k).padStart(2, '0')}.png`) }); await c.close(); }
    for (const [name, eye, at] of CAMS) for (const hour of world === 'large' ? ['12:00', '22:00'] : ['12:00']) {
      const c = await b.newContext({ viewport: { width: 960, height: 540 } }), p = await c.newPage(); await p.goto(`${page.page}?shot=1&eye=${eye}&at=${at}&hour=${hour}&weather=clear`, { waitUntil: 'commit' });
      await p.waitForFunction(() => window.__shotReady === true, null, { timeout: 240_000 }).catch(() => say('not settled', { name })); await p.waitForTimeout(4000);
      const f = await p.evaluate(() => { let g = null; window.__soulsEntity?.scene?.traverse?.((o) => { if (o.userData?.farLand) g = o.userData.farLand; }); return g; }).catch(() => null);
      await p.screenshot({ path: join(OUT, `${world}-${name}-${hour.slice(0, 2)}.png`), timeout: 120_000 }); say('pictured', { world, name, hour, far: f }); await c.close();
    }
  } catch (e) { bad = 1; say('failed', { world, why: String(e.stack ?? e).slice(0, 700) }); } finally { await b?.close().catch(() => {}); await page?.stop().catch(() => {}); }
}
process.exit(bad);
