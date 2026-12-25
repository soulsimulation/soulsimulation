// #10179: things the world itself moves (a node's fields 112, its walk, and 113, a change of it). A walk is data: where such
// a thing is at a moment follows from the two fields and the world's time, by the replica's own formula (`roamAt`), so the
// world writes nothing while one goes its way. This side runs in the reader's worker, which holds the replica: it reads
// each such node's rows for the time a part spans, and a little ahead, and posts them (moved-bodies.ts reads them on the
// page).
import { KIND_MODELS } from './kind-models.ts';

/** The fields, as `replica::roam` numbers them. */
export const WALK = 112, CHANGE = 113;

/** What a node's record keeps of them: each field's canonical bytes, and from when the change holds, world µs. `stands`: the
 *  row it stands at, for want of a walk, or of a replica that reads it (`ifRead`). */
export type Roam = { walk: Uint8Array; change?: Uint8Array; since?: number; stands?: readonly number[] };

/** The replica's `roamAt`: `count` rows from `from` on, `step` µs apart, each [`ROW`] whole numbers; throws by name. */
export type RoamAt = (walk: Uint8Array, change: Uint8Array, from: bigint, step: bigint, count: number) => ArrayLike<bigint>;

/** A row: x, y, z µm in its parent's frame; the way it faces, x and z in millionths; µm a second; µm walked on this way;
 *  what it is doing ([`DOING`]); the direction it sees somebody in, x and z (0, 0: nobody). */
export const ROW = 10;
/** What a row says it is doing when it stands (moved-bodies.ts `DOING`). */
const STANDS = 2;
/** How far apart two rows are, world µs: straight between them is within 5 mm of the walk. */
export const STEP_US = 100_000;
/** How far ahead of the newest word rows are read: where it will be if nobody comes along. Said again as more is known. */
export const AHEAD_US = 3_000_000;
/** The most rows read of one thing at a time, the newest: a generation's first part runs from the world's beginning. */
export const MOST = 300;
/** The most rows the replica's `roamAt` gives in one call, some seven minutes of them: more are asked for in pieces. */
const PIECE = 4096;

/** Rows by node id: from when (a whole number of steps), and the rows, flat. A row of NaN: from then on it is no such thing
 *  (its walk was taken from it, or it from the world), until a row that is one. */
export type MovedRows = Record<string, { from: number; rows: Float64Array }>;

/** The two fields of a record, if it is a thing the world moves; an emptied walk is none. */
export function roamOf(f: ReadonlyMap<number, unknown>, encode: (v: unknown) => Uint8Array): { roam?: Roam } {
  const walk = f.get(WALK), change = f.get(CHANGE);
  if (!(walk instanceof Map) || !walk.size) return {};
  const now = change instanceof Map && change.size ? { change: encode(change), since: Number(change.get(1)) } : {};
  return { roam: { walk: encode(walk), ...now } };
}
/** The row of a thing that stands where its record has it: its place, and the way it was placed to face. */
function placed({ pos: [x, y, z], rot: [w, a, b, c] }: { pos: readonly number[]; rot: readonly number[] }): number[] {
  const n = w * w + a * a + b * b + c * c || 1, fx = 2 * (a * c + w * b) / n, fz = 1 - 2 * (a * a + b * b) / n, f = Math.hypot(fx, fz) || 1;
  return [x, y, z, fx / f * 1e6, (fz / f || (fx ? 0 : 1)) * 1e6, 0, 0, STANDS, 0, 0];
}
/** `rec` as it is, when the replica `roamAt` is of can say where the thing is. The replica is the world's own copy: an older one
 *  has no such reading, or none of this walk. And a thing may have no walk at all: just placed, or put where there is no ground to
 *  walk on. Then one whose kind has a look of its own (`models`) is one the world moves all the same, and stands where it was
 *  placed (#10510, #10178), unless it is in a slot, where what holds it says how it lies; any other is drawn like a chair or a lamp. */
export function ifRead<T extends { id?: string; kind?: string; slot?: number | null; pos?: readonly number[]; rot?: readonly number[]; roam?: Roam }>(rec: T, roamAt: RoamAt | undefined, models: Readonly<Record<string, string>> = KIND_MODELS): T {
  const r = rec.roam;
  if (r) try { if (roamAt?.(r.walk, r.change ?? none, BigInt(r.since ?? 0), BigInt(STEP_US), 1).length === ROW) return rec; } catch { /* it refuses the walk */ }
  if (rec.pos && rec.rot && rec.slot == null && Object.hasOwn(models, rec.kind?.split('@')[0] ?? '')) rec.roam = { walk: r?.walk ?? none, stands: placed({ pos: rec.pos, rot: rec.rot }) };
  else if (r) delete rec.roam;
  return rec;
}

const none = new Uint8Array(), nowhere = () => new Float64Array(ROW).fill(NaN);
/** `count` rows from step `first` on. */
function readRows(roamAt: RoamAt | undefined, { walk, change, stands }: Roam, first: number, count: number): Float64Array {
  const out = new Float64Array(count * ROW);
  if (stands) { for (let k = 0; k < count; k++) out.set(stands, k * ROW); return out; }
  if (!roamAt) throw Error('roamAt: this replica has none');
  for (let k = 0; k < count;) {
    const some = roamAt(walk, change ?? none, BigInt((first + k) * STEP_US), BigInt(STEP_US), Math.min(PIECE, count - k));
    if (!some.length || some.length % ROW || k + some.length / ROW > count) throw Error(`roamAt: ${some.length} numbers for ${count - k} rows`);
    out.set(Float64Array.from(some as ArrayLike<never>, Number), k * ROW);
    k += some.length / ROW;
  }
  return out;
}
const same = (a?: ArrayLike<number>, b?: ArrayLike<number>) => a === b || (!!a && !!b && a.length === b.length && Array.prototype.every.call(a, (v, i) => v === b[i]));

