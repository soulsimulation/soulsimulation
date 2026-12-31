// #11075: a Soul that falls asleep on open ground sits down there. The world leaves it where it stands and says only that it
// sleeps, since when, and where it stands (source/wind-down.ts); how it sleeps is the page's to draw. So: it sits at the point
// where the world has it, with its head on its knees (asleep-pose.ts), facing as it faced, or, where there is no room for that,
// turned to where there is; and only where there is room. On a road, a path, a flight of stairs, in water or in a doorway it stays standing, and so it does where sitting would put it
// through a thing, a wall or somebody else: the page never draws it at a place where the world does not have it.
import { KNEELS } from '../../../../mars/viewer/app/engine-view/kneels.ts';
import { commonMove, ownActivity, ownDrawing } from '../../../../mars/viewer/app/engine-view/own-drawings.ts';
import type { WindDown } from './source/wind-down.ts';

type P = readonly [number, number];
/** A flat shape something takes up at the height of a sitting body, world metres: closed, or (`open`) a line; `r`: that much wider. */
export type Shape = { at: P[]; open?: true; r?: number };
/** A body asleep: `least`, what it takes up when others sit so close that it is that or stand. */
export type BodyShape = Shape & { least?: Shape };
/** What is around a sleeper. `within`: the faces of the floor it stands on, one of which it must sit in whole (a room, a deck);
 *  `ways`: where nobody sleeps (roads, paths, stairs, water); `solid`: what it may not touch; `bodies`: whom. */
export type Around = { within: P[][] | null; ways: Shape[]; solid: Shape[]; bodies?: BodyShape[] };
/** One sleep on the ground: from and until when (world µs), and whether there is room to sit down for it (else it stands), facing so. */
export type Rest = { from: number; to: number; sits: boolean; faces?: number };

/** What a body takes up, m: a line through its middle, from so far behind the point where it stood (`from`) to so far before it (`to`), and
 *  `round` it. SITS: asleep on the ground; SITS_DOWN: with all that its arms and legs pass through, for less than a second, as it sits
 *  down and gets up (asleep-pose.test.ts holds the drawn body to both). Both are for a figure of middle build; `roomOf` (sleeper-room.ts) has everybody's. */
export const SITS = { from: -.06, to: .09, round: .4 }, SITS_DOWN = { from: 0, to: .4, round: .57 };
type Reach = typeof SITS;
/** What a body takes up asleep, and as it sits down (sleeper-room.ts has everybody's). */
export type Room = { asleep: Reach; down: Reach };
export const MIDDLE: Room = { asleep: SITS, down: SITS_DOWN };

const inside = (p: P, poly: readonly P[]) => { let is = false; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) { const a = poly[i], b = poly[j]; if (a[1] > p[1] !== b[1] > p[1] && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]) is = !is; } return is; };
const toLine = (p: P, a: P, b: P) => { const dx = b[0] - a[0], dz = b[1] - a[1], l = dx * dx + dz * dz, u = l ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l)) : 0; return Math.hypot(p[0] - a[0] - u * dx, p[1] - a[1] - u * dz); };
const side = (a: P, b: P, p: P) => Math.sign((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]));
const between = (a: P, b: P, c: P, d: P) => side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0 ? 0 : Math.min(toLine(a, c, d), toLine(b, c, d), toLine(c, a, b), toLine(d, a, b));
/** How far the line a–b is from the edge of a shape. */
const toEdge = (a: P, b: P, s: readonly P[], open = false) => { if (s.length === 1) return toLine(s[0], a, b); let d = Infinity; for (let i = open ? 1 : 0; i < s.length; i++) d = Math.min(d, between(a, b, s[(i || s.length) - 1], s[i])); return d; };
const touches = (a: P, b: P, r: number, s: Shape) => (!s.open && s.at.length > 2 && inside(a, s.at)) || toEdge(a, b, s.at, s.open) < r + (s.r ?? 0);

const lineOf = (p: P, heading: number, w: Reach): [P, P] => { const at = (d: number): P => [p[0] + d * Math.cos(heading), p[1] + d * Math.sin(heading)]; return [at(w.from), at(w.to)]; };
/** What a sleeper takes up, for the next one that looks for room. */
export const bodyShape = (p: P, heading: number, w: Reach = SITS): BodyShape => ({ at: lineOf(p, heading, w), open: true, r: w.round, ...(w === SITS ? {} : { least: { at: lineOf(p, heading, SITS), open: true, r: SITS.round } }) });

