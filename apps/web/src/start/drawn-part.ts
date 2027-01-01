// Small parts that say how a body is drawn (a hug, hands on a lap, a held guitar): fetched once somebody does it, so the first picture waits for none of
// them. Until one is here, or without it, that body is drawn more plainly. So one that doesn't come must not load the page anew, where the viewer loses
// where they had looked (#11100): it is asked for again, quietly. After the last try (on the day of a release its old name may be gone) the page
// goes on without it and says so once, for all such parts together.
import { whenMarked } from './arrival-marks.ts';
import { onAir } from './on-air.ts';
import { loadAlone } from './quietly.ts';
import { retryImport } from './retry-import.ts';

/** How long before it is asked for the second and the third time, ms. */
export const AGAIN_MS = [1_000, 5_000] as const;
/** What the viewer reads, and how long it stays once the world is in view, ms. */
export const PLAINER = 'Some things here are drawn more simply: a small part of this page did not load. Reload the page to get it.', SAID_MS = 30_000;
/** The same place, where nothing has failed: the world is there before the code that draws people (a slow line, or a file that hangs). */
export const COMING = 'The people here are still loading. Until then, simple figures stand in for them.';

/** Whether this page has a viewer to tell. Not one that is a picture or is recorded (`?shot`, `?feed`, `?track`, a live stream's `?onair`, or `?stream` as
 *  older copies of the stream tool ask, a browser driven by a tool, as the films are taken), and not one inside another page: the line never stands in a film. */
export function tellsViewer(o: { search: string; webdriver?: boolean; framed: boolean }): boolean {
  const q = new URLSearchParams(o.search);
  return !o.webdriver && !o.framed && !onAir(o.search) && !['shot', 'feed', 'track', 'stream'].some((k) => q.has(k));
}
const said = new Set<string>(); let last: HTMLElement | null = null;
/** One line under the top bar's own notes, clear of the chip at the foot of a phone (Broadcast's Follow). It takes no touch: whatever lies under it gets it. */
export function say(text = PLAINER, still = () => true) {
  if (said.has(text) || typeof document === 'undefined' || !tellsViewer({ search: location.search, webdriver: navigator.webdriver, framed: window.self !== window.top })) return;
  said.add(text);
  void whenMarked('card-done').then(() => {
    if (!still()) return;   // (true when it was asked for, not any more when the cover goes)
    last?.remove(); const line = last = document.createElement('div'); line.className = 'part-missing'; line.setAttribute('role', 'status'); line.textContent = text;
    (document.querySelector('.human-world') ?? document.body).append(line); setTimeout(() => line.remove(), SAID_MS);
  });
}
/** `load()`; where it fails because the browser is offline, once more when it says it is online again. */
const offline = () => typeof window !== 'undefined' && navigator.onLine === false;
const onceOnline = <T>(load: () => Promise<T>): Promise<T> => loadAlone(load, offline).catch(async (e: unknown) => {
  if (!offline()) throw e;
  await new Promise<void>((back) => window.addEventListener('online', () => back(), { once: true }));
  return load();
});
/** The part, or null when no try brought it. Never rejects. `name`: what a report calls it. */
export const drawnPart = <T>(name: string, load: () => Promise<T>, again: readonly number[] = AGAIN_MS): Promise<T | null> =>
  picturePart(name, () => loadAlone(load), again).catch(() => null);
/** A part without which the picture is wrong, not only plainer: how people are made, the looks of Souls, the look of a world, a site being built.
 *  Asked for as often. The last failure is its caller's, who goes on without it: while the cover is up the page is loaded anew for it, as before
 *  (retry-import.ts); once the viewer sees the world the page stays, and the same line says so. */
export const picturePart = <T>(name: string, load: () => Promise<T>, again: readonly number[] = AGAIN_MS): Promise<T> =>
  retryImport(name, () => onceOnline(load), again).catch((e: unknown) => { say(); throw e; });
/** A part that did not come is not asked for again for so long, and no more at all this long after it first did not come, ms. */
export const REST_MS = 60_000, ASKED_MS = 600_000;
/** A part that many ask for, some of them at every picture (each simple figure wants the code that draws it): one asking serves them all. When it did not
 *  come, whoever asks in the next minute gets that same answer and no request; ten minutes later the page has stopped asking. `rests`: that is so now. */
export function sharedPart<T>(name: string, load: () => Promise<T>, again?: readonly number[]): (() => Promise<T>) & { rests(): boolean } {
  let going: Promise<T> | null = null, first = 0, until = 0;
  const rests = () => performance.now() < until;
  return Object.assign(() => {
    if (until && !rests()) until = 0, going = null;   // (one that came stays)
    return going ??= picturePart(name, load, again).catch((e: unknown) => { const now = performance.now(); first ||= now; until = now - first < ASKED_MS ? now + REST_MS : Infinity; throw e; });
  }, { rests });
}
