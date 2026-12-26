// TRIAL, never merged: from a run's split.json and samples, the longest wait between two parts being named, how far
// behind the last part was, and the clock's own lateness.
import { readFileSync } from 'node:fs';
const s = JSON.parse(readFileSync(`${process.argv[2]}/split.json`, 'utf8')), named = s.rows.map((r) => r.end + r.late).sort((a, b) => a - b);
let gap = 0; for (let i = 1; i < named.length; i++) gap = Math.max(gap, named[i] - named[i - 1]);
const late = s.rows.map((r) => r.late), tail = late.slice(-10), avg = (x) => x.reduce((a, b) => a + b, 0) / (x.length || 1);
console.log('LONGEST', JSON.stringify({ parts: late.length, mean_ms: Math.round(avg(late)), max_ms: Math.round(Math.max(...late)), last_ten_mean_ms: Math.round(avg(tail)), longest_gap_ms: Math.round(gap),
  tick_max_ms: s.tickLag ? Math.round(s.tickLag.max_us / 1000) : null, tick_overruns: s.tickLag?.overruns ?? null,
  most_queued: Math.max(...readFileSync(`${process.argv[2]}/samples.jsonl`, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l).stream_files?.queued ?? 0)) }));
