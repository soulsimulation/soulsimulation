// #11075: a Soul that falls asleep on open ground sits down there. The world leaves it where it stands and says only that it
// sleeps, since when, and where it stands (source/wind-down.ts); how it sleeps is the page's to draw. So: it sits at the point
// where the world has it, facing as it faced, with its head on its knees (asleep-pose.ts), and only where there is room. On a
// road, a path, a flight of stairs, in water or in a doorway it stays standing, and so it does where sitting would put it
// through a thing, a wall or somebody else: the page never draws it at a place where the world does not have it.
import type { WindDown } from './source/wind-down.ts';

type P = readonly [number, number];
/** A flat shape something takes up at the height of a sitting body, world metres: closed, or (`open`) a line; `r`: that much wider. */
export type Shape = { at: P[]; open?: true; r?: number };
/** What is around a sleeper. `within`: the faces of the floor it stands on, one of which it must sit in whole (a room, a deck);
 *  `ways`: where nobody sleeps (roads, paths, stairs, water); `solid`: what it may not touch. */
export type Around = { within: P[][] | null; ways: Shape[]; solid: Shape[] };
/** One sleep on the ground: from and until when (world µs), and whether there is room to sit down for it; else it stands. */
export type Rest = { from: number; to: number; sits: boolean };

/** What a body takes up that sits down, sleeps so and gets up again, m: how far behind the point where it stood and before it the
 *  middle of it goes, and how far it reaches round that (asleep-pose.test.ts holds the drawn body to it). */
const BACK = 0, AHEAD = .4, ROUND = .57;

const inside = (p: P, poly: readonly P[]) => { let is = false; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) { const a = poly[i], b = poly[j]; if (a[1] > p[1] !== b[1] > p[1] && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]) is = !is; } return is; };
const toLine = (p: P, a: P, b: P) => { const dx = b[0] - a[0], dz = b[1] - a[1], l = dx * dx + dz * dz, u = l ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l)) : 0; return Math.hypot(p[0] - a[0] - u * dx, p[1] - a[1] - u * dz); };
const side = (a: P, b: P, p: P) => Math.sign((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]));
const between = (a: P, b: P, c: P, d: P) => side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0 ? 0 : Math.min(toLine(a, c, d), toLine(b, c, d), toLine(c, a, b), toLine(d, a, b));
/** How far the line a–b is from the edge of a shape. */
const toEdge = (a: P, b: P, s: readonly P[], open = false) => { if (s.length === 1) return toLine(s[0], a, b); let d = Infinity; for (let i = open ? 1 : 0; i < s.length; i++) d = Math.min(d, between(a, b, s[(i || s.length) - 1], s[i])); return d; };
const touches = (a: P, b: P, r: number, s: Shape) => (!s.open && s.at.length > 2 && inside(a, s.at)) || toEdge(a, b, s.at, s.open) < r + (s.r ?? 0);

/** The line through the middle of a body that sits asleep at `p`, facing `heading`: it reaches ROUND beyond it all round. */
export const lineOf = (p: P, heading: number): [P, P] => { const at = (d: number): P => [p[0] + d * Math.cos(heading), p[1] + d * Math.sin(heading)]; return [at(-BACK), at(AHEAD)]; };
/** What it takes up, for the next one that looks for room. */
export const bodyShape = (p: P, heading: number): Shape => ({ at: lineOf(p, heading), open: true, r: ROUND });

/** Whether there is room for it to sit down where it stands. */
export function roomFor(p: P, heading: number, around: Around): boolean {
  if (around.ways.some((w) => touches(p, p, .1, w))) return false;
  const [a, b] = lineOf(p, heading);
  if (around.within && !around.within.some((f) => inside(a, f) && inside(b, f) && toEdge(a, b, f) >= ROUND)) return false;
  return ![...around.ways, ...around.solid].some((s) => touches(a, b, ROUND, s));
}

/** The times a body slept, by its wind-down words in time order. */
export function sleepsOf(words: readonly WindDown[] | undefined): { from: number; to: number }[] {
  return (words ?? []).flatMap((w, i) => (w.word === 'asleep' ? [{ from: w.at, to: words![i + 1]?.at ?? Infinity }] : []));
}

/** How long it is drawn getting up as it wakes, µs: GroundSit_Exit's own time (clip-library.ts). Whoever slept less has not sat down. */
const UP_US = 1_700_000, DOWN_US = 1_200_000;
/** What a sleeper does at world time `t`: it sleeps in the same moments in which its label says so, then it gets up; null: neither. */
export function restAt(rests: readonly Rest[] | undefined, t: number): 'sleep' | 'get-up' | null {
  const r = rests?.filter((x) => x.sits && x.from <= t).at(-1); if (!r) return null;
  return t < r.to ? 'sleep' : t < r.to + UP_US && r.to - r.from >= DOWN_US ? 'get-up' : null;
}

