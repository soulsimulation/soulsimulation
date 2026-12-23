// #8108: what one arm of the fifty-Souls load measured, from its records alone (no world, no client): the numbers a
// reader judges, and the table row. Times are milliseconds unless a name says otherwise.

const num = (xs) => xs.filter((x) => Number.isFinite(x)).sort((a, b) => a - b);
/** The q-th quantile of `xs` (nearest rank), or null. */
export const quantile = (xs, q) => { const s = num(xs); return s.length ? s[Math.min(s.length - 1, Math.ceil(q * s.length) - 1 < 0 ? 0 : Math.ceil(q * s.length) - 1)] : null; };
const round = (x, d = 0) => (Number.isFinite(x) ? Math.round(x * 10 ** d) / 10 ** d : null);
const spread = (xs, d = 0) => ({ n: num(xs).length, p50: round(quantile(xs, 0.5), d), p95: round(quantile(xs, 0.95), d), p99: round(quantile(xs, 0.99), d), max: round(quantile(xs, 1), d) });
const tally = (xs) => Object.fromEntries(Object.entries(xs.reduce((o, x) => ({ ...o, [x]: (o[x] ?? 0) + 1 }), {})).sort((a, b) => b[1] - a[1]));
const sum = (xs) => xs.reduce((a, b) => a + b, 0);

/** An intent with no answer this long after it was sent is unanswered. */
export const ANSWER_WITHIN_MS = 15_000;
/** An intent accepted and not ended this long after the world said it would be is stuck (a reading of #7479's rule: an
 *  act the world gives no expected end, such as a dance, is under way, not stuck). */
export const STUCK_AFTER_MS = 60_000;

