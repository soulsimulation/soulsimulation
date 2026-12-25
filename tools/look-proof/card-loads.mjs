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

const { values: o } = parseArgs({ options: { pages: { type: 'string' }, out: { type: 'string' }, arms: { type: 'string', default: 'main,here' }, limit: { type: 'string', default: '440' }, hour: { type: 'string', default: '12:00' }, at: { type: 'string', default: '1,12' }, template: { type: 'string' }, world: { type: 'string' }, bin: { type: 'string' }, pkg: { type: 'string' }, redo: { type: 'string', default: '0' } } });
const here = (p) => fileURLToPath(new URL(p, import.meta.url)), t0 = Date.now(), t = () => (Date.now() - t0) / 1000, say = (...a) => console.log(t().toFixed(1).padStart(6), ...a), out = resolve(o.out); mkdirSync(out, { recursive: true });
browsersPath(); const { chromium } = resolvePlaywright();
const ask = () => { const e = window.__soulsEntity; let s = e.layer.group; while (s.parent) s = s.parent; let all = 0, drawn = 0, wide = 0; s.traverse((o) => { if (o.name !== 'Derived static cell') return; all++; if (!o.visible) return; drawn++; const b = o.geometry.boundingBox; if (b.max.x - b.min.x > 500) wide++; }); const i = e.batching.inspect?.(); return { wide, drawn, all, revision: e.layer.staticRevision, ...(i ? { meshes: i.batchedMeshes, saved: i.callsSavedLastRender, error: i.preparationError, preparing: i.preparing, generation: i.generation, prepared: i.prepared, MB: Math.round(i.mergedBytes / 1e6), skipped: i.budgetSkippedMeshes } : {}), calls: e.renderer.info.render.calls }; };
let browser = null, world = null; const stop = setTimeout(async () => { say('time is up'); await world?.stop().catch(() => {}); await browser?.close().catch(() => {}); process.exit(0); }, Number(o.limit) * 1000);
// how long the page stands still at a time: a beat of its own, in every visit
const beat = () => { const gaps = window.__gaps = [], c = new MessageChannel(), now = performance.now.bind(performance); let last = now(); c.port1.onmessage = () => { const t = now(); if (t - last > 12) gaps.push([Math.round(last), Math.round(t - last)]); last = t; setTimeout(() => c.port2.postMessage(0), 1); }; c.port2.postMessage(0); };
try {
  if (o.template) { const { startOldPage } = await import('../playtest/arena/new-engine/old-page.mjs'); world = await startOldPage({ template: resolve(o.template), dir: join(out, 'world'), pkg: resolve(o.pkg), bin: resolve(o.bin), timeoutMs: 400_000, log: (l) => say('world:', String(l).slice(0, 160)) }); say('world ready'); }
  browser = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
  for (let n = 0; ; n++) {
    const [arm, look = 'next'] = o.arms.split(',')[n % o.arms.split(',').length].split(':'), ctx = await browser.newContext({ viewport: { width: 960, height: 540 }, serviceWorkers: 'block', colorScheme: 'light' }), page = { address: world?.page ?? o.world ?? 'https://soul.game/w/verdelis-eden/', hour: o.hour, views: [{ name: 'x', eye: [-7, 0, 81.08], at: [-7, -1.4, 80] }] };
    await ctx.addInitScript({ path: here('./inpage.js') }); await ctx.addInitScript(beat); if (!world && arm !== 'live') await serveBuild(ctx, { world: page.address, dist: arm === 'here' ? here('../../apps/web/dist') : join(resolve(o.pages), arm) }); const tab = await ctx.newPage(); tab.setDefaultTimeout(120_000);
    tab.on('pageerror', (e) => say('PAGEERROR', String(e).slice(0, 300))); tab.on('console', (m) => { if (/look:|static-batch/i.test(m.text())) say(m.type(), m.text().slice(0, 400)); });
    const to = new URL(shotUrl(page, { weather: 'clear', tier: 'full', query: '&merged' }, look)); if (world || o.world) { to.searchParams.delete('eye'); to.searchParams.delete('at'); to.searchParams.delete('appcdn'); }
    await tab.goto(to.href, { waitUntil: 'commit', timeout: 60_000 }); await tab.waitForFunction(() => window.__shotReady === true, null, { timeout: 120_000 }); const from = t();
    for (const at of o.at.split(',').map(Number)) { await tab.waitForTimeout(Math.max(0, (from + at - t()) * 1000)); say('LOAD', n, arm, at, JSON.stringify(await tab.evaluate(ask)), 'load', loadavg()[0].toFixed(0)); }
    const why = await tab.evaluate(() => window.__mergeWhy ?? null); if (why) say('LOAD', n, arm, look, 'WHY', JSON.stringify(why).slice(0, 1800));
    if (!world && !o.world) { const g = await tab.evaluate(() => window.__soulsEntity.layer.groundAt(-7, 80)); await tab.evaluate(async (g) => { const P = window.__lookProof; P.scene(); P.pin = { eye: [-7, g + 0.8, 81.08], at: [-7, g, 80], fov: 45 }; window.__shotCamera = { ...P.pin, lifted: 0, closer: 0, raised: 0 }; await P.waitFrames(40); }, g); }
    // the same picture drawn from the merged pieces and from the things themselves, and once more merged
    const seen = await tab.evaluate(async () => { const P = window.__lookProof, b = window.__soulsEntity.batching, px = async () => { const im = await createImageBitmap(new Blob([Uint8Array.from(atob((await P.shot()).png.split(',')[1]), (v) => v.charCodeAt(0))], { type: 'image/png' })), c = new OffscreenCanvas(im.width, im.height).getContext('2d'); c.drawImage(im, 0, 0); return c.getImageData(0, 0, im.width, im.height).data; };
      const off = (a, c) => { let sum = 0, far = 0; for (let i = 0; i < a.length; i += 4) { const d = Math.max(Math.abs(a[i] - c[i]), Math.abs(a[i + 1] - c[i + 1]), Math.abs(a[i + 2] - c[i + 2])); sum += d; if (d > 12) far++; } return [+(sum / (a.length / 4)).toFixed(2), +(400 * far / a.length).toFixed(2)]; };
      P.hold(); await P.waitFrames(4); const a = await px(); b(false); await P.waitFrames(6); const c = await px(); b(true); await P.waitFrames(6); const d = await px(); P.release(); return { mergedAgainstOwn: off(a, c), again: off(a, d) }; }).catch((e) => String(e).slice(0, 200)); say('LOAD', n, arm, look, 'SEEN mean of 255, % of points off by more than 12', JSON.stringify(seen));
    if (n < 4) writeFileSync(join(out, `load-${String(n).padStart(2, '0')}-${arm}-${look}.png`), Buffer.from((await tab.evaluate(async () => (await window.__lookProof.shot()).png)).split(',')[1], 'base64'));
    const draws = await tab.evaluate(async () => { const i = window.__soulsEntity.renderer.info, was = i.autoReset, P = window.__lookProof; i.autoReset = false; i.reset(); const f = i.render.frame; await P.waitFrames(30); const o = { draws: i.render.calls / 30, triangles: Math.round(i.render.triangles / 30), renders: i.render.frame - f }; i.autoReset = was; return o; });
    say('LOAD', n, arm, 'end', JSON.stringify(await tab.evaluate(ask)), JSON.stringify(draws));
    say('LOAD', n, arm, look, 'STILL so far, longest', JSON.stringify(await tab.evaluate(() => window.__gaps.slice().sort((a, b) => b[1] - a[1]).slice(0, 6))));
    if (n < Number(o.redo) && arm !== 'live') { const t2 = await tab.evaluate(async () => { const G = window.__gaps, b = window.__soulsEntity.batching, sleep = (ms) => new Promise((r) => setTimeout(r, ms)), top = (from) => G.slice(from).map((g) => g[1]).sort((a, c) => c - a).slice(0, 8), one = async () => { const from = G.length; await sleep(5000); return top(from); }; const idle = await one(); b.redo(); const from = G.length; await sleep(5000); const i = b.inspect(), merging = top(from), idle2 = await one(); return { idle, merging, idle2, tookMs: Math.round(i.prepareCpuMs), meshes: i.batchedMeshes, pieces: i.batches, MB: Math.round(i.mergedBytes / 1e6), error: i.preparationError }; }); say('LOAD', n, arm, look, 'MERGE AGAIN', JSON.stringify(t2), 'load', loadavg()[0].toFixed(0)); }
    await ctx.close();
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); } finally { clearTimeout(stop); await world?.stop().catch(() => {}); await browser?.close().catch(() => {}); say('everything down'); }
