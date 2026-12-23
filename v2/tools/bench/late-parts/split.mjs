// Where each part's lateness went (#8092): the world's STREAM_TRACE lines and the disk log (shim.c), joined part by part.
// A part's lateness runs from its half second's end to its pointer's name. In order, it is split into:
//   making   the stream thread making a new generation (its baseline, words and seed), so it cuts nothing
//   log      the world log's sync running while the part waited to be cut (records reach the stream only after it)
//   world    the rest of that wait: the tick, the answers thread and the two polls
//   cut      the stream thread working the part out
//   behind   waiting for the part writer to finish earlier steps, by their kind: part, pointer (a still world's), and
//            generation (the files of a new generation)
//   create, sync, name, rest   its own files written, synced, named, and what is left of its own step
//   generation   the files of the generation it closed, which go before its pointer, once they are made
// Every share is of the lateness of the parts counted, so they add up to all of it.
//   node split.mjs <a run's folder>...      works each run out again from its logs and prints the table
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from '../../../../tools/lib/is-main.mjs';

export const HOPS = ['making', 'log', 'world', 'cut', 'behind part', 'behind pointer', 'behind generation', 'create', 'sync', 'name', 'rest', 'generation'];
const LATE_MS = 250, VERY_MS = 500;
const overlap = (a, b, spans) => spans.reduce((s, [x, y]) => s + Math.max(0, Math.min(b, y) - Math.max(a, x)), 0);
/** Spans joined where they touch, in order. */
const joined = (spans) => { const o = []; for (const [a, b] of [...spans].sort((x, y) => x[0] - y[0])) { const l = o.at(-1); if (l && a <= l[1]) l[1] = Math.max(l[1], b); else o.push([a, b]); } return o; };
export const quantile = (xs, q) => { const s = [...xs].sort((a, b) => a - b); return s.length ? s[Math.min(s.length - 1, Math.round((s.length - 1) * q))] : 0; };

/** The parts and the part writer's steps of a world's trace, times in ms. */
export function readTrace(text) {
  const parts = [], steps = [];
  for (const l of text.split('\n')) {
    let m;
    if ((m = /^stream-trace part (\d+) \[(-?\d+), (-?\d+)\] ms, (\d+) entries, .*: cut began (-?\d+) ms after its end, handed to its writer in (\d+) ms/.exec(l))) {
      const end = Number(m[3]), cut = end + Number(m[5]);
      parts.push({ number: Number(m[1]), end, cut, handed: cut + Number(m[6]) });
    } else if ((m = /^stream-trace step (\w+), (\d+) bytes: handed at (\d+) ms, begun (-?\d+) ms later, done in (\d+) ms/.exec(l))) {
      const handed = Number(m[3]), begun = handed + Number(m[4]);
      steps.push({ kind: m[1], bytes: Number(m[2]), handed, begun, done: begun + Number(m[5]) });
    }
  }
  return { parts, steps };
}

/** The disk log's calls, times in ms. */
export const readDisk = (text) => text.split('\n').flatMap((l) => {
  const m = /^(\d+) (\d+) (\d+) (\S+) (\w+) (.*)$/.exec(l);
  return m ? [{ from: Number(m[1]) / 1000, to: (Number(m[1]) + Number(m[2])) / 1000, thread: m[4], op: m[5], path: m[6] }] : [];
});

/** What is left of [a, b] without the spans, which are joined and in order. */
const without = (a, b, spans) => { const o = []; for (const [x, y] of spans) { if (y <= a || x >= b) continue; if (x > a) o.push([a, x]); a = Math.max(a, y); } if (a < b) o.push([a, b]); return o; };

/** Each part's own step, when its pointer was named, and the steps of the generation it closed, if it closed one: those
 *  begin with a recovery object and end with the pointer that names both. Marks every step with what it is (`as`). */
