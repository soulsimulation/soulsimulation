// Who holds the page's memory: a heap snapshot of the page and of every worker, summed by what holds the large arrays.
import { writeFileSync } from 'node:fs'; import { join } from 'node:path';
/** The path of owners up to the window, shortest first (breadth-first from the roots). */
export function holders(text, least = 400_000) {
  const s = JSON.parse(text), { meta } = s.snapshot, nf = meta.node_fields, ef = meta.edge_fields, N = nf.length, E = ef.length, T = meta.node_types[0], ET = meta.edge_types[0], { nodes, edges, strings } = s;
  const at = Object.fromEntries(nf.map((k, i) => [k, i])), ae = Object.fromEntries(ef.map((k, i) => [k, i])), n = nodes.length / N, first = new Uint32Array(n + 1); for (let i = 0, e = 0; i < n; i++) { first[i] = e; e += nodes[i * N + at.edge_count]; first[i + 1] = e; }
  const from = new Int32Array(n).fill(-1), by = new Int32Array(n).fill(-1), queue = new Uint32Array(n); let h = 0, t = 1; from[0] = 0;
  while (h < t) { const i = queue[h++]; for (let e = first[i]; e < first[i + 1]; e++) { const type = ET[edges[e * E + ae.type]]; if (type === 'weak') continue; const to = edges[e * E + ae.to_node] / N; if (from[to] < 0) { from[to] = i; by[to] = e; queue[t++] = to; } } }
  const name = (i) => String(strings[nodes[i * N + at.name]]).slice(0, 50), step = (i) => { const e = by[i], type = ET[edges[e * E + ae.type]], k = edges[e * E + ae.name_or_index]; return type === 'element' || type === 'hidden' ? '[]' : '.' + strings[k]; };
  const path = (i) => { const p = []; for (let k = i, d = 0; k > 0 && d < 40; k = from[k], d++) p.unshift(step(k) + (/^(Object|Array|system|\(|Map|Set)/.test(name(k)) ? '' : ':' + name(k))); return p.join('').replace(/\.(table|elements|properties|context|backing_store|buffer|internal\w*)(?=[.\[:]|$)/g, '').replace(/(\[\])+/g, '[]').slice(-330); };
  const sums = new Map(), kinds = new Map(); let total = 0; for (let i = 0; i < n; i++) { const size = nodes[i * N + at.self_size], k = T[nodes[i * N + at.type]]; total += size; const key = k === 'native' || k === 'hidden' || k === 'array' ? k + ' ' + name(i) : k; kinds.set(key, (kinds.get(key) ?? 0) + size); if (size >= least) { const p = path(i), x = sums.get(p) ?? { MB: 0, n: 0 }; x.MB += size / 1e6; x.n++; sums.set(p, x); } }
  return { totalMB: total / 1e6, kinds: [...kinds].sort((a, b) => b[1] - a[1]).slice(0, 14).map(([k, v]) => [k, +(v / 1e6).toFixed(1)]), large: [...sums].sort((a, b) => b[1].MB - a[1].MB).slice(0, 60).map(([p, x]) => `${x.MB.toFixed(1)} MB x${x.n} ${p}`) };
}
async function shot(send, on) { const parts = []; const off = on((c) => parts.push(c)); await send('HeapProfiler.takeHeapSnapshot', { reportProgress: false, captureNumericValue: false }); off(); return parts.join(''); }
export async function heldBy(browser, page, file) {
  const cdp = await page.context().newCDPSession(page), out = {}; const on = (f) => { const l = (e) => f(e.chunk); cdp.on('HeapProfiler.addHeapSnapshotChunk', l); return () => cdp.off('HeapProfiler.addHeapSnapshotChunk', l); };
  out.workers = []; for (const w of page.workers()) { try { const m = await Promise.race([w.evaluate(() => ({ at: self.location.href.slice(0, 80), js: performance.memory?.usedJSHeapSize })), new Promise((r) => setTimeout(() => r('silent'), 3000))]); out.workers.push(m); } catch (e) { out.workers.push(String(e).slice(0, 80)); } }
  await cdp.send('HeapProfiler.collectGarbage'); const text = await shot((m, p) => cdp.send(m, p), on); out.snapshotMB = text.length / 1e6; Object.assign(out, holders(text)); writeFileSync(file, JSON.stringify(out, null, 1)); return out;
}
