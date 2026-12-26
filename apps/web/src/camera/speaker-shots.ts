// #10938, second part: whom to show while the words of a conversation stand as subtitles. From the lines of ONE conversation (at the
// times the subtitles give them: subtitles.ts `addLine`) and from where its people stand, it says which picture is wanted now:
// - **speaker**: whoever's line began last, near, for as long as the line stands;
// - **together**: all of the conversation who stand near one another: between lines, when several speak at once or faster than a
//   picture may change, in a tiny room, and always aboard a moving ride (the planner films a moving ride whole);
// - **listener**: in a longer silence, once in a while, the one the last line was said to.
// That is one way of cutting (`near`). The other (`shoulder`) is calmer: the speaker's face past the listener's shoulder, both in the
// picture, and it stays, through the silence too, until somebody else speaks; then the other way round, from the same side of the line.
// Of three and more it shows the speaker with whom it speaks to, and all of them only after `silence`, or when one comes or goes.
//
// A picture is held `hold` seconds. Often the answer is `nothing`: the picture on screen stays, whatever it is.
//
// It is no camera: a picture is a lead, whom it must show, and a scale; `asBeat` says it in the words the stage has already
// (broadcast-sequences.ts `Beat`, planner/subject.ts `SceneIn`), and the planner, or indoors interior.ts, finds the place. What it
// adds is the side: from picture to picture the camera stays on one side of the line between the two who talk.
//
// It knows only what the page knows at `t`: what is said later changes nothing before. Plain logic: no page, no clock of its own.
import { addLine, type Spoken, type Timed } from '../subtitles.ts';
import type { Beat } from './broadcast-sequences.ts';
import { faceOf } from './planner/shots.ts';
import type { SceneIn, Vec3 } from './planner/subject.ts';

export const SPEAKER = {
  /** No picture is shorter (seconds). */
  hold: 3,
  /** A picture of the speaker outlasts the line this long: an answer that comes at once is cut to directly. */
  linger: 1,
  /** A line that has less than this left when a cut is free again is not cut to any more: all are shown. */
  glance: 1.5,
  /** Two lines that begin this close to one another are said at the same time. */
  atOnce: 1,
  /** Two lines this far apart, start to start, are a conversation; after its last line it is over this much later. */
  apart: 30,
  /** `near`: the listener is shown after all have been shown this long in a silence, for at most `listen`, once in a conversation. */
  quiet: 5, listen: 5,
  /** `shoulder`: three or more are all shown after a silence this long. */
  silence: 20,
  /** Who has spoken this lately before its last line is of the conversation (subtitles.ts RECENT_MS). */
  recent: 40,
  /** Those this near the lead (metres) go into one picture with it (subtitles.ts APART_M). */
  near: 7,
  /** One who stood with them has gone when this far from each (metres). */
  away: 9,
  /** At most half a body is cut off: the lead takes no more than this many times the frame's height. */
  fill: 2,
  /** The lowest share of the frame is the subtitles': nobody's face there. */
  words: 0.25,
} as const;

/** One of the conversation who is in the scene. `front`: the way it faces (radians, atan2(z, x)). `ride`: the ride it is aboard, while
 *  that moves. `room`: where it is indoors (interior.ts `RoomPlan.size`). */
export type Body = { p: Vec3; front: number | null; ride?: string | null; room?: { id: string | number; size: 'tiny' | 'room' | 'hall' } | null };
/** A line as it stands in the subtitles, seconds; `to`: whom it was said to, when the world says. */
export type Line = { key: string; soulId: string; from: number; until: number; to?: string | null };
export type Moment = { t: number;
  /** The conversation's lines so far, in the order they were said. */
  lines: readonly Line[];
  /** Those of the world who are in the scene now, by the same ids. */
  bodies: ReadonlyMap<string, Body>;
  /** Souls in the middle of an action: those on screen, and those of the conversation. */
  acting?: ReadonlySet<string>;
  /** The last cut on screen that was not asked for here: what this showed is then gone. */
  cutAt?: number;
  /** Where the camera stands (x, z): the side it is on. Without it, about where the last picture was meant to be seen from. */
  eye?: readonly [number, number] | null };
