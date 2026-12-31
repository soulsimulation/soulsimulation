// #11302: somebody who sits and aims an act at somebody beside them. Their seat and their legs stay as they are; the trunk turns
// there as far as it can, the head the rest, and hands that meet another's go the whole way. Worked out from the world's records and
// the clock alone, so it is the same however one came to that moment, and whatever is drawn before and after the act.
import type { GestureSpan } from './humans.ts';

/** Turned from the seat's own way, rad to the left: the trunk, the head on it, and the way the hands go by. `k`: how far into it (0–1); `wide`: the hands reach aside (0–1);
 *  `short`: how far the hands stay from the one who is behind them, rad. */
export type SeatTurn = { trunk: number; head: number; hands: number; k: number; wide: number; short: number };
/** How far the trunk turns, the head on it, and the hands from the seat's way, rad; and how long a turn takes, µs. */
const TRUNK = 0.7, HEAD = 0.9, HANDS = 1.75, TAKES = 450_000;
const within = (x: number, most: number) => Math.max(-most, Math.min(most, x)), eased = (x: number) => { const k = within(x - 0.5, 0.5) + 0.5; return k * k * (3 - 2 * k); };

/** `spans`: the newest act and the one before it; `t`: world µs; `wayTo`: how far to the left of the seat's way somebody is, rad (absent: not here). */
export function seatTurn(spans: readonly (GestureSpan | undefined)[], t: number, wayTo: (who: string) => number | undefined): SeatTurn | undefined {
  const out: SeatTurn = { trunk: 0, head: 0, hands: 0, k: 0, wide: 0, short: 0 };
  spans.forEach((s, n) => {
    const way = s?.with && t >= s.start && !(n && s.start === spans[0]?.start) ? wayTo(s.with) : undefined; if (way === undefined) return;
    // two whose hands meet turn until they touch, and back while they let go
    const met = s!.meets, lets = met ? Math.min(met.leaves, s!.end) : s!.end, back = Math.max(TAKES, met && s!.end >= met.end ? met.end - lets : 0);
    const k = Math.min(1 - out.k, eased((Math.min(t, s!.end) - s!.start) / (met ? Math.max(1, met.contact - s!.start) : TAKES)) * (1 - eased((t - lets) / back))); if (!(k > 0)) return;
    const trunk = within(way, TRUNK); out.k += k; out.trunk += k * trunk; out.head += k * within(way - trunk, HEAD); out.hands += k * (met ? within(way, HANDS) : trunk);
    // (of two greetings close after each other the newer one says where the hands go)
    if (met && !out.wide) { out.wide = Math.min(1, Math.abs(way)); out.short = way - within(way, HANDS); }
  });
  return out.k > 0 ? out : undefined;
}
