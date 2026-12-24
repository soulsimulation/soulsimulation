import { sampleOne } from '../../../mars/viewer/engine/take/replay.ts';
import { chunkAt, type Chunk } from './WorldGeometry.ts';
import { activityWords, doingText } from './place-names.ts';
import { pastLoad } from './v2-engine/carry-page.ts';
import { loadWords } from './v2-engine/doing.ts';

/** What a Soul was doing at a past moment of `tick`s of `dt` seconds, in the words its live card and label use: a load it had its
 *  hands on (#10147), by the past's own record of the holds, else the activity its body is drawn with. */
export function pastDoing(past: Parameters<typeof pastLoad>[0], soul: { id: string; entityId: string }, activity: string | undefined, tick: number, dt: number): string {
  const load = pastLoad(past, soul.entityId, Math.round(tick * dt * 1e6));
  return load ? doingText(loadWords(load, activity === 'walk'), activity, soul.id) : activityWords(activity, soul.id);
}

type Window = NonNullable<ReturnType<NonNullable<Parameters<typeof pastLoad>[0]>['carry']>> & { chunks: readonly { fromTick: number; toTick: number; take: unknown }[] };
/** #10151: the same for a reader without the picture (the side card, the follow chip): the activity out of the recorded chunk the
 *  picture is drawn from. Null when the past at hand has no body of that Soul at the moment: nothing is said then. */
export function pastDoingAt(past: { carry(at: number): Window | null } | null, soul: { id: string; entityId: string }, tick: number, dt: number): string | null {
  const c = chunkAt((past?.carry(Math.round(tick * dt * 1e6))?.chunks ?? []) as readonly Chunk[], tick);
  const body = c?.exact ? sampleOne(c.chunk.take, soul.entityId, (tick - c.chunk.fromTick) * c.chunk.take.dt) : undefined;
  return body ? pastDoing(past, soul, body.activity, tick, dt) || null : null;
}
