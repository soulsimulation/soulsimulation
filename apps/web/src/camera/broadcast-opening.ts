// #10979: what Broadcast has to show while a page is still filling in.
// - A Soul whose figure isn't drawn yet (a plain stand-in marks it) waits: another Soul, or a place, is filmed. After
//   FIGURE_WAIT s it waits no longer, after FIGURE_ALONE s where there is nothing else to film, so no picture waits for good.
// - While only the ground round a page's first picture is built (a phone's, WorldEntityLayer.filling), that picture is the
//   one view there is, and the camera is at work on it: a slow push toward what it looks at. Nothing else of Broadcast runs
//   (no choice, no planner, no ray): a slow phone is busy building.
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

/** Whether the camera stays on the arrival view of a page that fills in after its first picture: until that picture is known and
 *  drawn live, and (`past`, a recording, aside) as long as the opening card is up, however long that is. Nobody sees a move behind it, and a cut
 *  would bring in things whose programs it waits for. The card ends by itself with the first picture, which is what there is to film. */
export const staysOnArrival = (p: { filling: boolean; picture: boolean; live: boolean; past: boolean; card: boolean }): boolean => p.filling && !(p.picture && p.live) || p.card && !p.past;

/** #11376: the view a world opens on (arrival-shot.ts), Broadcast's first shot on every page: `since` when a viewer first saw it
 *  (its card gone; null: it is still behind it), `from` since when it is filmed. Once a page; its end is camera/first-move.ts's, and with that not loaded a cut after OVERVIEW_STANDS s. */
export type Overview = { view: { id: string; p: readonly number[]; target: readonly number[]; indoors?: true }; since: number | null; from: number };
/** Where the overview isn't made (a phone, quality-tier.ts `opensOnHeart`): the view of the world's own tour that is on screen as the page
 *  opens. Broadcast's first view shot, if it begins with one, is that view's push, from where it stands. */
export type FirstTour = { id: string; tour: true };
export const OVERVIEW_STANDS = 5;
/** A page is filmed at latest this long (s) after its card has gone; later the viewer was with another camera, and their
 *  first picture is behind them. */
export const OVERVIEW_LATE = 6;

/** The id of the view that is the page's first picture, as the rundown names it. */
export const FIRST = 'world:first';
export type FirstPicture = { eye: readonly number[]; target: readonly number[] };
/** Its push, `seconds` in: from the picture as it stands, ever slower, at most PUSH of the way. */
const PUSH = .2, PUSH_S = 40;
export function firstPose(v: FirstPicture, seconds: number): { position: [number, number, number]; target: [number, number, number]; fov: number } {
  const k = PUSH * (1 - Math.exp(-Math.max(0, seconds) / PUSH_S)), at = (i: number) => v.eye[i] + (v.target[i] - v.eye[i]) * k;
  return { position: [at(0), at(1), at(2)], target: [v.target[0], v.target[1], v.target[2]], fov: 45 };
}
