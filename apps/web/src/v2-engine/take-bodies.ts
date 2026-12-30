// Stage 4 (#4175): what a v2 body is doing beyond walking, in the old take's words. A body in a thing's slot sits on it
// (or lies, on a bed); a thing whose frame is a body is held by it. Pure: the bridge records these as parts arrive and
// takes.ts writes them into each chunk as the old server's changes (`activity`, `seatHeight`, `prop`).

import type { PlayedAt } from './played-at.ts';
import { lookBody, seedOf } from '../humanoid/look.ts';
import type { BodySlot } from './source/kind-bounds.ts';
import { insideReady, laidIn, type LieIn } from '../../../../mars/viewer/app/engine-view/lie-in.ts';
import { roundAt, STEERING_HANDS, type Round } from '../../../../mars/viewer/app/engine-view/round-thing.ts';
import type { Hangs } from '../../../../mars/viewer/app/engine-view/hanging.ts';
import type { Levers, Pulls } from '../../../../mars/viewer/app/engine-view/levers.ts';
import type { HeldSet } from '../../../../mars/viewer/app/engine-view/held-entry.ts';
import { MANIPULATOR, resourcesOf, type DefaultFamily } from './source/family-record.ts';
import { isPlayer } from './source/source.ts';
import { floorUnder } from './take-floor.ts';

/** #10414: the tops of the two pedals of the thing a body drives, as built, and the thing's own middle, m from the body's
 *  ground point: how far ahead of it, (how high,) how far to its right. */
export type Pedals = { at: [[number, number, number], [number, number, number]]; of: [number, number] };
/** A body's seat while it is in a slot: the slot's height above its thing's base (mm), and whether it lies there. */
/** `heading` (radians, atan2(dz, dx)): the way a sitter faces, out of the seat (the slot's yaw turning the thing's +z),
 *  and the way the feet of somebody lying point, the head the other way; absent for a ride. */
/** A body's place in a thing's slot, as the take draws it: its seat's height over the floor (mm), lying or riding, the
 *  heading it faces out of, and (#6812) `in`, the page's id of the thing whose slot it is, so the body is drawn in that
 *  thing's drawn frame (a boat's bob and roll). */
export type Seat = { height: number; lie: boolean; /** #11303: of who lies in it: where one stands beside it, m from its point: towards their feet, and to their one side */ beside?: [number, number]; /** #11741: where its entry says how the place to lie in goes on (lie-within.ts `LieIn`), and how high the edge is one gets in over, mm like `height` */ within?: LieIn; edge?: number; ride?: true; heading?: number; /** #4932: the way it faces at world time t, once its thing was driven off */ turns?: (t: number) => number | null; /** #4932: the way it faced as it was left, where the thing had been driven since */ left?: number; /** #4932: what it steers its thing by, m from its ground point: how far ahead of it, how high, how far to its right */ holds?: [number, number, number]; /** #11076: and what is round there, for the left hand and the right, in the same axes */ rounds?: [Round | null, Round | null]; /** #10414: what it pedals its thing by (`Pedals`) */ pedals?: Pedals; /** #11068: what it drives its thing by, that thing's node, and when it set out and stopped as of world time t */ levers?: Levers & { thing: string; pulls: (t: number) => Pulls | null }; /** #11134: the place hangs, and goes to and fro with whoever is in it (hanging.ts); `most`: as far as it may go for what stands round it as of world time t */ hang?: Omit<Hangs, 'most' | 'since' | 'until' | 'off'> & { most: (t: number) => number }; in?: string; /** #8134: the kind of the thing whose slot it is */ of?: string };
/** #6812: the highest seat (mm over the floor) the page's seated pose reaches with its feet on the floor
 *  (mars/viewer/app/engine-view/humans.ts takes a seat height up to 1.2 m). A higher seat (a carousel's horse) is drawn
 *  with the body's feet off the floor, so its seat is still where the world has the slot. */
export const SEAT_REACH = 1200;

/** Things a body lies on rather than sits on, by kind name (`<pack>:<name>@<rev>`). */
const LIE_ON = /(^|[:_-])(bed|bunk|cot|hammock|mattress|sleeping[_-]?(?:bag|mat)|futon)([_-]|@|$)/i;

