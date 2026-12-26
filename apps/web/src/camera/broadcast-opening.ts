// #10979: what Broadcast has to show while a page is still filling in.
// - A Soul whose figure isn't drawn yet (a plain stand-in marks it) waits: another Soul, or a place, is filmed. After
//   FIGURE_WAIT s it waits no longer, after FIGURE_ALONE s where there is nothing else to film, so no picture waits for good.
// - While only the ground round a page's first picture is built (a phone's, WorldEntityLayer.filling), that picture is the
//   one view there is, and the camera is at work on it: a slow push toward what it looks at. No ray is asked: the first rays
//   of a large scene cut its meshes into cells, which held a slow phone's picture for 8 s while it was still building.
import { WorldTour, type TourView } from '../WorldTour.ts';
import { candidates, OPENING, type DirectorInput } from '../WorldDirector.ts';

/** Seconds a Soul's figure is waited for while there is something else to film, and while there is nothing. */
export const FIGURE_WAIT = 20, FIGURE_ALONE = 3;

export class Waiting {
  /** Since when each Soul has stood without its figure. */
  private readonly since = new Map<string, number>();
  /** Those there as the page opened: one of them who can be filmed at last is no arrival. Whoever leaves is out of it. */
  readonly waited = new Set<string>();
  /** Those drawn once: a figure that loads anew (another look) takes nobody out of a shot. */
  private readonly drawn = new Set<string>();
  /** When the page began to film people. */
  private from: number | null = null;
  /** Those of `people` not to be filmed now. `all`: none of them is (only the first picture's ground is built; the seconds
   *  are counted from after that). */
  now(people: readonly string[], undrawn: ReadonlySet<string> | undefined, places: boolean, at: number, all = false): ReadonlySet<string> {
    const out = new Set<string>(), there = new Set(people); if (!all) this.from ??= at;
    for (const set of [this.waited, this.drawn]) for (const id of set) if (!there.has(id)) set.delete(id);
    if (this.from === null || at - this.from < OPENING) for (const id of people) this.waited.add(id);
    for (const id of people) if (!undrawn?.has(id)) this.drawn.add(id);
    const late = people.filter(id => !this.drawn.has(id)), limit = places || late.length < people.length ? FIGURE_WAIT : FIGURE_ALONE, waits = new Set(late);
    for (const id of this.since.keys()) if (all || !waits.has(id)) this.since.delete(id);
    if (all) return there;
    for (const id of late) { const t = this.since.get(id) ?? at; this.since.set(id, t); if (at - t < limit) out.add(id); }
    return out;
  }
  reset() { this.since.clear(); this.waited.clear(); this.drawn.clear(); this.from = null; }
}

/** Those of the `undrawn` the director would film if their figures were there, best first. */
export const wantedOf = (input: DirectorInput, undrawn: ReadonlySet<string>): string[] =>
  [...new Set(candidates(input).flatMap(c => [c.focus, ...c.members]))].filter(id => undrawn.has(id));

/** The id of the view that is the page's first picture. */
export const FIRST = 'world:first';
export type FirstPicture = { eye: readonly number[]; target: readonly number[] };
/** Its push, `seconds` in: from the picture as it stands, ever slower, at most PUSH of the way. */
const PUSH = .2, PUSH_S = 40;
export function firstPose(v: TourView, seconds: number): { position: [number, number, number]; target: [number, number, number]; fov: number } {
  const k = PUSH * (1 - Math.exp(-Math.max(0, seconds) / PUSH_S)), at = (i: number) => v.p[i] + (v.target[i] - v.p[i]) * k;
  return { position: [at(0), at(1), at(2)], target: [...v.target], fov: 45 };
}
export type FirstView = { since: number | null; tour: WorldTour; views: readonly TourView[]; landmarks: readonly TourView[] };
/** The first picture as the one view of a tour. */
export function firstView(p: FirstPicture, seed: number): FirstView {
  const at = (v: readonly number[]) => [v[0], v[1], v[2]] as [number, number, number], views = [{ id: FIRST, label: 'Overview', p: at(p.eye), target: at(p.target) }];
  return { since: null, tour: new WorldTour(views, seed), views, landmarks: views };
}
