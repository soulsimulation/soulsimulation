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

const add = (a: P3, b: P3, k = 1): P3 => [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]], dot = (a: P3, b: P3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
type Edge = { a: P3; b: P3; /** its length and the way out of it, from above */ l: number; out: [number, number] };
/** A cut across somebody's trunk, seen from who holds them: [ahead, right, up]. */
type Cut = { points: P3[]; edges: Edge[]; middle: number; up: number; /** how far behind them their back is */ back: number };
function cutOf(points: P3[]): Cut {
  const mean = (n: 0 | 1 | 2) => points.reduce((m, p) => m + p[n], 0) / points.length, [x, middle, up] = [mean(0), mean(1), mean(2)];
  const edges = points.map((a, n): Edge => {
    const b = points[(n + 1) % points.length], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, k = (b[1] - a[1]) * (a[0] - x) - (b[0] - a[0]) * (a[1] - middle) < 0 ? -1 : 1;
    return { a, b, l, out: [k * (b[1] - a[1]) / l, -k * (b[0] - a[0]) / l] };
  }).filter((e) => e.l > 1e-4);
  return { points, edges, middle, up, back: Math.max(...points.map((p) => p[0])) };
}
/** An arm: its shoulder, how long its upper arm, forearm and hand (wrist to palm) are, and its side. */
type ArmOf = { from: P3; upper: number; fore: number; palm: number; s: -1 | 1 };
/** Where the elbow is, from the shoulder, when the wrist is at `wrist` and the hand lies along `on`: out, or out and down, both bones
 *  outside of the cut. Null: this arm doesn't get there so. */
function elbowOf({ from, upper, fore, s }: ArmOf, wrist: P3, on: P3, cut: Cut): P3 | null {
  const d = add(wrist, from, -1), l = Math.hypot(...d); if (l > (upper + fore) * 0.985) return null;
  const outside = (p: P3) => cut.edges.reduce((m, e) => Math.max(m, (p[0] - e.a[0]) * e.out[0] + (p[1] - e.a[1]) * e.out[1]), -Infinity);
  const u: P3 = [d[0] / l, d[1] / l, d[2] / l], a = (upper * upper - fore * fore + l * l) / (2 * l), h = Math.sqrt(Math.max(0, upper * upper - a * a));
  for (let turn = 0; turn < 6; turn++) {
    const c = turn * Math.PI / 12, out: P3 = [0, s * Math.cos(c), -Math.sin(c)]; if (Math.hypot(...add(out, u, -dot(out, u))) < 0.1) continue;
    const elbow = add(add(from, u, a), square(out, u), h), along = add(wrist, elbow, -1);
    if ((on[0] * along[0] + on[1] * along[1]) / fore < MOST_WRIST) continue;
    let free = true;
    for (let g = 0; free && g < 1; g += 0.1) free = outside(add(elbow, along, g)) > CLEAR * (1 - 0.5 * g) && (g < 0.4 || outside(add(from, add(elbow, from, -1), g)) > 0.02);
    if (free) return add(elbow, from, -1);
  }
  return null;
}
/** The hand laid on a cut, from their side round to the middle of their back as far as the arm goes: flat, the wrist bent round the
 *  corner. `tilt`: how far their back is bent there; `least`: no use if more than this is still to go. */
function laidOn(arm: ArmOf, cut: Cut, tilt: number, past: number, least: number): { hand: Held; way: number } | null {
  const { s } = arm; let best: { hand: Held; way: number } | null = null;
  for (const { a, b, l, out } of cut.edges) {
    const round = Math.abs(Math.atan2(s * out[1], -out[0])); if (round < Math.PI / 6) continue; // (0 faces me, a quarter is their side, a half their back)
    const run = add(b, a, -1), k = (s * run[1] * Math.cos(round) + run[0] * Math.sin(round) < 0 ? -1 : 1) / Math.hypot(...run), on: P3 = [k * run[0], k * run[1], k * run[2]];
    const n = square([out[0] * Math.cos(tilt), out[1], out[0] * Math.sin(tilt)], on), side = cross(n, on), rise = side[2] < 0 ? -1 : 1;
    for (let t = 0; t <= l; t += 0.01) {
      const at = add(add(a, run, t / l), n, PALM), left = s * (at[1] - cut.middle), way = left + Math.max(0, cut.back - at[0]); if (left < past || way >= (best?.way ?? least)) continue;
      const wrist = add(at, on, -arm.palm), elbow = elbowOf(arm, wrist, on, cut); if (!elbow) continue;
      best = { way, hand: { at, fingers: add(on, side, rise * clamp((wrist[2] - arm.from[2] - elbow[2]) / arm.fore, -0.4, 0.4)), faces: [-n[0], -n[1], -n[2]], elbow } };
    }
  }
  return best;
}

/** How `me` holds `you`, who stands `gap` ahead and faces them. The same for both, each from their own side. */
export function hugOf(me: Hugger, you: Hugger, gap: number): Hug {
  const shoulder = (d: Hugger) => d.pivotH + d.sh.up, taller = clamp((shoulder(me) - shoulder(you)) / 0.3, -1, 1);
  // the taller one bends further; both until their fronts touch
  const share = (l: number): [number, number] => [l * (1 + 0.75 * taller), l * (1 - 0.75 * taller)];
  let lo = 0, hi = room(me, you, gap, share(0)) <= APART ? 0 : MOST_LEAN / (1 + 0.75 * Math.abs(taller));
  for (let i = 0; i < 18 && hi; i++) { const l = (lo + hi) / 2; if (room(me, you, gap, share(l)) > APART) lo = l; else hi = l; }
  const [lean, yours] = share(hi);
  // the heads go past each other, each to its own right
  const head = (d: Hugger, l: number) => bent(d, l, 0, [d.trunk.head.f, 0, d.trunk.head.up]), mine = head(me, lean), other = head(you, yours), clear = me.trunk.head.r + you.trunk.head.r;
  const across = Math.sqrt(Math.max(0, clear * clear - (gap - other[0] - mine[0]) ** 2 - (other[2] - mine[2]) ** 2)), waist = (d: Hugger) => d.pivotH + d.chain[0].up;
  const side = clamp(Math.atan2(across, mine[2] + other[2] - waist(me) - waist(you)), 0, MOST_SIDE);
  const joint = (d: Hugger, l: number, s: -1 | 1) => bent(d, l, side, [d.trunk.f + d.sh.f, s * d.shHalf, shoulder(d)]), theirs = (joint(you, yours, 1)[2] + joint(you, yours, -1)[2]) / 2;
  const cuts = you.trunk.cuts.map((c) => cutOf(c.outline.map(([f, r]) => { const b = bent(you, yours, side, [f, r, c.up]); return [gap - b[0], -b[1], b[2]]; })));
  const chest = bent(you, yours, 0, [you.trunk.f, 0, waist(you) + you.chain[1].up])[2], tall = you.sh.up / 0.5;
  const hand = (s: -1 | 1): Held => {
    // the right arm goes over the other's left shoulder, the left one under their right arm
    const from = joint(me, lean, s), over = s === 1, up = over ? Math.min(theirs - 0.12 * tall, from[2]) : Math.min(theirs - 0.22 * tall, from[2] - 0.1);
    const palm = me.armLen * PALM_LEN, upper = me.armLen * UPPER, arm: ArmOf = { from, upper, fore: me.armLen - upper - palm, palm, s };
    let best: Held | null = null, least = Infinity;
    for (const [n, cut] of cuts.entries()) {
      if (Math.abs(cut.up - up) > 0.13 || cut.up > theirs - 0.05) continue;
      // (a hand is as wide as two cuts: not across the edge of what they wear)
      const edge = Math.max(0, ...[cuts[n - 1], cuts[n + 1]].map((c) => (c ? Math.abs(c.back - cut.back) - 0.03 : 0))), aside = 1.5 * Math.abs(cut.up - up) + 2 * edge;
      const laid = laidOn(arm, cut, yours * BEND_SHARE[cut.up > chest ? 2 : 1], over ? 0.04 : 0, least - aside); if (laid) { best = laid.hand; least = laid.way + aside; }
    }
    return best ?? { at: [gap, from[1], up], fingers: [0, -s, 0], faces: [-1, 0, 0], elbow: [0, s, -1] };
  };
  return { lean, side, hands: [hand(-1), hand(1)] };
}
