// The bugbot's shape: every part its own smooth form, drawn from a few curves (no scan, no generated mesh, no noise).
// A part is a surface P(p, q). `disc` parts are read over a round disc (p, q in -1..1), `tube` parts along and around
// (q along, p around, 0..1). All levels of detail read the same surfaces and share one picture, `region` being the
// part's place on it (in 1/1024 of its side).
import { type Curve, type V, add, angleTo, at, bell, clamp, cross, deg, dot, ellipsoid, frame, join, len, mad, mix, mix3, mul, smooth, spline, spline3, sub, unit } from './math.ts';
import { ANTENNA_BONES, bones, FEMUR, HEAD, LEGS, TARSUS, TIBIA } from './rig.ts';

const PI = Math.PI;
type Surface = (p: number, q: number) => V;
type Skin = (p: number, q: number) => number[][];
export type Part = 'femur' | 'tibia' | 'tarsus';
/** One part: its surface in its own space, where that space stands, which bones hold it and its place on the picture. */
export type Form = {
  name: string; kind: 'disc' | 'tube'; region: number[]; f: Surface; to: V; skin: Skin; grid: string;
  rows?: (k: number, n: number) => number; wrap?: 'long'; leg?: number; part?: Part; from?: number; sign?: number;
};
type Read = { local: V; l: V; p: V; n: V };

// ---------------------------------------------------------------------------------------------------- shell
export const SHELL = { o: [0, 0.204, -0.050], tilt: 13 * deg, wide: 0.114, long: 0.130, high: 0.124, roll: 0.0032 };
const F = [0, Math.sin(SHELL.tilt), Math.cos(SHELL.tilt)], U = [0, Math.cos(SHELL.tilt), -Math.sin(SHELL.tilt)], X = [1, 0, 0];
/** The rim: how far it leaves the flat ellipse, by angle round the shell (0 front, 90 the body's left, 180 back). */
const rimOff = (a: number) => {
  const back = angleTo(a, PI + 0.02), front = angleTo(a, 0.015), l = angleTo(a, PI / 2), r = angleTo(a, -PI / 2);
  let v = mul(F, -0.017 * bell(back, 0.42)); v = mad(v, U, -0.004 * bell(back, 0.5));       // the point at the back
  v = mad(v, U, 0.058 * bell(front, 0.74)); v = mad(v, F, -0.018 * bell(front, 0.8));       // a collar over the neck
  v = mad(v, X, 0.0035 * bell(l, 0.5)); v = mad(v, U, -0.003 * bell(l, 0.6) - 0.0015 * bell(r, 0.55));
  return v;
};
const rimFlat = (a: number) => add(mul(X, SHELL.wide * Math.sin(a)), mul(F, SHELL.long * Math.cos(a)));
const swell = (a: number) => 1 + 0.05 * bell(angleTo(a, PI), 1.1);
/** The shell's outer skin at `t` (0 crown, 1 rim) and angle `a`. */
function skin(t: number, a: number) {
  const th = t * PI / 2, s = Math.sin(th), c = Math.cos(th);
  const full = Math.pow(s, 0.94), w = s * s * s * s * s;                                     // a full, not a thin, dome
  let p = add(SHELL.o, add(mul(U, SHELL.high * c), mul(rimFlat(a), full * mix(1, swell(a), s * (1 - s) * 2))));
  p = mad(p, rimOff(a), w);
  const out = unit(rimFlat(a));
  return mad(p, out, 0.0055 * Math.pow(smooth(0.78, 1, t), 2));                              // the last turn outward at the rim
}
const OUTER = 0.86, ROLL = 0.93, LINED = 0.985;
function shellAt(p: number, q: number): V {
  const s = Math.min(1, Math.hypot(p, q)), a = Math.atan2(p, q);
  if (s <= OUTER) return skin(s / OUTER, a);
  const e = 0.004, R = skin(1, a), t = unit(sub(skin(1, a + e), skin(1, a - e))), d = unit(sub(R, skin(0.985, a)));
  let o = unit(cross(t, d)); if (dot(o, rimFlat(a)) < 0) o = mul(o, -1);
  const r = SHELL.roll * (1 + 0.18 * Math.sin(2 * a + 0.7) + 0.35 * bell(angleTo(a, PI), 0.3));
  const c = mad(R, o, -r);
  if (s <= ROLL) { const k = (s - OUTER) / (ROLL - OUTER) * PI; return add(c, add(mul(o, r * Math.cos(k)), mul(d, r * Math.sin(k) * 1.15))); }
  const k = Math.min(1, (s - ROLL) / (LINED - ROLL)), up = 0.030 * k, inward = 0.004 * k + 0.050 * k * k;
  const lining = add(mad(c, o, -r - inward), mul(d, -up)); if (s <= LINED) return lining;
  return mix3(lining, mad(SHELL.o, U, SHELL.high * 0.72), (s - LINED) / (1 - LINED));       // closed, or one would look through it
}

