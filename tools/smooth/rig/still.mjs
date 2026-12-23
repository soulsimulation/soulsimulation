// #9657 on the real page: one walker that walks, stands 1 to 5 s and walks on, and a balloon on its course. What a viewer sees
// at each standstill: whether the picture's time stops (frame after frame the same tick) from the walker's last step until
// 3 s after its next one, whether the walker jumps, and whether the balloon stands while its course moves.
const q = (a, f) => { const s = [...a].sort((x, y) => x - y); return s.length ? s[Math.min(s.length - 1, Math.floor(f * s.length))] : null; };
const r0 = (x) => (x === null || x === undefined ? '-' : Math.round(x)), TICK_US = 50_000;
export function spells(run) {
  const moves = [], of = new Map();
  for (const x of run.samples) { const l = of.get(x[1]) ?? of.set(x[1], []).get(x[1]); l.push({ us: x[4], x: x[5] / 1e6, z: x[7] / 1e6 }); }
  for (const S of of.values()) { S.sort((a, b) => a.us - b.us); for (let i = 1; i < S.length; i++) if (Math.hypot(S[i].x - S[i - 1].x, S[i].z - S[i - 1].z) > 0.02 && S[i].us - S[i - 1].us <= 1_000_000) moves.push([S[i - 1].us, S[i].us]); }
  moves.sort((a, b) => a[0] - b[0]);
  const out = []; for (let i = 1; i < moves.length; i++) if (moves[i][0] - moves[i - 1][1] >= 700_000) out.push({ stop: moves[i - 1][1], wake: moves[i][0] });
  return out;
}
export function still(run) {
  const F = run.frames, rows = [], sp = spells(run).filter((s) => s.stop / TICK_US > F[0][1] + 20 && s.wake / TICK_US + 60 < F.at(-1)[1]);
  const walker = run.bodies.map((b, i) => [F.filter((f) => { for (let k = 0; k < f[9].length; k += 3) if (f[9][k] === i) return true; return false; }).length, i]).sort((a, b) => b[0] - a[0])[0]?.[1];
  const at = (f) => { for (let k = 0; k < f[9].length; k += 3) if (f[9][k] === walker) return [f[9][k + 1], f[9][k + 2]]; return null; };
  const holds = (G, same) => { const l = []; for (let i = 1; i < G.length; i++) { const a = i - 1; while (i < G.length && same(G[a], G[i])) i++; const ms = G[i - 1][0] - G[a][0]; if (ms > 49.5) l.push(ms); } return l; };
  for (const s of sp) {
    const from = s.stop / TICK_US - 10, wake = s.wake / TICK_US, G = F.filter((f) => f[1] >= from && f[1] <= wake + 60);
    const calm = G.filter((f) => f[1] <= wake), after = G.filter((f) => f[1] > wake - 2), same = (a, b) => b[1] - a[1] < 1e-6;
    const jumps = []; for (let i = 1; i < G.length; i++) { const a = at(G[i - 1]), b = at(G[i]); if (!a || !b) continue; const step = Math.hypot(a[0] - b[0], a[1] - b[1]), dt = Math.max(1 / 60, (G[i][0] - G[i - 1][0]) / 1000); if (step > Math.max(0.12, 4 * 1.4 * dt)) jumps.push(step); }
    const rate = []; for (let i = 0, k = 0; i < G.length; i++) { while (k < G.length && G[k][0] < G[i][0] + 500) k++; if (k < G.length) rate.push((G[k][1] - G[i][1]) / 20 / ((G[k][0] - G[i][0]) / 1000)); }
    // the balloon: its place against the picture's time, in frames where it moves before and after
    const ride = []; for (let k = 0; k < (G[0]?.[10]?.length ?? 0); k += 4) { const P = G.filter((f) => f[10][k] === G[0][10][k]), moved = (a, b) => Math.hypot(a[10][k + 1] - b[10][k + 1], a[10][k + 2] - b[10][k + 2], a[10][k + 3] - b[10][k + 3]);
      if (P.length > 2 && moved(P[0], P.at(-1)) > 3) ride.push(...holds(P, (a, b) => moved(a, b) < 1e-4)); }
    rows.push({ s: (s.wake - s.stop) / 1e6, at: calm.length ? holds(calm, same) : [], woke: holds(after, same), all: holds(G, same), jumps, ride, slow: q(rate, 0), fast: q(rate, 1) });
  }
  const line = (name, l) => { const h = l.map((r) => Math.max(0, ...r.all)).filter((x) => x > 0), c = l.filter((r) => r.at.length), w = l.filter((r) => r.woke.length), j = l.flatMap((r) => r.jumps), rd = l.flatMap((r) => r.ride);
    return `| ${run.arm} | ${name} | ${l.length} | ${c.length} | ${w.length} | ${h.length} (${r0(q(h, 0.5))}, ${r0(q(h, 1))}) | ${r0(l.flatMap((r) => r.all).reduce((a, b) => a + b, 0) / Math.max(1, l.length))} | ${j.length} (${r0((q(j, 1) ?? 0) * 100)} cm) | ${rd.length} (${r0(q(rd, 1))}) | ${q(l.map((r) => r.slow), 0)?.toFixed(2)} / ${q(l.map((r) => r.fast), 1)?.toFixed(2)} |`; };
  const by = [['under 1.5 s', 0, 1.5], ['1.5 to 2.6 s', 1.5, 2.6], ['2.6 to 4 s', 2.6, 4], ['over 4 s', 4, 1e9]];
  return [`renderer ${run.renderer}, load ${run.load.map((x) => x.toFixed(1))}, ${F.length} frames in ${r0((F.at(-1)[0] - F[0][0]) / 1000)} s, frame gap p95 ${r0(q(F.slice(1).map((f, i) => f[0] - F[i][0]), 0.95))} ms, parts ${run.parts.length}, words of standing ${run.pointers.filter((p) => p[2] !== null).length}, page errors ${run.errors.length}`,
    '| page | still for | standstills | picture stopped before waking | in the 3 s after | any stop (median, longest ms) | stopped ms each | walker jumps (largest) | balloon stops (longest ms) | slowest / fastest |', '|---|---|---|---|---|---|---|---|---|---|',
    ...by.map(([n, a, b]) => [n, rows.filter((r) => r.s >= a && r.s < b)]).filter(([, l]) => l.length).map(([n, l]) => line(n, l)), line('all', rows)].join('\n');
}
