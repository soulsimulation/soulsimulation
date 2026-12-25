// #10212: while the arrival card is up the page often draws nothing, and waits: for the stream, for files. Whatever the look has
// to make ready is worked on then, a little at a time, so that it stands there when the card goes, and the card goes no later.
import { arrivalOver, whenMarked } from '../../arrival-marks.ts';

/** A turn works no longer than this, and the page has at least as long again to itself; ms. */
export const BEHIND_MS = 10;
const REST_MS = 14;

/** Whether this is a `?shot` page, as LiveWorld.tsx reads it: for `beforeLink`, which is told nothing of the frames to come. Such a page does
 *  everything at once in its frames, so nothing is begun for it behind the card. */
export const shotPage = (search = globalThis.location?.search ?? '') => new URLSearchParams(search).has('shot');

/** Calls `step` in turns from now, or once the world stands in the scene, until the first live frame; returns what ends it.
 *  A step that throws is not called again: the frames do the work, as they would have. */
export function behindCard(from: 'start' | 'built', step: (until: number) => void): () => void {
  let own: typeof step | null = step, timer: ReturnType<typeof setTimeout> | undefined; // whoever waits for the mark keeps no closed view alive
  const turn = () => { if (!own || arrivalOver()) { own = null; return; } try { own(performance.now() + BEHIND_MS); } catch (e) { console.warn('look: not made ready behind the card:', e); return; } timer = setTimeout(turn, REST_MS); };
  if (!arrivalOver()) { if (from === 'start') turn(); else void whenMarked('entity-built').then(turn); }
  return () => { own = null; clearTimeout(timer); };
}
