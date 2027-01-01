// Camera C21 (#5361): Broadcast's side of the planner (`?broadcast=new`). WorldBroadcast and WorldDirector choose what
// to show; this films a choice with the new Follow's planner, beat by beat (broadcast-programme.ts):
// - its own NewFollow (follow-page.ts), so Follow's planner is never touched; every subject is set down `direct` (no
//   opening high wide of Follow's own: in Broadcast every change of subject is a cut);
// - C19's GroupFinder over the drawn bodies: a choice whose members stand together as a group is filmed as a scene
//   (`Group.input`, its high wide on a first visit), one member closer (Follow's own subject for that Soul, with the
//   scene, so the camera keeps its side of the line), and the scene again;
// - the planner's own cuts count in the cut rule; a choice the planner is stuck on for 5 s is rejected.
// It is in the lazy camera chunk: nothing of it loads without the flag.
import type { Pose } from './planner/planner.ts';
import type { SubjectIn, Vec3 } from './planner/subject.ts';
import type { FloorPage, FloorActivity, FloorOn } from './floor-page.ts';
import type { ActivityFloor } from './world-facts.ts';
import { GroupFinder, type Group } from './planner/subject-group.ts';
import { NewFollow, entityFor, groupsIn, nodeFor, type Entity, type PlanFrame } from './follow-page.ts';
import { freshOpening, inView, Programme, Trajectories, type Beat, type ProgrammeChoice } from './broadcast-programme.ts';
import type { Beat as Step, Lens, Scale, Sequences } from './broadcast-sequences.ts';
import { bustInView, Moves, onScreen, want, type MoveIn, type MoveKind, SHARES } from './broadcast-moves.ts';
import { INTERIOR, sizeFor, spanLens } from './interior-numbers.ts';
import { stories, type Story } from './broadcast-interest.ts';
import type { Events, EventBody } from './broadcast-events.ts';
import { loadAlone } from '../start/quietly.ts';
import { errorText } from '../start/retry-import.ts';

/** `souls` (#6883): the Souls the shot films. `scale` (#6509, the sequences only): the scale its beat asked. `move`:
 *  the stage's own move on the planner's pose, else (#6512) the planner's arc or push round a still subject, asked by the
 *  stage and taken this beat. */
export type StageShot = { pose: Pose; beat: Beat | Step; lead: string; move: MoveKind | 'arc' | 'push' | null; souls: string[]; scale?: Scale; /** a wide whose people fill more than a wide's share: it still counts as one */ wide?: true;
  /** #10938: a face that shows something new (a hall's screen): the caller finds the place it is read from in the drawn scene (`pose` is none), or refuses it (`unread`). */ sign?: ActivityFloor['signs'][number] };
/** #6577: a beat that is a move round the story (`move: 'round'`): reported, not planned; the caller films it with the
 *  group tracker (broadcast-tracking.ts), or refuses it (`refuse`). `souls`: the scene's Souls drawn, its focus first. */
export type StageRound = { round: Step; lead: string; souls: string[] };
/** What a body is drawn doing that is no beat (follow-page.ts `PLAIN`): a change to anything else is a Soul acting. */
const PLAIN = /^(idle|stand|walk|jog|run|turn)/;
/** #10938: how high the head of one who sits, and of one who stands, reaches (m). */
const SITS = 1.35, STANDS = 1.8;
/** #10938: the planner finds no place for a floor's picture for so long (s): the choice is given up. */
const STUCK = 4;
/** The activity of one asleep on the ground (people/asleep-pose.ts), and how much lower than one who stands it is measured (m). */
const ASLEEP = 'sleep', HUDDLED = .6;
/** #11216: acts of the whole body: a picture wider than a close shows the feet too. */
const WHOLE = /^(mars:|clip:)*(dance|jump|stretch|yoga|pushups|situps|pull-ups|dips|lift-weights|play-)/;
/** Told or listened to: a talk goes on. */
const TALKS = /^(talk|tell|listen)/;
/** #6510: what a walking body is drawn doing. */
const WALKING = /^(mars:)?(walk|jog|run|stroll)/;
/** Which kinds of beat the planner films (WorldBroadcast's ROUTE): a Soul's (`soul`) and a scene's (`scene`, its
 *  member beats too). A kind sent back films on the old path. */
