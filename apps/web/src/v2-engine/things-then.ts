// Looking back, the world's own things as they were: what a creator (or a Soul) has put down, taken away or moved since is
// drawn as the moment shown had it. The page keeps today's things built. Only what differs is touched: today's thing is
// hidden, or stands where it stood; one that is gone since, or was another shape, is made from its record of then. All of it
// changes in one frame, once every picture it needs is made, a few milliseconds of making a frame. Back in the present the
// pictures go and today's things show, nothing made again.
// Loaded with the first past window (history-feed.ts), so the first load does not carry it. What is in a hand in the window
// is thingsHeld's (history-feed.ts), a body or a thing on a course the takes' (one on a course that has no picture today is made
// here and goes its way), one the world itself moves (#10179)
// WorldMovedBodies.ts's: at a moment at which it goes about it is no thing here.
// #10372: so with a thing's state, as far as its picture shows it (a door that stood open, a lamp that was lit, a full bowl):
// today's thing stays built and hidden, and a second picture of it, in its state of then, stands in its place. A sign whose
// words were changed since shows today's: the history holds no words, only what names them. #12209: a board that says what the
// world's own values and links are (whose turn, the score) and what lies on a thing are drawn as they were then.
// #11563: a part that takes its time (a gate that rises, `over_us`) is where it was at the moment shown: its picture is told the state
// before, and the world's time of the change.
import type { Water } from '@souls/ground';
import type { Entity, StoredDef } from '@souls/world-compiler';
import { laidThen } from '../gen-mesh/kits/laid.ts';
import { showThen } from '../gen-mesh/kits/slide.ts';
import { slowestOf } from '../gen-mesh/slow-parts.ts';
import { buildNodes } from './creator-build.ts';
import { CreatorKinds, liveKinds } from './creator-kinds.ts';
import { layerId } from './entity-id.ts';
import type { Made, PastThings } from './history-feed.ts';
import { kindEntry } from './kind-entries.ts';
import { isLaid } from './laid-planks.ts';
import { isFrame, layerDraws } from './layer-draws.ts';
import type { Seeked } from './history-worker.ts';
import type { NativePose, RecordedCarry } from './recorded-carry.ts';
import { seatTurnAt } from './seat-turns.ts';
import { same } from './source/same-record.ts';
import type { NodeRec } from './source/source.ts';
import { streamSnapshot } from './source/stream-scene.ts';
import { groundTime } from './ground-time.ts';
import { Waters } from './waters.ts';
import { inHand, isBody, placedOf } from './world-state.ts';

type Nodes = ReadonlyMap<string, NodeRec>;
type Pose = Pick<NativePose, 'p' | 'q'>;
/** A picture's entity, and the defs it is drawn by. */
export type Picture = { e: Entity; defs: StoredDef[]; before?: { state: State; since: number } };
/** What the world layer (WorldEntityLayer.ts) lends: the model it draws, and one picture made as a thing's is. */
export type ThenHost = {
  worldNow(): { entities: ReadonlyMap<string, Entity>; defs: { has(ref: string): boolean }; resolvedDef(ref: string): StoredDef | undefined; worldPose?(e: Entity): { s: number } } | null;
  /** Whether the layer has today's thing in the picture now (it builds only what is near). */
  draws(id: string): boolean;
  /** Whether a thing there is near enough to be built. */
  near(x: number, z: number): boolean;
  pictureThen(p: Picture): Made | null;
};

/** A thing's state as it is drawn, by its record of a moment (creator-kinds.ts `stateOf`). */
type State = Record<string, boolean | number | string | { value: number; per_s: number; set_us: number } | undefined>;
type StateOf = (n: NodeRec, e: Entity) => State | null;

