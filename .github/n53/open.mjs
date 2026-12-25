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
  const page = await (await browser.newContext({ viewport: process.env.EDGE ? { width: 1000, height: 625 } : { width: 640, height: 400 }, deviceScaleFactor: 1, locale: 'en-US' })).newPage();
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
  // the land's own edge and the ground beyond it, on two sides: from above, by a walker's eye, and right over the edge
  if (process.env.EDGE) for (const n of ['e', 's']) {
    const [x0, z0, x1, z1] = await page.evaluate(() => window.__soulsEntity.layer.groundExtent()), edge = n === 'e' ? x1 : z1, along = Math.round((n === 'e' ? z0 + z1 : x0 + x1) / 2 - 90);
    // the page's own way of flying somewhere takes the view from the director
    say('taken', await page.evaluate(([e, a, n]) => { const [x, z] = n === 'e' ? [e - 40, a] : [a, e - 40], detail = { x, y: window.__soulsEntity.layer.groundAt(x, z) ?? 0, z, distance: 150, taken: false }; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail })); return detail.taken; }, [edge, along, n])); await sleep(8000);
    for (const [how, inside, up, ahead, o] of [['above', 120, 150, 0, 0], ['near', 14, 2.2, 60, 10], ['over', 4, 14, 6, 4]]) {
      const set = () => page.evaluate(([edge, along, n, inside, up, ahead, o]) => { const s = window.__soulsEntity, L = s.layer, P = (e, a) => n === 'e' ? [e, a] : [a, e], [x, z] = P(edge - inside, along), [tx, tz] = P(edge + o, along + ahead), y = L.groundAt(x, z) ?? 0;
        s.controls.maxDistance = 9000; s.controls.target.set(tx, L.groundAt(...P(edge - 1, along + ahead)) ?? y, tz); s.camera.position.set(x, y + up, z); s.camera.lookAt(s.controls.target); s.controls.update?.(); return [x, y + up, z].map(Math.round); }, [edge, along, n, inside, up, ahead, o]);
      await set(); await sleep(12_000); await set(); await sleep(3000); say('edge', n, how, JSON.stringify(await set())); await sleep(1500);
      await page.screenshot({ path: join(out, `${name}-edge-${n}-${how}.png`), timeout: 180_000 });
    }
  }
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
