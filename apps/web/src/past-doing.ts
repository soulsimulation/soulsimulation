import { activityWords, doingText } from './place-names.ts';
import { pastLoad } from './v2-engine/carry-page.ts';
import { loadWords } from './v2-engine/doing.ts';

/** What a Soul was doing at a past moment of `tick`s of `dt` seconds, in the words its live card and label use: a load it had its
 *  hands on (#10147), by the past's own record of the holds, else the activity its body is drawn with. */
export function pastDoing(past: Parameters<typeof pastLoad>[0], soul: { id: string; entityId: string }, activity: string | undefined, tick: number, dt: number): string {
  const load = pastLoad(past, soul.entityId, Math.round(tick * dt * 1e6));
  return load ? doingText(loadWords(load, activity === 'walk'), activity, soul.id) : activityWords(activity, soul.id);
}
