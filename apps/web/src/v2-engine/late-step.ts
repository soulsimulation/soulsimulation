// #9792: a still world is drawn on past its word (still-time.ts). When what wakes it comes late, the picture is already past a
// body's first step. The body then takes that step from where it is drawn, a little faster, until it is level again: its own
// way in the world, step for step, only later. Where it went is never made up.
import { carryHeadings } from './carry-heading.ts';
import { STILL_US } from './still-time.ts';
import { riseLand, type SeatMove } from './take-gestures.ts';
import { holdLineAt } from './take-holds.ts';
import { positionAt, TICK_US, type Body, type WorldSample } from './takes.ts';

/** How much faster than in the world it goes until it is level: a walker 2.1 m/s for 1.4, and 2.5 where the picture's own time
 *  runs fast just then; under 5 cm in a frame at 60 a second. It is level after twice the time it was late by. */
export const CATCH_UP = 1.5;
/** The picture's time `at` draws the body as it was at `from`, and from there on faster, until both are the same at
 *  `until`, world µs. */
export type Late = { from: number; at: number; until: number };

/** The world time the body is drawn as at the picture's time t. */
const seenAt = (l: Late | undefined, t: number): number => (!l || t < l.from || t >= l.until ? t : t < l.at ? l.from : l.from + (t - l.at) * (l.until - l.from) / (l.until - l.at));
/** The picture's time at which the body is drawn as at world time t. */
const drawnAt = (l: Late, t: number): number => (t < l.from || t >= l.until ? t : l.at + (t - l.from) * (l.until - l.at) / (l.until - l.from));

/** The last of `s` at or before t, by its index; -1: none. */
const lastBy = (s: readonly WorldSample[], t: number): number => { let i = s.length - 1; while (i >= 0 && s[i]!.at > t) i--; return i; };

/** From when on the body has to be drawn at the moment the world says, for what it touches: it sits or rises, holds on, moves
 *  its hands, is given or carries something, goes along with a thing, or leaves. `head`: the picture's time now. A move of
 *  the hands that was under way at `from` and is over by then is not seen any more: what a walk breaks off ends about as it
 *  begins, a tick before or after. */
function bound(b: Body, from: number, to: number, head: number): number {
  const carried = carryHeadings();
  if (holdLineAt(b.holdClimbs, from) || carried(b.entity, from) !== null || carried(b.entity, to) !== null) return from;
  let t = b.until ?? Infinity;
  const by = (start: number, end = start, over = from) => { if (start >= from || end > over) t = Math.min(t, start); };
  for (const m of b.seatMoves ?? []) by(m.start, m.kind === 'rise' ? Math.max(m.end, riseLand(m)) : m.end);
  for (const c of b.holdClimbs ?? []) by(c.start);
  for (const g of b.gestures ?? []) by(g.start, g.end, head);
  for (const h of b.heldEntries ?? []) if (h.observedAt > from) by(h.observedAt);
  for (const s of b.samples) if (s.at >= from && (s.seat || s.atSlot || s.on)) by(s.at);
  return t;
}

/** How late `b` is to be drawn from now on. `known`: up to when (world µs) the page had the world when it drew what it shows
 *  now; `head`: the picture's time now; `was`: how late the body was so far. */
export function lateStep(b: Body, known: number, head: number, was?: Late): Late | undefined {
  const s = b.samples, next = Math.ceil(head / TICK_US) * TICK_US, had = lastBy(s, known - 1);
  let from = Infinity;
  if (had >= 0) {
    const same = (x: WorldSample) => x.p.every((v, i) => Math.abs(v - s[had]!.p[i]!) < 1);
    const moved = s.findIndex((x, i) => i > had && !same(x));
    // a walker says where it is every 0.2 s: from longer ago it did not walk, it was put there
    if (moved > 0 && s[moved - 1]!.at >= known - STILL_US) from = s[moved - 1]!.at;
  }
  for (const t of b.turns ?? []) if (t.at >= known) from = Math.min(from, t.at);
  // a step that is new to the page and that the picture is already past: taken from the next tick on
  if (from < seenAt(was, next)) {
    const level = next + (next - from) / (CATCH_UP - 1), until = Math.min(level, bound(b, from, level, head));
    return until > next ? { from, at: next, until } : undefined;
  }
  // else it is as late as it was, unless something it touches is told only now: the new way meets the old where the
  // picture is, between two ticks
  if (!was || head >= was.until) return was;
  const seen = seenAt(was, head), until = Math.min(was.until, bound(b, seen, was.until, head));
  if (until === was.until) return was;
  if (until <= next) return undefined;
  const at = Math.floor(head / TICK_US) * TICK_US;
  return { from: until - (until - seen) * (until - at) / (until - head), at, until };
}

/** The body as it is drawn: its steps and turns at the picture's times. Until then it is as it was at `from`: on its ride,
 *  in its place. */
export function caughtUp<B extends Body>(b: B, l: Late): B {
  const i = lastBy(b.samples, l.from), there = positionAt(b.samples, l.from);
  const samples = b.samples.map((x) => (x.at > l.from && x.at < l.until ? { ...x, at: drawnAt(l, x.at) } : x));
  if (there) samples.splice(i + 1, 0, { ...b.samples[i], at: l.at, p: there });
  return { ...b, samples, ...(b.turns ? { turns: b.turns.map((t) => (t.at >= l.from && t.at < l.until ? { ...t, at: drawnAt(l, t.at) } : t)) } : {}) };
}

/** The steps of a body that gets up, to where the world has said it lands: the parts that take it there may come late, and the picture, already
 *  past the newest of them, held it halfway, on its feet in the bed (#11303). The way is the world's own, eased from the place to the landing;
 *  each step the world tells takes the place of these. */
export function toItsLanding(s: WorldSample[], moves: readonly SeatMove[] | undefined): WorldSample[] {
  const m = moves?.at(-1), last = s.at(-1);
  if (m?.kind !== 'rise' || m.cut !== undefined || !m.lands || !last || last.seat || last.on || last.at < m.contact || last.at >= m.land!) return s;
  const eased = (t: number) => { const u = (t - m.contact) / (m.land! - m.contact); return u * u * (3 - 2 * u); }, had = eased(last.at), out = [...s];
  const step = (at: number) => { const k = at >= m.land! ? 1 : (eased(at) - had) / (1 - had); out.push({ at, p: last.p.map((v, i) => v + (m.lands![i]! - v) * k) as WorldSample['p'] }); };
  for (let at = (Math.floor(last.at / TICK_US) + 1) * TICK_US; at < m.land!; at += TICK_US) step(at);
  step(m.land!); return out;
}
