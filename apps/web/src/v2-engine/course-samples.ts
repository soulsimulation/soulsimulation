// K4 (0.135): where a thing on a course (a balloon, field 80, #3603) is, worked out where the readers run. The stream and
// history workers hold the replica, so they call its `courseAt` and post the places with each part or bundle; the page
// never loads the replica itself. The bridge (bridge.ts) reads a node's place at any time between two posted places.

/** How far apart the posted places are, world µs: a tenth of a second, two of the take's ticks. */
export const COURSE_STEP_US = 100_000;

/** The replica's `courseAt`: `[x, y, z, vx, vy, vz]` µm and µm a second in the node's parent's frame at world time `t`
 *  µs, and of a course that says its headings (a thing driven over the ground, #4932) the yaw it is turned to there about
 *  +y, millidegrees; throws by name. */
export type CourseAt = (field: Uint8Array, t: bigint) => ArrayLike<bigint>;

/** Places by node id, flat `[t µs, x, y, z µm, ...]`, in time order; a seat that moves with its cabin (N14) by
 *  [`seatKey`]. */
export type CoursePlaces = Record<string, number[]>;

/** #11025: how many steps on a seat that stands is asked for next: a ride's seats stand for minutes at each stop, and go on to another
 *  place for longer than this (2 s), so one that stands at the same place at both ends stood between them. */
const STILL_STEPS = 20;

/** At most this many places a node, the newest (an hour at COURSE_STEP_US). A generation's first part runs from world
 *  time 0 to now (live bench-eden, 24 Nov: from 0 to 1.8e15 µs): stepping all of it pushed past the largest array and
 *  the part was never shown, so the page said "Catching up" for good. */
export const COURSE_MAX_PLACES = 36_000;

/** The places of every node with a course from `from` to `to` (world µs, both ends), `step` apart, the newest
 *  COURSE_MAX_PLACES of them. A node whose course the replica refuses is left out (the page then draws it where it was
 *  placed). */
/** N14: the key of slot `slot`'s places of node `id` (a ride's seat that moves with its cabin). */
export const seatKey = (id: string, slot: number) => `${id}#${slot}`;

/** #4932: the key of the ways node `id` faces on its course, each as `[t µs, sin, cos, 0]` of its yaw in millionths, so
 *  that a way between two is read as a place between two is ([`facingAt`]). #11118: of a seat (`id` its [`seatKey`]) that says its
 *  headings too: how far it has turned since its declared place, in its thing's frame. */
export const facingKey = (id: string) => `${id}#facing`;

/** #4932: a record's course field (80) as a node keeps it: `turns` when it says its headings; nothing for an empty one, of
 *  a thing whose way has ended and that stands where it was put down. */
export function courseOf(field: unknown, encode: (v: unknown) => Uint8Array): { course?: Uint8Array; turns?: true } {
  if (field instanceof Map && !field.size) return {};
  return { course: encode(field), ...(field instanceof Map && field.has(6) ? { turns: true } : {}) };
}

export function coursePlaces(courseAt: CourseAt, nodes: Iterable<{ id: string; course?: Uint8Array; seats?: Record<number, Uint8Array> }>, from: number, to: number,
  step = COURSE_STEP_US): CoursePlaces {
  const out: CoursePlaces = {};
  if (!(to >= from) || !Number.isFinite(from) || !Number.isFinite(to) || !(step > 0)) return out;
  const times: number[] = [];
  for (let t = Math.max(Math.floor(from / step), Math.ceil(to / step) - COURSE_MAX_PLACES) * step; t < to; t += step) times.push(t);
  times.push(to);
  const one = (key: string, course: Uint8Array, facing?: string, stands = false) => {
    const read = (i: number) => { try { return courseAt(course, BigInt(Math.floor(times[i]))); } catch { return null; } };
    // a course the replica refuses is not moved; one that began within the span has its places from there on
    let first = times.length - 1;
    if (!read(first)) return;
    if (read(0)) first = 0;
    for (let lo = 0; first - lo > 1;) { const mid = (lo + first) >> 1; if (read(mid)) first = mid; else lo = mid; }
    const flat: number[] = [], faces: number[] = [];
    const still = (v: ArrayLike<bigint>, w: ArrayLike<bigint> | null) => !!w && [3, 4, 5].every((k) => !v[k] && !w[k]) && [0, 1, 2].every((k) => v[k] === w[k]);
    for (let i = first; i < times.length; i++) {
      const v = read(i);
      if (!v) return;
      // the places between two of a seat that stands are the same: only its last is posted (`placeAt` goes straight between two)
      if (facing && v.length > 6) { const yaw = Number(v[6]) / 180_000 * Math.PI; faces.push(times[i], Math.sin(yaw) * 1e6, Math.cos(yaw) * 1e6, 0); }
      if (stands && i + STILL_STEPS < times.length && still(v, read(i + STILL_STEPS))) { flat.push(times[i], Number(v[0]), Number(v[1]), Number(v[2])); i += STILL_STEPS - 1; continue; }
      flat.push(times[i], Number(v[0]), Number(v[1]), Number(v[2]));
    }
    out[key] = flat;
    if (facing && faces.length) out[facing] = faces;
  };
  for (const n of nodes) {
    if (n.course) one(n.id, n.course, facingKey(n.id));
    for (const [slot, c] of Object.entries(n.seats ?? {})) { const seat = seatKey(n.id, Number(slot)); one(seat, c, facingKey(seat), true); }
  }
  return out;
}

