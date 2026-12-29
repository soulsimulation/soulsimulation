/** #11741: a place to lie that has ends and a slope, as its entry says it. Apart from lie-within.ts, which draws a body in one, so that who only passes it on loads no renderer. */

/** How one lies in such a place and gets in over its edge (lie-within.ts): fetched once somebody takes one, so no page waits for it to show its
 *  first picture. Until it is here, or if it cannot be had, they are drawn as in any other place. */
export let inside: typeof import('./lie-within.ts') | undefined;
let asked: Promise<void> | undefined;
export const insideReady = (): Promise<void> => asked ??= import('./lie-within.ts').then((m) => { inside = m; }, () => {});

/** What an entry says of a place to lie: how far it goes on from its point towards the feet and towards the head, m along the floor, and how steeply
 *  the part under the back rises from that point, radians (0: flat; 60 degrees at most, as entries may say it: any other is drawn as a place that says nothing). */
export type LieIn = readonly [feet: number, head: number, slope: number];
export const lieInOf = (v: unknown): LieIn | undefined => (Array.isArray(v) && v.length === 3 && v.every(Number.isFinite) && v[0] > 0 && v[1] > 0 && v[2] >= 0 && v[2] < 1.05 ? v as unknown as LieIn : undefined);
/** The same out of an entry's own words, `length_mm`, `slope_mdeg` and `edge_mm` of its slot; `edge`: how high the edge is one gets in over, mm. */
export function laidIn(s: { length_mm?: unknown; slope_mdeg?: unknown; edge_mm?: unknown }): { within?: LieIn; edge?: number } {
  const [feet, head] = Array.isArray(s.length_mm) ? s.length_mm : [], within = lieInOf([feet / 1000, head / 1000, (typeof s.slope_mdeg === 'number' ? s.slope_mdeg : 0) / 180_000 * Math.PI]);
  return { ...(within ? { within } : {}), ...(typeof s.edge_mm === 'number' && s.edge_mm > 0 ? { edge: s.edge_mm } : {}) };
}