/** How far from the place it is driven from a grip is still one for whoever sits there, mm. */
const ARM = 900;
/** #4932: the place an entry says its thing is driven from, and the grip whoever sits there steers it by (the point its
 *  `steer` form's move is made at): a handlebar, a wheel, a tiller. #10926: of one that goes along its line while somebody
 *  sits there, which has no such form, the grip nearest to that place. */
function steeredFrom(entry: unknown): { slot: string; holds?: number[]; line?: true } | null {
  type Form = { steps?: { step?: unknown; at?: unknown }[] };
  type At = { role?: unknown; at_mm?: unknown };
  const e = entry as { vehicle?: { drive?: unknown; steer?: unknown }; ride?: { line?: { driver?: unknown } }; slots?: Record<string, At>; points?: Record<string, At>; forms?: Record<string, Form> };
  const spot = (at: unknown): at is number[] => Array.isArray(at) && at.length === 3 && at.every(Number.isSafeInteger);
  const driver = e.ride?.line?.driver, from = typeof driver === 'string' ? e.slots?.[driver]?.at_mm : undefined;
  if (typeof driver === 'string' && spot(from)) {
    const far = (at: number[]) => Math.hypot(...at.map((x, i) => x - from[i]));
    const near = Object.values(e.points ?? {}).flatMap((p) => p?.role === 'grip' && spot(p.at_mm) && far(p.at_mm) <= ARM ? [p.at_mm] : []).sort((a, b) => far(a) - far(b))[0];
    return { slot: driver, line: true, ...(near ? { holds: near } : {}) };
  }
  const slot = e.vehicle?.drive, steps = typeof e.vehicle?.steer === 'string' ? e.forms?.[e.vehicle.steer]?.steps : undefined;
  if (typeof slot !== 'string' || !Array.isArray(steps)) return null;
  const at = steps.find((s) => s?.step === 'move' && typeof s.at === 'string')?.at as string | undefined, point = at === undefined ? undefined : e.points?.[at];
  return point?.role === 'grip' && spot(point.at_mm) ? { slot, holds: point.at_mm } : null;
}

/** #11076: what is round where whoever faces the thing's front holds it with both hands, the left and the right. */
function roundsOf(shapes: unknown, at: number[]): { rounds?: [Round | null, Round | null] } {
  const [left, right] = [1, -1].map((side) => roundAt(shapes, [at[0] + side * STEERING_HANDS * 500, at[1], at[2]]));
  return left || right ? { rounds: [left, right] } : {};
}

/** A contact point is on a crank's part when it is this near the part's middle, mm. */
const ON_CRANK = 60;
/** #10414: the two pedals of a thing: the contact points its entry has on parts of its shape that are its `crank`. */
function pedalsOf(entry: unknown): [number[], number[]] | null {
  const e = entry as { points?: Record<string, { role?: unknown; at_mm?: unknown }>; looks?: { shape?: { shapes?: { role?: unknown; at?: unknown }[] } } };
  const point = (at: unknown): at is number[] => Array.isArray(at) && at.length === 3 && at.every(Number.isFinite);
  const cranks = (Array.isArray(e.looks?.shape?.shapes) ? e.looks.shape.shapes : []).flatMap((s) => s?.role === 'crank' && point(s.at) ? [s.at] : []);
  const on = cranks.length ? Object.values(e.points ?? {}).flatMap((p) => p?.role === 'contact' && point(p.at_mm) && cranks.some((c) => Math.hypot(...c.map((x, i) => x - (p.at_mm as number[])[i])) <= ON_CRANK) ? [p.at_mm] : []) : [];
  return on.length === 2 && on[0][0] !== on[1][0] ? [on[0], on[1]] : null;
}
/** #11068: the two levers a thing is driven by, each its pivot and its hand's place: the contact points its entry has on parts of
 *  its shape that are its `lever`. */
