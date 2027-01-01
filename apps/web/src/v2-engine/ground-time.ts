// The heights of a world's open ground: now, and at the moment the page looks back to. The stream's first copy gives the
// present ground; ground-versions.ts (loaded with the first edit or the first look back) keeps it up to date and knows the
// past's. One reader for all of them (`heightsOf`), from the field of tiles that the replica gives whole, however the world
// stores it. No library and no DOM: the entity layer loads this with the page.

import type { Water } from '@souls/ground';
import type { SheetGround } from './source/sheet-ground.ts';

/** A tile's side in m, its corners a side, and its key, as `@souls/ground` has them (a test holds them equal): the history's worker
 *  reads the ground with this file and does not load that library for them. */
const TILE_M = 64, TILE_N = TILE_M + 1;
export const tileKey = (tx: number, tz: number): string => `${tx},${tz}`;

type Tile = [number, number, Uint8Array, Uint8Array];
/** The ground's tiles as its record has them; `tilesChanged`: those the stream's reader found changed, where it knows. */
export type GroundField = { tileSize?: number; tiles?: Tile[]; tilesChanged?: string[] };
/** Heights in metres by tile (`tx,tz`), TILE_N² each. The same array is the same ground. */
export type Heights = ReadonlyMap<string, Float32Array>;

/** The tiles of a ground this page can draw: those of its own size. */
export const ownTiles = (g: GroundField | undefined): Tile[] => (g?.tiles && g.tileSize === TILE_M * 1000 ? g.tiles.filter((t) => t[2].byteLength === TILE_N * TILE_N * 4) : []);
/** One tile's heights (field 25: whole mm, little-endian) in metres. */
export function heightsOf(bytes: Uint8Array): Float32Array {
  const mm = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), h = new Float32Array(bytes.byteLength >> 2);
  for (let i = 0; i < h.length; i++) h[i] = mm.getInt32(i * 4, true) / 1000;
  return h;
}
const read = new WeakMap<Uint8Array, Float32Array>();
/** The heights of a tile's bytes as everybody on this page has them: one array for the terrain that is drawn and for the
 *  camera's map, kept as long as the bytes or a reader are. Nobody writes into it. */
export function heightsRead(bytes: Uint8Array): Float32Array {
  let h = read.get(bytes); if (!h) read.set(bytes, (h = heightsOf(bytes))); return h;
}
/** These bytes say what `heights` holds already: whoever reads them gets that array. */
export const readAs = (bytes: Uint8Array, heights: Float32Array): void => { read.set(bytes, heights); };
/** A ground's heights by tile, each tile read from its record's bytes when somebody first asks for it: a large world has
 *  hundreds of tiles (17 KB each), and a page that draws its published view, or a camera in a town, asks for few (#8120). */
export class TilesRead<K> implements ReadonlyMap<K, Float32Array> {
  private readonly tiles: Map<K, Uint8Array | Float32Array>;
  constructor(bytes: Iterable<readonly [K, Uint8Array]>) { this.tiles = new Map(bytes); }
  get size(): number { return this.tiles.size; }
  has(k: K): boolean { return this.tiles.has(k); }
  keys() { return this.tiles.keys(); }
  get(k: K): Float32Array | undefined {
    const t = this.tiles.get(k); if (t === undefined || t instanceof Float32Array) return t;
    const h = heightsRead(t); this.tiles.set(k, h); return h;
  }
  *entries(): MapIterator<[K, Float32Array]> { for (const k of this.tiles.keys()) yield [k, this.get(k)!]; }
  *values(): MapIterator<Float32Array> { for (const k of this.tiles.keys()) yield this.get(k)!; }
  [Symbol.iterator]() { return this.entries(); }
  forEach(fn: (h: Float32Array, k: K, m: ReadonlyMap<K, Float32Array>) => void): void { for (const [k, h] of this) fn(h, k, this); }
  /** Bytes of the tiles read so far. */
  get byteLength(): number { let b = 0; for (const t of this.tiles.values()) if (t instanceof Float32Array) b += t.byteLength; return b; }
}
/** The open ground's heights by tile, when its tiles are the page's own size. */
export function tileHeights(ground: GroundField | undefined): Heights {
  return new TilesRead(ownTiles(ground).map(([tx, tz, bytes]) => [tileKey(tx, tz), bytes] as const));
}

/** The ground of the world this page shows: the present one, the one the stream has named since, not taken yet, and who knows
 *  the past's (`GroundPast`), once asked for. `waters`: the open waters there are now (waters.ts); the same array is the same waters. `watersThen`: those of
 *  the moment of the past that is shown (things-then.ts), null in the present. `sheets`: how
 *  the ground has come since the first picture: by these sheets once the world has grown large, by its tiles again (null), undefined while
 *  that has not changed. `box`: the bounds a large world's ground has been given since, m. `bounds`: the
 *  world's own bounds, m, where it says them (land a creator added); null: as far as its tiles go. */
export const groundTime: { waters: Water[] | null; watersThen: Water[] | null; now: Heights | null; named: GroundField | null; sheets: SheetGround | null | undefined; box: number[] | null; bounds: [number, number, number, number] | null; past: { at(us: number): Heights | null } | null } = { waters: null, watersThen: null, now: null, named: null, sheets: undefined, box: null, bounds: null, past: null };
