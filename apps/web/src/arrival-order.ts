// #11376: what a phone's first picture needs. Its card waits for part of the world only (WorldEntityLayer: what stands within
// PHONE_NEAR_M of the arrival's eye or target). For a view from above that is the wrong part: the ground under the camera is
// below the picture, and a house near its middle brings its chairs along, which nobody sees from there. So for the world's
// overview the things come by how much of the screen they take, the largest first, and what is in or on them after all of those.
type Vec = readonly number[];
/** A thing's box, about its middle on the ground: half its width and depth, turned by `yaw`, from `y0` up to `y1`. */
export type Block = { x: number; z: number; a: number; b: number; yaw: number; y0: number; y1: number };

/** How much of the picture (0 to 1) a camera at `eye` looking at `target` sees of a thing's box, by the rectangle round it. */
export function screenShare(b: Block, eye: Vec, target: Vec, fovDeg: number, aspect: number): number {
  const fx = target[0] - eye[0], fy = target[1] - eye[1], fz = target[2] - eye[2], l = Math.hypot(fx, fy, fz) || 1, f = [fx / l, fy / l, fz / l], h = Math.hypot(f[0], f[2]) || 1e-6;
  const r = [-f[2] / h, f[0] / h], u = [-f[1] * f[0] / h, h, -f[1] * f[2] / h], tall = Math.tan(fovDeg * Math.PI / 360), wide = tall * aspect, c = Math.cos(b.yaw), s = Math.sin(b.yaw);
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (let k = 0; k < 8; k++) {
    const p = k & 1 ? b.a : -b.a, q = k & 2 ? b.b : -b.b, x = b.x + p * c + q * s - eye[0], z = b.z - p * s + q * c - eye[2], y = (k & 4 ? b.y1 : b.y0) - eye[1], d = x * f[0] + y * f[1] + z * f[2];
    if (d < 1) return 0; // (beside or behind the camera)
    const v = (x * r[0] + z * r[1]) / d / wide, w = (x * u[0] + y * u[1] + z * u[2]) / d / tall; x0 = Math.min(x0, v); x1 = Math.max(x1, v); y0 = Math.min(y0, w); y1 = Math.max(y1, w);
  }
  return Math.max(0, Math.min(1, x1) - Math.max(-1, x0)) * Math.max(0, Math.min(1, y1) - Math.max(-1, y0)) / 4;
}

/** The order a phone builds in when it opens on the world's overview: first the ground near the middle of the picture and the
 *  `most` things that are largest on the screen (`first` = how many), then the others in the picture, larger ones first
 *  (`inView` = up to there), then everything else in `list`'s order. `share`: null, this is ground or has no box; else its share of
 *  the picture. `alone`: it stands on the ground by itself, not in or on another thing. */
export function largestFirst<T>(list: readonly T[], near: (e: T) => boolean, alone: (e: T) => boolean, share: (e: T) => number | null, most: number): { list: T[]; first: number; inView: number } {
  const ground: T[] = [], seen: { e: T; v: number }[] = [], rest: T[] = [];
  for (const e of list) { const v = alone(e) ? share(e) : 0; if (v === null) (near(e) ? ground : rest).push(e); else if (v > 0) seen.push({ e, v }); else rest.push(e); }
  seen.sort((p, q) => q.v - p.v); // (stable: of equals the earlier stays)
  const things = seen.map(q => q.e), first = ground.length + Math.min(most, things.length);
  return { list: [...ground, ...things, ...rest], first, inView: ground.length + things.length };
}