type OnCourse = { id: string; course?: Uint8Array; seats?: Record<number, Uint8Array> };

/** #4932: the same over a stretch of the past in which things set out and are put down: `nodes` as they were at `from`, then
 *  each change's; each way is read from the change that wrote it to the next one of its thing. */
export function coursesOver(courseAt: CourseAt, nodes: Iterable<OnCourse>, changes: Iterable<{ at: number; nodes: Iterable<OnCourse>; removed: Iterable<string> }>,
  from: number, to: number): CoursePlaces {
  const out = new Map<string, number[]>(), on = new Map<string, { node: OnCourse; since: number }>();
  const ends = (id: string, at: number) => { const w = on.get(id); if (w) keepPlaces(out, coursePlaces(courseAt, [w.node], w.since, at)); on.delete(id); };
  const goes = (node: OnCourse, since: number) => { ends(node.id, since); if (node.course || node.seats) on.set(node.id, { node, since }); };
  for (const n of nodes) goes(n, from);
  for (const c of changes) { for (const id of c.removed) ends(id, c.at); for (const n of c.nodes) goes(n, c.at); }
  for (const id of [...on.keys()]) ends(id, to);
  return Object.fromEntries(out);
}

/** #11025: `over` (a bundle's own places) and on from there: what `changes` left on its way has its places from `from` to `to` too. A
 *  world in which nothing begins or ends writes no bundle, and its rides go on: a wheel takes its next step in such a minute. */
export function coursesOn(courseAt: CourseAt, over: CoursePlaces, nodes: Iterable<OnCourse>, changes: Iterable<{ nodes: Iterable<OnCourse>; removed: Iterable<string> }>, from: number, to: number): CoursePlaces {
  if (!(to > from)) return over;
  const left = new Map<string, OnCourse>(), goes = (n: OnCourse) => { if (n.course || n.seats) left.set(n.id, n); else left.delete(n.id); };
  for (const n of nodes) goes(n);
  for (const c of changes) { for (const id of c.removed) left.delete(id); for (const n of c.nodes) goes(n); }
  const out = new Map(Object.entries(over));
  keepPlaces(out, coursePlaces(courseAt, left.values(), from, to));
  return Object.fromEntries(out);
}

/** First-day round 4: how far ahead `courseLeaves` looks for a still thing to move on, world µs. */
export const LEAVES_LOOK_US = 10 * 60_000_000;

/** #11010: what is known of a thing that stands on its course: it stands from `from` up to `until`, and moves by `leaves`. */
type Stands = { course: Uint8Array; from: number; until: number; leaves?: number };
/** By the replica asked and the node's id. */
const standing = new WeakMap<CourseAt, Map<string, Stands>>();
const sameBytes = (a: Uint8Array, b: Uint8Array) => a === b || (a.length === b.length && a.every((v, i) => v === b[i]));

/** First-day round 4: when each node on a course that stands still at world time `at` µs moves on again (world µs, to a
 *  tenth of a second): a balloon waiting at its stop with a rider aboard takes off then. Left out when it is moving at
 *  `at`, does not move within `look`, or its course is refused. The page says "Aboard — takes off in N s" from it.
 *  #11010: it is asked at every part, twice a second, and each question reads the whole course: a bus that waited longer than `look`
 *  took 0.3 s of the reader's time a part. So what was found is kept, and only the time not looked at yet is asked for. */