/** The kinds nobody sleeps on, by the words of their names. */
const WAY = /(^|[:_])(road|street|track|railway|rail|footpath|path|lane|bridge|pier|stairs?|steps|ladder|ramp|channel|crossing|runway)([_@]|$)/, DOOR = /(^|[:_])(door|gate|doorway)([_@]|$)/, FENCE = /(^|[:_])(fence|hedge|wall)([_@]|$)/;
/** Records that are no things: the ground, places, rooms and zones. */
const NOTHING = /:(ground|place|room|zone|world)(@|$)/;

export type NearNode = { id: string; kind: string; parent: string | null; outline?: number[][]; line?: number[][]; lineWidth?: number; surfaces?: unknown; waterLevel?: number; scale?: number };
type Mat = { p: [number, number, number]; q: [number, number, number, number] };
const FAR = 9, box = (s: readonly P[], p: P, r: number) => { let a = Infinity, b = -Infinity, c = Infinity, d = -Infinity; for (const [x, z] of s) { a = Math.min(a, x); b = Math.max(b, x); c = Math.min(c, z); d = Math.max(d, z); } return p[0] > a - r && p[0] < b + r && p[1] > c - r && p[1] < d + r; };

/** What is around a body that stands at `at` (world metres), by the world's own records. `bodies`: is it a body, or in one's hands. */
export function aroundOf(at: readonly [number, number, number], nodes: Iterable<NearNode>, node: (id: string | null) => NearNode | undefined, world: (id: string) => Mat | null, bounds: (n: NearNode) => readonly number[] | undefined, skip: (n: NearNode) => boolean): Around {
  const p: P = [at[0], at[2]], y = at[1], out: Around = { within: null, ways: [], solid: [] }, houses = new Set<string | null>(), solid: { of: string; shape: Shape }[] = [];
  for (const n of nodes) {
    if (skip(n)) continue;
    const size = bounds(n), faces = Array.isArray(n.surfaces) ? n.surfaces as [number, number[][]][] : null;
    if (!size && !faces && !n.line && !n.outline || NOTHING.test(n.kind) && !faces) continue;
    const f = world(n.id); if (!f) continue;
    const yaw = 2 * Math.atan2(f.q[2], f.q[0]), c = Math.cos(yaw), s = Math.sin(yaw), x0 = f.p[0] / 1e6, y0 = f.p[1] / 1e6, z0 = f.p[2] / 1e6;
    if (size && !faces && Math.hypot(x0 - p[0], z0 - p[1]) > FAR + Math.hypot(size[0], size[2]) * (n.scale ?? 1e6) / 2e9) continue;
    const put = (x: number, z: number): P => [x0 + (x * c + z * s) / 1000, z0 + (z * c - x * s) / 1000];
    if (faces) {
      const up = node(n.parent), way = WAY.test(up?.kind ?? n.kind);
      for (const [high, ring] of faces) {
        const top = y0 + high / 1000; if (Math.abs(top - y) > .35) continue;
        const at2 = ring.map(([x, z]) => put(x, z)); if (!box(at2, p, 2)) continue;
        if (way) out.ways.push({ at: at2 }); else if ((!up?.outline || high >= 100) && inside(p, at2)) { (out.within ??= []).push(at2); for (let h = up, d = 0; h && d < 32; h = node(h.parent), d++) houses.add(h.id); }
      }
      continue;
    }
    if (n.waterLevel !== undefined || WAY.test(n.kind)) {
      if (n.outline) { const o = n.outline.map(([x, z]) => put(x, z)); if (box(o, p, 2)) out.ways.push({ at: o }); }
      else if (n.line && n.lineWidth) { const l = n.line.map(([x, z]) => put(x, z)), r = n.lineWidth / 2000; if (box(l, p, r + 2)) out.ways.push({ at: l, open: true, r }); }
      else if (size) out.ways.push({ at: [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, z]) => put(x * size[0] / 2, z * size[2] / 2)) });
      continue;
    }
    if (n.line) { if (FENCE.test(n.kind)) { const l = n.line.map(([x, z]) => put(x, z)); if (box(l, p, 2)) solid.push({ of: n.id, shape: { at: l, open: true, r: .15 } }); } continue; }
    if (!size) continue;
    if (DOOR.test(n.kind)) { out.ways.push({ at: [[x0, z0]], r: Math.max(1, size[0] / 1000) }); continue; }
    // (a rug or a mat it sits on, not a rod or a plank; what hangs over its head is not in its way)
    const k = (n.scale ?? 1e6) / 1e6; if (y0 + size[1] * k / 1000 < y + .03 || y0 > y + 1) continue;
    const ring = (m: number) => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, z]) => put(x * m * k * size[0] / 2, z * m * k * size[2] / 2));
    // under a tree or a roof it is inside what the thing takes up: then only the thing's middle is in its way
    const whole = ring(1); solid.push({ of: n.id, shape: { at: inside(p, whole) ? ring(.3) : whole } });
  }
  out.solid = solid.filter((x) => !houses.has(x.of)).map((x) => x.shape); // the house it is in is no thing in its way: its rooms are
  return out;
}