export type Way = 'near' | 'shoulder';
/** `shoulder`: `lead` speaks, seen past the other one in `must` (scale C: the planner's close, which with company stands past the
 *  partner's shoulder and shows the whole body, planner/shots.ts `CLOSE`). */
export type Picture = { kind: 'speaker' | 'together' | 'listener' | 'shoulder'; lead: string; must: readonly string[]; scale: 'M' | 'C';
  /** When it began. */ at: number;
  /** The line between the two who talk (radians, from the first to the second; aboard a ride null), where it lies, and the side of it
   *  the camera is on (1: anticlockwise of it as (x, z) are drawn; 0: no line). */
  line: number | null; mid: readonly [number, number]; side: -1 | 0 | 1;
  /** About where it is seen from, from the lead's feet (x, z): a wish; the planner chooses the place. */
  stand: readonly [number, number] };
/** Where that is while the lead stands, or has walked to, `b`. */
export const standsNow = (p: Pick<Picture, 'stand'>, b: Pick<Body, 'p'>): [number, number] => [b.p[0] + p.stand[0], b.p[2] + p.stand[1]];
/** Why the picture on screen stays: an action is under way; nobody of the conversation is in the scene; it is one line
 *  alone, or over; or the picture somebody else asked for is not `hold` seconds old. */
export type Nothing = 'action' | 'nobody' | 'alone' | 'over' | 'held';
export type State = { picture: Picture | null; /** When this last asked for a cut. */ cutAt: number; /** The listener has been shown. */ listened: boolean;
  /** `shoulder`: those of the conversation who stood together a moment ago, everybody who stood by, and when one came or went. */
  group: readonly string[]; by: readonly string[]; changedAt: number };
export const START: State = { picture: null, cutAt: -Infinity, listened: false, group: [], by: [], changedAt: -Infinity };
export type Answer = { state: State; picture: Picture | null; nothing: Nothing | null; cut: boolean };

/** The side of the way from `a` to `b` that `e` is on; 0 where it is within 10 degrees of it, seen from its middle, and
 *  within a metre (beside one of two who stand far apart it is on a side, however small the angle). */
export function sideOfWay(a: readonly number[], b: readonly number[], e: readonly [number, number]): -1 | 0 | 1 {
  const ax = a[0], az = a.at(-1)!, dx = b[0] - ax, dz = b.at(-1)! - az, ex = e[0] - (ax + dx / 2), ez = e[1] - (az + dz / 2), long = Math.hypot(dx, dz), far = Math.hypot(ex, ez);
  const off = long > 1e-6 ? (dx * ez - dz * ex) / long : 0;
  return Math.abs(off) <= Math.min(1, far * Math.sin(10 * Math.PI / 180)) ? 0 : off > 0 ? 1 : -1;
}

/** One moment: what the picture should be, or `nothing`. The same state and the same moment give the same answer. */
export function speakerShot(state: State, m: Moment, way: Way = 'near'): Answer {
  const { t, bodies } = m, said = m.lines.filter((l) => l.from <= t), last = said.at(-1), cutAt = Math.max(state.cutAt, m.cutAt ?? -Infinity);
  const none = (nothing: Nothing): Answer => ({ state: { ...state, picture: null, cutAt, group: [], by: [] }, picture: null, nothing, cut: false });
  if (!last) return none('alone');
  if (t - last.from > SPEAKER.apart && t >= last.until + SPEAKER.linger) return none('over');
  if (said.length < 2 || last.from - said.at(-2)!.from > SPEAKER.apart) return none('alone');
  const talk = [...new Set(said.filter((l) => last.from - l.until < SPEAKER.recent).reverse().flatMap((l) => l.to ? [l.soulId, l.to] : [l.soulId]))], here = talk.filter((id) => bodies.has(id));
  if (!here.length) return none('nobody');
  // an action is seen to its end: the picture on screen stays, this one's own too
  if (m.acting?.size) return { state: { ...state, cutAt }, picture: null, nothing: 'action', cut: false };

  const cur = state.picture && bodies.has(state.picture.lead) && !((m.cutAt ?? -Infinity) > state.picture.at) ? state.picture : null, held = t - Math.max(cutAt, cur?.at ?? -Infinity);
  if (way === 'shoulder') state = standing(state, m, said, here);
  const wanted = way === 'shoulder' ? past(state, m, said, cur) : want(state, m, said, here, cur);
  // (who listens on screen and now speaks is on screen: the same picture goes on)
  const same = !!cur && (cur.kind === wanted.kind || (cur.kind !== 'together' && wanted.kind !== 'together')) && cur.lead === wanted.lead;
  // (one who comes to the picture of all, or leaves it, is no cut either: the camera re-frames)
  if (cur && (same || held < SPEAKER.hold)) { const must = same ? wanted.must : cur.must.filter((id) => bodies.has(id)), picture = { ...cur, must, ...(same ? { kind: wanted.kind } : {}) }; return { state: { ...state, picture, cutAt }, picture, nothing: null, cut: false }; }
  if (!cur && held < SPEAKER.hold) return none('held');
  const picture = { ...wanted, at: t, ...sideFor(m, wanted, said, cur, m.eye ?? (cur ? standsNow(cur, bodies.get(cur.lead)!) : null)) };
  return { state: { ...state, picture, cutAt: t, listened: state.listened || wanted.kind === 'listener' }, picture, nothing: null, cut: true };
}

