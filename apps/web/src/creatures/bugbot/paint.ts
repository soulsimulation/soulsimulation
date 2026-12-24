// The bugbot's glaze: one picture each for colour, relief and shine, drawn from the same surfaces as its shape, so
// that a spot, a pit or a band lies where the form asks for it. Every colouring shares the drawing and changes only
// the glazes. Runs in a worker (paint.worker.ts) or in node; no file is loaded.
import { angleTo, bell, clamp, dot, mix, smooth, unit, type V } from './math.ts';
import { along, EYES, parts, PINCH, read, ringsOf, UNDER, type Form } from './shape.ts';

/** The glazes of one colouring, as sRGB hex. */
export type Glazes = {
  body: string; deep: string; rust: string; pale: string; spot: string; spotDeep: string; spotEdge: string; lip: string;
  limb: string; bandDark: string; bandWarm: string; tip: string; under: string; underLit: string; eye: string; eyeLit: string; mask: string;
};
export const COLOURINGS: Record<string, Glazes> = {
  amber: { body: '#e06408', deep: '#b63a06', rust: '#6e1c0a', pale: '#efe6cd', spot: '#2ba6d6', spotDeep: '#0d4f8c', spotEdge: '#0a1030', lip: '#ec7a12', limb: '#e9dcc0', bandDark: '#1c0d0b', bandWarm: '#8c2c0c', tip: '#e4701a', under: '#030b0b', underLit: '#2c7f76', eye: '#050609', eyeLit: '#16243c', mask: '#ece4cb' },
  violet: { body: '#4f7fc4', deep: '#6a3f9e', rust: '#3a1a58', pale: '#d9d3ea', spot: '#12121c', spotDeep: '#07070d', spotEdge: '#2b1746', lip: '#e2622a', limb: '#ef7a2c', bandDark: '#a3300e', bandWarm: '#d9551a', tip: '#f08a34', under: '#0a0714', underLit: '#45306e', eye: '#0a2f38', eyeLit: '#2fb3b0', mask: '#cdb9dc' },
  lemon: { body: '#f0b21c', deep: '#dc860e', rust: '#94560c', pale: '#f6f0dc', spot: '#1c66a8', spotDeep: '#0c3566', spotEdge: '#e9efe9', lip: '#f3efe0', limb: '#d99a3a', bandDark: '#1d120a', bandWarm: '#7a4712', tip: '#2a1a0c', under: '#0b0a08', underLit: '#4a4530', eye: '#060608', eyeLit: '#2a2a36', mask: '#f3ecd4' },
  rose: { body: '#dd4a6c', deep: '#b8244e', rust: '#5f0f2c', pale: '#f3dfd6', spot: '#151018', spotDeep: '#08060a', spotEdge: '#5a1230', lip: '#f0a02c', limb: '#ef9a3e', bandDark: '#8a2a12', bandWarm: '#d8601e', tip: '#d43a78', under: '#04130f', underLit: '#1f7a5e', eye: '#0a1c34', eyeLit: '#3f8fd0', mask: '#efb04a' },
  moss: { body: '#4f9a6a', deep: '#22694e', rust: '#4a3a14', pale: '#e6ead2', spot: '#e4c23c', spotDeep: '#b0761a', spotEdge: '#10281e', lip: '#d8a63a', limb: '#dfe2c6', bandDark: '#0f2019', bandWarm: '#5c5a1a', tip: '#e0a838', under: '#050c12', underLit: '#28506e', eye: '#0c0808', eyeLit: '#5a2a16', mask: '#e8ecd6' },
};
const linear = (h: string): V => [1, 3, 5].map((i) => { const c = parseInt(h.slice(i, i + 2), 16) / 255; return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); });
const shown = (c: number) => Math.round(255 * clamp(c <= 0.0031308 ? c * 12.92 : 1.055 * Math.pow(c, 1 / 2.4) - 0.055));

