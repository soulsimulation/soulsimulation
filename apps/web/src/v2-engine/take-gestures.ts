// #3741 on the old page (0.132 B1-2): a v2 run's gesture move (the stream's `souls:form-move` record, read by
// source/) plays the old renderer's own gesture pose (apps/web/src/people/activity-poses.ts) as the
// body's take activity, from the move's start to its end, or to the run's ending when that comes first. Pure.

import type { Alongside } from '../people/hanging.ts';
import { recordedConsumeMove, type ConsumeMove } from '../people/held-entry.ts';
import { HANGS_BY_HANDS, ONE_HAND_GESTURES } from '../people/one-hand-gestures.ts';
import { OWN_LOOPS, OWN_ONCE, commonMove, keepOwn, ownActivity, ownDrawing } from '../things/own-drawings.ts';
import { JUGGLE, juggleThrows, juggleTimes, type JuggleV1 } from '../things/items/juggle-pattern.ts';
import { RISE_LEAN } from '../people/seat-transition.ts';
import type { MoveRec } from './source/source.ts';
import type { WorldSample } from './takes.ts';
import { DRAWS } from './draws.generated.ts';

/** #6486: the activity each drawn move plays, by content move name (`content/moves`), read from its drawing file
 *  (`content/draws/<move>.json`, `draws.generated.ts`): the old renderer's pose its `pose` names, or, for a drawing made of
 *  keys, `keys:<move>` (activity-poses.ts plays the keys). A move with no drawing, or a hold without a pose, plays none.
 *  #10933: after them the ids kept for a world's own movements, which `gestureOf` finds by their full name. */
const DRAWN = Object.entries(DRAWS).filter(([, d]) => d.activity);
export const GESTURES: Readonly<Record<string, string>> = Object.fromEntries([...DRAWN.map(([move, d]) => [move, d.activity!]), ...[...OWN_ONCE, ...OWN_LOOPS].map((id) => [id, id])]);
/** Only moves whose drawing is not whole-body (`seated_ok`) may overlay an authoritative seat; and a reading. */
const SEATED = new Set([...DRAWN.filter(([, d]) => d.seated_ok).map(([m]) => GESTURES[m]), 'read', 'reach']);
export const SEATED_GESTURES: ReadonlySet<string> = SEATED;
keepOwn(SEATED, (d) => d.seated);
/** Moves drawn as the old renderer's hand hold (`human.handHold`) with the member they reach, not as a pose (`hold`). */
const HOLDS: ReadonlySet<string> = new Set(Object.entries(DRAWS).filter(([, d]) => d.hold).map(([m]) => m));
/** 0.134 T3: looped activities (a drawing's `loop`) a dance on the beat repeats, one record a cycle, the next on the next
 *  whole beat after each ends. A cycle is drawn on until the next begins (at most a beat later), so the loop never drops
 *  to idle between cycles; the last one, when the member leaves, plays on that much past its end. */
export const LOOPS: ReadonlySet<string> = new Set([...DRAWN.filter(([, d]) => d.loop).map(([m]) => GESTURES[m]), ...OWN_LOOPS]);
/** Activities of moves that touch another body (a drawing's `pair`): the director frames both. */
export const PAIRED: ReadonlySet<string> = new Set(DRAWN.filter(([, d]) => d.pair).map(([m]) => GESTURES[m]));
/** How long a looped cycle is drawn past its end: a beat and a little (beats are about half a second), µs. */
export const LOOP_HOLD = 700_000;

/** A gesture as the take draws it: world time µs, its end (planned or cut, `Infinity`-like for a held move), the old
 *  activity id (null for a hold); the body it is aimed at, if any, and (0.134 B1's aimed moves) where its target stood
 *  when it began, world x and z in mm; whether it holds that body's hand. */
/** The existing humanoid resource names, with the move’s authoritative phase times in world µs. */
/** #8129: a move with a phase between its contact and its last (a slide, a turn, a tug) gives its press a `second` point:
 *  the hand stays on the thing and reaches the second point at that phase's end, then lowers over the last phase. */
