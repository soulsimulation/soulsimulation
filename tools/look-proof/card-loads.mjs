#!/usr/bin/env node
// Trial (#9942): one page opened again and again on a Linux machine's card, two builds by turns: is the open land drawn from
// merged copies of the undressed ground? Asked at several moments of each visit, with a small picture at the end.
import { mkdirSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { browsersPath, resolvePlaywright } from '../playtest/lib/platform.mjs';
import { shotUrl } from './plan.mjs';
import { serveBuild } from './serve.mjs';

const { values: o } = parseArgs({ options: { pages: { type: 'string' }, out: { type: 'string' }, arms: { type: 'string', default: 'main,here' }, limit: { type: 'string', default: '440' }, hour: { type: 'string', default: '12:00' }, at: { type: 'string', default: '1,12' } } });
const here = (p) => fileURLToPath(new URL(p, import.meta.url)), t0 = Date.now(), t = () => (Date.now() - t0) / 1000, say = (...a) => console.log(t().toFixed(1).padStart(6), ...a), out = resolve(o.out); mkdirSync(out, { recursive: true });
browsersPath(); const { chromium } = resolvePlaywright();
const ask = () => { const e = window.__soulsEntity; let s = e.layer.group; while (s.parent) s = s.parent; let all = 0, drawn = 0, wide = 0; s.traverse((o) => { if (o.name !== 'Derived static cell') return; all++; if (!o.visible) return; drawn++; const b = o.geometry.boundingBox; if (b.max.x - b.min.x > 500) wide++; }); const i = e.batching.inspect?.(); return { wide, drawn, all, revision: e.layer.staticRevision, ...(i ? { meshes: i.batchedMeshes, saved: i.callsSavedLastRender, error: i.preparationError, preparing: i.preparing, generation: i.generation, prepared: i.prepared, MB: Math.round(i.mergedBytes / 1e6), skipped: i.budgetSkippedMeshes } : {}), calls: e.renderer.info.render.calls }; };
let browser = null; const stop = setTimeout(async () => { say('time is up'); await browser?.close().catch(() => {}); process.exit(0); }, Number(o.limit) * 1000);
try {
  browser = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
  for (let n = 0; ; n++) {
    const arm = o.arms.split(',')[n % o.arms.split(',').length], ctx = await browser.newContext({ viewport: { width: 960, height: 540 }, serviceWorkers: 'block', colorScheme: 'light' }), page = { address: 'https://soul.game/w/verdelis-eden/', hour: o.hour, views: [{ name: 'x', eye: [-7, 0, 81.08], at: [-7, -1.4, 80] }] };
    await ctx.addInitScript({ path: here('./inpage.js') }); await serveBuild(ctx, { world: page.address, dist: arm === 'here' ? here('../../apps/web/dist') : join(resolve(o.pages), arm) }); const tab = await ctx.newPage(); tab.setDefaultTimeout(120_000);
    tab.on('pageerror', (e) => say('PAGEERROR', String(e).slice(0, 300))); tab.on('console', (m) => { if (/look:|static-batch/i.test(m.text())) say(m.type(), m.text().slice(0, 400)); });
    await tab.goto(shotUrl(page, { weather: 'clear', tier: 'full', query: '&merged' }, 'next'), { waitUntil: 'commit', timeout: 60_000 }); await tab.waitForFunction(() => window.__shotReady === true, null, { timeout: 120_000 }); const from = t();
    for (const at of o.at.split(',').map(Number)) { await tab.waitForTimeout(Math.max(0, (from + at - t()) * 1000)); say('LOAD', n, arm, at, JSON.stringify(await tab.evaluate(ask)), 'load', loadavg()[0].toFixed(0)); }
    const g = await tab.evaluate(() => window.__soulsEntity.layer.groundAt(-7, 80));
    await tab.evaluate(async (g) => { const P = window.__lookProof; P.scene(); P.pin = { eye: [-7, g + 0.8, 81.08], at: [-7, g, 80], fov: 45 }; window.__shotCamera = { ...P.pin, lifted: 0, closer: 0, raised: 0 }; await P.waitFrames(40); }, g);
    writeFileSync(join(out, `load-${String(n).padStart(2, '0')}-${arm}.png`), Buffer.from((await tab.evaluate(async () => (await window.__lookProof.shot()).png)).split(',')[1], 'base64')); const draws = await tab.evaluate(async () => { const i = window.__soulsEntity.renderer.info, was = i.autoReset, P = window.__lookProof; i.autoReset = false; i.reset(); const f = i.render.frame; await P.waitFrames(30); const o = { draws: i.render.calls / 30, triangles: Math.round(i.render.triangles / 30), renders: i.render.frame - f }; i.autoReset = was; return o; });
    say('LOAD', n, arm, 'end', JSON.stringify(await tab.evaluate(ask)), JSON.stringify(draws));
    await ctx.close();
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); } finally { clearTimeout(stop); await browser?.close().catch(() => {}); say('everything down'); }