/** Whether there is room for it there, facing so: `w` is what it takes up beside things; beside another body it is itself, asleep. */
export function roomFor(p: P, heading: number, around: Around, w: Reach = SITS_DOWN, asleep: Reach = SITS, close = false): boolean {
  const own = close ? SITS : asleep, [a, b] = lineOf(p, heading, w), [c, d] = lineOf(p, heading, own);
  if (around.within && !around.within.some((f) => inside(a, f) && inside(b, f) && toEdge(a, b, f) >= w.round)) return false;
  return ![...around.ways, ...around.solid].some((s) => touches(a, b, w.round, s)) && !around.bodies?.some((s) => touches(c, d, own.round, close && s.least || s));
}

/** Eight ways to face, the nearest to how it stands first. */
const TURNS = [0, 1, -1, 2, -2, 3, -3, 4].map((k) => k * Math.PI / 4);
/** How it faces to sit down where it stands; null: it has no room, whichever way. First come the ways in which it touches nothing even as it sits down, last those
 *  in which its feet come close to another sleeper's; never to a wall or a thing. */
export function facesFor(p: P, heading: number, around: Around, room: Room = MIDDLE): number | null {
  if (around.ways.some((s) => touches(p, p, .1, s))) return null;
  for (const [w, close] of [[room.down, false], [room.asleep, false], [room.asleep, true]] as const) for (const by of TURNS) if (roomFor(p, heading + by, around, w, room.asleep, close)) return heading + by;
  return null;
}

/** The times a body slept, by its wind-down words in time order. */
export function sleepsOf(words: readonly WindDown[] | undefined): { from: number; to: number }[] {
  return (words ?? []).flatMap((w, i) => (w.word === 'asleep' ? [{ from: w.at, to: words![i + 1]?.at ?? Infinity }] : []));
}

/** How long it is drawn getting up as it wakes, µs: GroundSit_Exit's own time (clip-library.ts). Whoever slept less has not sat down. */
const UP_US = 1_700_000, DOWN_US = 1_200_000;
/** #11275: how long it is drawn sitting down on the ground, µs: GroundSit_Enter's own time (clip-library.ts). */
const SITS_US = 2_000_000;
/** How it turns for its sleeps: to where there is room as it sits down, and as it stands up back to how the world has it then (takes.ts `Turn`). `heading`: how the world has it at a time. */
export function turnsFor(rests: readonly Rest[], heading: (t: number) => number): { at: number; from: number; to: number }[] {
  return rests.flatMap((r) => { const h = heading(r.from), f = r.faces; if (!r.sits || f === undefined || f === h) return [];
    const up = r.to - r.from >= DOWN_US ? r.to + UP_US - 600_000 : r.to; return [{ at: r.from, from: h, to: f }, ...(r.to < Infinity ? [{ at: up, from: f, to: heading(up) }] : [])]; });
}
/** What a sleeper does at world time `t`: it sleeps in the same moments in which its label says so, then it gets up; null: neither. */
export function restAt(rests: readonly Rest[] | undefined, t: number): 'sleep' | 'get-up' | null {
  const r = rests?.filter((x) => x.sits && x.from <= t).at(-1); if (!r) return null;
  return t < r.to ? 'sleep' : t < r.to + UP_US && r.to - r.from >= DOWN_US ? 'get-up' : null;
}

/** #11275: how a body has itself on the ground, from when on, in time order: its own posture (the state `posture` of its entry) while it is in no
 *  slot, by the activity it is drawn with; null: it stands. */
export type OnGround = { at: number; as: string | null };
/** The postures every world has, by the activity each is drawn with (#11290: it lies there too; it kneels: kneels.ts). */
const COMMON: Readonly<Record<string, string>> = { sit: 'sit-ground', lie: 'lie-ground', kneel: KNEELS };
/** That posture in the words of a body's record: one that every world has, or one that a definition has drawn itself: its posture then has the
 *  name of a movement that goes on in a loop, of its own (`kind`: the body's) or, by the full name, of any other. Null: it stands, or nobody has said how it looks. */