const plain = (kind: string) => kind.split('@')[0];
const NEAR_M = 0.01, NEAR_RAD = 0.01, MAKE_MS = 6, AGAIN_MS = 500, KEPT = 300, STEP = 200;
const list = (a: readonly number[] | undefined, b: readonly number[] | undefined) => a === b || (!!a && !!b && a.length === b.length && a.every((v, i) => v === b[i]));
/** What says where a record stands in its frame, and what says its shape. */
const stands = (a: NodeRec, b: NodeRec) => a.parent === b.parent && (a.slot ?? null) === (b.slot ?? null) && list(a.pos, b.pos) && list(a.rot, b.rot);
const SHAPE = ['outline', 'line', 'lineWidth', 'openings', 'waterLevel', 'scale', 'def'] as const;
const shaped = (a: NodeRec, b: NodeRec) => plain(a.kind) === plain(b.kind) && SHAPE.every((k) => a[k] === b[k] || JSON.stringify(a[k] ?? null) === JSON.stringify(b[k] ?? null));
/** A record that is somewhere in the world (`gone`: out of it for now, take-parts.ts). */
const there = (n: NodeRec | undefined) => (n && !(n as { gone?: true }).gone ? n : undefined);
const quat = (yaw: number, tilt?: readonly number[]): Pose['q'] => {
  // the layer turns a thing by yaw, then x, then z (Euler 'YXZ')
  const [x, z] = tilt ?? [0, 0], cy = Math.cos(yaw / 2), sy = Math.sin(yaw / 2), cx = Math.cos(x / 2), sx = Math.sin(x / 2), cz = Math.cos(z / 2), sz = Math.sin(z / 2);
  return [cy * cx * cz + sy * sx * sz, cy * sx * cz + sy * cx * sz, sy * cx * cz - cy * sx * sz, cy * cx * sz - sy * sx * cz];
};

/** A record of then with only the fields today's record of the thing holds: one it does not may be one that is no longer
 *  everyone's to see. All of them for a thing that is gone. */
const told = (a: NodeRec, b: NodeRec | undefined): NodeRec => (a.fields && b
  ? { ...a, fields: Object.fromEntries(Object.entries(a.fields).filter(([k]) => b.fields?.[k as never] !== undefined)) } as NodeRec : a);

/** The state a thing was drawn in then, or null where it is drawn as it is now. */
function stateThen(a: NodeRec, b: NodeRec, e: Entity | undefined, stateOf: StateOf, moving = false): State | null {
  if (!e || (!moving && same(a.fields, b.fields) && same(a.tint, b.tint) && same(a.weathered, b.weathered))) return null;
  const was = stateOf(told(a, b), e), is = was && stateOf(b, e);
  // what is said today and was not then is unsaid, not left as it is
  return was && (moving || !same(was, is)) ? { ...Object.fromEntries(Object.keys(is!).map((k) => [k, undefined])), ...was } : null;
}

/** One thing that is not today as it was: where it was (null: not in the world, or in a hand) and whether today's picture of
 *  it, moved there, is what it looked like. */
export type Differs = { node: string; pose: Pose | null; same: boolean;
  /** It was on a course and today's picture is not of it: where it was is its course's to say (`PastWindow.way`). */
  way?: true;
  /** Only its state was another: a picture of today's thing in that state does. `still`: and it stood where it stands. */
  state?: State; still?: boolean;
  /** #11563: when its fields were set before that moment, if a part of it takes its time. */
  sets?: readonly FieldSet[] };

/** The things of the world that are not `now` as they were `then`, by the layer's id. Both whole worlds, by node id. In
 *  steps: a world of 10,000 records takes some 10 ms, most of a frame. `drawn`: the layer's thing of today by its id. */
