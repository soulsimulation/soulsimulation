// #10179: the things the world itself moves, as the page draws them. The reader's worker posts each one's rows
// (source/moving.ts); this keeps the newest minute of them and says where a body is at a moment of the world's time, in the
// form agreed for whoever draws one: place in mm, heading in millidegrees (0 faces +z, 90000 faces +x), what it walked on
// this way and what it is doing. Nothing here is a Soul: such a body is in no list of them and has no name of its own.
import { ROW, STEP_US, type MovedRows } from './source/moving.ts';

export const DOING = ['walks', 'turns', 'stands', 'looks', 'hurries', 'waits'] as const;
export type Doing = (typeof DOING)[number];

export type MovedState = {
  /** The moment, ms of the world's time. */
  t: number;
  /** Its middle on the ground, mm in the world; `y` the world's height there. */
  x: number; y: number; z: number;
  heading: number;
  /** mm a second over the ground, and mm walked on this way: 0 at each start. */
  speed: number; went: number;
  doing: Doing;
  /** While it waits: the heading towards whoever it waits for. */
  sees: number | null;
};

/** What a kind says of how one looks: read from its entry. */
export type MovedLook = { kind: string; look: string | null; size_mm: [number, number, number] };

export type MovedBody = MovedLook & {
  id: string;
  /** A whole number fixed for this body: what tells it from another of its kind. */
  seed: number;
  /** It is on a floor of its own, a building's or a deck, not on the open ground: the world's height is that floor's. */
  floor?: boolean;
  /** It has no walk and stands where it was put, which may be a table or a roof: clearly over the ground, it stays up there. */
  placed?: boolean;
  /** How it is at world time `t`, ms. Past the newest word of the world: as if nobody comes along; past the last row, and
   *  before the first, as at that row. */
  at(t: number): MovedState;
};

/** The frame a body's rows are in: its place (µm) and its turn `[w, x, y, z]`. */
export type Frame = { p: readonly [number, number, number]; q: readonly [number, number, number, number] };

/** The most rows kept of one of a live world's, a minute. */
const KEEP = 600;
/** For so long before its first row a live world's is drawn as at that row, µs: the page shows a moment some time before the
 *  newest word, and a thing whose walk has just come is no longer drawn as one that stands. */
const COMES_US = 3_000_000;
const MDEG = 180_000 / Math.PI;

/** What a body's rows are placed by: how it looks, what it is `in` and the frame of that, also when that is under way (`ride`, by
 *  world time µs). */
export type MovedOn = { look: MovedLook; in?: string | null; frame: Frame; floor?: boolean; placed?: boolean; ride?: (us: number) => Frame | null };

/** `on`: the frames a live world's rows are in, each from its moment on, newest last, and where one under way was `seen` last; the rows of
 *  the past are placed as they come. */
type Held = { look: MovedLook; floor: boolean; placed: boolean; seed: number; from: number; rows: Float64Array; gone: number; on: ({ from: number; seen?: Frame } & MovedOn)[] };

/** A whole number from an id (FNV-1a, 32 bits). */
export function seedOf(id: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 0x01000193) >>> 0;
  return h;
}

/** Turns the vector `[x, y, z]` by `q`. */
function turn(q: Frame['q'], x: number, y: number, z: number): [number, number, number] {
  const [w, a, b, c] = q, tx = 2 * (b * z - c * y), ty = 2 * (c * x - a * z), tz = 2 * (a * y - b * x);
  return [x + w * tx + (b * tz - c * ty), y + w * ty + (c * tx - a * tz), z + w * tz + (a * ty - b * tx)];
}

export class MovedBodies {
  private readonly held = new Map<string, Held>();
  private readonly most: number;

  /** `most`: the most rows kept of one before the newest that came; `Infinity` for a stretch of the past, read back and forth. */
  constructor(most = KEEP) { this.most = most; }

