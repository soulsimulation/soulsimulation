/** #11741: a place to lie that has ends and a slope, as its entry says it. Apart from lie-within.ts, which draws a body in one, so that who only passes it on loads no renderer. */

/** What an entry says of a place to lie: how far it goes on from its point towards the feet and towards the head, m along the floor, and how steeply
 *  the part under the back rises from that point, radians (0: flat). */
export type LieIn = readonly [feet: number, head: number, slope: number];
export const lieInOf = (v: unknown): LieIn | undefined => (Array.isArray(v) && v.length === 3 && v.every(Number.isFinite) && v[0] > 0 && v[1] > 0 ? v as unknown as LieIn : undefined);
