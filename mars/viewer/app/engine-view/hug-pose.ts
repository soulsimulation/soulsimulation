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
  /** How long its upper arm is, its forearm, its hand as far as the palm's middle, and from there to the end of the middle finger. */
  arm: [number, number, number, number];
};
export type Hugger = Dims & { trunk: Trunk };
type P3 = [number, number, number];
/** [left, right]: where the palm lies (forward, right, up of this body's point), along what its fingers run, and what it faces. */
export type Held = { at: P3; fingers: P3; faces: P3; /** which way from the shoulder the elbow is */ elbow: P3 };
export type Hug = { lean: number; side: number; hands: [Held, Held] };

/** Between two chests that touch: a finger's breadth, for the folds of what they wear. */
const APART = 0.03;
/** A palm's centre stands off what it lies on by half the hand's thickness. */
const PALM = 0.018, /** and its outer fingers lie beside its middle by */ FINGERS = 0.03, /** the middles of the fingers come this near to it: what is worn gives a little */ FOLDS = 0.008;
/** From middle to middle: how far a forearm stays off the trunk it goes round, and an arm off another arm. */
const CLEAR = 0.045, ARMS = 0.09, /** a hand, which is flat, off the other's arm */ FLAT = 0.06, /** and off the other hand beside it */ HANDS = 0.1;
/** The cosines of how far a wrist bends round a corner with ease, and at most; and how far a hand bends to lie on what is rounded, radians. */
const EASY_WRIST = 0.5, MOST_WRIST = 0.1, MOST_BEND = 0.7;
/** Shoulders further apart in height than this: both arms of the taller one go over. */
const BOTH = 0.15;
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
type Cut = { points: P3[]; edges: Edge[]; middle: number; up: number; /** how far behind them their back is */ back: number; /** its height at [0, 0], and by how much that rises ahead and to the right: a trunk that bends tilts it */ plane: P3 };
function cutOf(points: P3[]): Cut {
  const mid = (n: 0 | 1 | 2) => { const all = points.map((p) => p[n]); return (Math.min(...all) + Math.max(...all)) / 2; }, [x, middle, up] = [mid(0), mid(1), mid(2)];
  const edges = points.map((a, n): Edge => {
    const b = points[(n + 1) % points.length], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, k = (b[1] - a[1]) * (a[0] - x) - (b[0] - a[0]) * (a[1] - middle) < 0 ? -1 : 1;
    return { a, b, l, out: [k * (b[1] - a[1]) / l, -k * (b[0] - a[0]) / l] };
  }).filter((e) => e.l > 1e-4);
  const n: P3 = [0, 0, 0], mean: P3 = [0, 0, 0];
  points.forEach((a, m) => { const b = points[(m + 1) % points.length]; for (const k of [0, 1, 2] as const) { const [i, j] = [(k + 1) % 3, (k + 2) % 3]; n[k] += (a[i] - b[i]) * (a[j] + b[j]); mean[k] += a[k] / points.length; } });
  const [ahead, aside] = Math.abs(n[2]) > 1e-9 ? [-n[0] / n[2], -n[1] / n[2]] : [0, 0];
  return { points, edges, middle, up, back: Math.max(...points.map((p) => p[0])), plane: [mean[2] - ahead * mean[0] - aside * mean[1], ahead, aside] };
}
/** How far a point is off the trunk (inside: less than nothing), between the two cuts it is at the height of. */
function offTrunk(cuts: readonly Cut[], p: P3): number {
  const flat = (c: Cut) => c.edges.reduce((m, e) => Math.max(m, (p[0] - e.a[0]) * e.out[0] + (p[1] - e.a[1]) * e.out[1]), -Infinity), up = ({ plane: [u, a, b] }: Cut) => u + a * p[0] + b * p[1], n = cuts.findIndex((c) => up(c) >= p[2]);
  if (n < 0) { const top = cuts.at(-1)!; return Math.hypot(p[2] - up(top), Math.max(0, flat(top))); }
  if (!n) return flat(cuts[0]);
  const low = up(cuts[n - 1]); return mix(flat(cuts[n - 1]), flat(cuts[n]), (p[2] - low) / (up(cuts[n]) - low || 1));
}
type Line = [P3, P3];
/** What an arm keeps clear of: a line, and how far from it, and how far its hand. */
type Thing = { line: Line; r: number; hand: number };
/** How near two lines come to each other, to half a centimetre. */
function near([a, b]: Line, [c, d]: Line): number {
  const ab = add(b, a, -1), cd = add(d, c, -1), l = dot(cd, cd); let least = Infinity;
  for (let i = 0; i <= 8; i++) { const p = add(a, ab, i / 8), k = l ? clamp(dot(add(p, c, -1), cd) / l, 0, 1) : 0; least = Math.min(least, Math.hypot(...add(p, add(c, cd, k), -1))); }
  return least;
}
/** An arm: its shoulder, its lengths (Trunk.arm) and its side; over the other's shoulder, or under their arm. */
type ArmOf = { from: P3; long: Trunk['arm']; s: -1 | 1; over: boolean };
type Laid = { hand: Held; /** upper arm, forearm, hand */ lines: Line[] };
/** Which way from the line between shoulder and wrist the elbow is, radians down from straight out, the best first. */
const OVER = [-3, -2, -4, -1, -5, 0, 1, 2].map((n) => n * Math.PI / 12), UNDER = [3, 2, 4, 1, 5, 0].map((n) => n * Math.PI / 12);
/** An arm laid round the other: the palm from their side to the middle of their back at the height `up`, as far as the arm goes and the
 *  fingers still have their back under them, the wrist bent round the corner, and clear of `things`. Null: it doesn't get there. */
