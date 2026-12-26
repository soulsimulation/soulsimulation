// #8093: how far behind the stream a viewer's page plays. 0.6 s leaves a half-second chunk 0.1 s to be late in; on a poor
// connection more are later than that, and at each the picture stands still. So the delay grows for the viewer whose own
// chunks need it, at most by 0.3 s, and shrinks again when they come well. Pure: live-target.ts tells it, as the frame
// loop draws, when each chunk came and how long before or after the playhead ran out; nothing here reads the network, and
// nothing but the picture's delay follows from it (what the page asks for is the stream worker's own business).
//
// It looks at the least margin over a time, never at how little is left now: with half-second chunks the playhead runs
// down to about 0.1 s twice a second by design.

import { CATCH_S, LiveClock } from './live-clock.ts';

/** Ticks a second, and one tick, s. */
const TPS = 20, TICK = 1 / TPS;
/** The delay is never longer than this, ticks: 0.9 s. */
export const MOST = 18;
/** The delay grows only after a picture that stood still for this long, s (a freeze, #8086). A chunk just in time is no
 *  reason: the page asks for about one part in thirty a moment too early on purpose (#8089), and each of those is. */
export const FREEZE_S = 0.05;
/** It grows by the freeze and this much more, s. */
export const SPARE_S = 0.05;
/** It shrinks by one tick once every chunk for GOOD_MS since it last changed has had more than this to spare, s: a tick
 *  less then still brings no freeze. */
export const ROOMY_S = 0.02;
export const GOOD_MS = 60_000;
/** The clock plays a change of the delay off over CATCH_S. What it still has to play off is never more than this, ticks, so
 *  its rate is at most 0.05 from what it would be with no change. */
export const STEP = 2;
/** After this many freezes in GOOD_MS while the delay is up and grows no more, it is asked whether it helps: how long the
 *  picture stood still in them, against how long it would have on the same chunks at the shortest delay (a second clock plays
 *  them so). If it took less than HELPS of that off, it goes back to the shortest and stays there for REST_MS. Not by how
 *  many freezes there are (#9644): a line that needs a little more than the longest has as many, each much shorter. */
export const NO_HELP = 10, HELPS = 0.1, REST_MS = 300_000;
/** A freeze longer than the longest delay could have hidden says nothing alone: a world that stopped, a dropped line. This
 *  many of them in GOOD_MS are the line's own, and the delay goes to the longest: each is then that much shorter. */
export const COMES_BACK = 3;
/** A page's first chunks come as it loads: they say nothing of its connection, ms. */
export const SETTLE_MS = 10_000;
/** No frame for this long: the tab was hidden. A frame longer than LONG_FRAME_MS: the page was busy. */
const AWAY_MS = 1000, LONG_FRAME_MS = 250;

/** Whether a page at this address follows its connection: not with `?delay=fixed` (for comparing), nor where it is opened to
 *  be recorded (`?feed=1`, `?shot=1`, `?track=`), so a recording is the same each time. */
export function followsConnection(search: string): boolean {
  const q = new URLSearchParams(search);
  return q.get('delay') !== 'fixed' && q.get('feed') !== '1' && q.get('shot') !== '1' && !q.has('track');
}

export class PlayDelay {
  /** The delay now, ticks. */
  ticks: number;
  /** Counted on the page, never sent: how often it has changed. */
  changes = 0;
  private readonly base: number;
  private want: number;
  /** What the clock still has to play off of the changes, ticks: it is that much further behind (below 0: ahead) for them. */
  private owed = 0;
  /** The chunks of the last GOOD_MS at this delay that came with the picture standing still, or that would have at the shortest
   *  delay: when (ms), and for how long in each case, s. And until when it stays the shortest. */
  private froze: { at: number; stood: number; would: number }[] = [];
  private rest = -Infinity;
  /** The freezes of the last GOOD_MS that no delay could have hidden, ms. */
  private long: number[] = [];
  /** From when chunks count (ms), and the least margin since, s. */
  private since = Infinity;
  private least = Infinity;
  /** The newest chunk's end at the last frame (ticks), when the playhead reaches it or reached it (ms), and that frame's time. */
  private newest: number | null = null;
  private dry = Infinity;
  /** The page's clock as it would be at the shortest delay, and when its playhead reaches or reached the newest chunk's end. */
  private readonly shortest = new LiveClock();
  private shortDry = Infinity;
  private quiet = false;
  private last = -Infinity;
  constructor(base: number) { this.base = this.ticks = this.want = base; }

