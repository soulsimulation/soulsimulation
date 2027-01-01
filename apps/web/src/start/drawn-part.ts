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
export const PLAINER = 'Some movements are drawn more simply: a small part of this page did not load. Reload the page to get it.', SAID_MS = 30_000;

/** Whether this page has a viewer to tell. Not one that is a picture or is recorded (`?shot`, `?feed`, `?track`, a live stream's `?stream`, a browser
 *  driven by a tool, as the films are taken), and not one inside another page: the line never stands in a film. */
export function tellsViewer(o: { search: string; webdriver?: boolean; framed: boolean }): boolean {
  const q = new URLSearchParams(o.search);
  return !o.webdriver && !o.framed && !['shot', 'feed', 'track', 'stream'].some((k) => q.has(k));
}
let said = false;
/** One line under the top bar's own notes, clear of the chip at the foot of a phone (Broadcast's Follow). It takes no touch: whatever lies under it gets it. */
function say() {
  if (said || typeof document === 'undefined' || !tellsViewer({ search: location.search, webdriver: navigator.webdriver, framed: window.self !== window.top })) return;
  said = true;
  void whenMarked('card-done').then(() => {
    const line = document.createElement('div'); line.className = 'part-missing'; line.setAttribute('role', 'status'); line.textContent = PLAINER;
    (document.querySelector('.human-world') ?? document.body).append(line); setTimeout(() => line.remove(), SAID_MS);
  });
}
/** `load()`; where it fails because the browser is offline, once more when it says it is online again. */
const onceOnline = <T>(load: () => Promise<T>): Promise<T> => load().catch(async (e: unknown) => {
  if (typeof window === 'undefined' || navigator.onLine !== false) throw e;
  await new Promise<void>((back) => window.addEventListener('online', () => back(), { once: true }));
  return load();
});
/** The part, or null when it did not come for good. Never rejects. `name`: what a report calls it. */
export const drawnPart = <T>(name: string, load: () => Promise<T>, again: readonly number[] = AGAIN_MS): Promise<T | null> =>
  retryImport(name, () => onceOnline(() => loadAlone(load)), again).catch(() => { say(); return null; });
