// The native carry playback of a past window (history.ts): one seeked bundle fed through a window's bridge and, for a
// native carry, the window's fork of the page's carried parts. Loaded the first time a past window is played, so the
// page's first load does not carry it (the bundle gate: history.ts is in a chunk every visitor loads).
import type { HeldEntry, HeldSet } from '../../../../mars/viewer/app/engine-view/held-entry.ts';
import type { HeldPicture } from '../../../../mars/viewer/app/engine-view/held-projection.ts';
import type { Entity } from '@souls/world-compiler';
import type { CarriedParts } from './take-parts.ts';
import type { V2Bridge } from './bridge.ts';
import type { GesturesAt } from './history-nodes.ts';
import type { HistorySample, Seeked } from './history-worker.ts';
import type { NativePose } from './recorded-carry.ts';
import { entityId } from './entity-id.ts';
import { layerDraws } from './layer-draws.ts';
import { TICK_US } from './tick.ts';
import { ROW, STEP_US, type MovedRows } from './source/moving.ts';
import { stoodBefore, waysIn, withWays } from './past-way-in.ts';
import { TICKS, type RecordedChunk } from './takes.ts';
import { isBody, weatherOf, type OldWeather } from './world-state.ts';
export { pastCarries } from './carry-page.ts';

type Transition = NonNullable<Seeked['timeline']>['transitions'][number];
/** How far apart a step of a body under way and its next one can be, world µs. The history keeps the first step a second or more
 *  after the last (views.rs SAMPLE_US), and every start and stop: one further off is no part of the same walk. */
const STEPS_APART_US = 2 * TICKS * TICK_US;

/** #10161: for each change of bundle `s` (its transitions by their place, its baseline -1), the next stored steps of the bodies
 *  that take one in it and are still under way; `later`, the bundle after it, holds the next steps of those at its end. Only a free body
 *  walks: one in a slot is where its slot is. Who walks from one thing onto another (two pieces of a floor) leaves the one and is on
 *  the other in the same moment (#11618): no end of the walk. */
function nextSteps(s: Seeked, later: Seeked | null): Map<number, HistorySample[]> {
  const out = new Map<number, HistorySample[]>(), under = new Map<string, { step: HistorySample; change: number }>(), own = s.timeline!.transitions.length, bodies = new Set<string>(), left = new Map<string, number>();
  const back = (id: string, time: number) => { if ((left.get(id) ?? time) < time) under.delete(id); left.delete(id); };
  const take = (x: HistorySample, change: number) => {
    const was = under.get(x[0]);
    if (was && was.change < own && was.step[2] === null && x[2] === null && x[3] - was.step[3] <= STEPS_APART_US) out.set(was.change, [...(out.get(was.change) ?? []), x]);
    under.set(x[0], { step: x, change });
  };
  const read = (change: number, time: number, nodes: Seeked['nodes'], removed: string[], steps: HistorySample[]) => {
    for (const id of removed) left.set(id, time);
    for (const n of nodes) {
      if (!isBody(n)) continue;
      bodies.add(n.id); back(n.id, time);
      const was = under.get(n.id)?.step;
      // it goes on to where it stopped (a walk that ended has no time of its own) and to where it came into another frame
      if (was && n.parent !== null && (n.at === null || n.parent !== was[1] || n.slot !== was[2])) take([n.id, n.parent, n.slot, time, ...n.pos], change);
      if (n.at === null) under.delete(n.id);
    }
    for (const x of steps) back(x[0], time);
    for (const x of steps) if (bodies.has(x[0]) && x[3] > (under.get(x[0])?.step[3] ?? -Infinity)) take(x, change);
  };
  const as = (nodes: Seeked['nodes']) => nodes.flatMap((n): HistorySample[] => n.parent !== null && n.at !== null ? [[n.id, n.parent, n.slot, n.at, ...n.pos]] : []);
  read(-1, s.timeline!.from, s.nodes, [], as(s.nodes));
  s.timeline!.transitions.forEach((t, i) => read(i, t.at, t.nodes, t.removed, t.samples));
  if (later?.timeline && under.size) {
    const nodes = later.nodes.filter((n) => under.has(n.id));
    read(own, later.timeline.from, nodes, [], as(nodes));
    for (const t of later.timeline.transitions) { if (t.at > later.timeline.from + STEPS_APART_US) break; read(own, t.at, t.nodes, t.removed, t.samples); }
  }
  return out;
}