/** #8300: `at`, where the world says the hand touches (its record's touch as contact begins), world metres [x, y, z]. */
export type FormPress = { hand: 'left' | 'right'; start: number; contact: number; second?: number; end: number; cut?: number; current?: boolean; /** #11938: from when to when it has a book of the thing's own in it. */ brings?: readonly [number, number]; at?: [number, number, number]; /** #10973: `at` is the point the thing's kind declares, not the record's own touch */ declared?: boolean; /** #11060: the hand rests on the point until `second` */ rests?: boolean; /** #11213: the point goes to and fro with whoever is in the thing */ along?: Alongside };
/** #11415: the middle (world mm), how far the side is from it, and the top of a thing whose handle a hand goes to; side 0: it has none there, and its middle says only which way it stands. */
export type Shape = readonly [x: number, z: number, side: number, top: number];
export type Gesture = { /** The move is a swing (a racket's stroke, where a rally is on). */ swing?: true; press?: FormPress; point?: { hand: 'left' | 'right'; ends: readonly number[]; contact?: string }; hand?: 'left' | 'right'; start: number; end: number; activity: string | null; target?: string | null; toward?: [number, number] | [number, number, number]; hold?: boolean; run?: string; juggle?: Juggle;
  /** #8301: where the world says the hand touches (its record's contact, a point of the target's kind), world mm `[x, z, y]`. */
  touch?: [number, number, number];
  /** #11263: two who greet each other: when the world has them touch, begin to let go and be done (as planned: `end` may be cut), world µs, and where the hands
   *  meet, world metres `[x, y, z]` (bridge.ts `handsMeet`; none in a hug, and while the page has not placed them both). */
  meets?: { contact: number; leaves: number; end: number; at?: [number, number, number]; /** #12300: the other hand's own point (`other`), where the thing has one for each. */ other?: [number, number, number] };
  /** #12300: where the other hand of one whose two hands carry it goes, world mm `[x, z, y]`. */
  other?: [number, number, number];
  /** #8364: the body's hand slot a take's or a put's reach is on (its hand is named from the body's hands). */
  slot?: number;
  /** #11415: with `touch`, of a thing held off its middle (`Shape`). */
  shape?: Shape;
  /** #11242: the reach is one of a give, from hand to hand: the thing comes from no surface and goes onto none. */
  given?: true };

export const isConsume = (name: string): boolean => commonMove(name) === 'consume';

/** Replace late move endings without mutating a record already published in a take. */
export function recordConsume(history: readonly ConsumeMove[] | undefined, move: MoveRec): ConsumeMove[] {
  const before = history ?? [], prior = before.find(c => c.body === move.body && c.run === move.run && c.start === move.start);
  const next = recordedConsumeMove({ ...move, ...(prior?.ended && !move.ended ? { ended: prior.ended } : {}), ...(prior?.runEnd ? { runEnd: prior.runEnd } : {}) });
  if (!next) return [...before];
  return [...before.filter(c => c !== prior), next].sort((a, b) => a.start - b.start);
}

/** Keep run termination distinct from the move's own native ending; never invent a completion. */
export function endConsumes(history: readonly ConsumeMove[] | undefined, end: { at: number; run?: string; how?: string }): ConsumeMove[] | undefined {
  return history?.map(c => end.run !== undefined && c.run === end.run && c.start <= end.at && c.runEnd === undefined
    ? recordedConsumeMove({ ...c, runEnd: { at: end.at, ...(end.how === undefined ? {} : { how: end.how }) } }) ?? c : c);
}

/** Last begun observation, including its recorded completion/recovery facts. This is not an active-pose claim. */
export function consumeAt(history: readonly ConsumeMove[] | undefined, t: number): ConsumeMove | undefined {
  let out: ConsumeMove | undefined;
  for (const c of history ?? []) if (c.start <= t && (!out || c.start >= out.start)) out = c;
  return out;
}

/** The old activity a move plays, or null: `souls:wave`, `wave@2` and `wave` alike; a world's own by its full name. */
export function gestureOf(move: string): string | null {
  const name = commonMove(move);
  return name === null ? ownActivity(move) : GESTURES[name] ?? null;
}

/** P5d: a sit, lie or rise as the world records it (P4d's `souls:form-move`), world µs: its start S, its contact C (the
 *  body is handed into or out of the seat), its end E, when it was cut (its own `ended`, or its run's end), if that
 *  came before E, and when its step off lands L (the record again at contact, #6951). A sit or lie glides the root onto
 *  the seat over [S, C]; a rise glides it off over [C, L]. #11264: `by`: the
 *  point beside a lying place, world m, over whose edge one gets in or out; `goes`: the place somebody lies down in over its edge, as they will lie there, before the world hands them in at C (#11264);
 *  `faces`: the way that place lies, rad, for any place one lies down in, known as early (#11366). */
export type SeatMove = { kind: 'sit' | 'lie' | 'rise'; start: number; contact: number; end: number; cut?: number; run?: string; /** #11662: when the world began it, for a sit whose way in is walked first (`SITS`) */ from?: number; /** #11662: how high the feet of whoever sits in its thing rest, world mm, where that is the same at all its seats: known before the world says which */ floor?: number; land?: number; /** where a rise's landing is, world mm */ lands?: [number, number, number]; by?: [number, number, number]; goes?: WorldSample; faces?: number;
  /** #11367: a place climbed into by holds: the world's own start of the move, and from when to when the body is between the top hold and the
   *  place, and where it is drawn then, world mm. */
  climbed?: { said: number; drawn: { from: number; to: number; p: [number, number, number] }[] } };