// ---------------------------------------------------------------------------------------------------- head
// In the head's own space: +z the way it looks. A broad mask: round skull, wide soft jaw, a swell under each eye.
type Eye = { side: number; axis: V; c: V; size: number };
export const EYES: Eye[] = [1, -1].map((side) => {
  const axis = unit([side * Math.sin(33 * deg), 0.07, Math.cos(33 * deg)]);
  return { side, axis, c: [side * 0.0475, side > 0 ? 0.0075 : 0.0068, 0.0215], size: side > 0 ? 1.0 : 0.985 };
});
const cutBy = (a: number, b: number, k: number) => -join(-a, -b, k); // what lies in both, the edge between them rounded over `k`
function headField(p: V) {
  let d = ellipsoid(p, [0, 0.003, -0.005], [0.063, 0.034, 0.041]);                           // wide and low
  d = join(d, ellipsoid(p, [0.0008, -0.028, 0.012], [0.055, 0.0300, 0.040]), 0.026);         // cheeks and a broad chin
  d = cutBy(d, len(sub(p, [0, 0.004, -0.098])) - 0.1360, 0.016);                             // flat between the eyes
  for (const e of EYES) d = join(d, len(sub(p, mad(e.c, e.axis, -0.021))) - 0.0338, 0.010);   // the swell each eye sits on
  for (const s of [1, -1]) d = join(d, ellipsoid(p, [s * 0.0205, 0.040, 0.000], [0.0100, 0.0125, 0.0100]), 0.012); // feeler roots
  const under = dot(sub(p, [0, -0.0520 + 5.0 * p[0] * p[0], 0.030]), UNDER);
  return cutBy(d, under, 0.0045);                                                            // the mask's lower edge, curving up at the sides
}
export const UNDER = unit([0, -1, -0.50]);
function cast(field: (p: V) => number, o: V, dir: V, far: number): V {
  let lo = 0, hi = far;
  for (let i = 0; i < 22; i++) { const m = (lo + hi) / 2; if (field(mad(o, dir, m)) < 0) lo = m; else hi = m; }
  // two secant steps sharpen the last bit
  let a = lo - 1e-5, fa = field(mad(o, dir, a)), b = hi + 1e-5, fb = field(mad(o, dir, b));
  const m = a - fa * (b - a) / (fb - fa || 1e-9);
  return mad(o, dir, Number.isFinite(m) ? clamp(m, lo - 1e-4, hi + 1e-4) : lo);
}
const HEAD_FROM = [0, -0.002, 0.000], HEAD_POLE = unit([0, 0.05, 1]);
const pole = (p: number, q: number, z: V, widest: number) => { // a direction from disc coordinates round the axis z
  const s = Math.min(1, Math.hypot(p, q)), th = s * widest, a = Math.atan2(p, q);
  const x = unit(cross([0, 1, 0], z)), xx = len(cross([0, 1, 0], z)) < 1e-6 ? [1, 0, 0] : x, y = cross(z, xx);
  return add(mul(z, Math.cos(th)), mul(add(mul(xx, Math.sin(a)), mul(y, Math.cos(a))), Math.sin(th)));
};
const headAt = (p: number, q: number) => cast(headField, HEAD_FROM, pole(p, q, HEAD_POLE, 174 * deg), 0.12);

