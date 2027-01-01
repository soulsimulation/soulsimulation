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
} as const;

/** What the stage films now: from the place `ask` is answered with, for the whole shot. */
export type FloorBeat = { beat: Beat; ask: FaceAsk; lead: string; souls: string[] };
export type FloorActivity = { id: string; floor: ActivityFloor | null };
type Entities = Readonly<Record<string, Entity | undefined>>;
type Seen = { on: DirectorFloor; at: number; off: number; who: string; since: number; passes: number[]; wholeAt: number };

/** The activities `ids` of the world's facts, in the page's ids (`drawn`: the body drawn for a node of the world, if one is). */
export const activitiesOf = (facts: Pick<WorldFacts, 'floor'>, ids: readonly string[], drawn: (node: string) => string | null): FloorActivity[] => ids.map((id) => {
  const f = facts.floor(id), of = (x: string) => drawn(x) ?? [];
  return { id, floor: f && { ...f, holders: f.holders.flatMap(of), members: f.members.flatMap((m) => { const body = drawn(m.body); return body ? [{ ...m, body }] : []; }) } };
});
const sits = (o: Entity) => (typeof o.activity === 'string' && /^(sit|rest)/.test(o.activity)) || o.state?.baseActivity === 'sit';
/** A body whose face can be filmed from near: it stands or sits where it is; null for one that goes somewhere, or does something with its whole body. */
const ACTS = /^(mars:|clip:)*(walk|jog|run|ride|swim|dance|jump|stretch|yoga|pushups|situps|pull-ups|dips|lift-weights|play-)/;
const faceOf = (id: string, o: Entity | undefined): FaceBody | null => (o?.p && typeof o.yaw === 'number' && !ACTS.test(String(o.activity ?? '')) ? { id, p: [...o.p], yaw: o.yaw, sits: sits(o) } : null);

export class FloorPage {
  private readonly seen = new Map<string, Seen>();
  private key: string | null = null; private asked = -Infinity;
  private cur: (FloorBeat & { at: number }) | null = null;
  private was: FaceAsk['was'] = null;

  /** What is offered now: an activity that one has the floor of, with others, and whose face can be filmed. */
  on(acts: readonly FloorActivity[], entities: Entities, speaking: ReadonlyMap<string, { at: number }>, now: number): DirectorFloor[] {
    for (const { id, floor: f } of acts) {
      const focus = f?.holders[0], members = f ? [...new Set(f.members.map((m) => m.body))].filter((x) => entities[x] && x !== focus) : [];
      if (!f?.started || f.holders.length !== 1 || !members.length || !faceOf(focus!, entities[focus!])) continue;
      const last = [focus!, ...members].reduce((t, x) => Math.max(t, speaking.get(x)?.at ?? -Infinity), -Infinity), s = this.seen.get(id);
      const on = { id, focus: focus!, members: [focus!, ...members], last };
      if (s) { s.on = on; s.at = now; } else this.seen.set(id, { on, at: now, off: -Infinity, who: focus!, since: now, passes: [], wholeAt: -Infinity });
    }
    return [...this.seen.values()].filter((s) => now - s.at <= FLOOR.gap && now >= s.off && entities[s.on.focus]).map((s) => s.on);
  }

  leave(): void { this.key = this.cur = this.was = null; }
  /** No place was found for what was asked: without the whole there is still the face (true); without the face it is left to the page for a while. */
  unread(now: number): boolean {
    const s = this.seen.get(this.key ?? ''), whole = !!this.cur?.beat.wide; this.cur = null;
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
    const cur = this.cur, quick = s.passes.length >= FLOOR.quick.passes;
    if (cur) {
      const age = now - Math.max(cur.at, cutAt), moved = Math.max(...cur.ask.on.map((b) => { const p = entities[b.id]?.p; return p ? Math.hypot(p[0]! - b.p[0]!, p[2]! - b.p[2]!) : Infinity; }));
      if (moved > FLOOR.left && !cur.beat.wide) { s.off = now + FLOOR.cut / 2; this.leave(); return null; }
      const other = who !== cur.lead && now - s.since >= FLOOR.settled;
      const due = moved > FLOOR.gone || (cur.beat.wide ? age >= (quick ? FLOOR.quick.wide : FLOOR.whole) : other || age >= (speaking.has(cur.lead) ? FLOOR.line : FLOOR.stay));
      if (!due || age < FLOOR.cut) return cur;
    }
    const all = cur && !cur.beat.wide && (quick || now - s.wholeAt >= FLOOR.due) ? this.together([who, ...members.filter((m) => m !== who)], entities) : null, face = all ?? [faceOf(who, entities[who]) ?? faceOf(focus, entities[focus])];
    if (!face[0]) { s.off = now + FLOOR.cut / 2; this.leave(); return null; }
    if (all) s.wholeAt = now;
    const on = face as FaceBody[], lead = on[0]!.id, near = Object.entries(entities).flatMap(([x, o]) => (o?.p && Math.hypot(o.p[0]! - on[0]!.p[0]!, o.p[2]! - on[0]!.p[2]!) < 8 && (all || x !== lead) ? [{ id: x, p: [...o.p], yaw: o.yaw ?? 0, sits: sits(o) }] : []));
    const ask: FaceAsk = { on, others: near, was: this.was, took: (eye) => { this.was = { eye, id: all ? '' : lead, p: on[0]!.p }; } };
    const beat: Beat = { kind: all ? 'scene' : 'soul', lead, wide: !!all, scene: null, why: all ? 'whole' : cur?.lead === lead ? 'angle' : 'floor', scale: all ? 'W' : 'C', move: 'still', on: all ? 'group' : 'speaker', fresh: true };
    this.cur = { beat, ask, lead, souls: on.map((b) => b.id), at: now };
    return this.cur;
  }
  /** All of them, where they are few and close enough for a near place, and nobody of them is on the way. */
  private together(ids: readonly string[], entities: Entities): FaceBody[] | null {
    const on = ids.map((id) => faceOf(id, entities[id])); if (on.length > WHOLE.most || on.some((b) => !b)) return null;
    const all = on as FaceBody[], x = all.reduce((t, b) => t + b.p[0]!, 0) / all.length, z = all.reduce((t, b) => t + b.p[2]!, 0) / all.length;
    return all.every((b) => Math.hypot(b.p[0]! - x, b.p[2]! - z) <= WHOLE.reach) ? all : null;
  }
}
