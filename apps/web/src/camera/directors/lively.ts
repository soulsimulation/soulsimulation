// #10945: whether something goes on among people, from how much of the last while one of them moved: the one rule for how long a picture of
// them stays. A sip at a table now and then leaves the table still; somebody at work, or a dance with a pause in it, does not. Between the
// two bounds it stays what it was, so that nothing goes to and fro. Plain data: no page, no clock; times are the world's, in seconds.
/** Looked at over WEIGH s: lively from LIVELY of that time on, still again under STILL of it. */
export const WEIGH = 10, LIVELY = .5, STILL = .25;
/** While something goes on a picture of them all stands STANDS s at least, and up to PAUSE more till a line is over. */
export const STANDS = 30, PAUSE = 4;
export type Span = readonly [from: number, to: number];
/** How much of the last WEIGH s before `t` at least one of these movements was on, 0 to 1. */
export function share(spans: readonly Span[], t: number): number {
  let sum = 0, end = t - WEIGH;
  for (const [from, to] of [...spans].sort((a, b) => a[0] - b[0])) { const a = Math.max(from, end), b = Math.min(to, t); if (b > a) { sum += b - a; end = b; } }
  return sum / WEIGH;
}
/** `was`: whether they were lively when last asked. */
export const lively = (much: number, was: boolean): boolean => much >= LIVELY || was && much > STILL;
