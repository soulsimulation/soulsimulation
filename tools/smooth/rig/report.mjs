// #8085: what a recorded run (rig.mjs) says. Every freeze is given to one hop by the times of the part that ended it:
//   due  the end of the part's half second          -> world    until its file was there
//   file there                                      -> asking   until the page's ask that got it was sent (0 if already sent)
//   asked (or the file there, if later)             -> network  until the page had its bytes
//   bytes                                           -> decoding until the page's thread got the part from the worker
//   part got                                        -> page     until the frame loop had the chunk it completes
// A freeze that ended with word that the world is still, or with one part that covers more than a half second (#9657: the world
// went still after a busy part), is given to none of these hops but to "still": its hops say nothing of the wait before it.
// A hop's excess is its time less that hop's median in the run. The freeze goes to the largest excess, or to "unknown" when
// that is less than half of the freeze.
const FREEZE = 49.5, LONG = 50, TICK_US = 50_000, BEHIND = 300_000, CHUNK = 10, HOPS = ['world', 'asking', 'network', 'decoding', 'page'];
const T = 0, TICK = 1, TARGET = 2, NEWEST = 3, PARTS = 4, TO = 5, MADE = 6, DELAY = 7, DEPICTED = 8, WHO = 9;
const q = (a, f) => { const s = [...a].filter((x) => x !== null && Number.isFinite(x)).sort((x, y) => x - y); return s.length ? s[Math.min(s.length - 1, Math.floor(f * s.length))] : null; };
const r0 = (x) => (x === null || x === undefined ? '-' : Math.round(x)), entityOf = (id) => `v2_${id.replace(/[^0-9a-z]/gi, '_')}`;
export function analyse(run) {
  if (run.c0 && !run.aligned) { // the page's times on the machine's clock, as the edge, the watcher and the browser's own request times are
    const [t0, d0] = run.c0, [t1, d1] = run.c1, fix = (t) => t + d0 + (d1 - d0) * Math.max(0, Math.min(1, (t - t0) / (t1 - t0)));
    for (const k of ['frames', 'parts', 'samples', 'long', 'pointers']) for (const x of run[k]) x[0] = fix(x[0]);
    run.aligned = true;
  }
  const F = run.frames, secs = (F.at(-1)[T] - F[0][T]) / 1000;
  const m = (p) => /\/g\/([0-9a-f]{64})\/(\d+)$/.exec(p), n2 = (p) => { const x = m(p); return x ? [x[1], Number(x[2])] : null; };
  const okNet = run.net.filter((x) => m(x.path) && x.done !== null).map((x) => ({ ...x, g: n2(x.path)[0], n: n2(x.path)[1] }));
  const okAsk = run.asks.filter((x) => m(x.path)).map((x) => ({ ...x, g: n2(x.path)[0], n: n2(x.path)[1] }));
  const words = run.net.filter((x) => /\/\d+\.text$/.test(x.path) && x.done !== null);
  const parts = run.parts.filter((p) => p[0] >= F[0][T] - 3000).map(([at, number, from, to]) => {
    const file = run.files.findLast((f) => f.n === number && f.at <= at + 40), edgeOk = okAsk.findLast((a) => a.n === number && a.status === 200 && a.sent <= at + 40), g = edgeOk?.g ?? file?.g;
    const net = okNet.findLast((x) => x.g === g && x.n === number && x.done <= at + 40 && (!edgeOk || x.done >= edgeOk.sent - 40));
    const tries = okAsk.filter((a) => a.g === g && a.n === number), early = tries.filter((a) => a.status === 404).length;
    const word = net && words.find((w) => w.path.endsWith(`/${g}/${number}.text`) && w.done > net.done && w.done <= at + 40);
    return { at, number, from, to, g, due: to / 1000, file: file && file.g === g ? file.at : null, sent: net?.sent ?? null, done: net?.done ?? null, how: edgeOk?.how ?? null, early, first: tries[0]?.came ?? null, word: word ? word.done - net.done : 0 };
  });
  // when the frame loop had each chunk
  const had = new Map(); for (let i = 1; i < F.length; i++) if (F[i][NEWEST] > F[i - 1][NEWEST]) for (let e = F[i - 1][NEWEST] + CHUNK; e <= F[i][NEWEST]; e += CHUNK) had.set(e, F[i][T]);
  const rows = [];
  for (const [end, t] of had) {
    const p = parts.find((x) => x.to >= end * TICK_US + BEHIND);
    if (!p) continue;
    const row = { end, had: t, p, hop: null };
    if (p.file !== null && p.done !== null) { const t2 = Math.max(p.file, p.sent); row.hop = { world: p.file - p.due, asking: t2 - p.file, network: p.done - t2, decoding: p.at - p.done, page: t - p.at }; }
    rows.push(row);
  }
  const med = Object.fromEntries(HOPS.map((h) => [h, q(rows.filter((r) => r.hop).map((r) => r.hop[h]), 0.5)]));
  const freezes = [];
  const pinned = (f) => f[NEWEST] !== null && f[TICK] >= f[NEWEST];
  for (let i = 0; i < F.length; i++) if (pinned(F[i])) {
    const a = i; while (i < F.length && pinned(F[i])) i++;
    if (i >= F.length) break;
    const ms = F[i][T] - F[a][T], end = F[a][NEWEST] + CHUNK, row = rows.find((r) => r.end === end), z = { t: F[a][T], ms, end, delay: F[a][DELAY], hop: 'unknown', ex: null, why: '' };
    const covers = row ? (row.p.to - row.p.from) / 1e6 : 0;
    if (row && (row.had < row.p.at - 5 || covers > 0.6)) {
      z.hop = 'still'; z.p = row.p; z.why = row.had < row.p.at - 5 ? 'ended by word that the world is still' : `ended by a part that covers ${covers} s`;
    } else if (row?.hop) {
      z.ex = Object.fromEntries(HOPS.map((h) => [h, row.hop[h] - med[h]])); z.p = row.p; z.took = row.hop;
      const [h, x] = Object.entries(z.ex).sort((u, v) => v[1] - u[1])[0];
      if (x >= ms / 2) { z.hop = h; z.why = h === 'asking' ? (row.p.number === 0 ? 'first part of a generation' : row.p.early ? `asked ${row.p.early}x too early` : 'asked late') : h === 'network' ? `${row.p.how}` : h === 'decoding' && row.p.word > x / 2 ? 'its words file' : h === 'world' && row.p.number === 0 ? 'first part of a generation' : ''; }
      else z.why = `largest excess ${h} ${Math.round(x)} ms`;
      if (row.p.number <= 3 || row.p.number >= 239) z.turn = true;
    } else z.why = row ? 'the part\'s file or answer was not seen' : 'no part';
    freezes.push(z);
  }
  const counted = freezes.filter((z) => z.ms >= FREEZE);
  // the walkers: what is drawn against what the world said, once all of it is known
  const tracks = new Map(); for (const [at, id, frame, slot, us, x, y, z] of run.samples) { const e = entityOf(id), t = tracks.get(e) ?? tracks.set(e, []).get(e); t.push({ got: at, us, frame, slot, x: x / 1e6, y: y / 1e6, z: z / 1e6 }); }
  for (const t of tracks.values()) t.sort((a, b) => a.us - b.us);
  const seg = (t, us) => { let lo = 0, hi = t.length - 1; if (!t.length || us < t[0].us || us >= t[hi].us) return null; while (hi - lo > 1) { const k = (lo + hi) >> 1; if (t[k].us <= us) lo = k; else hi = k; } const a = t[lo], b = t[hi]; if (a.frame !== b.frame || a.slot !== null || b.slot !== null) return null; return { a, b, v: Math.hypot(b.x - a.x, b.z - a.z) / ((b.us - a.us) / 1e6) }; };
  const stalls = [], jumps = []; let walked = 0; const spacing = [];
  for (const [bi, body] of run.bodies.entries()) {
    const t = tracks.get(body) ?? tracks.get(body.replace(/_[a-z]$/, '')); if (!t) continue;
    for (let i = 1; i < t.length; i++) { const s = seg(t, t[i - 1].us); if (s && s.v > 0.4) spacing.push((s.b.us - s.a.us) / 1000); }
    let was = null, open = null;
    const close = (now) => { if (open && now - open.t >= FREEZE) stalls.push({ ...open, ms: now - open.t }); open = null; };
    for (const f of F) {
      const w = f[WHO]; let k = -1; for (let i = 0; i < w.length; i += 3) if (w[i] === bi) { k = i; break; }
      if (k < 0) { close(f[T]); was = null; continue; }
      const now = { t: f[T], us: (f[DEPICTED] ?? f[TICK]) * TICK_US, x: w[k + 1], z: w[k + 2] };
      if (was) {
        const s = seg(t, now.us), dt = (now.t - was.t) / 1000, step = Math.hypot(now.x - was.x, now.z - was.z);
        if (s && s.v > 0.4) {
          walked += dt;
          if (step > Math.max(0.12, 4 * s.v * dt)) jumps.push({ t: now.t, body, step, dt });
          if (step < 0.2 * s.v * dt) { open ??= { t: was.t, body, us: now.us, pinned: 0, frames: 0, late: 0, gap: 0 }; open.frames++; open.gap = Math.max(open.gap, now.t - was.t); if (pinned(f)) open.pinned++;
            const madeAt = had.get(Math.ceil((now.us / TICK_US + 1e-6) / CHUNK) * CHUNK); if (madeAt !== undefined && s.b.got > madeAt + 1) open.late++; }
          else close(was.t);
        } else close(was.t);
      }
      was = now;
    }
    close(F.at(-1)[T]);
  }
  for (const s of stalls) s.why = s.pinned >= s.frames / 2 ? 'playhead' : s.late >= s.frames / 2 ? 'late sample' : s.gap > LONG ? 'long frame' : 'unknown';
  const steps = F.slice(1).map((f, i) => f[T] - F[i][T]), long = [];
  F.slice(1).forEach((f, i) => { const ms = f[T] - F[i][T]; if (ms > LONG && f[TICK] > F[i][TICK]) long.push({ t: F[i][T], ms, part: parts.some((p) => p.at >= F[i][T] - 5 && p.at <= f[T]) }); });
  const per10 = (n) => n / secs * 10, count = (l, k) => l.reduce((o, x) => ({ ...o, [k(x)]: (o[k(x)] ?? 0) + 1 }), {});
  return { secs, fps: F.length / secs, steps, parts, rows, med, freezes, counted, stalls, jumps, walked, spacing, long, per10, count, had,
    latency: F.map((f) => f[T] - f[TICK] * TICK_US / 1000), delays: F.map((f) => f[DELAY]) };
}
const said = (o) => Object.entries(o).sort((a, b) => b[1] - a[1]).map(([k, n]) => `${k} ${n}`).join(', ') || 'none';
export function report(runs) {
  const L = [], all = runs.map((r) => [r, analyse(r)]);
  const row = (name, f) => L.push(`| ${name} | ${all.map(([r, a]) => f(r, a)).join(' | ')} |`);
  L.push(`| | ${runs.map((r) => `${r.arm} #${r.n}`).join(' | ')} |`, `|---|${runs.map(() => '---').join('|')}|`);
  row('began (UTC), seconds', (r, a) => `${r.began.slice(11, 19)}, ${a.secs.toFixed(0)}`);
  row('renderer', (r) => r.renderer); row('load, 1 min, before / after', (r) => r.load.map((x) => x.toFixed(1)).join(' / '));
  row('trips to the edge', (r) => (typeof r.trips === 'string' ? r.trips : 'fixed'));
  row('frames a second; frame p50 / p95 / p99 / max, ms', (r, a) => `${a.fps.toFixed(1)}; ${[0.5, 0.95, 0.99, 1].map((f) => q(a.steps, f).toFixed(0)).join(' / ')}`);
  row('**freezes per 10 s** (shorter holds)', (r, a) => `**${a.per10(a.counted.length).toFixed(2)}** (${a.per10(a.freezes.length - a.counted.length).toFixed(2)})`);
  row('freezes; length p50 / p95 / max, ms', (r, a) => `${a.counted.length}; ${[0.5, 0.95, 1].map((f) => r0(q(a.counted.map((z) => z.ms), f))).join(' / ')}`);
  row('frozen time, ms a minute', (r, a) => r0(a.counted.reduce((s, z) => s + z.ms, 0) / a.secs * 60));
  for (const h of [...HOPS, 'still', 'unknown']) row(`- ${h}`, (r, a) => { const z = a.counted.filter((x) => x.hop === h); return z.length ? `${z.length} (${r0(z.reduce((s, x) => s + x.ms, 0))} ms): ${said(a.count.call(null, z, (x) => x.why || '-'))}` : '0'; });
  const some = (a, l) => `${l.length} (${r0(l.reduce((s, z) => s + z.ms, 0))} ms; longest ${r0(q(l.map((z) => z.ms), 1))})`;
  row('**freezes at a change of generation** (its parts 239 to 3); changes in the run', (r, a) => `${some(a, a.counted.filter((z) => z.turn))}; ${r.gens.length}`);
  row('**ordinary freezes**; per 10 s', (r, a) => { const l = a.counted.filter((z) => !z.turn); return `${some(a, l)}; ${a.per10(l.length).toFixed(2)}`; });
  const gaps = (a, turn) => a.parts.slice(1).flatMap((p, i) => (turn === (p.number === 0) ? [p.at - a.parts[i].at] : []));
  row('parts that cover more than a half second; words that the world is still', (r, a) => `${a.parts.filter((p) => p.to - p.from > 600_000).length}; ${r.pointers.filter((p) => p[2] !== null && p[1] !== null && p[2] - p[1] >= 500_000).length}`);
  row('gap before a part, ms: a generation\'s first, each; any other, p50 / p95 / max', (r, a) => `${gaps(a, true).map(r0).join(', ') || '-'}; ${[0.5, 0.95, 1].map((f) => r0(q(gaps(a, false), f))).join(' / ')}`);
  row('a generation\'s first part: its file, ms after it was due, each', (r, a) => a.parts.filter((p) => p.number === 0 && p.file !== null).map((p) => r0(p.file - p.due)).join(', ') || '-');
  row('a part\'s way, median / p95 ms: ' + HOPS.join(', '), (r, a) => HOPS.map((h) => `${r0(a.med[h])} / ${r0(q(a.rows.filter((x) => x.hop).map((x) => x.hop[h]), 0.95))}`).join(', '));
  row('walker hitches per 10 s walked; walked, s', (r, a) => `${(a.stalls.length / a.walked * 10).toFixed(2)}; ${a.walked.toFixed(0)}`);
  row('- by cause; length p50 / max', (r, a) => `${said(a.count(a.stalls, (s) => s.why))}; ${r0(q(a.stalls.map((s) => s.ms), 0.5))} / ${r0(q(a.stalls.map((s) => s.ms), 1))}`);
  row('walker jumps; samples in a chunk already made; sample spacing p50 / p95 / max', (r, a) => `${a.jumps.length}; ${r.view.lateSamples}; ${[0.5, 0.95, 1].map((f) => r0(q(a.spacing, f))).join(' / ')}`);
  row('long frames per 10 s (longest); with a part in them', (r, a) => `${a.per10(a.long.length).toFixed(2)} (${r0(q(a.long.map((x) => x.ms), 1))}); ${a.long.filter((x) => x.part).length} of ${a.long.length}`);
  row('behind the world, ms, p50 / p95; play delay, ticks, p50 / max', (r, a) => `${r0(q(a.latency, 0.5))} / ${r0(q(a.latency, 0.95))}; ${q(a.delays, 0.5)} / ${q(a.delays, 1)}`);
  row('asks by number / too early / looks at the origin / fallbacks', (r) => `${r.view.direct} / ${r.view.early} / ${r.view.looks} / ${r.view.fallbacks}`);
  row('page clock against the machine\'s, ms, start / end', (r) => (r.c0 ? `${r.c0[1].toFixed(1)} / ${r.c1[1].toFixed(1)}` : 'not read'));
  row('page errors; stream error', (r) => `${r.errors.length}; ${r.view.error ? r.view.error.slice(0, 80) : 'none'}`);
  for (const [r, a] of all) { L.push('', `${r.arm} #${r.n}, every freeze of 50 ms or more (ms; excess of each hop over its median):`);
    for (const z of a.counted) L.push(`  +${((z.t - r.frames[0][T]) / 1000).toFixed(1)} s, ${r0(z.ms)} ms, ${z.hop}${z.why ? ` (${z.why})` : ''}; part ${z.p?.number ?? '-'}; ${z.ex ? HOPS.map((h) => `${h} ${z.ex[h] >= 0 ? '+' : ''}${r0(z.ex[h])}`).join(', ') : '-'}; delay ${z.delay}${z.turn ? '; change of generation' : ''}`); }
  return L.join('\n');
}