const eyeFrame = (e: Eye) => { const z = e.axis, x = unit(cross([0, 1, 0], z)), y = cross(z, x); return { x, y, z }; };
// the raised ring: from inside the socket, over the crest, down until it lies in the cheek
const RING_R = spline([[0, 0.0234], [0.16, 0.0236], [0.38, 0.0252], [0.60, 0.0286], [0.82, 0.0316], [1, 0.0322]]);
const RING_H = spline([[0, -0.0040], [0.16, 0.0022], [0.38, 0.0058], [0.60, 0.0040], [0.82, -0.0030], [1, -0.0165]]);
const ringAt = (e: Eye): Surface => (p, q) => {
  const a = p * 2 * PI, f = eyeFrame(e), low = 0.5 - 0.5 * Math.cos(a), k = smooth(0.25, 0.8, q);
  const r = (RING_R(q) + 0.0016 * low * k + 0.0007 * k * Math.sin(2 * a + e.side)) * e.size, h = RING_H(q) + 0.0010 * low * (1 - Math.abs(q - 0.45) * 1.8);
  return add(e.c, add(mul(f.z, h), mul(add(mul(f.x, Math.sin(a) * e.side), mul(f.y, Math.cos(a))), r)));
};
const ballAt = (e: Eye): Surface => (p, q) => {
  const f = eyeFrame(e), s = Math.min(1, Math.hypot(p, q)), a = Math.atan2(p, q), th = s * 84 * deg, R = 0.0262 * e.size;
  return add(mad(e.c, f.z, -0.0088), add(mul(f.z, R * Math.cos(th)), mul(add(mul(f.x, Math.sin(a)), mul(f.y, Math.cos(a))), R * Math.sin(th))));
};

// ---------------------------------------------------------------------------------------------------- feelers
const FEELER: Record<number, (t: number) => V> = {
  1: spline3([0, 0.3, 0.65, 1], [[0.0208, 0.300, 0.116], [0.0330, 0.343, 0.123], [0.0610, 0.385, 0.123], [0.0980, 0.420, 0.114]]),
  '-1': spline3([0, 0.3, 0.65, 1], [[-0.0200, 0.300, 0.116], [-0.0320, 0.337, 0.125], [-0.0650, 0.373, 0.128], [-0.1090, 0.396, 0.122]]),
};
export const antenna = (side: number, t: number) => FEELER[side](t);
/** Where the beads are pinched, along the feeler: uneven, shorter towards the tip; the last form is the rounded end. */
export const PINCH: Record<number, number[]> = { 1: [0.035, 0.125, 0.205, 0.300, 0.385, 0.475, 0.560, 0.640, 0.715, 0.785], '-1': [0.040, 0.135, 0.225, 0.310, 0.405, 0.485, 0.575, 0.650, 0.730, 0.795] };
const feelerR = (side: number) => {
  const base = spline([[0, 0.0088], [0.12, 0.0079], [0.5, 0.0066], [0.78, 0.0062], [0.90, 0.0086], [1, 0.0080]]);
  return (t: number) => {
    const g = PINCH[side]; let bead = 1;
    if (t < g[g.length - 1]) {
      let i = 0; while (i < g.length && t > g[i]) i++;
      const a = i ? g[i - 1] : -0.05, b = g[i], u = clamp((t - a) / (b - a)), full = 0.17 + 0.05 * Math.sin(i * 2.4 + side);
      bead = 0.90 + full * Math.pow(Math.sin(PI * Math.pow(u, 0.9 + 0.2 * ((i * 7) % 3) / 2)), 0.75);
    } else bead = mix(0.90, 1, smooth(g[g.length - 1], g[g.length - 1] + 0.05, t));
    return base(t) * bead;
  };
};
const cap = (t: number, e: number) => (t < e ? Math.sqrt(Math.max(0, 1 - (1 - t / e) ** 2)) : 1);
const swept = (curve: (t: number) => V, radius: (t: number, a: number) => number, wide = 1, first = 0.02, last = 0.03): Surface => (p, q) => {
  const t = clamp((1 - Math.cos(PI * clamp(q, 0.004, 0.996))) / 2 * 0.55 + q * 0.45 + 0), tt = clamp(q < 0.004 ? 0 : t);
  const e = 1e-3, T = unit(sub(curve(clamp(tt + e)), curve(clamp(tt - e))));
  const ref = Math.abs(T[2]) > 0.9 ? [1, 0, 0] : [0, 0, 1], x = unit(cross(ref, T)), y = cross(T, x);
  const a = p * 2 * PI, r = radius(tt, a) * cap(tt, first) * cap(1 - tt, last);
  return add(curve(tt), add(mul(x, Math.cos(a) * r), mul(y, Math.sin(a) * r * wide)));
};
/** Where along the tube row `q` lies (the painter needs it). */
export const along = (q: number) => clamp((1 - Math.cos(PI * q)) / 2 * 0.55 + q * 0.45);