export function* thingsThen(then: Nodes, now: Nodes, drawn: (eid: string) => Entity | undefined = () => undefined, stateOf: StateOf = () => null, slow: (id: string, e: Entity | undefined) => { sets: readonly FieldSet[]; moving: boolean } | null = () => null): Generator<void, Map<string, Differs>> {
  // a thing stands elsewhere when its own record, or any frame it is in, does
  const moved = new Map<string, boolean>();
  const elsewhere = (id: string, depth = 0): boolean => {
    let m = moved.get(id);
    if (m !== undefined) return m;
    const a = there(then.get(id)), b = there(now.get(id));
    m = !a || !b || !stands(a, b) || (a.parent !== null && depth < 32 && (elsewhere(a.parent, depth + 1) || (a.slot != null && JSON.stringify(then.get(a.parent)?.slots) !== JSON.stringify(now.get(a.parent)?.slots))));
    moved.set(id, m);
    return m;
  };
  const out = new Map<string, Differs>();
  const look = (id: string) => {
    const a = there(then.get(id)), b = there(now.get(id)), n = (a ?? b)!;
    if (isFrame(n.kind) || n.kind.startsWith('souls:') || isBody(n as never)) return;
    const like = !!a && !!b && shaped(a, b);
    // on a course then: the takes move today's picture. Without one of it (gone since, or made another) it is made as it was
    const goes = !!a && !!goingOf(then, id), taken = goes && like && !inHand(now as never, id);
    if (taken && a!.course) return;
    // #10179: one that roams is drawn by its walk, so whether it did then or does now is another picture of it
    const eid = layerId(n), alike = like && !a?.roam === !b?.roam;
    // one that is still on its way to the state it has today is a picture of its own too
    const set = a ? slow(id, alike ? drawn(eid) : undefined) : null, state = alike ? stateThen(a, b, drawn(eid), stateOf, set?.moving) : null, moved = !alike || elsewhere(id);
    // what stands in one likewise, unless it looked another: a lamp in a boat, lit then, is shown lit, on the boat's way
    if (!state && (!moved || taken)) return;
    const at = (nodes: Nodes, r: NodeRec | undefined) => (r && !r.roam && !inHand(nodes as never, id) ? placedOf(nodes as never, id) : null), p = at(then, a), q = at(now, b);
    if (!p && !q) return;
    const turn = (x: number, y: number) => Math.abs(((x - y) % (2 * Math.PI) + 3 * Math.PI) % (2 * Math.PI) - Math.PI);
    const still = !moved || (like && !!p && !!q && p.p.every((v, i) => Math.abs(v - q.p[i]) < NEAR_M) && turn(p.yaw, q.yaw) < NEAR_RAD && [0, 1].every((i) => turn(p.tilt?.[i] ?? 0, q.tilt?.[i] ?? 0) < NEAR_RAD));
    if (still && !state) return;
    // two records of one thing (removed, and put back under its name): the one that is somewhere then
    if (out.has(eid) && !p) return;
    out.set(eid, { node: id, pose: p && { p: p.p, q: quat(p.yaw, p.tilt) }, same: alike && !state, ...(goes ? { way: true as const } : {}), ...(state ? { state, still } : {}), ...(set ? { sets: set.sets } : {}) });
  };
  let k = 0;
  for (const [id, n] of then) { if (there(n)) look(id); if (++k % STEP === 0) yield; }
  for (const [id, n] of now) { if (there(n) && !there(then.get(id))) look(id); if (++k % STEP === 0) yield; }
  return out;
}

/** The pictures of these records of another moment, by the layer's id, made as the page makes today's: the world's own things
 *  as its first scene has them, a creator's by their kinds. `now`: today's nodes, which hold what the kinds say. `shapeOf`: the
 *  build's own word for a kind none of them defines, or only by name, as when the last thing of it is gone (#11865). */
