// Small parts that say how a body is drawn (a hug, hands on a lap, a held guitar): fetched once somebody does it, so the first picture waits for none of
// them. Until one is here, or without it, that body is drawn more plainly. So one that doesn't come must not load the page anew, where the viewer loses
// where they had looked (#11100): it is asked for again, quietly. After the last try (on the day of a release its old name can be gone for good) the page
// goes on without it and says so once, for all such parts together.
import { whenMarked } from './arrival-marks.ts';
import { loadAlone } from './quietly.ts';
import { retryImport } from './retry-import.ts';

/** How long before it is asked for the second and the third time, ms. */
export const AGAIN_MS = [1_000, 5_000] as const;
/** What the viewer reads, and how long it stays once the world is in view, ms. */
export const PLAINER = 'Some movements are drawn more simply: a small part of this page did not load · Reload the page', SAID_MS = 30_000;

let said = false;
function say() {
  if (said || typeof document === 'undefined') return; said = true;
  void whenMarked('card-done').then(() => {
    const line = document.createElement('button'); line.type = 'button'; line.className = 'part-retry part-retry-float'; line.textContent = PLAINER;
    line.onclick = () => location.reload(); document.body.append(line); setTimeout(() => line.remove(), SAID_MS);
  });
}
/** The part, or null when it did not come for good. Never rejects. `name`: what a report calls it. */
export const drawnPart = <T>(name: string, load: () => Promise<T>, again: readonly number[] = AGAIN_MS): Promise<T | null> =>
  retryImport(name, () => loadAlone(load), again).catch(() => { say(); return null; });