// ---------------------------------------------------------------------------------------------------- legs
// Each segment in its bone's space: x to the next joint, y the outer side. Ends are balls that sit in one another, so a
// joint can bend and stays closed.
const thick: Record<Part, Curve> = {
  femur: spline([[0, 0.0168], [0.10, 0.0158], [0.24, 0.0114], [0.48, 0.0140], [0.72, 0.0118], [0.90, 0.0128], [1, 0.0120]]),
  tibia: spline([[0, 0.0152], [0.075, 0.0146], [0.16, 0.0110], [0.27, 0.0134], [0.40, 0.0154], [0.56, 0.0130], [0.76, 0.0080], [0.90, 0.0072], [1, 0.0070]]),
  tarsus: spline([[0, 0.0092], [0.12, 0.0084], [0.30, 0.0064], [0.46, 0.0069], [0.62, 0.0052], [0.80, 0.0050], [0.93, 0.0040], [1, 0.0030]]),
};
/** Rings the glaze pools in and the clay swells between, along each segment; every leg has its own. */
export const RINGS: Record<Part, number[]> = { femur: [0.26, 0.74], tibia: [0.150, 0.47, 0.80], tarsus: [0.16, 0.58] };
export const ringsOf = (leg: number, part: Part) => RINGS[part].map((t, i) => t + 0.022 * Math.sin(leg * 2.1 + i * 1.7 + part.length));
const LENGTH: Record<Part, number> = { femur: FEMUR, tibia: TIBIA, tarsus: TARSUS };
/** Where the second toe of a foreleg leaves the first, along the foot. */
export const FORK = 0.36;
export function segment(leg: number, part: Part, toes = 0) {
  const L = LENGTH[part] * LEGS[leg].long, R = thick[part], rings = ringsOf(leg, part), k = LEGS[leg].side;
  const bend = { femur: 0.0050, tibia: 0.0055, tarsus: -0.0050 }[part], over = { femur: 0.010, tibia: 0.0128, tarsus: 0.0082 }[part];
  const ends = part === 'tarsus' ? [-over, L - 0.0012] : [part === 'femur' ? -0.0165 : -over, L + 0.0085];
  if (toes) ends[0] = FORK * L;
  const curve = (t: number) => {
    const u = clamp(t, 0, 1), x = mix(ends[0], ends[1], u), s = clamp(x / L);
    const toe = part === 'tarsus' ? (0.0105 + 0.0018 * Math.sin(leg * 2.3)) * smooth(0.42, 1, s) * s : 0;
    const apart = part === 'tarsus' && leg % 3 === 0 ? (toes ? 0.0150 : -0.0065) * k * smooth(FORK - 0.06, 1, s) : 0;
    return [x, bend * Math.sin(PI * s) + toe, 0.0014 * k * Math.sin(2 * PI * s + leg) + apart];
  };
  const radius = (t: number, a: number) => {
    const s = clamp(mix(ends[0], ends[1], t) / L);
    let r = R(s) * (1 + 0.05 * Math.sin(leg * 1.7 + 3.1 * s + part.length));
    for (let i = 0; i < rings.length; i++) r *= 1 - 0.075 * bell(s - rings[i], 0.030);         // the clay is waisted at each ring
    return r * (1 + 0.045 * Math.cos(a - 0.6 * leg) + 0.030 * Math.cos(2 * a + 5 * s + leg));   // pressed by hand, not turned
  };
  return swept(curve, radius, 0.94, toes ? 0.02 : 0.115, part === 'tarsus' ? 0.10 : 0.105);
}