export function picturesOf(ids: ReadonlySet<string>, then: Nodes, now: Nodes, model: NonNullable<ReturnType<ThenHost['worldNow']>>, stateOf: StateOf = () => null, shapeOf?: (kind: string) => unknown): Map<string, Picture> {
  const as = (n: NodeRec) => told(n, there(now.get(n.id)));
  const out = new Map<string, Picture>(), own = new Set<string>(), made = new Set<string>(), frames = new Set<string>(), kinds = new Set<string>();
  for (const id of ids) {
    const n = then.get(id);
    if (!n) continue;
    (n.origin && layerDraws(n as { kind: string; origin: string }) ? own : made).add(id);
    kinds.add(plain(n.kind));
    for (let up = n.parent, depth = 0; up != null && depth < 32; up = then.get(up)?.parent ?? null, depth++) frames.add(up);
  }
  if (own.size) {
    // a building's size is read from its floors, a thing's def from the records that carry the world's own
    const nodes = [...then.values()].filter((n) => !n.tiles && !n.far && (own.has(n.id) || frames.has(n.id) || n.defBodies || n.defines || (n.parent !== null && own.has(n.parent)))).map(as);
    const byOrigin = new Map([...own].map((id) => [then.get(id)!.origin!, as(then.get(id)!)]));
    const s = streamSnapshot(nodes, 'then'), defs = new Map(s.defs.map((d) => [d.ref, d]));
    for (const e of s.entities) {
      const mine: StoredDef[] = [];
      for (let d = defs.get(e.def), i = 0; d && i < 9; d = d.extends ? defs.get(d.extends) : undefined, i++) mine.push(d);
      const n = byOrigin.get(e.id), state = n ? stateOf(n, e) : null;
      out.set(e.id, { e: state ? { ...e, state: state as Entity['state'] } : e, defs: mine });
    }
  }
  if (made.size) {
    // a reader of its own, which keeps and says nothing: the page's holds what the layer was sent
    const reader = new CreatorKinds(undefined, () => {}, () => {}, () => {});
    // what defines the kinds asked for, and one of the world's own things of each, by whose def they are drawn
    const like = new Map<string, NodeRec>(), defines: NodeRec[] = [];
    for (const nodes of [then, now]) for (const n of nodes.values()) {
      if (n.defines) { if (kinds.has(plain(n.defines))) defines.push(n); } else if (nodes === now && there(then.get(n.id)) && n.origin && !n.origin.includes('/') && kinds.has(plain(n.kind)) && model.entities.has(n.origin)) like.set(plain(n.kind), n);
    }
    if (shapeOf) for (const kind of new Set([...made].map((id) => then.get(id)!.kind))) if (!defines.some((n) => plain(n.defines!) === plain(kind) && n.entry?.length)) { const d = shapeOf(kind) as NodeRec | null; if (d) defines.push(d); }
    // #11518: a deck laid along a line is drawn as its planks (#11070), which are the floor the world laid under it then
    const floors = [...then.values()].filter((n) => n.parent !== null && made.has(n.parent) && isLaid(n as never)).map((n) => n.id);
    reader.apply([...defines, ...like.values(), ...[...frames, ...made, ...floors].flatMap((id) => { const n = then.get(id); return n ? as(n) : []; })] as never, []);
    const d = reader.next({ seq: 0, model: { entities: new Map([...like.values()].map((n) => [n.origin!, model.entities.get(n.origin!)!])), defs: { has: () => false }, resolvedDef: (ref: string) => model.resolvedDef(ref) } } as never, 0, undefined, made);
    const defs = new Map(((d?.diff.defs ?? []) as StoredDef[]).map((x) => [x.ref, x]));
    for (const e of (d?.diff.upserts ?? []) as Entity[]) out.set(e.id, { e, defs: defs.has(e.def) ? [defs.get(e.def)!] : [] });
  }
  return out;
}

/** What goes on a course and takes `id` along: the thing itself, or the one it stands in or on (a bicycle, for the loaf in its
 *  basket); not one it is on in its rider's hand. */
function goingOf(then: Nodes, id: string): NodeRec | null {
  for (let n = then.get(id), d = 0; n && !isBody(n as never) && d < 32; n = n.parent === null ? undefined : then.get(n.parent), d++) if (n.course) return n;
  return null;
}
/** Where a thing on a course, or taken along by one, was at `us`: from the course's place, in the frame it goes in. */
function wayOf(then: Nodes, t: Differs, us: number, way: PastWindow['way']): Pose | null {
  const n = goingOf(then, t.node), at = n && way?.(n.id, us);
  if (!at || !n) return null;
  const half = (at.yaw ?? 0) / 2, rot = at.yaw === null ? n.rot : [Math.cos(half) * 2 ** 30, 0, Math.sin(half) * 2 ** 30, 0];
  const there = { ...n, pos: at.p, rot } as NodeRec, p = placedOf({ get: (id: string) => (id === n.id ? there : then.get(id)) } as never, t.node);
  return p && { p: p.p, q: quat(p.yaw, p.tilt) };
}

