// Camera C21 (#5361): Broadcast's side of the planner (`?broadcast=new`). WorldBroadcast and WorldDirector choose what
// to show; this films a choice with the new Follow's planner, beat by beat (broadcast-programme.ts):
// - its own NewFollow (follow-page.ts), so Follow's planner is never touched; every subject is set down `direct` (no
//   opening high wide of Follow's own: in Broadcast every change of subject is a cut);
// - C19's GroupFinder over the drawn bodies: a choice whose members stand together as a group is filmed as a scene
//   (`Group.input`, its high wide on a first visit), one member closer (Follow's own subject for that Soul, with the
//   scene, so the camera keeps its side of the line), and the scene again;
// - the planner's own cuts count in the cut rule; a choice the planner is stuck on for 5 s is rejected.
// It is in the lazy camera chunk: nothing of it loads without the flag.
import { sideOf } from './directors/side.ts';
import type { Pose } from './planner/planner.ts';
import type { SubjectIn, Vec3 } from './planner/subject.ts';
import { GroupFinder, type Group } from './planner/subject-group.ts';
import { NewFollow, groupsIn, nodeFor, type Entity, type PlanFrame } from './follow-page.ts';
import { freshOpening, inView, Programme, Trajectories, type Beat, type ProgrammeChoice } from './broadcast-programme.ts';
import type { Beat as Step, Lens, Scale, Sequences } from './broadcast-sequences.ts';
import { bustInView, Moves, onScreen, want, type MoveIn, type MoveKind, SHARES } from './broadcast-moves.ts';
import { INTERIOR, sizeFor, spanLens } from './interior.ts';
import { Statures } from './stature.ts';
import { stories, type Story } from './broadcast-interest.ts';
import type { Events, EventBody } from './broadcast-events.ts';

/** `souls` (#6883): the Souls the shot films. `scale` (#6509, the sequences only): the scale its beat asked. `move`:
 *  the stage's own move on the planner's pose, else (#6512) the planner's arc or push round a still subject, asked by the
 *  stage and taken this beat. */
export type StageShot = { pose: Pose; beat: Beat | Step; lead: string; move: MoveKind | 'arc' | 'push' | null; souls: string[]; scale?: Scale; /** a wide whose people fill more than a wide's share: it still counts as one */ wide?: true };
/** #6577: a beat that is a move round the story (`move: 'round'`): reported, not planned; the caller films it with the
 *  group tracker (broadcast-tracking.ts), or refuses it (`refuse`). `souls`: the scene's Souls drawn, its focus first. */