function leversOf(entry: unknown): BodySlot['levers'] | null {
  const e = entry as { points?: Record<string, { role?: unknown; at_mm?: unknown }>; looks?: { shape?: { shapes?: { role?: unknown; at?: unknown; pivot?: unknown }[] } } };
  const point = (at: unknown): at is number[] => Array.isArray(at) && at.length === 3 && at.every(Number.isFinite);
  const parts = (Array.isArray(e.looks?.shape?.shapes) ? e.looks.shape.shapes : []).flatMap((x) => x?.role === 'lever' && point(x.at) && point(x.pivot) ? [{ at: x.at, pivot: x.pivot }] : []);
  const on = parts.length ? Object.values(e.points ?? {}).flatMap((p): [number[], number[]][] => {
    const at = p?.role === 'contact' && point(p.at_mm) ? p.at_mm : null, part = at && parts.find((x) => Math.hypot(...x.at.map((v, i) => v - at[i])) <= ON_CRANK);
    return at && part ? [[part.pivot, at]] : [];
  }) : [];
  return on.length === 2 && on[0][0][0] !== on[1][0][0] ? [on[0], on[1]] : null;
}

/** #4932: how high over the thing's base (mm) the feet of whoever sits at `at` rest: at the contact point its entry has before
 *  that place and lower down, where a sitter's feet come to (a car's floor, a footrest), else on the floor drawn there (#11278,
 *  `floorUnder`). What is pedalled has its cranks (`pedalsOf`). */
function feetOf(entry: unknown, at: readonly number[], yawMdeg: number): number | undefined {
  const e = entry as { points?: Record<string, { role?: unknown; at_mm?: unknown }>; looks?: { shape?: { shapes?: { role?: unknown }[] } } };
  if (e.looks?.shape?.shapes?.some?.((s) => s?.role === 'crank')) return undefined;
  const a = yawMdeg / 1000 * Math.PI / 180, on = Object.values(e.points ?? {}).flatMap((p) => {
    if (p?.role !== 'contact' || !Array.isArray(p.at_mm) || p.at_mm.length !== 3 || !p.at_mm.every(Number.isFinite)) return [];
    const [x, high, z] = [p.at_mm[0] - at[0], p.at_mm[1], p.at_mm[2] - at[2]], ahead = x * Math.sin(a) + z * Math.cos(a), aside = x * Math.cos(a) - z * Math.sin(a);
    return high > 0 && at[1] - high > 200 && ahead > 0 && ahead < 700 && Math.abs(aside) < 250 ? [high] : [];
  });
  return on.length ? Math.max(...on) : floorUnder(e.looks?.shape, at, yawMdeg);
}

/** #11134: a body place at `at` that hangs: it is under the pivot of parts of its thing's shape that are its `hang`. They turn about
 *  the longer level way across them (a swing's two ropes, a hammock's two ends). Whoever sits there facing the thing's front holds on where the
 *  entry has a contact point for each hand on what it hangs by. */
function hangOf(entry: unknown, at: readonly number[]): { hang: NonNullable<BodySlot['hang']>; holds?: number[]; rounds?: BodySlot['rounds'] } | null {
  type Shape = { role?: unknown; at?: unknown; pivot?: unknown; size?: unknown; r?: unknown; scale?: unknown };
  const e = entry as { points?: Record<string, { role?: unknown; at_mm?: unknown }>; looks?: { shape?: { shapes?: Shape[] } } }, shapes = e.looks?.shape?.shapes;
  const point = (v: unknown): v is number[] => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);
  const over = (q: unknown): q is number[] => point(q) && Math.hypot(q[0] - at[0], q[2] - at[2]) <= UNDER_PIVOT && q[1] - at[1] > UNDER_PIVOT;
  const pivot = Array.isArray(shapes) ? shapes.find((s) => s?.role === 'hang' && over(s.pivot))?.pivot as number[] | undefined : undefined; if (!pivot) return null;
  const parts = shapes!.filter((s) => s?.role === 'hang' && point(s.at) && String(s.pivot) === String(pivot));
  const across = (i: 0 | 2) => { const ends = parts.flatMap((s) => { const half = point(s.size) ? s.size[i] / 2 : (typeof s.r === 'number' ? s.r : 0) * (point(s.scale) ? s.scale[i] / 1000 : 1), c = (s.at as number[])[i]; return [c - half, c + half]; }); return Math.max(...ends) - Math.min(...ends); };
  const on = Object.values(e.points ?? {}).flatMap((p) => p?.role === 'contact' && point(p.at_mm) && p.at_mm[1] > at[1] && p.at_mm[1] < pivot[1] && Math.abs(p.at_mm[0] - at[0]) < 500 && Math.abs(p.at_mm[2] - at[2]) < 500 ? [p.at_mm] : []).sort((a, b) => b[0] - a[0]);
  const held = on.length === 2 && on[0][0] > at[0] && on[1][0] < at[0];
  return { hang: { pivot, axis: across(0) >= across(2) ? 'x' : 'z', under: pivot[1] - at[1], ...(held ? { held } : {}) },
    ...(held ? { holds: on[0].map((v, i) => (v + on[1][i]) / 2), rounds: [roundAt(shapes, on[0]), roundAt(shapes, on[1])] as BodySlot['rounds'] } : {}) };
}
/** A place that hangs is this near under its pivot, to the side, and at least this far down, mm. */
const UNDER_PIVOT = 300;