type Wanted = Pick<Picture, 'kind' | 'lead' | 'must' | 'scale'>;
/** What the moment asks for, whether or not the picture on screen may go yet. */
function want(state: State, m: Moment, said: readonly Line[], here: readonly string[], cur: Picture | null): Wanted {
  const { t, bodies } = m, up = said.filter((l) => t < l.until && bodies.has(l.soulId)), now = up.at(-1), last = said.at(-1)!;
  // who goes into one picture: those near its first, aboard with it or not aboard, in the same room
  const first = now?.soulId ?? (cur?.kind === 'together' ? cur.lead : here[0]), f = bodies.get(first)!;
  const group = here.filter((id) => { const b = bodies.get(id)!; return (b.ride ?? null) === (f.ride ?? null) && (b.room?.id ?? null) === (f.room?.id ?? null) && (f.ride != null || Math.hypot(b.p[0] - f.p[0], b.p[2] - f.p[2]) <= SPEAKER.near); }).sort();
  const near = (id: string, kind: 'speaker' | 'listener'): Wanted => ({ kind, lead: id, must: [id], scale: 'C' });
  // (the picture of all keeps its lead while it lasts: who speaks in it is no new picture)
  const all = (): Wanted => ({ kind: 'together', lead: cur?.kind === 'together' && group.includes(cur.lead) ? cur.lead : first, must: group, scale: 'M' });
  if (f.ride != null || f.room?.size === 'tiny') return all();
  const free = Math.max(t, (cur?.at ?? -Infinity) + SPEAKER.hold);
  if (now && group.length > 1) {
    const others = up.filter((l) => l.soulId !== now.soulId);
    if (others.some((l) => now.from - l.from < SPEAKER.atOnce)) return all();
    // quicker than pictures may change: the last three lines, or this one is nearly gone when a cut is free again
    const [a, b] = said.slice(-3); if (said.length > 2 && b.from - a.from < SPEAKER.hold && now.from - b.from < SPEAKER.hold) return all();
    if (!(cur?.kind === 'speaker' && cur.lead === now.soulId) && now.until - free < SPEAKER.glance) return all();
  }
  if (now) return near(now.soulId, 'speaker');
  if (group.length < 2) return near(cur && cur.kind !== 'together' ? cur.lead : first, 'speaker');
  // the silence after a line: a moment more on the speaker, then all, then once in a while the one who was spoken to
  if (cur?.kind === 'speaker' && t < last.until + SPEAKER.linger) return cur;
  if (cur?.kind === 'listener' && t - cur.at < SPEAKER.listen) return cur;
  const to = [last.to, ...said.map((l) => l.soulId).reverse()].find((id) => id && id !== last.soulId && group.includes(id));
  if (to && cur?.kind === 'together' && t - Math.max(cur.at, last.until) >= SPEAKER.quiet && !state.listened && last.from + SPEAKER.apart - t > SPEAKER.hold) return near(to, 'listener');
  return all();
}