/** The things the world moves, as the reader's worker keeps them. */
export class Moving {
  private readonly held = new Map<string, { roam: Roam; read: number }>();
  /** Those that ceased to be such things since the rows were read last, and when, µs. */
  private readonly ended = new Map<string, number>();

  /** The nodes a part or a whole copy brought, and those it took away; `from`: when the part begins, µs: a thing that is
   *  new in it was nowhere before. */
  know(nodes: Iterable<{ id: string; roam?: Roam }>, removed: Iterable<string> = [], from = -Infinity): void {
    const end = (id: string) => { if (this.held.delete(id)) this.ended.set(id, from); };
    for (const id of removed) end(id);
    for (const { id, roam } of nodes) {
      const had = this.held.get(id);
      if (!roam) end(id);
      else if (!had) { this.held.set(id, { roam, read: from - STEP_US }); this.ended.delete(id); }
      else if (!same(had.roam.walk, roam.walk) || !same(had.roam.change, roam.change) || !same(had.roam.stands, roam.stands)) {
        // What was read of it before its change holds, or before a walk that names none came, stays as it was read.
        had.read = Math.min(had.read, roam.since ?? from);
        had.roam = roam;
      }
    }
  }

  get size(): number { return this.held.size; }

  /** The rows of each of them that is `drawn`, for world time up to `to` and `ahead` more: those not read yet, and those
   *  said again since something changed; at most the newest `most` of each; and the end of those that ceased. Undefined
   *  with none. */
  rows(roamAt: RoamAt | undefined, drawn: { has(id: string): boolean }, to: number, ahead = AHEAD_US, most = MOST): MovedRows | undefined {
    if (!(this.held.size || this.ended.size) || !Number.isFinite(to)) return undefined;
    const out: MovedRows = {}, end = Math.ceil((to + ahead) / STEP_US);
    for (const [id, at] of this.ended) out[id] = { from: Math.ceil(Math.max(0, at) / STEP_US) * STEP_US, rows: nowhere() };
    this.ended.clear();
    for (const [id, h] of this.held) {
      if (!drawn.has(id)) { h.read = -Infinity; continue; }
      const first = Math.max(Math.floor(h.read / STEP_US) + 1, end - most + 1), count = end - first + 1;
      if (count <= 0) continue;
      try {
        out[id] = { from: first * STEP_US, rows: readRows(roamAt, h.roam, first, count) };
        h.read = end * STEP_US;
      } catch { this.held.delete(id); /* no walk the world would move it by: it stands where it was placed */ }
    }
    return Object.keys(out).length ? out : undefined;
  }
}

/** Every row of a stretch of the past, from world time `from` to `to`: of `nodes`, as they were at `from` or at a time before
 *  it, and of what each change since then brought, put and took away. Undefined when the world moved nothing. */
export function rowsOver(roamAt: RoamAt | undefined, nodes: Iterable<{ id: string; roam?: Roam }>, changes: Iterable<{ at: number; nodes: Iterable<{ id: string; roam?: Roam }>; removed: Iterable<string> }>, from: number, to: number): MovedRows | undefined {
  // None from before `from`: a thing that walks writes nothing, so what holds then can have been said a day before.
  const moving = new Moving(), all = { has: () => true }, out: MovedRows = {}, first = Math.floor(from / STEP_US), most = Math.ceil(to / STEP_US) - first + 1;
  const read = () => {
    for (const [id, more] of Object.entries(moving.rows(roamAt, all, to, 0, most) ?? {})) {
      const had = out[id], before = had ? Math.round((more.from - had.from) / STEP_US) * ROW : 0;
      if (!had || before <= 0) { out[id] = more; continue; }
      const rows = new Float64Array(before + more.rows.length).fill(NaN);
      rows.set(had.rows.subarray(0, before)); rows.set(more.rows, before);
      out[id] = { from: had.from, rows };
    }
  };
  moving.know(nodes, [], from);
  let begun = false;
  for (const c of changes) {
    if (!begun && c.at > first * STEP_US) { begun = true; read(); }
    moving.know(c.nodes, c.removed, c.at);
    if (begun) read();
  }
  if (!begun) read();
  return Object.keys(out).length ? out : undefined;
}

/** `rowsOver` of a stretch of which the world kept nothing after `kept` (#10378): there the picture is as the world was then,
 *  and so each stands as it then was, instead of walking on by a walk the world may have changed since. */
export function rowsKept(roamAt: RoamAt | undefined, nodes: Parameters<typeof rowsOver>[1], changes: Parameters<typeof rowsOver>[2], from: number, to: number, kept: number): MovedRows | undefined {
  if (kept >= to) return rowsOver(roamAt, nodes, changes, from, to);
  const known = rowsOver(roamAt, nodes, changes, Math.min(from, kept), kept), end = Math.ceil(to / STEP_US);
  for (const [id, r] of Object.entries(known ?? {})) {
    const had = Math.round(r.from / STEP_US), first = Math.max(had, Math.floor(from / STEP_US)), last = r.rows.length / ROW - 1, rows = new Float64Array((end - first + 1) * ROW);
    for (let i = 0; i <= end - first; i++) {
      const at = Math.min(first + i - had, last) * ROW;
      rows.set(r.rows.subarray(at, at + ROW), i * ROW);
      if (first + i - had > last && !Number.isNaN(r.rows[at])) { rows[i * ROW + 5] = 0; rows[i * ROW + 7] = STANDS; }
    }
    known![id] = { from: first * STEP_US, rows };
  }
  return known;
}
