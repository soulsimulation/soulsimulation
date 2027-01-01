// The first picture on a slow line. A world's sculptures are planned from its snapshot, seconds before the engine's file and the stream's
// first state are in, and all of them together took the line from those two: a world with 72 MB of sculptures stood behind its cover for
// 66 s at 5 Mbit/s, for everything the cover waits for came last. So on a line this page has measured to be slow, sculptures wait for the
// stream's first state, and then come a few at a time in the order they were asked for, which is the plan's: what looks largest first.
// Any other line, and a phone (its poster is drawn from the snapshot, before the stream), goes as ever: everything at once.
import { whenMarked } from './arrival-marks.ts';
import { pageStreams } from './inline-config.ts';

/** Under this the line counts as slow, in bits a second; and how much must have come before it is judged. */
const SLOW_BPS = 12e6, ENOUGH_BYTES = 300e3;
/** Sculptures under way at once on a slow line. */
export const SLOW_AT_ONCE = 4;
/** A stream that never comes keeps the sculptures no longer than this. */
const HOLD_MS = 45_000;

type Came = { transferSize: number; requestStart: number; responseEnd: number };
/** Whether what has come so far (the page's own code, mostly) came over a slow line. Undefined: too little of it to tell, or a page from the cache. */
export function slowBy(came: readonly Came[]): boolean | undefined {
  let bytes = 0, from = Infinity, to = 0;
  for (const r of came) { if (!(r.transferSize > 0) || !(r.requestStart > 0) || !(r.responseEnd > r.requestStart)) continue; bytes += r.transferSize; from = Math.min(from, r.requestStart); to = Math.max(to, r.responseEnd); }
  return bytes < ENOUGH_BYTES ? undefined : bytes * 8000 / (to - from) < SLOW_BPS;
}
let slow: boolean | undefined;
/** Judged once, when it is first asked and there is enough to tell. `?slowline=0|1` to compare. */
export function slowLine(): boolean {
  if (slow !== undefined) return slow;
  if (typeof window === 'undefined' || typeof performance === 'undefined') return false;
  const asked = new URLSearchParams(location.search).get('slowline');
  if ((window as unknown as { __soulsPhased?: boolean }).__soulsPhased || !pageStreams) return (slow = false);
  slow = asked ? asked === '1' : slowBy(performance.getEntriesByType?.('resource') as PerformanceResourceTiming[] ?? []);
  return slow ?? false;
}

/** Gives out turns in the order asked, `most` at a time, from when `open` is there. */
export class Turns {
  private under = 0; private isOpen = false; private readonly line: (() => void)[] = []; private readonly most: number;
  constructor(open: Promise<unknown>, most: number) { this.most = most; void open.then(() => { this.isOpen = true; this.next(); }); }
  private next() { while (this.isOpen && this.under < this.most && this.line.length) { this.under++; this.line.shift()!(); } }
  /** `go` runs when the turn comes. The answer gives the turn back, or the place in the line; more than once does nothing more. */
  take(go: () => void): () => void {
    let had = false, over = false; const mine = () => { had = true; go(); }; this.line.push(mine); this.next();
    return () => { if (over) return; over = true; if (had) this.under--; else this.line.splice(this.line.indexOf(mine), 1); this.next(); };
  }
}
let turns: Turns | null = null;
/** A sculpture's request: at once, or on a slow line in its turn. */
export function sculptureTurn(go: () => void): () => void {
  if (!slowLine()) { go(); return () => {}; }
  turns ??= new Turns(Promise.race([whenMarked('stream-first-take'), whenMarked('first-live-frame'), whenMarked('card-done'), new Promise((ok) => setTimeout(ok, HOLD_MS))]), SLOW_AT_ONCE);
  return turns.take(go);
}