/** #11618: where each body of these records stands still (a walk that ended has no time of its own). Its first step out of there is stored a tick
 *  into it, up to seconds later: `from` gives the moment it set off, or it would creep there all the while, turned that way. */
class Standing {
  private readonly at = new Map<string, HistorySample>();
  from(nodes: Seeked['nodes'], removed: string[], samples: HistorySample[], time: number): HistorySample[] {
    const out = samples.flatMap((x): HistorySample[] => { const was = this.at.get(x[0]), off = x[3] - TICK_US; return was && x[2] === null && off > was[3] ? [[was[0], was[1], was[2], off, was[4], was[5], was[6]]] : []; });
    for (const id of removed) this.at.delete(id);
    for (const n of nodes) if (n.at !== null || n.parent === null || n.slot !== null || !isBody(n)) this.at.delete(n.id); else this.at.set(n.id, [n.id, n.parent, null, time, ...n.pos]);
    return out;
  }
}

/** Who was there at the end of bundle `s` and is not among `nodes`, the world as a later one begins. */
function leftSince(s: Seeked, nodes: Seeked['nodes']): string[] {
  const there = new Set(s.nodes.map((n) => n.id));
  for (const t of s.timeline?.transitions ?? []) { for (const id of t.removed) there.delete(id); for (const n of t.nodes) there.add(n.id); }
  for (const n of nodes) there.delete(n.id);
  return [...there];
}

/** Feeds bundle `s` to `bridge` (and `parts`), calling `take` after each change and each `step` µs of quiet between a
 *  timeline's transitions. A validated timeline starts with an as-at baseline, then exact source-ordered replacements
 *  and removals: future births, frames or membership are not applied to the baseline; bridge chunks are collected as
 *  each change lands. `first`: the window's first bundle, which plays from the moment asked for. `after`: the bundle after it,
 *  once that is read. `before`: the one played before it: where the world kept nothing between the two (#10378), nothing says who left
 *  in that time, so who is not in this one goes as it begins. `parts` has the whole bundle before the bridge makes a second of it: a
 *  body turns to its hold before it has it. */
