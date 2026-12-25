// Trial, never merged: opens one local test world (fake minds, nobody in it) in a browser and says what went wrong.
//   ROOT=<checkout> node open.mjs <template name> <out folder>
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const root = resolve(process.env.ROOT), at = (p) => import(pathToFileURL(join(root, p)).href), [name, folder] = process.argv.slice(2), out = resolve(folder);
const { startOldPage } = await at('tools/playtest/arena/new-engine/old-page.mjs'), { resolvePlaywright, launchArgs } = await at('tools/playtest/lib/platform.mjs'), { waitLive } = await at('tools/first-day/page.mjs');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(7), name, ...a);
mkdirSync(join(out, name), { recursive: true });
const wrong = [], missing = []; let code = 0, world = null, browser = null;
try {
  world = await startOldPage({ template: join(root, `worlds/templates/${name}.json`), dir: join(out, name, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 900_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 200)); } });
  say('world stands');
  const { args } = launchArgs({ gpu: 'swiftshader' });
  browser = await resolvePlaywright().chromium.launch({ headless: true, args: [...args, '--disable-dev-shm-usage', '--ignore-gpu-blocklist'], timeout: 120_000 });
  const page = await (await browser.newContext({ viewport: { width: 640, height: 400 }, deviceScaleFactor: 1, locale: 'en-US' })).newPage();
  page.on('pageerror', (e) => wrong.push(String(e.stack ?? e).slice(0, 600)));
  page.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) wrong.push(`console: ${m.text().slice(0, 400)}`); });
  page.on('response', (r) => { if (r.status() >= 400) missing.push(`${r.status()} ${new URL(r.url()).pathname}`); });
  await page.goto(world.page, { timeout: 180_000 });
  const live = await waitLive(page, 600); say('live after', live, 's'); if (live === null) wrong.push('not live after 600 s');
  await page.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 600_000 });
  const state = () => page.evaluate(() => { const s = window.__soulsEntity, L = s.layer; let shown = 0; for (const d of L.drawn.values()) if (d.inst ? d.shown !== false : d.obj?.visible) shown++; return { things: L.model.entities.size, drawn: L.drawn.size, shown, draws: s.renderer.info.render.calls, error: L.stats?.lastError ?? null, parts: window.__soulsV2?.parts }; });
  let s = await state(); for (let i = 0, was = -1; i < 40 && s.drawn !== was; i++) { was = s.drawn; await sleep(10_000); s = await state(); }
  await sleep(20_000); s = await state();
  await page.screenshot({ path: join(out, `${name}.png`), timeout: 180_000 });
  if (await page.getByText('Something went wrong').count()) wrong.push('the page says that something went wrong');
  if (!(s.shown > 0)) wrong.push('nothing drawn');
  if (s.error) wrong.push(`the layer's last error: ${s.error}`);
  say(JSON.stringify(s));
} catch (e) { wrong.push(`FAILED ${String(e.stack ?? e).slice(0, 1200)}`); }
for (const w of wrong) say('WRONG', w);
say('not found', missing.length, [...new Set(missing.map((m) => m.replace(/[0-9a-f]{16,}[^/]*/g, '*')))].slice(0, 6).join(' | '));
say(wrong.length ? 'NOT RIGHT' : 'opened, no page error'); code = wrong.length ? 1 : 0;
writeFileSync(join(out, `${name}.json`), JSON.stringify({ wrong, missing }, null, 1));
await Promise.race([browser?.close().catch(() => {}), sleep(20_000)]); await Promise.race([world?.stop?.().catch(() => {}), sleep(40_000)]);
process.exit(code);
