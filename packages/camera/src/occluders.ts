// A thing's oriented boxes as sight occluders (readability only, never camera collision).
import { type Vec3 } from '../../protocol/src/math.ts';

/** Oriented box: centre, unit axes, half extents along them, plus its world AABB for broadphase. */
export type OccBox = { c: Vec3; ax: [Vec3, Vec3, Vec3]; h: Vec3; min: Vec3; max: Vec3 };

/** Entry parameter of segment a→b into an oriented box (0 if a is inside), or null if it misses. */
export function segmentBox(a: Vec3, b: Vec3, q: OccBox): number | null {
  if (Math.max(a[0], b[0]) < q.min[0] || Math.min(a[0], b[0]) > q.max[0]) return null;
  if (Math.max(a[1], b[1]) < q.min[1] || Math.min(a[1], b[1]) > q.max[1]) return null;
  if (Math.max(a[2], b[2]) < q.min[2] || Math.min(a[2], b[2]) > q.max[2]) return null;
  const r: Vec3 = [a[0] - q.c[0], a[1] - q.c[1], a[2] - q.c[2]];
  const d: Vec3 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
  let t0 = 0, t1 = 1;
  for (let k = 0; k < 3; k++) {
    const u = q.ax[k];
    const p = r[0] * u[0] + r[1] * u[1] + r[2] * u[2];
    const v = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
    const h = q.h[k];
    if (Math.abs(v) < 1e-12) {
      if (p < -h || p > h) return null;
      continue;
    }
    let e = (-h - p) / v, f = (h - p) / v;
    if (e > f) { const w = e; e = f; f = w; }
    if (e > t0) t0 = e;
    if (f < t1) t1 = f;
    if (t0 > t1) return null;
  }
  return t0;
}