/** A body's place; `line` (#10926): its thing goes along its line while somebody sits there; `by` (#11264): the point its entry has one stand at
 *  beside it, mm in the thing's own frame; `climbed` (#11367): it is reached by a line of holds; `exchange`: the side of a rally it belongs to, with
 *  the numbers of the fields that count its hits and say whose turn it is. */
export type BodyPlace = BodySlot & { line?: true; by?: number[]; climbed?: true; exchange?: { role: string; count: number; turn: number }; /** #11741: its ends and its slope, and the edge one gets in over, mm over the floor */ within?: LieIn; edge?: number };

/** The side of a rally the standing place `slot` belongs to: a role whose turn an enum field `turn` says by the role's name, in an entry that
 *  counts the hits in `strokes`. */
function exchangeOf(entry: unknown, slot: string): BodyPlace['exchange'] {
  const e = entry as { state?: Record<string, { type?: string; n: number; values?: string[] }>; roles?: Record<string, { places?: { slots?: unknown }; turn?: { field?: string } }> };
  const count = e.state?.strokes, turn = e.state?.turn;
  if (count?.type !== 'int' || turn?.type !== 'enum') return undefined;
  const role = turn.values?.find((r) => { const slots = e.roles?.[r]?.places?.slots; return e.roles?.[r]?.turn?.field === 'turn' && Array.isArray(slots) && slots.includes(slot); });
  return role ? { role, count: count.n, turn: turn.n } : undefined;
}

/** #11544: a body's place of a thing `k` times as large as its kind. */
export function placeTimes(p: BodyPlace, k: number): BodyPlace {
  const at = (v: number[]) => v.map((x) => x * k), round = (r: Round | null): Round | null => r && { ...r, at: [r.at[0] * k, r.at[1] * k, r.at[2] * k], r: r.r * k };
  const lever = ([a, b]: [number[], number[]]): [number[], number[]] => [at(a), at(b)], [slot, x, y, z, ...rest] = p.row;
  return { ...p, row: [slot, x * k, y * k, z * k, ...rest], ...(p.by ? { by: at(p.by) } : {}), ...(p.holds ? { holds: at(p.holds) } : {}), ...(p.rounds ? { rounds: [round(p.rounds[0]), round(p.rounds[1])] } : {}),
    ...(p.thick !== undefined ? { thick: p.thick * k } : {}), ...(p.pedals ? { pedals: lever(p.pedals) } : {}), ...(p.levers ? { levers: [lever(p.levers[0]), lever(p.levers[1])] } : {}),
    ...(p.hang ? { hang: { ...p.hang, pivot: at(p.hang.pivot), under: p.hang.under * k } } : {}), ...(p.feet !== undefined ? { feet: p.feet * k } : {}),
    ...(p.within ? { within: [p.within[0] * k, p.within[1] * k, p.within[2]] as LieIn } : {}), ...(p.edge !== undefined ? { edge: p.edge * k } : {}) };
}