// Slow, soft unevenness, for where glazes run into each other and never for the shape.
const cell = (x: number, y: number, z: number) => { let h = Math.imul(x, 0x8da6b343) ^ Math.imul(y, 0xd8163841) ^ Math.imul(z, 0xcb1ab31f); h = Math.imul(h ^ (h >>> 13), 0x5bd1e995); return ((h ^ (h >>> 15)) >>> 0) / 2147483648 - 1; };
function cloud(x: number, y: number, z: number) {
  const X = Math.floor(x), Y = Math.floor(y), Z = Math.floor(z); let u = x - X, v = y - Y, w = z - Z; u = u * u * u * (u * (6 * u - 15) + 10); v = v * v * v * (v * (6 * v - 15) + 10); w = w * w * w * (w * (6 * w - 15) + 10);
  const a = mix(mix(cell(X, Y, Z), cell(X + 1, Y, Z), u), mix(cell(X, Y + 1, Z), cell(X + 1, Y + 1, Z), u), v), b = mix(mix(cell(X, Y, Z + 1), cell(X + 1, Y, Z + 1), u), mix(cell(X, Y + 1, Z + 1), cell(X + 1, Y + 1, Z + 1), u), v);
  return mix(a, b, w);
}
const mist = (P: V, k: number, o = 0) => 0.62 * cloud(P[0] * k + o, P[1] * k, P[2] * k) + 0.27 * cloud(P[0] * k * 2.3, P[1] * k * 2.3 + o, P[2] * k * 2.3) + 0.11 * cloud(P[0] * k * 5.1, P[1] * k * 5.1, P[2] * k * 5.1 + o);

/** What the glaze is at one point: colour (linear), relief in metres, roughness, how open to the light, how it glows. */
type Dab = { c: V; h: number; r: number; o: number; g: number; m: number };
/** Glazes mix as pigments do, each taking light away: ivory under a thin dark glaze turns brown, never grey. */
const over = (d: Dab, c: V, k: number) => { if (k <= 0) return; if (k >= 1) { d.c[0] = c[0]; d.c[1] = c[1]; d.c[2] = c[2]; return; } for (let i = 0; i < 3; i++) d.c[i] = Math.pow(Math.max(d.c[i], 0.0015), 1 - k) * Math.pow(Math.max(c[i], 0.0015), k); };

/** The shell's spots: angle round (0 front, 90 its left), how far out (0 crown, 1 rim), half width and height in metres,
 *  turned by, drawn in or only dark. Placed by eye after the artwork on its left, freely on its right. */
export const SPOTS: { a: number; s: number; w: number; h: number; t: number; dark?: boolean; at?: V; x?: V; y?: V }[] = [
  { a: 52, s: 0.48, w: 0.0225, h: 0.0145, t: -0.35 }, { a: 58, s: 0.74, w: 0.0150, h: 0.0215, t: 0.45, dark: true },
  { a: 118, s: 0.42, w: 0.0165, h: 0.0110, t: 0.8 }, { a: 128, s: 0.80, w: 0.0135, h: 0.0190, t: 0.15 },
  { a: 8, s: 0.26, w: 0.0190, h: 0.0110, t: 0.1 }, { a: -46, s: 0.55, w: 0.0165, h: 0.0145, t: 0.4 },
  { a: -92, s: 0.66, w: 0.0140, h: 0.0180, t: -0.2 }, { a: -138, s: 0.50, w: 0.0175, h: 0.0130, t: 0.5 },
  { a: 178, s: 0.70, w: 0.0150, h: 0.0125, t: 0 }, { a: -62, s: 0.86, w: 0.0075, h: 0.0090, t: 0.3, dark: true }, { a: -150, s: 0.84, w: 0.0100, h: 0.0125, t: -0.3 },
];
/** Little pits and freckles that sit in twos and threes, not evenly: angle, how far out, size in metres. */
const PITS: number[][] = [[96, 0.62, 0.0011], [101, 0.65, 0.0016], [150, 0.86, 0.0012], [142, 0.90, 0.0018], [84, 0.86, 0.0013], [88, 0.89, 0.0009], [30, 0.80, 0.0010], [-20, 0.72, 0.0014], [-26, 0.75, 0.0009], [-112, 0.88, 0.0016], [-118, 0.84, 0.0010], [-165, 0.62, 0.0013], [160, 0.44, 0.0010], [70, 0.30, 0.0012], [-75, 0.36, 0.0014], [-80, 0.40, 0.0009]];
type Mark = { at: V; r: number };
let marks: Mark[] | undefined;
const shellPoint = (f: Form, a: number, s: number) => { const r = 0.86 * s, w = a * Math.PI / 180; return read(f, r * Math.sin(w), r * Math.cos(w)); };

