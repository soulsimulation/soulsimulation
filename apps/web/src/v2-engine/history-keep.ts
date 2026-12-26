// #6357: what the history reader keeps between seeks. A read that failed is not kept: the viewer's next seek asks again
// (that is the retry; nothing retries behind it). A read that truly found nothing (a 404) is an answer and may be kept.
// Used by the history worker (the header, the engine library, the day indexes, the last minute read) and the page's reader (the first moment).

/** The kept promise of `load`, forgotten when it rejects, so the next call loads again. The call that starts a load
 *  gives its arguments; while one is kept, later calls' arguments are not read. */
export function once<A extends unknown[], T>(load: (...a: A) => Promise<T>): (...a: A) => Promise<T> {
  let kept: Promise<T> | null = null;
  return (...a) => {
    if (kept) return kept;
    const p = (kept = (async () => load(...a))());
    p.catch(() => { if (kept === p) kept = null; });
    return p;
  };
}

/** A world day's index, kept: today's (the day of the world's now, still being written) only `fresh` ms, as now; a past
 *  day's for good once it resolved, to an index or to a true "none". A rejection is forgotten, so the next ask reads it
 *  again. `forget` has a day's read again whatever its age. `now` is the wall clock in ms. `kept`: what was read of a day
 *  last, whatever its age, if it is `enough` for the one who asks. */
export function dayKeeper<A extends unknown[], T>(load: (day: number, ...a: A) => Promise<T>, now: () => number, fresh = 5000):
  ((day: number, today: number, ...a: A) => Promise<T>) & { forget: (day: number) => void; kept: (day: number, enough: (t: T) => boolean) => T | undefined } {
  const days = new Map<number, { p: Promise<T>; at: number; got?: { t: T } }>();
  const read = (day: number, today: number, ...a: A) => {
    const kept = days.get(day);
    if (kept && (day < today || now() - kept.at < fresh)) return kept.p;
    const entry: { p: Promise<T>; at: number; got?: { t: T } } = { p: (async () => load(day, ...a))(), at: now(), ...(kept?.got ? { got: kept.got } : {}) };
    days.set(day, entry);
    entry.p.then((t) => { entry.got = { t }; }, () => { if (days.get(day) === entry) days.delete(day); });
    return entry.p;
  };
  return Object.assign(read, {
    forget: (day: number) => { days.delete(day); },
    kept: (day: number, enough: (t: T) => boolean) => { const got = days.get(day)?.got; return got && enough(got.t) ? got.t : undefined; },
  });
}

export type LastKept<T> = { (key: string): Promise<T> | undefined; (key: string, load: () => Promise<T>): Promise<T> };
/** One answer, by its name: what was read last. `(key)` gives it when it is `key`'s; `(key, load)` reads it when it is
 *  not. It is let go when another is read, before that one is; `ms` after it was last asked for; and once it failed. */
export function lastKept<T>(ms: number): LastKept<T> {
  let kept: { key: string; p: Promise<T> } | null = null, end: ReturnType<typeof setTimeout> | undefined;
  return ((key: string, load?: () => Promise<T>) => {
    if (kept?.key !== key) {
      if (!load) return undefined;
      kept = null;
      const one = (kept = { key, p: (async () => load())() });
      one.p.catch(() => { if (kept === one) kept = null; });
    }
    clearTimeout(end); end = setTimeout(() => { kept = null; }, ms);
    (end as { unref?: () => void }).unref?.(); // a tool that plays a history in Node ends when it is done
    return kept!.p;
  }) as LastKept<T>;
}

/** What `find` finds in a day's index and `read` reads of it. A read that fails has the index read again, once (#10267):
 *  the world writes its open minute anew every few seconds and lets the older copy go a minute after the index names the
 *  newer, and an index may be older than that here (a tab that slept; a day that ended while its last minute was open). */
export async function named<F extends { day: number; key: string }, T>(
  find: () => Promise<F | null>, read: (key: string, found: F) => Promise<T>, forget: (day: number) => void,
): Promise<{ found: F; read: T } | null> {
  const found = await find();
  if (!found) return null;
  try { return { found, read: await read(found.key, found) }; } catch { forget(found.day); }
  const again = (await find()) ?? found;
  return { found: again, read: await read(again.key, again) };
}