/** Body places declared by an entry. Their numbers follow the native entry order, including non-body slots. */
export function bodySlotsOf(entry: unknown): BodyPlace[] {
  const e = entry as { owner?: unknown; slots?: Record<string, { admits?: unknown; at_mm?: unknown; posture?: unknown; yaw_mdeg?: unknown; most?: unknown; stand?: unknown; holds_mm?: unknown; length_mm?: unknown; slope_mdeg?: unknown; edge_mm?: unknown }>; points?: Record<string, { at_mm?: unknown }> } | null;
  if (!e || e.owner !== 'thing' || !e.slots || typeof e.slots !== 'object') return [];
  const steered = steeredFrom(entry), pedals = steered ? pedalsOf(entry) : null, levers = leversOf(entry), shapes = (entry as { looks?: { shape?: { shapes?: unknown } } }).looks?.shape?.shapes, driven = (entry as { vehicle?: { drive?: unknown } }).vehicle?.drive;
  const thick = levers ? roundAt(shapes, levers[0][1])?.r : undefined;
  return Object.entries(e.slots).flatMap(([name, s], i) => {
    if (s?.admits !== 'body' || !Array.isArray(s.at_mm) || s.at_mm.length !== 3 || !s.at_mm.every(Number.isSafeInteger)) return [];
    const posture = s.posture === 'sit' || s.posture === 'lie' ? s.posture : 'stand', yaw = typeof s.yaw_mdeg === 'number' ? s.yaw_mdeg : 0;
    const feet = posture === 'sit' ? feetOf(entry, s.at_mm, yaw) : undefined, hung = posture === 'stand' ? null : hangOf(entry, s.at_mm);
    const by = posture === 'lie' && typeof s.stand === 'string' ? e.points?.[s.stand]?.at_mm : undefined;
    const exchange = posture === 'stand' ? exchangeOf(entry, name) : undefined;
    return [{ row: [i + 1, ...s.at_mm, yaw, typeof s.most === 'number' ? s.most : 1], posture, ...(exchange ? { exchange } : {}), ...(Array.isArray(by) && by.length === 3 && by.every(Number.isSafeInteger) ? { by: by as number[] } : {}), ...(Array.isArray(s.holds_mm) && s.holds_mm.length ? { climbed: true as const } : {}), ...(posture === 'lie' ? laidIn(s) : {}), ...(steered?.slot === name ? { ...(steered.holds ? { holds: steered.holds, ...roundsOf(shapes, steered.holds) } : {}), ...(steered.line ? { line: true } : {}), ...(pedals ? { pedals } : {}) } : {}), ...(levers && driven === name ? { levers, ...(thick ? { thick } : {}) } : {}), ...(hung ? { ...hung, ...(yaw ? { holds: undefined, rounds: undefined } : {}) } : {}), ...(feet === undefined ? {} : { feet }) }];
  });
}

/** A declared standing place keeps the recorded root (including its platform height). Only a declared seat/bed
 *  lowers the take's root to the floor and supplies seatHeight: to where its entry says the feet rest (`feet`), when it does.
 *  Legacy kinds without an entry keep their old rule. */
export function seatOf(kind: string, slot: readonly number[] | undefined): Seat;
export function seatOf(kind: string, slot: readonly number[] | undefined, declared: BodySlot | undefined): Seat | undefined;
export function seatOf(kind: string, slot: readonly number[] | undefined, declared?: BodySlot): Seat | undefined {
  if (declared?.posture === 'stand') return undefined;
  const place = declared as BodyPlace | undefined;
  if (place?.within || place?.edge) void insideReady(); // #11741: how one is drawn there, on its way before the picture of it
  return { height: Math.max(0, (slot?.[2] ?? 0) - (declared?.feet ?? 0)), lie: declared ? declared.posture === 'lie' : LIE_ON.test(kind), ...(place?.within ? { within: place.within } : {}), ...(place?.edge ? { edge: place.edge } : {}) };
}

/** The old take's posture for a still body at `seat` (null: standing). K4 (0.135): in a ride's slot (a thing on a course,
 *  a balloon's basket) it stands at the slot and rides (activity-poses.ts `ride`: hands on the rim). */
export const postureOf = (seat: Seat | null | undefined) => (seat ? (seat.ride ? 'ride' : seat.lie ? 'lie' : 'sit') : null);

/** The old renderer's hand props (mars/viewer/app/engine-view/activity-poses.ts PROPS), by words in a thing's kind. */
const PROP_WORDS: [RegExp, string][] = [
  [/book|novel|journal|notebook/, 'book'], [/cup|mug|glass|bottle|flask|teapot/, 'cup'], [/plate|bowl|dish/, 'plate'],
  [/flower|bouquet|rose|tulip/, 'flower'], [/bread|loaf|bun/, 'bread'], [/letter|envelope|note|card/, 'letter'],
  [/pen|pencil|quill/, 'pen'], [/brush/, 'brush'], [/spoon|ladle/, 'spoon'], [/guitar/, 'guitar'], [/violin|fiddle/, 'violin'],
  [/flute/, 'flute'], [/frisbee/, 'frisbee'], [/boule|ball/, 'boule'], [/rod/, 'rod'], [/apple|fruit|food|sandwich|cake/, 'food'],
  [/basket/, 'basket'], [/dumbbell/, 'dumbbell'], [/hammer|mallet/, 'tool'],
];