// ---------------------------------------------------------------------------------------------------- underside
// A dark core, and on it a few thick streams of poured glass that run from the neck down and back, each a form of its
// own lying against the next. They part round one spiral eye on either side.
const CORE = { c: [0, 0.188, -0.014], r: [0.055, 0.046, 0.088] };
function coreField(p: V) {
  let d = ellipsoid(p, CORE.c, CORE.r);
  d = join(d, ellipsoid(p, [0, 0.230, -0.036], [0.082, 0.050, 0.096]), 0.026);                // the back, up under the shell
  d = join(d, ellipsoid(p, [0, 0.238, 0.058], [0.041, 0.040, 0.050]), 0.024);                 // the neck
  return d;
}
const towards = (th: number, a: number) => [Math.sin(th) * Math.sin(a), -Math.cos(th), Math.sin(th) * Math.cos(a)];
/** Rounded coils, two on each side: where, how wide, how many turns, how thick. */
const SPIRALS = [
  { a: 50, th: 88, r: 0.0190, turns: 1.22, tube: 0.0080, spin: 1 }, { a: 92, th: 80, r: 0.0145, turns: 1.18, tube: 0.0066, spin: -1 },
  { a: -54, th: 85, r: 0.0175, turns: 1.20, tube: 0.0075, spin: -1 }, { a: -97, th: 83, r: 0.0155, turns: 1.22, tube: 0.0069, spin: 1 },
];
/** The streams of glass, bottom to top: their share of the width, and how much each waves. Uneven, as poured. */
const STREAMS: Record<number, number[]> = { 1: [1.35, 0.80, 1.15, 0.70, 1.25, 0.90], '-1': [1.10, 1.00, 0.75, 1.30, 0.80, 1.10] };
type Line = number[][];
let beads: Line[] | undefined;
function flows(): Line[] {
  if (beads) return beads;
  const made: Line[] = []; beads = made;
  const skinAt = (a: number, th: number) => { const d = towards(th * deg, a * deg); return [cast(coreField, BELLY_FROM, d, 0.16), d]; };
  const eyes = SPIRALS.map((s) => skinAt(s.a, s.th));
  // Each stream starts under the chin, runs down the chest, turns back along the side and rises a little to the tail.
  // `u` tells the streams apart: 0 the lowest, next to the middle line, 1 the highest, under the shell.
  const ts = [0, 0.20, 0.42, 0.74, 1], round = (u: number) => spline([5 + 62 * u, 9 + 58 * u, 44 + 44 * u, 128 + 10 * u, 177].map((a, i) => [ts[i], a]));
  const rise = (u: number) => spline([134 - 6 * u, mix(82, 126, u), mix(26, 120, u), mix(14, 113, u), mix(30, 116, u)].map((a, i) => [ts[i], a]));
  for (const side of [1, -1]) {
    const w = STREAMS[side], share = (t: number) => { // as one swells its neighbours thin out
      const k = w.map((v, j) => v * (1 + 0.55 * Math.sin(2 * PI * (t * 1.15 + j * 0.41 + (side > 0 ? 0 : 0.27))))), all = k.reduce((a, b) => a + b, 0); let sum = 0;
      return k.map((v) => { const mid = (sum + v / 2) / all; sum += v; return [mid, v / 2 / all]; });
    };
    w.forEach((_, j) => {
      const line: Line = [];
      for (let i = 0; i <= 26; i++) {
        const t = i / 26, [mid, half] = share(t)[j], spot = (u: number) => skinAt(side * round(u)(t), rise(u)(t));
        let [P, d] = spot(mid); const [Q] = spot(mid + half), [O] = spot(mid - half);
        let r = clamp(len(sub(Q, O)) * 0.56, 0.0032, 0.0175) * (0.82 + 0.16 * Math.sin(PI * t));
        SPIRALS.forEach((S, n) => {
          if (S.a * side < 0) return; const e = eyes[n][0], v = sub(P, e), q = len(v), R = S.r + S.tube * 0.45; if (q >= R * 2.2) return;
           const to = Math.sqrt(q * q + R * R * (1 - (q / (R * 2.2)) ** 2)); d = unit(sub(add(e, mul(v, to / q)), BELLY_FROM)); P = cast(coreField, BELLY_FROM, d, 0.16); r *= mix(0.72, 1, q / (R * 2.2));
        });
        line.push([...mad(P, d, -0.22 * r), r, ...d]);
      }
      made.push(line);
    });
  }
  SPIRALS.forEach((s, i) => {
    const [P, d] = eyes[i], x = unit(cross([0, 1, 0], d)), y = cross(d, x), line: Line = [];
    for (let k = 0; k <= 34; k++) { const t = k / 34, w = s.spin * t * s.turns * 2 * PI + 0.8, q = s.r * (1 - 0.62 * smooth(0.35, 1, t)); line.push([...add(mad(P, d, -0.0012 - 0.0015 * smooth(0.4, 1, t)), add(mul(x, q * Math.cos(w)), mul(y, q * 0.84 * Math.sin(w)))), s.tube * (1 - 0.38 * smooth(0.45, 1, t)), ...d]); }
    made.push(line);
  });
  return made;
}
/** A stream or a spiral as a surface; `p` runs round it from its outer side, a little wider than high. */
const poured = (line: Line): Surface => {
  const ts = line.map((_, i) => i / (line.length - 1)), at3 = spline3(ts, line.map((l) => l.slice(0, 3))), out = spline3(ts, line.map((l) => l.slice(4, 7))), size = spline(line.map((l, i) => [ts[i], l[3]]));
  return (p, q) => {
    const t = clamp(q), e = 2e-3, T = unit(sub(at3(clamp(t + e)), at3(clamp(t - e)))), o = out(t), n = unit(mad(o, T, -dot(o, T))), b = cross(T, n), a = p * 2 * PI;
    const r = size(t) * (0.12 + 0.88 * Math.pow(cap(t, 0.07) * cap(1 - t, 0.07), 1));
    return add(at3(t), add(mul(n, Math.cos(a) * r), mul(b, Math.sin(a) * r * 1.12)));
  };
};
const BELLY_FROM = [0, 0.186, -0.004];
function bellyAt(p: number, q: number) {
  const s = Math.min(1, Math.hypot(p, q)), dir = towards(s * 162 * deg, Math.atan2(p, q));
  return cast(coreField, BELLY_FROM, dir, 0.16);
}