/** A rise's glide to its stand point when its record names no landing (one written before #6951), µs after contact:
 *  the world's shortest step off (P4d `STEP_OFF`). */
export const RISE_GLIDE = 600_000;
/** When a rise's step off lands, world µs: the world's landing, else contact + [`RISE_GLIDE`]. */
export const riseLand = (m: SeatMove): number => m.land ?? m.contact + RISE_GLIDE;
/** #11662: the longest a body is on its way down onto a seat before its contact, µs: a chair's sit from its stand point. Where the world takes it
 *  farther (into a boat from a pier, into a car), what comes before is a walk like any other: on its feet, forward, over the edge and down. */
export const SITS = 600_000;
const SEAT_MOVES: Readonly<Record<string, SeatMove['kind']>> = { sit: 'sit', lie: 'lie', rise: 'rise' };

/** A sit, lie or rise record as a seat move (`souls:sit@1` and `sit` alike), or null. */
export function seatMoveFrom(move: { name: string; start: number; ends: readonly number[]; ended?: { at: number }; run?: string; land?: { at: number }; holds?: unknown }): SeatMove | null {
  const kind = SEAT_MOVES[commonMove(move.name) ?? ''], contact = move.ends[0], end = move.ends[move.ends.length - 1];
  if (!kind || !(contact >= move.start) || !(end >= contact)) return null;
  // (up a line of holds it climbs until its contact)
  const start = kind === 'sit' && !move.holds ? Math.max(move.start, contact - SITS) : move.start;
  return { kind, start, contact, end, ...(start > move.start ? { from: move.start } : {}), ...(move.ended && move.ended.at < end ? { cut: Math.max(start, move.ended.at) } : {}), ...(move.run !== undefined ? { run: move.run } : {}), ...(move.land && move.land.at >= contact ? { land: move.land.at } : {}) };
}

/** Adds a seat move, or (the same move again, `ended` or landed) its cut or its landing; a run's end cuts the moves it
 *  interrupts. */
export function recordSeatMove(moves: SeatMove[], m: SeatMove): void {
  const same = moves.find(x => x.kind === m.kind && x.start === m.start);
  if (!same) { moves.push(m); moves.sort((a, b) => a.start - b.start); return; }
  if (m.cut !== undefined && (same.cut === undefined || m.cut < same.cut)) same.cut = m.cut;
  if (m.land !== undefined) same.land = m.land;
  if (m.lands) same.lands = m.lands;
  if (m.by) same.by = m.by;
  if (m.climbed) same.climbed = m.climbed;
}
/** #11662: the world turns whoever sits down to the way the seat faces as it begins. Where the way in is walked first, that turn waits until they sit
 *  down (or give it up): one goes forward to a seat, and round at it. */
export function turnAtSeat(turns: { at: number }[] | undefined, m: SeatMove): void {
  if (m.from !== undefined) for (const r of turns ?? []) if (r.at >= m.from && r.at < m.start) r.at = m.start;
}
/** A run's end cuts the seat moves of that run it interrupts (as `cut` does a gesture's): another run's end does not. */
export function cutSeatMoves(moves: SeatMove[], at: number, run?: string): void {
  for (const m of moves) if ((run === undefined || m.run === undefined || m.run === run) && (m.from ?? m.start) <= at && at < m.end && (m.cut === undefined || at < m.cut)) m.cut = Math.max(m.start, at);
}

/** The glide a seat move gives its body, world µs: [S, C] for a sit or lie; one cut before its contact glides back for
 *  as long as it had run (D1b), so [S, cut + that]; for a rise (cut before contact: none) [C, its landing], at most as
 *  long as the rise leans out of its seat (#7746, seat-transition.ts `RISE_LEAN`): the rest of a longer step off is
 *  walked at the world's pace, as any walk is. While world time is inside one, the body is carried, not walking. */
export function glideOf(m: SeatMove): [number, number] | null {
  if (m.kind === 'rise') return m.cut !== undefined && m.cut < m.contact ? null : [m.contact, Math.min(riseLand(m), m.contact + Math.round(RISE_LEAN * 1e6))];
  if (m.cut !== undefined && m.cut <= m.contact) return m.cut > m.start ? [m.start, m.cut + Math.max(m.cut - m.start, TICK)] : null;
  return m.contact > m.start ? [m.start, m.contact] : null;
}
const TICK = 50_000;

