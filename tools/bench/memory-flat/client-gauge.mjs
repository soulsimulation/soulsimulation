// Trial for #8107, never merged. Preloaded into a Soul client's process (--import): every 5 s its V8 figures by space, a
// line at each whole collection, and, at GAUGE_GC (seconds after the start, comma separated), a forced one with what it left.
import { appendFileSync } from 'node:fs';
import { PerformanceObserver, constants } from 'node:perf_hooks';
import { getHeapSpaceStatistics, getHeapStatistics, setFlagsFromString } from 'node:v8';
import { runInNewContext } from 'node:vm';
import { isMainThread } from 'node:worker_threads';
const file = process.env.GAUGE_OUT;
if (file && isMainThread && process.argv[1]?.endsWith('daemon.mjs')) {
  const mb = (b) => Math.round(b / 104857.6) / 10, t0 = Date.now(), put = (o) => { try { appendFileSync(file, `${JSON.stringify({ at: Date.now(), s: Math.round((Date.now() - t0) / 1000), ...o })}\n`); } catch { /* over */ } };
  const read = () => { const u = process.memoryUsage(), h = getHeapStatistics(), c = process.cpuUsage(), sp = Object.fromEntries(getHeapSpaceStatistics().map((x) => [x.space_name.replace('_space', ''), [mb(x.space_used_size), mb(x.space_size)]]).filter(([, v]) => v[1] > 0));
    return { rss: mb(u.rss), heap: mb(u.heapUsed), total: mb(u.heapTotal), external: mb(u.external), buffers: mb(u.arrayBuffers), malloced: mb(h.malloced_memory), limit: mb(h.heap_size_limit), cpu: Math.round((c.user + c.system) / 1e4) / 100, sp }; };
  const n = { minor: 0, major: 0, inc: 0, minorMs: 0, majorMs: 0 };
  new PerformanceObserver((l) => { for (const e of l.getEntries()) { const k = e.detail?.kind; if (k === constants.NODE_PERFORMANCE_GC_MINOR) { n.minor++; n.minorMs += e.duration; } else if (k === constants.NODE_PERFORMANCE_GC_MAJOR) { n.major++; n.majorMs += e.duration; put({ gc: 'major', ms: Math.round(e.duration), flags: e.detail.flags, heap: mb(process.memoryUsage().heapUsed) }); } else n.inc++; } }).observe({ entryTypes: ['gc'] });
  put({ start: true, argv: process.execArgv.filter((x) => !/import/.test(x)), node: process.version, ...read() });
  setInterval(() => put({ ...read(), n: { ...n, minorMs: Math.round(n.minorMs), majorMs: Math.round(n.majorMs) } }), 5000).unref();
  for (const s of (process.env.GAUGE_GC ?? '').split(',').filter(Boolean).map(Number)) setTimeout(() => {
    setFlagsFromString('--expose-gc'); const gc = runInNewContext('gc');
    put({ forced: 'before', ...read() }); gc(); gc(); put({ forced: 'after', ...read() });
    setTimeout(() => put({ forced: 'after 10 s', ...read() }), 10_000).unref();
  }, s * 1000).unref();
}