// ---------------------------------------------------------------------------------------------------- the list
const WHOLE = frame([0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]);
export const RIG = bones(antenna);
const boneAt = new Map(RIG.map((b, i) => [b.name, i]));
const only = (name: string): Skin => { const b = [[boneAt.get(name)!, 1]]; return () => b; };
const feelerSkin = (side: number): Skin => (p, q) => {
  const t = along(q) * ANTENNA_BONES, name = side > 0 ? 'left' : 'right', i = clamp(Math.floor(t), 0, ANTENNA_BONES - 1), u = t - i;
  const id = (k: number) => boneAt.get(k < 0 ? 'head' : `antenna-${name}-${Math.min(ANTENNA_BONES - 1, k) + 1}`)!;
  const w = 0.5 * smooth(0.32, 0, u); // near a joint the bone before still holds on
  const v = i < ANTENNA_BONES - 1 ? 0.5 * smooth(0.68, 1, u) : 0;
  return [[id(i), 1 - w - v], [id(i - 1), w], [id(i + 1), v]].filter((e) => e[1] > 1e-4);
};
/** Grid of each part, by level: [rings, around]. For a disc, rings are counted out from its middle. */
export type Level = 'near' | 'middle' | 'far';
const GRID: Record<Level, Record<string, number | number[]>> = {
  near: { shell: 33, head: 24, ball: 7, ring: [11, 44], belly: 24, stream: [26, 8], coil: [36, 8], feeler: [66, 14], femur: [17, 18], tibia: [26, 18], tarsus: [17, 14], toe: [11, 12] },
  middle: { shell: 16, head: 12, ball: 4, ring: [6, 20], belly: 10, stream: [10, 5], coil: [16, 5], feeler: [30, 7], femur: [8, 9], tibia: [12, 9], tarsus: [8, 7], toe: [5, 6] },
  far: { shell: 7, head: 5, ball: 2, ring: [3, 10], belly: 4, stream: [3, 3], coil: [5, 3], feeler: [9, 4], femur: [3, 5], tibia: [5, 5], tarsus: [3, 4], toe: [2, 3] },
};
export function parts(): Form[] {
  const headAt0 = frame(HEAD, [1, 0, 0], [0, 1, 0], [0, 0, 1]), out: Form[] = [];
  out.push({ name: 'shell', kind: 'disc', region: [0, 0, 600, 600], f: shellAt, to: WHOLE, skin: only('body'), grid: 'shell',
    rows: (k: number, n: number) => { const r = Math.max(1, Math.round(n * 0.11)), m = Math.min(Math.round(n * 0.82), n - 2 - r); return k <= m ? OUTER * k / m : k <= m + r ? mix(OUTER, ROLL, (k - m) / r) : k === n ? 1 : mix(ROLL, LINED, (k - m - r) / Math.max(1, n - m - r - 1)); } });
  out.push({ name: 'head', kind: 'disc', region: [604, 0, 340, 340], f: headAt, to: headAt0, skin: only('head'), grid: 'head' });
  out.push({ name: 'belly', kind: 'disc', region: [604, 344, 126, 126], f: bellyAt, to: WHOLE, skin: only('body'), grid: 'belly' });
  flows().forEach((line, i) => {
    const coil = i >= 12, y = coil ? 344 + 31 * (i - 12) : 474 + 10.5 * i;
    out.push({ name: coil ? `coil-${i - 12}` : `stream-${i}`, kind: 'tube', region: [coil ? 734 : 604, y + 1, coil ? 128 : 260, coil ? 27 : 8.5], f: poured(line), to: WHOLE, skin: only('body'), grid: coil ? 'coil' : 'stream' });
  });
  EYES.forEach((e, i) => {
    const n = e.side > 0 ? 'left' : 'right';
    out.push({ name: `ring-${n}`, kind: 'tube', region: [4 + 512 * i, 866, 504, 42], f: ringAt(e), wrap: 'long', to: headAt0, skin: only('head'), grid: 'ring' });
    out.push({ name: `ball-${n}`, kind: 'disc', region: [868, 344 + 84 * i, 80, 80], f: ballAt(e), to: headAt0, skin: only('head'), grid: 'ball' });
    out.push({ name: `feeler-${n}`, kind: 'tube', region: [4 + 512 * i, 914, 504, 56], f: swept(FEELER[e.side], feelerR(e.side), 1, 0.004, 0.060), to: WHOLE, skin: feelerSkin(e.side), grid: 'feeler' });
  });
  LEGS.forEach((l, i) => {
    const x = 4 + 512 * (i % 2), y = 608 + 86 * Math.floor(i / 2), row: [Part, number][] = [['femur', 150], ['tibia', 228], ['tarsus', 118]];
    let u = x;
    for (const [part, w] of row) { out.push({ name: `${l.id}-${part}`, kind: 'tube', region: [u, y, w, 80], f: segment(i, part), to: RIG[boneAt.get(`${l.id}-${part}`)!].bind, skin: only(`${l.id}-${part}`), grid: part, leg: i, part }); u += w + 4; }
    if (i % 3 === 0) out.push({ name: `${l.id}-toe`, kind: 'tube', region: [956, 344 + 36 * i, 62, 100], f: segment(i, 'tarsus', 1), to: RIG[boneAt.get(`${l.id}-tarsus`)!].bind, skin: only(`${l.id}-tarsus`), grid: 'toe', leg: i, part: 'tarsus', from: FORK });
  });
  return out;
}

