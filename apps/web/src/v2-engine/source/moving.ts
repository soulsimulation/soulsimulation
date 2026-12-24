// #10179: things the world itself moves (a node's fields 112, its walk, and 113, a change of it). A walk is data: where such
// a thing is at a moment follows from the two fields and the world's time, by the replica's own formula (`roamAt`), so the
// world writes nothing while one goes its way. This side runs in the reader's worker, which holds the replica: it reads
// each such node's rows for the time a part spans, and a little ahead, and posts them (moved-bodies.ts reads them on the
// page).

/** The fields, as `replica::roam` numbers them. */
export const WALK = 112, CHANGE = 113;

/** What a node's record keeps of them: each field's canonical bytes, and from when the change holds, world µs. */
export type Roam = { walk: Uint8Array; change?: Uint8Array; since?: number };

/** The replica's `roamAt`: `count` rows from `from` on, `step` µs apart, each [`ROW`] whole numbers; throws by name. */
export type RoamAt = (walk: Uint8Array, change: Uint8Array, from: bigint, step: bigint, count: number) => ArrayLike<bigint>;

/** A row: x, y, z µm in its parent's frame; the way it faces, x and z in millionths; µm a second; µm walked on this way;
 *  what it is doing ([`DOING`]); the direction it sees somebody in, x and z (0, 0: nobody). */
export const ROW = 10;
/** How far apart two rows are, world µs: straight between them is within 5 mm of the walk. */
export const STEP_US = 100_000;
/** How far ahead of the newest word rows are read: where it will be if nobody comes along. Said again as more is known. */
export const AHEAD_US = 3_000_000;
/** The most rows read of one thing at a time, the newest: a generation's first part runs from the world's beginning. */
export const MOST = 300;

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

const none = new Uint8Array(), nowhere = () => new Float64Array(ROW).fill(NaN);
const same = (a?: Uint8Array, b?: Uint8Array) => a === b || (!!a && !!b && a.length === b.length && a.every((v, i) => v === b[i]));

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
      else if (!same(had.roam.walk, roam.walk) || !same(had.roam.change, roam.change)) {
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
    if (!(this.held.size || this.ended.size) || !roamAt || !Number.isFinite(to)) return undefined;
    const out: MovedRows = {}, end = Math.ceil((to + ahead) / STEP_US);
    for (const [id, at] of this.ended) out[id] = { from: Math.ceil(Math.max(0, at) / STEP_US) * STEP_US, rows: nowhere() };
    this.ended.clear();
    for (const [id, h] of this.held) {
      if (!drawn.has(id)) { h.read = -Infinity; continue; }
      const first = Math.max(Math.floor(h.read / STEP_US) + 1, end - most + 1), count = end - first + 1;
      if (count <= 0) continue;
      try {
        const rows = roamAt(h.roam.walk, h.roam.change ?? none, BigInt(first * STEP_US), BigInt(STEP_US), count);
        if (rows.length !== count * ROW) continue;
        out[id] = { from: first * STEP_US, rows: Float64Array.from(rows as ArrayLike<never>, Number) };
        h.read = end * STEP_US;
      } catch { this.held.delete(id); /* no walk the world would move it by: it stands where it was placed */ }
    }
    return Object.keys(out).length ? out : undefined;
  }
}

/** Every row of a stretch of the past, from world time `from` to `to`: of what was there as it began (`nodes`) and of what
 *  each change in it brought, put and took away. Undefined when the world moved nothing. */
export function rowsOver(roamAt: RoamAt | undefined, nodes: Iterable<{ id: string; roam?: Roam }>, changes: Iterable<{ at: number; nodes: Iterable<{ id: string; roam?: Roam }>; removed: Iterable<string> }>, from: number, to: number): MovedRows | undefined {
  const moving = new Moving(), all = { has: () => true }, out: MovedRows = {};
  const read = () => {
    for (const [id, more] of Object.entries(moving.rows(roamAt, all, to, 0, Infinity) ?? {})) {
      const had = out[id], before = had ? Math.round((more.from - had.from) / STEP_US) * ROW : 0;
      if (!had || before <= 0) { out[id] = more; continue; }
      const rows = new Float64Array(before + more.rows.length).fill(NaN);
      rows.set(had.rows.subarray(0, before)); rows.set(more.rows, before);
      out[id] = { from: had.from, rows };
    }
  };
  moving.know(nodes, [], from); read();
  for (const c of changes) { moving.know(c.nodes, c.removed, c.at); read(); }
  return Object.keys(out).length ? out : undefined;
}
