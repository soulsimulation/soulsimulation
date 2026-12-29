// #6812: where the world moves a thing's seats round a ring (a ride's seats on their own courses, N14), the page draws
// the thing's turning part at the angle the world's seats give, not by its own clock. The live bridge (bridge.ts
// `seatTurn`) answers, for a drawn thing, the turn of its seats at a world time; the live view (LiveWorld) hands it to
// the thing's object each frame (WorldEntityLayer.seatTurn), and its spin (gen-mesh/motion.ts `animate`) uses it.
// Read from the seats' declared points and their courses only: no kind is named here.

export type Axis = 'x' | 'y' | 'z';
/** A turn about one of the thing's own axes, radians, right-handed about the positive axis (three.js rotation). */
export type SeatTurn = { axis: Axis; angle: number };
type V3 = readonly [number, number, number];

const sub = (a: V3, b: V3): [number, number, number] => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a: V3, b: V3): [number, number, number] => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const AXES: Axis[] = ['x', 'y', 'z'];

/** The turn that takes a ring of seats from their declared points (`rests`, the thing's frame) to where their courses
 *  have them now (`now`, the same order and frame): about the ring's centre, about the axis its plane is square to.
 *  Null when the seats make no ring (fewer than three, or all in a line), the ring is not square to one of the thing's
 *  axes, or a seat has left the ring's plane. */
export function ringTurn(rests: readonly V3[], now: readonly V3[]): SeatTurn | null {
  if (rests.length < 3 || now.length !== rests.length) return null;
  const hub = [0, 1, 2].map((i) => rests.reduce((s, p) => s + p[i], 0) / rests.length) as unknown as V3;
  let normal: [number, number, number] = [0, 0, 0];
  for (let i = 0; i < rests.length; i++) {
    const c = cross(sub(rests[i], hub), sub(rests[(i + 1) % rests.length], hub));
    // every pair turns the same way round a ring: summed, the normal of its plane
    normal = [normal[0] + c[0], normal[1] + c[1], normal[2] + c[2]];
  }
  const size = Math.hypot(...normal);
  if (!(size > 0)) return null;
  const k = normal.map((v) => Math.abs(v) / size), i = k.indexOf(Math.max(...k));
  if (k[i] < 0.99) return null;
  const axis: V3 = [i === 0 ? 1 : 0, i === 1 ? 1 : 0, i === 2 ? 1 : 0];
  // the mean of each seat's turn (sines and cosines summed, so a ring passing half a turn does not average to nothing)
  let s = 0, c = 0;
  for (let j = 0; j < rests.length; j++) {
    const a = sub(rests[j], hub), b = sub(now[j], hub);
    if (Math.abs(dot(b, axis) - dot(a, axis)) > 0.05 * Math.max(Math.hypot(...a), 1)) return null;
    const ap: V3 = [a[0] * (1 - axis[0]), a[1] * (1 - axis[1]), a[2] * (1 - axis[2])], bp: V3 = [b[0] * (1 - axis[0]), b[1] * (1 - axis[1]), b[2] * (1 - axis[2])];
    const ra = Math.hypot(...ap), rb = Math.hypot(...bp);
    if (!(ra > 0) || !(rb > 0)) return null;
    s += dot(cross(ap, bp), axis) / (ra * rb); c += dot(ap, bp) / (ra * rb);
  }
  return { axis: AXES[i], angle: Math.atan2(s, c) };
}

/** `seats_mm`: where the seats stand, in the build's copy of an entry, which has no `slots` (vite.config.ts `pageRide`). */
type RideEntry = { ride?: { ground?: unknown; returns?: unknown; stops?: unknown; seats?: unknown; seats_mm?: unknown }; points?: Record<string, { at_mm?: unknown }>; slots?: Record<string, { at_mm?: unknown }>;
  geometry?: { parts?: unknown }; looks?: { model?: unknown; table?: unknown; shape?: unknown } };
/** #11025: the parts of a ride, drawn from its entry's own shape, that go round with its seats: those its looks table turns about the
 *  axis of the ring its seats stand in, or the kit's `wheel` in that ring's middle. The table can turn a part once, from one state to the other; the seats go all the way,
 *  so the parts are drawn where the seats are (gen-mesh/motion.ts, `components.spin`). `role`: the one that turns about its
 *  middle. `hung`: others hang from it and stay upright, each with its rider in it. `parts`: all of them. */