/** The arm's numbers from its records (fifty.mjs `runArm`). */
export function summary({ arm, options, plan, window: [from, to], collectedAt, partyAt, turns, commands, samples, souls, viewers = null }) {
  const intents = souls.flatMap((s) => s.receipts.map((r) => ({ ...r, i: s.i }))), sent = intents.filter((r) => r.sent >= from && r.sent < to), inWindow = commands.filter((c) => c.at >= from && c.at < to);
  const bySequence = new Map(intents.map((r) => [`${r.i} ${r.q}`, r]));
  const answered = (r) => (r.first === null ? null : r.first - r.sent);
  const unanswered = sent.filter((r) => r.first === null && collectedAt - r.sent > ANSWER_WITHIN_MS);
  const stuck = sent.filter((r) => !r.ended && r.expected && collectedAt - Date.parse(r.expected) > STUCK_AFTER_MS);
  const refused = sent.filter((r) => r.answer === 'refused');
  // Designed: this Soul's own next intent replaced an accepted act (`left`, `claim-taken` as the later one was sent), or a
  // named answer about a place another Soul has.
  const next = (r) => intents.some((x) => x.i === r.i && x.q > r.q && x.sent <= r.end + 100);
  const designed = (r) => (['left', 'claim-taken'].includes(r.reason) && next(r)) || ['slot_taken', 'place-taken', 'claim-taken', 'resource-held'].includes(r.reason);
  const fromCommand = inWindow.filter((c) => c.sequence !== null).map((c) => ({ c, r: bySequence.get(`${c.i} ${c.sequence}`) })).filter(({ c, r }) => r?.first != null && r.sent >= c.at - 50);
  const minute = (m) => { const s = sent.filter((r) => Math.floor((r.sent - from) / 60_000) === m), f = spread(s.map(answered)); return { minute: m, party: from + m * 60_000 >= partyAt, sent: s.length, firstP50: f.p50, firstP95: f.p95, firstP99: f.p99, refused: s.filter((r) => r.answer === 'refused').length, unanswered: s.filter((r) => unanswered.includes(r)).length }; };
  const S = samples.filter((s) => s.t >= from && s.t <= to), a = S[0], b = S.at(-1), secs = (b.t - a.t) / 1000;
  const healths = S.filter((s) => s.h).filter((s, k, all) => k === 0 || s.h.written !== all[k - 1].h.written), h0 = healths[0]?.h, h1 = healths.at(-1)?.h;
  const tickMs = healths.map((s) => sum(Object.values(s.h.last_tick_us)) / 1000);
  const cores = (f) => round((f(b) - f(a)) / secs, 2);
  const perProgram = Object.fromEntries(Object.keys(b.programs ?? {}).map((k) => [k, { cores: cores((x) => x.programs[k].cpuS), mbMax: Math.max(...S.map((x) => x.programs[k].mb)), mbStart: a.programs[k].mb, mbEnd: b.programs[k].mb }]));
  const threads = Object.fromEntries(['worldd', 'gatewayd'].map((k) => [k, Object.entries(b.threads?.[k] ?? {}).map(([n, c]) => [n, round((c - (a.threads[k][n] ?? 0)) / secs, 2)]).filter(([, c]) => c >= 0.02).sort((x, y) => y[1] - x[1]).slice(0, 8)]));
  // a client's processor: the sum of what each of its processes used between samples (a client that went and came back has two)
  const clientCores = souls.map((s) => { let used = 0, prev = null; for (const x of S) { const c = x.clients?.find((y) => y.i === s.i); if (c && prev && c.pid === prev.pid && c.cpuS >= prev.cpuS) used += c.cpuS - prev.cpuS; prev = c ?? null; } return S[0].clients ? used / secs : null; });
  const clientMb = souls.map((s) => Math.max(...S.map((x) => x.clients?.find((y) => y.i === s.i)?.mb ?? 0)));
  const ownWorldCpu = Object.values(perProgram).reduce((t, p) => t + p.cores, 0);
  const sync = (s, k) => (s.status?.apply?.[k] ?? 0) - (s.restarts ? 0 : s.start?.apply?.[k] ?? 0);
  return {
    arm, options, plan: { acts: plan.acts, perS: plan.meanPerS, burst1s: plan.maxBurst1s, topTenthShare: plan.topTenthShare },
    turns: { due: turns.length, did: tally(turns.map((t) => t.did)), lateMs: spread(turns.map((t) => t.lateMs)), carryRefusals: tally(turns.filter((t) => /^carry-/.test(t.did)).map((t) => `${t.did} ${t.code ?? ''}`.trim())) },
    commands: { n: inWindow.length, perS: round(inWindow.length / ((to - from) / 1000), 1), ms: spread(inWindow.map((c) => c.ms)), byOp: Object.fromEntries(Object.entries(Object.groupBy(inWindow, (c) => c.op)).map(([k, v]) => [k, spread(v.map((c) => c.ms))])),
      noAnswer: inWindow.filter((c) => c.code === 'no-answer').length, refusedHere: tally(inWindow.filter((c) => !c.ok && c.code).map((c) => `${c.op} ${c.code}`)) },
    intents: { sent: sent.length, perS: round(sent.length / ((to - from) / 1000), 2), toFirstMs: spread(sent.map(answered)), commandToFirstMs: spread(fromCommand.map(({ c, r }) => r.first - c.at)),
      toEndMs: spread(sent.filter((r) => r.ended).map((r) => r.end - r.sent)), endLateMs: spread(sent.filter((r) => r.ended && r.expected && r.answer === 'receipt').map((r) => r.end - Date.parse(r.expected))),
      unanswered: unanswered.map(({ i, q, verb }) => ({ i, q, verb })), notHeldByClient: intents.filter((r) => r.missing).length, underWay: sent.filter((r) => r.first !== null && !r.ended).length, stuck: stuck.map(({ i, q, verb }) => ({ i, q, verb })),
      refused: refused.length, notDesigned: refused.filter((r) => !designed(r)).length, replacedByOwnNext: refused.filter((r) => r.reason !== 'resource-held' && next(r)).length, refusals: tally(refused.map((r) => `${r.verb} ${r.reason}`)) },
    perMinute: Array.from({ length: Math.ceil((to - from) / 60_000) }, (_, m) => minute(m)),
    // #8108: each Soul for itself
    perSoul: souls.map((s) => { const own = sent.filter((r) => r.i === s.i), f = spread(own.map(answered)); return { i: s.i, sent: own.length, firstP50: f.p50, firstP95: f.p95, firstP99: f.p99, firstMax: f.max, refusals: tally(own.filter((r) => r.answer === 'refused').map((r) => `${r.verb} ${r.reason}`)), unanswered: unanswered.filter((r) => r.i === s.i).length, stuck: stuck.filter((r) => r.i === s.i).length, bytesIn: s.bytes ?? null, compares: sync(s, 'compares') }; }),
    party: { ...spread(sent.filter((r) => r.sent >= partyAt).map(answered)) },
    ticks: h1 && h0 ? { inWindow: h1.ticks.count - h0.ticks.count, onTimeShare: round(1 - (h1.over_budget - h0.over_budget) / Math.max(1, h1.ticks.count - h0.ticks.count), 5), meanMs: round((h1.ticks.mean_us * h1.ticks.count - h0.ticks.mean_us * h0.ticks.count) / Math.max(1, h1.ticks.count - h0.ticks.count) / 1000, 2),
      sampledMs: spread(tickMs, 2), sinceStart: { p50Ms: h1.ticks.p50_us / 1000, p99Ms: h1.ticks.p99_us / 1000, maxMs: h1.ticks.max_us / 1000 }, maxMsBefore: h0.ticks.max_us / 1000, lagP99Ms: h1.tick_lag.p99_us / 1000, lagMaxMs: h1.tick_lag.max_us / 1000, overruns: h1.tick_lag.overruns - h0.tick_lag.overruns,
      phasesMeanUs: Object.fromEntries(Object.keys(h1.phases).map((k) => [k, round((h1.phases[k].mean_us * h1.phases[k].count - h0.phases[k].mean_us * h0.phases[k].count) / Math.max(1, h1.phases[k].count - h0.phases[k].count))])) } : null,
    parts: h1 ? Object.fromEntries(Object.entries(h1.parts).map(([k, v]) => [k, { p50Ms: v.p50_us / 1000, p99Ms: v.p99_us / 1000, maxMs: v.max_us / 1000 }])) : null,
    stream: h1 && h0 ? { named: h1.stream_named.count - h0.stream_named.count, over250Ms: h1.stream_named.over_250_ms - h0.stream_named.over_250_ms, over500Ms: h1.stream_named.over_500_ms - h0.stream_named.over_500_ms, behindMs: spread(healths.map((s) => s.h.stream_behind_ms)), viewers } : null,
    memory: h1 ? { inUseMb: [h0, h1].map((h) => round(h.memory.in_use_bytes / 1048576)), inUseMostMb: round(Math.max(...healths.map((s) => s.h.memory.in_use_bytes)) / 1048576), heldMostMb: round(Math.max(...healths.map((s) => s.h.memory.held_bytes)) / 1048576) } : null,
    // the sync answers' kept reads of records, and about how many bytes they take (#8109); absent in an older engine
    syncReads: h1?.syncs?.reads ?? null,
    programs: perProgram, threads,
    clients: { cores: spread(clientCores, 3), coresSum: round(sum(num(clientCores)), 2), mb: spread(clientMb), mbSum: sum(clientMb), bytesIn: spread(souls.map((s) => s.bytes)), beatLateMs: spread(souls.map((s) => s.status?.beatLateMs)),
      worstMs: spread(souls.map((s) => Math.max(0, ...Object.values(s.status?.busy?.sections ?? {}).map((x) => x.worstMs)))), wholeSyncMs: spread(souls.flatMap((s) => (s.status?.syncs ?? []).map((x) => x.ms))), compares: spread(souls.map((s) => sync(s, 'compares'))), repaired: spread(souls.map((s) => sync(s, 'repaired'))), applied: spread(souls.map((s) => sync(s, 'applied'))),
      connects: tally(souls.map((s) => s.status?.connects)), drops: sum(souls.map((s) => s.status?.drops ?? 0)), unansweredNow: sum(souls.map((s) => s.status?.unanswered?.length ?? 0)), backMs: spread(souls.map((s) => s.backMs)), commandCores: a.commandsCpuS !== undefined ? cores((x) => x.commandsCpuS) : null },
    machine: a.load ? { load1: spread(S.map((x) => x.load[0]), 1), worldCpusBusy: cores((x) => x.busy), worldCpusOthers: round(cores((x) => x.busy) - ownWorldCpu, 2) } : null,
  };
}

