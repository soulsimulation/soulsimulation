// The versions of a world's ground (ground-time.ts): the present one as creators shape it, and the past's as each history
// bundle holds it. A version shares every tile that did not change with the one before it. WorldEntityLayer asks for the one
// of the moment shown in each frame and exchanges only the tiles that differ (ground-maker.ts). Loaded with the first edit or
// the first look back; the history worker has its half here too.
import { same } from './source/same-record.ts';
import { groundTime, heightsOf, heightsRead, ownTiles, readAs, tileKey, type GroundField, type Heights } from './ground-time.ts';

/** What a ground differs in from the one before it: the new heights of a tile, or null where it has none any more. */
export type GroundChange = [key: string, heights: Float32Array | null][];
/** A ground from time `at` (µs) on, as what changed since the step before it. */
export type GroundStep = { at: number; tiles: GroundChange };
/** What the history worker says of a bundle's ground. The first step is against the last one it sent; `whole`: against none. */
export type GroundNews = { whole?: true; steps: GroundStep[] };

/** Edits closer together than this are one step of the past (µs). */
export const STEP_US = 500_000;
/** The past keeps at most this many windows, and this many tiles that are not the present ground's (17 KB each: 35 MB). */
export const MOST_WINDOWS = 12, MOST_TILES = 2048;

const equal = (a: Float32Array | undefined, b: Float32Array): boolean => {
  if (!a) return false; if (a === b) return true;
  for (let i = 0; i < b.length; i++) if (a[i] !== b[i]) return false;
  return true;
};
/** The tiles in which two grounds differ. */
export function differs(a: Heights, b: Heights): GroundChange {
  const out: GroundChange = [];
  if (a === b) return out;
  for (const [k, h] of b) if (a.get(k) !== h) out.push([k, h]);
  for (const k of a.keys()) if (!b.has(k)) out.push([k, null]);
  return out;
}
/** A ground with some tiles changed; the same ground when there are none. */
export function changed(a: Heights, tiles: GroundChange): Heights {
  if (!tiles.length) return a;
  const out = new Map(a);
  for (const [k, h] of tiles) if (h) out.set(k, h); else out.delete(k);
  return out;
}
const after = (a: Heights, steps: readonly GroundStep[]): Heights => changed(a, steps.flatMap((s) => s.tiles));

const TILES = 25, fieldsOf = (n: Map<number, unknown>) => n.get(6) as Map<number, unknown> | undefined;
const groundNode = (nodes: Map<number, unknown>[]) => nodes.find((n) => /:ground$/.test(String(n.get(2)).split('@')[0]) && Array.isArray(fieldsOf(n)?.get(TILES)));
const tilesIn = (rows: unknown): NonNullable<GroundField['tiles']> => (rows as unknown[][]).map((t) => [Number(t[0]), Number(t[1]), t[2] as Uint8Array, t[3] as Uint8Array]);
/** What a history says of the open ground at a time: all of it, or (`some`) only the tiles that changed then. */
export type GroundSaid = { at: number; ground: GroundField; some?: true };
/** The open ground among a bundle's nodes at a time in it (fields 24, 25); not a large world's, which names files of its own. */
export function groundIn(nodes: Map<number, unknown>[], at: number): GroundSaid[] {
  const n = groundNode(nodes), f = n && fieldsOf(n);
  return f ? [{ at, ground: { tileSize: Number(f.get(24)), tiles: tilesIn(f.get(TILES)) } }] : [];
}
/** All that a bundle's `historyTimeline` says of the open ground, in time order. It gives a large ground whole at the start, and
 *  where it was dug only the tiles that changed (`4: [[id, field, [row, …]], …]` of a moment). */
export function groundsOf(timeline: Map<number, unknown>): GroundSaid[] {
  const said: GroundSaid[] = []; let of = '', tileSize: number | undefined;
  const whole = (nodes: Map<number, unknown>[], at: number) => { for (const g of groundIn(nodes, at)) { said.push(g); tileSize = g.ground.tileSize; of = String(groundNode(nodes)!.get(1)); } };
  whole(timeline.get(2) as Map<number, unknown>[], Number(timeline.get(1)));
  for (const t of timeline.get(3) as Map<number, unknown>[]) {
    const at = Number(t.get(1)); whole(t.get(2) as Map<number, unknown>[], at);
    for (const [id, field, rows] of (t.get(4) as unknown[][] | undefined) ?? []) if (Number(field) === TILES && String(id) === of) said.push({ at, ground: { tileSize, tiles: tilesIn(rows) }, some: true });
  }
  return said;
}
/** The history worker's half: what a bundle's ground differs in from the last one it sent. The world names its ground again
 *  whenever something is put on it, and every bundle holds it whole, so most of the time there is nothing to send. */
