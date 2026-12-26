// #10979: what Broadcast has to show while a page is still filling in.
// - A Soul whose figure isn't drawn yet (a plain stand-in marks it) waits: another Soul, or a place, is filmed. After
//   FIGURE_WAIT s it waits no longer, after FIGURE_ALONE s where there is nothing else to film, so no picture waits for good.
// - While only the ground round a page's first picture is built (a phone's, WorldEntityLayer.filling), that picture is the
//   one view there is, and the camera is at work on it: a slow push from where it stands, then the tour's other moves.
import { WorldTour, type TourView } from '../WorldTour.ts';

/** Seconds a Soul's figure is waited for while there is something else to film, and while there is nothing. */
export const FIGURE_WAIT = 20, FIGURE_ALONE = 3;

export class Waiting {
  /** Since when each Soul has stood without its figure. */
  private readonly since = new Map<string, number>();
  /** The Souls who had to wait (one drawn at last is no arrival). */
  readonly waited = new Set<string>();
  /** Those of `people` not to be filmed now. `all`: none of them is (only the first picture's ground is built). */
  now(people: readonly string[], undrawn: ReadonlySet<string> | undefined, places: boolean, at: number, all = false): ReadonlySet<string> {
    const out = new Set<string>(), late = undrawn?.size ? people.filter(id => undrawn.has(id)) : [], limit = places || late.length < people.length ? FIGURE_WAIT : FIGURE_ALONE;
    for (const id of this.since.keys()) if (!undrawn?.has(id)) this.since.delete(id);
    for (const id of late) { const t = this.since.get(id) ?? at; this.since.set(id, t); if (at - t < limit) out.add(id); }
    if (all) for (const id of people) out.add(id);
    for (const id of out) this.waited.add(id);
    return out;
  }
  reset() { this.since.clear(); this.waited.clear(); }
}

/** The id of the view that is the page's first picture. */
export const FIRST = 'world:first';
export type FirstPicture = { eye: readonly number[]; target: readonly number[] };
export type FirstView = { tour: WorldTour; views: readonly TourView[]; landmarks: readonly TourView[] };
/** The first picture as the one view of a tour. */
export function firstView(p: FirstPicture, seed: number): FirstView {
  const at = (v: readonly number[]) => [v[0], v[1], v[2]] as [number, number, number], views = [{ id: FIRST, label: 'Overview', p: at(p.eye), target: at(p.target) }];
  return { tour: new WorldTour(views, seed), views, landmarks: views };
}
