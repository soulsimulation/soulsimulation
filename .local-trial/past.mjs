// TRIAL, never merged: seconds to the first picture with (`?n18=wait`, as before) and without the wait for the world's past, in a quiet
// new Eden and in one where three Souls walk and every generation is young; and how far a body moves from frame to frame at the start.
import { mkdtempSync } from 'node:fs';
import { createRequire } from 'node:module';
import { loadavg, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { startOldPage } from '../tools/playtest/arena/new-engine/old-page.mjs';
import { soulSeat, testOwner } from '../tools/playtest/rack-bay/staged.mjs';
const { chromium } = createRequire(new URL('../apps/web/package.json', import.meta.url))('@playwright/test');
const T0 = Date.now(), say = (...a) => console.log(((Date.now() - T0) / 1000).toFixed(0).padStart(5), ...a), root = mkdtempSync(join(tmpdir(), 'v-')), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const NET = { offline: false, latency: 40, downloadThroughput: 20e6 / 8, uploadThroughput: 5e6 / 8 }, table = {}, mid = (l) => [...l].sort((a, b) => a - b)[l.length >> 1];
const pointer = async (page) => { const c = JSON.parse(/__simConfig\s*=\s*(\{.*?\})\s*[;<]/s.exec(await (await fetch(page)).text())[1]), b = Buffer.from(await (await fetch(new URL('pointer', new URL(c.v2Stream, page)))).arrayBuffer());
  const g = b.indexOf(Buffer.from([8, 88, 32])); return { newestPart: b[1] === 1 ? 'some' : 'none', generation: g < 0 ? null : b.subarray(g + 3, g + 7).toString('hex') }; };
async function visits(name, w, browser, rounds) {
  for (let n = 0; n < rounds.length; n++) for (const how of n % 2 ? ['none', 'wait'] : ['wait', 'none']) {
    const ctx = await browser.newContext({ viewport: { width: 640, height: 400 }, serviceWorkers: 'block' });
    try { for (const visit of ['first', 'again']) {
      const tab = await ctx.newPage(), cdp = await ctx.newCDPSession(tab), errors = [], past = []; tab.on('pageerror', (e) => errors.push(String(e).slice(0, 160)));
      tab.on('request', (r) => { if (/\/history\//.test(r.url())) past.push([Date.now(), r.url().replace(/^.*\/history\//, '').slice(-40)]); });
      await cdp.send('Network.enable'); if (rounds[n] === 'slow') await cdp.send('Network.emulateNetworkConditions', NET);
      await tab.addInitScript(() => { window.__n18at = []; });
      const at = await pointer(w.page);
      await tab.goto(`${w.page}?appcdn=0&skipgc=1&n18=${how}`, { waitUntil: 'commit', timeout: 60_000 });
      await tab.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000, polling: 50 });
      if (name === 'busy') await sleep(5000);
      const got = await tab.evaluate(() => ({ origin: performance.timeOrigin, at: window.__n18at, marks: Object.fromEntries(performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)])) }));
      const m = got.marks, frame = m['initial-first-frame'], before = past.filter(([t]) => t - got.origin < frame);
      (table[`${name} ${rounds[n]} ${visit} ${how}`] ??= []).push(frame);
      // fastest move of a body over the ground, and of a palm beside its body, m/s of the world's own time, in the first 4 s and after
      const fast = { body: [0, 0], palm: [0, 0], frames: [0, 0], back: 0 }; let was = null;
      for (const [, t, o] of got.at.filter((x) => x[0] >= frame)) { const late = t - (got.at.find((x) => x[0] >= frame)?.[1] ?? t) > 4 ? 1 : 0; fast.frames[late]++; if (was) { const dt = t - was[0]; if (dt < 0) fast.back++; if (dt > 0.02) for (const [id, p] of Object.entries(o)) { const q = was[1][id]; if (!q || q.length !== p.length) continue; fast.body[late] = Math.max(fast.body[late], Math.hypot(p[0] - q[0], p[2] - q[2]) / dt); for (let i = 3; i + 2 < p.length; i += 3) fast.palm[late] = Math.max(fast.palm[late], Math.hypot(...[0, 1, 2].map((k) => (p[i + k] - p[k]) - (q[i + k] - q[k]))) / dt); } } was = [t, o]; }
      say(name, rounds[n], visit, how, 'pointer', JSON.stringify(at), 'model', m['snapshot-model-ready'], 'built', m['entity-built'], 'FRAME', frame, 'card', m['card-done'], 'past asked before it', before.length, 'at all', past.length, name === 'busy' ? JSON.stringify(fast, (k, v) => typeof v === 'number' ? +v.toFixed(2) : v) : '', 'load', loadavg()[0].toFixed(1), 'errors', errors.join(' | '));
      await tab.close();
    } } catch (e) { say('FAILED', name, how, String(e.message).slice(0, 300)); }
    await ctx.close();
  }
}
const open = (dir) => startOldPage({ template: resolve('worlds/templates/eden-2026.json'), dir: join(root, dir), pkg: process.env.SOULS_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 400_000 });
const launch = (w) => chromium.launch({ headless: true, args: ['--no-sandbox', '--enable-unsafe-swiftshader', `--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE ${new URL(w.base).hostname}`] });
for (const name of ['quiet', 'busy']) {
  if (name === 'busy') process.env.SOULS_STREAM_GENERATION_PARTS = '10';
  let w, browser, stop = false; const seats = [], walks = [];
  try {
    w = await open(name); say(name, 'up', JSON.stringify(await pointer(w.page)));
    if (name === 'busy') for (const who of ['Ada', 'Bo', 'Cy']) try {
      const s = await soulSeat(w.page, join(root, who), testOwner(w.base, who), who, say); seats.push(s);
      const here = await s.cli('here'), at = JSON.stringify(here.at ?? here).match(/-?\d+(\.\d+)?/g)?.map(Number) ?? []; say(who, 'at', JSON.stringify(here.at ?? here).slice(0, 200));
      const [x, z] = at.length >= 3 ? [at[0], at[2]] : at;
      walks.push((async () => { for (let i = 0; !stop; i++) { const r = await s.cli('walk', `${(x + (i % 2 ? 0 : 6)).toFixed(1)},${(z + (i % 2 ? 0 : 3)).toFixed(1)}`, '--wait'); if (i < 2) say(who, 'walks', JSON.stringify(r).slice(0, 200)); if (!r.ok) await sleep(1000); } })());
    } catch (e) { say('NO SOUL', who, String(e.message).slice(0, 300)); }
    await sleep(15_000); browser = await launch(w);
    await visits(`warm-up`, w, browser, ['plain']);
    await visits(name, w, browser, ['slow', 'slow', 'slow', 'plain', 'plain']);
    if (name === 'quiet') say('quiet, at the end', JSON.stringify(await pointer(w.page)));
  } catch (e) { say('FAILED', name, String(e.stack ?? e).slice(0, 800)); process.exitCode = 1; }
  finally { stop = true; for (const s of seats) await s.quit().catch(() => {}); await browser?.close().catch(() => {}); await w?.stop().catch(() => {}); await Promise.race([Promise.all(walks), sleep(20_000)]); }
}
for (const [k, l] of Object.entries(table)) say('MIDDLE', k, mid(l), JSON.stringify(l));
process.exit();