export function groundPosture(slot: number | null, posture: unknown, kind = ''): string | null {
  if (slot !== null || typeof posture !== 'string') return null;
  const own = ownActivity(posture) ?? ownActivity(`${kind}/${posture}`); if (own && ownDrawing(own)!.loop) return own;
  const word = commonMove(posture); return word !== null && Object.hasOwn(COMMON, word) ? COMMON[word] : null;
}
/** The postures that have a drawing of the way down into them and of the way up again; the others are gone into and left as they are drawn. */
const WAYS: Readonly<Record<string, readonly [down: string, up: string]>> = { 'sit-ground': ['get-down', 'get-up'], 'lie-ground': ['lay-down', 'lay-up'] };
/** Whether it is down on the ground then, on its way there or up from it: how one wakes there is told by that, else by `restAt`. */
export const downThere = (activity: string) => Object.entries(WAYS).some(([as, ways]) => as === activity || ways.includes(activity));
/** How it is on the ground at world time `t`; for as long as it takes, that it sits or lies down there or gets up from it. */
export function groundAt(on: readonly OnGround[] | undefined, t: number): string | null {
  let k = (on?.length ?? 0) - 1; while (k >= 0 && on![k].at > t) k--;
  if (k < 0) return null;
  const now = on![k], was = on![k - 1], down = WAYS[now.as ?? ''], up = WAYS[was?.as ?? ''];
  if (down) return was && !up && t < now.at + SITS_US ? down[0] : now.as;
  return up && now.at - was.at >= DOWN_US && t < now.at + UP_US ? up[1] : now.as;
}

/** The kinds nobody sleeps on, by the words of their names. */
const WAY = /(^|[:_])(road|street|track|railway|rail|footpath|path|lane|bridge|pier|stairs?|steps|ladder|ramp|channel|crossing|runway)([_@]|$)/, DOOR = /(^|[:_])(door|gate|doorway)([_@]|$)/, FENCE = /(^|[:_])(fence|hedge|wall)([_@]|$)/;
/** Records that are no things: the ground, places, rooms and zones. */
const NOTHING = /:(ground|place|room|zone|world)(@|$)/;

export type NearNode = { id: string; kind: string; parent: string | null; outline?: number[][]; line?: number[][]; lineWidth?: number; surfaces?: unknown; solids?: number[][]; waterLevel?: number; scale?: number };
type Mat = { p: [number, number, number]; q: [number, number, number, number] };
const FAR = 9, box = (s: readonly P[], p: P, r: number) => { let a = Infinity, b = -Infinity, c = Infinity, d = -Infinity; for (const [x, z] of s) { a = Math.min(a, x); b = Math.max(b, x); c = Math.min(c, z); d = Math.max(d, z); } return p[0] > a - r && p[0] < b + r && p[1] > c - r && p[1] < d + r; };

/** A thing one could sit in the way of: where it is, and how far it reaches from there, m. `solids`: it has floors of its own (records under it), or stands spread over an outline (an orchard):
 *  then it is where they are and where its walls and posts are (`[x, z, half width, half depth, yaw mdeg, from, to]`, mm in its frame), and not
 *  its kind's usual box round its record: a deck, a lawn or a plaza often has its record in the middle of the world and its floor elsewhere. */
type NearThing = { n: NearNode; f: Mat; size: readonly number[] | undefined; faces: [number, number[][]][] | null; solids: readonly number[][] | null; far: number };
/** All such things of the world, in one pass, for all who look for room at that moment: what one at a place needs to look at. */
export function thingsOf(nodes: Iterable<NearNode>, world: (n: NearNode) => Mat | null, bounds: (n: NearNode) => readonly number[] | undefined): (p: P) => NearThing[] {
  const wide: NearThing[] = [], cells = new Map<string, NearThing[]>(), cell = (x: number, z: number) => `${Math.floor(x / FAR)} ${Math.floor(z / FAR)}`;
  const kinds = new Map<string, { size: readonly number[] | undefined; none: boolean }>(), all = [...nodes], floored = new Set<string | null>();
  for (const n of all) if (Array.isArray(n.surfaces) && n.surfaces.length) floored.add(n.parent);
  for (const n of all) {
    let kind = kinds.get(n.kind); if (!kind) kinds.set(n.kind, kind = { size: bounds(n), none: NOTHING.test(n.kind) });
    const size = kind.size, faces = Array.isArray(n.surfaces) ? n.surfaces as [number, number[][]][] : null, solids = floored.has(n.id) || n.outline && n.solids?.length ? n.solids ?? [] : null;
    if (!size && !faces && !solids && !n.line && !n.outline || kind.none && !faces) continue;
    const f = world(n); if (!f) continue;
    let far = size ? Math.hypot(size[0], size[2]) * (n.scale ?? 1e6) / 2e9 : 0;
    for (const ring of [...faces?.map((x) => x[1]) ?? [], n.line ?? [], n.outline ?? []]) for (const [x, z] of ring) far = Math.max(far, Math.hypot(x, z) / 1000);
    for (const [x, z, w, d] of solids ?? []) far = Math.max(far, (Math.hypot(x, z) + Math.hypot(w, d)) / 1000);
    far += (n.lineWidth ?? 0) / 2000; const thing = { n, f, size, faces, solids, far }, key = cell(f.p[0] / 1e6, f.p[2] / 1e6), there = far > FAR ? wide : cells.get(key);
    if (there) there.push(thing); else cells.set(key, [thing]);
  }
  // (one that reaches no further than a cell is met from two cells away at the most)
  return ([x, z]) => { const out = [...wide]; for (let i = -2; i <= 2; i++) for (let j = -2; j <= 2; j++) out.push(...cells.get(cell(x + i * FAR, z + j * FAR)) ?? []); return out; };
}