  /** Adds the rows a word of the world brought, those from the same moments said again in place of what was there. */
  keep(more: MovedRows | undefined, of: (id: string) => MovedOn | null): void {
    for (const [id, { from, rows }] of Object.entries(more ?? {})) {
      // A live world's that ceased to be such a thing stands where the world has it, at once; one taken away is drawn until
      // the picture is there (`remove`). The past is read back and forth.
      if (this.most < Infinity && Number.isNaN(rows[rows.length - ROW])) { if (this.held.get(id)?.gone === Infinity) this.held.delete(id); continue; }
      const is = of(id);
      if (!is) continue;
      const mine = rows.slice();
      if (this.most === Infinity) for (let i = 0; i < mine.length; i += ROW) place(mine, i, is.ride?.(from + (i / ROW) * STEP_US) ?? is.frame);
      const had = this.held.get(id), before = had ? (from - had.from) / STEP_US : -1;
      let all = mine, first = from, on: Held['on'] = [];
      // Joined to what is held when it goes on from it or says some of it again; a gap begins anew.
      if (had && before > 0 && before * ROW <= had.rows.length) {
        const keep = had.rows.subarray(Math.max(0, before - this.most) * ROW, before * ROW);
        all = new Float64Array(keep.length + mine.length);
        all.set(keep); all.set(mine, keep.length);
        first = from - (keep.length / ROW) * STEP_US;
        on = had.on.filter((o, i) => !(had.on[i + 1]?.from <= first));
      }
      this.held.set(id, { look: is.look, floor: !!is.floor, placed: !!is.placed, seed: seedOf(id), from: first, rows: all, gone: Infinity, on: this.most < Infinity ? since(on, from, is) : on });
    }
  }

  /** A live world's: what it stands on was itself moved, set out or was put down, as the world is from `at` on, µs. Its rows
   *  stay as they are, in that frame. */
  carried(id: string, at: number, is: MovedOn): void {
    const h = this.held.get(id), was = h?.on.at(-1);
    if (!h || was && was.in !== is.in) return; // it was itself put on another: its next rows are in the frame of that
    h.on = since(h.on, at, is); h.floor = !!is.floor; h.placed = !!is.placed;
  }
  ids(): Iterable<string> { return this.held.keys(); }

  /** Those taken from the world at world time `at`, µs: drawn until the picture is there. */
  remove(ids: Iterable<string>, at: number): void {
    for (const id of ids) { const h = this.held.get(id); if (h) h.gone = Math.min(h.gone, at); }
  }

  clear(): void { this.held.clear(); }
  get size(): number { return this.held.size; }

  /** The bodies there at world time `t`, ms. */
  at(t: number): MovedBody[] {
    const out: MovedBody[] = [], us = t * 1000, comes = this.most < Infinity ? COMES_US : STEP_US;
    for (const [id, h] of this.held) {
      if (us >= h.gone + 60_000_000 && this.most < Infinity) { this.held.delete(id); continue; }
      if (us >= h.gone || us < h.from - comes || Number.isNaN(h.rows[rowAt(h, us) * ROW])) continue;
      const on = under(h, us); if (on?.ride) on.seen = on.ride(us) ?? on.seen;
      out.push({ id, seed: h.seed, ...h.look, floor: h.floor, ...(h.placed ? { placed: true } : {}), at: (when) => read(this.held.get(id) ?? h, when * 1000) });
    }
    return out;
  }
}

/** `on` with what the rows are placed by from `from` on, if that is another than before. */
function since(on: Held['on'], from: number, is: MovedOn): Held['on'] {
  const was = on.at(-1), same = (k: 'p' | 'q') => was!.frame[k].every((v, i) => v === is.frame[k][i]);
  return was && was.in === is.in && !was.ride === !is.ride && same('p') && same('q') ? on : [...on.filter((o) => o.from < from), { from, ...is }];
}

/** Puts row `i` of `rows`, said in the frame `f`, into the world's. */
function place(rows: Float64Array, i: number, { p, q }: Frame): void {
  const at = turn(q, rows[i], rows[i + 1], rows[i + 2]), face = turn(q, rows[i + 3], 0, rows[i + 4]);
  rows[i] = at[0] + p[0]; rows[i + 1] = at[1] + p[1]; rows[i + 2] = at[2] + p[2]; rows[i + 3] = face[0]; rows[i + 4] = face[2];
  if (rows[i + 8] || rows[i + 9]) { const sees = turn(q, rows[i + 8], 0, rows[i + 9]); rows[i + 8] = sees[0]; rows[i + 9] = sees[2]; }
}
/** What a live world's stands on at `us`. */
function under(h: Held, us: number): Held['on'][number] | undefined {
  let k = h.on.length - 1;
  while (k > 0 && h.on[k].from > us) k--;
  return h.on[k];
}
/** The two rows a reading lies between, placed: read and done with at once. */
const TWO = new Float64Array(2 * ROW);