/** The open waters of then; a river that was a thing of its own draws its own (its picture here, or today's). */
function watersThen(then: Nodes): Water[] {
  const w = new Waters(), things = new Set<string>();
  w.take([...then.values()].filter(there));
  for (const n of then.values()) if (n.line && n.origin && !isFrame(n.kind)) things.add(n.origin);
  return w.list.filter((x) => !(x.path && things.has(x.id)));
}

/** What the page's kinds say of a moment: a thing's state, and what boards showed and what lay on things. */
type Kinds = Pick<CreatorKinds, 'stateOf'> & Partial<Pick<CreatorKinds, 'saidThen'>>;
/** A picture made, or null where none could be. */
type Kept = { made: Made | null; e?: Entity };
type Shown = { waters: Water[] | null; things: Map<string, Differs>; then: Map<string, NodeRec>; from: PastWindow; asOf: number; pictures: Map<string, Picture>; made: Map<string, Kept>;
  /** #11518: the floor the world had laid under a thing along a line, by that thing: sought once something of then is drawn. */
  floors?: Map<string, NodeRec>;
  /** #12209: what its board showed and what lay on it, by the layer's id. */
  said?: ReturnType<CreatorKinds['saidThen']> };
/** A past window (history.ts): its records, and the times (world µs) at which a thing in it changes. */
export type PastWindow = { parts: { recorded: RecordedCarry; shapeOf?(kind: string): unknown }; changes: readonly number[];
  /** #11563: the fields set in it, and shortly before it, in order of time. */
  sets?: readonly FieldSet[];
  /** Where a thing's course had it at a time, in its parent's frame (µm, and its yaw where the course says one); null: on none. */
  way?: (node: string, us: number) => { p: readonly number[]; yaw: number | null } | null };
/** #11563: a thing's fields were set at world µs `at`; `was`: its record before. */
export type FieldSet = { id: string; at: number; was: NodeRec };
/** The times in one bundle at which a thing's fields are set, in order. `known`: each thing's record as the bundle before left it, and then as
 *  this one does. `whole`: nothing is missing between the two. */
export function fieldsSet(s: Seeked, known: Map<string, NodeRec>, whole: boolean): FieldSet[] {
  const out: FieldSet[] = [], take = (at: number, nodes: readonly NodeRec[], told: boolean) => { for (const n of nodes) { const was = known.get(n.id); known.set(n.id, n); if (told && was && !isBody(n as never) && !same(was.fields, n.fields)) out.push({ id: n.id, at, was }); } };
  take(s.timeline?.from ?? s.start, s.nodes as never, whole);
  for (const t of s.timeline?.transitions ?? []) { for (const id of t.removed) known.delete(id); take(t.at, t.nodes as never, true); }
  return out;
}
/** Which of them gave a thing the look it has in `n`: a later one may have set what its picture does not show. */
function begun(sets: readonly FieldSet[], n: NodeRec | null, e: Entity, stateOf: StateOf): FieldSet | undefined {
  const is = n && stateOf(n, e);
  if (is) for (let i = sets.length; i--;) if (!same(stateOf(sets[i].was, e), is)) return sets[i];
  return undefined;
}
const overs = new WeakMap<Uint8Array, number>(); // the longest `over_us` in an entry, read once
const longestIn = (entry: Uint8Array): number => {
  let most = overs.get(entry); if (most !== undefined) return most;
  most = 0; for (const m of new TextDecoder('latin1').decode(entry).matchAll(/"over_us":\s*(\d+)/g)) most = Math.max(most, +m[1]);
  overs.set(entry, most); return most;
};
/** The longest any of the kinds in these records takes for a part to move, µs, at most a minute: how far before a window a move it shows may have begun.
 *  The creator's own kinds are records themselves; the library's are asked for by the kinds of the things there are. */
