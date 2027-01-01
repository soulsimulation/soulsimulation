// The first picture on a slow line. A world's sculptures are planned from its snapshot, seconds before the engine's file and the stream's
// first state are in, and all of them together took the line from those two: a world with 72 MB of sculptures stood behind its cover for
// 66 s at 5 Mbit/s, for everything the cover waits for came last. So on a line this page has measured to be slow, sculptures wait for the
// stream's first state, and then come a few at a time: behind the cover in the order of the plan, what looks largest first; once it is gone,
// what looks largest from where the camera is by then (lazy-assets.ts), so that whoever has moved on is not left before an empty place.
// Any other line, one that nothing can be said about, and a phone (its poster is drawn from the snapshot, before the stream) go as before:
// everything at once.
import { whenMarked } from './arrival-marks.ts';
import { pageStreams } from './inline-config.ts';

/** Under this the line counts as slow, in bits a second; and how much must have come before it is judged. */
const SLOW_BPS = 12e6, ENOUGH_BYTES = 300e3;
/** Sculptures under way at once on a slow line. */
export const SLOW_AT_ONCE = 4;
/** A stream that never comes keeps the sculptures no longer than this. */
export const HOLD_MS = 45_000;

export type Came = { transferSize: number; responseStart: number; responseEnd: number };
/** Whether what has come so far (the page's own code, mostly) came over a slow line. Only the time in which bytes were arriving counts, and where answers
 *  overlap only once: what a server thinks about and what nobody asked for say nothing about the line. Undefined: too little to tell, or a page from the cache. */
export function slowBy(came: readonly Came[]): boolean | undefined {
  let bytes = 0, ms = 0, to = 0;
  for (const r of came.filter((r) => r.transferSize > 0 && r.responseStart > 0 && r.responseEnd >= r.responseStart).sort((a, b) => a.responseStart - b.responseStart)) {
    bytes += r.transferSize; ms += Math.max(0, r.responseEnd - Math.max(to, r.responseStart)); to = Math.max(to, r.responseEnd);
  }
  return bytes < ENOUGH_BYTES ? undefined : bytes * 8000 < SLOW_BPS * ms;
}
const came = () => slowBy((performance.getEntriesByType?.('resource') ?? []) as PerformanceResourceTiming[]);
let slow: boolean | undefined, asked = false;
/** Judged when the first sculpture is asked for: what comes later shares the line with them, and a good line would look slow. So a line nothing could be
 *  said about by then counts as any other for good, and a slow one may turn out to be good later, never the other way. `?slowline=0|1` to compare. */
export function slowLine(): boolean {
  if (slow === undefined) {
    if (typeof window === 'undefined' || typeof performance === 'undefined') return false;
    const said = new URLSearchParams(location.search).get('slowline');
    asked = !!said;
    slow = (window as unknown as { __soulsPhased?: boolean }).__soulsPhased || !pageStreams ? false : said ? said === '1' : came() ?? false;
  } else if (slow && !asked && came() === false) slow = false;
  return slow;
}

/** Gives out turns, `most` at a time, from when `open` is there (at once, when any number may go): the lowest `rank` at that moment first, of equals the one asked for first. */
export class Turns {
  private under = 0; private isOpen = false; private readonly line: { go: () => void; file: string }[] = []; private readonly most: () => number; private readonly rank: (file: string) => number;
  constructor(open: Promise<unknown>, most: () => number, rank: (file: string) => number = () => 0) { this.most = most; this.rank = rank; void open.then(() => { this.isOpen = true; this.next(); }); }
  private first(): number { let at = 0, least = Infinity; this.line.forEach((one, i) => { const r = this.rank(one.file); if (r < least) { least = r; at = i; } }); return at; }
  private next() { for (let most; this.line.length && this.under < (most = this.most()) && (this.isOpen || most === Infinity);) { this.under++; this.line.splice(this.first(), 1)[0].go(); } }
  /** `go` runs when the turn comes. The answer gives the turn back, or the place in the line; more than once does nothing more. */
  take(file: string, go: () => void): () => void {
    let had = false, over = false; const mine = { file, go: () => { had = true; go(); } }; this.line.push(mine); this.next();
    return () => { if (over) return; over = true; if (had) this.under--; else this.line.splice(this.line.indexOf(mine), 1); this.next(); };
  }
}
/** Which sculpture comes next, the lowest first (lazy-assets.ts says). */
export const turnRank: { of: (file: string) => number } = { of: () => 0 };
let turns: Turns | null = null;
/** A sculpture's request: at once, or on a slow line in its turn. */
export function sculptureTurn(file: string, go: () => void): () => void {
  if (!slowLine() && !turns) { go(); return () => {}; }
  turns ??= new Turns(Promise.race([whenMarked('stream-first-take'), whenMarked('first-live-frame'), whenMarked('card-done'), new Promise((ok) => setTimeout(ok, HOLD_MS))]), () => slowLine() ? SLOW_AT_ONCE : Infinity, (f) => turnRank.of(f));
  return turns.take(file, go);
}