const three = (s) => (s ? `${s.p50 ?? '-'} / ${s.p95 ?? '-'} / ${s.p99 ?? '-'} / ${s.max ?? '-'}` : '-');
/** The arms as one Markdown table. */
export function table(reports) {
  const rows = ['| Souls, arm, run | intents/s | tick ms p50 / p95 / p99 / max | ticks on time | send to first answer ms p50 / p95 / p99 / max | command to first answer ms | command answered ms | to its end s p50 / p95 | unanswered, stuck | refused (not designed) of sent | stream parts over 250, 500 ms (of) | viewer delay ms p50 / p95 / p99 | world: cores, MB most | gateway: cores, MB | client: cores each p50 / most, MB each | client MB in each | all clients + commands cores | load, others on the world\'s CPUs |', `|${'---|'.repeat(18)}`];
  for (const r of reports) {
    if (r.error) { rows.push(`| ${r.arm.n} ${r.arm.arm} ${r.arm.repeat} | failed: ${r.error} |${' |'.repeat(16)}`); continue; }
    const v = r.stream?.viewers?.latency, c = r.clients, w = r.programs.worldd, g = r.programs.gatewayd, end = r.intents.toEndMs;
    rows.push(`| ${r.arm.n} ${r.arm.arm} ${r.arm.repeat} | ${r.intents.perS} | ${three(r.ticks?.sampledMs)} | ${r.ticks ? (100 * r.ticks.onTimeShare).toFixed(2) + ' %' : '-'} | ${three(r.intents.toFirstMs)} | ${three(r.intents.commandToFirstMs)} | ${three(r.commands.ms)} | ${round(end.p50 / 1000, 1)} / ${round(end.p95 / 1000, 1)} | ${r.intents.unanswered.length}, ${r.intents.stuck.length} | ${r.intents.refused} (${r.intents.notDesigned}) of ${r.intents.sent} | ${r.stream?.over250Ms}, ${r.stream?.over500Ms} (${r.stream?.named}) | ${v ? `${v.p50Ms} / ${v.p95Ms} / ${v.p99Ms}` : '-'} | ${w ? `${w.cores}, ${w.mbMax}` : '-'} | ${g ? `${g.cores}, ${g.mbMax}` : '-'} | ${c.cores.p50} / ${c.cores.max}, ${c.mb.p50} | ${round(c.bytesIn.p50 / 1048576, 1)} | ${c.coresSum} + ${c.commandCores ?? '-'} | ${r.machine ? `${r.machine.load1.p50}, ${r.machine.worldCpusOthers}` : '-'} |`);
  }
  const o = reports.find((r) => r.options)?.options;
  if (o) rows.push('', `Processors: the world's programs on ${o.worldCpus ?? 'any'}, the clients and this load on ${o.clientCpus ?? 'any'}, ${o.viewers} stream readers on ${o.viewerCpus ?? 'any'}. Each run is ${o.seconds} s; load is the one-minute average, median over the run.`);
  return rows.join('\n') + '\n';
}
