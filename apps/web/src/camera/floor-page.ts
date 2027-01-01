// #10938: the floor of an activity on the page (floor.ts says who has it, floor-shots.ts which picture, when). This puts both in the page's own
// ids: what the director is offered (`FloorOn`: one choice an activity, its focus who has it), and what the stage films of it (`FloorBeat`).
// An activity that ends, or whose floor everybody left, is offered for a while longer: its last picture is the whole.
import { FloorShots, FLOOR, type FloorShot, type FloorTalk } from './floor-shots.ts';
import type { ActivityFloor, WorldFacts } from './world-facts.ts';
import type { Entity } from './follow-page.ts';
import type { GroupIn } from './planner/subject-group.ts';
import { signPose as placeOf, type SignPose } from './floor-sign.ts';
import { facePose, WHOLE, type FaceAsk, type FaceBody } from './floor-face.ts';
import type { Beat } from './broadcast-sequences.ts';
import type { ProgrammeChoice } from './broadcast-programme.ts';

// (the page loads all of a floor's pictures as one chunk: broadcast-page.ts `floorPart`)
export const signPose = (s: FloorSign, ...[aspect, feet, clear, reach]: Tail<Parameters<typeof placeOf>>): SignPose | null => ('on' in s ? facePose(s, aspect, clear, reach) : placeOf(s, aspect, feet, clear, reach));

/** An activity somebody has the floor of, or that several perform. `members`: those drawn, who has it first; `last`: the newest line of a member (s). */
export type FloorOn = { id: string; focus: string; members: string[]; performs: boolean; last: number; over?: true };
type Tail<T extends unknown[]> = T extends [unknown, ...infer R] ? R : never;
/** What a place of its own is looked for: a face of the thing that shows a page, or the face of a Soul, or a few together. */
export type FloorSign = ActivityFloor['signs'][number] | FaceAsk;
/** What the stage films now; `sign`: filmed from a place of its own (broadcast-page.ts `StageSign`), not by the planner. */
/** `of`: the Soul it is about, and the bodies it shows (none: a page of a sign). */
export type FloorBeat = { beat: Beat; sign: FloorSign | null; of: { lead: string; souls: string[] } };
export type FloorActivity = { id: string; started: boolean; members: readonly string[]; floor: ActivityFloor | null };

export const ON = {
  /** Whoever has it may pass it on for so long (s) before the floor is empty. */
  gap: 5,
  /** An activity filmed or offered so long (s) has an end to show, and it is offered for so long after it. */
  worth: 20, tail: FLOOR.cut + FLOOR.close + 4,
} as const;
/** A body doing one of these makes no gesture: it stands, sits, walks, talks or listens. */
const NO_GESTURE = /^(idle|stand|walk|jog|run|turn|stroll|sit|lie|sleep|rest|talk|listen|tell|present|convers)/;
export const gestures = (activity: unknown): boolean => typeof activity === 'string' && !NO_GESTURE.test(activity.replace(/^mars:/, ''));

