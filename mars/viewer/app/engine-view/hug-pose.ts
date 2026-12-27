// #11292: two who hug. The world has them stand where they stand and says when they hold each other; how far each bends to the
// other, and where on the other's back each hand lies, comes from the two bodies as they are made, here. Pure: no picture, no clock.
import { BEND_SHARE, type Dims } from './posture.ts';

/** A body's trunk standing, metres from the body point: forward, up, and to the person's right. What is worn on it counts in. */
export type Trunk = {
  /** Where the trunk bends from (the pivot of Dims), forward. */
  f: number;
  /** The middle of the head and half its depth. */
  head: { f: number; up: number; r: number };
  /** Cuts across the trunk from the hips to the shoulders: the outline (convex) of each, [forward, right]. */
  cuts: { up: number; outline: [number, number][] }[];
};
export type Hugger = Dims & { trunk: Trunk };
type P3 = [number, number, number];
/** [left, right]: where the palm lies (forward, right, up of this body's point), along what its fingers run, and what it faces. */
export type Held = { at: P3; fingers: P3; faces: P3; /** which way from the shoulder the elbow is */ elbow: P3 };
export type Hug = { lean: number; side: number; hands: [Held, Held] };

/** Between two chests that touch: a finger's breadth, for the folds of what they wear. */
const APART = 0.03;
/** A palm's centre stands off what it lies on by half the hand's thickness. */
const PALM = 0.018;
/** How much of an arm is its upper arm; and how thick a forearm is, half. */
const UPPER = 0.46, PALM_LEN = 0.13, CLEAR = 0.045;
/** The cosine of how far a wrist bends round a corner. */
const MOST_WRIST = 0.17;
const MOST_LEAN = 0.75, MOST_SIDE = 0.3;
const cross = (a: P3, b: P3): P3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
/** `a` turned square to `b` (length 1), itself of length 1. */
const square = (a: P3, b: P3): P3 => { const k = a[0] * b[0] + a[1] * b[1] + a[2] * b[2], q = a.map((x, m) => x - k * b[m]), l = Math.hypot(...q) || 1; return [q[0] / l, q[1] / l, q[2] / l]; };
const mix = (a: number, b: number, k: number) => a + (b - a) * k, clamp = (x: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, x));

/** Points [forward, right] of a cut → its convex outline. */
export function outlineOf(points: readonly [number, number][]): [number, number][] {
  const p = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]), half = (list: readonly [number, number][]) => {
    const out: [number, number][] = [];
    for (const q of list) { while (out.length > 1 && (out.at(-1)![0] - out.at(-2)![0]) * (q[1] - out.at(-2)![1]) - (out.at(-1)![1] - out.at(-2)![1]) * (q[0] - out.at(-2)![0]) <= 0) out.pop(); out.push(q); }
    return out.slice(0, -1);
  };
  return p.length < 3 ? p : [...half(p), ...half([...p].reverse())];
}

/** Where a point of the standing trunk is once it bends by `lean` and to its right by `side` (humans.ts bendTorso, then its turn). */
export function bent(d: Hugger, lean: number, side: number, [f, r, up]: P3): P3 {
  const at = [[d.trunk.f, d.pivotH], [d.trunk.f + d.chain[0].f, d.pivotH + d.chain[0].up], [d.trunk.f + d.chain[0].f + d.chain[1].f, d.pivotH + d.chain[0].up + d.chain[1].up]];
  const on = up >= at[2][1] ? 2 : up >= at[1][1] ? 1 : up >= at[0][1] ? 0 : -1; if (on < 0) return [f, r, up];
  let x = at[0][0], y = at[0][1], waist: [number, number] = [x, y];
  const go = (df: number, du: number, a: number) => { x += df * Math.cos(a) + du * Math.sin(a); y += du * Math.cos(a) - df * Math.sin(a); };
  for (let i = 0; i < on; i++) { go(at[i + 1][0] - at[i][0], at[i + 1][1] - at[i][1], lean * BEND_SHARE[i]); if (i === 0) waist = [x, y]; }
  go(f - at[on][0], up - at[on][1], lean * BEND_SHARE[on]);
  if (on === 0 || !side) return [x, r, y];
  const h = y - waist[1];
  return [x, r * Math.cos(side) + h * Math.sin(side), waist[1] + h * Math.cos(side) - r * Math.sin(side)];
}

