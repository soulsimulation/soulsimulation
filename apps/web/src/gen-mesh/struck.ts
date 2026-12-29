// #10095: a sound that a thing's looks table ties to a named event ("when it is rung, a chime is heard once"). The world's
// record holds no such name: a form's `event` is a word in the kind's own entry, and what the record says is the set that
// the effect with that name makes. So the page hears the event by that set: the field, and the value where the entry
// writes one. Pure functions, read by the camera's world facts (which rows of a part strike) and the sound layer (when).
import { soundsOn, type Heard, type LookRow } from '../../../../packages/form-rules/src/looks.ts';

/** A set of a field and what it sounds: the field's number, the value it is set to (null: any other), and nothing
 *  (`sounds` empty) where the record cannot say which event the set was. */
export type Strike = { field: number; to: number | null; sounds: readonly Heard[] };
/** One thing heard once: at world time `at` (µs), at `place` (metres). */
export type Struck = { at: number; place: readonly [number, number, number]; sounds: readonly Heard[] };

type Effect = { change?: unknown; field?: unknown; into_field?: unknown; to?: unknown; by?: unknown; event?: unknown; outcomes?: { set?: { field?: unknown }[] }[] };
/** The strikes of a kind's entry, a set to a written value before one to any. Only a form's `set` sounds. Two effects
 *  that make the same change and do not sound alike sound nothing: the record does not tell them apart. So a set to a
 *  word or an argument, a transfer and a draw count as a change to any value, without a sound. */
export function strikesOf(entry: { looks?: { table?: unknown }; forms?: unknown; state?: Record<string, { n?: number }> }): Strike[] {
  const table = (Array.isArray(entry?.looks?.table) ? entry.looks.table : []) as LookRow[], by = new Map<string, Strike>();
  if (!table.some((r) => r?.do === 'sound' && r.event !== undefined)) return [];
  const put = (name: unknown, to: number | null, sounds: readonly Heard[]) => {
    const field = typeof name === 'string' ? entry.state?.[name]?.n : undefined; if (field === undefined) return;
    const was = by.get(`${field}:${to}`);
    by.set(`${field}:${to}`, { field, to, sounds: was && JSON.stringify(was.sounds) !== JSON.stringify(sounds) ? [] : sounds });
  };
  for (const form of Object.values((entry.forms ?? {}) as Record<string, { effects?: unknown }>)) for (const e of (Array.isArray(form?.effects) ? form.effects : []) as Effect[]) {
    if (e?.change === 'set') {
      const to = typeof e.to === 'boolean' || typeof e.to === 'number' ? Number(e.to) : null, told = to !== null || typeof e.by === 'number';
      // a tune has a length: it follows a field, never an event
      put(e.field, to, told && typeof e.event === 'string' ? soundsOn(table, e.event).filter((h) => h.sound !== 'tune') : []);
    } else { for (const f of [e?.field, e?.into_field, ...(e?.outcomes ?? []).flatMap((o) => o.set ?? []).map((x) => x.field)]) put(f, null, []); }
  }
  const all = [...by.values()].sort((a, b) => Number(a.to === null) - Number(b.to === null));
  return all.some((x) => x.sounds.length) ? all : [];
}

/** How far a drawn thing's sound may be from where the world has it and still be the same thing's, on the ground, m. */
const SAME_PLACE = 1;
/** #10973: whether the world tells a thing's strokes itself: the entry's sound for its event is heard at the stroke's moment. The
 *  library def the thing may be drawn by has a sound of its own for the change of the same field, and that change is there
 *  as soon as the part has come, up to a second and a half before the stroke is shown; it is then not heard as well. */
export const toldBy = (struck: readonly Struck[], sound: string, at: readonly number[] | undefined): boolean =>
  !!at && struck.some((s) => Math.hypot(s.place[0] - at[0], s.place[2] - at[2]) <= SAME_PLACE && s.sounds.some((h) => h.sound === sound));

/** The latest a strike is still heard, after its moment: a still world is drawn on past its word, so a part may bring
 *  a moment already shown. An older one (a tab that slept, a jump) is let go. */
const LATE_US = 2_000_000;
/** Hears each strike once: `due(struck, now)` gives those whose moment has come since they were told. The first look
 *  hears nothing of what had struck before it. */
export class Strikes {
  private done = new WeakSet<Struck>();
  private looked = false;
  due(struck: readonly Struck[], now: number): Struck[] {
    const come = struck.filter((s) => s.at <= now && !this.done.has(s)), first = !this.looked;
    this.looked = true;
    for (const s of come) this.done.add(s);
    return first ? [] : come.filter((s) => now - s.at <= LATE_US);
  }
}

/** Hears the strokes of a past the page plays (#11033): those between the moment shown last and the one shown now. The first look, a
 *  jump and a step back hear nothing, nor does any `speed` but the world's own; what is played over again is heard again. */
export class StrikesThen {
  private last: number | null = null;
  due(struck: readonly Struck[] | null, now: number, speed = 1): Struck[] {
    const from = this.last;
    this.last = struck ? now : null;
    return !struck || speed !== 1 || from === null || now < from || now - from > JUMP_US ? [] : struck.filter((s) => from < s.at && s.at <= now);
  }
}
/** The furthest the time shown goes on between two looks when it plays: the sound layer looks several times a second. */
const JUMP_US = 1_000_000;