/** What is around a body that stands at `at` (world metres), by the world's own records. `skip`: is it a body, or in one's hands. */
export function aroundOf(at: readonly [number, number, number], things: (p: P) => readonly NearThing[], node: (id: string | null) => NearNode | undefined, skip: (n: NearNode) => boolean): Around {
  const p: P = [at[0], at[2]], y = at[1], out: Around = { within: null, ways: [], solid: [] }, houses = new Set<string | null>(), solid: { of: string; shape: Shape }[] = [];
  for (const { n, f, size, faces, solids, far } of things(p)) {
    if (Math.hypot(f.p[0] / 1e6 - p[0], f.p[2] / 1e6 - p[1]) > FAR + far || skip(n)) continue;
    const yaw = 2 * Math.atan2(f.q[2], f.q[0]), c = Math.cos(yaw), s = Math.sin(yaw), x0 = f.p[0] / 1e6, y0 = f.p[1] / 1e6, z0 = f.p[2] / 1e6;
    const on = n.outline && y0 < y ? y : y0; // (what is laid on an outline stands on the ground there, whatever height its record says)
    const clear = (low: number, high: number) => high < y + .03 || low > y + 1; // (a rug or a mat it sits on, not a rod or a plank; what hangs over its head is not in its way)
    const put = (x: number, z: number): P => [x0 + (x * c + z * s) / 1000, z0 + (z * c - x * s) / 1000];
    if (faces) {
      const up = node(n.parent), way = WAY.test(up?.kind ?? n.kind);
      for (const [high, ring] of faces) {
        const top = y0 + high / 1000, level = Math.abs(top - y) <= .35; if (!level && clear(top, top)) continue;
        const at2 = ring.map(([x, z]) => put(x, z)); if (!box(at2, p, 2)) continue;
        if (way) { if (level) out.ways.push({ at: at2 }); continue; }
        if (!level || !inside(p, at2)) { if (!clear(top, top)) solid.push({ of: up?.id ?? n.id, shape: { at: at2 } }); } // the edge of a floor it is not on
        else if (!up?.outline || high >= 100) { (out.within ??= []).push(at2); for (let h = up, d = 0; h && d < 32; h = node(h.parent), d++) houses.add(h.id); }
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
    if (solids) {
      for (const [x, z, w, d, turn, low, high, , fixed] of solids) {
        const foot = fixed ? y0 : on; if (clear(foot + low / 1000, foot + high / 1000)) continue;
        const a = turn * Math.PI / 180_000, u = Math.cos(a), v = Math.sin(a), at2 = [[-w, -d], [w, -d], [w, d], [-w, d]].map(([i, j]) => put(x + i * u + j * v, z + j * u - i * v));
        if (box(at2, p, 2)) solid.push({ of: '', shape: { at: at2 } }); // (its walls, posts and stairs stand in the way inside it too)
      }
      continue;
    }
    if (!size) continue;
    if (DOOR.test(n.kind)) { out.ways.push({ at: [[x0, z0]], r: Math.max(1, size[0] / 1000) }); continue; }
    const k = (n.scale ?? 1e6) / 1e6; if (clear(on, on + size[1] * k / 1000)) continue;
    if (n.outline) { const o = n.outline.map(([x, z]) => put(x, z)); if (box(o, p, 2) && !inside(p, o)) solid.push({ of: n.id, shape: { at: o } }); continue; } // (plants on an outline: one may stand among them)
    const ring = (m: number) => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, z]) => put(x * m * k * size[0] / 2, z * m * k * size[2] / 2));
    // under a tree or a roof it is inside what the thing takes up: then only the thing's middle is in its way
    const whole = ring(1); solid.push({ of: n.id, shape: { at: inside(p, whole) ? ring(.3) : whole } });
  }
  out.solid = solid.filter((x) => !houses.has(x.of)).map((x) => x.shape); // the house it is in is no thing in its way: its rooms are
  return out;
}