function laid({ from, long: [upper, fore, palm, tip], s, over }: ArmOf, cuts: readonly Cut[], up: number, [low, top]: [number, number], tilt: (up: number) => number, things: readonly Thing[]): Laid | null {
  const places: { at: P3; on: P3; n: P3; far: number }[] = [];
  for (const [i, cut] of cuts.entries()) {
    if (Math.abs(cut.up - up) > 0.16 || cut.up < low || cut.up > top) continue;
    // (a hand is as wide as two cuts: not across the edge of what they wear)
    const edge = Math.max(0, ...[cuts[i - 1], cuts[i + 1]].map((c) => (c ? Math.abs(c.back - cut.back) - 0.03 : 0))), aside = 1.5 * Math.abs(cut.up - up) + 2 * edge;
    const past = Math.max(0, tip - Math.max(...cut.points.map((q) => s * (cut.middle - q[1])))), lean = tilt(cut.up);
    for (const { a, b, l, out } of cut.edges) {
      const round = Math.abs(Math.atan2(s * out[1], -out[0])); if (round < Math.PI / 6) continue; // (0 faces me, a quarter is their side, a half their back)
      const run = add(b, a, -1), k = (s * run[1] * Math.cos(round) + run[0] * Math.sin(round) < 0 ? -1 : 1) / Math.hypot(...run), on: P3 = [k * run[0], k * run[1], k * run[2]];
      const n = square([out[0] * Math.cos(lean), out[1], out[0] * Math.sin(lean)], on);
      for (let t = Math.min(l / 2, 0.01); t <= l; t += 0.02) { const at = add(add(a, run, t / l), n, PALM), left = s * (at[1] - cut.middle); if (left >= past) places.push({ at, on, n, far: left + Math.max(0, cut.back - at[0]) + aside }); }
    }
  }
  let best: { at: P3; on: P3; n: P3; elbow: P3 } | null = null, least = Infinity;
  for (const { at, on, n, far } of places.sort((a, b) => a.far - b.far)) {
    if (far >= least) break;
    const wrist = add(at, on, -palm), d = add(wrist, from, -1), l = Math.hypot(...d); if (l > (upper + fore) * 0.985) continue;
    const u: P3 = [d[0] / l, d[1] / l, d[2] / l], a = (upper * upper - fore * fore + l * l) / (2 * l), h = Math.sqrt(Math.max(0, upper * upper - a * a)), hand: Line = [wrist, add(at, on, tip)];
    for (const [i, c] of (over ? OVER : UNDER).entries()) {
      const out: P3 = [0, s * Math.cos(c), -Math.sin(c)]; if (Math.hypot(...add(out, u, -dot(out, u))) < 0.1) continue;
      const elbow = add(add(from, u, a), square(out, u), h), along = add(wrist, elbow, -1); const wristed = dot(on, along) / fore; if (wristed < MOST_WRIST) continue;
      let cost = far + 0.01 * i + 0.6 * Math.max(0, EASY_WRIST - wristed);
      for (let g = 0; g < 1 && cost < least; g += 0.125) { cost += Math.max(0, CLEAR * (1 - 0.5 * g) - offTrunk(cuts, add(elbow, along, g))); if (g >= 0.4) cost += Math.max(0, CLEAR - offTrunk(cuts, add(from, add(elbow, from, -1), g))); }
      for (const { line, r, hand: onIt } of things) { if (cost >= least) break; for (const mine of [[from, elbow], [elbow, wrist], hand] as Line[]) cost += 4 * Math.max(0, (mine === hand ? onIt : r) - near(mine, line)); }
      if (cost < least) { least = cost; best = { at, on, n, elbow }; }
    }
  }
  if (!best) return null;
  const { at, on, n, elbow } = best, wrist = add(at, on, -palm), side = cross(n, on), rise = clamp((wrist[2] - elbow[2]) / fore, -0.4, 0.4), fingers = square(add(on, side, side[2] < 0 ? -rise : rise), n);
  // the hand bends to what it lies on, its finger tips there too (they bend inward by about as much as a palm is off, at rest), as far as the wrist goes
  const bend = (b: number) => add([0, 0, 0], add(fingers, n, Math.tan(b)), Math.cos(b)); let lo = -MOST_BEND, hi = MOST_BEND;
  // (round a corner only as far as the middles of the outer fingers still lie on it)
  const wide = cross(n, fingers), through = (b: number) => offTrunk(cuts, add(at, bend(b), tip)) < 2 * PALM || [0.35, 0.65].some((k) => [-FINGERS, FINGERS].some((w) => offTrunk(cuts, add(add(at, bend(b), k * tip), wide, w)) < FOLDS));
  for (let i = 0; i < 12; i++) { const b = (lo + hi) / 2; if (through(b) || dot(bend(b), add(wrist, elbow, -1)) / fore < EASY_WRIST / 2) lo = b; else hi = b; }
  const lies = bend((lo + hi) / 2), faces = square(n, lies);
  return { hand: { at, fingers: lies, faces: [-faces[0], -faces[1], -faces[2]], elbow: add(elbow, from, -1) }, lines: [[from, elbow], [elbow, wrist], [wrist, add(at, lies, tip)]] };
}