const newest = (said: readonly Line[], ok: (l: Line) => boolean) => [...said].reverse().find(ok);
const together = (a: Body, b: Body) => (a.ride ?? null) === (b.ride ?? null) && (a.room?.id ?? null) === (b.room?.id ?? null);
const between = (a: Body, b: Body) => a.ride != null && a.ride === b.ride ? 0 : Math.hypot(a.p[0] - b.p[0], a.p[2] - b.p[2]);
/** `shoulder`: who stands together now (each near another of them, from the last who spoke on), and whether one came or went. One who
 *  stood by and now speaks has not come. */
function standing(state: State, m: Moment, said: readonly Line[], here: readonly string[]): State {
  const { bodies } = m, was = new Set(state.by);
  const by = (group: readonly string[], id: string) => group.some((g) => { const a = bodies.get(g)!, b = bodies.get(id)!; return g === id || (together(a, b) && between(a, b) <= (was.has(id) ? SPEAKER.away : SPEAKER.near)); });
  const from = (first: string) => { const group = [first]; for (let n = 0; n < group.length; n++) for (const id of here) if (!group.includes(id) && by(group, id)) group.push(id); return group; };
  const spoke = newest(said, (l) => here.includes(l.soulId)), left = state.group.filter((id) => id !== spoke?.soulId && here.includes(id)); let group = from(spoke?.soulId ?? here[0]);
  // (one who walks away from two or more after its line is not followed: those who stay are the conversation, until the next line)
  if (group.length === 1 && left.length > 1 && spoke && (state.group.includes(spoke.soulId) || spoke.from <= state.changedAt)) group = from(left[0]);
  const near = [...bodies.keys()].filter((id) => by(group, id)), changed = group.some((id) => state.group.includes(id)) && (group.some((id) => !was.has(id)) || state.group.some((id) => !near.includes(id)));
  return { ...state, group: group.sort(), by: near, changedAt: changed ? m.t : state.changedAt };
}
/** `shoulder`: what the moment asks for. */
function past(state: State, m: Moment, said: readonly Line[], cur: Picture | null): Wanted {
  const { t, bodies } = m, { group } = state, last = said.at(-1)!, spoke = newest(said, (l) => group.includes(l.soulId)), f = bodies.get(group[0])!;
  const all = (): Wanted => ({ kind: 'together', lead: cur?.kind === 'together' && group.includes(cur.lead) ? cur.lead : spoke?.soulId ?? group[0], must: group, scale: 'M' });
  if (group.length > 1 && (f.ride != null || f.room?.size === 'tiny' || last.from <= state.changedAt || (group.length > 2 && t - last.until >= SPEAKER.silence))) return all();
  // whose face: who spoke last. Of two who speak at once, and when lines come faster than pictures may change, whoever is shown stays
  let lead = spoke?.soulId ?? group[0];
  if (cur?.kind === 'shoulder' && cur.must.includes(lead) && cur.lead !== lead) {
    const [a, b, c] = said.slice(-3), quick = !!c && b.from - a.from < SPEAKER.hold && c.from - b.from < SPEAKER.hold;
    if (quick || said.some((l) => l.soulId === cur.lead && t < l.until && Math.abs(last.from - l.from) < SPEAKER.atOnce)) lead = cur.lead;
  }
  if (cur?.kind === 'shoulder' && cur.lead === lead && cur.must.every((id) => group.includes(id))) return cur;
  // past whom: the one it speaks to, else the nearest
  const others = group.filter((id) => id !== lead), to = newest(said, (l) => l.soulId === lead)?.to, near = (id: string) => between(bodies.get(lead)!, bodies.get(id)!);
  if (!others.length) return { kind: 'speaker', lead, must: [lead], scale: 'C' };
  return { kind: 'shoulder', lead, must: [lead, to && others.includes(to) ? to : others.reduce((a, b) => near(b) < near(a) ? b : a)], scale: 'C' };
}

