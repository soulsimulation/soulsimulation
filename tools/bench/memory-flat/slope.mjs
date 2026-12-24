// The memory table of #8107 from a run's samples: one row a process, its median after the warm-up, its median at the
// end, the slope between and the verdict. Pure: samples in, rows out.
//
//   node tools/bench/memory-flat/slope.mjs <run folder> [--from <minute>] [--to <minute>] [--slope-mb-h <n>[,<name>=<n>...]] [--end-pct <n>] [--json]
//
// A sample is {m, name, mb, n, ...}: `m` minutes since the load began, `mb` the gauge (the world's own, `worldSize`;
// proportional set size for the others, summed over a service's processes), `n` how many processes it was summed over.
// The bar (#8107, 13 Dec 2026): from the warm-up's end, the least-squares slope of the 5-minute medians is under
// SLOPE_MB_H and the last median is within END_PCT of the first. A median, not a mean: one collection or one join does
// not move it.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';

export const SLOPE_MB_H = 5, END_PCT = 10, WARM_MIN = 20, BUCKET_MIN = 5;

export const median = (xs) => { const s = xs.filter(Number.isFinite).sort((a, b) => a - b); if (!s.length) return null; const k = s.length >> 1; return s.length % 2 ? s[k] : (s[k - 1] + s[k]) / 2; };

/** Least squares over [{x, y}] → {slope, noise, error}: noise is the points' standard deviation about the line, error
 *  the slope's standard error from it: a slope within twice its error of the bar says little either way. Null under 3. */
export function fit(points) {
  const n = points.length;
  if (n < 3) return null;
  const mx = points.reduce((a, p) => a + p.x, 0) / n, my = points.reduce((a, p) => a + p.y, 0) / n;
  const sxx = points.reduce((a, p) => a + (p.x - mx) ** 2, 0);
  if (!sxx) return null;
  const slope = points.reduce((a, p) => a + (p.x - mx) * (p.y - my), 0) / sxx;
  const rest = points.reduce((a, p) => a + (p.y - my - slope * (p.x - mx)) ** 2, 0);
  const noise = Math.sqrt(rest / (n - 2));
  return { slope, noise, error: noise / Math.sqrt(sxx) };
}

/** Each `bucket` minutes' median of `key`, from minute `from` to `to` → [{m: the bucket's middle, v}] */
export function medians(samples, { from = WARM_MIN, to = Infinity, bucket = BUCKET_MIN, key = 'mb' } = {}) {
  const by = new Map();
  for (const s of samples) {
    if (s.m < from || s.m >= to || !Number.isFinite(s[key])) continue;
    const k = Math.floor((s.m - from) / bucket);
    (by.get(k) ?? by.set(k, []).get(k)).push(s[key]);
  }
  return [...by].sort((a, b) => a[0] - b[0]).map(([k, xs]) => ({ m: from + (k + 0.5) * bucket, v: median(xs) }));
}

/** A slope bar from its words: `5` for every process, or `300,world=25`: 25 for those whose name begins so. */
export function barOf(words) {
  const [all, ...own] = String(words).split(','), by = own.map((x) => x.split('=')).map(([k, v]) => [k, Number(v)]);
  if (![Number(all), ...by.map(([, v]) => v)].every((v) => v > 0)) throw new Error(`a slope bar is a number, or a number and name=number pairs: ${words}`);
  return (name) => by.find(([k]) => name.startsWith(k))?.[1] ?? Number(all);
}

/** The first stretch of a run with a known end in which `key` was not read for over GAP_MIN minutes, its last minutes
 *  among them, as `{after, till}`; none is null. A sample is due every 15 s and a restarted world is back within a minute. */
export const GAP_MIN = 3;
export function gap(samples, { from = WARM_MIN, to = Infinity, key = 'mb' } = {}) {
  if (to === Infinity) return null;
  const at = [from, ...samples.filter((s) => s.m >= from && s.m < to && Number.isFinite(s[key])).map((s) => s.m), to];
  const k = at.findIndex((m, i) => m - at[i - 1] > GAP_MIN);
  return k < 0 ? null : { after: at[k - 1], till: at[k] };
}

