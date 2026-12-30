// The way onto a seat or a lying place, looking back. The world takes a body there from where it stands at the move's start to the place at its
// contact: one straight line, eased `u²(3 - 2u)` (v2/crates/sim `Controller::glide`). The live page is told where it is every tick or few; the
// history keeps one step a second, so its last one before the contact can be most of a metre short of the seat, and the body sat down there, in
// the air, and jumped. What was left out follows from what was kept: the two times and one step on the way, with its speed, give the whole line,
// and the seat the world has the body in at its end proves it. Where they do not agree (a way that bends, a place that is elsewhere or moves), where the
// history has no such step (the world put the body there at once), or ends before the contact, nothing is given back: it is drawn as it was kept.
import type { HistoryNode, HistorySample, Seeked } from './history-worker.ts';
import { KIND_SLOTS } from './source/kind-bounds.ts';
import { bodySlotsOf } from './take-bodies.ts';
import { TICK_US } from './tick.ts';
import { isBody, rotate } from './world-state.ts';

type Move = NonNullable<Seeked['gestures']>[number]['moves'][number];
type P = [number, number, number];
/** A way in: from `from` by `by`, µm in `frame`, over the move's start to its contact. */
export type WayIn = { body: string; frame: string; from: P; by: P; start: number; contact: number; rot?: HistorySample[7] };
/** Ways that hold, by their move: the bundle after the one a body sets out in does not say where it stood. */
const known = new WeakMap<Move, WayIn>();
/** How far a step may be from the line, and the line's end from the seat's own point, µm. */
const SAME = 10_000, S = 1_000_000;
/** World time between the steps given back; the page draws a straight line from one to the next, as between those of a live world. */
const APART = 3 * TICK_US;
const eased = (w: Pick<WayIn, 'start' | 'contact'>, t: number) => { const u = Math.min(1, Math.max(0, (t - w.start) / (w.contact - w.start))); return u * u * (3 - 2 * u); };
const pointAt = (w: WayIn, t: number): P => { const k = eased(w, t); return w.from.map((v, i) => Math.round(v + w.by[i]! * k)) as P; };

/** Where place `slot` of `thing` is as somebody goes to it from world time `start` to `contact`, on the level, µm in `frame`, the frame both stand in; null
 *  where these records do not say, and for a thing or a frame that moves (a boat, a carriage) or is put elsewhere meanwhile. */
function seatAt(s: Seeked, on: Seeked | null, frame: string, thing: string, slot: number, start: number, contact: number): [number, number] | null {
  const now = new Map(s.nodes.map((n) => [n.id, n])), after = [...s.timeline!.transitions, ...(on ? [{ at: on.timeline!.from, nodes: on.nodes, removed: [] as string[] }, ...on.timeline!.transitions] : [])];
  for (const x of after) if (x.at <= start) { for (const id of x.removed) now.delete(id); for (const n of x.nodes) now.set(n.id, n); }
  const it = now.get(thing); if (!it || it.parent !== frame || it.slot !== null || it.outline) return null;
  for (let n: HistoryNode | undefined = it, up = 0; n; n = n.parent === null ? undefined : now.get(n.parent)) {
    const own = n; if (own.course || Object.keys(own.seats ?? {}).length || own.roam || up++ > 32) return null;
    if (after.some((x) => x.at > start && x.at <= contact && (x.removed.includes(own.id) || x.nodes.some((o) => o.id === own.id && String([o.parent, o.slot, o.pos, o.rot, !!o.course]) !== String([own.parent, own.slot, own.pos, own.rot, false]))))) return null;
  }
  let rows = KIND_SLOTS[it.kind] ?? KIND_SLOTS[it.kind.split('@')[0]!]; const entry = [...now.values()].find((n) => n.defines === it.kind)?.entry; if (entry) try { rows = bodySlotsOf(JSON.parse(new TextDecoder().decode(entry))); } catch { return null; }
  const row = it.slots?.find((x) => x[0] === slot) ?? rows?.find((x) => x.row[0] === slot)?.row; if (!row) return null;
  const p = rotate(it.rot.map((v) => v / 2 ** 30) as [number, number, number, number], [row[1]! * 1000, row[2]! * 1000, row[3]! * 1000]); return [it.pos[0] + p[0], it.pos[2] + p[2]];
}

