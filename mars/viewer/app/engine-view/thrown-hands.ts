// #12206: a thing thrown from hand to hand: in the hand of whoever has it, through the air, into the hand of the next. The
// world says who threw it, who has it and since when it is on its way (the `throw` row of the kind's looks table names the
// three fields, how long the throw takes to leave the hand and to arrive, and where the thing lies while nobody stands
// there); how the arm goes is a listed stand-in (docs/architecture/people.md#stand-ins). All of it follows from that record and the
// moment shown, so a replay, a seek and a page opened in the middle draw the same throw. The part (apps/web/src/gen-mesh/
// thrown.ts) and the hand on it are placed by the one path worked out here, so the thing is where the hand is drawn.

type P3 = [number, number, number];
/** A body at one of the places: its ground point and heading (forward is cos, sin of it in x, z), and how far the thing has
 *  come up from where it lies into its hand (0 to 1, eased by the moment shown). */
export type Stander = { p: P3; yaw: number; held: number };
/** A thing that is thrown, as it is drawn: the record its row reads, and who stands at its places. */
export type Thrown = {
  /** Where it lies at each place while nobody is there to hold it, world m. */
  lies: Record<string, P3>;
  /** How long after the throw it leaves the hand, and when it arrives, s; how high it rises over the straight way, m. */
  leaves: number; lands: number; arc: number;
  /** The place it was thrown from, the one it goes to and stays at, and how long ago that was at world time `us`, s. */
  from: string; to: string; since(us: number): number;
  /** Whether it is the picture of its thing that is in the scene now. */
  shown(): boolean;
  /** Who was at each place in the picture before, and who has been seen there since: filled as the bodies are posed, taken as the
   *  thing is drawn. `came`: when somebody was last seen there who has not taken the place: they walk up to it. */
  who: Map<string, Stander>; seen: Map<string, { p: P3; yaw: number; us: number }>; came: Map<string, number>; us?: number;
};
/** The things thrown that have a picture, the newest first: written by the layer that draws them. */
export const thrownThings = new Set<Thrown>();

/** How far from where the thing lies somebody stands at that place, m. */
const NEAR_M = 1.2;
/** A longer step than this between two pictures is a jump: what takes its time is over then, s. */
export const JUMP_S = 0.5;
/** How long a hand takes to pick it up, and how soon it lies on the ground once nobody holds it, s; the share of that in
 *  which the hand goes down to it. */
const UP_S = 0.9, DOWN_S = 0.35, REACH = 0.4;
/** Ahead, up and to the right of the ground point of whoever holds it, m: at the side; drawn back across the chest; as it leaves the
 *  hand; as the arm goes on; as it is caught. */
const HOLD: P3 = [.24, .95, .24], BACK: P3 = [.2, 1.08, -.2], RELEASE: P3 = [.46, 1.12, .14], ON: P3 = [.34, 1.16, .46], CATCH: P3 = [.46, 1.18, .12];
/** The arm: from drawn back to letting go, going on after it, and back to the side, s; how long before it comes the other's
 *  hand goes out and is there, and how long it takes it to the side, s. */
const DRAWN = 0.22, ONWARD = 0.22, OFF = 0.35, OUT = 0.75, THERE = 0.25, SETTLE = 0.5;
/** The most an arm is turned toward the other from straight ahead, rad; from the palm to the middle of the thing it holds by its edge, m. */
const TURN = 0.5, GRIP = 0.11;
/** In which share of its way something that nobody threw from a hand is up from the ground. */
const RISES = 0.2;

const ease = (k: number) => { const u = Math.min(1, Math.max(0, k)); return u * u * (3 - 2 * u); };
const mix = (a: P3, b: P3, k: number): P3 => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
/** `[ahead, up, right]` of a body, its arm turned by `turn` (to its right), in the world. */
const of = (b: { p: P3; yaw: number }, at: P3, turn = 0): P3 => {
  const a = b.yaw + turn, c = Math.cos(a), n = Math.sin(a);
  return [b.p[0] + c * at[0] - n * at[2], b.p[1] + at[1], b.p[2] + n * at[0] + c * at[2]];
};
/** How far the arm of somebody at `b` turns to face `to`. */
const toward = (b: { p: P3; yaw: number }, to: P3) => {
  const d = Math.atan2(to[2] - b.p[2], to[0] - b.p[0]) - b.yaw, u = Math.atan2(Math.sin(d), Math.cos(d));
  return Math.min(TURN, Math.max(-TURN, u));
};

/** Where the hand of whoever stands at `place` is for the thing, `s` after the throw, and how much of the arm that takes; null while
 *  it has nothing to do with it. */