/** How far a body's front, bent, is ahead at height `up`; nothing there: -Infinity. */
function frontAt(d: Hugger, lean: number, up: number, headToo: boolean): number {
  let out = -Infinity; const pts = d.trunk.cuts.map((c) => bent(d, lean, 0, [Math.max(...c.outline.map((q) => q[0])), 0, c.up]));
  for (let i = 1; i < pts.length; i++) { const [a, b] = [pts[i - 1], pts[i]]; if (up >= Math.min(a[2], b[2]) && up <= Math.max(a[2], b[2])) out = Math.max(out, mix(a[0], b[0], b[2] === a[2] ? 0 : (up - a[2]) / (b[2] - a[2]))); }
  if (headToo) { const h = d.trunk.head, [f, , y] = bent(d, lean, 0, [h.f, 0, h.up]), dy = up - y; if (Math.abs(dy) < h.r) out = Math.max(out, f + Math.sqrt(h.r * h.r - dy * dy)); }
  return out;
}
/** The least room between the two fronts, each bent, `gap` apart. A head counts where it is lower than the other's shoulders. */
export function room(me: Hugger, you: Hugger, gap: number, leans: [number, number]): number {
  const top = (d: Hugger, l: number) => bent(d, l, 0, [d.trunk.f + d.sh.f, 0, d.pivotH + d.sh.up])[2], head = (d: Hugger, l: number) => bent(d, l, 0, [d.trunk.head.f, 0, d.trunk.head.up])[2];
  const low = [head(me, leans[0]) < top(you, leans[1]), head(you, leans[1]) < top(me, leans[0])];
  let least = Infinity;
  for (let up = Math.min(me.pivotH, you.pivotH); up < Math.max(me.trunk.head.up, you.trunk.head.up); up += 0.03) least = Math.min(least, gap - frontAt(me, leans[0], up, low[0]) - frontAt(you, leans[1], up, low[1]));
  return least;
}

