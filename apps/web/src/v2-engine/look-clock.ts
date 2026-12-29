// When the page looks at what the stream has brought (use-v2-souls.ts: its diffs, its notices, the shell's next render):
// every 200 ms by the clock, and as soon as a part has come. A change waited for the clock's next turn before, 100 ms on
// average and 200 at most, for everybody. While parts come, the clock's own looks are EVERY_WITH_PARTS_MS apart and start
// again with each part, so a page looks no more often than it did: twice a half second, not two and a half times.
/** The clock's looks: with no parts coming (a still world), and while they come. */
export const EVERY_MS = 200, EVERY_WITH_PARTS_MS = 300;
/** Parts are coming while the last one came less than this ago: they are 500 ms apart, and one may be late. */
export const PARTS_COME_MS = 700;
/** A look for a part comes this long after the last look at the least: a page that catches up takes in parts by the dozen. */
export const LEAST_MS = 100;

export type LookTimers = { now(): number; set(f: () => void, ms: number): unknown; clear(t: unknown): void };
const page: LookTimers = { now: () => performance.now(), set: (f, ms) => setTimeout(f, ms), clear: (t) => clearTimeout(t as ReturnType<typeof setTimeout>) };

/** Calls `look` by the clock and after each part. `part()`: one has been taken in; the look comes in a task of its own,
 *  so a picture may be drawn between the two. A look that throws is said and the next one comes all the same. */
export function lookClock(look: () => void, timers: LookTimers = page): { part(): void; stop(): void } {
  let next: unknown = null, partAt = -Infinity, lookedAt = -Infinity, stopped = false;
  const wait = (ms: number) => { if (next !== null) timers.clear(next); next = timers.set(turn, ms); };
  const turn = () => {
    next = null;
    if (stopped) return;
    wait(timers.now() - partAt < PARTS_COME_MS ? EVERY_WITH_PARTS_MS : EVERY_MS); // before the look: one that throws ends nothing
    lookedAt = timers.now();
    look();
  };
  wait(EVERY_MS);
  return {
    part() { if (stopped) return; partAt = timers.now(); wait(Math.max(0, lookedAt + LEAST_MS - partAt)); },
    stop() { stopped = true; if (next !== null) timers.clear(next); next = null; },
  };
}
