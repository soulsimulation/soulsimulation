// #10212: while the arrival card is up the page often draws nothing, and waits: for the stream, for files. Whatever the look has
// to make ready is worked on then, a little at a time, so that it stands there when the card goes, and the card goes no later.
import { arrivalOver, whenMarked } from '../../arrival-marks.ts';
import { placedVersion } from '../../gen-mesh/placed-models.ts';
import type { LookTier } from './tiered.ts';

/** A turn works no longer than this, and the page has at least as long again to itself; ms. */
export const BEHIND_MS = 10;
const REST_MS = 14;

/** Whether this is a `?shot` page, as LiveWorld.tsx reads it: for `beforeLink`, which is told nothing of the frames to come. Such a page does
 *  everything at once in its frames, so nothing is begun for it behind the card. */
export const shotPage = (search = globalThis.location?.search ?? '') => new URLSearchParams(search).has('shot');

type Step = (until: number) => void;
/** Everybody who works behind the card shares its turns, one after another: each with turns of its own, four of them left the page no time
 *  for its own preparations, and the card would have gone later. */
let steps: Step[] = [], timer: ReturnType<typeof setTimeout> | undefined;
function run(step: Step, until: number) { try { step(until); } catch (e) { steps = steps.filter((s) => s !== step); console.warn('look: not made ready behind the card:', e); } }
function turn() {
  timer = undefined; if (arrivalOver()) { steps = []; return; }
  const until = performance.now() + BEHIND_MS;
  for (let n = steps.length; n > 0 && steps.length && performance.now() < until; n--) { const step = steps.shift()!; steps.push(step); run(step, until); }
  rest();
}
function rest() { if (steps.length) timer ??= setTimeout(turn, REST_MS); }

/** Calls `step` in turns from now, or once the world stands in the scene, until the first live frame; returns what ends it.
 *  A step that throws is not called again: the frames do the work, as they would have. */
export function behindCard(from: 'start' | 'built', step: (until: number) => void): () => void {
  let own: Step | null = (until) => step(until); // whoever waits for the mark keeps no closed view alive
  const begin = () => { if (!own || arrivalOver()) { own = null; return; } steps.push(own); run(own, performance.now() + BEHIND_MS); rest(); };
  if (!arrivalOver()) { if (from === 'start') begin(); else void whenMarked('entity-built').then(begin); }
  return () => { steps = steps.filter((s) => s !== own); own = null; };
}

/** What a frame may take for work that would be welcome soon, where `ms` is the share that leaves a usual frame alone: while the card is up
 *  nobody sees a frame, so it is a whole turn; then twice as much on a page that draws quickly, and half on one that is slow already.
 *  `dt`: seconds the last frame took. On a phone always `ms`: there the card is not to wait for any of this. */
export const frameShare = (ms: number, dt: number, tier: LookTier) => tier === 'phone' ? ms : !arrivalOver() ? Math.max(ms, BEHIND_MS) : dt < 0.012 ? 2 * ms : dt > 0.025 ? ms / 2 : ms;

/** When to walk the scene again: when a file was placed that nobody has looked at yet, and else every so often, for what moves tells nobody.
 *  While files come one after another, no more often than this; ms. */
const SOON_MS = 250;
export class LookAgain {
  private at = -Infinity; private placed = -1; private readonly every: number;
  constructor(every: number) { this.every = every; }
  /** Is it time? Then it counts as looked at. */
  due(now = performance.now()): boolean { if (now - this.at < (this.placed === placedVersion() ? this.every : SOON_MS)) return false; this.looked(now); return true; }
  /** Only for a file nobody has looked at yet. */
  dueForFile(now = performance.now()): boolean { return this.placed !== placedVersion() && this.due(now); }
  /** By the clock alone, whatever was placed. */
  dueByClock(now = performance.now()): boolean { if (now - this.at < this.every) return false; this.looked(now); return true; }
  looked(now = performance.now()) { this.at = now; this.placed = placedVersion(); }
  forget() { this.at = -Infinity; }
}