export function slowestKind(nodes: Iterable<NodeRec>): number {
  let most = 0; const seen = new Set<string>();
  for (const n of nodes) {
    if (n.defines && n.entry) most = Math.max(most, longestIn(n.entry));
    if (seen.has(n.kind)) continue; seen.add(n.kind);
    const entry = kindEntry(n.kind.split('@')[0]); if (entry) most = Math.max(most, longestIn(entry));
  }
  return Math.min(most, 60e6);
}
/** The times in one bundle at which anything but a body changes. */
export const changesIn = (s: Seeked): number[] => [
  ...(s.timeline?.transitions ?? []).filter((t) => t.removed.length || t.nodes.some((n) => !isBody(n as never))).map((t) => t.at),
  ...(s.carryChanges ?? []).filter((c) => c.pose).map((c) => c.at)];
/** What a picture shows: one laid along a line or an outline is made where it lies, any other is made once and stood anywhere.
 *  `floor`: what the world had laid under it, whose planks it shows and which is laid anew without a change of its own. */
const looks = (id: string, n: NodeRec, floor: NodeRec | undefined, state: unknown) => JSON.stringify([id, plain(n.kind), ...SHAPE.map((k) => n[k] ?? null), n.line || n.outline ? [n.parent, n.pos, n.rot] : null, floor ? [floor.pos, floor.rot, (floor as { surfaces?: unknown }).surfaces] : null, state ?? null],
  (_, v) => (typeof v === 'bigint' ? String(v) : v));

/** The things of the past on the page, one for each world. */
export class ThingsPast {
  private readonly now: () => Nodes | null;
  private readonly kinds: () => Kinds | null;
  /** What is drawn, and what is drawn next, once its pictures are made. */
  private shown: Shown | null = null;
  private next: Shown | null = null;
  /** What differs at the moment asked for, being worked out. */
  private work: { steps: Generator<void, Shown> } | null = null;
  private seen: { from: PastWindow; change: number; size: number; at: number } | null = null;
  /** The pictures made, by what they show: kept while one looks back, to go to and fro. */
  private readonly kept = new Map<string, Kept>();
  /** Which of them a record's is: what a thing's look is worked out from once, not at each look. */
  private readonly known = new Map<string, string>();
  constructor(now: () => Nodes | null = buildNodes as () => Nodes | null, kinds: () => Kinds | null = liveKinds) { this.now = now; this.kinds = kinds; }
  private readonly stateOf = (host: ThenHost): StateOf => { const k = this.kinds(), m = host.worldNow(); return (n, e) => (k && m ? k.stateOf(n as never, e, (ref) => m.resolvedDef(ref)) : null); };

  /** For the layer's `pastThings`, each frame: the things not today as they were at world µs `us` (null: the present), with
   *  those of a hand's (`held`) and what is carried (`loads`), which say themselves where they are. `from`: the window that
   *  holds the moment; without one (it is being read) what is drawn stays. */
  at(us: number | null, host: ThenHost, from: PastWindow | null | undefined, held: PastThings = {}, loads: Readonly<Record<string, Pose>> = {}, clock = () => performance.now()): PastThings {
    const now = us === null ? null : this.now();
    if (us === null || !now || !host.worldNow()) { if (this.shown || this.next || this.work) this.clear(); return held; }
    const until = clock() + MAKE_MS;
    if (from) this.look(us, from, now, clock(), host);
    while (this.work && !this.next && clock() < until) { const r = this.work.steps.next(); if (r.done) { this.next = r.value; this.work = null; showThen(r.value.said?.words); laidThen(r.value.said?.laid); } }
    if (this.next && this.make(this.next, host, now, until, clock)) { this.shown = this.next; this.next = null; groundTime.watersThen = this.shown.waters; }
    const s = this.shown;
    if (!s?.things.size) return held;
    if (!this.next) this.make(s, host, now, until, clock); // one the camera has come to
    const out: PastThings = {};
    for (const [id, t] of s.things) {
      if (held[id]) continue;
      // what moves in the window (a cart pushed along) is where its steps have it; a load is where its hands do
      const recorded = from && from === s.from ? from.parts.recorded : null;
      const pose = t.pose && (loads[id] ?? (recorded?.hasSamples(t.node) ? recorded.pose(t.node, us) : null) ?? (t.way ? wayOf(s.then, t, us, (from ?? s.from).way) : null) ?? t.pose), { made, e } = s.made.get(id) ?? {};
      if (pose) { made?.at?.(us); made?.ring?.(seatTurnAt(id, us)); } // #12178: a ride goes round with its riders of then
      if (t.state && pose && !made && host.draws(id)) { if (!t.still) out[id] = { pose }; continue; } // no picture of it then: today's stays
      if (t.same && pose && host.draws(id)) out[id] = { pose };
      else { out[id] = { pose: null }; if (pose && made) out[`${id}@then`] = { pose: made.object.userData.laid ? { p: [0, 0, 0], q: [1, 0, 0, 0] } : pose, made, ...(e ? { e } : {}), ...(t.still ? { inPlaceOf: id } : {}) }; }
    }
    return { ...out, ...held };
  }