/** The two who talk, the line between them, and the side of it to stay on: the camera's own, or where their faces show. */
function sideFor(m: Moment, w: Wanted, said: readonly Line[], cur: Picture | null, eye: readonly [number, number] | null): Pick<Picture, 'line' | 'mid' | 'side' | 'stand'> {
  const { bodies } = m, lead = bodies.get(w.lead)!, at = (id: string) => bodies.get(id)!;
  // the other one: whom the picture before showed, else who spoke last beside the lead, else the one spoken to
  const over = w.kind === 'shoulder' ? [w.must[1]] : [], other = [...over, ...(cur && cur.lead !== w.lead ? [cur.lead] : []), ...said.flatMap((l) => l.to ? [l.to, l.soulId] : [l.soulId]).reverse()].find((id) => id !== w.lead && bodies.has(id));
  const many = w.must.length > 1 && !over.length ? w.must : [w.lead], mx = many.reduce((n, id) => n + at(id).p[0], 0) / many.length, mz = many.reduce((n, id) => n + at(id).p[2], 0) / many.length;
  const faces = (x: number, z: number) => many.reduce((n, id) => { const b = at(id); return n + (b.front === null ? 0.5 : faceOf(Math.atan2(z - b.p[2], x - b.p[0]) - b.front)); }, 0);
  const back = w.kind === 'together' ? 3 + Math.max(...many.map((id) => Math.hypot(at(id).p[0] - mx, at(id).p[2] - mz))) : 2.5;
  // aboard a ride the seats turn with it: no line on the ground
  const o = other && lead.ride == null ? at(other) : null, apart = o ? Math.hypot(o.p[0] - lead.p[0], o.p[2] - lead.p[2]) : 0;
  const line = o && apart > 0.2 ? Math.atan2(o.p[2] - lead.p[2], o.p[0] - lead.p[0]) : null, mid: [number, number] = o && line !== null ? [(o.p[0] + lead.p[0]) / 2, (o.p[2] + lead.p[2]) / 2] : [mx, mz];
  // past a shoulder: behind the other one and beside them, turned towards the face as far as it looks away from them
  const places = over.length && line !== null ? [1, -1].flatMap((s) => [20, 30, 40, 50, 60, 70, 80].map((d) => ({ a: line + s * d * Math.PI / 180, r: Math.max(2.4, apart * Math.cos(d * Math.PI / 180) + 1.3), less: d / 1000 }))) : Array.from({ length: 24 }, (_, i) => ({ a: i * Math.PI / 12, r: back, less: 0 }));
  const round = places.map(({ a, r, less }) => { const e: [number, number] = [mx + Math.cos(a) * r, mz + Math.sin(a) * r]; return { e, side: o && line !== null ? sideOfWay(lead.p, o.p, e) : 0 as const, worth: faces(...e) - less }; });
  // (past a shoulder of a third: the line from the last who spoke to this one is the one the cut must keep to)
  const before = cur && cur.lead !== w.lead && other !== cur.lead && lead.ride == null ? bodies.get(cur.lead) : null, was = before && eye ? sideOfWay(before.p, lead.p, eye) : 0;
  const kept = round.filter((x) => !was || sideOfWay(before!.p, lead.p, x.e) !== -was), has = (side: number) => kept.some((x) => x.side === side);
  const best = (side: number) => kept.filter((x) => line === null || x.side === side).reduce((a, b) => b.worth > a.worth + 1e-9 ? b : a, { e: [mx + back, mz] as [number, number], side: 0 as -1 | 0 | 1, worth: -Infinity });
  const from = (e: readonly [number, number]): [number, number] => [e[0] - lead.p[0], e[1] - lead.p[2]];
  if (line === null || !o) { const b = best(0); return { line: null, mid, side: 0, stand: from(b.e) }; }
  const now = eye ? sideOfWay(lead.p, o.p, eye) : 0, side = (has(now) || !has(-now) ? now : -now as -1 | 1) || (best(-1).worth > best(1).worth + 1e-9 ? -1 : 1);
  return { line, mid, side, stand: from(best(side).e) };
}

/** The picture in the words of the stage (`Beat`) and of the planner (`SceneIn`: one side of the line, kept while the id is the same). */
export function asBeat(p: Picture, scene: string): { beat: Beat; scene: SceneIn; /** The one it is seen past: the planner's `company`. */ past: string | null } {
  const all = p.kind === 'together';
  return { beat: { kind: all ? 'scene' : 'member', lead: all ? scene : p.lead, wide: false, scene, why: p.kind, scale: p.scale, move: 'still', on: all ? 'group' : p.kind === 'listener' ? 'listener' : 'speaker' },
    scene: { id: scene, line: p.line, at: [p.mid[0], p.mid[1]] }, past: p.kind === 'shoulder' ? p.must[1] : null };
}