export type StageRoute = (kind: 'soul' | 'scene') => boolean;

export class BroadcastStage {
  readonly follow = new NewFollow();
  private readonly finder = new GroupFinder();
  private readonly programme: Programme | Sequences;
  /** The finder's steady clock (seconds of frames shown), and the groups of the last update. */
  private t = 0; private groups: Group[] = [];
  /** The last cut of Broadcast's one clock already told to the planner (wall seconds), and since when the planner has
   *  been stuck (null: not stuck). */
  private noted = -Infinity; private stuckSince: number | null = null;
  /** Off the planner (a town view, a ride, the old path, nothing): the next shot starts afresh. */
  private away = true;
  /** The beat on screen, for the cut log. */
  beat: Beat | Step | null = null;
  /** #5765: the pans and gentle zooms on top of the planner's pose; the planner's own last pose (it is handed back
   *  its own view, not the moved one) and the one shown; the lead, and whether it was acting or speaking last frame. */
  private readonly moves: Moves;
  private planned: Pose | null = null; private moved: Pose | null = null;
  private cueLead: string | null = null; private wasActing = false; private wasSpeaking = false;
  /** #6577: the last beat was a move round the story: the next planned beat starts from the planner's own last view. */
  private rounded = false;
  /** The frame (the caller's `now`) last played. */
  private frameAt = NaN;
  /** #6512: the trajectories asked of the planner, beat by beat. */
  private readonly traj: Trajectories;

  /** `sequences` (#6509, unless `?shots=timetable`): a choice is covered by sequences of scales and moves
   *  (broadcast-sequences.ts), not the programme's timetable. */
  constructor(seed: number, sequences?: Sequences) { this.traj = new Trajectories(seed); this.programme = sequences ?? new Programme(seed); this.moves = sequences?.lens() ?? new Moves(); this.follow.indoors((it) => { it.sides = sequences?.sides ?? null; it.plans.lately = sequences?.places ?? null; }); }
  /** #6507: the choice the last beat filmed. */
  private shownKey: string | null = null;
  /** #6510: the choice whose close beat was filmed (a close, or the closing wide), while it stays on screen. */
  private closedKey: string | null = null;
  /** #11164: the Soul shown with the lead (`Interior.beside`). */
  private with: { id: string; lead: string } | null = null;
  /** #6510: whether the choice `key` on screen has had its close beat. */
  closedOn(key: string): boolean { return this.closedKey === key && this.shownKey === key; }

  /** #6506: the last call's stories (null before the first). */
  private told: Story[] | null = null;
  /** #6506: what Souls are doing together now (broadcast-interest.ts), from the published activities `groupsIn` reads
   *  and the drawn bodies; called at the director's rate, filming or not. No planning, no rays. In the past (#5365) the
   *  published activities are the present's: no story from them, only what is drawn. */
  stories(entities: Record<string, Entity | undefined>, tick: number, dt: number, speaking: ReadonlyMap<string, { at: number }>, now: number, past = false): Story[] {
    const w = this.follow.world, g = groupsIn(w, entities, [], tick, dt, null, past);
    this.told = stories({ activities: g.activities ?? [], bodies: g.bodies, speaking, now, before: this.told });
    // #6510: a Soul and a thing (tier 2), a thing alone (tier 4), from what the world says changed; none in the past
    const since = this.changed; this.changed = w.facts.version;
    // (the events load on the first call, with `?director=stories`: they are in a chunk of their own)
    if (!this.events && !this.loading) this.loading = loadAlone(() => import('./broadcast-events.ts')).then((m) => { this.events = new m.Events(); }, (e: unknown) => { console.warn(`Broadcast: what happens in the world did not load (${errorText(e)}); it is not shown first`); });
    if (past || since === null || !this.events) return this.tellAll = this.told;
    const bodies: EventBody[] = g.bodies.map((b) => {
      const node = nodeFor(w, b.id), r = node ? w.facts.of(node)?.reserved ?? null : null, act = entities[b.id]?.activity;
      return { id: b.id, p: b.p, walking: typeof act === 'string' && WALKING.test(act), reserved: r ? { id: r.id, p: r.pose?.p ?? null } : null };
    });
    return this.tellAll = [...this.told, ...this.events.update({ changes: w.facts.changesSince(since), bodies, now })];
  }
  /** #6510: the eventful Souls, and the facts' version at the last call (null before the first: what is there then is
   *  no change). */
  private events: Events | null = null;
  private loading: Promise<void> | null = null;
  private changed: number | null = null;
  /** Every story of the last call, of each tier. */
  private tellAll: Story[] | null = null;

