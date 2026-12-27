// #10682: when something happened in a world, for the time panel's bars and its steps from one busy stretch to the next.
// The world's history export counts its public events: a slot of ten minutes in a day's object, a slot a day in a year's
// (history-keys.ts). What the sky does by itself (light, weather, a new day) is told of an empty world too, so it is not
// counted here. Read only while the panel is open; nothing here draws.
import { decode } from 'cborg';
import { DAY_US, dayCountsKey, dayIndexKey, dayIndexOf, yearCountsKey } from './history-keys.ts';

export const SLOT_US = 600_000_000;
const YEAR_DAYS = 365;
/** Quiet slots inside one stretch: a longer silence (half an hour) ends it. */
const QUIET_SLOTS = 2;
const SKY = new Set(['souls:light-changed', 'souls:weather-changed', 'souls:new-day']);

/** How many events a span of world time held: from `at` (µs) on, `n` of them. */
export type Busy = { at: number; n: number };

/** The slots of a counts object (`{4: [kind, ...], 5: [[slot, kind number, count], ...]}`) in which something happened,
 *  in order: the object begins at `from` µs and a slot is `slot` µs. */
export function busyOf(obj: unknown, from: number, slot: number): Busy[] {
  if (!(obj instanceof Map)) return [];
  const kinds = (obj.get(4) ?? []) as string[], sums = new Map<number, number>();
  for (const [i, kind, n] of (obj.get(5) ?? []) as number[][]) if (n > 0 && !SKY.has(kinds[kind])) sums.set(i, (sums.get(i) ?? 0) + Number(n));
  return [...sums].sort((a, b) => a[0] - b[0]).map(([i, n]) => ({ at: from + i * slot, n }));
}

/** Where each busy stretch of `slots` (in order, a slot SLOT_US long) begins. */
export function stretches(slots: readonly Busy[]): number[] {
  return slots.filter((s, i) => i === 0 || s.at - slots[i - 1].at > (QUIET_SLOTS + 1) * SLOT_US).map((s) => s.at);
}

type Read = (key: string) => Promise<Uint8Array | null>;
const over = (base: string): Read => async (key) => {
  const r = await fetch(new URL(key, base), { signal: AbortSignal.timeout(20_000) });
  if (r.status === 404) return null;
  if (!r.ok) throw new Error(`history: ${r.status} reading ${key}`);
  return new Uint8Array(await r.arrayBuffer());
};

export class HistoryActivity {
  private readonly read: Read;
  private readonly clock: () => number;
  private readonly kept = new Map<string, { at: number; got: Promise<unknown> }>();
  constructor(base: string, read: Read = over(base), clock: () => number = Date.now) { this.read = read; this.clock = clock; }

  /** The object at `key`, decoded: kept, but one still being written (`open`) only half a minute, and a failed read not. */
  private object(key: string, open: boolean): Promise<unknown> {
    const old = this.kept.get(key);
    if (old && (!open || this.clock() - old.at < 30_000)) return old.got;
    const got = this.read(key).then((b) => (b ? decode(b, { useMaps: true }) as unknown : null));
    this.kept.set(key, { at: this.clock(), got });
    got.catch(() => { if (this.kept.get(key)?.got === got) this.kept.delete(key); });
    return got;
  }
  private async day(day: number, now: number): Promise<Busy[]> {
    // the day before now's too: its last counts are written once a later day's event comes
    return busyOf(await this.object(dayCountsKey(day), day >= Math.floor(now / DAY_US) - 1), day * DAY_US, SLOT_US);
  }
  /** The busy slots from `from` to `to` (µs), ten minutes each. */
  async slots(from: number, to: number, now: number): Promise<Busy[]> {
    const last = Math.floor(Math.min(to, now) / DAY_US), days: number[] = [];
    for (let d = Math.max(0, Math.floor(from / DAY_US)); d <= last; d++) days.push(d);
    return (await Promise.all(days.map((d) => this.day(d, now)))).flat().filter((s) => s.at + SLOT_US > from && s.at < to);
  }
  /** The busy days from `from` (µs, the world's first moment) to now, a day each. */
  async days(from: number, now: number): Promise<Busy[]> {
    const top = Math.floor(now / DAY_US / YEAR_DAYS), years: number[] = [];
    for (let y = Math.max(0, Math.floor(from / DAY_US / YEAR_DAYS)); y <= top; y++) years.push(y);
    return (await Promise.all(years.map(async (y) => busyOf(await this.object(yearCountsKey(y), y === top), y * YEAR_DAYS * DAY_US, DAY_US)))).flat();
  }
  /** Where the slot at `at` has its first recorded minute: a stretch is entered there, not up to ten minutes before it. */
  private async firstMinute(at: number, now: number): Promise<number> {
    const day = Math.floor(at / DAY_US), ix = await this.object(dayIndexKey(day), day >= Math.floor(now / DAY_US) - 1).catch(() => null);
    const start = ix instanceof Map ? dayIndexOf(ix as Map<number, unknown>).find(([t]) => t >= at && t < at + SLOT_US)?.[0] : undefined;
    return start ?? at;
  }
  /** Where the stretch before the moment `at` begins (its own, when `at` is well into one), or the one after it; null: none. */
  async step(way: -1 | 1, at: number, first: number, now: number): Promise<number | null> {
    const today = Math.floor(at / DAY_US), all = (await this.days(first, now)).map((d) => Math.floor(d.at / DAY_US)), days = all.filter((d) => (way < 0 ? d <= today : d >= today));
    if (way < 0) days.reverse();
    // a stretch may have begun the day before: that day is read with it, so midnight does not begin a new one
    // (#11274: if anything happened on it: a world's first day has none before it)
    for (const d of days) {
      const starts = stretches([...all.includes(d - 1) ? await this.day(d - 1, now) : [], ...await this.day(d, now)]).filter((s) => s >= d * DAY_US);
      for (const s of way < 0 ? starts.reverse() : starts) {
        if (way < 0 ? s > at : s + SLOT_US < at) continue;
        const m = await this.firstMinute(s, now);
        if (way < 0 ? m < at - 30_000_000 : m > at + 1_000_000) return m;
      }
    }
    return null;
  }
}