  /** The page plays live from `now` (ms), for the first time or again: what came before says nothing of what comes. */
  start(now: number): void { this.want = this.ticks; this.since = now + SETTLE_MS; this.least = Infinity; this.newest = null; this.last = now; this.froze = []; this.long = []; this.shortest.reset(); }

  /** One drawn frame at `now` (ms): the clock drew `tick`, the newest chunk, come at `receivedAt`, ends at `newest`. `quiet`:
   *  a still world's pointer completed it. That comes when the pointer is read, about once a second, and says nothing of how
   *  late parts are; nor does the first part after it, which finds the picture waiting at that chunk's end. */
  frame(now: number, tick: number, newest: number | null, receivedAt: number, quiet = false): void {
    const gap = now - this.last;
    if (gap > AWAY_MS) this.start(now);
    if (newest !== null && newest !== this.newest) {
      // after a frame that long the page was busy, and a chunk's time is the page's own lateness, not the connection's
      if (this.newest !== null && !quiet && !this.quiet && gap <= LONG_FRAME_MS) this.arrived(receivedAt, (this.dry - receivedAt) / 1000, (this.shortDry - receivedAt) / 1000);
      this.newest = newest;
      this.quiet = quiet;
      this.dry = this.shortDry = Infinity;
    }
    if (newest !== null) {
      if (tick < newest || this.dry === Infinity) this.dry = now + (newest - tick) * TICK * 1000;
      const short = this.shortest.step(Math.max(0, gap) / 1000, newest + Math.min(2, Math.max(0, (now - receivedAt) / 1000)) * TPS - this.base, TPS, 0, newest);
      if (short < newest || this.shortDry === Infinity) this.shortDry = now + (newest - short) * TICK * 1000;
    }
    this.step(now, Math.max(0, gap));
    this.last = now;
  }

  /** A chunk came at `now` with `margin` s of the one before it still to play; below 0, the picture had stood still for
   *  that long. `short`: the same at the shortest delay. */
  arrived(now: number, margin: number, short = margin): void {
    if (now < this.since) return;
    const froze = -margin >= FREEZE_S, rising = this.want > this.ticks;
    if (this.ticks > this.base && this.want === this.ticks && (froze || short < 0)) {
      this.froze = [...this.froze.filter((f) => now - f.at < GOOD_MS), { at: now, stood: Math.max(0, -margin), would: Math.max(0, -short) }];
      if (froze && this.froze.filter((f) => f.stood >= FREEZE_S).length >= NO_HELP) {
        const stood = this.froze.reduce((s, f) => s + f.stood, 0), would = this.froze.reduce((s, f) => s + f.would, 0);
        this.froze = [];
        if (stood > (1 - HELPS) * would) { this.want = this.base; this.rest = now + REST_MS; return; }
      }
    }
    // a stop longer than the longest delay could have hidden (a stalled world, a dropped line): alone, no delay is the answer
    if (-margin > (MOST - this.ticks) * TICK) {
      this.long = [...this.long.filter((t) => now - t < GOOD_MS), now];
      if (this.long.length < COMES_BACK) return;
    }
    if (froze && now >= this.rest) this.want = Math.max(rising ? this.want : 0, Math.min(MOST, this.ticks + Math.ceil((SPARE_S - margin) / TICK - 1e-9)));
    this.least = Math.min(this.least, margin);
    if (this.want === this.ticks && this.ticks > this.base && now - this.since >= GOOD_MS) {
      if (this.least > ROOMY_S) this.want = this.ticks - 1;
      else { this.since = now; this.least = Infinity; }
    }
  }

  /** Each frame, `ms` after the last: moves the delay on as far as the clock can follow. */
  step(now: number, ms: number): void {
    this.owed *= Math.exp(-ms / 1000 / CATCH_S);
    const by = this.want - this.ticks, room = Math.floor(STEP - Math.sign(by) * this.owed + 1e-9);
    if (!by || room < 1) return;
    const step = Math.sign(by) * Math.min(Math.abs(by), room, STEP);
    this.ticks += step;
    this.owed += step;
    this.changes++;
    this.since = now;
    this.least = Infinity;
    this.froze = [];
  }
}
