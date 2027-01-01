// #10938: the floor of an activity on the page (floor.ts says who has it, floor-shots.ts which picture, when). This puts both in the page's own
// ids: what the director is offered (`FloorOn`: one choice an activity, its focus who has it), and what the stage films of it (`FloorBeat`).
// An activity that ends, or whose floor everybody left, is offered for a while longer: its last picture is the whole.
import { FloorShots, FLOOR, type FloorShot, type FloorTalk } from './floor-shots.ts';
import type { ActivityFloor, WorldFacts } from './world-facts.ts';
import type { Entity } from './follow-page.ts';
import type { GroupIn } from './planner/subject-group.ts';
import type { Beat } from './broadcast-sequences.ts';
import type { ProgrammeChoice } from './broadcast-programme.ts';

// (the page loads all of a floor's pictures as one chunk: broadcast-page.ts `floorPart`)
export { signPose } from './floor-sign.ts';

/** An activity somebody has the floor of, or that several perform. `members`: those drawn, who has it first; `last`: the newest line of a member (s). */
export type FloorOn = { id: string; focus: string; members: string[]; performs: boolean; last: number; over?: true };
/** What the stage films now; `sign`: the face to show, filmed by the caller (broadcast-page.ts `StageSign`). */
export type FloorBeat = { beat: Beat; sign: ActivityFloor['signs'][number] | null };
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
const SITS = 1.35, STANDS = 1.8;
/** What the planner reads of a group while `first` has the floor: that one's face alone counts (with everybody's the speaker was filmed from behind, #12126), and how high each head is. */
export function facing(members: readonly { id: string }[], first: string, entities: Record<string, Entity | undefined>): { faces: number[]; tops: number[] } {
  const all = members.map((m) => m.id).sort((x, y) => +(y === first) - +(x === first)).flatMap((id) => { const o = entities[id]; return o?.p && typeof o.yaw === 'number' ? [o] : []; });
  return { faces: all.flatMap((o, i) => [o.p[0]!, o.p[2]!, o.yaw!, i ? 0 : 1]),
    tops: all.map((o) => o.p[1]! + ((typeof o.activity === 'string' && /^(sit|rest)/.test(o.activity)) || o.state?.baseActivity === 'sit' ? SITS : STANDS)) };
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

  leave(): void { this.shots = null; this.key = null; this.made = null; }
  /** The sign asked for can be read from nowhere: this page of it is left out, whoever has the floor is filmed. */
  unread(): void { this.made = null; this.shots?.back(); }

  /** The beat for now of the choice `floor:<activity>`; null when it is over and its end was seen, or the page knows nothing of it. `scene`: the group its focus stands in. */
  beat(choice: ProgrammeChoice, scene: { id: string; members: readonly string[] } | null, talk: FloorTalk, now: number, lastCutAt: number): FloorBeat | null {
    const id = choice.key.slice('floor:'.length), s = this.seen.get(id);
    if (!s) return null;
    if (this.key !== choice.key) { this.leave(); this.key = choice.key; this.shots = new FloorShots(); }
    const signs = s.floor.signs, over = now - s.at > ON.gap;
    // (nobody has it just now: it passes on, or it is over, and nothing new is asked until that is known)
    if (this.made && !over && now - s.at > FLOOR.settled) return this.made.out;
    const shot = this.shots!.next(now, { holders: s.floor.holders, all: s.floor.all, members: s.on.members, pages: signs.map((x) => x.page), over }, talk, lastCutAt);
    if (!shot) return null;
    const whole = shot.on === 'group', m = this.made;
    // (the whole keeps whom it was taken on while the turns pass: with no group found it is a picture of one and who is round them)
    const lead = !whole && shot.lead ? shot.lead : m?.shot === shot && s.on.members.includes(m.lead) ? m.lead : choice.focus, at = scene?.members.includes(lead) ? scene.id : null;
    if (m && m.shot === shot && m.scene === at && (whole ? at !== null || m.lead === lead : true)) return m.out;
    const beat: Beat = { kind: whole && at ? 'scene' : !whole && at ? 'member' : 'soul', lead: whole && at ? at : lead, wide: whole, scene: at, why: shot.why, scale: shot.scale, move: 'still', on: whole ? 'group' : shot.why === 'reaction' ? 'listener' : 'speaker',
      ...(m?.shot !== shot ? { fresh: true as const } : {}) };
    this.made = { shot, scene: at, lead, out: { beat, sign: shot.on === 'sign' ? signs[shot.sign] ?? null : null } };
    return this.made.out;
  }
}
