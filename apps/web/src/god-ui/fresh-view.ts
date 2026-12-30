// Where the creator's camera goes to see what was just built: over the open ground beside it, looking down at it a little,
// from the side the creator already looks from when that is free. The eye has nothing over it (so it is in no house and under
// no roof), nothing at its nose, and a clear line to the thing's middle, its top and both its sides. Where no such place is
// found, the camera stays: a wall is worse than the picture the creator has.
//
// Pure: the drawn world is asked through camera/landing.ts's probe. It chooses a view only; WorldRtsCamera flies there.
import type { Landing, LandingWorld } from '../camera/landing.ts';
import type { V3 } from '../camera/place-shot.ts';

export type Box = { min: V3; max: V3 };
export const FRESH_VIEW = {
  /** How much of the picture's half the thing takes from the farthest place, and the nearest any eye stands (m). */
  share: 0.33, near: 6,
  /** The distances tried, as parts of the farthest one, and the angles down to the thing (degrees). */
  far: [1, 0.75, 0.55], down: [22, 34, 48, 14],
  /** Round the thing from the creator's own side, the smallest turn first (degrees). */
  turns: [0, 25, -25, 50, -50, 80, -80, 110, -110, 145, -145, 180],
  /** Free room round the eye, and its least height over the ground (m). */
  clear: 0.8, over: 1.5,
  /** Whatever stands over the eye up to here covers it (m). */
  cover: 60,
  /** A ray that comes this near the thing has reached it (m). */
  skin: 0.12,
} as const;

const DEG = Math.PI / 180, F = FRESH_VIEW, DOWN: V3 = [0, -1, 0], UP: V3 = [0, 1, 0];
const ROUND: readonly V3[] = Array.from({ length: 8 }, (_, i) => [Math.sin(i * 45 * DEG), 0, -Math.cos(i * 45 * DEG)] as const);
const back = (u: V3): V3 => [-u[0], -u[1], -u[2]];

/** How far along the ray from `a` the box begins, `skin` wider all round; null: the ray misses it. */
function enters(b: Box, a: V3, u: V3): number | null {
  let t0 = 0, t1 = Infinity;
  for (let k = 0; k < 3; k++) {
    const lo = b.min[k]! - F.skin - a[k]!, hi = b.max[k]! + F.skin - a[k]!;
    if (Math.abs(u[k]!) < 1e-9) { if (lo > 0 || hi < 0) return null; continue; }
    t0 = Math.max(t0, Math.min(lo / u[k]!, hi / u[k]!)); t1 = Math.min(t1, Math.max(lo / u[k]!, hi / u[k]!));
  }
  return t0 <= t1 ? t0 : null;
}
/** Whether `p` of the thing is in clear sight from `eye`: nothing drawn between them, asked both ways (a drawn face is
 *  one-sided), and no rise of the ground. */
function sees(w: LandingWorld, box: Box, eye: V3, p: V3): boolean {
  const d: V3 = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]], l = Math.hypot(...d), u: V3 = [d[0] / l, d[1] / l, d[2] / l], far = enters(box, eye, u);
  if (far === null) return false;
  if (far < 0.05) return true;
  for (let s = 1; s < far - 0.5; s++) { const g = w.ground(eye[0] + u[0] * s, eye[2] + u[2] * s); if (g !== null && eye[1] + u[1] * s < g) return false; }
  return w.solid(eye, u, far) === null && w.solid([eye[0] + u[0] * far, eye[1] + u[1] * far, eye[2] + u[2] * far], back(u), far) === null;
}

/** Null too once the page's time for choosing is over (`world.cut` rays asked): the rest would all be asked in one frame.
 *  A view of what stands in `box`, for an eye now at `eye`; `half`: the tangent of half the picture's height, `aspect`: its
 *  width over its height. Null: there is no free one. */
export function freshView(world: LandingWorld, box: Box, eye: V3, half: number, aspect: number): Landing | null {
  let asked = 0; const late = () => world.cut !== undefined && asked > world.cut, w: LandingWorld = { ...world, solid: (from, u, far) => { asked++; return world.solid(from, u, far); } };
  const c: V3 = [(box.min[0] + box.max[0]) / 2, (box.min[1] + box.max[1]) / 2, (box.min[2] + box.max[2]) / 2];
  const size: V3 = [box.max[0] - box.min[0], box.max[1] - box.min[1], box.max[2] - box.min[2]], r = Math.max(0.5, Math.hypot(...size) / 2);
  const fits = r / (half * Math.min(1, aspect)), most = Math.max(F.near, Math.min(fits / F.share, Math.max(45, fits * 1.2)));
  const from = Math.hypot(eye[0] - c[0], eye[2] - c[2]) > 0.5 ? Math.atan2(eye[0] - c[0], eye[2] - c[2]) : 0;
  for (const part of F.far) {
    const far = Math.max(F.near, r + 2, most * part);
    for (const down of F.down) for (const turn of F.turns) {
      if (late()) return null;
      const a = from + turn * DEG, flat = Math.cos(down * DEG) * far, at: V3 = [c[0] + Math.sin(a) * flat, c[1] + Math.sin(down * DEG) * far, c[2] + Math.cos(a) * flat], g = w.ground(at[0], at[2]);
      if (g !== null && at[1] < g + F.over) continue;
      // open sky over it, asked from above too: a roof's inside is not drawn
      if (w.solid([at[0], at[1] + F.cover, at[2]], DOWN, F.cover) !== null || w.solid(at, UP, F.cover) !== null) continue;
      if (ROUND.some((u) => w.solid(at, u, F.clear) !== null) || w.solid(at, DOWN, F.clear) !== null) continue;
      // the middle, near the top, and the two sides as seen from there (points of the box, however thin it lies)
      const x = 0.35 * size[0] * (Math.cos(a) < 0 ? -1 : 1), z = 0.35 * size[2] * (Math.sin(a) > 0 ? -1 : 1);
      const points: V3[] = [c, [c[0], c[1] + size[1] * 0.4, c[2]], [c[0] + x, c[1], c[2] + z], [c[0] - x, c[1], c[2] - z]];
      if (!points.every((p) => sees(w, box, at, p))) continue;
      // nothing near fills the picture beside the thing
      const yaw = Math.atan2(c[0] - at[0], at[2] - c[2]), pitch = Math.atan2(c[1] - at[1], flat);
      const filled = [-0.7, -0.4, 0.4, 0.7].filter((k) => { const y = yaw + Math.atan(k * half * aspect); return w.solid(at, [Math.sin(y) * Math.cos(pitch), Math.sin(pitch), -Math.cos(y) * Math.cos(pitch)], far * 0.5) !== null; }).length;
      if (filled > 1) continue;
      return { eye: at, yaw, pitch };
    }
  }
  return null;
}
