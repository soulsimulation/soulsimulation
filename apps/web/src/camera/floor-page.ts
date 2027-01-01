// #10938: what Broadcast films of an activity that one has the floor of (floor.ts says who). Only two pictures, each from a place of its own near them
// (floor-face.ts): the face of who has it, and now and then the few together. Nobody has it, several do, they are somewhere else or there is no such
// place: it is not offered, and the page films what goes on there as it films everything else. No kind is named here.
import { facePose, WHOLE, type FaceAsk, type FaceBody, type FacePose } from './floor-face.ts';
import type { ActivityFloor, WorldFacts } from './world-facts.ts';
import type { Entity } from './follow-page.ts';
import type { Beat } from './broadcast-sequences.ts';
import type { DirectorFloor } from './WorldDirector.ts';

// (the page loads all of a floor's pictures as one chunk: broadcast-page.ts `floorPart`)
export { facePose };
export const FLOOR = {
  /** Whoever has it may pass it on for so long before it is empty; with no place to film it from, it is asked again after `again` (s). */
  gap: 5, again: 12,
  /** No picture is shorter than `cut`; somebody else has it for `settled` before the camera goes to them (s). */
  cut: 8, settled: .5,
  /** One face stands `stay`, in the middle of a line `line`; the whole `whole`, when it was not seen for `due` (s). */
  stay: 22, line: 26, whole: 8, due: 45,
  /** So many passes within `within` s are too quick to follow: the whole for `wide`, then who has it. */
  quick: { passes: 4, within: 26, wide: 14 },
  /** One who went so far from where it was filmed (m) gets a new place, or is left. */
  gone: .8, left: 1.3,
  /** One who keeps the floor was seen for `after`: for `long` two or `most` of the others, within `reach` m of one of them, or the face of one; then back. Not where the whole is filmed. */
  glance: { after: 20, long: 5, most: 3, reach: 1.6 },
} as const;

/** What the stage films now: from the place `ask` is answered with, for the whole shot. */
export type FloorBeat = { beat: Beat; ask: FaceAsk; lead: string; souls: string[] };
export type FloorActivity = { id: string; floor: ActivityFloor | null };
type Entities = Readonly<Record<string, Entity | undefined>>;
type Seen = { on: DirectorFloor; at: number; off: number; who: string; since: number; passes: number[]; wholeAt: number; heard: string };

/** The activities `ids` of the world's facts, in the page's ids (`drawn`: the body drawn for a node of the world, if one is). */
export const activitiesOf = (facts: Pick<WorldFacts, 'floor'>, ids: readonly string[], drawn: (node: string) => string | null): FloorActivity[] => ids.map((id) => {
  const f = facts.floor(id), of = (x: string) => drawn(x) ?? [];
  return { id, floor: f && { ...f, holders: f.holders.flatMap(of), members: f.members.flatMap((m) => { const body = drawn(m.body); return body ? [{ ...m, body }] : []; }) } };
});
const sits = (o: Entity) => (typeof o.activity === 'string' && /^(sit|rest)/.test(o.activity)) || o.state?.baseActivity === 'sit';
/** A body whose face can be filmed from near: it stands or sits where it is; null for one that goes somewhere, or does something with its whole body. */
const ACTS = /^(mars:|clip:)*(sleep|walk|jog|run|ride|swim|dance|jump|stretch|yoga|pushups|situps|pull-ups|dips|lift-weights|play-)/;
const faceOf = (id: string, o: Entity | undefined): FaceBody | null => (o?.p && typeof o.yaw === 'number' && !ACTS.test(String(o.activity ?? '')) ? { id, p: [...o.p], yaw: o.yaw, sits: sits(o) } : null);

export class FloorPage {
  private readonly seen = new Map<string, Seen>();
  private key: string | null = null; private asked = -Infinity;
  private cur: (FloorBeat & { at: number; of: string; glance: boolean }) | null = null;
  private was: FaceAsk['was'] = null;

  /** What is offered now: an activity that one has the floor of, with others, and whose face can be filmed. Who is `asleep` has none and is none of them. */
  on(acts: readonly FloorActivity[], entities: Entities, speaking: ReadonlyMap<string, { at: number }>, now: number, asleep?: ReadonlySet<string>): DirectorFloor[] {
    for (const { id, floor: f } of acts) {
      const focus = f?.holders[0], members = f ? [...new Set(f.members.map((m) => m.body))].filter((x) => entities[x] && x !== focus && !asleep?.has(x)) : [];
      if (!f?.started || f.holders.length !== 1 || !members.length || asleep?.has(focus!) || !faceOf(focus!, entities[focus!])) continue;
      const last = [focus!, ...members].reduce((t, x) => Math.max(t, speaking.get(x)?.at ?? -Infinity), -Infinity), s = this.seen.get(id);
      const on = { id, focus: focus!, members: [focus!, ...members], last };
      if (s) { s.on = on; s.at = now; } else this.seen.set(id, { on, at: now, off: -Infinity, who: focus!, since: now, passes: [], wholeAt: -Infinity, heard: '' });
    }
    return [...this.seen.values()].filter((s) => now - s.at <= FLOOR.gap && now >= s.off && entities[s.on.focus] && !asleep?.has(s.on.focus)).map((s) => s.on);
  }

  leave(): void { this.key = this.cur = this.was = null; }
  /** No place was found for what was asked: without the whole, or those who listen, there is still the face (true); without the face it is left to the page for a while. */
  unread(now: number): boolean {
    const s = this.seen.get(this.key ?? ''), whole = !!this.cur && (this.cur.beat.wide || this.cur.glance); this.cur = null;
    if (s) { if (whole) s.wholeAt = now; else s.off = now + FLOOR.again; }
    return !!s && whole;
  }

