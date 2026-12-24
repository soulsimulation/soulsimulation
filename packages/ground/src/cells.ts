// The cells of a grid that a thing is entered into: the one way the page spreads a box over cells (the plants' blocked
// ground, the ground cover's areas, the camera's space map, the model's index of solids). A thing is entered only as far
// as the world reaches and `EDGE_M` round it. No imports, so a worker takes it alone.

/** A rectangle on the ground [x0, z0, x1, z1], metres. */
export type Rect = readonly [number, number, number, number];

/** How far a drawn thing's own box reaches in a grid from its middle, at most, metres: 1 km across. The thing is drawn as
 *  large as it is; only the cells it is entered into are held to this. */
export const OWN_REACH = 500;
/** How far round the world cells still count, metres. The page takes a world's extent in whole hundreds, towards zero, and
 *  what lies at its edge (a shore, a road that leaves it) goes on beyond it: 160 m in the worlds we ship. */
export const EDGE_M = 500;
/** An own box's reach from its middle as a grid counts it. */
export const ownReach = (reach: number): number => Math.min(reach, OWN_REACH);

/** A thing's own bounds, held to `OWN_REACH` round their middle. */
export function ownRect([x0, z0, x1, z1]: Rect): Rect {
  const x = (x0 + x1) / 2, z = (z0 + z1) / 2, hx = ownReach((x1 - x0) / 2), hz = ownReach((z1 - z0) / 2);
  return hx < (x1 - x0) / 2 || hz < (z1 - z0) / 2 ? [x - hx, z - hz, x + hx, z + hz] : [x0, z0, x1, z1];
}

/** Calls `put` with every cell of side `cell` that a box reaches, row by row, within the world and `EDGE_M` round it
 *  (`world` null: where the world ends is not known, the box as it is). A box with an end that is no number has no cells. */
export function eachCell([x0, z0, x1, z1]: Rect, cell: number, world: Rect | null, put: (i: number, j: number) => void): void {
  let i0 = Math.floor(x0 / cell), j0 = Math.floor(z0 / cell), i1 = Math.floor(x1 / cell), j1 = Math.floor(z1 / cell);
  if (world) { i0 = Math.max(i0, Math.floor((world[0] - EDGE_M) / cell)); j0 = Math.max(j0, Math.floor((world[1] - EDGE_M) / cell)); i1 = Math.min(i1, Math.ceil((world[2] + EDGE_M) / cell) - 1); j1 = Math.min(j1, Math.ceil((world[3] + EDGE_M) / cell) - 1); }
  if (!Number.isFinite(i0 + j0 + i1 + j1)) return;
  for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) put(i, j);
}