function told(steps) {
  const parts = [];
  let closing = null;
  for (const [i, s] of steps.entries()) {
    s.as = s.kind;
    if (s.kind === 'part') {
      const part = { step: s, named: s.done, generation: [] };
      parts.push(part);
      closing = steps[i + 1]?.kind === 'object' ? part : null;
    } else if (closing) {
      s.as = 'generation';
      closing.generation.push(s);
      if (s.kind === 'pointer') { closing.named = s.done; closing = null; }
    }
  }
  return parts;
}

export function split({ world, disk, samples = '', from = -Infinity, to = Infinity }) {
  const { parts, steps } = readTrace(world), calls = readDisk(disk), written = told(steps);
  const syncs = calls.filter((c) => c.op === 'fsync' || c.op === 'fdatasync');
  const log = joined(syncs.filter((c) => c.thread === 'log-writer').map((c) => [c.from, c.to]));
  // From the closing part's hand-over to its generation's last step's: the stream thread makes it all in that time.
  const making = written.filter((p) => p.generation.length).map((p) => [p.step.handed, p.generation.at(-1).handed]);
  const files = calls.filter((c) => c.thread === 'stream-files');
  const rows = [];
  let f = 0, st = 0, w = 0;
  for (const p of parts) {
    // Its step is the one handed over while it was being cut; a part of the world's start has none (written as it was cut).
    while (w < written.length && written[w].step.handed < p.cut - 1) w++;
    if (w === written.length || written[w].step.handed > p.handed + 1) continue;
    const { step, named, generation } = written[w++], h = Object.fromEntries(HOPS.map((k) => [k, 0]));
    const cut = Math.max(p.cut, p.end);
    h.making = overlap(p.end, cut, making);
    h.log = without(p.end, cut, making).reduce((s, [a, b]) => s + overlap(a, b, log), 0); h.world = cut - p.end - h.log - h.making;
    h.cut = Math.max(0, step.handed - cut);
    while (st < steps.length && steps[st].done < step.handed) st++;
    let waited = step.begun - Math.max(step.handed, p.end);
    for (let k = st; k < steps.length && steps[k] !== step; k++) {
      const s = steps[k], n = Math.min(waited, overlap(step.handed, step.begun, [[s.begun, s.done]]));
      h[`behind ${s.as === 'part' || s.as === 'pointer' ? s.as : 'generation'}`] += n; waited -= n;
    }
    h.rest += Math.max(0, waited);
    while (f < files.length && files[f].to < step.begun) f++;
    const own = [];
    for (let k = f; k < files.length && files[k].from <= step.done; k++) if (files[k].from >= step.begun - 1) own.push(files[k]);
    const time = (ops) => overlap(step.begun, step.done, joined(own.filter((c) => ops.includes(c.op)).map((c) => [c.from, c.to])));
    h.create = time(['create', 'mkdir']); h.sync = time(['fsync']); h.name = time(['rename', 'link', 'unlink']);
    h.rest += Math.max(0, step.done - step.begun - h.create - h.sync - h.name);
    const made = overlap(step.done, named, making);
    h.making += made; h.generation = named - step.done - made;
    rows.push({ number: p.number, end: p.end, late: Math.max(0, named - p.end), hops: h, generation: generation.length });
  }
  const kept = rows.filter((r) => r.end >= from && r.end < to), minutes = kept.length ? (Math.min(to, kept.at(-1).end) - Math.max(from, kept[0].end)) / 60_000 : 0;
  const sum = (xs) => xs.reduce((a, b) => a + b, 0), late = kept.filter((r) => r.late > LATE_MS), all = sum(late.map((r) => r.late));
  const took = (xs) => { const d = xs.map((c) => c.to - c.from); return { count: d.length, p50: quantile(d, 0.5), p95: quantile(d, 0.95), p99: quantile(d, 0.99), max: quantile(d, 1) }; };
  const within = (c) => c.from >= from && c.from < to;
  const seen = samples.split('\n').filter(Boolean).map((l) => JSON.parse(l)), first = seen[0], last = seen.at(-1);
  const waits = first ? Object.fromEntries(Object.entries(last.threads).filter(([k]) => first.threads[k]).map(([k, [run, wait]]) => [k, { runS: (run - first.threads[k][0]) / 1e9, waitS: (wait - first.threads[k][1]) / 1e9 }]).sort((a, b) => b[1].waitS - a[1].waitS).slice(0, 8)) : {};
  return {
    minutes, parts: kept.length, over250: late.length, over500: kept.filter((r) => r.late > VERY_MS).length,
    per10: minutes ? late.length * 10 / minutes : 0, mean: kept.length ? sum(kept.map((r) => r.late)) / kept.length : 0,
    p50: quantile(kept.map((r) => r.late), 0.5), p99: quantile(kept.map((r) => r.late), 0.99), max: quantile(kept.map((r) => r.late), 1),
    makingMs: making.filter(([a]) => a >= from && a < to).map(([a, b]) => b - a), lateMs: all, share: Object.fromEntries(HOPS.map((k) => [k, all ? sum(late.map((r) => r.hops[k])) / all : 0])), hopMs: Object.fromEntries(HOPS.map((k) => [k, sum(late.map((r) => r.hops[k]))])),
    logSync: took(syncs.filter((c) => c.thread === 'log-writer' && within(c))), partSync: took(syncs.filter((c) => c.thread === 'stream-files' && within(c))),
    load: seen.map((s) => s.load[0]), io: seen.map((s) => s.io?.some ?? null), cpu: seen.map((s) => s.cpu?.some ?? null),
    waits, tickLag: last?.tick_lag ?? null, named: last?.stream_named ?? null, rows: kept,
  };
}

