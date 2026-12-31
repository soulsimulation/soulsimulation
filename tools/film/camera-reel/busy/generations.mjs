// busy/generations.mjs — whether a recorded world kept its whole live stream (#10942). A world begins its public stream
// anew every 240 parts (two busy minutes) and lets the older ones go, so a page can be shown only the last minutes of it;
// one run with SOULS_STREAM_GENERATION_PARTS=0 never does (v2/crates/worldd/src/view_out). busy.mjs records so and asks here.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { decode } from '../../../../apps/web/src/v2-engine/source/profile.ts';

const hex = (b) => Buffer.from(b).toString('hex'), num = (v) => Number(v);

/** The generations of the live stream in a world's folder that have parts, oldest first: `{parts, whole, from, to}`, µs.
 *  They are read from the world's own recovery records: `{1: the generation's seed, 4: the part's number, 5: the part}`. */
export function generations(dir) {
  const top = [join(dir, 'store/stream-recovery'), join(dir, 'world/stream-backup/kept/stream-recovery')].find((d) => existsSync(d));
  const under = top && readdirSync(top, { recursive: true }).map(String).find((f) => f.endsWith('objects'));
  if (!under) return [];
  const at = join(top, under), seeds = new Map();
  for (const f of readdirSync(at)) {
    let v; try { v = decode(readFileSync(join(at, f))); } catch { continue; }   // words, not a record
    if (!(v instanceof Map) || !(v.get(1) instanceof Uint8Array) || v.get(1).length !== 32 || !(v.get(5) instanceof Uint8Array) || !v.get(5).length || !v.has(7)) continue;
    const seed = hex(v.get(1)); if (!seeds.has(seed)) seeds.set(seed, new Map());
    seeds.get(seed).set(num(v.get(4)), hex(v.get(5)));
  }
  const time = (part, field) => num(decode(readFileSync(join(at, part))).get(field));
  return [...seeds.values()].map((g) => {
    const ns = [...g.keys()].sort((a, b) => a - b);
    return { parts: ns.length, whole: ns.every((n, i) => n === ns[0] + i), from: time(g.get(ns[0]), 2), to: time(g.get(ns.at(-1)), 3) };
  }).sort((a, b) => a.from - b.from);
}

/** How much of a take's end may be missing in the live stream, seconds: that much is cut off and said, more is refused. */
export const TRIM = 5;

/** Where a take over [fromUs, toUs] ends for the live stream: `{toUs, trimmed_s}`, a little earlier when the stream does. */
export function takeEnd(gens, toUs) {
  const short = gens.length === 1 ? (toUs - gens[0].to) / 1e6 : 0;
  return short > 0 && short < TRIM ? { toUs: gens[0].to, trimmed_s: Math.round(short * 10) / 10 } : { toUs, trimmed_s: 0 };
}

/** What is wrong with a recording's live stream over [fromUs, toUs], or null: it is one generation and holds all of it but
 *  what `takeEnd` cuts off. */
export function streamFault(gens, fromUs, toUs) {
  if (gens.length !== 1) return `its live stream has ${gens.length} generations, not one: it was not run with SOULS_STREAM_GENERATION_PARTS=0`;
  const [g] = gens, s = (us) => Math.round((us - fromUs) / 1e6);
  if (!g.whole) return 'its live stream lacks parts in the middle';
  if (g.from > fromUs || g.to < takeEnd(gens, toUs).toUs) return `its live stream goes from ${s(g.from)} to ${s(g.to)} s, not from 0 to ${s(toUs)} s`;
  return null;
}
