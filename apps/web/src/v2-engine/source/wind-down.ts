// #10989: how far a Soul has wound down, as its body itself says it (the engine's field 171, `F_WIND_DOWN`:
// `[state, since]`). The world also says it as an event the moment it happens; whoever was not there then (a page
// opened later, one that was away, a moment of the past) has only this. A world made before the field says nothing here,
// and the page goes by the events.
import type { Wound } from '../doing.ts';

/** The world time (µs) at which a state began, and its word. */
export type WindDown = { at: number; word: Wound | 'awake' };
const FIELD = 171, WORDS = ['awake', 'idle', 'zombie', 'asleep'] as const;

/** A state the page does not know is awake; anything but two whole numbers says nothing. */
export function windDownOf(f: ReadonlyMap<number, unknown>): WindDown | undefined {
  const v = f.get(FIELD);
  if (!Array.isArray(v) || v.length !== 2) return undefined;
  const [state, at] = v.map((x) => (typeof x === 'bigint' ? Number(x) : x));
  return Number.isSafeInteger(state) && Number.isSafeInteger(at) ? { at, word: WORDS[state] ?? 'awake' } : undefined;
}