/** The stand-in the old page's poses know a held thing of `kind` by; `thing`, which draws nothing, for one they have none for (it
 *  was drawn as a hammer). */
export function propOf(kind: string): string {
  const name = kind.split('@')[0].split(':').pop()!.toLowerCase();
  for (const [re, prop] of PROP_WORDS) if (re.test(name)) return prop;
  return 'thing';
}

/** #8134: the instrument the old page's music pose plays (activity-poses.ts `play-music`: drums, a piano's or a
 *  keyboard's keys, a bow or a flute), by words in the kind of the thing a player sits at, as props are found. */
const INSTRUMENT_WORDS: [RegExp, string][] = [
  [/drum/, 'drums'], [/piano|keyboard/, 'piano'], [/bass/, 'bass'], [/cello/, 'cello'], [/viola/, 'viola'],
  [/violin|fiddle/, 'violin'], [/guitar/, 'guitar'], [/flute/, 'flute'],
];

/** The instrument a body playing music at a thing of `kind` plays, or null. */
export function instrumentOf(kind: string | undefined): string | null {
  if (!kind) return null;
  const name = kind.split('@')[0].split(':').pop()!.toLowerCase();
  for (const [re, instrument] of INSTRUMENT_WORDS) if (re.test(name)) return instrument;
  return null;
}

/** #11931: whoever a thing is played by: the ends of its kind's own `player` link, while its `music` is not `silent`. */
export type Plays = { at: number; kind: string | null; /** #12026: the thing */ of?: string; /** and where it is played by hand at `t` (`handsAt`) */ hands?: (t: number) => PlayedAt[] };
const sounds = (music: unknown) => typeof music === 'string' && !/^(.*:)?silent(@|$)/.test(music);
type Thing = { id: string; kind: string; fields?: Record<number, unknown>; links?: [string, string][]; players?: string[] };
/** #11931: who plays what as the stream says it, kept for the page (bridge.ts). */
export class Players {
  /** The things with a player by their kind's own link, and who: a Soul (a kind's link is `from` a Soul), or a body. */
  private readonly of = new Map<string, string[]>();
  /** #12009: the number of a creator's own kind's `music`: the page's table of fields has the library's kinds only. */
  private readonly own = new Map<string, number>();
  learn(kind: string, state?: { music?: { n?: number } }): void { if (state?.music?.n) this.own.set(kind, state.music.n); }
  /** A thing's record came. */
  see(n: Thing): void {
    const by = n.players ?? n.links?.flatMap(([type, end]) => (isPlayer(type) ? [end] : []));
    if (by?.length) this.of.set(n.id, by); else this.of.delete(n.id);
  }
  gone(id: string): void { this.of.delete(id); }
  /** What each body plays from `at` on: the kind of the thing that has it for its player, while its music sounds. */
  observe<N extends Thing>(at: number, nodes: ReadonlyMap<string, N>, tracks: ReadonlyMap<string, { node: { soul?: string | null } | null; plays?: Plays[] }>, state: (n: N) => Record<string, unknown> | null, hands?: (id: string, t: number) => PlayedAt[]): void {
    const plays = new Map<string, N>();
    for (const [id, bodies] of this.of) { const n = nodes.get(id); if (n && sounds(state(n)?.music ?? n.fields?.[this.own.get(n.kind)!])) for (const b of bodies) plays.set(b, n); }
    for (const [id, t] of tracks) { const n = plays.get(id) ?? plays.get(t.node?.soul?.replace(/^soul-(\w+)-(\d+)$/, '$1.$2') ?? ''), last = t.plays?.at(-1); if ((last?.kind ?? null) !== (n?.kind ?? null) || last?.of !== n?.id) (t.plays ??= []).push({ at, kind: n?.kind ?? null, ...(n && { of: n.id, hands: (t: number) => hands?.(n.id, t) ?? [] }) }); }
  }
  /** Keeps the last word before `cut` and what came after it. */
  forget(plays: Plays[] | undefined, cut: number): void { while (plays && plays.length > 1 && plays[1].at < cut) plays.shift(); }
}

