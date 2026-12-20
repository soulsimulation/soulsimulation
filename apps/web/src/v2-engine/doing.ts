// A Soul's words on its card and label (bridge.ts): its name, and what it is doing. Apart from the bridge so that the page's
// own words for a body's posture (place-names.ts) are these (#8874: and the bridge's chunk keeps room).

/** The name a body's card shows: its node's, else "Soul" and the node's number. */
export const nameOf = (id: string, n: { name?: string | null }) => n.name ?? `Soul ${id.split('.').pop()}`;
/** What a Soul is doing, derived from the copy as the v2 page derives its status (v2/web/src/souls/souls.ts), never sent. */
export type Doing = 'speaking' | 'walking' | 'standing' | Wound | (typeof DOING)[keyof typeof DOING] | `aboard — takes off in\u00a0${number}\u00a0s`;
/** The world's wind-down words (B16). */
export type Wound = 'idle' | 'zombie' | 'asleep';
/** The wind-down word of each of the world's records of it, by the record's name; `awake` ends it. */
export const WOUND = new Map<string, Wound | 'awake'>([['souls:awake', 'awake'], ['souls:idle', 'idle'], ['souls:zombie', 'zombie'], ['souls:asleep', 'asleep']]);
/** Walking while its track has a sample within this long of the time shown (souls.ts WALKING_US). */
const WALKING_US = 1_000_000;
/** What the card and label say for the activity the body is drawn with (takes.ts `activityAt`): first day, 25 Nov, they
 *  said "Seated" for a rider standing in a balloon's basket and "Standing" for a dancer. */
export const DOING = {
  sit: 'sitting', lie: 'lying down', ride: 'riding', 'climb-up': 'climbing', 'climb-down': 'climbing down', dance: 'dancing', read: 'reading', 'jumping-jacks': 'exercising',
  pushups: 'exercising', situps: 'exercising', yoga: 'doing yoga', stretch: 'stretching',
} as const;

/** Speaking while a sentence of its own is on at `t`; then the world's wind-down word (B16); then what its drawn
 *  `activity` at `t` is (riding, sitting, lying down, dancing, exercising, reading…; sitting while in a slot when no
 *  activity is given); walking while it has a sample ahead of `t` or within the last second; else standing. */
export function doingOf(n: { slot: number | null } | null, samples: readonly { at: number }[], t: number, speaking: boolean, wound: { at: number; word: Wound | 'awake' } | undefined, activity?: string, takesOffIn?: number): Doing {
  if (speaking) return 'speaking';
  if (wound && wound.at <= t && wound.word !== 'awake') return wound.word;
  // First-day round 4: aboard a balloon still at its stop, it says so and when it takes off; "riding" once under way
  if (activity === 'ride' && takesOffIn !== undefined) return `aboard — takes off in\u00a0${takesOffIn}\u00a0s`; // "in N s" stays on one line
  const shown = activity !== undefined ? DOING[activity as keyof typeof DOING] : n && n.slot !== null ? DOING.sit : undefined;
  if (shown) return shown;
  if (activity === 'walk') return 'walking';
  const last = samples[samples.length - 1];
  return samples.length > 1 && last && last.at > t - WALKING_US ? 'walking' : 'standing';
}