  /** #10938: the activities somebody has the floor of, for the director (none in the past: the world's facts are the present's). */
  floors(entities: Record<string, Entity | undefined>, speaking: ReadonlyMap<string, { at: number }>, now: number, past = false): FloorOn[] {
    if (past) return [];
    const facts = this.follow.world.facts, has = facts.withFloor(), drawn = (node: string) => entityFor(entities, node) ?? [];
    if (!this.floor) { if (has.some((id) => facts.floor(id)?.started)) void this.floorPart(); return []; }
    const acts = has.map((id): FloorActivity => { const f = facts.floor(id); return { id, started: !!f?.started, members: f?.members.flatMap((m) => drawn(m.body)) ?? [], floor: f && { ...f, holders: f.holders.flatMap(drawn), all: f.all.flatMap(drawn) } }; });
    return this.floor.on(acts, (id) => !!entities[id], speaking, now);
  }
  /** The pictures of a floor are in a chunk of their own, loaded when Broadcast is on and somebody gathers for the first time; until then such a gathering is filmed like any other. */
  floorPart(): Promise<void> {
    return this.floorLoading ??= loadAlone(() => import('./floor-page.ts')).then((m) => { this.floorMade = m; this.floor = new m.FloorPage(); }, (e: unknown) => { console.warn(`Broadcast: the pictures of who has the floor did not load (${errorText(e)}); a gathering is filmed without them`); });
  }
  private floorLoading: Promise<void> | null = null; private floorMade: typeof import('./floor-page.ts') | null = null; private floor: FloorPage | null = null;
  /** Where a sign is read from (floor-sign.ts); null: from nowhere. */
  signPose(...a: Parameters<typeof import('./floor-page.ts').signPose>) { return this.floorMade?.signPose(...a) ?? null; }
  /** The last picture was a sign's: the next one of the planner is a cut. */
  private signed = false;
  unread(): void { this.floor?.unread(); }

  /** Broadcast shows something else: the planner lets go, and the next choice starts with no beat to finish. */
  leave(): void {
    if (this.away) return;
    this.away = true; this.floor?.leave(); this.signed = false; this.follow.release(); this.programme.reset(); this.stuckSince = null; this.beat = null;
    this.moves.reset(); this.planned = this.moved = this.near = this.nearBy = this.nearOff = null; this.cueLead = null; this.shownKey = null; this.with = null; this.rounded = false; this.stays = -Infinity; this.traj.reset();
  }

