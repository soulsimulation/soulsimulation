// TRIAL, never merged: what the first visitor of a fresh Eden with three Souls in it waits for on a slow line (20 Mbit/s, 40 ms), second by
// second, to the first drawn frame and to the first moment a Soul's name can be clicked.
import { mkdtempSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { loadavg, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { startOldPage } from '../tools/playtest/arena/new-engine/old-page.mjs';
import { soulSeat, testOwner } from '../tools/playtest/rack-bay/staged.mjs';
const { chromium } = createRequire(new URL('../apps/web/package.json', import.meta.url))('@playwright/test');
const T0 = Date.now(), say = (...a) => console.log(((Date.now() - T0) / 1000).toFixed(0).padStart(5), ...a), root = mkdtempSync(join(tmpdir(), 'v-'));
const NET = { offline: false, latency: 40, downloadThroughput: 20e6 / 8, uploadThroughput: 5e6 / 8 };
const w = await startOldPage({ template: resolve('worlds/templates/eden-2026.json'), dir: join(root, 'w'), pkg: process.env.SOULS_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 400_000 });
say('up', w.page); const seats = []; let browser;
try {
  for (const name of ['Ada', 'Bo', 'Cy']) try { const s = await soulSeat(w.page, join(root, name), testOwner(w.base, name), name, say); seats.push(s); say(name, 'in', s.body); } catch (e) { say('NO SOUL', name, String(e.message).slice(0, 300)); }
  browser = await chromium.launch({ headless: true, args: ['--no-sandbox', '--enable-unsafe-swiftshader', `--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE ${new URL(w.base).hostname}`] });
  for (const [net, n] of [['plain', 0], ['slow', 1], ['slow', 2], ['slow', 3], ['plain', 1], ['plain', 2]]) {
    const ctx = await browser.newContext({ viewport: { width: 640, height: 400 }, serviceWorkers: 'block' }), reqs = [], errors = [];
    try {
      const tab = await ctx.newPage(), cdp = await ctx.newCDPSession(tab); tab.on('pageerror', (e) => errors.push(String(e).slice(0, 160)));
      await cdp.send('Network.enable'); if (net === 'slow') await cdp.send('Network.emulateNetworkConditions', NET);
      tab.on('requestfinished', async (r) => { try { const t = r.timing(), z = await r.sizes(); reqs.push([r.url().replace(/^http:..[^/]*/, ''), t.startTime, t.responseStart, t.responseEnd, z.responseBodySize]); } catch { /* closed */ } });
      // the first moment a Soul's name is where a click would land on it
      await tab.addInitScript(() => { const look = () => { for (const el of document.querySelectorAll('[data-soul-id]')) { const b = el.getBoundingClientRect(); if (!b.width) continue; window.__seen ??= performance.now(); const x = b.x + b.width / 2, y = b.y + b.height / 2, top = document.elementFromPoint(x, y); if (top && (el === top || el.contains(top))) { window.__click ??= { at: performance.now(), x, y }; } } if (!window.__click) requestAnimationFrame(look); }; requestAnimationFrame(look); });
      await browser.startTracing(tab, { categories: ['devtools.timeline', 'blink.user_timing', 'disabled-by-default-v8.cpu_profiler'] });
      await tab.goto(`${w.page}?appcdn=0&skipgc=1`, { waitUntil: 'commit', timeout: 60_000 });
      await tab.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 120_000, polling: 50 });
      await tab.waitForFunction(() => window.__click, null, { timeout: 15_000, polling: 50 }).catch(() => {});
      const got = await tab.evaluate(() => ({ origin: performance.timeOrigin, seen: window.__seen, click: window.__click, plates: document.querySelectorAll('[data-soul-id]').length, marks: Object.fromEntries(performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)])) }));
      const trace = JSON.parse((await browser.stopTracing()).toString()).traceEvents;
      say('--', net, n, 'load', loadavg()[0].toFixed(1), JSON.stringify(got), 'errors', errors.join(' | '));
      const card = trace.find((e) => e.name === 'sim:card-done'), nav = trace.filter((e) => e.name === 'navigationStart' && e.pid === card?.pid).at(-1);
      if (card && nav) {
        const names = new Map(trace.filter((e) => e.name === 'thread_name' && e.pid === card.pid).map((e) => [e.tid, e.args.name])), sec = {};
        for (const e of trace) if (e.pid === card.pid && e.ph === 'X' && /RunTask/.test(e.name) && e.dur) { const s = (e.ts - nav.ts) / 1000, k = e.tid === card.tid ? 'main' : `${names.get(e.tid) ?? 'thread'}`.replace(/ThreadPool.*/, 'pool'); for (let a = s, b = s + e.dur / 1000; a < b;) { const cell = Math.floor(a / 500), to = Math.min(b, (cell + 1) * 500); (sec[k] ??= {})[cell] = (sec[k][cell] ?? 0) + to - a; a = to; } }
        for (const [k, v] of Object.entries(sec)) if (/main|Worker/i.test(k)) say('  busy, ms in each half second:', k, Array.from({ length: 24 }, (_, i) => Math.round(v[i] ?? 0)).join(' '));
        // where the main thread's time goes, by the function that runs, between the marks
        const prof = {}; for (const e of trace) if (e.pid === card.pid && (e.name === 'Profile' || e.name === 'ProfileChunk')) (prof[e.id] ??= []).push(e);
        const of = Object.values(prof).find((l) => l.some((e) => e.name === 'Profile' && e.tid === card.tid)) ?? [];
        const nodes = new Map(); let at = 0; const cells = {}, bounds = Object.entries(got.marks).filter(([m]) => ['stream-claimed', 'snapshot-model-ready', 'initial-preparing', 'entity-built', 'initial-first-frame', 'card-done'].includes(m)).sort((a, b) => a[1] - b[1]);
        for (const e of of) { const d = e.args.data; if (e.name === 'Profile') { at = d.startTime; continue; } for (const x of d.cpuProfile?.nodes ?? []) nodes.set(x.id, x); (d.cpuProfile?.samples ?? []).forEach((id, i) => { at += d.timeDeltas[i]; const ms = (at - nav.ts) / 1000, b = bounds.find((q) => ms < q[1])?.[0]; if (!b) return; const chain = []; for (let x = nodes.get(id); x; x = nodes.get(x.parent)) chain.push(x); const own = chain.filter((x) => /assets/.test(x.callFrame.url ?? '')), f = own[0]?.callFrame ?? chain[0]?.callFrame; if (!f) return; const key = `${f.functionName || '?'} ${(f.url ?? '').split('/').pop().replace(/-[\w-]{8}\.js$/, '')}`; const c = cells[b] ??= {}; c[key] = (c[key] ?? 0) + d.timeDeltas[i] / 1000; }); }
        for (const [b, c] of Object.entries(cells)) say('  up to', b, Object.entries(c).sort((x, y) => y[1] - x[1]).slice(0, 14).map(([k, v]) => `${k} ${Math.round(v)}`).join(' | '));
      }
      if (net === 'slow') for (const [u, a, s, e, z] of reqs.sort((x, y) => x[1] - y[1]).filter((r) => r[4] > 15_000 || /pointer|baseline|\/\d+$|views/.test(r[0]))) if (a - got.origin < 15_000) console.log('       ', String(Math.round(a - got.origin)).padStart(6), `first byte +${Math.round(s)} end +${Math.round(e)}`, z, u.slice(-60));
      if (got.click && n) { const t = Date.now(); await tab.mouse.click(got.click.x, got.click.y); await tab.waitForTimeout(1500); say('  clicked; the page says', (await tab.evaluate(() => document.body.innerText)).replace(/\s+/g, ' ').slice(0, 300), Date.now() - t); }
    } catch (e) { say('FAILED', net, n, String(e.message).slice(0, 300)); await browser.stopTracing().catch(() => {}); }
    await ctx.close();
  }
} finally { for (const s of seats) await s.quit().catch(() => {}); await browser?.close().catch(() => {}); await w.stop().catch(() => {}); }
process.exit();
