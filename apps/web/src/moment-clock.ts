// Gene (24 Nov): the world page has one clock, the moment you are watching. On a moved world a take tick is world time,
// TICK_US µs a tick since the Unix epoch, so the moment's clock is the real time it happened: Back 1 min moves it back
// exactly one minute. The time panel and the "● Earlier · <clock>" pill both read it from here.

/** The moment's time of day, to the second ("4:31:07 PM") or, without `seconds`, the minute, in `zone` (a real-time
 *  world's own time zone) or the viewer's. */
export function momentClock(ms: number, zone?: string | null, locale?: string, seconds = true): string {
  if (!Number.isFinite(ms)) return '';
  const parts: Intl.DateTimeFormatOptions = { hour: 'numeric', minute: '2-digit', ...(seconds ? { second: '2-digit' } : {}) };
  try { return new Date(ms).toLocaleTimeString(locale, { ...parts, ...(zone ? { timeZone: zone } : {}) }); }
  catch { return new Date(ms).toLocaleTimeString(locale, parts); }
}

/** The moment's day ("Tue, Nov 24"), in the same zone as its clock. */
export function momentDay(ms: number, zone?: string | null, locale?: string): string {
  if (!Number.isFinite(ms)) return '';
  try { return new Date(ms).toLocaleDateString(locale, { weekday: 'short', month: 'short', day: 'numeric', ...(zone ? { timeZone: zone } : {}) }); }
  catch { return new Date(ms).toLocaleDateString(locale, { weekday: 'short', month: 'short', day: 'numeric' }); }
}

/** The short name of the zone a clock is shown in at a moment ("PST", "PDT", or "GMT+1" where English has no short one):
 *  `zone`'s, or the viewer's. English in every locale: elsewhere the same zone is only "GMT-8". */
export function zoneName(ms: number, zone?: string | null): string {
  const name = (z?: string) => new Intl.DateTimeFormat('en-US', { timeZoneName: 'short', timeZone: z }).formatToParts(new Date(ms)).find((p) => p.type === 'timeZoneName')?.value ?? '';
  if (!Number.isFinite(ms)) return '';
  try { return name(zone ?? undefined); } catch { return name(); }
}

/** #10378: the words for a moment shown as the world was at an earlier minute, `was` (the world no longer keeps what
 *  happened between them): "as it was at 3:00 PM", with the day when that is not the moment's own. */
export function asItWasAt(was: number, ms: number, zone?: string | null, locale?: string): string {
  if (!Number.isFinite(was)) return '';
  const day = momentDay(was, zone, locale);
  return `as it was at ${momentClock(was, zone, locale, false)}${day === momentDay(ms, zone, locale) ? '' : ` on ${day}`}`;
}

/** How long before `now` the moment is, in words ("3 min ago", "2 h 5 min ago"); '' within ten seconds of now. */
export function momentAgo(ms: number, now: number): string {
  const s = Math.round((now - ms) / 1000);
  if (!Number.isFinite(s) || s < 10) return '';
  if (s < 60) return `${s} s ago`;
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min ago`;
  const h = Math.floor(m / 60), d = Math.floor(h / 24);
  if (d >= 2) return `${d} days ago`;
  return m % 60 ? `${h} h ${m % 60} min ago` : `${h} h ago`;
}