/** The row that holds at `us`: the last one said before it. */
const rowAt = (h: Held, us: number) => Math.min(h.rows.length / ROW - 1, Math.max(0, Math.floor((us - h.from) / STEP_US)));

function read(h: Held, us: number): MovedState {
  const last = h.rows.length / ROW - 1, now = rowAt(h, us);
  let r = h.rows, i = now;
  while (i > 0 && Number.isNaN(r[i * ROW])) i--; // asked for a time after it ceased: as it last was
  let a = i * ROW, b = i < last && !Number.isNaN(r[a + ROW]) ? a + ROW : a;
  const on = under(h, us);
  if (on) {
    const frame = on.ride ? on.ride(us) ?? on.seen ?? on.frame : on.frame; // taken from the world under way: where it was drawn last
    for (let j = 0; j < ROW; j++) { TWO[j] = r[a + j]; TWO[ROW + j] = r[b + j]; }
    r = TWO; a = 0; b = ROW;
    place(r, a, frame); place(r, b, frame);
  }
  const f = i < now ? 0 : Math.min(1, Math.max(0, (us - h.from) / STEP_US - i)), mix = (k: number) => r[a + k] + (r[b + k] - r[a + k]) * f;
  const doing = DOING[r[a + 7]] ?? 'stands', sees = r[a + 8] || r[a + 9];
  return {
    t: us / 1000,
    x: mix(0) / 1000, y: mix(1) / 1000, z: mix(2) / 1000,
    heading: Math.atan2(mix(3), mix(4)) * MDEG,
    speed: mix(5) / 1000,
    went: (r[b + 6] < r[a + 6] ? r[a + 6] : mix(6)) / 1000, // a new way began at the next row: nothing between the two
    doing,
    sees: sees ? Math.atan2(r[a + 8], r[a + 9]) * MDEG : null,
  };
}

let source: MovedBodies | null = null;
/** The live bridge hands its bodies over (null when it stops). */
export function setMovedBodies(s: MovedBodies | null): void { source = s; }
const NONE: readonly MovedBody[] = [];
/** The things the world itself moves that are there at world time `t`, ms, the moment the page shows: what the scene draws
 *  (WorldMovedBodies.ts). `past`: read from there instead (history.ts), while the page looks back. */
export const movedBodies = (t: number, past?: { moved(t: number): MovedBody[] } | null): readonly MovedBody[] =>
  past ? past.moved(t) : source?.size ? source.at(t) : NONE;

/** Whether what stands on node `on` has a floor of its own under it, a building's or a deck, and not the open ground. */
export function onAFloor(on: string | null | undefined, node: (id: string) => { kind: string; parent?: string | null } | undefined): boolean {
  for (let n = on ? node(on) : undefined, d = 0; n && d < 32; n = n.parent ? node(n.parent) : undefined, d++) if (/:floor(@|$)/.test(n.kind)) return true;
  return false;
}

const looksRead = new WeakMap<Uint8Array, MovedLook>();
/** What a kind's entry says of how such a thing looks and how big it is; an entry is read once. */
export function movedLook(kind: string, entry: Uint8Array | undefined): MovedLook {
  const had = entry && looksRead.get(entry);
  if (had) return had;
  const look = lookIn(kind, entry);
  if (entry) looksRead.set(entry, look);
  return look;
}

function lookIn(kind: string, entry: Uint8Array | undefined): MovedLook {
  let e: { looks?: { model?: unknown }; geometry?: { bounds_mm?: unknown } } = {};
  try { if (entry) e = JSON.parse(new TextDecoder().decode(entry)) ?? {}; } catch { /* drawn as a thing no entry describes */ }
  const size = e.geometry?.bounds_mm, model = e.looks?.model;
  return { kind: kind.split('@')[0], look: typeof model === 'string' && model.startsWith('look:') ? model : null,
    size_mm: Array.isArray(size) && size.length === 3 && size.every((v) => typeof v === 'number' && v > 0) ? (size as [number, number, number]) : [400, 400, 400] };
}