/** #11060: a creator's movement whose hand goes to a point of the thing, as a press: from its key before the point, there as the
 *  world has its contact, resting until its last key there, and back at the next one. */
function ownPress(move: { start: number; ends: readonly number[] }, activity: string | null, hands: readonly string[]): FormPress | undefined {
  const to = activity === null ? undefined : ownDrawing(activity)?.touch;
  if (!to || move.ends.length < 2) return undefined;
  const us = move.ends[move.ends.length - 1] - move.start, [start, there, second, end] = to.at.map((k) => move.start + Math.round(k * us / 1000));
  return { hand: (hands.length === 1 ? hands[0] === 'souls:hand-left' : to.hand === 0) ? 'left' : 'right', start, contact: move.ends[0], ...(second > there ? { second } : {}), end, rests: true };
}

/** A move record (start and phase ends, µs) as a gesture, or null when its move is not one. */
export function gestureFrom(move: { name: string; start: number; ends: readonly number[]; target?: string | null; run?: string; limbs?: readonly string[]; contact?: string }, toward?: [number, number] | [number, number, number] | null): Gesture | null {
  const juggle = juggleFrom(move);
  if (juggle) return juggle;
  const activity = gestureOf(move.name), last = move.ends[move.ends.length - 1];
  const hold = HOLDS.has(commonMove(move.name) ?? '');
  if (!(activity || hold) || !(last > move.start)) return null;
  const end = activity && LOOPS.has(activity) ? last + LOOP_HOLD : last;
  const hands = (move.limbs ?? []).filter(x => x === 'souls:hand-left' || x === 'souls:hand-right');
  const press: FormPress | undefined = activity === 'operate' && hands.length === 1 && move.ends.length >= 2 && move.ends[0] > move.start && last > move.ends[0]
    ? { hand: hands[0] === 'souls:hand-left' ? 'left' : 'right', start: move.start, contact: move.ends[0], ...(secondOf(move.ends) ? { second: secondOf(move.ends) } : {}), end: last } : ownPress(move, activity, hands);
  const point: Gesture['point'] = activity === 'point' && hands.length === 1 && move.target && toward?.every(Number.isFinite)
    ? { hand: hands[0] === 'souls:hand-left' ? 'left' : 'right', ends: [...move.ends], ...(move.contact ? { contact: move.contact } : {}) } : undefined;
  const hand = hands.length === 1 ? hands[0] === 'souls:hand-left' ? 'left' : 'right' : undefined;
  const meets: Gesture['meets'] = activity && !hold && (PAIRED.has(activity) || HANGS_BY_HANDS.has(activity)) && move.target ? { contact: move.ends[0], leaves: secondOf(move.ends) ?? move.ends[0], end: last } : undefined;
  return { ...(move.name.split(':').at(-1)?.split('@')[0] === 'swing' ? { swing: true as const } : {}), ...(press ? { press } : {}), ...(point ? { point } : {}), ...(meets ? { meets } : {}), ...(hand ? { hand } : {}), start: move.start, end, activity, ...(move.target ? { target: move.target } : {}), ...(toward ? { toward: [...toward] as [number, number] | [number, number, number] } : {}), ...(hold ? { hold } : {}), ...(move.run ? { run: move.run } : {}) };
}

/** #8364: a take or a put has no move of its own: the world hands the thing into the hand, or out of it, in one tick. The
 *  page draws a reach around that tick, the hand at the thing's grip where it rests (the world's place, never a guess):
 *  out to it over REACH_IN, kept there for REACH_HOLD, back over REACH_OUT. These three are a listed stand-in: the world gives the moment, not how long an arm takes. */
export const REACH_IN = 400_000, REACH_HOLD = 300_000, REACH_OUT = 500_000;
/** The page's old activity for a take's or a put's reach (activity-poses.ts `reach`). */
export const REACH = 'reach';
/** The reach of a take or a put at world time `at` (µs), the hand's palm to `touch` (world mm `[x, z, y]`, the takes'
 *  units) on the body's hand slot `slot` (its hand is named from the body's hands, takes.ts). */
export function reachAt(at: number, touch: [number, number, number], slot: number | null, given = false, shape?: Shape | null): Gesture {
  return { start: at - REACH_IN, end: at + REACH_HOLD + REACH_OUT, activity: REACH, touch, ...(shape ? { shape } : {}), ...(slot !== null ? { slot } : {}), ...(given ? { given } : {}) };
}
/** Adds a gesture in the order of its start (a reach starts before the moment the part with it was read). Of a move and a
 *  reach that start at one moment the reach is the later, whichever is read first: the hand must be at its thing.
 *  #12300: one who hangs by its hands meets the point its move touches, also while it lets go. */
