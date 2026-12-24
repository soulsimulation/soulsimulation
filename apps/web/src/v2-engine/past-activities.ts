// #10151: what each body of a past window was doing, for who asks without the picture (the side card, the follow chip).
import type { RecordedChunk } from './takes.ts';

type Change = [tick: number, id: string, field: string, value: unknown];
/** Reads `id`'s activity at `tick` out of `chunks`, as the picture drawn from them has it (`sampleTake`): '' for a body with none, null
 *  where they hold no body of it. Keeps each body's changes only, never the chunks: a window of those is megabytes. */
export function activitiesOf(chunks: readonly RecordedChunk[]): (id: string, tick: number) => string | null {
  const whole: [number, number][] = [], runs = new Map<string, { at: number[]; is: (string | null)[] }>();
  /** From `at` on it is `is`; told again for the same tick, the last word holds. */
  const say = (id: string, at: number, is: string | null) => {
    let r = runs.get(id); if (!r) runs.set(id, r = { at: [], is: [] });
    if (r.at.at(-1) === at) { r.at.pop(); r.is.pop(); }
    if (r.is.at(-1) !== is) { r.at.push(at); r.is.push(is); }
  };
  for (const c of [...chunks].sort((a, b) => a.fromTick - b.fromTick)) {
    const { tracks, changes } = c.take as { tracks: Record<string, unknown[]>; changes: Change[] }, last = whole.at(-1);
    if (last && c.fromTick <= last[1]) last[1] = Math.max(last[1], c.toTick); else whole.push([c.fromTick, c.toTick]);
    const now = new Map<string, { here: boolean; does: string }>();
    for (const id of runs.keys()) say(id, c.fromTick, null);
    for (const [t, id, field, value] of changes) {
      if ((field !== 'present' && field !== 'activity') || !Object.hasOwn(tracks, id)) continue;
      let n = now.get(id); if (!n) now.set(id, n = { here: false, does: '' });
      if (field === 'present') n.here = value === true; else n.does = typeof value === 'string' ? value : '';
      say(id, c.fromTick + t, n.here ? n.does : null);
    }
  }
  return (id, tick) => {
    const r = whole.some(([from, to]) => from <= tick && tick <= to) ? runs.get(id) : undefined;
    let i = r ? r.at.length - 1 : -1; while (i >= 0 && r!.at[i] > tick) i--;
    return i < 0 ? null : r!.is[i];
  };
}
