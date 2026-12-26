// #11075: a Soul that falls asleep on open ground lies there. The world lays it down where it stands and says only that it
// sleeps, since when, and where it stands (source/wind-down.ts); how it lies is the page's to draw. So: its hips over the
// point where the world has it, turned by an angle of its own (its id's), and only where there is room. On a road, a path,
// a flight of stairs, in water or in a doorway it stays standing, and so it does where every way of lying would put it
// through a thing, a wall or somebody else: the page never draws it at a place where the world does not have it.
import type { WindDown } from './source/wind-down.ts';

type P = readonly [number, number];
/** A flat shape something takes up at the height of a lying body, world metres: closed, or (`open`) a line; `r`: that much wider. */
export type Shape = { at: P[]; open?: true; r?: number };
/** What is around a sleeper. `within`: the faces of the floor it stands on, one of which it must lie in whole (a room, a deck);
 *  `ways`: where nobody lies (roads, paths, stairs, water); `solid`: what it may not touch. */
export type Around = { within: P[][] | null; ways: Shape[]; solid: Shape[] };
/** How a sleeper lies: from and until when (world µs), and how far (radians) it is turned from the way it faced; null: it stands. */
export type Lay = { from: number; to: number; turn: number | null };

/** Half the length from hips to head or heels, and half the width, that a lying body takes, m. */
const HALF = .8, WIDE = .3;
/** The furthest its own angle is from the way it faced (radians), and the steps in which it looks for another. */
const OWN = 1.3, STEP = Math.PI / 16;

/** A number of a Soul's own in [0, 1), the same on every page. */
export function ownShare(id: string): number { let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619); h ^= h >>> 15; h = Math.imul(h, 2246822507); return ((h ^ h >>> 13) >>> 0) / 4294967296; }

const inside = (p: P, poly: readonly P[]) => { let is = false; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) { const a = poly[i], b = poly[j]; if (a[1] > p[1] !== b[1] > p[1] && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]) is = !is; } return is; };
const toLine = (p: P, a: P, b: P) => { const dx = b[0] - a[0], dz = b[1] - a[1], l = dx * dx + dz * dz, u = l ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l)) : 0; return Math.hypot(p[0] - a[0] - u * dx, p[1] - a[1] - u * dz); };
const side = (a: P, b: P, p: P) => Math.sign((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]));
const between = (a: P, b: P, c: P, d: P) => side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0 ? 0 : Math.min(toLine(a, c, d), toLine(b, c, d), toLine(c, a, b), toLine(d, a, b));
/** How far the line a–b is from the edge of a shape. */
const toEdge = (a: P, b: P, s: readonly P[], open = false) => { if (s.length === 1) return toLine(s[0], a, b); let d = Infinity; for (let i = open ? 1 : 0; i < s.length; i++) d = Math.min(d, between(a, b, s[(i || s.length) - 1], s[i])); return d; };
const touches = (a: P, b: P, r: number, s: Shape) => (!s.open && s.at.length > 2 && inside(a, s.at)) || toEdge(a, b, s.at, s.open) < r + (s.r ?? 0);

/** The line through a body lying at `p`, head to heels, that faces `heading`. */
export const lineOf = (p: P, heading: number): [P, P] => [[p[0] - HALF * Math.cos(heading), p[1] - HALF * Math.sin(heading)], [p[0] + HALF * Math.cos(heading), p[1] + HALF * Math.sin(heading)]];
/** What a lying body takes up, for the next one that looks for room. */
export const bodyShape = (p: P, heading: number): Shape => ({ at: lineOf(p, heading), open: true, r: WIDE });

/** How far from the way it faces the body lies (radians), or null: it stays standing. Its own angle first, then the nearest free one. */
export function turnFor(id: string, p: P, heading: number, around: Around): number | null {
  if (around.ways.some((w) => touches(p, p, .1, w))) return null;
  const own = (2 * ownShare(id) - 1) * OWN;
  for (let k = 0; k < 32; k++) {
    const turn = own + (k % 2 ? 1 : -1) * Math.ceil(k / 2) * STEP, [a, b] = lineOf(p, heading + turn);
    if (around.within && !around.within.some((f) => inside(a, f) && inside(b, f) && toEdge(a, b, f) >= WIDE)) continue;
    if (!around.ways.some((s) => touches(a, b, WIDE, s)) && !around.solid.some((s) => touches(a, b, WIDE, s))) return Math.atan2(Math.sin(turn), Math.cos(turn));
  }
  return null;
}

/** The times a body slept, by its wind-down words in time order. */
export function sleepsOf(words: readonly WindDown[] | undefined): { from: number; to: number }[] {
  return (words ?? []).flatMap((w, i) => (w.word === 'asleep' ? [{ from: w.at, to: words![i + 1]?.at ?? Infinity }] : []));
}

/** Whether it lies at world time `t`: in the same moments in which its label says that it sleeps. */
export const liesAt = (lays: readonly Lay[] | undefined, t: number) => !!lays?.some((l) => l.turn !== null && l.from <= t && t < l.to);
/** How long the body takes to turn to its own angle as it goes down, and back as it gets up, µs. */
const TURNS = 900_000;
const soft = (x: number) => { const u = Math.max(0, Math.min(1, x)); return u * u * (3 - 2 * u); };
/** How far the drawing is turned from the body's facing at `t`: into the lying angle as it goes down and out of it as it gets up. */
export function layTurn(lays: readonly Lay[] | undefined, t: number): number {
  let out = 0;
  for (const l of lays ?? []) if (l.turn !== null && l.from <= t) out += l.turn * (soft((Math.min(t, l.to) - l.from) / TURNS) * (1 - soft((t - l.to) / TURNS)));
  return out;
}

/** The kinds nobody lies on, by the words of their names. */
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
    // (a rug or a mat it lies on; a rod or a plank it does not)
    const k = (n.scale ?? 1e6) / 1e6; if (y0 + size[1] * k / 1000 < y + .03 || y0 > y + .6) continue;
    const ring = (m: number) => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, z]) => put(x * m * k * size[0] / 2, z * m * k * size[2] / 2));
    // under a tree or a roof it is inside what the thing takes up: then only the thing's middle is in its way
    const whole = ring(1); solid.push({ of: n.id, shape: { at: inside(p, whole) ? ring(.3) : whole } });
  }
  out.solid = solid.filter((x) => !houses.has(x.of)).map((x) => x.shape); // the house it is in is no thing in its way: its rooms are
  return out;
}