export class GroundSender {
  private last: Map<string, Uint8Array> | null = null;
  news(grounds: readonly GroundSaid[]): GroundNews | undefined {
    const steps: GroundStep[] = [], whole = !this.last;
    for (const { at, ground, some } of grounds) {
      const last = (this.last ??= new Map()), tiles: GroundChange = [], has = new Set<string>();
      for (const [tx, tz, bytes] of ownTiles(ground)) {
        const k = tileKey(tx, tz); has.add(k);
        if (same(last.get(k), bytes)) continue;
        last.set(k, bytes.slice()); tiles.push([k, heightsOf(bytes)]); // a copy: `bytes` is a view of the whole bundle
      }
      if (!some) for (const k of [...last.keys()]) if (!has.has(k)) { last.delete(k); tiles.push([k, null]); }
      steps.push({ at, tiles });
    }
    return steps.length ? { ...(whole ? { whole: true as const } : {}), steps } : undefined;
  }
}
/** The buffers of a message that need no copy. */
export const buffersOf = (n: GroundNews | undefined): ArrayBuffer[] => (n?.steps ?? []).flatMap((s) => s.tiles.flatMap(([, h]) => (h ? [h.buffer as ArrayBuffer] : [])));

/** A stretch of the past: the ground it begins with and what changed in it, oldest first. */
export type GroundSpan = { base: Heights; steps: GroundStep[] };
type Window = GroundSpan & { from: number; to: number; shown?: { n: number; heights: Heights } };

/** Takes the present ground as the stream has named it again. Whether anything in it is new. */
export function streamed(ground: GroundField): boolean {
  const live = groundTime.now, look = ground.tilesChanged && new Set(ground.tilesChanged); if (!live) return false;
  const tiles: GroundChange = [], has = new Set<string>();
  for (const [tx, tz, bytes] of ownTiles(ground)) {
    const k = tileKey(tx, tz); has.add(k); if (look && !look.has(k)) continue;
    const was = live.get(k), h = heightsRead(bytes); if (was && equal(was, h)) readAs(bytes, was); else tiles.push([k, h]);
  }
  if (!has.size) return false; // a ground of another tile size, or none: the page keeps what it draws
  for (const k of live.keys()) if (!has.has(k)) tiles.push([k, null]);
  groundTime.now = changed(live, tiles);
  return tiles.length > 0;
}

/** The ground of the past the page has read. */
export class GroundPast {
  private windows: Window[] = [];
  private said: Heights = new Map(); // the last ground the history worker told of
  /** What the worker says of one bundle, in the order it says it: the ground of that stretch. A tile equal to the present
   *  one is the present one, so that going back to a time with the same ground changes nothing. */
  told(news: GroundNews | undefined): GroundSpan | undefined {
    if (!news?.steps.length) return undefined;
    const spare = (t: GroundChange): GroundChange => t.map(([k, h]) => { const l = groundTime.now?.get(k); return h && l && equal(l, h) ? [k, l] : [k, h]; });
    const [first, ...rest] = news.steps.map((s) => ({ at: s.at, tiles: spare(s.tiles) }));
    const base = changed(news.whole ? new Map() : this.said, first.tiles);
    this.said = after(base, rest);
    return { base, steps: rest.filter((s) => s.tiles.length) };
  }
  /** A window of the past the page will play: its bundles' stretches, each from its own time on. */
  window(from: number, to: number, spans: readonly { at: number; span: GroundSpan }[]): void {
    if (!spans.length) return;
    let end = spans[0].span.base; const steps: GroundStep[] = [];
    for (const { at, span } of spans) {
      const jump = differs(end, span.base); if (jump.length) steps.push({ at, tiles: jump });
      steps.push(...span.steps); end = after(span.base, span.steps);
    }
    const w: Window = { from, to, base: spans[0].span.base, steps: gathered(steps, STEP_US) };
    for (let every = STEP_US * 2; w.steps.length > 1 && w.steps.reduce((n, s) => n + s.tiles.length, 0) > MOST_TILES / 2; every *= 2) w.steps = gathered(w.steps, every);
    this.windows.push(w);
    while (this.windows.length > 1 && (this.windows.length > MOST_WINDOWS || this.tilesKept() > MOST_TILES)) this.windows.shift();
  }
  /** Tiles held for the past that the present ground does not use. */
  tilesKept(): number {
    const live = new Set(groundTime.now?.values()), all = new Set<Float32Array>();
    for (const w of this.windows) { for (const h of w.base.values()) if (!live.has(h)) all.add(h); for (const s of w.steps) for (const [, h] of s.tiles) if (h && !live.has(h)) all.add(h); }
    return all.size;
  }
  /** The ground at a moment (µs); null when it is not known. */
  at(us: number): Heights | null {
    let w: Window | undefined; for (let i = this.windows.length - 1; i >= 0 && !w; i--) if (this.windows[i].from <= us && us <= this.windows[i].to) w = this.windows[i];
    if (!w) return null;
    let n = 0; while (n < w.steps.length && w.steps[n].at <= us) n++;
    if (w.shown?.n !== n) w.shown = { n, heights: after(w.base, w.steps.slice(0, n)) };
    return w.shown.heights;
  }
}
/** Steps of the same stretch of `every` µs become one, at the time of its last. */
function gathered(steps: readonly GroundStep[], every: number): GroundStep[] {
  const out: GroundStep[] = [];
  for (const s of steps) {
    const l = out.at(-1);
    if (l && Math.floor(l.at / every) === Math.floor(s.at / every)) out[out.length - 1] = { at: s.at, tiles: [...new Map([...l.tiles, ...s.tiles])] };
    else out.push(s);
  }
  return out;
}