/** The ways in that go on in bundle `s`, by their move; `before` and `later` the ones beside it. Those known from the bundle before are as they were. */
export function waysIn(s: Seeked, later: Seeked | null, before: Seeked | null): WayIn[] {
  const out: WayIn[] = [], whole = s.start + s.length, on = later?.timeline && later.start <= whole ? later : null; if (!s.timeline) return out;
  const said = (b: Seeked | null) => (b?.gestures ?? []).flatMap((g) => g.moves), all = [...said(before), ...said(s), ...said(on)];
  for (const m of new Set([...said(before), ...said(s)])) {
    const contact = m.ends[0]!; if (!/^(souls:)?(sit|lie)(@\d+)?$/.test(m.name) || !m.target || m.holds || m.ended || !(contact > m.start) || contact < s.timeline.from) continue;
    if (contact > whole && !on || all.some((x) => x.body === m.body && x.start === m.start && x.ended && x.ended.at <= contact)) continue;
    const had = known.get(m); if (had) { out.push(had); continue; }
    // where the history has the body, in time order, and how fast it went there; a record without a time of its own: it stands there from then on
    type Step = { at: number; frame: string; slot: number | null; p: P; speed?: P; stands: boolean; rot: HistorySample[7] };
    const steps: Step[] = [], read = (time: number, nodes: HistoryNode[]) => {
      for (const n of nodes) if (n.id === m.body && n.parent !== null && isBody(n)) steps.push({ at: n.slot === null ? n.at ?? time : time, frame: n.parent, slot: n.slot, p: n.pos, ...(n.speed ? { speed: n.speed } : {}), stands: n.at === null, rot: n.rot });
    };
    for (const b of on ? [s, on] : [s]) { read(b.timeline!.from, b.nodes); for (const t of b.timeline!.transitions) { if (t.at > contact + 2 * TICK_US) break; read(t.at, t.nodes); } }
    const sits = steps.find((x) => x.slot !== null && x.at >= contact), way = steps.filter((x) => x.slot === null && x.at > m.start && x.at < contact), last = way.at(-1), stood = steps.filter((x) => x.at <= m.start).at(-1);
    if (!last?.speed || !sits || sits.frame !== m.target || !stood || stood.slot !== null || [stood, ...way].some((x) => x.frame !== last.frame)) continue;
    // its speed is what it went in the tick before that step: so much of the line, and the line is known whole
    const span = { start: m.start, contact }, k = eased(span, last.at), part = (k - eased(span, last.at - TICK_US)) * S; if (!(part > 0)) continue;
    const by = last.speed.map((v) => v * TICK_US / part) as P, w: WayIn = { ...span, body: m.body, frame: last.frame, from: last.p.map((v, i) => v - by[i]! * k) as P, by, ...(last.rot ? { rot: last.rot } : {}) };
    // it holds when it ends at the seat, and whatever else is told of the body lies on it: its other steps, and where it stood
    const seat = seatAt(s, on, w.frame, m.target, sits.slot!, m.start, contact), end = pointAt(w, contact), lies = (x: Step) => { const p = pointAt(w, x.at); return Math.hypot(p[0] - x.p[0], p[1] - x.p[1], p[2] - x.p[2]) <= SAME; };
    if (seat && Math.hypot(end[0] - seat[0], end[2] - seat[1]) <= SAME && Math.hypot(by[0], by[2]) > SAME && way.every(lies) && (!stood.stands && stood.at < m.start || lies(stood))) { known.set(m, w); out.push(w); }
  }
  return out;
}

/** Bundle `s` with steps of these ways as if it had kept them: one as each sets out, one at its contact, and one every `APART` between, at the same world
 *  times for all (each is a change of the timeline, and in a large world every change costs a millisecond and more). One that begins on such a
 *  way begins with the body where it was at that moment. */
export function withWays(s: Seeked, ways: readonly WayIn[]): Seeked {
  if (!s.timeline || !ways.length) return s;
  const { from, transitions } = s.timeline, end = s.start + s.length, has = new Set(transitions.flatMap((t) => t.nodes.map((n) => `${n.id}|${t.at}`))), more = new Map<number, HistorySample[]>(); let nodes = s.nodes;
  for (const w of ways) {
    if (w.start < from && from <= w.contact) nodes = nodes.map((n) => (n.id === w.body && n.slot === null ? { ...n, at: from, pos: pointAt(w, from) } : n));
    const times = [Math.ceil(w.start / TICK_US) * TICK_US, w.contact]; for (let t = Math.ceil(w.start / APART) * APART; t < w.contact; t += APART) times.push(t);
    for (const t of new Set(times)) if (t > from && t <= end && !has.has(`${w.body}|${t}`)) more.set(t, [...(more.get(t) ?? []), [w.body, w.frame, null, t, ...pointAt(w, t), ...(w.rot ? [w.rot] : [])] as HistorySample]);
  }
  return { ...s, nodes, timeline: { from, transitions: [...transitions, ...[...more].map(([at, samples]) => ({ at, nodes: [], removed: [], samples }))].sort((a, b) => a.at - b.at) } };
}

/** The bodies that were on such a way before bundle `s` began, where each stood as it set out, with what it stood on. */
export function stoodBefore(s: Seeked, ways: readonly WayIn[]): { at: number; nodes: Seeked['nodes'] }[] {
  const all = new Map(s.nodes.map((n) => [n.id, n])), under = (id: string | null): Seeked['nodes'] => { const n = id === null ? undefined : all.get(id); return n ? [...under(n.parent), n] : []; };
  return ways.filter((w) => w.start < s.timeline!.from && s.timeline!.from <= w.contact && all.get(w.body)?.slot === null).map((w) => ({ at: w.start, nodes: [...under(w.frame), { ...all.get(w.body)!, at: w.start, pos: w.from }] })).sort((a, b) => a.at - b.at);
}