/** How `me` holds `you`, who stands `gap` ahead and faces them. The same for both, each from their own side. */
export function hugOf(me: Hugger, you: Hugger, gap: number): Hug {
  const shoulder = (d: Hugger) => d.pivotH + d.sh.up, taller = clamp((shoulder(me) - shoulder(you)) / 0.3, -1, 1);
  // the taller one bends further; both until their fronts touch
  const share = (l: number): [number, number] => [l * (1 + 0.75 * taller), l * (1 - 0.75 * taller)];
  // (Infinity: one of them has no front to lean against)
  const upright = room(me, you, gap, share(0)); let lo = 0, hi = upright <= APART || upright === Infinity ? 0 : MOST_LEAN / (1 + 0.75 * Math.abs(taller));
  for (let i = 0; i < 18 && hi; i++) { const l = (lo + hi) / 2; if (room(me, you, gap, share(l)) > APART) lo = l; else hi = l; }
  const [lean, yours] = share(hi);
  // the heads go past each other, each to its own right
  const head = (d: Hugger, l: number) => bent(d, l, 0, [d.trunk.head.f, 0, d.trunk.head.up]), mine = head(me, lean), other = head(you, yours), clear = me.trunk.head.r + you.trunk.head.r;
  const across = Math.sqrt(Math.max(0, clear * clear - (gap - other[0] - mine[0]) ** 2 - (other[2] - mine[2]) ** 2)), waist = (d: Hugger) => d.pivotH + d.chain[0].up;
  const side = clamp(Math.atan2(across, mine[2] + other[2] - waist(me) - waist(you)), 0, MOST_SIDE);
  // on each side one arm goes over the other's shoulder and one under the arm: the right ones over, or both of whom is much taller. One
  // after the other, each clear of those that are there already; the second body's are reckoned from where it stands
  const two = [{ d: me, o: you, lean, their: yours }, { d: you, o: me, lean: yours, their: lean }] as const, tall = shoulder(me) - shoulder(you), both = Math.abs(tall) > BOTH, upper = tall > 0 ? 0 : 1;
  const joint = (d: Hugger, l: number, s: -1 | 1) => bent(d, l, side, [d.trunk.f + d.sh.f, s * d.shHalf, shoulder(d)]), facing = (p: P3): P3 => [gap - p[0], -p[1], p[2]];
  const there: { who: 0 | 1; s: -1 | 1; laid: Laid | null }[] = [], order: [0 | 1, -1 | 1][] = both ? [[upper, 1], [upper, -1], [upper ? 0 : 1, 1], [upper ? 0 : 1, -1]] : [[0, 1], [1, 1], [0, -1]];
  for (const [who, s] of order) {
    if (there.filter((x) => x.who === 0).length === 2) break;
    const { d, o, lean: l, their } = two[who], from = joint(d, l, s), over = both ? who === upper : s === 1, theirs = (joint(o, their, 1)[2] + joint(o, their, -1)[2]) / 2, size = o.sh.up / 0.5;
    const cuts = o.trunk.cuts.map((c) => cutOf(c.outline.map(([f, r]) => facing(bent(o, their, side, [f, r, c.up]))))), waist = o.pivotH + o.chain[0].up, chest = bent(o, their, 0, [o.trunk.f, 0, waist + o.chain[1].up])[2];
    // the hands of one lie one above the other, none below the small of the back
    const low = bent(o, their, side, [o.trunk.f - 0.1, 0, waist + 0.06 * size])[2];
    const up = over ? Math.min(theirs - (s === 1 ? 0.12 : 0.24) * size, from[2]) : Math.min(theirs - (s === 1 ? 0.16 : 0.24) * size, from[2] - (s === 1 ? 0.02 : 0.1));
    const face = facing(bent(o, their, side, [o.trunk.head.f, 0, o.trunk.head.up])), arm = facing(joint(o, their, s === 1 ? -1 : 1)), things: Thing[] = [{ line: [face, face], r: o.trunk.head.r + CLEAR, hand: o.trunk.head.r + CLEAR }];
    if (over) things.push({ line: [arm, add(arm, [-0.08, 0.05 * s, -0.06])], r: ARMS, hand: FLAT });
    for (const x of there) if (x.laid) for (const [a, b] of x.laid.lines.slice(x.who === who ? 1 : 0)) things.push({ line: x.who === who ? [a, b] : [facing(a), facing(b)], r: ARMS, hand: x.who === who ? HANDS : FLAT });
    there.push({ who, s, laid: laid({ from, long: d.trunk.arm, s, over }, cuts, Math.max(low, up), [low, theirs - 0.05], (h) => their * BEND_SHARE[h > chest ? 2 : 1], things) });
  }
  const hand = (s: -1 | 1): Held => there.find((x) => x.who === 0 && x.s === s)?.laid?.hand ?? { at: [gap, s * me.shHalf, joint(me, lean, s)[2] - 0.2], fingers: [0, -s, 0], faces: [-1, 0, 0], elbow: [0, s, -1] };
  return { lean, side, hands: [hand(-1), hand(1)] };
}
