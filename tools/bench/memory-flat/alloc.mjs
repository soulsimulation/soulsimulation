// Preloaded (--import) into a Node process: what allocates, whether it is kept or not. From $ALLOC_FROM_S seconds for
// $ALLOC_FOR_S, every ~64 KB allocated is sampled with its stack; the functions that allocated most go to $ALLOC_OUT.
import { writeFileSync } from 'node:fs';
import { Session } from 'node:inspector';
import { isMainThread } from 'node:worker_threads';
if (isMainThread && process.env.ALLOC_OUT) {
  const s = new Session(), from = Number(process.env.ALLOC_FROM_S ?? 0) * 1000, long = Number(process.env.ALLOC_FOR_S ?? 60) * 1000;
  const start = () => { s.connect(); s.post('HeapProfiler.enable'); s.post('HeapProfiler.startSampling', { samplingInterval: 65536, includeObjectsCollectedByMajorGC: true, includeObjectsCollectedByMinorGC: true }); setTimeout(stop, long).unref(); };
  const stop = () => s.post('HeapProfiler.stopSampling', (e, r) => {
    if (e) return;
    const own = new Map(), under = new Map();
    const at = (c) => `${c.functionName || '(top)'} ${c.url.split('/').slice(-2).join('/')}:${c.lineNumber + 1}`;
    const walk = (n, above) => { const k = at(n.callFrame), mine = n.selfSize ?? n.sampledSize ?? 0; let all = mine; own.set(k, (own.get(k) ?? 0) + mine); const seen = above.has(k); if (!seen) above.add(k); for (const c of n.children) all += walk(c, above); if (!seen) { above.delete(k); under.set(k, (under.get(k) ?? 0) + all); } return all; };
    const total = walk(r.profile.head, new Set()), mb = (b) => (b / 1048576).toFixed(1).padStart(8);
    const top = (m) => [...m].sort((a, b) => b[1] - a[1]).slice(0, 45).map(([k, b]) => `${mb(b)} ${k}`).join('\n');
    writeFileSync(process.env.ALLOC_OUT, `allocated ${mb(total)} MB in ${long / 1000} s\n\nby the function itself\n${top(own)}\n\nwith what it called\n${top(under)}\n`);
    s.disconnect();
  });
  if (from) setTimeout(start, from).unref(); else start();
}