export type StageRound = { round: Step; lead: string; souls: string[] };
/** What a body is drawn doing that is no beat (follow-page.ts `PLAIN`): a change to anything else is a Soul acting. */
const PLAIN = /^(idle|stand|walk|jog|run|turn)/;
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
  private turned: { key: string; until: number; from: Vec3[] } | null = null;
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
  constructor(seed: number, sequences?: Sequences) { this.traj = new Trajectories(seed); this.programme = sequences ?? new Programme(seed); this.moves = sequences?.lens() ?? new Moves(); }
  /** #11381: how high the Souls filmed are now. */
  private readonly statures = new Statures();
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
    if (!this.events && !this.loading) this.loading = import('./broadcast-events.ts').then((m) => { this.events = new m.Events(); }, () => {});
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

  /** Broadcast shows something else: the planner lets go, and the next choice starts with no beat to finish. */
  leave(): void {
    if (this.away) return;
    this.away = true; this.follow.release(); this.programme.reset(); this.stuckSince = null; this.beat = null;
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
  /** The beat the lens on screen was set for: one that began with no cut has the lens of the picture before it, so it is no wide. */
  private lensOf: Beat | Step | null = null;
  /** Until when (`now` of `shot`) the picture it came to stands. */
  stays = -Infinity;
  /** How much nearer it stands (a share of the planner's own distance), and since which beat. */
  private near: { beat: Beat | Step; k: number } | null = null;
  /** What that moves the camera by, for whom; and what is left of a change of whom, since when: the middle it is measured from is another then. */
  private nearBy: { of: string; by: Vec3 } | null = null; private nearOff: { by: Vec3; at: number } | null = null;
  /** #11329: whether the picture on screen is covered, or hides one of the Souls it films (Broadcast's look at the drawn scene). */
  spoilt = false;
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
    // #10945: another turn within one group: set down anew, by a cut, from another side
    if (choice.side && this.shownKey !== choice.key && this.turned?.key !== choice.key) {
      this.turned = { key: choice.key, until: now + 1, from: sideOf(eye, [choice.focus, ...choice.members].flatMap((id) => f.entities[id] ? [f.entities[id]!.p] : [])) };
      this.follow.release(); this.programme.reset();
    }
    this.screens = this.screens.filter((x) => x.until > now);
    this.follow.avoiding([...this.screens.filter((x) => x.subject === choice.focus).map((x) => x.eye), ...(this.turned?.key === choice.key && now < this.turned.until ? this.turned.from : [])]);
    // every cut on screen counts in the planner's own limiter too (a start after a change of lead is not counted there)
    if (lastCutAt > this.noted) { this.noted = lastCutAt; this.follow.noteCut(now - lastCutAt); }
    // (#6577: asked again in the same frame, after a move round a story was refused: the frame is not played twice)
    const again = now === this.frameAt; this.frameAt = now;
    const focus = f.entities[choice.focus];
    if (!again) {
      this.follow.advance(f);
      this.t += f.step;
      const seen = groupsIn(this.follow.world, f.entities, f.chunks, f.tick, f.dt, focus?.p ?? null, f.past);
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
    const big = this.groups.filter((x) => x.members.length >= 3 && (!choice.stays || x === g)).map((x) => ({ id: x.id, age: this.t - x.since, cast: x.cast, members: x.members.map((m) => m.id) }));
    // #6509: what the sequences read of the Souls (none for the programme)
    const seq = 'facts' in this.programme ? this.programme : null;
    const talk = seq?.facts(f.entities, group, group ? this.groups.find((x) => x.id === group.id)?.scene.at ?? null : null, choice.focus, now, speaking, prior, mine,
      !!story && this.tellAll !== null && !this.tellAll.some((s) => s.key === story));
    if (seq) { seq.hold = this.arriving; seq.stays = this.stays; }
    const next = () => this.programme.next(now, choice, group, lastCutAt, this.stuckSince === null ? 0 : now - this.stuckSince, drawn, big, talk);
    let b = next();
    if (choice.stays && 'why' in b && b.why === 'spent') b = next(); // (#10945: its group has broken up, its director stays: from its first beat again)
    // (and those it chose together are filmed together as soon as they stand so, not after a first shot of one)
    if (choice.stays && 'kind' in b && b.kind === 'soul' && group && [choice.focus, ...choice.members.filter((id) => id !== choice.focus)].filter((id) => group.members.includes(id)).length > 1) { this.programme.reset(); b = next(); }
    if (!('kind' in b)) { this.leave(); return 'reject'; }
    // (#11216: the lens stands within a shot, so the next picture of a scene stayed with is a cut, made here and shown when the hold lets go)
    // (not for its first, begun again as the group round it is made out)
    const made = b as Beat & { stays?: true; n?: number };
    if (made.stays && made.n! > 0 && this.beat && b !== this.beat && this.shownKey === choice.key) this.follow.release();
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
    const faces = (g: { members: readonly { id: string }[] }, first: string) => g.members.map((m) => m.id).sort((x, y) => +(y === first) - +(x === first)).flatMap((id) => { const o = f.entities[id]; return o?.p && typeof o.yaw === 'number' ? [o.p[0], o.p[2], o.yaw, 1] : []; });
    const talkOf = (id: string) => { const g = this.groups.find((x) => x.members.some((m) => m.id === id)); return g ? { talk: { id: g.id, line: g.scene.line, at: g.scene.at } } : {}; };
    if (b.kind === 'scene') {
      if (scene) { this.follow.asScene(); input = { ...scene.input, direct: true, scene: { ...scene.scene, faces: faces(scene, choice.focus), ...(b.wide ? { wide: true } : {}) } }; }
      else input = null;
    } else {
      const own = this.follow.subject({ ...f, id: b.lead });
      input = own ? { ...own, direct: true, ...(b.kind === 'member' && scene ? { scene: { ...scene.scene, faces: faces(scene, b.lead) } } : talkOf(b.lead)) } : null;
    }
    if (!input) { this.leave(); return null; }
    const how = (id: string) => this.statures.of(id, f.entities[id], this.t);
    let tall = 0; for (const m of input.members) if (f.entities[m.id]) tall = Math.max(tall, how(m.id).head);
    input = { ...input, members: input.members.map((m) => { const s = f.entities[m.id] ? how(m.id) : null; return { ...m, ...(s ? { height: s.head, size: s.size } : tall ? { height: tall, size: Math.max(tall, 1.2) } : {}) }; }) };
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
    const lost = !!on && ((b.kind === 'scene' && input.members.some((m) => !bustInView(on.eye, on.look, on.fov, f.aspect, m.p, f.entities[m.id] ? how(m.id) : undefined)))
      || (!!first && asked?.scale !== 'C' && typeof does === 'string' && WHOLE.test(does) && !onScreen(on.eye, on.look, on.fov, f.aspect, [first[0], first[1] + 0.05, first[2]], 1)));
    // (what goes on is stayed on: the planner cuts a still scene sooner; one Soul's beat is part of its scene's talk)
    const busy = (scene?.members ?? input.members).some((m) => { const a = f.entities[m.id]?.activity; return speaking.has(m.id) || (typeof a === 'string' && (WHOLE.test(a) || TALKS.test(a))); });
    // (a wide of several, or of one who does something, is about people; one of a place, or of a Soul at rest, keeps its size)
    const going = asked?.scale === 'W' && asked.why !== 'place' && (busy || input.members.length > 1);
    if (asked && first) input.first = { p: first, how: how(b.kind === 'scene' ? choice.focus : b.lead), share: SHARES[asked.scale], ...(lost ? { out: true } : {}), ...(busy ? { busy: true } : {}), ...(this.spoilt ? { bad: true } : {}) };
    // #6939: a close is filmed from near (the planner's close shot), not from afar with a narrower lens: asked while
    // its beat runs, and chosen afresh on its first frame
    const close = asked?.scale === 'C' && b.kind !== 'scene';
    if (close) input.close = true;
    if ((b.fresh || opens || close) && b !== this.beat) input.fresh = true;
    else if (souls.length && souls.every((m) => inView(eye, look, f.fov, f.aspect, m.p, how(m.id)))) input.same = true;
    // #6512: the trajectory asked of the planner (a walker's travelling shot, an arc round a still subject), and its answer
    const lead = input.members[0], doing = lead ? f.entities[lead.id]?.activity : null;
    const ask = this.traj.ask(b, asked, input, this.follow.planner.last, typeof doing === 'string' && WALKING.test(doing), eye, now, prior, this.follow.space);
    if (ask) input.prefer = ask;
    let out = this.follow.plan({ ...f, id: b.lead }, input, eye, look);
    if (this.arriving && out.cut) out = { ...out, cut: false };
    this.traj.answer(this.follow.planner.preferred);
    // (#10945: a picture from near shows a face, or all of them are shown instead)
    if (choice.stays && seq && close && (b !== this.beat || out.cut) && first && !faced(out.eye, first, f.entities[b.lead]!.yaw)) { seq.faceless(); return this.shot(choice, f, eye, look, now, lastCutAt, route, speaking, prior, mine, story); }
    this.beat = b; this.shownKey = choice.key;
    // (#6510: a close of the sequences, or their closing wide; on the programme, a member filmed closer)
    if ('scale' in b ? b.scale === 'C' || b.why === 'closing' : b.kind === 'member') this.closedKey = choice.key;
    // #5765: the Souls of the shot, and whether its Soul started speaking or acting this frame
    // (#6509: the Soul the scale is measured on first: a scene's focus, as the rundown records it)
    const ids = b.kind === 'scene' ? input.members.map((m) => m.id).sort((x, y) => +(y === choice.focus) - +(x === choice.focus)) : [b.lead];
    const at = ids.map((id) => f.entities[id]?.p).filter((p): p is readonly number[] => !!p), as = ids.filter((id) => !!f.entities[id]?.p).map(how);
    // #11164: a place in a room taken because somebody sat down right by the lens shows that Soul too, while both
    // fit: until the next cut, for the lens stands till then, so a close asked meanwhile is a medium of the two
    const near = this.follow.interior.beside; this.follow.interior.beside = null;
    if (out.cut || b.kind === 'scene' || this.with?.lead !== b.lead) {
      const id = near && b.kind !== 'scene' ? Object.keys(f.entities).find((x) => x !== b.lead && Math.hypot(f.entities[x]!.p[0] - near[0], f.entities[x]!.p[1] - near[1], f.entities[x]!.p[2] - near[2]) < 0.3) : undefined;
      this.with = id ? { id, lead: b.lead } : null;
    }
    const other = this.with ? f.entities[this.with.id]?.p : null;
    let aimed = out;
    if (!other || !at.length || spanLens(out.eye, [...at, other] as unknown as Vec3[], f.aspect) > INTERIOR.direct.fov) this.with = null;
    else {
      at.push(other); as.push(how(this.with!.id));
      // (a wide keeps the look it is given)
      aimed = { ...out, look: [(at[0][0] + other[0]) / 2, out.look[1], (at[0][2] + other[2]) / 2] };
    }
    const act = f.entities[b.lead]?.activity, acting = typeof act === 'string' && !PLAIN.test(act), talking = speaking.has(b.lead);
    const cue = b.kind !== 'scene' && this.cueLead === b.lead && ((acting && !this.wasActing) || (talking && !this.wasSpeaking));
    this.cueLead = b.kind === 'scene' ? null : b.lead; this.wasActing = acting; this.wasSpeaking = talking;
    // (a camera in a room, whatever the planner calls its shot: a hall is also filmed by the ordinary ones)
    const most = out.shot.startsWith('room') || this.follow.world.space.map.roomAt(out.eye[0], out.eye[1], out.eye[2]) !== 0 ? INTERIOR.direct.fov : Infinity;
    const given: MoveIn = { t: now, pose: aimed, aspect: f.aspect, beat: b, kind: b.kind, wide: b.wide, souls: at, how: as, cue, want: want(prior), shown: f.shown, ...(looks ? { on: looks } : {}), ...(this.arriving ? { still: true } : {}), nearer: this.follow.planner.nearer, ...(most < Infinity ? { most, tall: sizeFor(at.length) } : {}), ...(asked ? { ask: { scale: this.with && asked.scale === 'C' ? 'M' : asked.scale, move: asked.move === 'round' ? 'pull-out' : asked.move, ...(going ? { least: SHARES.going } : {}) } } : {}) };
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
    this.planned = out; if (out.cut || m.cut) this.lensOf = b;
    // (#6939: an asked scale holds its lens and look after its move ends: without one the page fell back to the
    // planner's own lens, and no close measured C)
    this.moved = m.move || asked ? { ...out, eye: m.eye, look: m.look, fov: m.fov, ...(m.cut ? { cut: true } : {}) } : out;
    if (!asked && this.moved.fov > most) this.moved = { ...this.moved, fov: most };
    // #6883: the Souls the shot films (a scene: its group's members, the choice's focus first), for the rundown
    const shows = b.kind === 'scene' ? ids.filter((id) => !!f.entities[id]).sort((x, y) => +(y === choice.focus) - +(x === choice.focus)) : [b.lead];
    return { pose: this.moved, beat: b, lead: b.kind === 'scene' ? choice.focus : b.lead, move: m.move ?? this.traj.took, souls: shows, ...(asked ? { scale: asked.scale } : {}), ...(going && this.lensOf === b ? { wide: true as const } : {}) };
  }
}

/** Whether a camera at `eye` sees the face of who stands at `p`: from no farther round than 75°. */
const faced = (eye: readonly number[], p: readonly number[], yaw: number | undefined) => { const x = eye[0] - p[0], z = eye[2] - p[2]; return yaw === undefined || x * Math.cos(yaw) + z * Math.sin(yaw) >= .259 * Math.hypot(x, z); };
const same = (a: readonly number[], b: readonly number[]) => a[0] === b[0] && a[1] === b[1] && a[2] === b[2];

/** #6509: the sequences' programme (unless `?shots=timetable`), loaded apart: the camera chunk stays as it was. */
export const sequences = async (seed: number): Promise<Sequences> => new (await import('./broadcast-sequences.ts')).Sequences(seed);