/** Whether a pose is allowed for the picture: at least half of the lead's body in the frame's height, and no face of those it must show
 *  where the words stand. `fov`: degrees tall; `head`: the top of it over the feet. */
export function decent(p: Pick<Picture, 'lead' | 'must'>, pose: { eye: Vec3; look: Vec3; fov: number }, heads: ReadonlyMap<string, { feet: Vec3; head: number }>): boolean {
  const { eye, look } = pose, half = Math.tan(pose.fov * Math.PI / 360), f = [look[0] - eye[0], look[1] - eye[1], look[2] - eye[2]], n = Math.hypot(...f) || 1, flat = Math.hypot(f[0], f[2]) || 1e-6;
  const up = [-f[0] * f[1] / (n * flat), flat / n, -f[2] * f[1] / (n * flat)];
  const see = (q: Vec3) => { const d = [q[0] - eye[0], q[1] - eye[1], q[2] - eye[2]], deep = (d[0] * f[0] + d[1] * f[1] + d[2] * f[2]) / n; return { deep, y: deep > 0.05 ? (d[0] * up[0] + d[1] * up[1] + d[2] * up[2]) / (deep * half) : NaN }; };
  const lead = heads.get(p.lead); if (!lead) return false;
  // (as far as its chest: near by, the feet are farther along the look down)
  const { deep } = see([lead.feet[0], lead.feet[1] + 0.7 * lead.head, lead.feet[2]]); if (!(deep > 0.05) || lead.head / (2 * deep * half) > SPEAKER.fill) return false;
  return p.must.every((id) => { const b = heads.get(id); return !!b && see([b.feet[0], b.feet[1] + b.head - 0.25, b.feet[2]]).y > -1 + 2 * SPEAKER.words; });
}

/* ---- a whole conversation ---- */
export type Said = Spoken & { to?: string | null };
/** `must`: everybody it had to show at some time; `kind`: what it began as. */
export type Shot = Picture & { until: number };
export type Rest = { from: number; until: number; why: Nothing };
/** The pictures of a conversation from `from` to `until` (seconds), asked every `step`. `said`: its lines in the order they were said;
 *  each gets its time in the subtitles when it is said, as on the page. */
export function speakerShots(said: readonly Said[], scene: (t: number) => Pick<Moment, 'bodies' | 'acting' | 'eye' | 'cutAt'>, o: { from: number; until: number; tickMs: number; way?: Way; step?: number; cut?: (line: Spoken) => readonly string[] }): { shots: Shot[]; rests: Rest[]; timed: Timed[] } {
  const step = o.step ?? 0.25, timed: Timed[] = [], shots: Shot[] = [], rests: Rest[] = [], to = new Map(said.map((l) => [l.key, l.to ?? null])); let state = START, i = 0, before = -Infinity;
  for (let n = 0; ; n++) {
    const t = o.from + n * step; if (t > o.until + 1e-9) break;
    for (; i < said.length && said[i].tick * o.tickMs <= t * 1000; i++) addLine(timed, said[i], o.tickMs, o.cut, before);
    before = t * 1000;
    const a = speakerShot(state, { t, lines: timed.map((x) => ({ key: x.line.key, soulId: x.line.soulId, from: x.from / 1000, until: x.until / 1000, to: to.get(x.line.key) })), ...scene(t) }, o.way);
    state = a.state;
    if (a.cut && a.picture) shots.push({ ...a.picture, until: t + step });
    else if (a.picture) Object.assign(shots.at(-1)!, { must: [...new Set([...shots.at(-1)!.must, ...a.picture.must])], until: t + step });
    if (a.nothing) { const r = rests.at(-1); if (r && r.why === a.nothing && Math.abs(r.until - t) < 1e-6) r.until = t + step; else rests.push({ from: t, until: t + step, why: a.nothing }); }
  }
  return { shots, rests, timed };
}
