// #10095: a sound that a thing's looks table ties to a named event ("when it is rung, a chime is heard once"). The world's
// record holds no such name: a form's `event` is a word in the kind's own entry, and what the record says is the set that
// the effect with that name makes. So the page hears the event by that set: the field, and the value where the entry
// writes one. Pure functions, read by the camera's world facts (which rows of a part strike) and the sound layer (when).
import { soundsOn, type Heard, type LookRow } from '../../../../packages/form-rules/src/looks.ts';

/** A set that names an event with a sound: the field's number, the value it is set to (null: moved `by`, so any). */
export type Strike = { field: number; to: number | null; sounds: Heard[] };
/** One thing heard once: at world time `at` (µs), at `place` (metres). */
export type Struck = { at: number; place: readonly [number, number, number]; sounds: readonly Heard[] };

type Effect = { change?: unknown; field?: unknown; to?: unknown; by?: unknown; event?: unknown };
/** The strikes of a kind's entry. An effect that sets a word or an argument is left out: the record's row does not give
 *  its value here (sound-record.ts), and a set to another value is another event. */
export function strikesOf(entry: { looks?: { table?: unknown }; forms?: unknown; state?: Record<string, { n?: number }> }): Strike[] {
  const table = (Array.isArray(entry?.looks?.table) ? entry.looks.table : []) as LookRow[], out: Strike[] = [];
  if (!table.some((r) => r?.do === 'sound' && r.event !== undefined)) return out;
  for (const form of Object.values((entry.forms ?? {}) as Record<string, { effects?: unknown }>)) for (const e of (Array.isArray(form?.effects) ? form.effects : []) as Effect[]) {
    const field = typeof e?.field === 'string' ? entry.state?.[e.field]?.n : undefined;
    if (e?.change !== 'set' || typeof e.event !== 'string' || field === undefined) continue;
    const to = typeof e.to === 'boolean' || typeof e.to === 'number' ? Number(e.to) : null;
    if (to === null && typeof e.by !== 'number') continue;
    const sounds = soundsOn(table, e.event).filter((h) => h.sound !== 'tune');   // a tune has a length: it follows a field
    if (sounds.length && !out.some((s) => s.field === field && s.to === to)) out.push({ field, to, sounds });
  }
  return out;
}

/** Longest gap between two looks that is still one stretch of time: a longer one (a tab asleep, a jump in a replay) is
 *  not caught up on. */
const GAP_US = 2_000_000;
/** What strikes in the world time since the last look, each once: after `from`, up to `now`. The first look (`from`
 *  null), a jump and a step back hear nothing: that was before anyone listened here. */
export const strikesDue = (struck: readonly Struck[], from: number | null, now: number): Struck[] =>
  (from === null || now < from || now - from > GAP_US ? [] : struck.filter((s) => s.at > from && s.at <= now));
