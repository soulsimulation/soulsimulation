// Trial, never merged (#11019): does the time panel say "could not be loaded" of a moment that is on the screen?
// node again.mjs <visits> <out> <name=built page> ...   The live page of a public world, signed out, reads only; the built page's files take the place of its own in this browser alone.
import { createRequire } from 'node:module'; import { mkdirSync, readdirSync, writeFileSync } from 'node:fs'; import { extname, join, resolve } from 'node:path'; import { setTimeout as sleep } from 'node:timers/promises';
const { chromium } = createRequire(resolve('after/apps/web/package.json'))('@playwright/test');
const [visits, out, ...arms] = process.argv.slice(2), rows = []; mkdirSync(out, { recursive: true });
const TYPE = { '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.png': 'image/png', '.wasm': 'application/wasm', '.woff2': 'font/woff2' };
for (let v = 0; v < +visits; v++) for (const arm of v % 2 ? [...arms].reverse() : arms) {
  const [name, DIST] = arm.split('='), files = new Set(readdirSync(join(DIST, 'assets'))), stem = (x) => x.replace(/-[\w-]{8}(\.\w+)$/, '$1'), by = new Map(); for (const f of files) by.set(stem(f), [...by.get(stem(f)) ?? [], f]);
  const b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] }), c = await b.newContext({ viewport: { width: 1280, height: 800 }, locale: 'en-US', serviceWorkers: 'block', bypassCSP: true }), p = await c.newPage(); let own = 0;
  try {
    await c.route(/soul\.game\/w\/eden\/(\?[^/]*)?$/, async (r) => { if (r.request().resourceType() !== 'document') return r.continue(); const res = await r.fetch(); let t = await res.text(); for (const x of new Set(t.match(/[\w.-]+-[\w-]{8}\.(?:js|css|json|png|woff2|wasm)/g) ?? [])) if (!files.has(x)) { const y = by.get(stem(x)); if (y?.length === 1) t = t.replaceAll(x, y[0]); } await r.fulfill({ response: res, body: t }); });
    await c.route(/soul\.game\/assets\/(app\/)?[^/?]+$/, async (r) => { const n = new URL(r.request().url()).pathname.split('/').at(-1); if (!files.has(n)) return r.continue(); own++; await r.fulfill({ path: join(DIST, 'assets', n), contentType: TYPE[extname(n)] ?? 'application/octet-stream', headers: { 'access-control-allow-origin': '*' } }); });
    await p.goto('https://soul.game/w/eden/', { waitUntil: 'commit' }); await p.waitForFunction(() => /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent ?? ''), null, { timeout: 120_000 }); await sleep(6000);
    await p.locator('.time-pill').click(); await p.waitForFunction(() => { const x = [...document.querySelectorAll('.time-panel button')].find((x) => x.textContent === 'From the start'); return x && !x.disabled; }, null, { timeout: 60_000 }); await sleep(2000);
    for (let k = 0; k < 6; k++) {
      const r = await p.locator('.time-line').boundingBox(), y = r.y + r.height / 2, x = r.x + r.width * (k % 2 ? 1 / 3 : 2 / 3);
      await p.evaluate(() => { const L = (window.__l5 = { t: 0, past: null, false: null }); addEventListener('pointerup', () => { L.t = performance.now(); }, { capture: true, once: true }); const look = () => { if (window.__l5 !== L) return; const h = document.querySelector('.viewer-history'), past = h?.dataset.viewerPresentation === 'history'; if (L.t && past && L.past === null) L.past = performance.now() - L.t; if (L.t && /could not/.test(document.querySelector('.time-panel-day')?.textContent ?? '') && L.false === null) L.false = { after: Math.round(performance.now() - L.t), past }; requestAnimationFrame(look); }; look(); });
      await p.mouse.move(r.x + r.width * 0.9, y); await p.mouse.down(); await p.mouse.move((r.x + r.width * 0.9 + x) / 2, y, { steps: 6 }); await p.mouse.move(x, y, { steps: 6 }); await sleep(400); await p.mouse.up();
      await p.waitForFunction(() => window.__l5.past !== null, null, { timeout: 60_000 }).catch(() => {}); await sleep(2500);
      const L = await p.evaluate(() => { const { past, false: no } = window.__l5; return { past: past === null ? null : Math.round(past), no }; }); rows.push({ name, visit: v, jump: k, own, ...L }); console.log(JSON.stringify(rows.at(-1)));
      if (L.no) await p.screenshot({ path: join(out, `${name}-${v}-${k}.jpg`), type: 'jpeg', quality: 70 });
      await p.locator('.time-panel-live').click(); await p.waitForFunction(() => /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent ?? ''), null, { timeout: 60_000 }); await sleep(2500);
    }
  } catch (e) { rows.push({ name, visit: v, failed: String(e).slice(0, 200) }); console.log(JSON.stringify(rows.at(-1))); } finally { await b.close(); }
}
writeFileSync(join(out, 'rows.json'), JSON.stringify(rows));
for (const a of arms) { const n = a.split('=')[0], r = rows.filter((x) => x.name === n && !x.failed), t = r.map((x) => x.past).filter((x) => x !== null).sort((x, y) => x - y); console.log(`== ${n}: ${r.length} jumps, ${r.filter((x) => x.no).length} called missing, past shown after ${t[0]} to ${t.at(-1)} ms, middle ${t[t.length >> 1]}`); }
