// Where the live page means to be: the rule that gives the live clock (live-clock.ts) its target each frame, from the
// takes its source last handed over. Pure: the caller says what time it is. The frame loop (LiveWorld.tsx), the freeze
// yardstick (tools/page/smooth/holds.mjs) and the bridge's tests use this one rule. The one thing it keeps is `pictureLag`.
import type { LiveClock } from './live-clock.ts';
import type { PlayDelay } from './play-delay.ts';
import { musicHeard, type FurtherBack } from './further-back.ts';

/** What the rule reads of a source's takes (WorldGeometry.ts `LiveTakes`). `receivedAt` is performance.now(). */
/** `quiet`: the newest chunk was made by a still world's pointer, not by a part; `back`: how much further back it plays;
 *  `drawn`: the tick the page drew last, written here for the source, which keeps the chunks as far as this (#11507). */
export type TargetTakes = { serverTick: number; receivedAt: number; playDelay?: number; follow?: PlayDelay; back?: FurtherBack; drawn?: { tick: number | null }; quiet?: boolean };

/** Live playback sits this many ticks behind the server, so the next chunk has arrived before it is needed; a source
 *  with shorter chunks says how far (`playDelay`, the v2 bridge's, B3-4), or (#8093) has it follow the viewer's own
 *  connection (`follow`), and (#9657) how much further back it is besides (`back`). What is drawn at the live moment reads it here, so a carried thing stays with its carrier. */
export const LIVE_DELAY = 30;
export const liveDelay = (t: TargetTakes | null): number => (t?.follow?.ticks ?? t?.playDelay ?? LIVE_DELAY) + (t?.back?.ticks ?? 0);

/** Best estimate of the server's tick at `now` (performance.now()), from the last chunk message: it runs on at `tps`
 *  ticks a second for at most 2 s. Null with no takes yet. */
export function serverTickAt(t: TargetTakes | null, tps: number, now: number): number | null {
  if (!t || typeof t.serverTick !== 'number') return null;
  return t.serverTick + Math.min(2, Math.max(0, (now - t.receivedAt) / 1000)) * tps;
}

/** #11186: how far the last live frame was behind where it means to be, s, and when it was drawn (performance.now()): the
 *  page's own word for a picture that is late (v2-engine/stream-health.ts). No live frame, nothing new here. */
export const pictureLag = { s: 0, at: -Infinity };

/** One live frame: moves `clock` on by `realS` seconds toward the target, the server's tick at `now` less the live
 *  delay, within the chunks held. `tick` is what to draw, `newest` the newest chunk's end. */
export function stepLive(clock: LiveClock, realS: number, t: TargetTakes | null, chunks: readonly { fromTick: number; toTick: number }[], tps: number, now: number): { tick: number; target: number; newest: number | null } {
  const newest = chunks.at(-1)?.toTick ?? null;
  const live = serverTickAt(t, tps, now) ?? newest ?? 0, back = t?.back, heard = !!back && musicHeard.now;
  const usual = live - liveDelay(t) + (back?.ticks ?? 0);
  back?.aim(realS, clock.tick === null ? null : usual - clock.tick, !!t!.quiet, heard);
  const target = live - liveDelay(t);
  // live-clock.ts: by real time, not by frames (a slow frame never leaves it behind); a late chunk or a stalled
  // frame is caught up at most MAX_RATE fast, never skipped; only far off (a hidden tab) is it one cut
  if (clock.tick === null) t?.follow?.start(now);
  const tick = clock.step(realS, target, tps, chunks.length ? chunks[0].fromTick : null, newest, heard);
  if (t?.drawn) t.drawn.tick = tick;
  if (tps > 0) { pictureLag.s = (target - tick) / tps; pictureLag.at = now; }
  // PlayDelay judges the connection as if the page were not further back, and a still world's chunks end ahead of the world
  const known = newest !== null && t?.quiet ? Math.min(newest, t.serverTick) : newest;
  if (t?.follow) t.follow.frame(now, back?.ticks ? Math.min(known ?? tick, tick + Math.max(0, Math.min(back.ticks, usual - tick))) : tick, known, t.receivedAt, t.quiet);
  return { tick, target, newest };
}
