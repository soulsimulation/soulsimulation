// camera-reel/films/stream.mjs: a recorded world's live stream, given out again as it was then (#10944).
//
// A page in the past is told less than a live one: what Souls do together, what is reserved and who speaks are the
// present's there, so Broadcast chooses from less (camera/follow-page.ts `groupsIn`, `past`). So a film is made of the LIVE
// page: it reads the very files the world wrote for its viewers, and the clock says it is then. The world keeps those files
// for its own recovery (v2/crates/worldd/src/view_out: a seed for each generation of the stream, and one record a part);
// `readStream` puts them in order again, and `Live` answers as the viewers' origin would have at a given time.
//
// The world keeps the newest generations only (240 parts each, two minutes of a busy world). A world that is recorded for
// filming is run with SOULS_STREAM_GENERATION_PARTS=0: one generation, all of it kept.
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { decode } from '../../../../apps/web/src/v2-engine/source/profile.ts';

/** How long after its half second each part is given out. The world writes them after about 100 ms, but one in fourteen
 *  tells of something up to 150 ms after its half second and is as much later, and the page's playhead then stands for a
 *  picture. With one time for all, it goes on evenly. A part that tells of something later still comes 100 ms after that. */
export const PART_LAG_MS = 250;
const WRITTEN_MS = 100;
const PERIOD_US = 500_000;
/** A still world says so all the time (view_out PUBLIC_QUIET_EVERY_US), and which of those words a page reads hangs on when it
 *  was loaded. Here it is given every half second, as parts are, so each film has it at the same moments and its playhead
 *  never waits for it; and once more where the still stretch ends. It comes as long after its time as a part does. */
const QUIET_EVERY_US = 500_000, SETTLE_US = PART_LAG_MS * 1000;
const hex = (b) => Buffer.from(b).toString('hex'), num = (v) => Number(v);

/** Canonical CBOR of `{<small number>: whole number | bytes}`, all a pointer holds. */
export function cborMap(entries) {
  const head = (major, n) => {
    if (n < 24) return Buffer.from([major << 5 | n]);
    if (n < 0x100) return Buffer.from([major << 5 | 24, n]);
    if (n < 0x10000) { const b = Buffer.alloc(3); b[0] = major << 5 | 25; b.writeUInt16BE(n, 1); return b; }
    if (n < 0x1_0000_0000) { const b = Buffer.alloc(5); b[0] = major << 5 | 26; b.writeUInt32BE(n, 1); return b; }
    const b = Buffer.alloc(9); b[0] = major << 5 | 27; b.writeBigUInt64BE(BigInt(n), 1); return b;
  };
  const rows = entries.filter(([, v]) => v !== null && v !== undefined).sort((a, b) => a[0] - b[0]);
  return Buffer.concat([head(5, rows.length), ...rows.flatMap(([k, v]) => [head(0, k), typeof v === 'number' ? head(0, v) : Buffer.concat([head(2, v.length), v])])]);
}

/** The folder of the stream's recovery objects in a world's folder (its store, else the world's own copy), or null. */
function objectsIn(dir) {
  for (const top of [join(dir, 'store/stream-recovery'), join(dir, 'world/stream-backup/kept/stream-recovery')]) {
    if (!existsSync(top)) continue;
    for (const f of readdirSync(top, { recursive: true })) if (String(f).endsWith('objects')) return join(top, String(f));
  }
  return null;
}

/** The generations of the recorded stream in `dir` (a world's folder, as run.sh writes it), oldest first:
 *  `{id, baseline, text, header, headerHash, parts: [{n, from, to, bytes, text}]}`, times world µs. */
export function readStream(dir) {
  const at = objectsIn(dir);
  if (!at) throw Error('the recording has no copy of its live stream (store/stream-recovery)');
  const read = (h) => readFileSync(join(at, h)), seeds = new Map();
  for (const f of readdirSync(at)) {
    let v; try { v = decode(read(f)); } catch { continue; }   // a part's words are no record
    // a record: {1: its generation's seed, 4: the part's number, 5: the part, 6: its words}
    if (!(v instanceof Map) || !(v.get(1) instanceof Uint8Array) || v.get(1).length !== 32 || !(v.get(6) instanceof Uint8Array) || !v.has(7)) continue;
    const seed = hex(v.get(1)), g = seeds.get(seed) ?? seeds.set(seed, new Map()).get(seed);
    if (v.get(5).length) g.set(num(v.get(4)), { part: hex(v.get(5)), text: hex(v.get(6)) });
  }
  const out = [];
  for (const [seed, records] of seeds) {
    const s = decode(read(seed)), baseline = Buffer.from(s.get(4));
    if (!baseline.length) continue;
    const parts = [...records].sort((a, b) => a[0] - b[0]).map(([n, r]) => { const bytes = read(r.part), p = decode(bytes); return { n, from: num(p.get(2)), to: num(p.get(3)), bytes, text: read(r.text) }; });
    // one that was never followed by a part (the empty stream before the first picture) shows nothing
    if (!parts.length || parts.some((p, i) => p.n !== parts[0].n + i)) continue;
    const words = hex(s.get(9));
    out.push({ id: createHash('sha256').update(baseline).digest('hex'), baseline, text: existsSync(join(at, words)) ? read(words) : null, header: Buffer.from(s.get(1)), headerHash: Buffer.from(decode(baseline).get(2)), parts });
  }
  if (!out.length) throw Error('the recording\'s copy of its live stream has no whole generation');
  return out.sort((a, b) => a.parts[0].from - b.parts[0].from);
}