type Pots = Record<keyof Glazes, V>;
type Brush = (d: Dab, P: V, n: V, p: number, q: number, form: Form) => void;
function brushes(pot: Pots, shell: Form, own: number): Record<string, Brush> {
  if (!SPOTS[0].at) for (const s of SPOTS) { // each spot lies in the surface: its own flat axes there
    const r = shellPoint(shell, s.a, s.s), up = shellPoint(shell, s.a, s.s - 0.04).p, y0 = unit([up[0] - r.p[0], up[1] - r.p[1], up[2] - r.p[2]]), x0 = unit([y0[1] * r.n[2] - y0[2] * r.n[1], y0[2] * r.n[0] - y0[0] * r.n[2], y0[0] * r.n[1] - y0[1] * r.n[0]]), c = Math.cos(s.t), k = Math.sin(s.t);
    s.at = r.p; s.x = [0, 1, 2].map((i) => x0[i] * c + y0[i] * k); s.y = [0, 1, 2].map((i) => y0[i] * c - x0[i] * k);
  }
  const drop = pot.spotDeep[1] < pot.spotEdge[1] ? pot.spotDeep : pot.spotEdge;
  marks ??= PITS.map(([a, s, r]) => ({ at: shellPoint(shell, a, s).p, r }));
  const pit = (d: Dab, k: number, depth: number, c: V) => { over(d, c, k * 0.92); d.h -= depth * k; d.r = mix(d.r, 0.5, k); d.o *= 1 - 0.6 * k; };
  const banded = (d: Dab, P: V, at: number, centre: number, half: number, salt: number, around: number) => { // a brushed ring: dark at its edges, warm where it is thin
    const open = smooth(-0.35, 0.75, Math.sin(around + salt * 2.4) + 0.9 * mist(P, 45, salt + 3)); // where the brush ran dry the ring stays open
    const wob = 0.62 * mist(P, 70, salt) + 0.16 * mist(P, 190, salt) + 0.55 * (1 - open), x = Math.abs(at - centre) / (half * (0.75 + 0.5 * open)) + wob, k = (1 - smooth(0.62, 1.02, x)) * smooth(0.06, 0.40, open), warm = smooth(-0.25, 0.45, mist(P, 38, salt + 7) + 0.25 * Math.sin(salt * 1.9));
    over(d, pot.bandDark, k * (1 - 0.35 * warm)); over(d, pot.bandWarm, k * warm * (1 - smooth(0.25, 0.80, x)) * 0.95); over(d, pot.bandWarm, 0.30 * (1 - smooth(0.9, 1.7, x)) * (1 - k)); d.h += 0.00012 * k;
  };
  return {
    shell(d, P, _n, p, q) {
      const s = Math.hypot(p, q), a = Math.atan2(p, q), t = s / 0.86, m = mist(P, 26, 3), f = mist([P[0] * 1.7, P[1] * 0.55, P[2] * 1.7], 40, 9), fine = mist(P, 150, 5);
      over(d, pot.body, 1); over(d, pot.deep, clamp(0.10 + 0.55 * smooth(0.45, 1.0, t + 0.25 * m) * (0.4 + 0.6 * smooth(0.2, 2.6, Math.abs(a))) + 0.20 * m));
      over(d, pot.rust, 0.62 * smooth(0.16, 0.62, 0.75 * f + 0.35 * mist(P, 85, 14) + 0.40 * bell(angleTo(a, 1.9), 0.7) * bell(t - 0.82, 0.22) - 0.05) * smooth(0.3, 0.7, t));
      // where the glaze ran thin the pale clay shows: over the shoulders at the front, and along the rim
      const thin = 1.05 * bell(angleTo(a, 0.72), 0.42) * bell(t - 0.60, 0.30) + 0.95 * bell(angleTo(a, -0.60), 0.40) * bell(t - 0.62, 0.27) + 0.60 * bell(a, 0.35) * bell(t - 0.86, 0.18) + 0.42 * bell(angleTo(a, 1.55), 0.20) * bell(t - 0.70, 0.12) + 0.35 * bell(angleTo(a, -2.2), 0.3) * bell(t - 0.55, 0.14);
      const lie = thin + 0.30 * f + 0.14 * m, pale = Math.pow(smooth(0.24, 0.88, lie), 1.25), halo = smooth(0.12, 0.36, lie) * (1 - smooth(0.36, 0.70, lie));
      over(d, pot.deep, 0.30 * halo); over(d, pot.pale, 0.95 * pale);
      const rim = smooth(0.885, 0.975, t + 0.030 * f + 0.012 * Math.sin(a * 7 + 3 * Math.sin(a * 2))); over(d, pot.rust, 0.30 * smooth(0.86, 0.93, t + 0.03 * f) * (1 - rim)); over(d, pot.pale, 0.92 * rim);
      d.h += -0.00022 * pale + 0.00010 * m; d.r = 0.15 + 0.05 * fine + 0.05 * pale;
      if (s > 0.93) { const k = smooth(0.935, 0.965, s); over(d, pot.under, k); d.r = mix(d.r, 0.4, k); d.o = mix(1, 0.35, k); return; }
      for (const o of SPOTS) {
        const x = P[0] - o.at![0], y = P[1] - o.at![1], z = P[2] - o.at![2]; if (x * x + y * y + z * z > 0.0011) continue;
        let u = (x * o.x![0] + y * o.x![1] + z * o.x![2]) / o.w, v = (x * o.y![0] + y * o.y![1] + z * o.y![2]) / o.h;
        if (o.dark) u *= 1 - 0.42 * v; // a drop with its point down
        const w = Math.atan2(v, u), e = Math.hypot(u, v) * (1 + 0.05 * Math.sin(2 * w + o.a) + 0.035 * Math.sin(3 * w + o.s * 9)) + 0.05 * f, line = 0.5 + 0.5 * Math.sin(w * 34 + 2.2 * Math.sin(w * 9 + o.a) + 5 * mist(P, 120, o.a));
        const all = 1 - smooth(0.97, 1.05, e); if (all <= 0 && e > 1.4) continue;
        over(d, pot.rust, 0.35 * (1 - smooth(1.0, 1.30, e)) * (1 - all)); over(d, o.dark ? drop : pot.spotEdge, all);
        d.h += 0.00050 * (1 - smooth(0.84, 1.10, e)) * smooth(0.50, 0.92, e);                    // a low wall of glaze round it
        if (!o.dark) {
          const inn = 1 - smooth(0.66, 0.78, e + 0.05 * fine), depth = smooth(0.05, 0.75, e); over(d, pot.spot, inn); over(d, pot.spotDeep, inn * clamp(0.85 * depth * depth + 0.30 * (line - 0.5) * smooth(0.12, 0.5, e)));
          over(d, pot.pale, 0.16 * inn * line * smooth(0.2, 0.5, e) * (1 - depth * 0.6)); d.h += -0.00035 * inn + 0.00006 * inn * line; d.g = Math.max(d.g, inn * (1 - 0.45 * depth));
        }
        d.r = mix(d.r, o.dark ? 0.26 : 0.15, all);                                               // a smooth hollow would flash white as it walks
      }
      for (const k of marks!) { const e = Math.hypot(P[0] - k.at[0], P[1] - k.at[1], P[2] - k.at[2]) / k.r; if (e < 2.4) { over(d, pot.rust, 0.4 * (1 - smooth(1, 2.4, e))); pit(d, 1 - smooth(0.6, 1.15, e), 0.0007, pot.bandDark); } }
    },
    head(d, P, n) {
      const m = mist(P, 34, 11), fine = mist(P, 170, 2), low = dot(n, UNDER), rear = smooth(0.006, -0.030, P[2]);
      over(d, pot.mask, 1); over(d, pot.body, 0.10 * smooth(0.1, 0.6, m)); over(d, pot.rust, 0.05 * smooth(0.1, 0.5, m + fine * 0.3) + 0.22 * smooth(0.25, 0.75, low) * (1 - smooth(0.85, 0.95, low)));
      over(d, pot.body, 0.75 * smooth(0.35, 0.8, rear + 0.35 * m)); over(d, pot.deep, 0.5 * smooth(0.75, 1.1, rear + 0.3 * m));
      d.h += 0.00012 * m; d.r = 0.17 + 0.04 * fine;
      const under = smooth(0.86, 0.95, low); over(d, pot.under, under); d.o *= 1 - 0.5 * under;
      if (P[2] > 0.01) {
        const front = 1 - smooth(-0.1, 0.35, -n[2]);
        for (const k of [1, -1]) { // two upright slits, not quite alike
          const x = P[0] - k * 0.0052 - 0.0004 - 0.16 * (P[1] + 0.006), y = P[1] + (k > 0 ? 0.0065 : 0.0058), half = k > 0 ? 0.0088 : 0.0080, e = Math.hypot(x, Math.max(0, Math.abs(y) - half)) / 0.0018;
          over(d, pot.rust, 0.25 * front * (1 - smooth(1, 2.6, e))); pit(d, front * (1 - smooth(0.7, 1.12, e)), 0.0016, pot.bandDark);
        }
        for (const [x, y, r] of [[0.0035, 0.0165, 0.0015], [-0.0028, 0.0205, 0.0009], [0.0145, -0.0330, 0.0034], [-0.0205, -0.0300, 0.0013], [0.0215, -0.0265, 0.0009]]) {
          // Every colouring has them elsewhere. The relief is one for all, so these are drawn in colour only.
          const k = own * 7 + r * 9e3, e = Math.hypot(P[0] * (own % 2 ? -1 : 1) - x - (own ? 0.0050 * Math.sin(k) : 0), (P[1] - y - (own ? 0.0045 * Math.cos(k * 1.7) : 0)) * 0.86) / (r * (own ? 0.8 + 0.3 * Math.sin(k * 2.3) : 1));
          if (e < 3) { over(d, pot.rust, 0.25 * front * (1 - smooth(1, 2.2, e))); over(d, pot.bandDark, 0.94 * front * (1 - smooth(0.7, 1.12, e))); }
        }
      }
      // What shows of the head between an eye and its ring belongs to the ring's dark inside.
      for (const { c, axis: a, size } of EYES) { const x = P[0] - c[0], y = P[1] - c[1], z = P[2] - c[2], up = x * a[0] + y * a[1] + z * a[2], e = Math.sqrt(Math.max(0, x * x + y * y + z * z - up * up)) / size; if (up > -0.02) over(d, pot.bandDark, 1 - smooth(0.0262, 0.0282, e)); }
      for (const k of [1, -1]) { const e = Math.hypot(P[0] - k * 0.0205, P[2]); if (P[1] > 0.02) { over(d, pot.bandWarm, 0.55 * (1 - smooth(0.0100, 0.0165, e + 0.004 * m))); over(d, pot.bandDark, 0.9 * (1 - smooth(0.0085, 0.0105, e + 0.002 * m))); } }
    },
    ring(d, P, _n, p, q) {
      const m = mist(P, 60, 4), f = mist(P, 180, 8); over(d, pot.lip, 1); over(d, pot.deep, clamp(0.15 + 0.75 * smooth(0.34, 0.10, q) + 0.45 * smooth(0.45, 0.85, q) + 0.4 * m) * 0.75); over(d, pot.pale, 0.16 * bell(q - 0.42, 0.10) * (0.7 + 0.3 * Math.sin(p * 12.566)));
      over(d, pot.bandDark, 0.95 * smooth(0.20, 0.10, q)); over(d, pot.mask, smooth(0.72, 0.86, q + 0.07 * m)); d.r = 0.13 + 0.04 * f; d.o = mix(1, 0.55, smooth(0.25, 0.05, q));
    },
    ball(d, P, _n, p, q) {
      const s = Math.hypot(p, q), a = Math.atan2(p, q), line = 0.5 + 0.5 * Math.sin(a * 58 + 3 * Math.sin(a * 11)); over(d, pot.eye, 1);
      over(d, pot.eyeLit, 0.75 * smooth(0.30, 0.48, s) * (1 - smooth(0.70, 0.95, s)) * (0.55 + 0.45 * line) * (0.75 + 0.25 * mist(P, 90, 1)));
      // An eye is a dark mirror: as metal its colour is how much it mirrors, some three times what glaze does.
      for (let c = 0; c < 3; c++) d.c[c] = 0.10 + 0.55 * d.c[c]; d.m = 1; d.r = 0.035;
    },
    feeler(d, P, _n, p, q, form) {
      const t = along(q), side = form.name.endsWith('left') ? 1 : -1, g = PINCH[side], m = mist(P, 70, 6), f = mist(P, 200, 3), last = g[g.length - 1];
      over(d, pot.limb, 1); over(d, pot.bandWarm, 0.30 * smooth(0.15, 0.55, m + 0.2 * f)); g.forEach((c, i) => banded(d, P, t, c, 0.017 + 0.006 * Math.sin(i * 2.7 + side), i * 3 + side, p * 6.283));
      const tip = smooth(last + 0.015, last + 0.05, t + 0.01 * m); over(d, pot.tip, tip); over(d, pot.deep, tip * 0.6 * smooth(0.93, 1.0, t + 0.04 * m)); d.r = 0.17 + 0.04 * f;
    },
    limb(d, P, _n, p, q, form) {
      const t = mix(form.from ?? 0, 1, along(q)), leg = form.leg!, part = form.part!, m = mist(P, 48, leg), f = mist(P, 190, leg), up = 0.5 + 0.5 * Math.cos((p - 0.25) * 6.283);
      over(d, pot.limb, 1); if (part === 'femur') { over(d, pot.tip, 0.92 * smooth(0.10, 0.70, up + 0.6 * m)); over(d, pot.bandWarm, 0.75 * smooth(0.12, 0.42, m + 0.2 * f)); }
      const patch = mist(P, 62, leg + 20); over(d, pot.tip, 0.70 * smooth(0.10, 0.34, patch + 0.12 * f)); over(d, pot.bandWarm, 0.92 * smooth(0.20, 0.40, patch + 0.12 * f)); over(d, pot.bandDark, 0.90 * smooth(0.36, 0.52, patch + 0.15 * f));
      const w = { femur: 0.060, tibia: 0.052, tarsus: 0.070 }[part]; ringsOf(leg, part).forEach((c, i) => { const at = part === 'femur' ? mix(0.10, 0.96, c) : mix(0.09, 0.97, c); banded(d, P, t, at, w * (1 + 0.35 * Math.sin(i * 2.3 + leg * 1.7)), leg * 5 + i, p * 6.283); });
      if (part === 'femur') { over(d, pot.under, 1 - smooth(0.13, 0.22, t + 0.03 * m)); d.o = mix(0.5, 1, smooth(0.08, 0.25, t)); }
      if (part === 'tibia') over(d, pot.bandDark, (1 - smooth(0.125, 0.155, t + 0.02 * m)));             // the dark collar at the knee
      if (part === 'tarsus') { over(d, pot.bandDark, (1 - smooth(0.13, 0.17, t + 0.02 * m))); over(d, pot.bandDark, 0.85 * smooth(0.90, 0.985, t + 0.03 * m)); }
      d.h += 0.00010 * m; d.r = 0.17 + 0.05 * f;
    },
    under(d, P, _n, p, q, form) {
      const m = mist(P, 40, 13), coil = form.name.startsWith('coil'), crest = form.kind === 'tube' ? 0.5 + 0.5 * Math.cos(p * 6.283) : 0; over(d, pot.under, 1);
      // The pale glaze ran off into the valleys and stayed on the crests. It lies along the pour, wandering from side to side, with one dark thread in it.
      const salt = form.name.length * 3 + form.region[1] * 0.37, g = q * (coil ? 1.6 : 2.6) + salt, turn = p * 6.283, sway = 0.55 * Math.sin(g * 2.3) + 0.35 * Math.sin(g * 5.1 + salt), body = form.kind === 'tube' ? Math.cos(turn - sway) : -1;
      const wide = body + 0.45 * Math.sin(g * 3.7 + 2) + 0.35 * m + (coil ? 0.45 : 0), thread = bell(Math.sin(turn - sway * 1.8 - 0.35 * Math.sin(g * 7)), 0.16) * smooth(-0.3, 0.4, Math.sin(g * 1.9 + 1));
      over(d, pot.underLit, 0.90 * smooth(0.05, 0.80, wide)); over(d, pot.pale, (coil ? 0.85 : 0.70) * smooth(0.55, 1.15, wide)); over(d, pot.under, 0.75 * thread * smooth(0.2, 0.7, body));
      d.r = 0.055 + 0.03 * Math.abs(m); d.o = form.kind === 'tube' ? mix(0.25, 1, smooth(0.35, 0.85, crest)) : 0.35; d.o *= mix(1, 0.45, smooth(0.20, 0.25, P[1]));
    },
  };
}
const kindOf = (f: Form) => (f.name === 'shell' ? 'shell' : f.name === 'head' ? 'head' : f.name.startsWith('ring') ? 'ring' : f.name.startsWith('ball') ? 'ball' : f.name.startsWith('feeler') ? 'feeler' : f.part ? 'limb' : 'under');