/** The place on the picture (0..1) of a point on a part. */
export function place(part: Form, p: number, q: number) {
  const [x, y, w, h] = part.region;
  if (part.kind === 'disc') return [(x + w * (0.5 + 0.496 * p)) / 1024, (y + h * (0.5 + 0.496 * q)) / 1024];
  return part.wrap === 'long' ? [(x + w * p) / 1024, (y + h * q) / 1024] : [(x + w * q) / 1024, (y + h * p) / 1024];
}
/** A point and its normal in the standing pose, both from the surface itself (never from triangles). */
export function read(part: Form, p: number, q: number): Read {
  const e = 2e-3, disc = part.kind === 'disc';
  let u = p, v = q;
  if (disc) { const s = Math.hypot(p, q); if (s > 1 - 1.5 * e) { const k = (1 - 1.5 * e) / s; u = p * k; v = q * k; } } else v = clamp(q, 0.008, 0.992);
  const P = part.f(p, q), a = sub(part.f(u + e, v), part.f(u - e, v)), b = sub(part.f(u, v + e), part.f(u, v - e));
  let n = unit(cross(a, b));
  if (part.sign === undefined) { // which way is out, asked once in the middle of the part
    part.sign = 1; const m: [number, number] = disc ? [0.02, 0.03] : [0.25, 0.45], c = read(part, ...m), out = part.name.startsWith('ring') || part.name.startsWith('ball') ? EYES[part.name.endsWith('left') ? 0 : 1].axis : null;
    if (out) part.sign = dot(c.local, out) < 0 ? -1 : 1;
    else { const mid = part.name === 'shell' ? SHELL.o : part.name === 'head' ? HEAD_FROM : part.name === 'belly' ? BELLY_FROM : mul(add(part.f(0, m[1]), part.f(0.5, m[1])), 0.5); part.sign = dot(c.local, sub(part.f(...m), mid)) < 0 ? -1 : 1; }
  }
  n = mul(n, part.sign!);
  return { local: n, l: P, p: at(part.to, P), n: unit([part.to[0] * n[0] + part.to[4] * n[1] + part.to[8] * n[2], part.to[1] * n[0] + part.to[5] * n[1] + part.to[9] * n[2], part.to[2] * n[0] + part.to[6] * n[1] + part.to[10] * n[2]]) };
}