/** The generation that holds all of [fromUs, toUs], or an error that says what there is. */
export function generationFor(gens, fromUs, toUs) {
  const g = gens.find((x) => x.parts[0].from <= fromUs && x.parts.at(-1).to >= toUs);
  if (g) return g;
  const s = (us) => ((us - fromUs) / 1e6).toFixed(1);
  throw Error(`no generation of the recorded stream holds the ${s(toUs)} s asked for (with the lead): ${gens.map((x) => `one from ${s(x.parts[0].from)} to ${s(x.parts.at(-1).to)} s`).join(', ')}, counted from its start. Record with SOULS_STREAM_GENERATION_PARTS=0`);
}

/** The stretches in which the world wrote no part, for nothing happened, `[from, to]` in world µs. */
export const stillIn = (g) => g.parts.slice(1).flatMap((p, i) => (p.from > g.parts[i].to ? [[g.parts[i].to, p.from]] : []));

/** When a part is given out, ms. */
export const givenOut = (p) => Math.max((Math.floor(p.from / PERIOD_US) + 1) * PERIOD_US / 1000 + PART_LAG_MS, p.to / 1000 + WRITTEN_MS);
/** One generation as the viewers' origin has it at a wall time (ms; the world's time is the wall's). */
export class Live {
  constructor(generation) { this.g = generation; }
  /** How many parts are out at `ms`. */
  out(ms) { let n = 0; while (n < this.g.parts.length && givenOut(this.g.parts[n]) <= ms) n++; return n; }
  /** Where the newest part out at `ms` ends, world µs, or null: how far a page knows the world by then. */
  known(ms) { return this.quiet(ms) ?? this.g.parts[this.out(ms) - 1]?.to ?? null; }
  /** Until when the world has said by `ms` that it stood still, world µs, or null: a stretch in which nothing happened wrote
   *  no part. */
  quiet(ms) {
    const n = this.out(ms), last = this.g.parts[n - 1], next = this.g.parts[n];
    if (!last || !next || next.from <= last.to) return null;
    if (ms * 1000 - SETTLE_US >= next.from) return next.from;
    const words = Math.floor((ms * 1000 - SETTLE_US - last.to) / QUIET_EVERY_US);
    return words > 0 ? last.to + words * QUIET_EVERY_US : null;
  }
  pointer(ms) {
    const n = this.out(ms), last = this.g.parts[n - 1] ?? null, now = Math.floor(ms) * 1000;
    return cborMap([[1, last?.n ?? null], [2, PERIOD_US], [3, this.g.headerHash], [4, last?.to ?? null], [5, now], [6, Math.floor(ms)], [7, this.quiet(ms)], [8, Buffer.from(this.g.id, 'hex')]]);
  }
  /** The answer to a path under the stream's folder: `{status, body, headers}`. */
  answer(path, ms) {
    const ok = (body) => ({ status: 200, body, headers: { 'content-type': 'application/octet-stream', 'cache-control': 'no-store' } });
    const none = () => ({ status: 404, body: Buffer.alloc(0), headers: { 'cache-control': 'no-store', 'x-souls-pointer': this.pointer(ms).toString('base64') } });
    if (path === 'pointer') return ok(this.pointer(ms));
    const m = /^g\/([0-9a-f]{64})\/(baseline|\d+)(\.text)?$/.exec(path);
    if (!m || m[1] !== this.g.id) return none();
    if (m[2] === 'baseline') { const b = m[3] ? this.g.text : this.g.baseline; return b ? ok(b) : none(); }
    const p = this.g.parts.slice(0, this.out(ms)).find((x) => x.n === Number(m[2]));
    if (!p) return none();
    return ok(m[3] ? p.text : p.bytes);
  }
}