  /** What today's thing `id` (the layer's) was like at the moment its pictures show: the state it had where that was another, null where it
   *  was not there; undefined where today's says it. */
  was(id: string): Readonly<Record<string, unknown>> | null | undefined {
    const s = this.shown, t = s?.things.get(id);
    return !t ? undefined : there(s!.then.get(t.node)) ? t.state as Record<string, unknown> | undefined ?? undefined : null;
  }

  /** What differs is worked out again when the moment shown passes a change, and twice a second for what today's stream says.
   *  What is under way is finished first, so a quick run of changes always shows one of them; a jump to another window is not. */
  private look(us: number, from: PastWindow, now: Nodes, ms: number, host: ThenHost) {
    const change = from.changes.reduce((k, at) => k + (at <= us ? 1 : 0), 0), was = this.seen;
    if (was && was.from === from && ((was.change === change && was.size === now.size && ms - was.at < AGAIN_MS) || this.work || this.next)) return;
    this.seen = { from, change, size: now.size, at: ms };
    const asOf = Date.now();
    this.next = null;
    const drawn = (id: string) => host.worldNow()?.entities.get(id), stateOf = this.stateOf(host), kinds = this.kinds(), set = new Map<string, FieldSet[]>();
    for (const f of from.sets ?? []) if (f.at <= us) { const l = set.get(f.id); if (l) l.push(f); else set.set(f.id, [f]); }
    // whether a thing that is gone has slow parts is seen once its picture is made
    const slow = (id: string, e: Entity | undefined) => {
      const sets = set.get(id), over = sets && e ? slowestOf(host.worldNow()?.resolvedDef(e.def)) : 0;
      return sets && (!e || over) ? { sets, moving: !!e && us - (begun(sets, from.parts.recorded.nodeAt(id, us), e, stateOf)?.at ?? -Infinity) < over } : null;
    };
    this.work = { steps: (function* () {
      const then = new Map<string, NodeRec>();
      let k = 0;
      for (const n of from.parts.recorded.nodesAt(us)) { then.set(n.id, n); if (++k % (STEP * 5) === 0) yield; }
      if (!then.size) return { waters: null, things: new Map(), then, from, asOf, pictures: new Map(), made: new Map() };
      yield;
      const said = kinds?.saidThen?.(then);
      yield;
      return { ...(said ? { said } : {}), waters: watersThen(then), things: yield* thingsThen(then, now, drawn, stateOf, slow), then, from, asOf, pictures: new Map(), made: new Map() };
    })() };
  }