  /** #6577: the move round the story showed its first frame (its beat runs from now); or there is none clear (the
   *  establish is the planner's wide, from the next frame). */
  begun(now: number): void { if ('begun' in this.programme) this.programme.begun(now); }
  refuse(): void { if ('refuse' in this.programme) this.programme.refuse(); }
  /** #7980: the shot on screen, seen from `eye`, is covered near the lens (broadcast-empty.ts `cover`): its place, and the
   *  planner's own place for it, are given up; the planner films the same subject from another. */
  screened(eye: Vec3): void { if (this.away) return; this.follow.screened(eye); if (this.planned) this.follow.screened(this.planned.eye); }
  /** #11377: the scene is filmed while the camera is still on its way to it (camera/first-move.ts): its beat waits, and the
   *  planner's cuts are nobody's, so the lens on screen (`f.shown`) stays. */
  arriving: false | 'choosing' | 'going' = false;
  private met = 0;
  /** Until when (`now` of `shot`) the picture it came to stands. */
  stays = -Infinity;
  /** How much nearer it stands (a share of the planner's own distance), and since which beat. */
  private near: { beat: Beat | Step; k: number } | null = null;
  /** What that moves the camera by, for whom; and what is left of a change of whom, since when: the middle it is measured from is another then. */
  private nearBy: { of: string; by: Vec3 } | null = null; private nearOff: { by: Vec3; at: number } | null = null;
  /** #11329: whether the picture on screen is covered, or hides one of the Souls it films (Broadcast's look at the drawn scene). */
  spoilt = false;
  /** #12140: a ride is filmed on a path of its own; its places go into the same memory. `ago`: since when none was filmed from about there (s); `goes`: the same shot as a picture ago. */
  rode(eye: Vec3, look: Vec3, lead: readonly number[], now: number, goes: boolean): void { const p = 'facts' in this.programme ? this.programme.places : null; p?.at(now, {}, lead, () => false).stood(eye, look, goes); }
  ago(eye: Vec3, now: number): number { return ('facts' in this.programme ? this.programme.places?.ago(eye, now) : null) ?? Infinity; }
  /** #7991: the places a shot of a subject was left from for a reason about the camera's place (broadcast-empty.ts
   *  `cover`, `near`, `hidden`, `wall`), each until its time (wall seconds). They outlive a leave: the next time the
   *  subject is chosen the planner films it from another place, or rejects it and the director takes another. */
  private screens: { subject: string; eye: Vec3; until: number }[] = [];
  screen(subject: string, eye: Vec3, until: number): void { this.screens.push({ subject, eye: [eye[0], eye[1], eye[2]], until }); if (this.screens.length > 32) this.screens.shift(); }

  /** Whether the planner filmed the last frame (false after `leave`). */
  get filming(): boolean { return !this.away; }

