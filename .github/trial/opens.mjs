// TRIAL, never merged: first openings of two builds of the page by turns, on one machine, a fresh browser for each.
import { createRequire } from 'node:module'; import { mkdtempSync } from 'node:fs'; import { tmpdir } from 'node:os'; import { join } from 'node:path';
const ROOTS = { main: process.env.MAIN_ROOT, rooms: process.env.ROOMS_ROOT }, W = {}; let failed = 0;
const { chromium } = createRequire(ROOTS.rooms + '/apps/web/package.json')('@playwright/test');
const launch = () => chromium.launch({ headless: true, channel: 'chrome', args: ['--use-angle=metal', '--ignore-gpu-blocklist'] });
try {
  for (const [n, r] of Object.entries(ROOTS)) { const { startOldPage } = await import(r + '/tools/playtest/arena/new-engine/old-page.mjs'); W[n] = await startOldPage({ template: join(r, 'worlds/templates/mars-bombay-beach.json'), dir: mkdtempSync(join(tmpdir(), `op-${n}-`)), bin: process.env.V2_BIN, pkg: process.env.V2_REPLICA_PKG, timeoutMs: 400e3, log: () => {} }); console.log('OPENS stands', n); }
  const open = async (n) => {
    const b = await launch(), p = await (await b.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage(), errs = []; p.on('pageerror', (e) => errs.push(String(e).slice(0, 200)));
    await p.goto(`${W[n].page}?eye=-1330,28,1080&at=-1480,0,960&hour=22:00&weather=clear`, { waitUntil: 'commit' });
    await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 120e3, polling: 50 }).catch(() => errs.push('no card-done'));
    const r = await p.evaluate(() => { const g = document.createElement('canvas').getContext('webgl2'), x = g?.getExtension('WEBGL_debug_renderer_info'); let rooms = 0; window.__soulsEntity?.layer?.group?.parent?.traverse((o) => { if (o.isMesh && o.geometry.attributes.edenHome) rooms++; }); return { ms: Math.round(performance.getEntriesByName('sim:card-done')[0]?.startTime ?? -1), rooms, gpu: x ? g.getParameter(x.UNMASKED_RENDERER_WEBGL) : null }; });
    await b.close(); return { ...r, errs };
  };
  for (const n of ['main', 'rooms']) console.log('OPENS warm up, not counted', n, JSON.stringify(await open(n)));
  const all = { main: [], rooms: [] };
  for (let i = 0; i < 16; i++) for (const n of i % 2 ? ['rooms', 'main'] : ['main', 'rooms']) { const r = await open(n); all[n].push(r.ms); console.log('OPENS', i, n, r.ms, 'meshes with rooms', r.rooms, JSON.stringify(r.errs)); }
  for (const [n, a] of Object.entries(all)) { const s = [...a].sort((x, y) => x - y); console.log('OPENS result', n, 'middle', (s[7] + s[8]) / 2, 'least', s[0], 'most', s.at(-1), 'over 10 s', a.filter((x) => x > 10_000 || x < 0).length, 'of', a.length); }
} catch (e) { failed = 1; console.log('OPENS failed', String(e.stack ?? e).slice(0, 1200)); } finally { for (const w of Object.values(W)) await w.stop().catch(() => {}); }
process.exit(failed);
