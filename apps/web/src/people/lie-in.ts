/** #11741: a place to lie that has ends and a slope, as its entry says it. Apart from lie-within.ts, which draws a body in one, so that who only passes it on loads no renderer. */
import { drawnPart } from '../start/drawn-part.ts';

/** How one lies in such a place and gets in over its edge (lie-within.ts): fetched once somebody takes one, so no page waits for it to show its
 *  first picture. Until it is here, or if it cannot be had, they are drawn as in any other place. */
export let inside: typeof import('./lie-within.ts') | undefined;
let asked: Promise<void> | undefined;
export const insideReady = (): Promise<void> => asked ??= drawnPart('Lying in a place', () => import('./lie-within.ts')).then((m) => { inside = m ?? undefined; });

/** What an entry says of a place to lie: how far it goes on from its point towards the feet and towards the head, m along the floor, and how steeply
 *  the part under the back rises from that point, radians (0: flat; 60 degrees at most, as entries may say it: any other is drawn as a place that says nothing). */
export type LieIn = readonly [feet: number, head: number, slope: number];
export const lieInOf = (v: unknown): LieIn | undefined => (Array.isArray(v) && v.length === 3 && v.every(Number.isFinite) && v[0] > 0 && v[1] > 0 && v[2] >= 0 && v[2] < 1.05 ? v as unknown as LieIn : undefined);
/** The same out of an entry's own words, `length_mm`, `slope_mdeg` and `edge_mm` of its slot; `edge`: how high the edge is one gets in over, mm. */
export function laidIn(s: { length_mm?: unknown; slope_mdeg?: unknown; edge_mm?: unknown }): { within?: LieIn; edge?: number } {
  const [feet, head] = Array.isArray(s.length_mm) ? s.length_mm : [], within = lieInOf([feet / 1000, head / 1000, (typeof s.slope_mdeg === 'number' ? s.slope_mdeg : 0) / 180_000 * Math.PI]);
  return { ...(within ? { within } : {}), ...(typeof s.edge_mm === 'number' && s.edge_mm > 0 ? { edge: s.edge_mm } : {}) };
}

/** How far a body has come at one moment of its way between two poses, shares: `u` all of it but, where it says so, its knees, its hips and the way it is
 *  turned; `up`: how much higher it is than straight between the two, m. Over an edge also `away`: m off it; `lifts`: the legs held out over it; `draws`: drawn in. */
export type Course = { u: number; knee?: number; hip?: number; turn?: number; up?: number; away?: number; lifts?: number; draws?: number };
/** The same easing as rig.ts has, which loads the renderer. */
const smooth = (k: number) => (k <= 0 ? 0 : k >= 1 ? 1 : k * k * (3 - 2 * k));
/** Over the edge of a place no lower than it (a bed, a bench): how long sitting down there (or standing up from it) takes, and the swing of the legs up (or down), s: getting up is
 *  quicker, as a walk may follow it. In the swing the knees are straight first, the hips begin to straighten half-way, and the body lifts a little, m: less into a place at the height of a
 *  bed or a bench than into one lower down, where a rim may stand above it, or 0.8 m up and more, where short legs hang from its edge. They turn faster than they sit down.
 *  The world has no record of the way over the edge: a listed stand-in. How high the edge is the entry says, where it is not as high as the place (#11741, lie-within.ts). */
export const PLAIN = {
  SIT: { lie: 0.6, rise: 0.5 }, SWING: { lie: 1.1, rise: 0.8 },
  course: (q: number, swings: boolean, place: number, _edge?: number): Course => swings
    ? { u: smooth((q - 0.25) / 0.75), knee: smooth(q * 2), hip: smooth((q - 0.5) / 0.5), up: (0.03 + 0.05 * Math.max(0, Math.min(1, Math.max((0.45 - place) / 0.1, (place - 0.5) / 0.3)))) * Math.sin(Math.PI * q) }
    : { u: smooth(q), turn: smooth(Math.min(1, q * 1.6)) },
};
/** How far somebody is on their way `age` s after it began: 0 standing beside the place, 1 sitting on its edge, 2 lying. */
export function stageOf({ SIT, SWING }: Pick<typeof PLAIN, 'SIT' | 'SWING'>, kind: 'lie' | 'rise', age: number): number {
  const sit = SIT[kind], swing = SWING[kind];
  return kind === 'lie' ? age < sit ? age / sit : 1 + (age - sit) / swing : age < swing ? 2 - age / swing : 1 - (age - swing) / sit;
}
