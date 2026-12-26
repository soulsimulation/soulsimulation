// #8116: pure parts of the page bench (page.mjs): frame times, costs of a processor profile, the owner's bars, the table.

const r1 = (x) => (x == null || !Number.isFinite(x) ? null : +x.toFixed(1));
export const quantile = (a, p) => { if (!a.length) return null; const s = [...a].sort((x, y) => x - y); return s[Math.min(s.length - 1, Math.max(0, Math.ceil(s.length * p) - 1))]; };
export const median = (a) => { const s = a.filter((x) => x != null).sort((x, y) => x - y); return s.length ? (s[(s.length - 1) >> 1] + s[s.length >> 1]) / 2 : null; };

/** requestAnimationFrame timestamps (ms) as frame times, and those in which, or up to 20 ms before
 *  which, a stream part reached the page (`parts`, ms) against the rest: whether handling a part makes a long frame. */
export function frameStats(ts, parts = []) {
  const iv = ts.slice(1).map((t, i) => [t, t - ts[i]]), all = iv.map(([, d]) => d), span = ts.length > 1 ? ts.at(-1) - ts[0] : 0;
  let k = 0;
  const at = [...parts].sort((a, b) => a - b), near = [], far = [];
  for (const [end, d] of iv) { while (k < at.length && at[k] < end - d - 20) k++; (k < at.length && at[k] <= end ? near : far).push(d); }
  return { frames: iv.length, fps: span > 0 ? r1(iv.length * 1000 / span) : null, p50: r1(quantile(all, 0.5)), p95: r1(quantile(all, 0.95)), p99: r1(quantile(all, 0.99)), worst: all.length ? r1(Math.max(...all)) : null, over50: all.filter((x) => x > 50).length,
    parts: at.length, partP95: r1(quantile(near, 0.95)), otherP95: r1(quantile(far, 0.95)) };
}

/** A V8 processor profile (CDP `Profiler.stop`) → the share of its busy time by function and by source file (self time)
 *  and by function with what it calls; `name` maps a built script's position to a source one. */
export function costs(profile, { name = (f) => ({ fn: f.functionName || '(anonymous)', file: (f.url || '').split('/').pop().replace(/[?#].*$/, '') }), top = 15 } = {}) {
  const nodes = new Map(profile.nodes.map((x) => [x.id, x])), parent = new Map(), named = new Map();
  for (const x of profile.nodes) { for (const c of x.children ?? []) parent.set(c, x.id); named.set(x.id, name(x.callFrame)); }
  const self = new Map(), files = new Map(), incl = new Map();
  let total = 0, idle = 0;
  const add = (m, k, v) => m.set(k, (m.get(k) ?? 0) + v), label = (n) => (n.file ? `${n.fn} (${n.file})` : n.fn);
  profile.samples.forEach((id, i) => {
    const ms = (profile.timeDeltas[i] ?? 0) / 1000, n = named.get(id);
    if (!nodes.has(id)) return;
    total += ms;
    if (n.fn === '(idle)') { idle += ms; return; }
    add(self, label(n), ms); add(files, n.file || n.fn, ms);
    const seen = new Set();
    for (let at = id; at != null; at = parent.get(at)) { const k = label(named.get(at)); if (k !== '(root)' && !seen.has(k)) { seen.add(k); add(incl, k, ms); } }
  });
  const busy = total - idle, list = (m) => [...m].sort((a, b) => b[1] - a[1]).slice(0, top).map(([what, ms]) => ({ what, ms: Math.round(ms), share: busy ? +(ms / busy).toFixed(3) : null }));
  return { totalMs: Math.round(total), busy: total ? +(busy / total).toFixed(3) : null, files: list(files), self: list(self), inclusive: list(incl) };
}

/** The owner's bars (13 Dec 2026): 50 Souls at 60 frames a second on a mid laptop (p50 ≤ 16.7 ms, p95 ≤ 33 ms) and 30 on
 *  a phone; 200 at 30 on a mid laptop. A mid laptop is read as the processor slowed twice, a phone four times.
 *  → true | false, or null where there is no bar. Half a millisecond is allowed for the display's own rounding. */
export function meets({ souls, tier }, { p50, p95 }) {
  if (p50 == null) return null;
  if (souls === 50 && tier === 'laptop') return p50 <= 17.2 && p95 <= 33.8;
  if ((souls === 50 && tier === 'phone') || (souls === 200 && tier === 'laptop')) return p50 <= 33.8;
  return null;
}

/** The report's table: one row per arm, each number the median of its repeats, the worst frame the worst of them. */
export function table(rows) {
  const arms = new Map();
  for (const r of rows) { const k = [r.souls, r.tier, r.camera, r.variant ?? ''].join('|'); arms.set(k, [...(arms.get(k) ?? []), r]); }
  const L = ['| Souls | page | view | in view | bodies posed a frame | frame p50 / p95 / p99 / worst, ms | long tasks: count a minute / ms a second / worst | card lifts, s | last plain figure is a body, s after the card | first move, s | draws | triangles, k | JS heap, MB | geometries / textures | KB/s read | bar |', '|---:|---|---|---:|---:|---|---|---|---:|---:|---:|---:|---:|---|---:|---|'];
  for (const g of arms.values()) {
    const ok = g.filter((r) => !r.error), x = ok[0];
    if (!x) { L.push(`| ${g[0].souls} | ${g[0].tier} | ${g[0].camera} | failed: ${String(g[0].error).slice(0, 80).replaceAll('|', '/')} |`); continue; }
    const m = (f) => median(ok.map(f)), max = (f) => Math.max(...ok.map(f)), bar = meets(x, { p50: m((r) => r.frame.p50), p95: m((r) => r.frame.p95) });
    L.push(`| ${x.souls} | ${x.tier}${x.variant ? ` ${x.variant}` : ''} | ${x.camera} | ${Math.round(m((r) => r.inView) ?? 0)} | ${ok.some((r) => r.posed?.mean != null) ? r1(m((r) => r.posed?.mean ?? 0)) : '-'} | ${r1(m((r) => r.frame.p50))} / ${r1(m((r) => r.frame.p95))} / ${r1(m((r) => r.frame.p99))} / ${r1(max((r) => r.frame.worst))} | ${r1(m((r) => r.long.perMinute))} / ${r1(m((r) => r.long.msPerS))} / ${max((r) => r.long.worst)} | ${ok.map((r) => r.cardS ?? '-').join(', ')} | ${ok.map((r) => r.plainLeft ? `${r.plainLeft} left` : r.plainGoneAfterCardS ?? '-').join(', ')}${x.followedAfterCardS != null ? ` (followed: ${ok.map((r) => r.followedAfterCardS ?? '-').join(', ')}; within 15 m of the camera: ${ok.map((r) => r.nearAfterCardS ?? '-').join(', ')})` : ''} | ${r1(m((r) => r.firstMoveS))} | ${Math.round(m((r) => r.draws.p50))} | ${Math.round(m((r) => r.draws.trisK))} | ${Math.round(m((r) => r.heapMb))} | ${m((r) => r.geometries)} / ${m((r) => r.textures)} | ${Math.round(m((r) => r.readKbS))} | ${bar === null ? '-' : bar ? 'met' : 'missed'} |`);
  }
  return L.join('\n');
}