export function table(s) {
  const ms = (n) => `${Math.round(n)} ms`, pc = (n) => `${(n * 100).toFixed(1)} %`, range = (xs) => { const v = xs.filter((x) => x != null); return v.length ? `${Math.min(...v)} to ${Math.max(...v)}` : 'unknown'; };
  const d = (x) => `p50 ${x.p50.toFixed(1)}, p95 ${x.p95.toFixed(1)}, p99 ${x.p99.toFixed(1)}, max ${x.max.toFixed(0)} ms (${x.count})`;
  return [
    `${s.parts} parts in ${s.minutes.toFixed(1)} min; over 250 ms: ${s.over250} (${s.per10.toFixed(0)} per ten minutes); over 500 ms: ${s.over500}`,
    `late: mean ${ms(s.mean)}, p50 ${ms(s.p50)}, p99 ${ms(s.p99)}, max ${ms(s.max)}`,
    `one-minute load ${range(s.load)}; share of time something waited for the disk ${range(s.io)} %, for a processor ${range(s.cpu)} %`,
    ...HOPS.map((k) => `  ${k.padEnd(18)} ${pc(s.share[k]).padStart(7)}  ${ms(s.hopMs[k])}`),
    `generations made in: ${s.makingMs.map((n) => ms(n)).join(', ') || 'none'}`,
    `log sync: ${d(s.logSync)}`, `stream file sync: ${d(s.partSync)}`,
    `waiting for a processor: ${Object.entries(s.waits).map(([k, v]) => `${k} ${v.waitS.toFixed(1)} s (ran ${v.runS.toFixed(1)} s)`).join(', ')}`,
    `tick lag: ${JSON.stringify(s.tickLag)}`, `the world's own count: ${JSON.stringify(s.named)}`,
  ].join('\n');
}

if (isMain(import.meta.url)) for (const dir of process.argv.slice(2)) {
  const read = (f) => readFileSync(join(dir, f), 'utf8'), ends = JSON.parse(read('split.json')).rows.map((r) => r.end);
  console.log(`${dir}\n${table(split({ world: read('world.log'), disk: read('disk.log'), samples: read('samples.jsonl'), from: Math.min(...ends), to: Math.max(...ends) + 1 }))}\n`);
}