export function addGesture(gestures: Gesture[], g: Gesture): void {
  if (g.meets && g.touch && g.activity && HANGS_BY_HANDS.has(g.activity)) {
    g.meets.at = [g.touch[0] / 1000, g.touch[2] / 1000, g.touch[1] / 1000];
    if (g.other) g.meets.other = [g.other[0] / 1000, g.other[2] / 1000, g.other[1] / 1000];
  }
  let i = gestures.length;
  const later = (x: Gesture) => x.start > g.start || (x.start === g.start && x.activity === REACH && g.activity !== REACH);
  while (i > 0 && later(gestures[i - 1])) i--;
  gestures.splice(i, 0, g);
}

/** The end of the phase before a move's last, when it has one after its contact (its ends are [contact, …, second, end]). */
const secondOf = (ends: readonly number[]): number | undefined => ends.length >= 3 && ends.at(-2)! > ends[0] && ends.at(-1)! > ends.at(-2)! ? ends.at(-2) : undefined;

/** #8301: the point the hand of the move drawn at `t` touches, world metres `[x, y, z]`, while its gesture runs (a looped
 *  one held on until the next begins); null with none. The page puts the hand there: drawing follows the world's contacts. */
export function touchAt(gestures: readonly Gesture[] | undefined, t: number): Place | null {
  let g: Gesture | undefined = reachNow(gestures, t) ?? undefined;
  if (!g) for (const candidate of gestures ?? []) if (candidate.start <= t) g = candidate;
  return pointOf(g, t);
}
/** #11415: a place, and with a thing that has a handle its shape: middle x and z, how far its side is from that, its top, m. */
export type Place = [x: number, y: number, z: number, midX?: number, midZ?: number, side?: number, top?: number];
const pointOf = (g: Gesture | undefined, t: number): Place | null => !g?.touch || t >= g.end ? null : [g.touch[0] / 1000, g.touch[2] / 1000, g.touch[1] / 1000, ...(g.shape?.map((mm) => mm / 1000) as [number, number, number, number] | undefined ?? [])];

/** #8653: while a reach is drawn at `t`, the point the body's other move under way touches (the bowl of a diner whose free
 *  hand takes a thing), as `touchAt` gives it; null with no reach or no such move. */
export function otherTouchAt(gestures: readonly Gesture[] | undefined, t: number): Place | null {
  if (gestureNow(gestures, t)?.activity !== REACH) return null;
  let g: Gesture | undefined;
  for (const x of gestures ?? []) if (x.start <= t && t < x.end && x.activity && LOOPS.has(x.activity)) g = x;
  return pointOf(g, t);
}

/** Cosmetic named-target bearing only, metres/world µs. Retain the existing half-second point return. */
export function pointAimAt(gestures: readonly Gesture[] | undefined, t: number) {
  let g: Gesture | undefined;
  for (const candidate of gestures ?? []) if (candidate.start <= t) g = candidate;
  const point = g?.point;
  if (!g || !point || !g.target || !g.toward || t > g.end + 500_000) return null;
  return { target: g.target, at: g.toward.map(n => n / 1000) as [number, number] | [number, number, number], hand: point.hand, start: g.start,
    ends: [...point.ends], ...(g.end < point.ends.at(-1)! ? { cut: g.end } : {}), ...(point.contact ? { contact: point.contact } : {}), ...(g.run ? { run: g.run } : {}) };
}
/** How long a reading is drawn at most when its run's end never reaches the page, µs. */
export const READ_LONGEST = 600_000_000;
/** A move aimed at a book the body holds (a book's `read` form looks at its spine, then waits) as the old renderer's
 *  `read` pose, the book open in both hands, until the run ends (`cut`) or the book leaves the hand (`endReading`).
 *  `heldProp`: the prop of the move's target when this body holds it, else null. Null when it is not a reading. */
export function readingFrom(move: { start: number; run?: string }, heldProp: string | null): Gesture | null {
  return heldProp === 'book' ? { start: move.start, end: move.start + READ_LONGEST, activity: 'read', ...(move.run ? { run: move.run } : {}) } : null;
}
/** Ends the reading running at `at`: the book left the body's hand. */
export function endReading(gestures: Gesture[], at: number): void {
  for (const g of gestures) if (g.activity === 'read' && g.start <= at && at < g.end) g.end = at;
}

/** #5064: a repeated toss of a held thing (a move whose drawing is a `toss`, `content/draws`, at the thing the body
 *  holds): the thing, the hand that holds it, the body's hand slot it is in where the page knows it (that slot's hand is
 *  then drawn, bridge.ts: a record made before #10386 names the free hand, one made since the hand that holds it) and the
 *  move's planned end, world µs, which a cut (`Gesture.end`) never changes. */