  /** This frame's shot of `choice` from the camera at `eye`/`look`; 'reject' when the planner cannot film it; null
   *  when the planner does not film it this frame (its lead is not drawn, or its kind goes the old way). `lastCutAt`:
   *  Broadcast's one cut clock, the last cut on screen whatever path made it (wall seconds). `speaking`: the bodies
   *  speaking now, and when each line began (#5765: a Soul who starts is pushed in on; #6509: the close goes to the
   *  newest line). `prior`: the last two shots on screen. `mine` (#6508): the viewer's own Souls. `story`: the key of
   *  the story the choice films (#6506), when it has one: a story no longer told is over. `f.shown`: the lens on screen. */
  shot(choice: ProgrammeChoice, f: PlanFrame & { shown?: number }, eye: Vec3, look: Vec3, now: number, lastCutAt: number, route: StageRoute, speaking: ReadonlyMap<string, number> = new Map(),
    prior: readonly { move: string; scale: string | null }[] = [], mine?: ReadonlySet<string>, story?: string): StageShot | StageRound | 'reject' | null {
    // #5765: the planner is handed its own last view, not the one a pan or zoom made of it (#6577: nor the one a move
    // round a story made)
    const looks: Vec3 | null = f.shown && !this.arriving ? [look[0], look[1], look[2]] : null; // (#11377: on its way there, the picture on screen is another one)
    if (this.planned && this.moved && ((same(eye, this.moved.eye) && same(look, this.moved.look)) || this.rounded)) { eye = this.planned.eye; look = this.planned.look; }
    if (this.away) { this.follow.release(); this.programme.reset(); this.away = false; }
    this.screens = this.screens.filter((x) => x.until > now);
    const who = f.entities[choice.focus]?.p, places = 'facts' in this.programme ? this.programme.places : null, open = (p: readonly number[]) => this.follow.world.space.map.roomAt(p[0], p[1], p[2]) === 0;
    // (#12125: in the open, the places it was filmed from a short while ago too; in a room the search for a place knows them; with no other place to choose they count again)
    this.follow.avoiding([...this.screens.filter((x) => x.subject === choice.focus).map((x) => x.eye)], places && who && this.stuckSince === null && open([who[0], who[1] + 1, who[2]]) ? places.left(who, eye, now) : []);
    // every cut on screen counts in the planner's own limiter too (a start after a change of lead is not counted there)
    if (lastCutAt > this.noted) { this.noted = lastCutAt; this.follow.noteCut(now - lastCutAt); }
    // (#6577: asked again in the same frame, after a move round a story was refused: the frame is not played twice)
    const again = now === this.frameAt; this.frameAt = now;
    const focus = f.entities[choice.focus];
    if (!again) {
      this.follow.advance(f);
      this.t += f.step;
      const seen = groupsIn(this.follow.world, f.entities, f.chunks, f.tick, f.dt, focus?.p ?? null, f.past);
      // (#10938: those of a talk or a table are together by their links, which the finder does not read)
      const at = choice.key.startsWith('floor:') ? choice.key.slice(6) : null, known = at ? this.follow.world.facts.floor(at) : null;
      if (at && known && !f.past && !seen.activities?.some((x) => x.id === at)) seen.activities = [...seen.activities ?? [], { id: at, name: null, started: true, members: known.members.flatMap((m) => { const body = entityFor(f.entities, m.body); return body ? [{ body, role: m.role }] : []; }) }];
      // (#11377: whoever stands together as a page opens has for a while: the finder, which waits seconds to be sure, is told so within three pictures)
      if (this.arriving === 'choosing' && this.met < 9) for (let i = 0; i < 3; i++, this.met++) this.finder.update(this.t += 0.7, 0.7, seen);
      this.groups = this.finder.update(this.t, f.step, seen);
    }
    const g = [choice.focus, ...choice.members].map((id) => this.finder.of(id)).find((x) => !!x) ?? null;
    // (#11377: those the camera is on its way to are together from the start: it arrives at all of them)
    const group = g ? { id: g.id, age: this.arriving ? Infinity : this.t - g.since, cast: g.cast, members: g.members.map((m) => m.id) } : null;
    const pose = this.follow.pose;
    this.stuckSince = pose?.reason === 'stuck' ? this.stuckSince ?? now : null;
    const drawn = (id: string) => !!f.entities[id] || this.groups.some((x) => x.id === id);
    // #5708: the groups of three or more Souls, filmed whole now and then whatever the choice
    const big = this.groups.filter((x) => x.members.length >= 3).map((x) => ({ id: x.id, age: this.t - x.since, cast: x.cast, members: x.members.map((m) => m.id) }));
    // #6509: what the sequences read of the Souls (none for the programme)
    const seq = 'facts' in this.programme ? this.programme : null;
    const talk = seq?.facts(f.entities, group, group ? this.groups.find((x) => x.id === group.id)?.scene.at ?? null : null, choice.focus, now, speaking, prior, mine,
      !!story && this.tellAll !== null && !this.tellAll.some((s) => s.key === story));
    if (seq) { seq.hold = this.arriving; seq.stays = this.stays; }
    // #10938: an activity whose facts say who has the floor is covered by them (floor-shots.ts), not by the timetable
    const held = choice.key.startsWith('floor:') ? (this.floor?.beat(choice, group, { speaking, acting: talk?.acting ?? new Map(), gesture: (id) => !!this.floorMade?.gestures(f.entities[id]?.activity) }, now, lastCutAt) ?? null) : undefined;
    if (held?.sign) {
      if (this.beat !== held.beat) { this.follow.release(); this.moves.reset(); this.planned = this.moved = this.near = this.nearBy = this.nearOff = null; this.rounded = false; }
      this.signed = true; this.beat = held.beat; this.shownKey = choice.key;
      return { sign: held.sign, pose: { eye, look, fov: f.fov, cut: false, shot: 'sign', reason: 'wait', high: false }, beat: held.beat, lead: held.beat.lead, move: null, souls: [held.beat.lead] };
    }
    const stuck = this.stuckSince !== null && now - this.stuckSince >= STUCK;
    const b = held !== undefined ? held === null || stuck ? { why: 'stuck' as const } : held.beat : this.programme.next(now, choice, group, lastCutAt, this.stuckSince === null ? 0 : now - this.stuckSince, drawn, big, talk);
    if (!('kind' in b)) { this.leave(); return 'reject'; }
    if (!route(b.kind === 'soul' ? 'soul' : 'scene')) { this.leave(); return null; }
    const scene = b.scene ? this.groups.find((x) => x.id === b.scene) ?? null : null;
    if ('move' in b && b.move === 'round' && scene) {
      // #6577: the tracker films it; the planner is not asked
      this.beat = b; this.shownKey = choice.key; this.rounded = true;
      const ids = scene.members.map((m) => m.id).filter((id) => !!f.entities[id]).sort((x, y) => +(y === choice.focus) - +(x === choice.focus));
      return { round: b as Step, lead: choice.focus, souls: ids };
    }
    this.rounded = false;
    let input: SubjectIn | null;
    // (#10938, #12126: of one who has the floor, that one's face is looked for, not the most faces: the speaker was filmed from behind)
    const told = (g: { members: readonly { id: string }[] }, first: string) => g.members.map((m) => m.id).sort((x, y) => +(y === first) - +(x === first)).flatMap((id) => { const o = f.entities[id]; return o?.p && typeof o.yaw === 'number' ? [o] : []; });
    const faces = (g: { members: readonly { id: string }[] }, first: string) => told(g, first).flatMap((o) => [o.p[0], o.p[2], o.yaw as number, 1]);
    const tops = (g: { members: readonly { id: string }[] }, first: string) => told(g, first).map((o) => o.p[1] + ((typeof o.activity === 'string' && /^(sit|rest)/.test(o.activity)) || o.state?.baseActivity === 'sit' ? SITS : STANDS));
    if (b.kind === 'scene') {
      if (scene) { this.follow.asScene(); input = { ...scene.input, direct: true, scene: { ...scene.scene, faces: faces(scene, choice.focus), ...(b.wide ? { wide: true } : {}) } }; }
      else input = null;
    } else {
      const own = this.follow.subject({ ...f, id: b.lead });
      input = own ? { ...own, direct: true, ...(b.kind === 'member' && scene ? { scene: { ...scene.scene, faces: held ? faces(scene, b.lead).map((x, i) => (i > 3 && i % 4 === 3 ? 0 : x)) : faces(scene, b.lead), ...(held ? { tops: tops(scene, b.lead) } : {}) } } : {}) } : null;
    }
    if (!input) { this.leave(); return null; }
    // no jump cuts: when every Soul of the subject is in the picture already, a new lead is cut to only for a clear
    // change of framing (planner.ts `same`)
    // (#5708: a fresh beat, made because the framing was held too long, is a cut to a clearly different one: on its
    // first frame only)
    const souls = input.members.filter((m) => !!f.entities[m.id]);
    const asked = 'scale' in b ? b as Step : null;
    const opens = asked ? seq!.opens(this.beat && 'scale' in this.beat ? this.beat : null, asked, choice, this.shownKey) : freshOpening(this.beat, b, choice, this.shownKey);
    // (#11377: stood nearer than the planner's place, its lens is the one that shows as much from there)
    if (this.moved) input.lens = this.near ? 2 * Math.atan(Math.tan(this.moved.fov * Math.PI / 360) * this.near.k) * 180 / Math.PI : this.moved.fov;
    const first = f.entities[b.kind === 'scene' ? choice.focus : b.lead]?.p;
    // (a beat that began with no cut: a member of the scene the lens on screen was not chosen for, or the feet of one who
    // moves with the whole body)
    const on = this.moved, does = f.entities[b.kind === 'scene' ? choice.focus : b.lead]?.activity;
    const lost = !!on && ((b.kind === 'scene' && input.members.some((m) => !bustInView(on.eye, on.look, on.fov, f.aspect, m.p)))
      || (!!first && asked?.scale !== 'C' && typeof does === 'string' && WHOLE.test(does) && !onScreen(on.eye, on.look, on.fov, f.aspect, [first[0], first[1] + 0.05, first[2]], 1)));
    // (what goes on is stayed on: the planner cuts a still scene sooner; one Soul's beat is part of its scene's talk)
    if (first) seq?.places?.at(now, f.entities, first, (id) => id === choice.focus || id === b.lead || speaking.has(id), f.nearby);
    const busy = (scene?.members ?? input.members).some((m) => { const a = f.entities[m.id]?.activity; return speaking.has(m.id) || (typeof a === 'string' && (WHOLE.test(a) || TALKS.test(a))); });
    // (a wide of several, or of one who does something, is about people; one of a place, or of a Soul at rest, keeps its size)
    const going = asked?.scale === 'W' && asked.why !== 'place' && (busy || input.members.length > 1);
    if (asked && first) input.first = { p: first, share: SHARES[asked.scale], ...(lost ? { out: true } : {}), ...(busy ? { busy: true } : {}), ...(this.spoilt ? { bad: true } : {}) };
    // #6939: a close is filmed from near (the planner's close shot), not from afar with a narrower lens: asked while
    // its beat runs, and chosen afresh on its first frame
    const close = asked?.scale === 'C' && b.kind !== 'scene';
    if (close) input.close = true;
    if ((b.fresh || opens || close || this.signed) && b !== this.beat) input.fresh = true;
    // (#10938: a floor's next picture is a cut: left to the planner's calm it lapsed, and the face of one stood while the turns passed on)
    if (input.fresh) { if (held && b.fresh) input.cut = true; }
    else if (souls.length && souls.every((m) => inView(eye, look, f.fov, f.aspect, m.p))) input.same = true;
    // #6512: the trajectory asked of the planner (a walker's travelling shot, an arc round a still subject), and its answer
    const lead = input.members[0], doing = lead ? f.entities[lead.id]?.activity : null;
    const ask = this.traj.ask(b, asked, input, this.follow.planner.last, typeof doing === 'string' && WALKING.test(doing), eye, now, prior, this.follow.space);
    if (ask) input.prefer = ask;
    let out = this.follow.plan({ ...f, id: b.lead }, input, eye, look);
    if (this.arriving && out.cut) out = { ...out, cut: false };
    if (this.signed) { this.signed = false; out = { ...out, cut: true }; }
    this.traj.answer(this.follow.planner.preferred);
    this.beat = b; this.shownKey = choice.key;
    // (#6510: a close of the sequences, or their closing wide; on the programme, a member filmed closer)
    if ('scale' in b ? b.scale === 'C' || b.why === 'closing' : b.kind === 'member') this.closedKey = choice.key;
    // #5765: the Souls of the shot, and whether its Soul started speaking or acting this frame
    // (#6509: the Soul the scale is measured on first: a scene's focus, as the rundown records it)
    const ids = b.kind === 'scene' ? input.members.map((m) => m.id).sort((x, y) => +(y === choice.focus) - +(x === choice.focus)) : [b.lead];
    // (#11868: one asleep on the ground sits there with its head on its knees: what is measured from the ground of one who stands lies so much lower)
    const at = ids.flatMap((id) => { const e = f.entities[id]; return e?.p ? [e.activity === ASLEEP ? [e.p[0], e.p[1] - HUDDLED, e.p[2]] : e.p] : []; });
    // #11164: a place in a room taken because somebody sat down right by the lens shows that Soul too, while both
    // fit: until the next cut, for the lens stands till then, so a close asked meanwhile is a medium of the two
    const rooms = this.follow.interior, near = rooms?.beside; if (rooms) rooms.beside = null;
    if (out.cut || b.kind === 'scene' || this.with?.lead !== b.lead) {
      const id = near && b.kind !== 'scene' ? Object.keys(f.entities).find((x) => x !== b.lead && Math.hypot(f.entities[x]!.p[0] - near[0], f.entities[x]!.p[1] - near[1], f.entities[x]!.p[2] - near[2]) < 0.3) : undefined;
      this.with = id ? { id, lead: b.lead } : null;
    }
    const other = this.with ? f.entities[this.with.id]?.p : null;
    let aimed = out;
    if (!other || !at.length || spanLens(out.eye, [...at, other] as unknown as Vec3[], f.aspect) > INTERIOR.direct.fov) this.with = null;
    else {
      at.push(other);
      // (a wide keeps the look it is given)
      aimed = { ...out, look: [(at[0][0] + other[0]) / 2, out.look[1], (at[0][2] + other[2]) / 2] };
    }
    const act = f.entities[b.lead]?.activity, acting = typeof act === 'string' && !PLAIN.test(act), talking = speaking.has(b.lead);
    const cue = b.kind !== 'scene' && this.cueLead === b.lead && ((acting && !this.wasActing) || (talking && !this.wasSpeaking));
    this.cueLead = b.kind === 'scene' ? null : b.lead; this.wasActing = acting; this.wasSpeaking = talking;
    // (a camera in a room, whatever the planner calls its shot: a hall is also filmed by the ordinary ones)
    const most = out.shot.startsWith('room') || this.follow.world.space.map.roomAt(out.eye[0], out.eye[1], out.eye[2]) !== 0 ? INTERIOR.direct.fov : Infinity;
    const given: MoveIn = { t: now, pose: aimed, aspect: f.aspect, beat: b, kind: b.kind, wide: b.wide, souls: at, cue, want: want(prior), shown: f.shown, ...(looks ? { on: looks } : {}), ...(this.arriving ? { still: true } : {}), nearer: this.follow.planner.nearer, ...(most < Infinity ? { most, ...(f.aspect < 1 ? { several: INTERIOR.direct.upright } : {}), tall: sizeFor(at.length) } : {}), ...(asked ? { ask: { scale: this.with && asked.scale === 'C' ? 'M' : asked.scale, move: asked.move === 'round' ? 'pull-out' : asked.move, ...(going ? { least: SHARES.going } : {}) } } : {}) };
    // #11377: the lens on screen stays, so a scene that would have had a narrower one is filmed from nearer, until the next cut
    if (this.arriving && this.near?.beat !== b && at.length && given.ask && 'nearer' in this.moves) this.near = { beat: b, k: (this.moves as Lens).nearer(given, given.ask) };
    else if (out.cut) this.near = null;
    if (this.near) {
      const e = aimed.eye, to = at.length ? (this.moves as Lens).stand(given, this.near.k) : e, by: Vec3 = [to[0] - e[0], to[1] - e[1], to[2] - e[2]], of = [...souls.map((m) => m.id), this.with?.id ?? ''].join(), was = this.nearBy;
      const left = (): number => { const x = this.nearOff ? Math.min(1, (now - this.nearOff.at) / 1.5) : 1; return 1 - x * x * (3 - 2 * x); };
      if (was && was.of !== of) { const w = left(), o = this.nearOff?.by ?? by; this.nearOff = { at: now, by: [0, 1, 2].map((i) => was.by[i]! + (w ? o[i]! * w : 0) - by[i]!) as unknown as Vec3 }; }
      this.nearBy = { of, by }; const w = left(), o = this.nearOff?.by;
      given.pose = { ...aimed, eye: o && w ? [to[0] + o[0] * w, to[1] + o[1] * w, to[2] + o[2] * w] : to };
    } else this.nearBy = this.nearOff = null;
    const m = this.moves.apply(given);
    this.planned = out;
    // (#6939: an asked scale holds its lens and look after its move ends: without one the page fell back to the
    // planner's own lens, and no close measured C)
    this.moved = m.move || asked ? { ...out, eye: m.eye, look: m.look, fov: m.fov, ...(m.cut ? { cut: true } : {}) } : out;
    if (!asked && this.moved.fov > most) this.moved = { ...this.moved, fov: most };
    seq?.places?.stood(this.moved.eye, this.moved.look);
    // #6883: the Souls the shot films (a scene: its group's members, the choice's focus first), for the rundown
    const shows = b.kind === 'scene' ? ids.filter((id) => !!f.entities[id]).sort((x, y) => +(y === choice.focus) - +(x === choice.focus)) : [b.lead];
    return { pose: this.moved, beat: b, lead: b.kind === 'scene' ? choice.focus : b.lead, move: m.move ?? this.traj.took, souls: shows, ...(asked ? { scale: asked.scale } : {}), ...(going ? { wide: true as const } : {}) };
  }
}

const same = (a: readonly number[], b: readonly number[]) => a[0] === b[0] && a[1] === b[1] && a[2] === b[2];

/** #6509: the sequences' programme (unless `?shots=timetable`), loaded apart: the camera chunk stays as it was. */
export const sequences = async (seed: number): Promise<Sequences> => {
  const [s, u] = await Promise.all([loadAlone(() => import('./broadcast-sequences.ts')), loadAlone(() => import('./used-places.ts'))]), made = new s.Sequences(seed); made.places = new u.UsedPlaces(); made.sides = new u.OtherSides(); return made;
};
