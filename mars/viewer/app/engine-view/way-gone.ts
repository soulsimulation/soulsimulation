// #4932, #10414: the way a thing on wheels has gone, from where it is drawn frame to frame, and what turns by it: its
// wheels and cranks (apps/web/src/gen-mesh/rolling.ts) and the feet of whoever pedals it (recorded-games.ts
// `pedallingFeet`). One count for both, so a foot is where its pedal is drawn.

/** How far a thing goes in one turn of its cranks, metres (a city bicycle's middle gear). */
export const CRANK_TURN_M = 5;
/** A longer step between two frames is a jump (the page was hidden, the thing came from elsewhere), not a way gone. */
const JUMP_M = 3;

/** Where a thing was last drawn and how far it has gone along its own heading since, in metres of its own frame; `yaw` and
 *  `steer`: the way it faced then, and the angle its front wheels stand at (rolling.ts), radians about +y. */
export type Rolled = { x: number; z: number; gone: number; yaw?: number; steer?: number };

/** How far the thing has gone once it is drawn at (x, z), its front toward (aheadX, aheadZ): only the way along its heading
 *  turns a wheel, so a thing set aside sideways does not roll. */
export function goneAt(was: Readonly<Rolled>, x: number, z: number, aheadX: number, aheadZ: number, scale = 1): number {
  const dx = x - was.x, dz = z - was.z;
  return Math.hypot(dx, dz) <= JUMP_M ? was.gone + (dx * aheadX + dz * aheadZ) / scale : was.gone;
}

/** The turn of its cranks, radians, forward over the top. */
export const crankTurn = (gone: number) => gone / CRANK_TURN_M * Math.PI * 2;

/** The things whose wheels turn as they go, by the page's id, as last drawn. The layer that draws them writes it; the
 *  bodies, which are posed before it, go on from there to where their thing is about to be drawn. */
export const drawnWays = new Map<string, Readonly<Rolled>>();
