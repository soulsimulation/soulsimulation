// What holds a page after its start card: every frame over 50 ms in the first 10 s, by size, with what the page's script and the card's process did in it.
// Opens a world as a visitor, with a build of this checkout (names kept) laid over it (serve.mjs). Nobody is signed in, nothing is sent.
//   node holds.mjs --world <address> --dist <build> --out <folder> [--visits 3] [--seconds 10]
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'; import { loadavg } from 'node:os'; import { join, resolve } from 'node:path'; import { parseArgs } from 'node:util';
import { browsersPath, launchArgs, resolvePlaywright } from '../playtest/lib/platform.mjs'; import { serveBuild } from './serve.mjs';
const { values: o } = parseArgs({ options: { world: { type: 'string' }, dist: { type: 'string' }, out: { type: 'string' }, query: { type: 'string', default: '' }, visits: { type: 'string', default: '3' }, seconds: { type: 'string', default: '10' } } });
readFileSync(join(resolve(o.dist), 'index.html'));   // no build, no run
const out = resolve(o.out), S = Number(o.seconds) * 1000, sleep = (ms) => new Promise((r) => setTimeout(r, ms)); mkdirSync(out, { recursive: true }); browsersPath();
const sentIn = (sent, a, b) => { const l = sent.filter(([t]) => t >= a && t <= b), by = new Map(); for (const [, ms, path, bytes, n] of l) { const x = by.get(path) ?? { path, shapes: 0, ms: 0, kB: 0, drawn: 0 }; x.shapes++; x.ms += ms; x.kB += bytes / 1024; x.drawn += n; by.set(path, x); }
  return { shapes: l.length, ms: Math.round(l.reduce((n, x) => n + x[1], 0)), kB: Math.round(l.reduce((n, x) => n + x[3], 0) / 1024), most: [...by.values()].sort((x, y) => y.ms - x.ms).slice(0, 25).map((x) => `${x.ms.toFixed(1)} ms ${x.shapes}x ${Math.round(x.kB)} kB ${x.path}`) }; };
const browser = await resolvePlaywright().chromium.launch({ args: launchArgs().args }), all = [];
for (let v = 0; v < Number(o.visits); v++) {
  const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, serviceWorkers: 'block' });
  try {
    await serveBuild(ctx, { world: o.world, dist: resolve(o.dist) }); const p = await ctx.newPage(), cdp = await ctx.newCDPSession(p);
    await p.addInitScript(() => { const F = (window.__frames = []); let was = 0; const f = () => { const t = performance.now(); if (was && t - was > 50) F.push([was, t]); was = t; requestAnimationFrame(f); }; requestAnimationFrame(f); });
    await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 250 }); await cdp.send('Performance.enable');
    await browser.startTracing(p, { categories: ['gpu', 'toplevel', 'disabled-by-default-gpu.service', 'v8.gc', 'blink.user_timing', 'devtools.timeline'] });
    await p.goto(`${o.world}?${['appcdn=0', o.query].filter(Boolean).join('&')}`, { waitUntil: 'commit', timeout: 60_000 }); await cdp.send('Profiler.start');
    await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 120_000 }); await sleep(S + 500);
    const { profile } = await cdp.send('Profiler.stop'), trace = JSON.parse((await browser.stopTracing()).toString()).traceEvents;
    const nav = (await cdp.send('Performance.getMetrics')).metrics.find((m) => m.name === 'NavigationStart').value * 1e6;   // the same clock as the samples and the trace, in microseconds
    const { frames, card, marks, sent } = await p.evaluate(() => ({ sent: window.__sent ?? [], frames: window.__frames, card: performance.getEntriesByName('sim:card-done')[0].startTime, marks: performance.getEntriesByType('mark').map((m) => [m.name, Math.round(m.startTime)]) }));
    const nodes = new Map(profile.nodes.map((n) => [n.id, n])), up = new Map(); for (const n of profile.nodes) for (const c of n.children ?? []) up.set(c, n.id);
    const label = (n) => { const c = n.callFrame, f = c.url.split('/').pop().split('?')[0].replace(/-[\w-]{8}\.js$/, ''); return `${c.functionName || '(no name)'}${f ? ` ${f}:${c.lineNumber + 1}` : ''}`; };
    const names = new Map(trace.filter((e) => e.name === 'thread_name' || e.name === 'process_name').map((e) => [`${e.name[0]}${e.pid}${e.name === 'thread_name' ? '/' + e.tid : ''}`, e.args.name]));
    const at = []; let t = profile.startTime; profile.samples.forEach((s, i) => { t += profile.timeDeltas[i]; at.push([(t - nav) / 1000, s, (profile.timeDeltas[i + 1] ?? 0) / 1000]); });
    const holds = frames.filter(([a, b]) => b > card && a < card + S).map(([a, b]) => {
      const self = new Map(), whole = new Map(); for (const [x, s, ms] of at) { if (x < a || x > b) continue; const n = nodes.get(s); self.set(label(n), (self.get(label(n)) ?? 0) + ms); const seen = new Set(); for (let i = s; i !== undefined; i = up.get(i)) seen.add(label(nodes.get(i))); for (const l of seen) whole.set(l, (whole.get(l) ?? 0) + ms); }
      const top = (m, n) => [...m].sort((x, y) => y[1] - x[1]).filter((x) => x[1] > 3 && x[0] !== '(root)').slice(0, n).map(([l, ms]) => `${Math.round(ms)} ${l}`);
      const elsewhere = trace.filter((e) => e.ph === 'X' && e.dur > 8000).map((e) => ({ e, from: (e.ts - nav) / 1000 })).filter(({ e, from }) => from < b && from + e.dur / 1000 > a).map(({ e, from }) => ({ ms: Math.round(Math.min(b, from + e.dur / 1000) - Math.max(a, from)), what: `${names.get('p' + e.pid) ?? e.pid}/${names.get(`t${e.pid}/${e.tid}`) ?? e.tid}: ${e.name}` })).sort((x, y) => y.ms - x.ms);
      const uniq = []; for (const x of elsewhere) if (!uniq.some((u) => u.what === x.what)) uniq.push(x);
      return { ms: Math.round(b - a), after: Math.round(a - card), self: top(self, 12), whole: top(whole, 40), sent: sentIn(sent, a, b), trace: uniq.slice(0, 16).map((x) => `${x.ms} ${x.what}`), marks: marks.filter((m) => m[1] >= a - 5 && m[1] <= b + 5).map((m) => m[0]) };
    }).sort((x, y) => y.ms - x.ms);
    all.push({ visit: v + 1, card: Math.round(card), load: loadavg()[0], holds }); console.log('visit', v + 1, 'card', Math.round(card), 'load', loadavg()[0].toFixed(1), holds.map((h) => `${h.ms}@${h.after}`).join(' ')); await p.screenshot({ path: join(out, `end-${v + 1}.png`) }).catch(() => {});
  } catch (e) { console.log('visit', v + 1, 'FAILED', String(e.stack ?? e).slice(0, 400)); }
  writeFileSync(join(out, 'holds.json'), JSON.stringify(all, null, 1)); await ctx.close().catch(() => {});
}
await Promise.race([browser.close().catch(() => {}), sleep(8000)]); process.exit();
