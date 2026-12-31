// A body that kneels on the open ground because the world has it in that posture: one knee down, the other foot planted (humans.ts `postureLegs`),
// upright and still, each hand that has nothing to do on its thigh. No clip: the ones that kneel work with their hands meanwhile.
// Without imports, so the take code and the pose code both read it.

/** The activity of one that kneels, and what lies under a gesture made meanwhile. */
export const KNEELS = 'kneel-ground';
/** Seconds down onto the knee, up from it, and in which a hand goes to its thigh or leaves it. */
const DOWN = 1, UP_AGAIN = 0.9, HANDS = 0.5;
export type Knelt = { activity: string; base: string; since?: number; prevAct?: string; prevBase?: string; prevDuration?: number };
const smooth = (x: number) => x * x * (3 - 2 * x);
const now = (v: Knelt) => v.activity === KNEELS || v.base === KNEELS, before = (v: Knelt) => v.prevAct === KNEELS || v.prevBase === KNEELS;

/** How far down on its knee it is, 0 to 1. */
export function kneelShare(v: Knelt): number {
  const age = v.since ?? Infinity, had = before(v) ? v.prevDuration ?? Infinity : 0;
  return now(v) ? smooth(Math.min(1, (had + age) / DOWN)) : had > 0 ? smooth(Math.min(1, had / DOWN)) * (1 - smooth(Math.min(1, age / UP_AGAIN))) : 0;
}
/** How far its hands are down on its thighs, 0 to 1: they are while it does nothing but kneel. */
export function handsShare(v: Knelt): number {
  const k = smooth(Math.min(1, (v.since ?? Infinity) / HANDS));
  return kneelShare(v) * (v.activity === KNEELS ? before(v) ? k : 1 : v.prevAct === KNEELS ? 1 - k : 0);
}