  /** The picture for now of activity `id`; null: whoever has it walked off. `speaking`: who speaks now, since when; `cutAt`: the last cut on screen. */
  beat(id: string, speaking: ReadonlyMap<string, number>, entities: Entities, now: number, cutAt: number): FloorBeat | null {
    const s = this.seen.get(id); if (!s) return null;
    // (something else was on screen meanwhile: the face it had then is no picture of now)
    if (this.key !== id || now - this.asked > FLOOR.settled) { this.leave(); this.key = id; }
    this.asked = now;
    // (while who has it is silent, whoever of them speaks)
    const { focus, members } = s.on, loud = members.filter((m) => speaking.has(m) && entities[m]).sort((a, b) => speaking.get(b)! - speaking.get(a)!)[0];
    const who = speaking.has(focus) || !loud ? focus : loud;
    if (who !== s.who) { s.who = who; s.since = now; s.passes.push(now); }
    s.passes = s.passes.filter((t) => now - t <= FLOOR.quick.within);
    const cur = this.cur, quick = s.passes.length >= FLOOR.quick.passes, { glance } = FLOOR, whole = () => this.together([who, ...members.filter((m) => m !== who)], entities);
    let heard: FaceBody[] | null = null;
    if (cur) {
      const age = now - Math.max(cur.at, cutAt), moved = Math.max(...cur.ask.on.map((b) => { const p = entities[b.id]?.p; return p ? Math.hypot(p[0]! - b.p[0]!, p[2]! - b.p[2]!) : Infinity; }));
      if (moved > FLOOR.left && !cur.beat.wide && !cur.glance) { s.off = now + FLOOR.cut / 2; this.leave(); return null; }
      const other = who !== cur.of && now - s.since >= FLOOR.settled;
      if (!cur.beat.wide && !cur.glance && !quick && who === cur.of && age >= glance.after && !whole()) heard = this.listeners(who, s.heard, members, entities);
      const due = heard || moved > FLOOR.gone || (cur.beat.wide ? age >= (quick ? FLOOR.quick.wide : FLOOR.whole) : other || age >= (speaking.has(cur.lead) ? FLOOR.line : FLOOR.stay));
      if (cur.glance ? !other && moved <= FLOOR.gone && age < glance.long : !due || age < FLOOR.cut) return cur;
    }
    const all = cur && !cur.beat.wide && !cur.glance && (quick || now - s.wholeAt >= FLOOR.due) ? whole() : null, face = all ?? heard ?? [faceOf(who, entities[who]) ?? faceOf(focus, entities[focus])];
    if (!face[0]) { s.off = now + FLOOR.cut / 2; this.leave(); return null; }
    const on = face as FaceBody[], lead = on[0]!.id, few = on.length > 1, aside = !all && !!heard;
    if (all) s.wholeAt = now; else if (aside) s.heard = lead;
    const near = Object.entries(entities).flatMap(([x, o]) => (o?.p && Math.hypot(o.p[0]! - on[0]!.p[0]!, o.p[2]! - on[0]!.p[2]!) < 8 && (few || x !== lead) ? [{ id: x, p: [...o.p], yaw: o.yaw ?? 0, sits: sits(o) }] : []));
    const ask: FaceAsk = { on, others: near, was: this.was, took: (eye) => { if (!aside) this.was = { eye, id: all ? '' : lead, p: on[0]!.p }; } };
    const beat: Beat = { kind: few ? 'scene' : 'soul', lead, wide: few, scene: null, why: all ? 'whole' : aside ? 'cutaway' : cur?.lead === lead ? 'angle' : 'floor', scale: few ? 'W' : 'C', move: 'still', on: few ? 'group' : aside ? 'listener' : 'speaker', fresh: true };
    this.cur = { beat, ask, lead, souls: on.map((b) => b.id), at: now, of: few || aside ? who : lead, glance: aside };
    return this.cur;
  }
  /** Of those who listen to `who` two or three, the closest together; where nobody sits close to another, the nearest to `who`; not `last` again if there is another. */
  private listeners(who: string, last: string, members: readonly string[], entities: Entities): FaceBody[] | null {
    const { most, reach } = FLOOR.glance, all = members.flatMap((m) => (m === who ? [] : faceOf(m, entities[m]) ?? [])), far = (a: FaceBody, p: readonly number[]) => Math.hypot(a.p[0]! - p[0]!, a.p[2]! - p[2]!);
    const sets = all.map((b) => all.filter((o) => far(o, b.p) <= reach).sort((o, q) => far(o, b.p) - far(q, b.p)).slice(0, most)), again = (on: FaceBody[]) => Number(on[0]!.id === last), to = entities[who]!.p!;
    return sets.sort((a, b) => again(a) - again(b) || b.length - a.length || far(a.at(-1)!, a[0]!.p) - far(b.at(-1)!, b[0]!.p) || far(a[0]!, to) - far(b[0]!, to))[0] ?? null;
  }
  /** All of them, where they are few and close enough for a near place, and nobody of them is on the way. */
  private together(ids: readonly string[], entities: Entities): FaceBody[] | null {
    const on = ids.map((id) => faceOf(id, entities[id])); if (on.length > WHOLE.most || on.some((b) => !b)) return null;
    const all = on as FaceBody[], x = all.reduce((t, b) => t + b.p[0]!, 0) / all.length, z = all.reduce((t, b) => t + b.p[2]!, 0) / all.length;
    return all.every((b) => Math.hypot(b.p[0]! - x, b.p[2]! - z) <= WHOLE.reach) ? all : null;
  }
}