/** How `me` holds `you`, who stands `gap` ahead and faces them. The same for both, each from their own side. */
export function hugOf(me: Hugger, you: Hugger, gap: number): Hug {
  const shoulder = (d: Hugger) => d.pivotH + d.sh.up, taller = clamp((shoulder(me) - shoulder(you)) / 0.3, -1, 1);
  // the taller one bends further; both until their fronts touch
  const share = (l: number): [number, number] => [l * (1 + 0.75 * taller), l * (1 - 0.75 * taller)];
  let lo = 0, hi = MOST_LEAN / (1 + 0.75 * Math.abs(taller)); if (room(me, you, gap, share(0)) <= APART) hi = 0;
  for (let i = 0; i < 18 && hi; i++) { const l = (lo + hi) / 2; if (room(me, you, gap, share(l)) > APART) lo = l; else hi = l; }
  const [lean, yours] = share(hi);
  // the heads go past each other, each to its own right
  const mine = bent(me, lean, 0, [me.trunk.head.f, 0, me.trunk.head.up]), other = bent(you, yours, 0, [you.trunk.head.f, 0, you.trunk.head.up]), clear = me.trunk.head.r + you.trunk.head.r;
  const across = Math.sqrt(Math.max(0, clear * clear - (gap - other[0] - mine[0]) ** 2 - (other[2] - mine[2]) ** 2));
  const waists = me.pivotH + me.chain[0].up + (you.pivotH + you.chain[0].up), side = clamp(Math.atan2(across, mine[2] + other[2] - waists), 0, MOST_SIDE);
  const at = (l: number, s: number, d: Hugger, hand: -1 | 1) => bent(d, l, s, [d.trunk.f + d.sh.f, hand * d.shHalf, shoulder(d)]);
  const top = at(yours, side, you, 1)[2] + at(yours, side, you, -1)[2], theirs = top / 2;
  const hand = (s: -1 | 1): Held => {
    const from = at(lean, side, me, s), over = s === 1; // the right arm over the other's left shoulder, the left one under their right arm
    const tall = you.sh.up / 0.5, up = over ? Math.min(theirs - 0.12 * tall, from[2]) : Math.min(theirs - 0.22 * tall, from[2] - 0.1);
    // the other's trunk at that height, seen from here
    const level = you.trunk.cuts.map((c) => c.outline.map(([f, r]) => { const b = bent(you, yours, side, [f, r, c.up]); return [gap - b[0], -b[1], b[2]] as P3; }));
    const mean = (q: P3[], n: 0 | 1 | 2) => q.reduce((m, p) => m + p[n], 0) / q.length, behind = level.map((q) => Math.max(...q.map((p) => p[0])));
    // (a hand is as wide as two cuts: not across the edge of what they wear)
    const edge = (n: number) => Math.max(0, ...[n - 1, n + 1].map((m) => (level[m] ? Math.abs(behind[m] - behind[n]) - 0.03 : 0))), chest = bent(you, yours, 0, [you.trunk.f, 0, you.pivotH + you.chain[0].up + you.chain[1].up])[2];
    const palm = me.armLen * PALM_LEN, upper = me.armLen * UPPER, fore = me.armLen - upper - palm; let best: Held | null = null, least = Infinity;
    for (const [at, cut] of level.entries()) {
    const middle = mean(cut, 1), height = mean(cut, 2), aside = 1.5 * Math.abs(height - up) + 2 * edge(at); if (Math.abs(height - up) > 0.13 || height > theirs - 0.05) continue;
    const tilt = yours * BEND_SHARE[height > chest ? 2 : 1];
    // round it from their side to the middle of their back, as far as this arm goes: the hand lies flat, its wrist bends round the
    // corner, and forearm and upper arm stay outside of them
    const edges = cut.map((a, n) => { const b = cut[(n + 1) % cut.length], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1; let n0 = (b[1] - a[1]) / l, n1 = -(b[0] - a[0]) / l; if (n0 * (a[0] - mean(cut, 0)) + n1 * (a[1] - middle) < 0) { n0 = -n0; n1 = -n1; } return { a, b, l, n: [n0, n1] as const }; }).filter((e) => e.l > 1e-4);
    const off = (x: number, r: number) => edges.reduce((m, e) => Math.max(m, (x - e.a[0]) * e.n[0] + (r - e.a[1]) * e.n[1]), -Infinity);
    for (const e of edges) {
      const round = Math.atan2(s * e.n[1], -e.n[0]); if (Math.abs(round) < Math.PI / 6) continue; // (0 faces me, a quarter is their side, a half their back)
      // along it, and out of it: their back is as steep as they stand bent
      const way1 = s * (e.b[1] - e.a[1]) * Math.cos(round) + (e.b[0] - e.a[0]) * Math.sin(Math.abs(round)) < 0 ? -1 : 1, long = Math.hypot(e.b[0] - e.a[0], e.b[1] - e.a[1], e.b[2] - e.a[2]), on: P3 = [way1 * (e.b[0] - e.a[0]) / long, way1 * (e.b[1] - e.a[1]) / long, way1 * (e.b[2] - e.a[2]) / long];
      const n = square([e.n[0] * Math.cos(tilt), e.n[1], e.n[0] * Math.sin(tilt)], on), rise = cross(n, on), high = rise[2] < 0 ? -1 : 1;
      for (let t = 0; t <= e.l; t += 0.01) {
        const x = mix(e.a[0], e.b[0], t / e.l) + PALM * n[0], r = mix(e.a[1], e.b[1], t / e.l) + PALM * n[1], z = mix(e.a[2], e.b[2], t / e.l) + PALM * n[2], left = s * (r - middle);
        if (left < (over ? 0.04 : 0)) continue;
        // (what is still to go: round to the middle of the back)
        const way = left + Math.max(0, Math.max(...cut.map((q) => q[0])) - x) + aside; if (way >= least) continue;
        const w: P3 = [x - palm * on[0], r - palm * on[1], z - palm * on[2]], d: P3 = [w[0] - from[0], w[1] - from[1], w[2] - from[2]], l = Math.hypot(...d); if (l > (upper + fore) * 0.985) continue;
        // the elbow: on the circle that both bones leave it, out, or out and down
        const a = (upper * upper - fore * fore + l * l) / (2 * l), h = Math.sqrt(Math.max(0, upper * upper - a * a)), u: P3 = [d[0] / l, d[1] / l, d[2] / l];
        for (let turn = 0; turn < 6; turn++) {
          const c = turn * Math.PI / 12; let q: P3 = [0, s * Math.cos(c), -Math.sin(c)]; const k = q[0] * u[0] + q[1] * u[1] + q[2] * u[2]; q = [q[0] - k * u[0], q[1] - k * u[1], q[2] - k * u[2]]; const m = Math.hypot(...q); if (m < 0.1) continue;
          const elbow: P3 = [from[0] + u[0] * a + q[0] * h / m, from[1] + u[1] * a + q[1] * h / m, from[2] + u[2] * a + q[2] * h / m];
          if ((on[0] * (w[0] - elbow[0]) + on[1] * (w[1] - elbow[1])) / fore < MOST_WRIST) continue;
          let free = true; for (let g = 0; free && g < 1; g += 0.1) free = off(mix(elbow[0], w[0], g), mix(elbow[1], w[1], g)) > CLEAR * (1 - 0.5 * g) && (g < 0.4 || off(mix(from[0], elbow[0], g), mix(from[1], elbow[1], g)) > 0.02);
          if (!free) continue;
          least = way; const down = clamp((w[2] - elbow[2]) / fore, -0.4, 0.4);
          best = { at: [x, r, z], fingers: [0, 1, 2].map((m) => on[m] + down * high * rise[m]) as P3, faces: [-n[0], -n[1], -n[2]], elbow: [elbow[0] - from[0], elbow[1] - from[1], elbow[2] - from[2]] }; break;
        }
      }
    }
    }
    return best ?? { at: [gap, from[1], up], fingers: [0, -s, 0], faces: [-1, 0, 0], elbow: [0, s, -1] };
  };
  return { lean, side, hands: [hand(-1), hand(1)] };
}