export type Juggle = { item: string; hand: 'left' | 'right'; slot?: number; until: number };
/** The moves the page draws as a held thing's pieces in the air (`apps/web/src/things/items/juggle.ts`'s pattern). */
const TOSSES: ReadonlySet<string> = new Set(Object.entries(DRAWS).filter(([, d]) => d.toss).map(([m]) => m));
/** A tossing move's record at a thing (its target, the thing in the hand: the form needs it held) as a gesture with no
 *  pose of its own, carrying the juggle; null for any other move. */
export function juggleFrom(move: { name: string; start: number; ends: readonly number[]; target?: string | null; run?: string; limbs?: readonly string[] }): Gesture | null {
  const last = move.ends[move.ends.length - 1];
  if (!TOSSES.has(commonMove(move.name) ?? '') || !move.target || !(last > move.start)) return null;
  const hands = (move.limbs ?? []).filter(x => x === 'souls:hand-left' || x === 'souls:hand-right');
  const hand = hands.length === 1 && hands[0] === 'souls:hand-left' ? 'left' : 'right';
  return { start: move.start, end: last, activity: null, juggle: { item: move.target, hand, until: last }, ...(move.run ? { run: move.run } : {}) };
}

/** Ticks of the pattern that are not throws: the raise, the last flight, the gather and the lowering, less one beat
 *  (juggle.ts `juggleTimes`: the end is RAISE + BEAT·(n − 1) + FLIGHT + GATHER + LOWER for n throws). */
const JUGGLE_EDGES = JUGGLE.RAISE + JUGGLE.FLIGHT + JUGGLE.GATHER + JUGGLE.LOWER - JUGGLE.BEAT;
/** The pattern's record for one juggle, in take ticks (TICK µs, the pattern's own twentieths of a second): as many
 *  throws as end, hands down, within the move's planned length. A cut never changes it: the drawing stops there. */
export function juggleRecord(g: Gesture): JuggleV1 | null {
  const j = g.juggle;
  if (!j) return null;
  const startTick = Math.round(g.start / TICK), length = Math.round(j.until / TICK) - startTick;
  let throws = juggleThrows(Math.max(0, length - JUGGLE_EDGES) / (1_000_000 / TICK));
  if (JUGGLE_EDGES + JUGGLE.BEAT * throws > length) throws = 0;
  return { item: j.item, hand: j.hand, startTick, throws };
}

/** The juggle drawn at world time t: the record of the newest begun, from its start until the world's move ends (its
 *  planned end, or the run's end when that cuts it first) or its hands are down, whichever is sooner. Nothing is drawn
 *  past the world's move: a gather after a cut would need a phase the world publishes. A later record of the same run
 *  on the same thing while the first is planned (a repeated move's record again for viewers who come in late)
 *  continues it. Null when none is drawn. */
export function juggleAt(gestures: readonly Gesture[] | undefined, t: number): JuggleV1 | null {
  let g: Gesture | undefined;
  for (const x of gestures ?? []) {
    if (!x.juggle || x.start > t) continue;
    if (g?.juggle && g.run === x.run && g.juggle.item === x.juggle.item && x.start < g.juggle.until) continue;
    g = x;
  }
  const s = g && t < g.end ? juggleRecord(g) : null;
  if (!s) return null;
  return t / TICK < s.startTick + juggleTimes(s).end ? s : null;
}

/** Ends the gesture of the move that started at `start` at `at` (a held move let go, 0.134 T2). */
export function endGesture(gestures: Gesture[], start: number, at: number, run?: string): void {
  for (const g of gestures) if ((run === undefined || g.run === run) && g.start === start && at < g.end) g.end = Math.max(g.start, at);
}

/** Ends a body's gesture running at `at` (its run ended early); one that has not begun or is over stays as it is. */
export function cut(gestures: Gesture[], at: number, run?: string): void {
  for (const g of gestures) if ((run === undefined || g.run === run) && g.start <= at && at < g.end) g.end = at;
}

/** #8653: for each hand, where the world had the thing it last took (or put) rest, world metres, and when, world µs: a
 *  seated body keeps what it took from beside it about that high (humans.ts). Null with none in the last TAKEN_FOR.
 *  #11242: and, `given`, the hands whose reach at `t` is one of a give, from its start to its end, each with the world's moment of it. */
