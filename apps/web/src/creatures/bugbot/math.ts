// Small vector, curve and distance helpers for creature shapes. Dependency-free.
/** A point or direction (x, y, z), or a 4x4 matrix read by column. */
export type V = number[];
export const add = (a: V, b: V) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a: V, b: V) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const mul = (a: V, k: number) => [a[0] * k, a[1] * k, a[2] * k];
export const mad = (a: V, b: V, k: number) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
export const dot = (a: V, b: V) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: V, b: V) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const len = (a: V) => Math.hypot(a[0], a[1], a[2]);
export const unit = (a: V): V => { const l = len(a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
export const mix3 = (a: V, b: V, t: number) => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
export const clamp = (x: number, a = 0, b = 1) => Math.min(b, Math.max(a, x));
export const smooth = (a: number, b: number, x: number) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); };
export const bell = (x: number, w: number) => Math.exp(-(x * x) / (w * w));
export const angleTo = (a: number, b: number) => { let d = (a - b) % (2 * Math.PI); if (d > Math.PI) d -= 2 * Math.PI; if (d < -Math.PI) d += 2 * Math.PI; return d; };
export const deg = Math.PI / 180;

/** A natural cubic through (x, y) knots: one smooth curve, its bend running on through every knot. */
export type Curve = (t: number) => number;
export function spline(knots: number[][]): Curve {
  const n = knots.length, x = knots.map((k) => k[0]), y = knots.map((k) => k[1]);
  const m = new Float64Array(n), c = new Float64Array(n), d = new Float64Array(n);
  for (let i = 1; i < n - 1; i++) {
    const h0 = x[i] - x[i - 1], h1 = x[i + 1] - x[i], p = 2 * (h0 + h1) - h0 * c[i - 1];
    c[i] = h1 / p; d[i] = (6 * ((y[i + 1] - y[i]) / h1 - (y[i] - y[i - 1]) / h0) - h0 * d[i - 1]) / p;
  }
  for (let i = n - 2; i > 0; i--) m[i] = d[i] - c[i] * m[i + 1];
  return (t: number) => {
    t = clamp(t, x[0], x[n - 1]);
    let i = 0; while (i < n - 2 && t > x[i + 1]) i++;
    const h = x[i + 1] - x[i], a = (x[i + 1] - t) / h, b = (t - x[i]) / h;
    return a * y[i] + b * y[i + 1] + ((a * a * a - a) * m[i] + (b * b * b - b) * m[i + 1]) * h * h / 6;
  };
}
export const spline3 = (ts: number[], pts: V[]) => { const f = [0, 1, 2].map((k) => spline(ts.map((t, i) => [t, pts[i][k]]))); return (t: number): V => [f[0](t), f[1](t), f[2](t)]; };

/** Distance fields for the blended forms (head, belly). */
export const ellipsoid = (p: V, c: V, r: V) => {
  const x = p[0] - c[0], y = p[1] - c[1], z = p[2] - c[2];
  const k0 = Math.hypot(x / r[0], y / r[1], z / r[2]), k1 = Math.hypot(x / (r[0] * r[0]), y / (r[1] * r[1]), z / (r[2] * r[2]));
  return k1 < 1e-9 ? -Math.min(...r) : k0 * (k0 - 1) / k1;
};
/** Smooth union: the two forms run into each other over about `k` metres. */
export const join = (a: number, b: number, k: number) => { const h = clamp(0.5 + 0.5 * (b - a) / k); return mix(b, a, h) - k * h * (1 - h); };

/** Column-major 4x4 matrices from an origin and three axes. */
export const frame = (o: V, x: V, y: V, z: V): V => [...x, 0, ...y, 0, ...z, 0, ...o, 1];
export const at = (m: V, p: V): V => [m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]];
export const turn = (m: V, p: V): V => [m[0] * p[0] + m[4] * p[1] + m[8] * p[2], m[1] * p[0] + m[5] * p[1] + m[9] * p[2], m[2] * p[0] + m[6] * p[1] + m[10] * p[2]];
export const times = (a: V, b: V): V => { const o: number[] = new Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3]; return o; };
/** The inverse of a frame without scale. */
export const undo = (m: V): V => { const x = [m[0], m[1], m[2]], y = [m[4], m[5], m[6]], z = [m[8], m[9], m[10]], o = [m[12], m[13], m[14]]; return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, o), -dot(y, o), -dot(z, o), 1]; };
export const quat = (m: V): V => {
  const t = m[0] + m[5] + m[10];
  let q: V;
  if (t > 0) { const s = Math.sqrt(t + 1) * 2; q = [(m[6] - m[9]) / s, (m[8] - m[2]) / s, (m[1] - m[4]) / s, s / 4]; }
  else if (m[0] > m[5] && m[0] > m[10]) { const s = Math.sqrt(1 + m[0] - m[5] - m[10]) * 2; q = [s / 4, (m[1] + m[4]) / s, (m[8] + m[2]) / s, (m[6] - m[9]) / s]; }
  else if (m[5] > m[10]) { const s = Math.sqrt(1 + m[5] - m[0] - m[10]) * 2; q = [(m[1] + m[4]) / s, s / 4, (m[6] + m[9]) / s, (m[8] - m[2]) / s]; }
  else { const s = Math.sqrt(1 + m[10] - m[0] - m[5]) * 2; q = [(m[8] + m[2]) / s, (m[6] + m[9]) / s, s / 4, (m[1] - m[4]) / s]; }
  const l = Math.hypot(...q); return q.map((v) => v / l);
};
/** Rotation (no origin) by yaw about y, then pitch about x, then roll about z. */
export const euler = (yaw: number, pitch: number, roll: number): V => {
  const [cy, sy, cp, sp, cr, sr] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch), Math.cos(roll), Math.sin(roll)];
  const Y = [cy, 0, -sy, 0, 0, 1, 0, 0, sy, 0, cy, 0, 0, 0, 0, 1], X = [1, 0, 0, 0, 0, cp, sp, 0, 0, -sp, cp, 0, 0, 0, 0, 1], Z = [cr, sr, 0, 0, -sr, cr, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  return times(Y, times(X, Z));
};