export function handAt(t: Thrown, place: string, b: Stander, s: number): { at: P3; weight: number } | null {
  const has = t.to === place, threw = t.from === place && t.from !== t.to;
  if (threw && s < t.leaves + ONWARD + OFF) {
    const turn = toward(b, t.lies[t.to]), go = s - (t.leaves - DRAWN);
    const at = go < 0 ? of(b, mix(HOLD, BACK, ease(s / (t.leaves - DRAWN))))
      : s < t.leaves ? of(b, mix(BACK, RELEASE, (go / DRAWN) ** 2), turn * (go / DRAWN) ** 2)
        : of(b, mix(RELEASE, ON, 1 - (1 - Math.min(1, (s - t.leaves) / ONWARD)) ** 2), turn);
    return { at, weight: 1 - ease((s - t.leaves - ONWARD) / OFF) };
  }
  if (!has) return null;
  if (t.from !== t.to && s < t.lands + SETTLE) {
    const turn = toward(b, t.lies[t.from]), back = ease((s - t.lands) / SETTLE), out = ease((s - (t.lands - OUT)) / (OUT - THERE));
    return out > 0 ? { at: of(b, mix(CATCH, HOLD, back), turn * (1 - back)), weight: out } : null;
  }
  // it lies there as they come: the hand goes down to it, and brings it up
  const down = t.lies[place], up = ease((b.held - REACH) / (1 - REACH));
  return { at: mix([down[0], down[1] + .02, down[2]], of(b, HOLD), up), weight: ease(b.held / REACH) };
}

/** Where the middle of the thing is `s` after the throw, world m. */
export function thrownAt(t: Thrown, s: number): P3 {
  /** At a place: in the hand of whoever stands there, by its edge, or on the ground. */
  const there = (place: string, at: number): P3 => {
    const b = t.who.get(place), lies = t.lies[place], hand = b && handAt(t, place, b, at); if (!b || !hand) return lies;
    const up = ease((b.held - REACH) / (1 - REACH)), c = Math.cos(b.yaw), n = Math.sin(b.yaw);
    return mix(lies, [hand.at[0] + c * GRIP, hand.at[1], hand.at[2] + n * GRIP], up);
  };
  if (t.from === t.to || s >= t.lands) return there(t.to, s);
  if (s <= t.leaves) return there(t.from, s);
  // whoever threw it may be gone since: it goes on from as high as a hand lets go of it
  const k = (s - t.leaves) / (t.lands - t.leaves), l = t.lies[t.from], left = t.who.get(t.from)?.held === 1 ? there(t.from, t.leaves) : [l[0], l[1] + RELEASE[1] * ease(k / RISES), l[2]] as P3;
  const at = mix(left, there(t.to, t.lands), k);
  return [at[0], at[1] + 4 * t.arc * k * (1 - k), at[2]];
}

/** The hands (world m) of a body that stands at a place of something thrown, and how much of the arm that takes; null for
 *  any other. Notes who stands there for the thing, which is drawn after the bodies in the same frame. */
export function thrownHands(state: Readonly<Record<string, unknown>>, us: number, p: readonly number[], yaw: number, things: Iterable<Thrown> = thrownThings): { hands: { right: P3 }; carryWeight: number } | null {
  for (const t of things) {
    if (!t.shown()) continue;
    for (const [place, l] of Object.entries(t.lies)) {
      if (Math.hypot(l[0] - p[0], l[2] - p[2]) > NEAR_M || Math.abs(l[1] - p[1]) > NEAR_M) continue;
      if (!state.inSlot) { t.came.set(place, us); return null; } // whoever only walks past holds nothing
      const at: P3 = [p[0], p[1], p[2]], was = t.seen.get(place);
      if (!was || was.us <= us) t.seen.set(place, { p: at, yaw, us });
      const hand = handAt(t, place, { p: at, yaw, held: heldBy(t, place, us) }, t.since(us));
      return hand && hand.weight > 0 ? { hands: { right: hand.at }, carryWeight: hand.weight } : null;
    }
  }
  return null;
}

const jumped = (t: Thrown, us: number) => t.us === undefined || us < t.us || us - t.us > JUMP_S * 1e6;
/** How far whoever stands there had it in the hand in the picture before. One who has just walked up picks it up first; one who
 *  is there in the first picture, after a jump, or as the page comes to have its people, has long done so. */
const heldBy = (t: Thrown, place: string, us: number) => jumped(t, us) ? 1 : t.who.get(place)?.held ?? (Math.abs(us - (t.came.get(place) ?? Infinity)) < JUMP_S * 1e6 ? 0 : 1);

/** Who holds what is drawn at world time `us`: those seen since the last picture come to it, the others let go. */
export function standersAt(t: Thrown, us: number): void {
  const jump = jumped(t, us), dt = jump ? 0 : (us - t.us!) / 1e6; if (jump) t.came.clear();
  for (const [place, b] of t.who) if (!t.seen.has(place)) { b.held = jump ? 0 : b.held - dt / DOWN_S; if (b.held <= 0) t.who.delete(place); }
  for (const [place, { p, yaw }] of t.seen) t.who.set(place, { p, yaw, held: Math.min(1, heldBy(t, place, us) + dt / UP_S) });
  t.seen.clear(); t.us = us;
}
