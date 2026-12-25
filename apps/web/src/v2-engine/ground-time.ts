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
  const mm = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), h = new Float32Array(TILE_N * TILE_N);
  for (let i = 0; i < h.length; i++) h[i] = mm.getInt32(i * 4, true) / 1000;
  return h;
}
/** The open ground's heights by tile, when its tiles are the page's own size. */
export function tileHeights(ground: GroundField | undefined): Map<string, Float32Array> {
  return new Map(ownTiles(ground).map(([tx, tz, bytes]) => [tileKey(tx, tz), heightsOf(bytes)]));
}

/** The ground of the world this page shows: the present one, the one the stream has named since, not taken yet, and who knows
 *  the past's (`GroundPast`), once asked for. `waters`: the open waters there are now (waters.ts); the same array is the same waters. `watersThen`: those of
 *  the moment of the past that is shown (things-then.ts), null in the present. `sheets`: how
 *  the ground has come since the first picture: by these sheets once the world has grown large, by its tiles again (null), undefined while
 *  that has not changed. `box`: the bounds a large world's ground has been given since, m. `bounds`: the
 *  world's own bounds, m, where it says them (land a creator added); null: as far as its tiles go. */
export const groundTime: { waters: Water[] | null; watersThen: Water[] | null; now: Heights | null; named: GroundField | null; sheets: SheetGround | null | undefined; box: number[] | null; bounds: [number, number, number, number] | null; past: { at(us: number): Heights | null } | null } = { waters: null, watersThen: null, now: null, named: null, sheets: undefined, box: null, bounds: null, past: null };
