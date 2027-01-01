import { activityWords, doingText } from '../places/place-names.ts';
import { pastLoad } from '../v2-engine/carry-page.ts';
import { loadWords, type Wound } from '../v2-engine/doing.ts';

type Past = Parameters<typeof pastLoad>[0];
/** #10989: the word of a Soul that had wound down at world µs `at`, by its body's own record of then; null when it was awake, or
 *  where the world did not say. */
function pastWound(past: Past, entity: string, at: number): Wound | null {
  const w = past?.carry(at);
  if (!w) return null;
  let of = nodeOf.get(w.bodies);
  if (!of || of.size !== w.bodies.size) nodeOf.set(w.bodies, of = new Map([...w.bodies].map(([node, id]) => [id, node])));
  const node = of.get(entity), said = node === undefined ? undefined : w.parts.recorded.nodeAt(node, at)?.windDown;
  return said && said.at <= at && said.word !== 'awake' ? said.word : null;
}
/** Each window's bodies by their entity ids, made once. */
const nodeOf = new WeakMap<object, Map<string, string>>();

/** What a Soul was doing at a past moment of `tick`s of `dt` seconds, in the words its live card and label use: that it had
 *  wound down (#10989), else a load it had its hands on (#10147), by the past's own record of the holds, else the activity its body is drawn with. */
export function pastDoing(past: Past, soul: { id: string; entityId: string }, activity: string | undefined, tick: number, dt: number): string {
  const at = Math.round(tick * dt * 1e6), wound = pastWound(past, soul.entityId, at);
  if (wound) return doingText(wound, activity, soul.id);
  const load = pastLoad(past, soul.entityId, at);
  return load ? doingText(loadWords(load, activity === 'walk'), activity, soul.id) : activityWords(activity, soul.id);
}

type Window = NonNullable<ReturnType<NonNullable<Parameters<typeof pastLoad>[0]>['carry']>> & { activity(id: string, tick: number): string | null };
/** #10151: the same for a reader without the picture (the side card, the follow chip). Null when the past at hand has no body of that
 *  Soul at the moment: nothing is said then. */
export function pastDoingAt(past: { carry(at: number): Window | null } | null, soul: { id: string; entityId: string }, tick: number, dt: number): string | null {
  const activity = past?.carry(Math.round(tick * dt * 1e6))?.activity(soul.entityId, tick) ?? null;
  return activity === null ? null : pastDoing(past, soul, activity || undefined, tick, dt) || null;
}
