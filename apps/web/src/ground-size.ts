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
/** How long a finished square waits for the worker that finishes its colours, ms. */
export const COLOURS_LATE_MS = 4000;
/** How far past a large ground's farthest corner the land beyond it is drawn (far-land/1), m. */
export const LAND_BEYOND_M = 300;
export const largeGround = (extent: Extent): boolean => { const b = blocksOf(extent); return b.nx * b.nz > WHOLE_GROUND_BLOCKS; };
