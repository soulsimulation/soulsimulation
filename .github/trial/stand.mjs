// Trial, never merged: one page of a world stands still for a time; its memory after a forced clean-up every 3 minutes, and heap snapshots.
//   node stand.mjs <template> <out> <work> <minutes>
import { createWriteStream, mkdirSync, writeFileSync, appendFileSync } from 'node:fs'; import { join, resolve } from 'node:path'; import { pathToFileURL } from 'node:url'; import { spawn } from 'node:child_process';
const [template, outArg, workArg, minutes] = process.argv.slice(2), out = resolve(outArg), work = resolve(workArg), total = Number(minutes), of = (p) => import(pathToFileURL(resolve(p)).href), wait = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
mkdirSync(out, { recursive: true }); mkdirSync(work, { recursive: true });
const t0 = Date.now(), say = (...a) => { const l = [((Date.now() - t0) / 1000).toFixed(1).padStart(7), ...a.map((x) => typeof x === 'string' ? x : JSON.stringify(x))].join(' '); console.log(l); appendFileSync(join(out, 'stand.log'), l + '\n'); };
const { startOldPage } = await of('tools/playtest/arena/new-engine/old-page.mjs'), { resolvePlaywright, launchArgs } = await of('tools/playtest/lib/platform.mjs'), { worldArrived } = await of('tools/playtest/lib/arrival.mjs');
const MB = (n) => +(n / 1048576).toFixed(2), SNAPS = [3, Math.round(total / 6) * 3, total];
let world = null, browser = null, code = 0; const analyses = [];
try {
  world = await startOldPage({ template: resolve(template), dir: join(work, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: () => {} }); say('the world stands');
  browser = await resolvePlaywright().chromium.launch({ headless: true, args: [...launchArgs({ gpu: 'swiftshader' }).args, '--mute-audio', '--disable-background-timer-throttling', '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows'] });
  const ctx = await browser.newContext({ viewport: { width: 640, height: 360 }, deviceScaleFactor: 1, locale: 'en-US', serviceWorkers: 'block' }), p = await ctx.newPage(), errors = []; p.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
  const url = new URL(world.page); url.searchParams.set('look', 'next'); url.searchParams.set('eye', '14,1.75,18'); url.searchParams.set('at', '0,1.5,0');
  await p.goto(url.href, { waitUntil: 'commit', timeout: 120_000 }); await p.waitForFunction(worldArrived, null, { timeout: 420_000, polling: 1000 }); say('arrived');
  const c = await ctx.newCDPSession(p); await c.send('Performance.enable'); await c.send('HeapProfiler.enable');
  // the page's workers: each has a heap of its own
  const workers = new Map(), answers = new Map(); let n = 0;
  c.on('Target.attachedToTarget', (e) => workers.set(e.sessionId, `${e.targetInfo.type} ${e.targetInfo.url.split('/').pop().slice(0, 60)}`)); c.on('Target.detachedFromTarget', (e) => workers.delete(e.sessionId));
  c.on('Target.receivedMessageFromTarget', (e) => { const m = JSON.parse(e.message); answers.get(m.id)?.(m.result); });
  await c.send('Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: false, flatten: false }).catch((e) => say('workers not read:', String(e).slice(0, 160)));
  const ask = (sessionId, method) => new Promise((ok) => { const id = ++n; answers.set(id, ok); setTimeout(() => ok(null), 20_000); c.send('Target.sendMessageToTarget', { sessionId, message: JSON.stringify({ id, method }) }).catch(() => ok(null)); });
  const rows = [], start = Date.now(), at = () => +((Date.now() - start) / 60_000).toFixed(2);
  const sample = async () => {
    await c.send('HeapProfiler.collectGarbage'); await c.send('HeapProfiler.collectGarbage');
    const h = await c.send('Runtime.getHeapUsage'), m = Object.fromEntries((await c.send('Performance.getMetrics')).metrics.map((x) => [x.name, x.value]));
    const q = await p.evaluate(() => { const i = window.__soulsEntity?.renderer?.info; return { drawn: i?.render?.frame ?? null, textures: i?.memory?.textures, geometries: i?.memory?.geometries, programs: i?.programs?.length, look: (i?.programs ?? []).filter((x) => String(x.cacheKey).includes('|look:')).length, resources: performance.getEntriesByType('resource').length, marks: performance.getEntriesByType('mark').length, measures: performance.getEntriesByType('measure').length, eye: window.__soulsEntity?.camera?.position?.toArray?.().map((x) => +x.toFixed(2)) }; });
    const others = {}; for (const [id, name] of workers) { await ask(id, 'HeapProfiler.collectGarbage'); const u = await ask(id, 'Runtime.getHeapUsage'); others[`${name} ${id.slice(0, 4)}`] = u ? [MB(u.usedSize), MB(u.backingStorageSize ?? 0)] : null; }
    const row = { min: at(), heapMB: MB(h.usedSize), metricMB: MB(m.JSHeapUsedSize), blinkMB: MB(h.embedderHeapUsedSize ?? 0), buffersMB: MB(h.backingStorageSize ?? 0), nodes: m.Nodes, listeners: m.JSEventListeners, ...q, workers: others }; rows.push(row); say('MEMORY', row); writeFileSync(join(out, 'rows.json'), JSON.stringify(rows, null, 1));
  };
  const files = []; const snap = async (k) => {
    const file = join(work, `at-${k}.heapsnapshot`), w = createWriteStream(file), add = (e) => w.write(e.chunk); c.on('HeapProfiler.addHeapSnapshotChunk', add); const t = Date.now();
    await c.send('HeapProfiler.takeHeapSnapshot', { reportProgress: false }); c.off('HeapProfiler.addHeapSnapshotChunk', add); await new Promise((r) => w.end(r)); files.push(file); say('snapshot', k, `${((Date.now() - t) / 1000).toFixed(1)} s`);
    if (files.length > 1) { const [a, b] = files.slice(-2), name = join(out, `grew-${files.length - 1}.txt`), log = createWriteStream(name); analyses.push(new Promise((ok) => { const q = spawn(process.execPath, ['--max-old-space-size=7000', new URL('./grew.mjs', import.meta.url).pathname, a, b], { stdio: ['ignore', 'pipe', 'pipe'] }); q.stdout.pipe(log, { end: false }); q.stderr.pipe(log, { end: false }); q.on('close', (z) => { log.end(() => { writeFileSync(`${name}.done`, String(z)); say('read', name.split('/').pop(), 'exit', String(z)); ok(); }); }); })); }
  };
  for (let k = 0; k <= total; k += 3) { await wait(start + k * 60_000 - Date.now()); await sample(); if (SNAPS.includes(k)) await snap(k); }
  await p.screenshot({ path: join(out, 'end.png'), timeout: 90_000 }).catch((e) => say('no picture', String(e).slice(0, 100))); say('page errors', errors.length, errors.slice(0, 5));
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1200)); code = 1; }
await Promise.all(analyses); await browser?.close().catch(() => {}); await world?.stop?.().catch(() => {}); say('all down'); writeFileSync(join(out, 'exit'), String(code)); process.exit(code);