/** One process's row. A process with too few medians for a line, or one that was gone or unread for a while before the
 *  run's end (a world killed for its memory), has no verdict but `not measured`: never a pass. */
export function row(name, samples, { slopeMbH = SLOPE_MB_H, endPct = END_PCT, ...span } = {}) {
  const ms = medians(samples, span), line = fit(ms.map((p) => ({ x: p.m / 60, y: p.v }))), gone = gap(samples, span);
  if (!line || gone) return { name, first: ms[0]?.v ?? null, last: ms.at(-1)?.v ?? null, slope: null, noise: null, error: null, pct: null, verdict: `not measured${gone && ms.length ? ` (no reading from minute ${gone.after} to ${gone.till})` : ''}` };
  const first = ms[0].v, last = ms.at(-1).v, pct = first ? ((last - first) / first) * 100 : 0;
  const over = [line.slope > (typeof slopeMbH === 'function' ? slopeMbH(name) : slopeMbH) && 'slope', pct > endPct && 'end'].filter(Boolean);
  return { name, first, last, slope: line.slope, noise: line.noise, error: line.error, pct, verdict: over.length ? `over (${over.join(', ')})` : 'flat' };
}

/** Every process's row, in the order they first appear; `expected` names that never appeared are `not measured`. */
export function rows(samples, { expected = [], ...opts } = {}) {
  const by = new Map(expected.map((n) => [n, []]));
  for (const s of samples) (by.get(s.name) ?? by.set(s.name, []).get(s.name)).push(s);
  return [...by].map(([name, xs]) => row(name, xs, opts));
}

/** The world's size from its health.json: its bytes in use less its archive's open object, whose records are kept until
 *  they make 64 MiB and then written (#9795): in half an hour they only climb. `open` is that object, `archive` the
 *  archive's state and its fault, `whole` the world with that object. A world too old to say it is measured whole. */
export function worldSize(h) {
  const open = (h?.archive?.open_bytes ?? 0) / 1048576, whole = h?.memory ? h.memory.in_use_bytes / 1048576 : null;
  return { mb: whole == null ? null : whole - open, whole, open, archive: h ? h.archive?.state ?? null : undefined, ...(h?.archive?.fault && { fault: h.archive.fault }) };
}

/** Why the world's archive was not running all through, one line for each start of the world, or none: from its first
 *  `current`, which comes within ARCHIVE_START_MIN of the start, every reading must say `current`. The bar of this run
 *  was once measured on a world whose archiver had died at minute 8 (#9795). Nor may its open object pass
 *  OPEN_MOST_MB, the packer's own target (`archive::TARGET`; it closes in the write that reaches it, and says its size
 *  after): the world is measured less that object, so one that grew past its limit would be a leak nobody saw. */
export const ARCHIVE_START_MIN = 5, OPEN_MOST_MB = 64;
export function archiveFaults(samples) {
  const starts = new Map();
  for (const s of samples) if (s.archive !== undefined) (starts.get(s.pid) ?? starts.set(s.pid, []).get(s.pid)).push(s);
  if (!starts.size) return ['its state was never read'];
  const large = samples.filter((s) => s.open > OPEN_MOST_MB), most = large.reduce((a, s) => (s.open > (a?.open ?? 0) ? s : a), null);
  const over = most ? [`its open object held ${most.open.toFixed(1)} MB at minute ${most.m}, over its ${OPEN_MOST_MB}, and first at minute ${large[0].m}`] : [];
  return over.concat([...starts.values()].flatMap((xs) => {
    const first = xs.findIndex((s) => s.archive === 'current'), at = (s) => `${s.archive ?? 'not there'} at minute ${s.m}${s.fault ? ` (${s.fault})` : ''}`;
    const bad = first < 0 ? xs.find((s) => s.archive === 'stopped') ?? xs.at(-1) : xs.slice(first).find((s) => s.archive !== 'current');
    if (bad) return [at(bad)];
    return xs[first].m - xs[0].m > ARCHIVE_START_MIN ? [`current only at minute ${xs[first].m}`] : [];
  }));
}