/** A change of what a body holds: world time (µs) and the prop, null when its hands are empty again. */
export type Held = { at: number; prop: string | null };

/** Public held-record observations. No observation before t means unknown, not an empty hand. */
export function heldEntriesAt(history: readonly HeldSet[] | undefined, t: number): HeldSet | undefined {
  let found: HeldSet | undefined;
  for (const sample of history ?? []) { if (sample.observedAt > t) break; found = sample; }
  return found;
}

/** What `held` (in time order) has in the hand at world time `t` µs. */
export function heldAt(held: readonly Held[] | undefined, t: number): string | null {
  let prop: string | null = null;
  for (const h of held ?? []) { if (h.at > t) break; prop = h.prop; }
  return prop;
}

/** Both pages' default people, in the same order (v2/web/src/crowd/bodies.ts BODIES; people-light.ts PEOPLE). */
export const LOOKS = ['casual', 'punk', 'woman'] as const;
/** The v2 page's id hash (crowd/bodies.ts: FNV-1a) and the old page's (people-light.ts hashId). */
const fnv = (s: string) => { let h = 2166136261; for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619); return h >>> 0; };
const legacyHash = (s: string) => { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) >>> 0; return h; };

/** The default look the v2 page gives body node `id` (no body-kind hash): one of LOOKS by its id. */
export const defaultLookOf = (id: string) => LOOKS[fnv(id) % LOOKS.length];

/** The take entity id for body node `id` whose old-page look is `look`: the old page picks a default person by the
 *  entity id's hash, so `base` gets one letter that makes that pick `look` (h·31 + c, mod 3: a, b and c cover all three). */
export function entityWithLook(base: string, look: string): string {
  const want = LOOKS.indexOf(look as (typeof LOOKS)[number]);
  if (want < 0) return base;
  for (const c of 'abc') if (legacyHash(`${base}_${c}`) % LOOKS.length === want) return `${base}_${c}`;
  return base;
}

/** One body of the v2 catalogue (`souls/bodies/1`, v2/tools/import-body/presets.ts Entry): its hash and the old page's
 *  record of the same body (`legacy[0]`, a BODY-v1 RenderBody). */
export type BodyResource = readonly [string, number, number?];
export type CatalogueBody = { hash: string; /** Its size class (`replica::kinds::sizes`). */ size?: string; legacy?: unknown[]; entry?: string; entryHash?: string; resources?: readonly BodyResource[] };

/** Read only hash-verified companion metadata. Missing/ambiguous slots stay unknown. */
export function bodyResources(value: unknown): readonly BodyResource[] | undefined {
  if (!Array.isArray(value) || !value.length || value.some(r => !Array.isArray(r) || r.length < 2 || r.length > 3
    || typeof r[0] !== 'string' || !Number.isSafeInteger(r[1]) || r[2] !== undefined && (!Number.isSafeInteger(r[2]) || r[2] < 1))) return undefined;
  if (new Set(value.map(r => r[0])).size !== value.length) return undefined;
  const slots = value.filter(r => r[1] === 2 && r[2] !== undefined).map(r => r[2]);
  if (new Set(slots).size !== slots.length) return undefined;
  return value.map(r => Object.freeze([...r]) as BodyResource);
}

/** Existing catalogue entryHash binds model JSON and its additive resource metadata to this exact body kind. */
export async function loadBodyResources(rows: readonly CatalogueBody[], base: string, read: typeof fetch = fetch): Promise<CatalogueBody[]> {
  return Promise.all(rows.map(async row => {
    if (!row.entry || !/^[a-z][a-z0-9_]*\.json$/.test(row.entry) || !/^[a-f0-9]{64}$/.test(row.entryHash ?? '')) return {...row, resources: undefined};
    try {
      const response = await read(base + row.entry); if (!response.ok) return {...row, resources: undefined};
      const bytes = await response.arrayBuffer();
      const hash = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)), n => n.toString(16).padStart(2, '0')).join('');
      if (hash !== row.entryHash) return {...row, resources: undefined};
      const json = JSON.parse(new TextDecoder().decode(bytes));
      if (json.kindHash !== row.hash) return {...row, resources: undefined};
      return {...row, resources: bodyResources(json.resources)};
    } catch { return {...row, resources: undefined}; }
  }));
}

