// #10682: the time panel's timeline, apart from its drawing: which span of the world's time it shows, where its bars and
// its hour marks stand, and where a step lands. Times are world µs.
import type { Busy } from '../v2-engine/history-activity.ts';

const MIN = 60_000_000, HOUR = 60 * MIN, DAY = 24 * HOUR;
export type Range = 'hours' | 'day' | 'week' | 'all';
export const RANGES: readonly { id: Range; name: string; us: number }[] = [
  { id: 'hours', name: '3 hours', us: 3 * HOUR }, { id: 'day', name: 'Day', us: DAY }, { id: 'week', name: 'Week', us: 7 * DAY }, { id: 'all', name: 'All', us: Infinity }];
/** The ranges a world of this age has a use for: none wider than its life but All. */
export const rangesFor = (first: number, now: number) => RANGES.filter((r, i) => i === 0 || r.us === Infinity ? r.us !== Infinity || now - first > RANGES[0].us : r.us < now - first);

export type Span = { from: number; to: number };
/** The span of `range` that shows the moment `at`: the newest, up to now, when the moment is in it, else one with the moment
 *  in its middle. `held`: the span shown before, kept while the moment is still inside it, so nothing slides under the hand. */
export function spanAt(range: Range, at: number, first: number, now: number, held?: Span | null): Span {
  const wide = RANGES.find((r) => r.id === range)!.us, life = Math.max(now - first, MIN);
  if (wide >= life) return { from: now - life, to: now };
  if (at >= now - wide && !(held && held.to < now - MIN && at >= held.from && at <= held.to)) return { from: now - wide, to: now };
  if (held && Math.abs(held.to - held.from - wide) < 1 && at >= held.from && at <= held.to) return held;
  const from = Math.max(first, Math.min(now - wide, at - wide / 2));
  return { from, to: from + wide };
}
/** Whether a span runs up to now. */
export const upToNow = (s: Span, now: number) => s.to >= now - MIN;

/** The bars of a span: how much happened in each stretch of it, 0 to 1 (a root, so a quiet minute still shows beside a
 *  crowd). `slot`: how long each of `busy` is. At most `most` bars, none shorter than a slot. */
export function barsOf(busy: readonly Busy[], s: Span, slot: number, most = 72): { from: number; to: number; h: number }[] {
  const each = slot * Math.max(1, Math.ceil((s.to - s.from) / slot / most)), sums = new Map<number, number>();
  for (const b of busy) if (b.at + slot > s.from && b.at < s.to) { const i = Math.floor(b.at / each); sums.set(i, (sums.get(i) ?? 0) + b.n); }
  const top = Math.sqrt(Math.max(1, ...sums.values()));
  return [...sums].sort((a, b) => a[0] - b[0]).map(([i, n]) => ({ from: Math.max(s.from, i * each), to: Math.min(s.to, (i + 1) * each), h: Math.sqrt(n) / top }));
}

/** How far the clock of `zone` (the viewer's without one) is ahead of UTC at `us`, µs. */
export function zoneOffset(us: number, zone?: string | null): number {
  const d = new Date(Math.floor(us / 1e6) * 1000);
  try {
    if (zone) {
      const p = Object.fromEntries(new Intl.DateTimeFormat('en-US', { timeZone: zone, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric' }).formatToParts(d).map((x) => [x.type, Number(x.value)]));
      return (Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute, p.second) - d.getTime()) * 1000;
    }
  } catch { /* an unknown zone: the viewer's */ }
  return -d.getTimezoneOffset() * MIN;
}
/** The marks under a span: whole hours or days of its clock, few enough to read; `days`: they are said as days. */
export function marksOf(s: Span, zone?: string | null): { at: number[]; days: boolean } {
  const each = [HOUR / 4, HOUR / 2, HOUR, 3 * HOUR, 6 * HOUR, DAY, 2 * DAY, 7 * DAY, 14 * DAY, 30 * DAY, 90 * DAY, 365 * DAY].find((x) => (s.to - s.from) / x <= 4.5) ?? 3650 * DAY;
  const at: number[] = [], ahead = zoneOffset(s.from, zone);
  for (let t = Math.ceil((s.from + ahead) / each) * each - ahead; t <= s.to; t += each) at.push(t);
  return { at, days: each >= DAY };
}

/** Where a press at `f` (0 to 1) of the timeline goes: null is live, at its very end when that is now. */
export function pressed(f: number, s: Span, now: number): number | null {
  const at = s.from + Math.max(0, Math.min(1, f)) * (s.to - s.from);
  return upToNow(s, now) && f >= 0.985 ? null : Math.min(at, now);
}
/** Where a step of `by` µs from `at` goes, never before the world's first moment; null is live. */
export function stepped(at: number, by: number, first: number, now: number): number | null {
  return at + by >= now - 10_000_000 ? null : Math.max(first, at + by);
}

/** Whether a jump to `tick` has come to the screen: `shown` is what the page shows now, `before` what it showed when asked, `slack`
 *  how far either may have played on since, all in ticks. Not yet while it reads, nor while what it shows is still the moment
 *  from before: the present goes on by itself while the past is read. Where nothing was recorded it is the nearest moment. */
export const comeTo = (tick: number, shown: number | null, before: number | null, loading: boolean, slack: number): boolean =>
  !loading && shown !== null && (Math.abs(shown - tick) <= slack || before === null || Math.abs(shown - before) > slack);