export function takenAt(gestures: readonly Gesture[] | undefined, t: number): TakenAt | null {
  let out: TakenAt | null = null;
  for (const g of gestures ?? []) if (g.activity === REACH && g.hand && g.touch && g.start + REACH_IN <= t && t < g.start + REACH_IN + TAKEN_FOR) (out ??= {})[g.hand] = [g.touch[0] / 1000, g.touch[2] / 1000, g.touch[1] / 1000, g.start + REACH_IN];
  for (const g of gestures ?? []) if (g.given && g.hand && g.start <= t && t < g.end) ((out ??= {}).given ??= {})[g.hand] = g.start + REACH_IN;
  return out;
}
export type TakenAt = { left?: [number, number, number, number]; right?: [number, number, number, number]; given?: { left?: number; right?: number } };
/** How long the page goes by that place, µs: a body's gestures are kept a little over a minute (bridge.ts). */
export const TAKEN_FOR = 60_000_000;

/** #8653: the reach still under way at `t` though a looped move has begun since: a loop lasts, so it is drawn from the
 *  reach's end and the hand is not taken off the thing partway (how long an arm takes is the page's stand-in, REACH_IN
 *  and the rest, so the loop's start is drawn late by what is left of it). Any other move begun since cuts the reach. */
function reachNow(gestures: readonly Gesture[] | undefined, t: number): Gesture | null {
  let out: Gesture | null = null;
  for (const g of gestures ?? []) if (g.start <= t && (g.activity === REACH || !g.activity || !LOOPS.has(g.activity))) out = g;
  return out?.activity === REACH && t < out.end ? out : null;
}

/** #8653: the gestures with each reach ended where the body starts to get up, sit or lie down during it: what was taken
 *  is taken, and the arm does not stay out at the place while the body leaves it. The same list when none is. */
export function reachesCut(gestures: readonly Gesture[] | undefined, moves: readonly SeatMove[] | undefined): readonly Gesture[] | undefined {
  if (!gestures || !moves?.length) return gestures;
  let out: Gesture[] | null = null;
  gestures.forEach((g, i) => { if (g.activity !== REACH) return; const m = moves.find((x) => x.start > g.start && x.start < g.end); if (m) (out ??= [...gestures])[i] = { ...g, end: m.start }; });
  return out ?? gestures;
}

/** #9685: by hand, the place (world metres) and the start (world µs) of the reach each hand is on at `t`, where one begins before
 *  another is over, of the other hand or the same: two things taken at once are two reaches, each with its own arm and its own
 *  clock. Where a hand's own overlap, the one by which it is farther out at `t` says it, the later of two alike: kept to the first,
 *  the hand was out again in one frame when that was over; then a fifth number says when the first of them began, and a sixth the one it goes over to within this tick. A hand that is back
 *  stays in it as long as the others go on, so that its arm has something to ease out of. Null while no two overlap (`touchAt`, `gestureHandAt` and the activity's age say it), and
 *  after a move that cuts them (as `reachNow`). A reach that begins in the very tick such a move cut another says its own too: the
 *  body is said to reach on, with no word of a new one. */
export function reachesAt(gestures: readonly Gesture[] | undefined, t: number): Reaches | null {
  let out: Reaches = {}, over: Partial<Record<'left' | 'right', number>> = {}, starts: Partial<Record<'left' | 'right', number[]>> = {}, overlap = false;
  let cutIn = NaN; // the tick in which a move cut a reach short
  const clear = () => { out = {}; over = {}; starts = {}; overlap = false; }, tickOf = (us: number) => Math.ceil(us / TICK);
  for (const g of gestures ?? []) {
    if (g.start > t) break;
    if (g.activity === REACH) {
      if (Object.values(over).some((end) => g.start <= end)) overlap = true; else { clear(); overlap = tickOf(g.start) === cutIn; }
      const hand = g.hand ?? 'right', at = pointOf(g, g.start), last = over[hand];
      const begun = starts[hand] = [...(last !== undefined && g.start <= last ? starts[hand]! : []), g.start];
      const by = (u: number) => begun.reduce((x, y) => (outAfter(u - y) >= outAfter(u - x) ? y : x)), start = by(t), next = by(t + TICK);
      if (at) out[hand] = [at[0], at[1], at[2], start, ...(start !== next ? [begun[0], next] : start !== begun[0] ? [begun[0]] : []), ...at.slice(3) as number[]];
      over[hand] = g.end;
    } else if (!g.activity || !LOOPS.has(g.activity)) { if (Object.values(over).some((end) => g.start < end)) cutIn = tickOf(g.start); clear(); }
  }
  return overlap ? out : null;
}
/** (#11415: then, where the place has one, the four numbers of its shape.) */
export type Reaches = { [hand in 'left' | 'right']?: [...NonNullable<TakenAt[hand]>, ...number[]] };
/** How far out a hand is `age` µs into its reach, 0 to 1 (as the page draws it, before its ease). */
const outAfter = (age: number) => Math.max(0, Math.min(1, age / REACH_IN, (REACH_IN + REACH_HOLD + REACH_OUT - age) / REACH_OUT));