type Entities = Readonly<Record<string, Entity | undefined>>;
/** The body drawn for a node of the world, if one is. */
type DrawnAs = (node: string) => string | null;
/** The activities `ids` of the world's facts, in the page's ids. */
export const activitiesOf = (facts: Pick<WorldFacts, 'floor'>, ids: readonly string[], drawn: DrawnAs): FloorActivity[] => ids.map((id) => {
  const f = facts.floor(id), of = (x: string) => drawn(x) ?? [];
  return { id, started: !!f?.started, members: f?.members.flatMap((m) => of(m.body)) ?? [], floor: f && { ...f, holders: f.holders.flatMap(of), all: f.all.flatMap(of) } };
});
/** Those of a talk or a table are together by their links, which the finder of groups does not read: the filmed one is added to what it reads. */
export function together(seen: GroupIn, facts: Pick<WorldFacts, 'floor'>, id: string, drawn: DrawnAs): void {
  const f = facts.floor(id);
  if (f && !seen.activities?.some((x) => x.id === id)) seen.activities = [...seen.activities ?? [], { id, name: null, started: true, members: f.members.flatMap((m) => { const body = drawn(m.body); return body ? [{ body, role: m.role }] : []; }) }];
}
/** How high the head of one who sits, and of one who stands, reaches (m). */
const SITS = 1.52, STANDS = 1.85;
const sits = (o: Entity) => (typeof o.activity === 'string' && /^(sit|rest)/.test(o.activity)) || o.state?.baseActivity === 'sit';
/** A body that stands or sits where it is, as its face is looked for; null for one that goes somewhere, or that is not drawn. */
const faceOf = (id: string, o: Entity | undefined): FaceBody | null => (o?.p && typeof o.yaw === 'number' && !/^(walk|jog|run|ride)/.test(String(o.activity ?? '')) ? { id, p: [...o.p], yaw: o.yaw, sits: sits(o) } : null);
/** Who has it is filmed from the place chosen at the cut until it has gone so far from where it was (m). */
const GONE = .8;
/** What the planner reads of a group while `first` has the floor: that one's face alone counts (with everybody's the speaker was filmed from behind, #12126), and how high each head is. */
export function facing(members: readonly { id: string }[], first: string, entities: Record<string, Entity | undefined>): { faces: number[]; tops: number[] } {
  const all = members.map((m) => m.id).sort((x, y) => +(y === first) - +(x === first)).flatMap((id) => { const o = entities[id]; return o?.p && typeof o.yaw === 'number' ? [o] : []; });
  return { faces: all.flatMap((o, i) => [o.p[0]!, o.p[2]!, o.yaw!, i ? 0 : 1]),
    tops: all.map((o) => o.p[1]! + (sits(o) ? SITS : STANDS)) };
}

export class FloorPage {
  private readonly seen = new Map<string, { on: FloorOn; floor: ActivityFloor; from: number; at: number }>();
  private shots: FloorShots | null = null;
  private key: string | null = null;
  private made: { shot: FloorShot; out: FloorBeat; lead: string; scene: string | null } | null = null;

  /** What is offered now. `acts`: the activities of the drawn bodies, in the page's ids. */
  on(acts: readonly FloorActivity[], drawn: (id: string) => boolean, speaking: ReadonlyMap<string, { at: number }>, now: number): FloorOn[] {
    for (const a of acts) {
      const f = a.floor; if (!f || !a.started) continue;
      const members = a.members.filter(drawn), has = f.holders.filter((id) => members.includes(id)), all = f.all.filter((id) => members.includes(id));
      if (members.length < 2 || (!has.length && all.length < 2)) continue;
      const first = has.length ? has : all, was = this.seen.get(a.id);
      const last = members.reduce((t, id) => Math.max(t, speaking.get(id)?.at ?? -Infinity), -Infinity);
      const focus = first.reduce((b, id) => ((speaking.get(id)?.at ?? -Infinity) > (speaking.get(b)?.at ?? -Infinity) ? id : b), was && first.includes(was.on.focus) ? was.on.focus : first[0]!);
      this.seen.set(a.id, { on: { id: a.id, focus, members: [focus, ...members.filter((id) => id !== focus)], performs: !has.length, last }, floor: f, from: was?.from ?? now, at: now });
    }
    const out: FloorOn[] = [];
    for (const [id, s] of this.seen) {
      const age = now - s.at, members = age > 0 ? s.on.members.filter(drawn) : s.on.members;
      if (age > ON.gap + ON.tail || !members.length || (age > ON.gap && s.at - s.from < ON.worth)) { this.seen.delete(id); continue; }
      out.push({ ...s.on, members, focus: members.includes(s.on.focus) ? s.on.focus : members[0]!, ...(age > ON.gap ? { over: true as const } : {}) });
    }
    return out;
  }