/** One level as a mesh in the standing pose. */
export type Mesh = { position: number[]; normal: number[]; uv: number[]; joint: number[]; weight: number[]; index: number[]; of: string[] };
export function level(which: Level): Mesh {
  const m: Mesh = { position: [], normal: [], uv: [], joint: [], weight: [], index: [], of: [] }, { position, normal, uv, joint, weight, index, of } = m;
  for (const part of parts()) {
    const first = position.length / 3, g = GRID[which][part.grid];
    const put = (p: number, q: number) => {
      const r = read(part, p, q), w = [...part.skin(p, q)]; while (w.length < 4) w.push([0, 0]);
      position.push(...r.p); normal.push(...r.n); uv.push(...place(part, p, q)); joint.push(...w.map((x) => x[0])); weight.push(...w.map((x) => x[1]));
    };
    let W: number, H: number;
    if (part.kind === 'disc') {
      const n = g as number; W = H = 2 * n;
      for (let j = -n; j <= n; j++) for (let i = -n; i <= n; i++) { // squares bent round, so that no fan of slivers meets in the middle
        const k = Math.max(Math.abs(i), Math.abs(j)); if (!k) { put(0, 0); continue; }
        const a = Math.abs(i) > Math.abs(j) ? (i > 0 ? PI / 4 * j / i : PI + PI / 4 * j / i) : (j > 0 ? PI / 2 - PI / 4 * i / j : -PI / 2 - PI / 4 * i / j);
        const s = part.rows ? part.rows(k, n) : k / n; put(s * Math.cos(a), s * Math.sin(a));
      }
    } else {
      [H, W] = g as number[];
      for (let j = 0; j <= H; j++) for (let i = 0; i <= W; i++) put(i / W, j / H);
    }
    for (let j = 0; j < H; j++) for (let i = 0; i < W; i++) {
      const a = first + j * (W + 1) + i, b = a + 1, c = a + W + 1, d = c + 1;
      const quad = part.kind === 'disc' && (2 * i < W) !== (2 * j < H) ? [[a, b, c], [b, d, c]] : [[a, b, d], [a, d, c]];
      for (const t of quad) {
        const P = t.map((v) => position.slice(v * 3, v * 3 + 3)), fn = cross(sub(P[1], P[0]), sub(P[2], P[0]));
        if (len(fn) < 1e-13) continue;
        const N = t.reduce((s, v) => add(s, normal.slice(v * 3, v * 3 + 3)), [0, 0, 0]);
        index.push(...(dot(fn, N) < 0 ? [t[0], t[2], t[1]] : t)); of.push(part.name);
      }
    }
  }
  return m;
}