/** The gesture playing at world time t (the newest begun, or the reach a loop waits for), or null. */
export function gestureNow(gestures: readonly Gesture[] | undefined, t: number): Gesture | null {
  let out: Gesture | null = reachNow(gestures, t);
  if (out) return out;
  for (const g of gestures ?? []) if (g.start <= t && t < g.end) out = g;
  return out;
}

/** Where the gesture playing at world time t is aimed (its target's world x and z, mm), or null. */
export function towardAt(gestures: readonly Gesture[] | undefined, t: number): [number, number] | null {
  const toward = gestureNow(gestures, t)?.toward;
  return toward ? [toward[0], toward[1]] : null;
}

/** How long a one-hand gesture's recorded hand still names the arm after its end, µs: past a wave's own return
 *  (wave-blend.ts, 2 s) and a gesture's crossfade back to rest, so the arm that lowers is the arm that rose. */
export const HAND_RETURN = 2_500_000;
/** #6028: the hand the world recorded for the one-hand gesture (ONE_HAND_GESTURES) that is drawn, or, under another move (a look or
 *  a nod over a wave) and as its arm returns, for the one that ends last. Null when that gesture
 *  names two hands or none, or there is none (drawn as it always was). */
export function gestureHandAt(gestures: readonly Gesture[] | undefined, t: number): 'left' | 'right' | null {
  const oneHand = (g: Gesture | null) => !!g?.activity && ONE_HAND_GESTURES.has(g.activity);
  let g = gestureNow(gestures, t);
  if (!oneHand(g)) { g = null; for (const x of gestures ?? []) if (x.start <= t && oneHand(x) && (!g || x.end >= g.end)) g = x; }
  return g?.hand && t < g.end + HAND_RETURN ? g.hand : null;
}

/** #10373: the hand the world recorded for the looped move under way at `t` (a diner's eating), while it goes on, also under a
 *  reach or another move of the other hand, and while its arm returns; null when it names two hands or none, or there is none. */
export function loopHandAt(gestures: readonly Gesture[] | undefined, t: number): 'left' | 'right' | null {
  let g: Gesture | undefined;
  for (const x of gestures ?? []) if (x.start <= t && x.activity && LOOPS.has(x.activity)) g = x;
  return g?.hand && t < g.end + HAND_RETURN ? g.hand : null;
}

/** #10451: the hand the world recorded for the move that is drawn at `t`: a hand that holds a thing leaves its hold for its own
 *  move only. Of the drawn one alone, so the hand changes in the frame the activity does, where the arms' ease begins: with an
 *  older move still going on under it, it would jump as that one ended. Null when it names two hands or none, and for a reach,
 *  which the page draws and the world does not name. */
export function moveHandAt(gestures: readonly Gesture[] | undefined, t: number): 'left' | 'right' | null {
  const g = gestureNow(gestures, t);
  return g?.activity && g.activity !== REACH && g.hand ? g.hand : null;
}

/** The activity of the gesture playing at world time t, or null (none, or a hand hold). */
export function gestureAt(gestures: readonly Gesture[] | undefined, t: number): string | null {
  return gestureNow(gestures, t)?.activity ?? null;
}

/** How late a take may record that a gesture ended, µs: at the start of the next of the live page's half-second windows. */
const SAMPLE_LATE = 500_000;
/** Keep only the recorded free-hand recovery after an early run end; never extend the activity itself. */
export function pressAt(gestures: readonly Gesture[] | undefined, t: number): FormPress[] | null {
  const out: FormPress[] = [];
  const latest = (gestures ?? []).filter(g=>g.start<=t).at(-1);
  for (const g of gestures ?? []) {
    const p = g.press; if (!p || g.start > t) continue;
    const cut = g.end < p.end ? g.end : undefined;
    // Retain a zero-weight normal endpoint through the renderer's 0.3s generic fade window, which opens where the take
    // records the native end (SAMPLE_LATE): let go inside it, the hand is drawn out again by the generic pose (#8653).
    // This is metadata only: gestureAt still ends at the native end.
    const end = cut === undefined ? p.end + 300_000 + SAMPLE_LATE : cut + Math.max(300_000,p.end-p.contact);
    if (t < end) out.push({ ...p, current:g===latest, ...(cut === undefined ? {} : { cut }) });
  }
  return out.length ? out : null;
}