export function feedBundle(kept: Seeked, bridge: V2Bridge, parts: CarriedParts | undefined, take: () => void, first: boolean, step: number, after: Seeked | null = null, before: Seeked | null = null): void {
  const ways = waysIn(kept, after, before), s = withWays(kept, ways), later = after && withWays(after, ways);
  const left = before?.thinned ? leftSince(before, s.nodes) : [];
  // #10161: a second of the past is made a moment after its end, but a walker's next step may be stored up to a second later. So the
  // next step is handed on with whatever comes after the one before it: without it the body stood still, and jumped as the next second
  // began. Not with that step itself: a record in another frame is placed at the body's newest step (bridge.ts `moved`).
  let ahead: HistorySample[] = [];
  // #10179: a thing the world itself moves is handed its rows over the bundle once, with the record it comes with, and those from
  // then on again when what it stands on is another or was moved itself (a yard put elsewhere): the bridge places them as it is then
  const given = new Set<string>(), stood = new Map<string, { parent: string | null; at: string }>();
  const movedOf = (time: number, nodes: Seeked['nodes'], removed: string[]) => {
    if (!s.moved) return {};
    for (const id of removed) { given.delete(id); stood.delete(id); }
    const went = new Set<string>(), over: MovedRows = {};
    for (const n of nodes) {
      const had = stood.get(n.id), at = String([n.parent, n.slot, n.pos, n.rot, !!n.course]);
      if (had && had.at !== at && (!given.has(n.id) || had.parent !== n.parent)) went.add(n.id);
      stood.set(n.id, { parent: n.parent, at });
    }
    if (went.size) for (const id of given) {
      let on: string | null | undefined = id, up = 0;
      while (on && !went.has(on) && up++ < 32) on = stood.get(on)?.parent;
      const { from, rows } = s.moved[id], k = Math.max(0, Math.ceil((time - from) / STEP_US));
      if (on && went.has(on) && k * ROW < rows.length) over[id] = { from: from + k * STEP_US, rows: rows.subarray(k * ROW) };
    }
    for (const n of nodes) if (n.roam && s.moved[n.id] && !given.has(n.id)) { given.add(n.id); over[n.id] = s.moved[n.id]; }
    return Object.keys(over).length ? { moved: over } : {};
  };
  const standing = new Standing();
  const feed = (time: number, nodes: Seeked['nodes'], removed: string[], samples: Seeked['samples'], carryChanges: Seeked['carryChanges'], next: HistorySample[] = [], did: GesturesAt[] = []) => {
    const off = standing.from(nodes, removed, samples, time);
    const message = { t: 'part' as const, p: { number: 0, from: time, to: time, nodes, removed, samples, carryChanges, ...(s.courses ? { courses: s.courses } : {}), ...movedOf(time, nodes, removed), ...(did.length ? { moves: did.flatMap((g) => g.moves), runEnds: did.flatMap((g) => g.runEnds) } : {}) } };
    parts?.recorded.wholeTo(time); parts?.receive(message);
    play.push(() => {
      // (before the records: the bridge puts a body where its record has it first of all, and takes nothing earlier after that)
      if (off.length) bridge.receive({ t: 'part', p: { number: 0, from: time, to: time, nodes: [], removed: [], samples: off } });
      bridge.receive(ahead.length ? { ...message, p: { ...message.p, samples: [...ahead, ...samples] } } : message); ahead = next; take(); });
  };
  const play: (() => void)[] = [], quiet = (q: number) => play.push(() => {
    bridge.receive(ahead.length ? { t: 'part', p: { number: 0, from: q, to: q, nodes: [], removed: [], samples: ahead } } : { t: 'pointer', p: { newest: null, newestTo: null, period: 0, anchorWorld: 0, anchorWallMs: 0, quietUntil: q } });
    ahead = []; take();
  });
  if (s.timeline) {
    const origin = s.timeline.from, changes = s.carryChanges ?? [], gestures = s.gestures ?? [], next = nextSteps(s, later);
    // #10161: a later bundle begins with where each body was just before it, often past its last step in the one before: it is there at its
    // record's own time, not from the bundle's start on. Not one that sat down, got up or came in just as the bundle began: its record
    // has the time of its last step before that
    const walking = first ? [] : s.nodes.filter((n) => n.at !== null && n.at < origin && isBody(n) && bridge.hasIn(n)), since = Math.min(...walking.map((n) => n.at!));
    if (walking.length) bridge.receive({ t: 'part', p: { number: 0, from: since, to: since, nodes: walking, removed: [], samples: [] } });
    if (first) for (const x of stoodBefore(s, ways)) bridge.receive({ t: 'part', p: { number: 0, from: x.at, to: x.at, nodes: x.nodes, removed: [], samples: [] } });
    // Initial nodes already include every effect <= origin. Earlier carry events retain assignment provenance only.
    feed(origin, s.nodes, left, s.samples, changes.filter((c) => c.at <= origin && !c.pose), next.get(-1), gestures.filter((g) => g.at <= origin));
    let last = origin;
    // #10286: a nod changes no node, so it is no change of the timeline: the bridge is told of it at its own time, before the seconds
    // it is drawn in are made
    const changed = new Set(s.timeline.transitions.map((t) => t.at)), times = s.timeline.transitions.map((t, i): [Transition, number | null] => [t, i]);
    for (const { at } of gestures) if (at > origin && !changed.has(at)) times.push([{ at, nodes: [], removed: [], samples: [] }, null]);
    times.sort(([a], [b]) => a.at - b.at);
    for (const [t, i] of times) {
      for (let q = last + step; q < t.at; q += step) quiet(q);
      // the seconds before a change are made before it is known, so they show what was; so of a change a moment after the last one
      // when a thing goes in it: one put down at the end of its way goes and is there again, all in one moment (#4932)
      if (t.at - last > (t.removed.length ? 0 : TICKS * TICK_US)) quiet(t.at);
      feed(t.at, t.nodes, t.removed, t.samples, changes.filter((c) => last < c.at && c.at <= t.at), i === null ? [] : next.get(i), gestures.filter((g) => last < g.at && g.at <= t.at)); last = t.at;
    }
    const remaining = changes.filter((c) => c.at > last);
    if (remaining.length) feed(last = Math.max(last, ...remaining.map((c) => c.at)), [], [], [], remaining);
    play.push(() => { if (!ahead.length) return; bridge.receive({ t: 'part', p: { number: 0, from: last, to: last, nodes: [], removed: [], samples: ahead } }); ahead = []; take(); });
  } else {
    if (parts) throw Error('history: validated node timeline required for native carry playback');
    feed(first ? s.at : s.start, s.nodes, left, s.samples, s.carryChanges);
  }
  for (const step of play) step();
}