export type Picture = { size: number; colour: Uint8Array; relief: Uint8Array; shine: Uint8Array };
/** Draws a colouring. `colourOnly` skips relief and shine, which all colourings share. */
export function paint(size: number, name: string, colourOnly = false): Picture {
  const glazes = COLOURINGS[name], pot = Object.fromEntries(Object.entries(glazes).map(([k, v]) => [k, linear(v)])) as Pots, all = parts(), brush = brushes(pot, all[0], Object.keys(COLOURINGS).indexOf(name));
  const colour = new Uint8Array(size * size * 4), relief = new Uint8Array(colourOnly ? 0 : size * size * 4), shine = new Uint8Array(colourOnly ? 0 : size * size * 4), k = size / 1024;
  for (let i = 0; i < size * size; i++) { colour[i * 4 + 3] = 255; if (!colourOnly) { relief.set([128, 128, 255, 255], i * 4); shine.set([255, 50, 0, 255], i * 4); } }
  const d: Dab = { c: [0, 0, 0], h: 0, r: 0.2, o: 1, g: 0, m: 0 };
  for (const form of all) {
    const [x, y, w, h] = form.region.map((v) => v * k), edge = 2, x0 = Math.max(0, Math.floor(x) - edge), y0 = Math.max(0, Math.floor(y) - edge), x1 = Math.min(size, Math.ceil(x + w) + edge), y1 = Math.min(size, Math.ceil(y + h) + edge), W = x1 - x0, H = y1 - y0;
    // the surface is smooth: read it on every fourth texel and run between
    const step = 4, gw = Math.ceil(W / step) + 2, gh = Math.ceil(H / step) + 2, grid = new Float32Array(gw * gh * 6), disc = form.kind === 'disc', long = form.wrap === 'long';
    const param = (i: number, j: number): [number, number] => {
      const u = (x0 + i + 0.5 - x) / w, v = (y0 + j + 0.5 - y) / h; if (!disc) return long ? [u, clamp(v)] : [v, clamp(u)];
      let p = (u - 0.5) / 0.496, q = (v - 0.5) / 0.496; const s = Math.hypot(p, q); if (s > 1) { p /= s; q /= s; } return [p, q];
    };
    for (let j = 0; j < gh; j++) for (let i = 0; i < gw; i++) { const [p, q] = param(i * step, j * step), r = read(form, p, q), o = (j * gw + i) * 6, P = form.name === 'head' ? r.l : r.p, n = form.name === 'head' ? r.local : r.n; for (let c = 0; c < 3; c++) { grid[o + c] = P[c]; grid[o + 3 + c] = n[c]; } }
    const high = colourOnly ? null : new Float32Array(W * H), at = colourOnly ? null : new Float32Array(W * H * 3), P: V = [0, 0, 0], n: V = [0, 0, 0], hand = brush[kindOf(form)];
    for (let j = 0; j < H; j++) for (let i = 0; i < W; i++) {
      const gx = i / step, gy = j / step, a = Math.floor(gx), b = Math.floor(gy), u = gx - a, v = gy - b, o = (b * gw + a) * 6, e = o + 6, f = o + gw * 6, g = f + 6;
      for (let c = 0; c < 3; c++) { P[c] = (grid[o + c] * (1 - u) + grid[e + c] * u) * (1 - v) + (grid[f + c] * (1 - u) + grid[g + c] * u) * v; n[c] = (grid[o + 3 + c] * (1 - u) + grid[e + 3 + c] * u) * (1 - v) + (grid[f + 3 + c] * (1 - u) + grid[g + 3 + c] * u) * v; }
      const [p, q] = param(i, j); d.c[0] = d.c[1] = d.c[2] = 0; d.h = 0; d.r = 0.2; d.o = 1; d.g = 0; d.m = 0; hand(d, P, n, p, q, form);
      const to = ((y0 + j) * size + x0 + i) * 4; colour[to] = shown(d.c[0]); colour[to + 1] = shown(d.c[1]); colour[to + 2] = shown(d.c[2]);
      if (!high || !at) continue;
      high[j * W + i] = d.h; at[(j * W + i) * 3] = P[0]; at[(j * W + i) * 3 + 1] = P[1]; at[(j * W + i) * 3 + 2] = P[2];
      shine[to] = Math.round(255 * clamp(d.o)); shine[to + 1] = Math.round(255 * clamp(d.r, 0.03, 1)); shine[to + 2] = Math.round(255 * clamp(d.m)); shine[to + 3] = Math.round(255 * clamp(d.g));
    }
    if (!high || !at) continue;
    for (let j = 1; j < H - 1; j++) for (let i = 1; i < W - 1; i++) {
      const o = j * W + i, gap = (a: number, b: number) => Math.hypot(at[a * 3] - at[b * 3], at[a * 3 + 1] - at[b * 3 + 1], at[a * 3 + 2] - at[b * 3 + 2]);
      const lx = gap(o + 1, o - 1), ly = gap(o + W, o - W), nx = lx > 1e-6 ? -(high[o + 1] - high[o - 1]) / lx : 0, ny = ly > 1e-6 ? -(high[o + W] - high[o - W]) / ly : 0, l = 1 / Math.hypot(nx, ny, 1), to = ((y0 + j) * size + x0 + i) * 4;
      relief[to] = Math.round(127.5 + 127.5 * nx * l); relief[to + 1] = Math.round(127.5 + 127.5 * ny * l); relief[to + 2] = Math.round(127.5 + 127.5 * l);
    }
  }
  return { size, colour, relief, shine };
}