/** The world's row with its archive's open object in it, to read beside the one that is judged; none where no sample has it. */
export function wholeRow(samples, opts = {}) {
  const xs = samples.filter((s) => s.whole !== undefined);
  return xs.length ? [{ ...row(`${xs[0].name}, with its archive's open object`, xs, { ...opts, key: 'whole' }), verdict: 'not judged' }] : [];
}

/** A run's judgement: each process's row, the world's with its open object, and its archive's faults. Only whole buckets
 *  count, up to minute `minutes`: the reading a run takes after its end was a median by itself at the far end of the
 *  line, and one reading in ten of the world stands 100 MB over its neighbours (#9795). */
export function judge(samples, { warm, minutes = Infinity, expected, ...opts }) {
  const named = samples.filter((s) => s.name), span = { ...opts, from: warm, to: minutes };
  return { rs: rows(named, { expected, ...span }), whole: wholeRow(named, span), archive: archiveFaults(named) };
}

/** The world's health.json if the process `pid` wrote it in the last HEALTH_OLD_MS, else null: after a restart the old
 *  process's file, `current` and all, is there until the new one writes its own, and a file no longer written says the
 *  same for ever. `seen` keeps when each process was first seen. */
export const HEALTH_OLD_MS = 30_000;
export function ownHealth(h, pid, now, seen) {
  if (!seen.has(pid)) seen.set(pid, now);
  return h?.at_unix_ms >= seen.get(pid) && now - h.at_unix_ms <= HEALTH_OLD_MS ? h : null;
}

export const failed = (rs) => rs.filter((r) => r.verdict !== 'flat');

const f = (x, d = 1) => (x == null ? '-' : x.toFixed(d));
export function table(rs, { from = WARM_MIN, to = null } = {}) {
  return [`| process | minute ${from}, MB | ${to == null || to === Infinity ? 'end' : `minute ${to}`}, MB | change | slope, MB an hour | noise, MB | verdict |`, '|---|---|---|---|---|---|---|',
    ...rs.map((r) => `| ${r.name} | ${f(r.first)} | ${f(r.last)} | ${r.pct == null ? '-' : `${r.pct >= 0 ? '+' : ''}${f(r.pct)} %`} | ${f(r.slope, 1)}${r.error == null ? '' : ` ± ${f(r.error, 1)}`} | ${f(r.noise, 2)} | ${r.verdict} |`)].join('\n');
}

export const readSamples = (dir) => readFileSync(join(dir, 'samples.jsonl'), 'utf8').split('\n').filter(Boolean).map((l) => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean);

if (isMain(import.meta.url)) {
  const a = process.argv.slice(2), word = (k, d) => { const i = a.indexOf(`--${k}`); return i < 0 ? d : a[i + 1]; }, opt = (k, d) => Number(word(k, d));
  const dir = a[0], from = opt('from', WARM_MIN), start = join(dir, 'start.json');
  const to = opt('to', existsSync(start) ? JSON.parse(readFileSync(start, 'utf8')).minutes : Infinity);
  const expected = existsSync(join(dir, 'expected.json')) ? JSON.parse(readFileSync(join(dir, 'expected.json'), 'utf8')) : [];
  const { rs, whole } = judge(readSamples(dir), { expected, warm: from, minutes: to, slopeMbH: barOf(word('slope-mb-h', SLOPE_MB_H)), endPct: opt('end-pct', END_PCT) }), all = [...rs, ...whole];
  console.log(a.includes('--json') ? JSON.stringify(all, null, 1) : table(all, { from, to }));
  process.exitCode = failed(rs).length ? 1 : 0;
}