  /** The shot for which no place near a face was found (or whose Soul walked off): the planner films it. Where the last one was filmed from, and whom. */
  private plain: FloorShot | null = null; private was: FaceAsk['was'] = null;
  leave(): void { this.shots = null; this.key = null; this.made = null; this.plain = this.was = null; }
  /** What was asked for can be filmed from nowhere: a page of a sign is left out, and whoever has the floor is filmed; a face or a whole is left to the planner. */
  unread(): void { const m = this.made; this.made = null; if (m?.out.sign && 'on' in m.out.sign) this.plain = m.shot; else this.shots?.back(); }
  /** The face, or the few together, a shot asks for; null where the planner films it: several who perform, a crowd, somebody on their way. */
  private ask(shot: FloorShot, lead: string, members: readonly string[], performs: boolean, entities: Entities): FaceAsk | null {
    if (shot === this.plain || performs || shot.on === 'sign') return null;
    const on = (shot.on === 'group' ? [lead, ...members.filter((id) => id !== lead)] : [lead]).map((id) => faceOf(id, entities[id])), first = on[0];
    if (on.length > WHOLE.most || (shot.on === 'group' && on.length < 2) || !first || on.some((b) => !b)) return null;
    const all = on as FaceBody[], x = all.reduce((s, b) => s + b.p[0]!, 0) / all.length, z = all.reduce((s, b) => s + b.p[2]!, 0) / all.length;
    if (all.some((b) => Math.hypot(b.p[0]! - x, b.p[2]! - z) > WHOLE.reach)) return null;
    const others = Object.entries(entities).flatMap(([id, o]) => (o?.p && Math.hypot(o.p[0]! - first.p[0]!, o.p[2]! - first.p[2]!) < 8 ? [{ id, p: [...o.p], yaw: o.yaw ?? 0, sits: sits(o) }] : []));
    return { on: all, others: shot.on === 'group' ? others : others.filter((o) => o.id !== lead), was: this.was, took: (eye) => { this.was = { eye, id: shot.on === 'group' ? '' : lead, p: first.p }; } };
  }

  /** The beat for now of the choice `floor:<activity>`; null when it is over and its end was seen, or the page knows nothing of it. `scene`: the group its focus stands in. */
  beat(choice: ProgrammeChoice, scene: { id: string; members: readonly string[] } | null, talk: Omit<FloorTalk, 'gesture'> & { entities?: Entities }, now: number, lastCutAt: number): FloorBeat | null {
    const entities = talk.entities ?? {};
    const id = choice.key.slice('floor:'.length), s = this.seen.get(id);
    if (!s) return null;
    if (this.key !== choice.key) { this.leave(); this.key = choice.key; this.shots = new FloorShots(); }
    const signs = s.floor.signs, over = now - s.at > ON.gap;
    // (nobody has it just now: it passes on, or it is over, and nothing new is asked until that is known)
    if (this.made && !over && now - s.at > FLOOR.settled) return this.made.out;
    const shot = this.shots!.next(now, { holders: s.floor.holders, all: s.floor.all, members: s.on.members, pages: signs.map((x) => x.page), over }, { ...talk, gesture: (id) => gestures(entities[id]?.activity) }, lastCutAt);
    if (!shot) return null;
    const whole = shot.on === 'group', m = this.made;
    // (the whole keeps whom it was taken on while the turns pass: with no group found it is a picture of one and who is round them)
    const lead = !whole && shot.lead ? shot.lead : m?.shot === shot && s.on.members.includes(m.lead) ? m.lead : choice.focus, at = scene?.members.includes(lead) ? scene.id : null;
    const near = m?.shot === shot && m.out.sign && 'on' in m.out.sign ? m.out.sign.on : null;
    if (near) { if (near.every((b) => { const p = entities[b.id]?.p; return !p || Math.hypot(p[0]! - b.p[0]!, p[2]! - b.p[2]!) < GONE; })) return m!.out; this.plain = shot; }
    else if (m && m.shot === shot && m.scene === at && (whole ? at !== null || m.lead === lead : true)) return m.out;
    const beat: Beat = { kind: whole && at ? 'scene' : !whole && at ? 'member' : 'soul', lead: whole && at ? at : lead, wide: whole, scene: at, why: shot.why, scale: shot.scale, move: 'still', on: whole ? 'group' : shot.why === 'reaction' ? 'listener' : 'speaker',
      ...(m?.shot !== shot ? { fresh: true as const } : {}) };
    const sign = shot.on === 'sign' ? signs[shot.sign] ?? null : this.ask(shot, lead, s.on.members, s.on.performs, entities);
    this.made = { shot, scene: at, lead, out: { beat, sign, of: { lead, souls: sign && 'on' in sign ? sign.on.map((b) => b.id) : [] } } };
    return this.made.out;
  }
}
