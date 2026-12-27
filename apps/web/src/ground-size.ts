// #10191: which ground is large, and its squares. In the first load of every page, so only this; the simple ground itself
// is FarGround.ts, which only a large world's page loads.
/** Side of a square, one of WorldEntityLayer's terrain sectors. */
export const BLOCK_M = 256;
/** The largest ground that is drawn whole, in squares. Up to here every square is real ground at once, as it always was:
 *  7 by 7 of them are the 1.5 km that a page holds and draws without a second thought (today's largest world, 1.2 km, has 36);
 *  memory and time to open grow with the area, and beyond this they are no longer those of a small world. */
export const WHOLE_GROUND_BLOCKS = 49;
export type Extent = readonly [number, number, number, number];
export type Blocks = { x: number; z: number; nx: number; nz: number };
/** The squares a ground of 64 m tiles covers: number of the first, and how many each way. */
export function blocksOf([x0, z0, x1, z1]: Extent, tileM = 64): Blocks {
  const per = BLOCK_M / tileM, at = (v: number) => Math.floor(Math.floor(v / tileM) / per), to = (v: number) => Math.floor((Math.ceil(v / tileM) - 1) / per);
  const x = at(x0), z = at(z0); return { x, z, nx: to(x1) - x + 1, nz: to(z1) - z + 1 };
}
/** The land of a ground whose tiles cover `[x0, z0, x1, z1]` (m): a side made to whole hundreds of metres ends there, its tiles
 *  at the next tile's edge; any other side (a world that has grown) ends where its tiles do. `said`: the bounds the world itself says it has;
 *  they count where they end in the outermost tile. */
export function landIn(covered: readonly number[], said: readonly number[] | null = null, tileM = 64): [number, number, number, number] {
  return covered.map((v, i) => { const past = said ? (i < 2 ? said[i] - v : v - said[i]) : -1; if (past >= 0 && past < tileM) return said![i];
    const h = Math.sign(v) * Math.floor(Math.abs(v) / 100) * 100; return Math.sign(v) * Math.ceil(Math.abs(h) / tileM) * tileM === v ? h : v; }) as [number, number, number, number];
}
/** The same for tiles by their keys (`tx,tz`); null for none. */
export function landOfTiles(keys: Iterable<string>, said: readonly number[] | null = null, tileM = 64): [number, number, number, number] | null {
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
  for (const k of keys) { const [x, z] = k.split(',').map(Number); x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); }
  return x1 < x0 ? null : landIn([x0 * tileM, z0 * tileM, (x1 + 1) * tileM, (z1 + 1) * tileM], said, tileM);
}
/** How long a finished square waits for the worker that finishes its colours, ms. */
export const COLOURS_LATE_MS = 4000;
/** How far past a large ground's farthest corner the land beyond it is drawn (far-land/1), m. */
export const LAND_BEYOND_M = 300;
export const largeGround = (extent: Extent): boolean => { const b = blocksOf(extent); return b.nx * b.nz > WHOLE_GROUND_BLOCKS; };
