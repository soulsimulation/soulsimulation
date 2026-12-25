#!/usr/bin/env node
// This checkout's page on a real world's address, as a signed-out visitor who only looks (#10212): which models are there when the card
// goes and which come later, how large each stands on the screen when it comes, and a film of turning round 4 s after the card.
//   node tools/look-proof/real-turn.mjs --world https://soul.game/w/verdelis-eden/ --out <folder> --mbit 25 --arms 'loadorder=near;loadorder=size' [--query a=1] [--seconds 20]
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { watchConsole } from '../first-day/page.mjs';
import { serveBuild } from './serve.mjs';

const { values: o } = parseArgs({ options: { world: { type: 'string' }, template: { type: 'string' }, out: { type: 'string', default: process.env.LOOKS_OUT }, mbit: { type: 'string', default: '25' }, arms: { type: 'string', default: '' }, query: { type: 'string', default: '' }, seconds: { type: 'string', default: '20' }, size: { type: 'string', default: '1280x720' } } });
const out = resolve(o.out), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a.map((x) => typeof x === 'string' ? x : JSON.stringify(x))); mkdirSync(out, { recursive: true });
let browser = null, turn = null, local = null; const down = async () => { const b = browser, w = local; browser = local = null; await b?.close().catch(() => {}); await w?.stop().catch(() => {}); turn?.release('done'); turn = null; };
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
try {
  if (o.template) { const { startOldPage } = await import('../playtest/arena/new-engine/old-page.mjs'); local = await startOldPage({ template: resolve(`worlds/templates/${o.template}.json`), dir: join(out, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: () => {} }); o.world = local.page; say('world stands'); }
  if (process.env.LOOKS_ROOT) { const { take } = await import(join(process.env.LOOKS_ROOT, 'bin/line.mjs')); turn = await take({ who: process.env.LOOKS_LANE, run: process.env.LOOKS_RUN, say }); }
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage'], env: { ...process.env, ...(turn ? { LOOKS_CARD: String(turn.card) } : {}) } });
  const [width, height] = o.size.split('x').map(Number);
  for (const arm of o.arms.split(';')) {
    const tag = arm.replace(/[^\w]/g, '') || 'page', ctx = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1, locale: 'en-US' });   // each arm a first visit
    const served = local ? { fromBuild: 0, fromSite: [] } : await serveBuild(ctx, { world: o.world, dist: resolve('apps/web/dist') }); await ctx.addInitScript({ path: fileURLToPath(new URL('./glide-page.js', import.meta.url)) });
    const page = await ctx.newPage(), con = watchConsole(page); page.setDefaultTimeout(120_000);
    let sent = 0; const net = await ctx.newCDPSession(page); await net.send('Network.enable'); net.on('Network.loadingFinished', (e) => { sent += e.encodedDataLength; });
    if (Number(o.mbit)) await net.send('Network.emulateNetworkConditions', { offline: false, latency: 40, downloadThroughput: Number(o.mbit) * 125_000, uploadThroughput: 1_250_000 });
    const from = Date.now(); await page.goto(`${o.world}?${[o.query, arm].filter(Boolean).join('&')}`, { waitUntil: 'commit' });
    await page.waitForFunction(() => performance.getEntriesByName('sim:card-done').length && window.__soulsEntity?.camera && window.__soulsEntity?.layer && window.__glide.scene, null, { polling: 50 });
    const card = await page.evaluate(() => Math.round(performance.getEntriesByName('sim:card-done')[0].startTime));
    say('MARKS', tag, await page.evaluate(() => Object.fromEntries(performance.getEntriesByType('mark').filter((m) => /entity-built|programs-linked|trial-later|card-done|first-live|ws-takes/.test(m.name)).map((m) => [m.name.replace('sim:', ''), Math.round(m.startTime)]))));
    // the models of the world, where each stands and how large; the way to turn: where the most of them stand outside the first view
    const first = await page.evaluate(() => { const w = window.__soulsEntity, eye = w.camera.position.toArray(), at = w.controls.target.toArray(), m = w.layer.model, all = window.__models = [];
      const inIt = (obj) => { let yes = !!obj?.userData?.lodAsset, light = false; obj?.traverse((x) => { if (x.name === 'asset' || x.name === 'asset missing') { yes = true; if (x.parent?.name === 'lod1' && x.parent.visible) light = true; } }); return yes ? (light ? 'light' : 'full') : null; };
      window.__inIt = inIt;
      for (const e of m.entities.values()) { let d, p; try { d = m.resolvedDef(e.def); if (d?.make.kind !== 'mesh') continue; p = m.worldPose(e); } catch { continue; } const drawn = w.layer.drawn.get(e.id); if (!drawn) continue; const size = Math.max(...d.size.box) * (p.s ?? e.s ?? 1), far = Math.hypot(p.x - eye[0], (p.y ?? 0) - eye[1], p.z - eye[2]);
        const c = drawn.obj.getWorldPosition(w.camera.position.clone()); c.y += d.size.box[1] / 2; const v = c.project(w.camera);
        all.push({ id: e.id, name: d.name, size, far, px: Math.round(1304 * size / Math.max(far, size / 2, 1)), two: !!d.make.lod1, way: Math.atan2(p.x - eye[0], p.z - eye[2]), seen: v.z < 1 && Math.abs(v.x) < 1 && Math.abs(v.y) < 1, was: inIt(drawn.obj), at: null, full: null }); }
      const front = Math.atan2(at[0] - eye[0], at[2] - eye[2]), off = (a, b) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))); let best = [0, front + Math.PI];
      for (let k = 0; k < 72; k++) { const a = k * Math.PI / 36; if (off(a, front) < 1.4) continue; const sum = all.reduce((n, x) => n + (off(x.way, a) < 0.6 && x.px >= 50 ? Math.min(x.px, 400) : 0), 0); if (sum > best[0]) best = [sum, a]; }
      const near = all.filter((x) => off(x.way, best[1]) < 0.6 && x.px >= 50), low = (at[1] - eye[1]) / Math.max(1, Math.hypot(at[0] - eye[0], at[2] - eye[2]));
      const t = performance.now(); (function look() { const now = performance.now() - t; for (const x of all) { if (x.full !== null) continue; const is = inIt(w.layer.drawn.get(x.id)?.obj); if (!is) continue; if (x.at === null) x.at = x.was ? 0 : Math.round(now); if (is === 'full') x.full = x.was === 'full' ? 0 : Math.round(now); } if (now < 60_000) setTimeout(look, 60); })();
      return { eye, at, look: [eye[0] + 30 * Math.sin(best[1]), eye[1] + 30 * Math.max(-0.35, Math.min(0, low)), eye[2] + 30 * Math.cos(best[1])], degrees: Math.round(off(best[1], front) * 57.3), there: near.length, clock: w.clock?.() ?? null }; });
    say('CARD', tag, `${card} ms after the start`, first, `${(sent / 1e6).toFixed(1)} MB so far`, served.fromBuild, 'files from this build,', served.fromSite.length, 'from the site');
    const { film, ...r } = await page.evaluate((a) => window.__glide.film(a), { look: first.look, wait: 4, turn: 1.4, all: Number(o.seconds) }); writeFileSync(join(out, `film-${tag}.webm`), Buffer.from(film.split(',')[1], 'base64')); say('FILM', tag, r);
    await page.waitForFunction(() => window.__models.every((x) => x.at !== null), null, { timeout: 25_000 }).catch(() => {});
    const all = await page.evaluate(() => window.__models), late = all.filter((x) => !x.was), big = late.filter((x) => x.px >= 50); writeFileSync(join(out, `models-${tag}.json`), JSON.stringify({ card, first, r, all }));
    say('MODELS', tag, { things: all.length, kinds: new Set(all.map((x) => x.name)).size, there: all.length - late.length, late: late.length, lateKinds: new Set(late.map((x) => x.name)).size, late50: big.length, late50Kinds: new Set(big.map((x) => x.name)).size, late50InFirstView: big.filter((x) => x.seen).length, last50InFirstView: Math.max(0, ...big.filter((x) => x.seen).map((x) => x.at ?? 0)), seen50: all.filter((x) => x.seen && x.px >= 50).length, never: late.filter((x) => x.at === null).length, last50: Math.max(0, ...big.map((x) => x.at ?? 0)), last: Math.max(0, ...late.map((x) => x.at ?? 0)), stepUp50: all.filter((x) => x.two && x.at !== null && x.full > x.at && x.px >= 50).length });
    for (const x of big.sort((a, b) => b.px - a.px).slice(0, 12)) say('  ', x.name, `${x.px} px`, `${x.far.toFixed(0)} m`, `in after ${x.at} ms`, x.seen ? 'IN THE FIRST VIEW' : '');
    say('errors', con.errors.length, con.errors.slice(0, 3), `${(sent / 1e6).toFixed(1)} MB in all`, `${((Date.now() - from) / 1000).toFixed(0)} s`); await ctx.close();
  }
} catch (e) { say('FAILED', String(e?.stack ?? e).slice(0, 1200)); process.exitCode = 1; } finally { await down(); say('all down'); }
process.exit(process.exitCode ?? 0);
