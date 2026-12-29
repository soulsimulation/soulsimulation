// #11938: what a body does at a thing that it does not hold, drawn as what it is. The world has one move for every bite and every sip
// (`consume`). Of a thing in the hand, or of one that is a bite itself, the hand goes to the mouth (`consumePress`). Where the world names an
// outlet (a point the water comes out of) it is the other way round: the mouth goes to it, and the back bends for that. And who looks at the
// place where a thing keeps its books is reading one of them, for as long as that act runs: no act takes a book out and puts it back within
// itself, so the open book is the page's own and is gone with the act. No kind is named here: the points and the stock of its entry say it.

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
export function readsAt(move: { name: string; contact?: string }, entry: () => Uint8Array | undefined, propOf: (kind: string) => string): boolean {
  if (!move.contact || commonMove(move.name) !== 'look') return false;
  try {
    const e = JSON.parse(new TextDecoder().decode(entry())) as { points?: object; stock?: Record<string, { kind?: string }> };
    return move.contact in (e.points ?? {}) && Object.values(e.stock ?? {}).some((s) => propOf(s.kind ?? '') === 'book');
  } catch { return false; /* no entry, or a malformed one, keeps nothing */ }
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
