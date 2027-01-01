// #6356: a part's own chunk (God Mode, sign-in, a camera planner) can fail to load in ordinary life: a flaky phone
// connection, or a page left open across a release whose old hashed chunk is no longer served. Its import is tried once
// more before it counts as failed, then reported through client-errors.ts. optional-part.tsx gives a React part its
// own boundary on top of this.
// On a page that takes its code from the CDN a failed part loads the page anew, from the origin (phased-entry.ts). Here only the last
// try may do that, and only while the cover is up: nobody has looked anywhere yet. Later the viewer would lose their place, their chat and
// their camera for one part, so the page stays and whoever asked says what is missing.
import { cardGone } from './arrival-marks.ts';
import { report } from './client-errors.ts';
import { loadAlone } from './quietly.ts';

/** How long a failed import waits before its one retry. */
export const RETRY_MS = 1000;
const reported = new WeakSet<object>();
export const errorText = (e: unknown) => e instanceof Error ? `${e.name}: ${e.message}` : typeof e;
/** A failure retryImport has already reported (a boundary that catches it does not report it again). */
export const importFailure = (e: unknown) => !!e && typeof e === 'object' && reported.has(e);

/** `load()`, tried once more after `wait` ms if it rejects (a list: once more after each); the last rejection is reported under `name` and rethrown. */
export async function retryImport<T>(name: string, load: () => Promise<T>, wait: number | readonly number[] = RETRY_MS): Promise<T> {
  const waits = typeof wait === 'number' ? [wait] : wait;
  for (let i = 0; ; i++) {
    try { return await loadAlone(load, () => i < waits.length || cardGone(Infinity)); }
    catch (e) {
      if (i < waits.length) { await new Promise<void>((r) => { const t = setTimeout(r, waits[i]) as { unref?: () => void }; t.unref?.(); }); continue; }   // (the wait holds no process open: a test that made a part without a page ends when it is done)
      report('js', `${name} did not load: ${errorText(e)}`, name);
      if (e && typeof e === 'object') reported.add(e);
      throw e;
    }
  }
}
