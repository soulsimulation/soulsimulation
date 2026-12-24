// TRIAL, never merged: what a visitor of a 4 km world fetches of its ground, on coming, on coming again in the same
// generation, and after the world began another; and what of Eden's first file is its ground.
import { mkdtempSync, readdirSync, statSync, existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { startOldPage } from '../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../tools/playtest/arena/new-engine/seat.mjs';
import { makeFacts } from '../v2/tools/bench/large/facts.mjs';
const { chromium } = createRequire(new URL('../apps/web/package.json', import.meta.url))('@playwright/test');
const T0 = Date.now(), say = (...a) => console.log(((Date.now() - T0) / 1000).toFixed(0).padStart(5), ...a), wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
const root = mkdtempSync(join(tmpdir(), 'v-'));
process.env.SOULS_STREAM_GENERATION_PARTS = '40';
const facts = makeFacts({ size: 4000, layout: 'far', ground: 'rolling', out: join(root, 'large.json') });
const w = await startOldPage({ template: resolve('worlds/templates/mars-two.json'), facts, dir: join(root, 'w'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 600_000 });
say('up', w.world.bootMs);
const browser = await chromium.launch({ headless: true, args: ['--no-sandbox', '--enable-unsafe-swiftshader', `--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE ${new URL(w.base).hostname}`] });
const ctx = await browser.newContext({ viewport: { width: 640, height: 400 }, serviceWorkers: 'block' });
async function come(name, keep) {
  const tab = await ctx.newPage(), reqs = [];
  tab.on('requestfinished', async (r) => { try { const z = await r.sizes(), a = await r.response(); reqs.push([r.url().replace(/^http:..[^/]*/, ''), z.responseBodySize, r.timing().responseStart, a?.fromServiceWorker(), a?.status()]); } catch { /* closed */ } });
  await tab.goto(`${w.page}?appcdn=0&skipgc=1`, { waitUntil: 'commit' });
  await tab.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 180_000, polling: 50 });
  const drawn = await tab.evaluate(() => Math.round(performance.getEntriesByName('sim:card-done')[0].startTime)); await wait(60_000);
  const g = reqs.filter(([u]) => /\/g\/[0-9a-f]+\/f\//.test(u)), of = (rx) => reqs.filter(([u]) => rx.test(u)), sum = (l) => l.reduce((s, r) => s + r[1], 0);
  say(name, 'drawn', drawn, 'ground files', g.length, 'bytes on the wire', sum(g), 'generations', new Set(g.map(([u]) => u.match(/\/g\/([0-9a-f]{6})/)[1])).size, [...new Set(g.map(([u]) => u.match(/\/g\/([0-9a-f]{6})/)[1]))].join(), '| baseline', sum(of(/baseline$/)), 'all', sum(reqs));
  if (!keep) await tab.close(); return new Map(g.map(([u, b]) => [u.split('/').pop(), b]));
}
try {
  const one = await come('comes'), two = await come('comes again');
  const seat = await pairSeat({ world: w.world, dir: join(root, 'seats'), label: 'alder', pkg: process.env.V2_REPLICA_PKG }); await seat.join();
  for (let i = 0; i < 12; i++) { const o = await seat.cli('look'); const go = JSON.stringify(o).match(/walk[^"\\]{0,60}/)?.[0]; if (i === 0) say('look', JSON.stringify(o).slice(0, 400)); await seat.cli('say', `turn ${i}`); await wait(2000); }
  const three = await come('comes after the world went on'); const same = [...three].filter(([h]) => one.has(h));
  say('of the files fetched then, had before by name:', same.length, 'of', three.size, 'bytes', same.reduce((s, [, b]) => s + b, 0)); void two; await seat.stop();
  const g = join(w.world.dir, 'world/views'); const walk = (d) => existsSync(d) ? readdirSync(d, { withFileTypes: true }).flatMap((e) => e.isDirectory() ? walk(join(d, e.name)) : [[join(d, e.name), statSync(join(d, e.name)).size]]) : [];
  const files = walk(g), gens = [...new Set(files.map(([f]) => f.match(/\/g\/([0-9a-f]+)\//)?.[1]).filter(Boolean))];
  for (const id of gens) { const f = files.filter(([p]) => p.includes(`/g/${id}/f/`)); say('generation', id.slice(0, 6), 'ground files', f.length, 'bytes', f.reduce((s, [, b]) => s + b, 0), 'parts', files.filter(([p]) => new RegExp(`/g/${id}/\\d+$`).test(p)).length); }
} catch (e) { say('FAILED', String(e.stack).slice(0, 600)); process.exitCode = 1; }
await browser.close(); await w.stop(); process.exit();
