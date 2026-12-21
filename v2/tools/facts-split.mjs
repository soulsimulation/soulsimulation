#!/usr/bin/env node
// Splits the tests that read a world's exported facts file (ci.sh tests_facts) over the nightly's legs so that each leg
// ends at about the same time (#5540). In: `<test binary>\t<test path>` a line, in cargo's order, a path once. Out: the
// paths of part `k` of `n`, in that order. Every path is in exactly one part, whatever the times say: they only
// balance, so a test they do not name, or an old time, makes a leg longer and never leaves a test out.
//
// usage: facts-split.mjs <k> <n> <facts-times.json> [seconds the leg's other steps take, for part 0, 1, ...] < list
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

/** What a test counts for that has no time of its own, seconds. */
const UNKNOWN = 30;
/** Tests one binary runs side by side on a hosted runner. */
const THREADS = 4;

/** How long `tests` take: cargo runs one binary after another, each binary its tests in order on THREADS threads. One
 * that uses every core itself (`everyCore`) is counted as if nothing ran beside it. */
export function wall(tests) {
  const binaries = new Map();
  for (const t of tests) {
    const threads = binaries.get(t.binary) ?? binaries.set(t.binary, Array(THREADS).fill(0)).get(t.binary);
    if (t.everyCore) threads.forEach((s, i) => { threads[i] = s + t.seconds; });
    else threads[threads.indexOf(Math.min(...threads))] += t.seconds;
  }
  return [...binaries.values()].reduce((sum, threads) => sum + Math.max(...threads), 0);
}

/** `tests` in `n` parts: the longest first, each to the part that would then end first. */
export function split(tests, n, extra = []) {
  const parts = Array.from({ length: n }, () => []);
  const placed = tests.map((t, i) => ({ ...t, i })).sort((a, b) => b.seconds - a.seconds || a.i - b.i);
  for (const t of placed) {
    const ends = parts.map((p, k) => (extra[k] ?? 0) + wall([...p, t].sort((a, b) => a.i - b.i)));
    parts[ends.indexOf(Math.min(...ends))].push(t);
  }
  return parts.map(p => p.sort((a, b) => a.i - b.i));
}

/** The list `text` with what `times` (facts-times.json) says of each test. */
export function read(text, times) {
  return text.split('\n').filter(Boolean).map((line) => {
    const [binary, path, ...rest] = line.split('\t');
    if (!path || rest.length) throw new Error(`facts-split: not "<binary>\\t<test>": ${line}`);
    return { binary, path, seconds: times.seconds[path] ?? UNKNOWN, everyCore: times.every_core.includes(path) };
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [k, n, file, ...extra] = process.argv.slice(2);
  const [part, parts] = [Number(k), Number(n)];
  if (!(Number.isInteger(part) && Number.isInteger(parts) && part >= 0 && part < parts && file)) {
    console.error('usage: facts-split.mjs <k> <n> <facts-times.json> [seconds ...] < list');
    process.exit(2);
  }
  const tests = read(readFileSync(0, 'utf8'), JSON.parse(readFileSync(file, 'utf8')));
  for (const t of split(tests, parts, extra.map(Number))[part]) console.log(t.path);
}
