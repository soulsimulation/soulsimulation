// Preloaded into every Node process of a memory run (NODE_OPTIONS=--import): one line every 10 s of the process's own
// V8 figures to $MEMFLAT_NODE/<pid>.jsonl, so a growth in proportional set size can be told apart into heap, buffers
// and neither. A heap's floor (the least of a few minutes) is what it holds; the rest is not yet collected.
import { appendFileSync } from 'node:fs';
import { isMainThread } from 'node:worker_threads';

const dir = process.env.MEMFLAT_NODE;
if (dir && isMainThread) {
  const mb = (b) => Math.round(b / 10485.76) / 100;
  const what = process.argv.slice(1, 3).map((x) => x.split('/').at(-1)).join(' ');
  setInterval(() => {
    const u = process.memoryUsage();
    try { appendFileSync(`${dir}/${process.pid}.jsonl`, `${JSON.stringify({ at: Date.now(), what, heap: mb(u.heapUsed), total: mb(u.heapTotal), external: mb(u.external), buffers: mb(u.arrayBuffers), rss: mb(u.rss) })}\n`); } catch { /* the run is over */ }
  }, 10_000).unref();
}