export function courseLeaves(courseAt: CourseAt, nodes: Iterable<{ id: string; course?: Uint8Array }>, at: number,
  look = LEAVES_LOOK_US, step = 1_000_000): Record<string, number> {
  const out: Record<string, number> = {};
  if (!Number.isFinite(at)) return out;
  let known = (globalThis as { oldRide?: boolean }).oldRide ? undefined : standing.get(courseAt); // TRIAL ?ride=old
  if (!known) standing.set(courseAt, known = new Map());
  for (const n of nodes) {
    if (!n.course) continue;
    const course = n.course;
    const still = (t: number) => { const v = courseAt(course, BigInt(Math.floor(t))); return Number(v[3]) === 0 && Number(v[4]) === 0 && Number(v[5]) === 0; };
    try {
      let s = known.get(n.id);
      if (!s || at < s.from || at > s.until || !sameBytes(s.course, course)) {
        known.delete(n.id);
        if (!still(at)) continue;
        known.set(n.id, s = { course, from: at, until: at });
      }
      for (let t = s.until + step; s.leaves === undefined && t <= at + look; t += step) {
        if (still(t)) { s.until = t; continue; }
        let hi = t;
        while (hi - s.until > 100_000) { const mid = Math.floor((s.until + hi) / 2); if (still(mid)) s.until = mid; else hi = mid; }
        s.leaves = hi;
      }
      if (s.leaves !== undefined && s.leaves <= at + look) out[n.id] = s.leaves;
    } catch { /* a course the replica refuses is not moved */ }
  }
  return out;
}

/** Adds `more` places to `held` (each node's in time order, a later one replacing an earlier one at the same time) and
 *  drops those before `cut` µs, keeping the last before it so a time just after `cut` still has a place. */
export function keepPlaces(held: Map<string, number[]>, more: CoursePlaces | undefined, cut = -Infinity): void {
  for (const [id, flat] of Object.entries(more ?? {})) {
    const had = held.get(id) ?? [];
    let i = had.length;
    while (i >= 4 && had[i - 4] >= flat[0]) i -= 4;
    held.set(id, had.slice(0, i).concat(flat));
  }
  if (cut === -Infinity) return;
  for (const [id, flat] of held) {
    let i = 0;
    while (i + 4 < flat.length && flat[i + 4] <= cut) i += 4;
    if (i) held.set(id, flat.slice(i));
  }
}

/** Where `flat`'s places have their node at world time `t` (µm): between the two around it, or the first before them
 *  and the last after; null with none. */
export function placeAt(flat: readonly number[] | undefined, t: number): [number, number, number] | null {
  if (!flat || flat.length < 4) return null;
  if (t <= flat[0]) return [flat[1], flat[2], flat[3]];
  const n = flat.length / 4;
  if (t >= flat[(n - 1) * 4]) return [flat[(n - 1) * 4 + 1], flat[(n - 1) * 4 + 2], flat[(n - 1) * 4 + 3]];
  let lo = 0, hi = n - 1;
  while (hi - lo > 1) { const mid = (lo + hi) >> 1; if (flat[mid * 4] <= t) lo = mid; else hi = mid; }
  const a = lo * 4, b = hi * 4, f = (t - flat[a]) / (flat[b] - flat[a]);
  return [flat[a + 1] + (flat[b + 1] - flat[a + 1]) * f, flat[a + 2] + (flat[b + 2] - flat[a + 2]) * f, flat[a + 3] + (flat[b + 3] - flat[a + 3]) * f];
}

/** #4932: the yaw about +y (radians) `flat`, a node's [`facingKey`] places, has it turned to at world time `t`. */
export function facingAt(flat: readonly number[] | undefined, t: number): number | null {
  const at = placeAt(flat, t);
  return at && Math.atan2(at[0], at[1]);
}

/** #4932: where a thing whose course has ended was until its last posted place, played out before it is drawn where it
 *  was put down (the page draws a little behind the records); null after that. */
export const lastWay = (flat: readonly number[] | undefined, t: number) => (flat && t < flat[flat.length - 4] ? placeAt(flat, t) : null);

/** Two posted places this close, µm, are one: the thing stands. */
const STANDS_UM = 5_000;
/** #11068: when the thing whose places are `flat` set out on the way it goes at world time `t` and, if it stands at `t`, when it
 *  stopped (world µs, to a place's tenth of a second); null where it has not gone in them. `from` 0: it went before the first. */
export function goesAt(flat: readonly number[] | undefined, t: number): { from: number; to?: number } | null {
  if (!flat) return null;
  const goes = (i: number) => i > 0 && Math.hypot(flat[i * 4 + 1] - flat[i * 4 - 3], flat[i * 4 + 2] - flat[i * 4 - 2], flat[i * 4 + 3] - flat[i * 4 - 1]) > STANDS_UM;
  let i = flat.length / 4 - 1;
  while (i > 0 && flat[(i - 1) * 4] > t) i--;   // the step that holds t, or the last before it
  const past = flat[i * 4] < t; let end = i;
  if (past || !goes(i)) { while (end > 0 && !goes(end)) end--; if (!end) return null; }
  let first = end; while (goes(first - 1)) first--;
  const from = first === 1 ? 0 : flat[(first - 1) * 4];
  return past || end < i ? { from, to: flat[end * 4] } : { from };
}