/** The old page's body record for a v2 body-kind hash, from the catalogue; null when it has none (drawn by default). */
export function legacyBodyOf(hash: string | undefined, catalogue: ReadonlyMap<string, CatalogueBody> | null): Record<string, unknown> | null {
  const b = hash ? catalogue?.get(hash)?.legacy?.[0] : null;
  if (!b || typeof b !== 'object' || Array.isArray(b) || !['humanoid','floater'].includes(String((b as {family?:unknown}).family))) return null;
  const look = {...b} as Record<string,unknown>;
  delete look.nativeResources; delete look.nativeKindHash; delete look.nativeKind; delete look.nativeBody;
  const resources = catalogue?.get(hash!)?.resources;
  return {...look, ...(resources ? {nativeResources:resources,nativeKindHash:hash} : {})};
}

/** #5068: which slot of a body that wears no catalogue body is which hand, as the world's default family says it (the
 *  world node's field 146, `family-record.ts`): its resources in the catalogue's row form and the pinned kind that speaks
 *  for them. Null when the family does not speak for this body (`resourcesOf`) or names no hand with a slot: then
 *  nothing is guessed. */
export function defaultHandsOf(node: { kind: string; body?: string }, family: DefaultFamily | undefined): { nativeResources: readonly BodyResource[]; nativeKind: string } | null {
  const rows = resourcesOf(node, family);
  const resources = rows && bodyResources(rows.map((r) => (r.slot === undefined ? [r.name, r.class] : [r.name, r.class, r.slot])));
  return family && resources?.some((r) => r[1] === MANIPULATOR && r[2] !== undefined) ? { nativeResources: resources, nativeKind: family.kind } : null;
}

let seeded: ((seed: number) => unknown) | null = null, loading: Promise<void> | null = null;
/** #7620: loads the seeded looks (humanoid/look-seeded.ts, a chunk of their own, kept off the page's first load). */
export const seededLooksReady = (): Promise<void> =>
  (loading ??= import('../humanoid/look-seeded.ts').then((m) => { seeded = m.appearanceFromSeed; }));
/** #7620: the look a Soul that has none of its own wears on a new-engine world: L4's seeded look, by its page id
 *  (`s_<hex>-<n>`), so the home's My Souls draws the same face from the same id (god-ui/home-portraits.ts). Null until
 *  [`seededLooksReady`] has loaded them (asked for here), the page's default person meanwhile. */
export const seededLookOf = (soulId: string): Record<string, unknown> | null => {
  if (!seeded) return void seededLooksReady(), null;
  return lookBody(seeded(seedOf(soulId)));
};

/** V3: the old body record (BODY-v1, the old renderer's humanoid look) for a body's own look, field 33's params as
 *  JSON (G2's `life:look`); null when there are none or they are not a look the old page's look code takes. */
export function lookBodyOf(params: string | undefined): Record<string, unknown> | null {
  if (!params) return null;
  try { return lookBody(JSON.parse(params)); } catch { return null; }
}

/** The catalogue's rows from `bodies.json` (`souls/bodies/1`); null for anything else. */
export function catalogueOf(json: unknown): CatalogueBody[] | null {
  const c = json as { format?: unknown; bodies?: unknown } | null;
  if (!c || c.format !== 'souls/bodies/1' || !Array.isArray(c.bodies)) return null;
  return c.bodies.filter((b): b is CatalogueBody => !!b && typeof b === 'object' && typeof (b as CatalogueBody).hash === 'string' && /^[a-f0-9]{64}$/.test((b as CatalogueBody).hash))
    .map(row => { const trustedLater = {...row}; delete trustedLater.resources; return trustedLater; }); // Only verified companion bytes may add resources.
}

const BODIES_DIR = /^\/[A-Za-z0-9._-][A-Za-z0-9._/-]*\/$/; // one leading slash: never `//host/`
/** The catalogue's address: `value` names a same-origin directory of the v2 page's body assets (as its `?bodies=`,
 *  `…/assets/bodies/`); null when it names none or anything else. */
export function bodiesUrl(value: unknown): string | null {
  return typeof value === 'string' && BODIES_DIR.test(value) && !value.split('/').some((s) => s === '.' || s === '..') ? `${value}bodies.json` : null;
}
