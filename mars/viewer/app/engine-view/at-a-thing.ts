// #11938: what a body does at a thing that it does not hold, drawn as what it is. The world has one move for every bite and every sip
// (`consume`). Of a thing in the hand, or of one that is a bite itself, the hand goes to the mouth (`consumePress`). Where the world names an
// outlet (a point the water comes out of) it is the other way round: the mouth goes to it, and the back bends for that. And who looks at the
// place where a thing keeps its books, and then puts a hand there, takes one out, reads it, and has it back in its place as the hand is there
// again: no act takes a book out and puts it back within itself, so that book is the page's own and is gone with the act. No kind is named
// here: the points and the stock of its entry say it.

import type { Gesture } from '../../../../apps/web/src/v2-engine/take-gestures.ts';
import { commonMove } from './own-drawings.ts';

/** The activity of a mouth at an outlet. */
export const DRINK_AT = 'drink-at';
type Sip = { start: number; ends: readonly number[]; run?: string };
type Times = { contact: number; leaves: number; end: number; at?: readonly [number, number, number]; up?: number };

/** The world's `consume` at an outlet that stands at `at` (world mm `[x, z, y]`): bent by the move's first end, there until its second,
 *  upright by its last. */
export function drinkingAt({ start, ends, run }: Sip, at: [number, number, number]): Gesture {
  const end = ends.at(-1)!;
  return { start, end, activity: DRINK_AT, ...(run ? { run } : {}), toward: at,
    meets: { contact: ends[0], leaves: Math.max(ends[0], ends.at(-2) ?? end), end, at: [at[0] / 1000, at[2] / 1000, at[1] / 1000] } };
}

/** Whether this move is a look at the very place where a thing keeps its books: a point its entry names, of a kind with a stock of them. */
export function readsAt(move: { name: string; contact?: string }, entry: () => { points?: object; stock?: Record<string, { kind?: string } | null> } | undefined, propOf: (kind: string) => string): boolean {
  if (!move.contact || commonMove(move.name) !== 'look') return false;
  const e = entry(); // no entry, or a malformed one, keeps nothing
  return move.contact in Object(e?.points) && Object.values(Object(e?.stock)).some((s) => propOf((s as { kind?: string } | null)?.kind ?? '') === 'book');
}

/** Who has looked along the books of a thing, and their reading of the one they have out; null once it is back in. */
export type Choice = { run?: string; target?: string | null; contact?: string; out?: Gesture | null };
type Hand = { run?: string; target?: string | null; contact?: string };
/** The hand of the act that `chose` at the very place it looked at: the first time a book comes out in it and is read from then on (the
 *  gesture this gives), the next time it goes back in, and the reading is over. What a hand does anywhere else changes nothing. */
export function bookOf(chose: Choice | undefined, move: Hand, g: Gesture | null, longest: number): Gesture | null {
  const p = g?.press;
  if (!p || !chose || chose.run !== move.run || chose.target !== move.target || chose.contact !== move.contact || chose.out === null) return null;
  if (chose.out) { p.brings = [p.start, p.contact]; chose.out.end = Math.min(chose.out.end, p.start); chose.out = null; return null; }
  const from = p.second ?? p.contact; p.brings = [from, p.end];
  return chose.out = { start: from, end: from + longest, activity: 'read', ...(move.run ? { run: move.run } : {}), ...(g.toward ? { toward: g.toward } : {}) };
}
/** That act, or a move of it, ended at `at`: a reading that had not begun by then never does (it is known ahead, from the hand's own times). */
export function unread(chose: Choice | undefined, gestures: Gesture[], at: number, run?: string): void {
  const reading = chose?.out;
  if (reading && chose.run === run && at < reading.start) { gestures.splice(gestures.indexOf(reading), 1); chose.out = null; }
}

const S = (x: number) => { const k = Math.max(0, Math.min(1, x)); return k * k * (3 - 2 * k); };
/** How far the back bends, rad, for the lips to be `up` high, in heights of the body's own shoulders: measured on the rig (at-a-thing.test.ts).
 *  No deeper than a back bends: at an outlet lower than that the mouth stays above it. */
const PIVOT = 0.701, REACH = 0.469, AHEAD = 0.138, DEEPEST = 1.52;
export const bendFor = (up: number): number => Math.max(0, Math.min(DEEPEST, Math.acos(Math.max(-1, Math.min(1, (up - PIVOT) / REACH))) - AHEAD));

/** The pose: the back bent to the outlet with the face up to it, one hand on it before the face, the other on its own thigh. */
export function drinkAt<F extends { lean: number; look: number; hands: unknown; handW?: [number, number] }>(f: F, since: number, m: Times | undefined): F {
  const { contact, leaves, end, up } = m ?? { contact: 0.8, leaves: 2, end: 2.6 }, k = since < leaves ? S(since / Math.max(1e-6, contact)) : 1 - S((since - leaves) / Math.max(1e-6, end - leaves));
  f.lean = bendFor(up ?? 0.82) * k; f.look = -0.5 * k;
  f.hands = [[-0.3, 0, -0.4], [0.32, -0.13, -0.1]]; f.handW = [k, k];
  return f;
}
