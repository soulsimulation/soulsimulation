// #10938: a place from which a face that shows something (a hall's screen) can be read: square before it or a little to a side, at one lens, the
// face filling most of the picture. Plain geometry; the caller says what is clear in the drawn scene.
type Vec3 = [number, number, number];
export type SignFace = { at: readonly number[]; out: readonly number[]; w: number; h: number };
export type SignPose = { eye: Vec3; look: Vec3; fov: number };
/** `fill`: the face's share of the picture, across and up; `sides`: degrees from square on; `lenses`: degrees up and down, the calm middle one first;
 *  `tall`, `wide`: how much of the view a drawn body takes (m). */
export const SIGN = { fill: [.74, .8], sides: [0, 15, -15, 30, -30], lenses: [32, 24, 42], tall: 1.85, wide: .32 } as const;

const across = (f: SignFace): Vec3 => { const l = Math.hypot(f.out[0]!, f.out[2]!) || 1; return [f.out[2]! / l, 0, -f.out[0]! / l]; };
/** Its middle and its four corners, a little inside and a hand before it. */
export function signPoints(f: SignFace): Vec3[] {
  const x = across(f), up = [f.out[1]! * -x[2], Math.hypot(f.out[0]!, f.out[2]!), f.out[1]! * x[0]], off = .1;
  return [[0, 0], [-.42, -.42], [.42, -.42], [-.42, .42], [.42, .42]].map(([a, b]) => [0, 1, 2].map((i) => f.at[i]! + f.out[i]! * off + x[i]! * f.w * a! + up[i]! * f.h * b!) as Vec3);
}
export function signPlaces(f: SignFace, aspect: number): SignPose[] {
  const out: SignPose[] = [], base = Math.atan2(f.out[0]!, f.out[2]!);
  for (const fov of SIGN.lenses) for (const side of SIGN.sides) {
    const t = Math.tan(fov * Math.PI / 360), a = side * Math.PI / 180, d = Math.max(f.w * Math.cos(a) / SIGN.fill[0] / (2 * t * aspect), f.h / SIGN.fill[1] / (2 * t)) + Math.abs(Math.sin(a)) * f.w / 2;
    out.push({ eye: [f.at[0]! + Math.sin(base + a) * d, f.at[1]!, f.at[2]! + Math.cos(base + a) * d], look: [f.at[0]!, f.at[1]!, f.at[2]!], fov });
  }
  return out;
}
/** How many of `points` a drawn body (its feet) stands before, seen from `eye`. */
export function bodiesBefore(eye: readonly number[], points: readonly Vec3[], feet: readonly (readonly number[])[]): number {
  return points.filter((q) => feet.some((p) => {
    const dx = q[0] - eye[0]!, dz = q[2] - eye[2]!, l = dx * dx + dz * dz; if (l < 1e-6) return false;
    const k = ((p[0]! - eye[0]!) * dx + (p[2]! - eye[2]!) * dz) / l; if (k <= 0 || k >= 1) return false;
    const y = eye[1]! + (q[1] - eye[1]!) * k;
    return Math.hypot(eye[0]! + dx * k - p[0]!, eye[2]! + dz * k - p[2]!) < SIGN.wide && y > p[1]! && y < p[1]! + SIGN.tall;
  })).length;
}
/** The first place `s` can be read from: no body before it, room for the lens, and nothing of the drawn scene between (`reach`: how far a line from `eye` towards a point goes, m). */
export function signPose(s: SignFace, aspect: number, feet: readonly (readonly number[])[], clear: (eye: Vec3, as: SignPose) => boolean, reach: (eye: Vec3, to: Vec3) => number): SignPose | null {
  const points = signPoints(s);
  return signPlaces(s, aspect).find((q) => !bodiesBefore(q.eye, points, feet) && clear(q.eye, q) && points.every((p) => reach(q.eye, p) >= Math.hypot(p[0] - q.eye[0], p[1] - q.eye[1], p[2] - q.eye[2]) - .05)) ?? null;
}
