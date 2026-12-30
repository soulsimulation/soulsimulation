// #12168: a world that starts makes its history again from its first record, some minutes for a long day. Until then a day's
// index may lack minutes, and it says which times that is so for (history-keys.ts `unsure`). The page never shows an
// older minute for such a moment: it says that the moment is not there yet, keeps the picture and the clock it has, and
// goes to the moment by itself once it is there.

const NOT_YET = 'history: the world has not made this moment again yet';
/** What a seek to such a moment fails with; it comes from the worker as its message alone. */
export const notYetError = () => new Error(NOT_YET);
export const notYet = (e: unknown): boolean => e instanceof Error && e.message === NOT_YET;

/** What the viewer reads meanwhile. */
export const NOT_YET_SAID = "That moment isn't ready yet. The world has just started and is putting its past back together; it will show here by itself.";

/** Asks `look` again every `ms` until the moment is there, or cannot be read for another reason; false once `signal` ends it. */
export async function onceThere(look: () => Promise<unknown>, signal: AbortSignal, ms = 3000): Promise<boolean> {
  while (!signal.aborted) {
    await new Promise((ok) => setTimeout(ok, ms));
    if (signal.aborted) break;
    try { await look(); return !signal.aborted; } catch (e) { if (!notYet(e)) return !signal.aborted; }
  }
  return false;
}

let awaited: { signal: AbortSignal; shown: Promise<boolean | null> } | null = null;
/** The wait for a moment that is not there yet, for whoever says so (the time panel, a link's landing): true once it is shown;
 *  false when the world has made that time again and there is nothing to show, or it cannot be read; null when the viewer went elsewhere. */
export const awaitedMoment = () => (awaited && !awaited.signal.aborted ? awaited.shown : null);
/** Waits until `look` no longer finds the moment missing, then goes there: `go` says whether it is shown (null: the viewer went elsewhere meanwhile). */
export function awaitMoment(look: () => Promise<unknown>, go: () => Promise<boolean | null>, signal: AbortSignal, ms?: number): void {
  const mine: NonNullable<typeof awaited> = { signal, shown: onceThere(look, signal, ms).then(async (there) => {
    if (!there) return null;
    const shown = await go(), next = awaited;
    if (next && next !== mine) return next.shown; // going there found another part of it missing: that wait's answer
    if (next === mine) awaited = null;
    return shown;
  }) };
  awaited = mine;
}