export function turningParts(e: RideEntry | null): { axis: Axis; role: string; hung: boolean; parts: ReadonlySet<string> } | null {
  const shapes = (e?.looks?.shape as { shapes?: unknown } | undefined)?.shapes, table = e?.looks?.table;
  if (!e?.ride || !Array.isArray(shapes) || (Array.isArray(e.geometry?.parts) && e.geometry.parts.length)) return null;
  // as the engine has it (courses/rides.rs seat_runs): seats go round only between two stops of their own, and not there and back
  if (e.ride.returns === true || new Set(Array.isArray(e.ride.stops) ? e.ride.stops : []).size < 2) return null;
  const at = (Array.isArray(e.ride.seats_mm) ? e.ride.seats_mm : (Array.isArray(e.ride.seats) ? e.ride.seats : []).map((s) => e.slots?.[String(s)]?.at_mm)).filter(Array.isArray) as [number, number, number][];
  const axis = ringTurn(at, at)?.axis;
  if (!axis) return null;
  const turned = new Set<string>((Array.isArray(table) ? table : []).filter((r) => r?.do === 'rotate' && r.axis === axis && typeof r.part === 'string').map((r) => r.part));
  const pivots = (role: string) => new Set(shapes.filter((x) => x?.role === role && x.pivot).map((x) => String(x.pivot))).size;
  // the ring's own part turns about the ring's middle: a gate at its edge that opens on a hinge does not
  const k = AXES.indexOf(axis), hub = [0, 1, 2].map((i) => at.reduce((n, p) => n + p[i], 0) / at.length), flat = (p: readonly number[]) => Math.hypot(...[0, 1, 2].filter((i) => i !== k).map((i) => p[i] - hub[i]));
  const near = Math.min(...at.map(flat)) / 2;
  const role = [...turned, WHEEL].find((r) => pivots(r) === 1 && flat(shapes.find((x) => x?.role === r && x.pivot)!.pivot) < near);
  if (!role) return null;
  const hung = axis === 'z' && pivots(HUNG) > 1; // motion.ts hangs them so whatever the table says
  return { axis, role, hung, parts: new Set([role, ...(hung ? [HUNG] : [])]) };
}
/** The kit's role for what turns about its own pivot: round the ring's middle that is with the seats, also where no row of the table says so. */
const WHEEL = 'wheel';
/** The kit's role for what hangs from a turning part, each at a point of its own (gen-mesh/motion.ts `hangsOf`). */
const HUNG = 'gondola';

/** What a kind's entry says of its ride that this page asks (`ride`, docs/soul-actions/entry-format.md); `apart`: how far its two
 *  furthest stops are from each other, mm. */
export type RideFacts = { ground?: unknown; returns?: unknown; apart: number; hung?: true };
/** That, read from an entry; null when it has no ride. */
export function rideFacts(e: RideEntry | null): RideFacts | null {
  if (!e?.ride) return null;
  const at = (Array.isArray(e.ride.stops) ? e.ride.stops : []).map((s) => e.points?.[String(s)]?.at_mm).filter(Array.isArray) as [number, number, number][];
  return { ground: e.ride.ground, returns: e.ride.returns, apart: Math.max(0, ...at.flatMap((a) => at.map((b) => Math.hypot(...sub(a, b))))), ...(turningParts(e)?.hung ? { hung: true as const } : {}) };
}
/** How far apart the heights of a ring's seats may be, mm, for it to lie level. */
const LEVEL_MM = 1000;
/** How far apart the stops of a ride there and back may be, mm, for its riders to be in the thing all the way: a cab is no wider.
 *  Not the thing's own box, which an entry makes as long as its line (its stops lie in it). */
const CAB_MM = 5000;
/** #10093: whether the page draws a car under each rider of a ride whose seats the world moves: only where what the thing
 *  itself draws at the seat can't have them in it. That is a ride through the air (its cabins leave the station the thing was
 *  built with) and a ring that turns over (its riders would tip out), unless they sit in what hangs from it (`hung`; of the
 *  world's own things LiveWorld leaves those out), and one that goes there and back between stops further apart than a cab is wide, for only its seats go (a tram). On
 *  level ground, from side to side of a cab or round a level ring, the rider sits in or on the thing: an engine, a wooden horse.
 *  `heights`: the seats' declared heights, mm. A ride whose entry the page does not have gets the car. */
export const needsCar = (ride: RideFacts | null, heights: readonly number[]): boolean =>
  !ride?.hung && (ride?.ground !== 'level' || (ride.returns === true ? ride.apart > CAB_MM : Math.max(...heights) - Math.min(...heights) > LEVEL_MM));

let source: { at: (entity: string, t: number) => SeatTurn | null; entities: () => readonly string[] } | null = null;
/** The live bridge registers its answer (null when it stops). */
export function setSeatTurns(s: typeof source): void { source = s; }
/** The drawn things whose seats the world moves round a ring (their page entity ids). */
export function seatTurnEntities(): readonly string[] { return source?.entities() ?? []; }
/** #11025: a past window has its own (history.ts): the live copy knows only the last minutes, and gives its oldest for all before them. */
let past: ((entity: string, t: number) => SeatTurn | null) | null = null;
export function setPastTurns(p: typeof past): void { past = p; }
/** The turn of thing `entity`'s seats at world time `t` (µs); null when the world moves none of its seats. */
export function seatTurnAt(entity: string, t: number): SeatTurn | null { return past?.(entity, t) ?? source?.at(entity, t) ?? null; }