  /** Makes the pictures `s` needs near the camera, until `until`; whether it has them all. */
  private make(s: Shown, host: ThenHost, now: Nodes, until: number, clock: () => number): boolean {
    const need: [string, NodeRec, string][] = [], use = (id: string, key: string, k: Kept) => { this.kept.delete(key); this.kept.set(key, k); s.made.set(id, k); }; // the last used is the last to go
    const under = (id: string) => (s.floors ??= new Map([...s.then.values()].flatMap((n) => (n.parent !== null && isLaid(n as never) ? [[n.parent, n]] : [])))).get(id);
    // a picture has the words and pieces of its moment on it, so it is another one when they are others
    const said = new Map<string, unknown[]>(), says = (id: string, v: unknown) => { const l = said.get(id); if (l) l.push(v); else said.set(id, [v]); };
    for (const [id, field, w] of s.said?.words ?? []) says(id, [field, w]);
    for (const [id, rows] of s.said?.laid ?? []) says(id, rows);
    for (const [id, t] of s.things) {
      const n = t.pose && s.then.get(t.node);
      if (!n || s.made.has(id) || (t.same && host.draws(id))) continue;
      const record = looks(id, n, under(n.id), [t.state ?? [n.fields ?? null, n.tint ?? null, n.weathered ?? null], t.sets?.at(-1)!.at ?? null, said.get(id) ?? null]), key = this.known.get(record), k = key && this.kept.get(key);
      if (k) { use(id, key!, k); continue; }
      const point = (n.line ?? n.outline)?.[0];
      if ((point && host.near(point[0] / 1000, point[1] / 1000)) || host.near(t.pose!.p[0], t.pose!.p[2])) need.push([id, n, record]);
    }
    const ask = need.filter(([id]) => !s.pictures.has(id));
    const m = host.worldNow()!;
    for (let i = ask.length; i--;) { // today's thing, in its state of then
      const [id] = ask[i], t = s.things.get(id)!, e = t.state && m.entities.get(id);
      if (!e) continue;
      const [w, x, y, z] = t.pose!.q, away = e.in.parent !== 'world' && m.worldPose ? { in: { parent: 'world' }, s: m.worldPose(e).s } : {};
      s.pictures.set(id, { e: { ...e, ...away, ...(e.shape ? {} : { p: [...t.pose!.p], r: Math.atan2(2 * (w * y + x * z), 1 - 2 * (x * x + y * y)) }), state: { ...e.state, ...t.state } } as Entity, defs: [] });
      ask.splice(i, 1);
    }
    if (ask.length) for (const [id, p] of picturesOf(new Set(ask.map(([, n]) => n.id)), s.then, now, m, this.stateOf(host), (kind) => s.from.parts.shapeOf?.(kind) ?? null)) s.pictures.set(id, p);
    let all = true;
    const stateOf = this.stateOf(host);
    for (const [id, n, record] of need) {
      const p = s.pictures.get(id), { sets, node } = s.things.get(id)!;
      if (p && sets && !p.before && slowestOf(p.defs.find((d) => d.ref === p.e.def) ?? m.resolvedDef(p.e.def))) {
        const today = there(now.get(node)), set = begun(sets, n, p.e, (r, e) => stateOf(told(r, today), e)), was = set && stateOf(told(set.was, today), p.e), here = p.e.state ?? {};
        // what was not said before the change is unsaid
        if (was) p.before = { state: { ...Object.fromEntries(Object.keys(here).map((k) => [k, undefined])), ...was }, since: set.at };
      }
      const key = looks(id, n, under(n.id), [p?.e.state ?? null, p?.before ?? null, said.get(id) ?? null]), had = this.kept.get(key); // by what is drawn of its state
      if (!had && clock() >= until) { all = false; continue; }
      if (this.known.size > KEPT * 20) this.known.clear();
      this.known.set(record, key);
      use(id, key, had ?? { made: p ? host.pictureThen(p) : null, ...(p ? { e: p.e } : {}) }); // one with no picture is not asked for again
    }
    this.forget();
    return all;
  }

  /** The oldest pictures go, past KEPT, but those drawn and those of the moment being made: a jump left early keeps no more. */
  private forget() {
    if (this.kept.size <= KEPT) return;
    const used = new Set([...(this.shown?.made.values() ?? []), ...(this.next?.made.values() ?? [])]);
    for (const [key, k] of this.kept) { if (this.kept.size <= KEPT) break; if (!used.has(k)) { k.made?.dispose(); this.kept.delete(key); } }
  }

  /** Today's changes that what is drawn was worked out with: those made before this (Date.now). All of them in the present, and
   *  while nothing of the past is drawn; none while the first of it is worked out. */
  get upTo(): number { return this.shown?.asOf ?? (this.work || this.next ? -Infinity : Infinity); }

  private clear() {
    for (const k of this.kept.values()) k.made?.dispose();
    this.kept.clear(); this.known.clear();
    this.shown = this.next = this.seen = this.work = null;
    groundTime.watersThen = null;
    showThen(); laidThen();
  }
}