/** #10286: the moves still under way as the bundle after `s` begins: those of `s` and those that were under way before it. */
export function underWay(s: Seeked, before: readonly GesturesAt[] = []): GesturesAt[] {
  const on = new Map<string, { at: number; m: GesturesAt['moves'][number] }>();
  for (const g of [...before, ...(s.gestures ?? [])]) {
    for (const m of g.moves) { const k = `${m.body}|${m.name}|${m.start}`; if (m.ended || m.ends.at(-1)! <= (s.next ?? Infinity)) on.delete(k); else on.set(k, { at: g.at, m }); }
    for (const e of g.runEnds) for (const [k, { m }] of on) if (m.body === e.body && (e.run === undefined || m.run === e.run)) on.delete(k);
  }
  return [...on.values()].map(({ at, m }) => ({ at, moves: [m], runEnds: [] }));
}

/** #10225: the weather bundle `s` tells of, `[world µs, weather]` from each record of the world's own node, in time order. */
export function weatherIn(s: Seeked): [number, OldWeather][] {
  const read = (at: number, nodes: Seeked['nodes']) => nodes.flatMap((n): [number, OldWeather][] => { const w = n.parent === null ? weatherOf(n.sky) : null; return w ? [[at, w]] : []; });
  return [...read(s.timeline?.from ?? s.start, s.nodes), ...(s.timeline?.transitions ?? []).flatMap((t) => read(t.at, t.nodes))];
}

/** #9849: what the world layer is told of a thing at a past moment, by the layer's id for it: its record, and where it was
 *  (`pose`; null while it is in a hand, or not in the world). One that is not today as it was comes with its picture
 *  (`made`, things-then.ts), which stays that file's. */
export type PastThings = Record<string, { entry?: HeldEntry; pose: Pick<NativePose, 'p' | 'q'> | null; made?: Made;
  /** #10372: with `made`: what it is a picture of (its lights are read from it), and the thing of today it stands in for on the
   *  spot (it is hidden with the storey that one is on). */
  e?: Entity; inPlaceOf?: string }>;
/** A picture made of a thing of the past; `step`: its glow and flame at page time (s), each frame it is drawn. */
export type Made = Pick<HeldPicture, 'object' | 'dispose'> & { step?(t: number): void; /** #11563: its slow parts as they were at world µs `us`. */ at?(us: number): void };

/** #9849: the things that are in a hand at any time in a past window, and where each is at a moment of it. Whether one is in
 *  a hand is read from what the bodies are drawn with (`entities`), so it is never in a hand and at a place at once. */
export function thingsHeld(chunks: Iterable<RecordedChunk>, { recorded }: CarriedParts, bodies: ReadonlyMap<string, string>): (entities: Record<string, { state?: Record<string, unknown> }>, at: number) => PastThings {
  const things = new Map<string, HeldEntry>();
  for (const c of chunks) for (const [, , what, set] of (c.take as { changes: [number, string, string, unknown][] }).changes) if (what === 'heldEntries') for (const e of (set as HeldSet | undefined)?.entries ?? []) things.set(e.id, e);
  const inBody = (id: string, at: number) => { for (let n = recorded.nodeAt(id, at), k = 0; n && k < 32; k++) { if (bodies.has(n.id)) return true; n = n.parent === null ? null : recorded.nodeAt(n.parent, at); } return false; };
  return (entities, at) => {
    const held = new Set<string>(), out: PastThings = {};
    for (const e of Object.values(entities)) for (const x of (e.state?.heldEntries as HeldSet | undefined)?.entries ?? []) held.add(x.id);
    for (const [id, entry] of things) {
      // a hand has it from the tick after the change on: until then it is where the tick before had it
      const when = inBody(id, at) ? Math.floor(at / TICK_US + 1e-6) * TICK_US : at, n = recorded.nodeAt(id, when);
      const pose = held.has(id) || !n ? null : recorded.pose(id, when);
      if (pose || held.has(id) || !n) out[entry.origin && layerDraws(entry as { kind: string; origin: string }) ? entry.origin : entityId(id)] = { entry, pose };
    }
    return out;
  };
}
