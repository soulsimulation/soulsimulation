// #10946: Broadcast while its scenes are channels: what goes on, told to the page's line; the scene the viewer stays on, as the
// director's choice; its calm picture (scene-hold.ts), its plain view, and a ride's other sides. A piece of its own (scenes.ts),
// loaded once the line is due: until then Broadcast is as it was. It reads and turns Broadcast's own state (`b`), as one with it.
import { softTurn } from './soft-turn.ts';
import type * as THREE from 'three';
import type { CameraPose } from '../../../../packages/camera/src/shots.ts';
import type { SampledEntity } from '../replay/take/replay.ts';
import type { Entity } from '../things/catalog/types.ts';
import { speakingNow } from '../speech/dialogue-speaking.ts';
import { liftHorizon } from './broadcast-horizon.ts';
import type { inFrame, WorldBroadcast } from './WorldBroadcast.ts';
import type { activityScore, candidates, DirectorInput, SubjectChoice } from './WorldDirector.ts';
import { besides, goingRound, HOLD, otherSide, RIDE_ANEW, SceneHold, type HeldView, type RideSide } from './scene-hold.ts';
import { channels, groupScenes, SceneBook, type Scene } from './scene-channels.ts';
import { OneScene, type Followed, type Part } from './one-scene.ts';
import { setSceneOnAir, subtitlesOnAir } from '../speech/subtitles.ts';
import { distinctNames, sceneName, SceneReader } from './scene-names.ts';
import { buildNodes } from '../v2-engine/creator-build.ts';
import { entityOf } from '../v2-engine/bridge.ts';
import type { NodeRec } from '../v2-engine/source/source.ts';
import type { RoomPlans, Vantage } from './interior.ts';

/** #10946: how often the scenes are worked out (s) while the page shows their line, and while the viewer stays on one; how
 *  long the picture may hold before the scene stayed on is shown plainly, and how long it is shown so. */
const SCENES_EVERY = 1, STAYING_EVERY = .5, STAY_WAIT = .6, PLAIN_HOLD = HOLD.quiet, PLAIN_TRIES = 2, TURN = 10, SETTLED = 4, OPENING = 8, ELSEWHERE = 20, LEVEL = 1.8, ANGLE = 23, ANGLE_WAIT = 2, FAST = 3.5, SLOWER = 2.5, WAY_WAIT = 2.5, SLOW = 2;
/** In a room: how often the picture is judged (s; `SLOW` on a page that does not keep time), how long it may be worse before
 *  another place is looked for, and the lens (degrees tall), from the closest to the widest. */
const JUDGED = 1, WORSE = 3, LENS = [30, 62] as const;
/** The camera of a room stands, and turns after its people: from so far off its middle (m), with this spring (1/s: no jerk at its
 *  start or its end), until they are in the middle again. Who only shifts about does not move it. It looks a little ahead of who walks
 *  (`LEAD`, s), and its lens leaves them so much room to each side (m): a phone's picture is narrow. */
const TURNS = .4, SPRING = 3, LEAD = 1 / 3, ROOM = .7;
/** A search for a place takes so long of one picture at most (ms, and the step it is at): the picture on screen stands meanwhile. */
const PER_PICTURE = 6;
/** What a back is worth (a face 2, a cheek 1.3) in a search begun because the picture shows nothing but backs: one face, the rest hidden, is better. */
const BACK = .3;
/** While a place shows only some of them, a better one is looked for so often (s), if none of them walks. */
const PARTLY = HOLD.least;
/** Who stands takes less of the picture's height than this: small. */
const SMALL = .5;
/** The lines of sight the indoor camera's own search gets of one step: one look at the first of them (`INTERIOR.direct.lead`). */
export const LOOK = 24;
/** A scene's row while only the number of scenes is shown. */
const bare = (s: Scene) => ({ id: s.id, name: '', detail: '', mine: false, idle: s.rank === 2, ended: false, members: s.members });

/** What Broadcast hands over of itself and its director: imported here, both would leave the page's first file for one that
 *  every piece shares. */
export type Handed = { activityScore: typeof activityScore; candidates: typeof candidates; inFrame: typeof inFrame; maxHold: number; fov: number };

type V3 = readonly [number, number, number];
/** One picture for a whole stair: how high a floor is taken to be and how far from the middle of the way it stands at most and at least (m), how long a climb it looks for and stays on after it (s), how much of the way is to be seen, and how long until the next is looked for (s). */
const STAIR = { rise: 3, far: 8, near: 2.5, most: 9, after: 1.5, seen: .65, again: 4 };
const off = (a: V3, b: V3) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const at3 = (a: V3, b: V3, k: number): [number, number, number] => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
const tall = (s: SampledEntity) => s.activity === 'sit' ? 1.35 : 1.75, headOf = (s: SampledEntity): [number, number, number] => [s.p[0], s.p[1] + tall(s) * .92, s.p[2]];
/** Whether two pictures are not one that moved on: another place, or another way it looks (from 8 degrees on), or another lens. */
const differs = (a: CameraPose, b: CameraPose) => { const way = (v: CameraPose) => { const d = [0, 1, 2].map(i => (v.target as V3)[i] - (v.position as V3)[i]), l = Math.hypot(...d) || 1; return d.map(x => x / l) as unknown as V3; }; return off(a.position as V3, b.position as V3) > .3 || off(way(a), way(b)) > .14 || Math.abs(a.fov - b.fov) > 5; };
/** How far somebody turns to a place: 1 into it, 0 side on, -1 their back. */
const turned = (s: SampledEntity, p: V3) => { const dx = p[0] - s.p[0], dz = p[2] - s.p[2]; return (dx * Math.cos(s.yaw) + dz * Math.sin(s.yaw)) / Math.max(.01, Math.hypot(dx, dz)); };
/** The lens (degrees tall) that holds these heads whole from `p`, looking at `to`. */
const holds = (p: V3, to: V3, heads: readonly V3[], aspect: number) => {
  const way = Math.atan2(to[2] - p[2], to[0] - p[0]), tilt = Math.atan2(to[1] - p[1], Math.hypot(to[0] - p[0], to[2] - p[2]));
  return 2 * 180 / Math.PI * Math.max(...heads.map(h => { const d = Math.max(.3, Math.hypot(h[0] - p[0], h[2] - p[2])), a = Math.atan2(h[2] - p[2], h[0] - p[0]) - way, round = Math.min(1.4, Math.abs(Math.atan2(Math.sin(a), Math.cos(a))));
    return Math.max(Math.atan((Math.tan(round) + .4 / d) / aspect), Math.abs(Math.atan2(h[1] - p[1], d) - tilt) + Math.atan(.35 / d)); }));
};
/** The camera's place in a room: since when, who was there and whom it is of, how many it showed and what it was worth then; when it was last judged, since when it is worse. `turn`: where it looked and where its people's middle was when it was chosen, and how fast it turns now (m/s; null: it stands); `was`, `goes`: where that middle was a picture ago and how fast it goes, evened out. */
type Place = { room: number; pose: CameraPose; turn: { look: V3; middle: V3; v: V3 | null; was: V3; goes: V3 }; since: number; who: string; of: string[]; seen: number; worth: number; judged: number; listed: number; badAt: number | null; /** When a better one was last looked for because it shows only some of them. */ all: number };
type Judged = { seen: number; worth: number };
type Found = { pose: CameraPose; of: string[]; seen: number; worth: number } | null;
/** A search under way: in which room, for whom, and what the place on screen was worth when it began. */
type Search = { room: number; ids: string[]; is: Judged; partly: boolean; steps: Generator<undefined, Found> };
/** The indoor camera's choice (camera/interior.ts); `bodyView`: the one for several people at once. */
type Rooms = Pick<RoomPlans, 'map' | 'look' | 'corner' | 'insideView' | 'nearView' | 'of' | 'bodyView' | 'spent' | 'most'>;

export class SceneStay {
  private readonly b: WorldBroadcast; private readonly of: Handed;
  constructor(b: WorldBroadcast, of: Handed) { this.b = b; this.of = of; }
  /** #10946: the scenes going on (scene-channels.ts) and how they are named; the one the viewer stays on: whom the camera is
   *  on and since when, until when it is shown plainly (`plain`: nothing the planner offered could be filmed), and from where. */
  readonly book = new SceneBook();
  readonly reader = new SceneReader(entityOf);
  /** #10946: the calm hold of its shots (scene-hold.ts); whose framing it last saw, and whether the picture was its own. */
  readonly hold = new SceneHold(); holdOn = ['', '']; steadied = false;
  /** What is to be looked at on the drawn scene: whether the filmed Soul's head is seen from where the camera stands, and a way
   *  for the camera, some places at a time. It is looked at in Broadcast's own check of the picture (`look`), four times a
   *  second and in its one query: a query of the hold's own would go over the bounds of the whole town once more. */
  sight: { of: string; eye: V3; head: V3; seen: boolean; /** Where Broadcast's own view would stand, and whether it shows them (null: not looked yet, since `asked`), seen from `from`. */ other: V3; shows: boolean | null; from: V3; asked: number } | null = null; path: { places: readonly V3[]; next: number; since: number; free: boolean | null } | null = null;
  /** The hold's own look on a page that does not keep time: when it last looked, and listed the scene. */
  slowAt = -Infinity; private slowPage = -Infinity; slowListed = -Infinity;
  /** Whether Broadcast followed one by itself at the last look. */
  private alone = false;
  scenesAt = -Infinity;
  /** Where the scene on screen is, or the last one was. */
  private place: V3 | null = null;
  staying: { /** The picture of somebody on a stair, until when, and from when another may be looked for. */ climb: { pose: CameraPose; id: string; until: number; cut: boolean } | null; climbed: number; /** Since when the camera is on this scene. */ from: number; /** Until when it is of one who spoke beside what goes on (s). */ aside: number; /** Until when its opening picture is a wide one (s): it began somewhere else. */ opens: number; /** Broadcast's own choice (one-scene.ts), not the viewer's: the planner cuts as it does for any scene. */ auto: boolean; id: string; focus: string; since: number; plain: number; tried: number; view: CameraPose | null;
    /** Since when it is shown plainly; the planner's own shot came soon after; how long each of its Souls was the one shown, s. */
    plainAt: number; settled: boolean; /** When a plain view was last looked for; another one is wanted; since when it is bad. */ sought: number; again: boolean; badAt: number | null; room: Place | null; search: Search | null; /** No place in their room: asked again then. */ roomless: number; seen: Map<string, number>; /** When the planner was last asked for another framing of them. */ anew: number;
    /** The Soul shown, where it was a frame ago, and how fast it goes, m/s. */ went?: { id: string; p: number[]; v: number; fast: boolean } } | null = null;
  /** The page shows the line; and another scene is asked for than the one that is on. */
  get wanted(): boolean { return channels.wanted; }
  get turned(): boolean { return channels.wanted && channels.on !== this.chosen; }
  /** The scene the viewer stays on, as the camera has it; and whether he does. */
  private get chosen(): string | null { return this.staying && !this.staying.auto ? this.staying.id.slice(6) : null; }
  get viewers(): boolean { return this.turned || this.chosen !== null; }
  /** The scene Broadcast follows by itself. */
  readonly one = new OneScene();
  /** Broadcast begins anew. (Whether the line is shown now or not: in Follow it is not, and what was stayed on is over all the same.) */
  reset(): void { this.staying = null; this.hold.reset(); this.holdOn = ['', '']; this.steadied = false; this.sight = this.path = null; this.book.clear(); this.scenesAt = -Infinity; this.one.reset(); this.did.clear(); setSceneOnAir(null); if (channels.wanted) channels.automatic(); }
  /** No picture of Broadcast's own scene was found for so long (EMPTY.give): it is given up, and its people are left alone for a while. */
  giveUp(now: number): void {
    const on = this.staying; if (!on?.auto) return;
    this.one.giveUp(this.book.get(this.one.on)?.members ?? [on.focus], now); this.staying = null; this.onAir(null); this.scenesAt = -Infinity; this.b.stage?.leave(); this.b.blank = null; this.b.lastPick = -Infinity;
  }
  /** Nobody is there. */
  nobody(now: number): void { this.one.end(now, 'gone'); setSceneOnAir(null); channels.hear(this.book.on(now).length ? this.rows(now) : [], null); this.staying = null; }
  /** Whether the plain view is due a try before the planner's; whether the planner is asked for another framing of the same
   *  people (their shot has stood its longest); whether the picture has waited long enough, and is a plain view now. */
  plainly(now: number): boolean { return !!this.staying && now - this.staying.plainAt >= PLAIN_TRIES; }
  /** Broadcast's own scene may last, a picture of it not: after ANGLE s without a cut another place is asked of the planner, and where it has none ANGLE_WAIT s on
   *  the plain view is from elsewhere. */
  angleDue(now: number): boolean {
    const on = this.staying; if (!on?.auto) return false;
    const old = now - Math.max(this.b.cutClock, on.from); if (old < ANGLE || now - on.anew < ANGLE_WAIT) return false;
    if (old >= ANGLE + ANGLE_WAIT && !on.climb) { on.plain = now + PLAIN_HOLD; on.plainAt = -Infinity; on.tried = 0; if (on.view) on.again = true; on.sought = -Infinity; }
    on.anew = now; return true;
  }
  stoodLong(now: number): boolean { const on = this.staying; if (!on || on.auto || this.hold.age(now) < HOLD.long || now - on.anew < HOLD.quiet) return false; on.anew = now; return true; }
  waited(seconds: number, now: number): boolean { const on = this.staying; if (!on || seconds < STAY_WAIT) return false; on.plain = now + PLAIN_HOLD; on.plainAt = now; return true; }
  /** The picture on its way to the screen: while the viewer stays, its shots last longer and change calmly (a ride's shot is one
   *  long one already); null: as Broadcast has it. */
  picture(pose: CameraPose | null, held: boolean, planned: boolean, cut: boolean, frame: Record<string, SampledEntity>, aspect: number, now: number, dt: number): CameraPose | null {
    const b = this.b;
    // (a ride that starts has its own place and lens: the picture jumps there)
    const starts = !!this.staying && !!pose && !!b.onScreen && b.framing?.path === 'ride' && b.rundownHeld()?.path !== 'ride' && differs(b.onScreen, pose);
    if (!this.staying || this.staying.auto || b.framing?.path === 'ride') { if ((this.steadied || starts) && b.framing && !held) b.framing = { ...b.framing, cut: true }; this.hold.reset(); this.steadied = false; this.sight = this.path = null; return null; }
    // (in a room the place is the hold's own already)
    if (this.staying.room) { this.hold.reset(); this.steadied = false; this.sight = this.path = null; return null; }
    return pose && b.framing ? this.calmly(pose, cut, planned, frame, aspect, now, dt) : null;
  }
  /** Nothing stands between a place and somebody's head. */
  private open(p: V3, head: V3): boolean { return this.b.rendered.reach(p, head) >= off(p, head) - .6; }
  /** Looks at what the hold asked for. Called inside a query of the drawn scene (Broadcast's own, on a page that keeps time). */
  look(places = 3): void {
    const r = this.b.rendered, s = this.sight, w = this.path;
    if (!this.staying || !s) return;
    s.seen = this.open(s.eye, s.head); s.shows = off(s.eye, s.other) < .1 ? s.seen : this.open(s.other, s.head); s.from = s.other;
    for (let n = 0; n < places && w && w.free === null; n++) {
      const p = w.places[w.next], q = w.places[w.next - 1];
      if (!r.clear(p, .35) || !this.open(p, s.head) || q && r.reach(q, p) < off(q, p) - .05) w.free = false; else if (++w.next >= w.places.length) w.free = true;
    }
  }
  /** On a page that does not keep time Broadcast's check casts no ray. The camera that stands still has to know whether it is
   *  hidden: it looks by itself, once a second, and lists the scene every 5 s, on a picture of its own. (Never on a ride.) */
  slowly(roots: readonly THREE.Object3D[], now: number): void {
    this.slowPage = now;
    if (!this.staying || !this.sight || now - this.slowAt < SLOW && now >= this.slowAt) return;
    if (now - this.slowListed >= 5 || now < this.slowListed) { this.b.rendered.prepare(roots); this.slowListed = now; return; }
    this.slowAt = now; this.b.rendered.drawn(() => this.look(9));
  }
  /** The picture shows nobody, or the one it is about is hidden: first the planner's own view, then the plain one, then a plain
   *  one from another side. */
  unseen(now: number): void {
    const on = this.staying; if (!on || on.room || on.search) return;
    const s = this.sight, plain = now < on.plain;
    on.badAt = null;
    // (they are up, or down: whatever shows them there)
    if (on.climb) { on.climb = null; on.climbed = now + STAIR.again; on.view = null; this.b.stage?.leave(); return; }
    if (plain) { on.plain = now + PLAIN_HOLD; on.again = true; return; }
    this.hold.lose(); this.b.blank = null;
    // (the camera stands on a view of its own, and the planner's is another that shows them)
    if (this.steadied && s?.shows && off(s.eye, s.other) > .5 && !this.coveredFrom(s.other, s.of)) return;
    on.plain = now + PLAIN_HOLD; on.plainAt = -Infinity; on.tried = 0; on.view = null; this.b.stage?.leave();
  }
  /** Somebody else stands between a place and this one's head. */
  private coveredFrom(p: V3, id: string): boolean { const f = this.frame, me = f[id] && headOf(f[id]); return !!me && this.b.people.some(x => x !== id && f[x] && besides(headOf(f[x]), p, me) < .25); }
  /** Who of them spoke last, while their line is up. */
  private speaker(of: readonly string[]): string | undefined { const line = (x: string) => this.b.speaking.get(x) ?? -Infinity; return of.filter(x => line(x) > -Infinity).sort((a, b) => line(b) - line(a))[0]; }
  private frame: Record<string, SampledEntity> = {};
  /** #10946: the scenes going on, told to the page's line at most once a second (twice while staying); and the scene the
   *  viewer stays on as the director's choice, or null. */
  scenes(input: DirectorInput, frame: Record<string, SampledEntity>, records: Record<string, Entity>, tick: number, dt: number, past: boolean, /** Broadcast may follow one by itself (not behind a world's opening). */ alone = false): SubjectChoice | null {
    this.frame = frame;
    const now = input.now, viewer = channels.on, came = viewer !== this.chosen; if (viewer !== null || !alone) this.one.end(now, 'viewer'); const asked = viewer ?? this.one.on;
    this.noticed(input);
    // (as Broadcast begins to follow one it is found at once: no other picture flashes by before it)
    const begins = alone && !this.alone; this.alone = alone;
    if (begins || now - this.scenesAt >= (asked ? STAYING_EVERY : SCENES_EVERY) || now < this.scenesAt) {
      this.scenesAt = now;
      const started = performance.now(), at = (id: string) => frame[id]?.p, nodes = buildNodes() as ReadonlyMap<string, NodeRec> | null;
      // (the director's own candidates of a moment ago; what Souls do together from the world's published activities)
      const together = nodes && !past ? this.reader.activities(input.bodies.map(b => b.id), nodes, started) : [];
      const groups = groupScenes(this.of.activityScore, this.b.picker.offered ?? this.of.candidates(input), input.bodies, together, this.book.get(asked)?.members);
      let said: ReturnType<SceneStay['said']> | null = null;
      const read = (members: readonly string[], g: { core: number }) => {
        const lines = members.flatMap(id => (said ??= this.said()).get(id) ?? []);
        const facts = this.reader.facts(members, { nodes, at: id => frame[id], mine: id => this.b.mine.has(id), core: g.core, spoke: id => said!.get(id)?.private === false, // (one alone "speaks" while a line of theirs is just heard; several talk as long as the director says so)
          talk: lines.some(l => !l.private && (members.length > 1 || l.ago < 8)), private: lines.some(l => l.private), past, now: started });
        return { facts, name: sceneName(facts) };
      };
      // (while Broadcast chooses and nobody looks at the list, only the number is shown: the names wait until they are needed)
      const named = channels.detailed, live = this.book.update(groups, now, at, named ? read : null, asked, !channels.open, this.mostSeen()), on = this.book.get(asked), lead = this.b.subject;
      const names = () => { for (const s of live) this.book.tell(s, read(s.members, s), now); return this.rows(now, live); };
      channels.hear(named ? this.rows(now, live) : live.map(bare), live.find(s => lead !== null && s.members.includes(lead))?.id ?? null, on && !live.includes(on) ? this.book.joined(on, now)?.id ?? null : null, named ? null : names);
      if (viewer === null && alone) this.follow(live, input, tick, dt);
      const cost = ((globalThis as unknown as { __soulsScenesCost?: number[] }).__soulsScenesCost ??= []); cost.push(performance.now() - started); if (cost.length > 600) cost.shift();
    }
    // (a scene that ends gives automatic the camera while this runs)
    const id = channels.on ?? this.one.on, auto = channels.on === null, scene = this.book.get(id);
    if (!id || !scene) { this.staying = null; this.onAir(null); return null; }
    const here = scene.members.filter(m => frame[m]);
    let on = this.staying?.id === 'scene:' + id && this.staying.auto === auto ? this.staying : null;
    if (!on) {
      // a press (or the scene its people joined): the picture goes there at once, whatever was cut to a moment ago
      if (came && !auto) { this.b.stage?.leave(); this.b.cutClock = -Infinity; this.b.blank = null; this.b.refused = null; this.b.round = null; this.b.tracker.reset(); }
      on = this.staying = { climb: null, climbed: -Infinity, from: now, auto, id: 'scene:' + id, focus: auto && this.b.subject !== null && here.includes(this.b.subject) ? this.b.subject : here.includes(scene.lead) ? scene.lead : here[0] ?? scene.lead, since: now, plain: -Infinity, tried: 0, view: null, plainAt: -Infinity, settled: false, sought: -Infinity, again: false, badAt: null, room: null, search: null, roomless: -Infinity, seen: new Map(), anew: -Infinity, aside: -Infinity,
        opens: auto && !(this.place ? off(this.place, scene.place as V3) < ELSEWHERE : this.b.subject !== null && here.includes(this.b.subject)) ? now + OPENING : -Infinity };
    }
    this.place = [...scene.place] as unknown as V3;
    this.onAir(here, auto && this.one.leaving);
    // (nobody of it is here any more: the last picture stays while the line counts down)
    if (!here.length) return this.b.choice?.kind === 'subjects' && (auto || this.b.choice.key === on.id) ? this.b.choice : null;
    if (!here.includes(on.focus)) { on.focus = here[0]; on.since = now; }
    // (Souls the planner films one at a time take turns, as long as the director holds one)
    // (by itself Broadcast goes to who speaks or does something, not to one after another)
    else if (auto && !this.one.leaving) { const to = this.leader(here, on.focus, now); if (to !== on.focus && this.b.lastBeat?.kind !== 'scene' && this.b.lastBeat?.kind !== 'member' && now - on.since >= TURN && now - this.b.cutClock >= SETTLED) { on.focus = to; on.since = now; } }
    else if (!on.room && here.length > 1 && this.b.lastBeat?.kind === 'soul' && now - on.since >= this.of.maxHold) { on.focus = here[(here.indexOf(on.focus) + 1) % here.length]; on.since = now; }
    const c = scene.choice, at = frame[on.focus]!.p, level = (m: string) => !auto || Math.abs(frame[m]!.p[1] - at[1]) < LEVEL,
      // (who is on another floor is in no picture with them: a middle between two floors shows nobody)
      members = [on.focus, ...here.filter(m => m !== on.focus && level(m)).sort((a, b) => auto ? this.last(b) - this.last(a) : 0)].slice(0, 6);
    return { kind: 'subjects', key: on.id, label: c.label, score: c.score, focus: on.focus, members, phase: c.phase, twoShot: c.twoShot && members.length === 2, tier: 1, why: 'stay', ...(auto ? { followed: true as const, ...(now < on.opens ? { opens: true as const } : {}), ...(this.one.leaving ? { leaving: true as const } : {}) } : {}) };
  }
  /** When each Soul last did something, and last began a line: what makes a scene eventful (one-scene.ts). Asked four times a second. */
  private readonly did = new Map<string, number>(); private said1 = new Map<string, number>();
  private last(id: string): number { return Math.max(this.did.get(id) ?? -Infinity, this.said1.get(id) ?? -Infinity); }
  private noticed(input: DirectorInput): void {
    for (const b of input.bodies) if (b.riding || b.carries || b.acts || this.of.activityScore(b.activity).score >= 4) this.did.set(b.id, input.now);
    for (const [id, s] of input.speaking) this.said1.set(id, s.at);
    if (this.did.size + this.said1.size > 400) { const here = new Set(input.bodies.map(b => b.id)); for (const m of [this.did, this.said1]) for (const id of m.keys()) if (!here.has(id)) m.delete(id); }
  }
  /** Whom a picture of one of them is of: who speaks, else who did something last. */
  private leader(here: readonly string[], on: string, now: number): string {
    const speaks = this.speaker(here); if (speaks) return speaks;
    return now - this.last(on) < 12 ? on : [...here].sort((a, b) => this.last(b) - this.last(a))[0]!;
  }
  /** Who of the scene speaks beside those who do something together (`of`), while nobody of these does: the picture is theirs for a turn. */
  beside(of: readonly string[], here: readonly string[], now: number): string | null {
    const on = this.staying; if (!on) return null;
    const who = this.speaker(here);
    if (who && !of.includes(who) && !of.some(m => this.b.speaking.has(m)) && now >= on.aside && now - this.b.cutClock >= SETTLED) { on.focus = who; on.since = now; on.aside = now + TURN; }
    // (nor is a picture that has just come left because the turn is over)
    if (now >= on.aside && now - this.b.cutClock >= SETTLED) on.aside = -Infinity;
    return on.aside > -Infinity && here.includes(on.focus) ? on.focus : null;
  }
  /** Broadcast's own scene, asked as often as the scenes are worked out. */
  private follow(live: readonly Scene[], input: DirectorInput, tick: number, dt: number): void {
    const { now } = input, one = this.one, bodies = new Map(input.bodies.map(b => [b.id, b])), was = one.on, old = this.book.get(was);
    if (old && !live.includes(old)) { const to = this.book.joined(old, now); if (to) one.becomes(to.id); }
    // (from what the viewer stayed on it goes to somebody else, if there is anybody)
    const left = this.book.get(this.chosen); if (left) one.saw(left.members, now); if (was === null && this.b.subject) one.saw([this.b.subject], now);
    const people = (id: string): Part | null => { const b = bodies.get(id); if (!b) return null; const l = this.of.activityScore(b.activity).label;
      return { awake: !input.asleep?.has(id) && !/sleeping|swimming/.test(l) && !b.inWater, did: this.did.get(id) ?? -Infinity, said: this.said1.get(id) ?? -Infinity, walks: l === 'walking', p: b.p }; };
    const of = () => this.book.get(one.on)?.members ?? [];
    one.pick(live, people, now, since => now - this.b.cutClock < SETTLED || of().some(id => (input.saying?.get(id) ?? Infinity) <= since) || !!subtitlesOnAir()?.speaking.some(l => l.from <= tick - (now - since) / dt), was === null && !left ? this.b.subject : null);
    (globalThis as unknown as { __soulsScenes?: readonly Followed[] }).__soulsScenes = one.log;
  }
  /** Tells the subtitles whose words belong to the picture. */
  private onAir(here: readonly string[] | null, leaving = false): void {
    const hints = this.b.hints?.(); setSceneOnAir(here && hints ? { id: this.staying!.id, leaving, has: soul => { const id = hints.soulEntity(soul); return !!id && here.includes(id); } } : null);
  }
  /** #10946: the picture while the viewer stays: the shot on screen for its time, then what Broadcast shows by then. */
  calmly(view: CameraPose, cut: boolean, planned: boolean, frame: Record<string, SampledEntity>, aspect: number, now: number, dt: number): CameraPose | null {
    const on = this.staying!, choice = this.b.choice, was = this.b.rundownHeld(), asked = this.b.framing!, fresh = this.holdOn[0] !== on.id;
    if (choice?.kind !== 'subjects' || choice.key !== on.id) return null;
    const settled = on.settled; if (fresh || settled) this.hold.reset();
    on.settled = false;
    // (whoever of the shot on screen is still in the scene; nobody: the view is lost)
    const shown = fresh || !was || was.key !== on.id ? asked : was, there = shown.souls.filter(x => frame[x] && choice.members.includes(x)), first = there[0] ?? choice.focus, e = frame[first];
    if (!e) return null;
    if (!there.length) this.hold.lose();
    // (how fast they go, evened out over half a second)
    const went = on.went, v = went?.id === first && dt > 0 ? went.v + (Math.min(40, Math.hypot(e.p[0] - went.p[0], e.p[2] - went.p[2]) / dt) - went.v) * Math.min(1, dt / .5) : 0, fast = v > (went?.fast ? SLOWER : FAST); on.went = { id: first, p: [...e.p], v, fast };
    on.seen.set(first, (on.seen.get(first) ?? 0) + dt);
    const head = headOf(e);
    const heads = () => this.b.people.flatMap(x => frame[x] ? [headOf(frame[x])] : []), speaker = this.speaker(there), about = speaker ?? first;
    const covered = (v: HeldView) => this.coveredFrom(v.position, about), kept = this.sight?.of === first ? this.sight : null;
    // (while one of them speaks it is that one's face; else whoever's)
    const faces = (v: HeldView) => Math.max(...(speaker ? [speaker] : there.length ? there : [first]).map(x => turned(frame[x], v.position)));
    // (the planner's place is another than the one looked at: not known, till it is looked at; on a page that never looks, not for ever)
    const place = view.position as V3, known = !!kept && kept.shows !== null && off(kept.from, place) < .7, asked0 = kept && kept.shows === null ? kept.asked : now;
    const sight = this.sight = { of: first, eye: place, head, seen: kept?.seen ?? true, other: place, shows: known ? kept!.shows : now - asked0 >= WAY_WAIT ? true : null, from: known ? kept!.from : place, asked: asked0 };
    const out = this.hold.step({ now, dt, view: { position: view.position, target: planned ? view.target : liftHorizon(view.position, view.target), fov: view.fov } as HeldView, change: cut ? 'cut' : asked.id !== this.holdOn[1] ? 'framing' : null,
      at: [e.p[0], e.p[1] + tall(e) * .6, e.p[2]], walks: /^(walk|jog|run)/.test(e.activity ?? ''), fast, quiet: choice.phase === 'idle' && !choice.members.some(x => now - (this.b.speaking.get(x) ?? -Infinity) < 20),
      sees: v => { sight.eye = v.position; return this.of.inFrame(v as unknown as CameraPose, aspect, head) && sight.seen; }, blind: sight.shows === null ? null : !sight.shows,
      covered, faces,
      // (and nothing between one place and the next, a thin wall say, and nobody's head)
      way: path => {
        const all = heads(), w = this.path, last = path.length - 1;
        if (!path.every((p, i) => !i || all.every(h => besides(h, path[i - 1], p) >= .6))) { this.path = null; return false; }
        // (the same way while its ends stay within half a metre; never looked at, on a page that has no scene to look at: none)
        const same = w && now - w.since < WAY_WAIT * 2 && off(path[0], w.places[0]) < .5 && off(path[last], w.places[last]) < .5;
        if (same && w.free !== null) { this.path = null; return w.free; }
        if (w && now - w.since >= WAY_WAIT && now - w.since < WAY_WAIT * 2) { this.path = null; return false; }
        if (!same) this.path = { places: path, next: 0, since: w && now - w.since < WAY_WAIT ? w.since : now, free: null };
        return null; } });
    this.holdOn = [on.id, asked.id]; this.steadied = out.own; if (!out.own) { this.path = null; sight.eye = view.position; }
    // (nobody to be seen, the one it is about hidden by another body, or the one who speaks with their back to it, for a while: the hold
    // has left it if the planner's view is better; the plain view may be, where it is not)
    const hidden = !this.of.inFrame(out.view as unknown as CameraPose, aspect, head) || !sight.seen || covered(out.view), plain = now < on.plain;
    if (hidden || !plain && speaker && faces(out.view) < -.35) { on.badAt ??= now; if (now - on.badAt >= WORSE + 1) this.unseen(now); } else on.badAt = null;
    // (the shot on screen goes on in the rundown while it is held; what is moved to is Broadcast's)
    // (a cut is what jumps on the screen: Broadcast's own view after a plain one that found no place is one, and so is another scene's; the same view again is none)
    const last = this.b.onScreen, jumps = !last || differs(last, out.view as unknown as CameraPose), jumped = jumps && (out.cut || settled || fresh);
    this.b.framing = out.own && this.hold.still && was?.key === on.id ? { ...was, cut: false } : { ...asked, cut: jumped };
    return out.view as unknown as CameraPose;
  }
  /** #10946: the Soul the camera has shown most while the viewer stays: when its people part, the scene goes on with that one. */
  mostSeen(): string | null { const on = this.staying; return on ? [...on.seen].sort((a, b) => b[1] - a[1])[0]?.[0] ?? on.focus : null; }
  /** Who said something a moment ago (the director's own window for a talk), and whether it was for everyone. */
  said() {
    const out = new Map<string, { private: boolean; ago: number }>(), hints = this.b.hints?.(), now = performance.now();
    if (hints) for (const [soulId, sp] of speakingNow) { const id = hints.soulEntity(soulId); if (id && now - sp.since < 40_000) out.set(id, { private: !!sp.private, ago: (now - sp.since) / 1000 }); }
    return out;
  }
  rows(now: number, live: readonly Scene[] = this.book.on(now)) {
    const names = distinctNames(live.map(s => ({ name: s.name.name, facts: s.facts })));
    return live.map((s, i) => ({ id: s.id, name: names[i], detail: s.name.detail, mine: s.facts.people.some(p => p.mine), idle: s.rank === 2, ended: false, members: s.members }));
  }
  /** #10946: the scene stayed on could not be filmed as asked: another of its Souls, and once each has been tried a plain view
   *  of it for a while. The scene itself is never left. */
  elsewhere(now: number) {
    const on = this.staying, here = this.b.choice?.kind === 'subjects' ? this.b.choice.members : [];
    if (!on) return;
    this.hold.lose(); this.b.stage?.leave(); this.b.blank = null; this.b.lastPick = -Infinity;
    if (now - on.since > 20) on.tried = 0;
    if (++on.tried >= Math.max(1, here.length)) { on.plain = now + PLAIN_HOLD; on.plainAt = -Infinity; on.tried = 0; on.view = null; return; }
    on.focus = here[(here.indexOf(on.focus) + 1) % here.length]; on.since = now;
  }
  /** The rooms and the indoor camera's places in them, once the page has them. */
  private get rooms(): Rooms | null { return (this.b.stage as unknown as { follow?: { interior?: { plans?: Rooms } } } | null)?.follow?.interior?.plans ?? null; }
  /** What a viewer sees from a place: whose head is whole in the picture and hidden by nothing and nobody, faces before backs, and a
   *  little more where their middle shows too (a desk may cover it);
   *  `rays`: false: as good as it can be, asked of nothing. */
  private judge(v: CameraPose, ids: readonly string[], aspect: number, rays = true, back = 1): Judged {
    const p = v.position as V3, f = this.frame, to = v.target as V3, flat = Math.max(.01, Math.hypot(to[0] - p[0], to[2] - p[2])), side: V3 = [-(to[2] - p[2]) / flat, 0, (to[0] - p[0]) / flat];
    let seen = 0, worth = 0;
    for (const id of ids) {
      const h = headOf(f[id]), by = (x: number, y: number): V3 => [h[0] + side[0] * x, h[1] + y, h[2] + side[2] * x], d = off(p, h);
      if (d < 1.3 || ![by(0, .25), by(0, -.2), by(.25, 0), by(-.25, 0)].every(q => this.of.inFrame(v, aspect, q))) continue;
      if (this.coveredFrom(p, id) || rays && ![-.1, .1].every(x => this.b.rendered.reach(p, by(x, 0)) >= off(p, by(x, 0)) - .3)) continue;
      const t = turned(f[id], p); seen++; worth += t > .2 ? 2 : t > -.35 ? 1.3 : back;
      if (!rays || this.b.rendered.reach(p, by(0, -.6)) >= off(p, by(0, -.6)) - .3) worth += .2;
    }
    return { seen, worth };
  }
  /** The places for these people in their room: the indoor camera's (camera/interior.ts: it knows the walls and the things in it),
   *  those round them, and at last the ones that show the room. */
  private *places(room: number, ids: readonly string[], aspect: number): Generator<undefined, CameraPose[]> {
    const plans = this.rooms!, plan = plans.of(room)!, f = this.frame, me = f[ids[0]], heads = ids.map(id => headOf(f[id])), p = (id: string) => f[id].p as [number, number, number];
    const mid = [0, 1, 2].map(i => heads.reduce((a, h) => a + h[i], 0) / heads.length), aim: [number, number, number] = [mid[0], mid[1] - .2, mid[2]], middle: [number, number, number] = [plan.cx, plan.y0, plan.cz];
    const out: { best: Vantage | null } = { best: null }, found: (Vantage | null)[] = [], one = ids[0];
    for (const _ of plans.bodyView(room, ids.map(p), null, me.yaw, [], this.b.people.filter(x => f[x] && !ids.includes(x)).flatMap(x => [...f[x].p]), out, null, null, aspect)) yield; found.push(out.best);
    for (const ask of [() => plans.corner(room, p(one), null, me.yaw), () => plans.insideView(room, p(one), null, me.yaw), ...ids.slice(0, 2).map(id => () => plans.nearView(room, p(id), f[id].yaw, f[id].activity === 'sit')), () => plans.corner(room, middle, null, null), () => plans.insideView(room, middle, null, null, true)]) { yield; found.push(ask()); }
    const y = Math.min(plan.y0 + 1.6, plan.y1 - .25), round = [3.4, 2.4, 1.7].flatMap(r => Array.from({ length: 12 }, (_, i): V3 => [aim[0] + Math.cos(me.yaw + i * Math.PI / 6) * r, y, aim[2] + Math.sin(me.yaw + i * Math.PI / 6) * r])).filter(q => plans.map.roomAt(q[0], q[1], q[2]) === room);
    return [...found.flatMap(v => v ? [v.shot.anchor as V3] : []), ...round].map(q => ({ position: [...q], target: aim, fov: Math.min(LENS[1], Math.max(LENS[0], holds(q, aim, heads, aspect) + 6, 360 / Math.PI * Math.atan(ROOM / off(q, aim) / aspect))) }) as unknown as CameraPose);
  }
  /** The best place for these people: the likeliest first, and one from which a body takes little of the picture's height (`SMALL`) only where it shows clearly more; once none can be better than the best, nothing more is asked. */
  private *find(room: number, of: string[], aspect: number, back = 1): Generator<undefined, Found> {
    const small = (v: CameraPose) => 1.75 / (2 * off(v.position as V3, v.target as V3) * Math.tan(v.fov * Math.PI / 360)) < SMALL ? .25 : 0;
    const all = (yield* this.places(room, of, aspect)).map(pose => ({ pose, most: this.judge(pose, of, aspect, false, back).worth - small(pose) })).sort((a, b) => b.most - a.most);
    let top: Found = null, rank = 0;
    for (const { pose, most } of all) {
      if (top && most <= rank) break;
      yield; if (!this.b.rendered.clear(pose.position, .25)) continue;
      const j = this.judge(pose, of, aspect, true, back), r = j.worth - small(pose); if (!top || r > rank) { top = { pose, of, ...j }; rank = r; }
    }
    return top;
  }
  /** Some steps of it, in one query, the indoor camera's own rays and limits put back after. `whole`: to its end. */
  private goOn(steps: Search['steps'], from: number, whole: boolean): IteratorResult<undefined, Found> {
    const plans = this.rooms!, { look, most, spent } = plans, r = this.b.rendered;
    plans.look = (ax, ay, az, bx, by, bz) => r.reach([ax, ay, az], [bx, by, bz]) >= off([ax, ay, az], [bx, by, bz]) - .05;
    try { return r.drawn(() => { for (;;) { plans.most = plans.spent + LOOK; const n = steps.next(); if (n.done || !whole && performance.now() - from >= PER_PICTURE) return n; } }); } finally { plans.look = look; plans.most = most; plans.spent = spent; }
  }
  private middle(ids: readonly string[]): V3 { const h = ids.map(id => headOf(this.frame[id])); return [0, 1, 2].map(i => h.reduce((a, p) => a + p[i], 0) / h.length) as [number, number, number]; }
  /** It looks where its people are now, as it looked at them when it was chosen. */
  private turnAfter(at: Place, of: readonly string[], dt: number): void {
    if (!of.length || !dt) return;
    const T = at.turn, m = this.middle(of), k = Math.min(1, dt / .5);
    T.goes = T.goes.map((x, i) => x + ((m[i] - T.was[i]) / dt - x) * k) as unknown as V3; T.was = m;
    const is = at.pose.target as V3, by = [0, 1, 2].map(i => is[i] - T.look[i] - m[i] + T.middle[i]), d = by.map((x, i) => x - T.goes[i] * LEAD);
    const v = T.v ?? (Math.hypot(...by) > TURNS ? [0, 0, 0] as V3 : null);
    if (!v) return;
    if (Math.hypot(...d) < .03 && Math.hypot(...v) < .03) { T.v = null; return; }
    const next = softTurn(is, is.map((x, i) => x - d[i]) as unknown as V3, v, SPRING, dt); T.v = next.v; at.pose = { ...at.pose, target: next.at };
  }
  /** #10946: a scene in a room: the best place for all of its people there at once, kept, the camera turning after them, until they are gone or hidden; then,
   *  after some seconds, the best one by then, with a cut. The planner is not asked. Null: they are in no room. */
  roomShot(choice: SubjectChoice, frame: Record<string, SampledEntity>, now: number, roots: readonly THREE.Object3D[], aspect: number, dt: number): { pose: CameraPose; shot: string; planned?: undefined; round?: undefined; held?: true } | null {
    const on = this.staying?.auto ? null : this.staying, plans = this.rooms, r = this.b.rendered, here = choice.members.filter(id => frame[id]);
    if (!on || !plans || !here.length || now < on.roomless) return null;
    const roomOf = (id: string) => plans.map.roomAt(frame[id].p[0], frame[id].p[1] + 1, frame[id].p[2]), was = on.room, wait = now - this.slowPage < 1 ? SLOW : JUDGED, within = (room: number) => here.filter(id => roomOf(id) === room);
    const from = performance.now(), who = (of: readonly string[]) => [...of].sort().join(); let cut = false, listed = false;
    if (on.search && (on.search.room !== (was && within(was.room).length ? was.room : roomOf(here[0])) || on.search.ids.some(id => !frame[id]))) on.search = null;
    if (!on.search && (!was || now - was.judged >= wait)) {
      let room = was?.room ?? roomOf(here[0]), ids = within(room);
      let is: Judged = { seen: 0, worth: 0 }, search = !was, back = 1, partly = false;
      if (was) {
        if (now - was.listed >= 5) { r.prepare(roots); was.listed = now; } was.judged = now; is = r.drawn(() => this.judge(was.pose, was.of.filter(id => ids.includes(id)), aspect));
        // (nor do all of them turn their backs to it: seen side on at first, that is worth hardly less)
        const backs = ids.length > 0 && ids.every(id => turned(frame[id], was.pose.position as V3) < -.35);
        if (backs) { back = BACK; is = { ...is, worth: is.worth - (1 - BACK) * is.seen }; }
        if (backs || who(ids) !== was.who || is.worth < was.worth * .6) was.badAt ??= now; else was.badAt = null;
        // (while as many are seen as before, somebody who turns about say, a shot has its time)
        search = was.badAt !== null && now - was.badAt >= WORSE && (is.seen < was.seen || now - was.since >= HOLD.turns);
        // (a place shows only some of them, the best there was then: one worth clearly more is taken once there is one, more people alone are no reason)
        if (!search && was.badAt === null && is.seen < ids.length && now - was.all >= PARTLY && !ids.some(id => /^(walk|jog|run)/.test(frame[id].activity ?? ''))) { search = partly = true; was.all = now; back = BACK; is = r.drawn(() => this.judge(was.pose, was.of.filter(id => ids.includes(id)), aspect, true, BACK)); }
        if (search && !ids.length) { room = roomOf(here[0]); ids = within(room); }
      }
      if (search) {
        if (!room || !plans.of(room)) { on.room = null; return null; }
        if (!was) { r.prepare(roots); listed = true; }
        on.search = { room, ids, is, partly, steps: this.find(room, ids, aspect, back) };
      }
    }
    if (on.search) {
      const { room, ids, is, partly, steps } = on.search, none = !was && !this.b.onScreen, best = listed && !none ? null : this.goOn(steps, from, none);
      // (not at its end, or the scene was listed on this picture: what is on screen stands; the first place in a room is waited for on the picture before)
      if (best?.done) {
        on.search = null;
        const top = best.value; if (!top) { on.room = null; on.roomless = now + 5; return null; }
        const better = !was || room !== was.room || top.worth > is.worth * 1.3 || !partly && top.seen > is.seen;
        if (better) { on.room = { room, pose: top.pose, turn: { look: top.pose.target as V3, middle: this.middle(top.of), v: null, was: this.middle(top.of), goes: [0, 0, 0] }, since: now, who: who(ids), of: top.of, seen: top.seen, worth: top.worth, judged: now, listed: was?.listed ?? now, badAt: null, all: now }; cut = true; this.b.stage?.leave(); }
        // (nothing better: it stands; while it is worth less than it was, that is asked again when its time is up)
        else if (!partly) Object.assign(was!, { since: now, who: who(ids), seen: is.seen, badAt: null });
      } else if (!was) { this.b.framing = this.b.rundownHeld(); return { pose: this.b.onScreen!, shot: `${choice.label}:hold`, held: true }; }
    }
    const at = on.room!; if (!cut) this.turnAfter(at, at.of.filter(id => within(at.room).includes(id)), dt); this.b.opening = null; this.b.blank = null; this.b.staged = choice.focus;
    this.b.framing = { path: 'view', id: `${choice.key}|room|${at.pose.position.map(x => x.toFixed(1))}`, cut, key: choice.key, why: 'stay', tier: 1, souls: here, move: 'still' };
    return { pose: at.pose, shot: `${choice.label}:room` };
  }
  /** Somebody of Broadcast's own scene goes up or down a stair, `way` m/s: one picture that stands, from the foot, the landing or above, in which
   *  the most of the way is to be seen from now on. False: there is none, or it is that picture already. */
  stair(id: string, way: V3, frame: Record<string, SampledEntity>, now: number): boolean {
    const on = this.staying, e = frame[id]; if (!on?.auto || !e || on.climb || now < on.climbed) return false;
    on.climbed = now + STAIR.again;
    const lasts = Math.min(STAIR.most, STAIR.rise / Math.abs(way[1])), low = way[1] > 0 ? e.p[1] : e.p[1] - STAIR.rise, mid: V3 = [e.p[0] + way[0] * lasts / 2, e.p[1] + way[1] * lasts / 2 + .9, e.p[2] + way[2] * lasts / 2];
    const along = [0, .2, .4, .6, .8, 1].map(k => [e.p[0] + way[0] * lasts * k, e.p[1] + way[1] * lasts * k + 1.4, e.p[2] + way[2] * lasts * k] as V3), from = Math.atan2(way[2], way[0]), r = this.b.rendered;
    const best = r.evaluate(() => {
      let top: { pose: CameraPose; worth: number } | null = null;
      for (const up of [1.7, STAIR.rise * .8, STAIR.rise + 1.6]) for (let i = 0; i < 12; i++) {
        const a = from + Math.PI + (i % 2 ? 1 : -1) * Math.ceil(i / 2) * Math.PI / 6, h = low + up, out: V3 = [mid[0] + Math.cos(a) * STAIR.far, h, mid[2] + Math.sin(a) * STAIR.far], level: V3 = [mid[0], h, mid[2]];
        // (as far back as the room lets it, seen from the first of the way)
        const k = Math.min(1, (r.reach(along[0]!, out) - .5) / off(along[0]!, out)), p = at3(along[0]!, out, k); if (k * STAIR.far < STAIR.near || off(p, level) < 1 || !r.clear(p, .35) || !this.b.sameSide(e.p, p)) continue;
        const pose: CameraPose = { position: p, target: [...mid], fov: this.of.fov }, seen = along.filter(x => this.of.inFrame(pose, 16 / 9, x) && this.open(p, x)).length / along.length;
        const worth = seen + k * .1; if (seen >= STAIR.seen && (!top || worth > top.worth)) top = { pose, worth };
      }
      return top;
    });
    if (!best) return false;
    on.climb = { pose: best.pose, id, until: now + lasts + STAIR.after, cut: true }; on.focus = id; on.since = now; on.view = null; this.hold.lose(); this.b.stage?.leave(); return true;
  }
  /** That picture, as long as it lasts. */
  stairShot(choice: SubjectChoice, now: number): { pose: CameraPose; shot: string; planned?: undefined; round?: undefined; held?: undefined } | null {
    const on = this.staying, c = on?.climb; if (!on || !c) return null;
    if (now >= c.until || !choice.members.includes(c.id)) { on.climb = null; on.climbed = now + STAIR.again; this.b.stage?.leave(); return null; }
    const cut = c.cut; c.cut = false; this.b.opening = null; this.b.blank = null; this.b.staged = c.id;
    this.b.framing = { path: 'view', id: `${choice.key}|stair|${c.pose.position.map(x => x.toFixed(1))}`, cut, key: choice.key, why: 'stay', tier: 1, souls: [c.id], move: 'still' };
    return { pose: c.pose, shot: `${choice.label}:stair` };
  }
  /** #10946: a scene shown plainly: from where most of its people are seen, their faces first and the speaker's most of all;
   *  never through anything. */
  plainShot(choice: SubjectChoice, frame: Record<string, SampledEntity>, now: number, roots: readonly THREE.Object3D[], aspect = 16 / 9, dt = 0): { pose: CameraPose; shot: string; planned?: undefined; round?: undefined; held?: undefined } | null {
    const on = this.staying!, ids = choice.members.filter(id => frame[id]), at = ids.map(id => frame[id].p);
    if (!at.length) return null;
    const centre = [0, 1, 2].map(i => at.reduce((a, p) => a + p[i], 0) / at.length) as [number, number, number], aim: [number, number, number] = [centre[0], centre[1] + 1.1, centre[2]];
    const far = Math.min(14, 6 + Math.max(...at.map(p => Math.hypot(p[0] - centre[0], p[2] - centre[2]))) * 1.6);
    let cut = false;
    if (!on.view || on.again) {
      if (!on.view && now - on.sought < 1 && now >= on.sought) return null;
      on.sought = now; on.again = false; this.b.rendered.prepare(roots);
      const face = frame[choice.focus]?.yaw ?? 0, sides = [.12, -.12, .25, -.25, .4, -.4, .6, 1].map(k => face + k * Math.PI), speaker = this.speaker(ids), heads = ids.map(id => headOf(frame[id]));
      const best = this.b.rendered.evaluate(() => {
        const all: { p: [number, number, number]; fov: number; room: number }[] = sides.flatMap(a => {
          const out: [number, number, number] = [aim[0] + Math.cos(a) * far, aim[1] + far * .22, aim[2] + Math.sin(a) * far]; const k = Math.min(1, (this.b.rendered.reach(aim, out) - .5) / off(out, aim)), p = at3(aim, out, k);
          return k * far < 1.4 ? [] : [{ p, fov: this.of.fov, room: k >= 1 && !this.b.rendered.clear(p, .4) ? .5 : k }];
        });
        const seen = (v: { p: V3 }) => ids.some((id, i) => this.open(v.p, heads[i]!) && !this.coveredFrom(v.p, id)), first = (v: { p: V3 }) => on.auto && ids[0] === choice.focus && this.open(v.p, heads[0]!) ? 4 : 0, side = (v: { p: V3 }) => on.auto && at[0] && this.b.sameSide(at[0], v.p) ? 8 : 0;
        const worth = (v: { p: V3; fov: number; room: number }) => v.room * .3 + ids.reduce((sum, id, i) => sum + (i > 5 || !this.open(v.p, heads[i]) || this.coveredFrom(v.p, id) ? 0 : (turned(frame[id], v.p) > 0 ? 2 : 1) * (id === speaker ? 2 : 1)), 0);
        // (Broadcast's own scene: whom it is about first, and no view that shows none of them)
        const shown = on.auto && this.b.onScreen ? this.b.onScreen.position as V3 : null; return all.filter(v => !on.auto || seen(v) && (!shown || off(shown, v.p) > 1.5)).map((v, i) => ({ ...v, i, worth: worth(v) + first(v) + side(v) })).sort((x, y) => y.worth - x.worth || x.i - y.i)[0] ?? null;
      });
      if (!best && !on.view) return null;
      if (best) { cut = true; on.view = { position: best.p, target: aim, fov: best.fov }; }
    }
    const view = cut ? on.view! : on.view = { ...on.view!, target: at3(on.view!.target as V3, aim, Math.min(1, dt / 1.5)) };
    this.b.opening = null; this.b.blank = null; this.b.staged = choice.focus;
    this.b.framing = { path: 'view', id: `${choice.key}|plain|${view.position.map(x => x.toFixed(1))}`, cut, key: choice.key, why: 'stay', tier: 1, souls: choice.members, move: 'still' };
    return { pose: view, shot: `${choice.label}:plain` };
  }
  /** Something stands before the rider: for `WORSE` s, and the shot has lasted, the other side is due now. */
  rideBlocked(r: NonNullable<WorldBroadcast['ride']>, now: number, blocked: boolean) {
    if (!blocked || r.move) { r.badAt = undefined; return; }
    r.badAt ??= now; if (now - r.badAt >= WORSE && now - (r.since ?? now) >= HOLD.turns) { r.since = -Infinity; r.badAt = undefined; }
  }
  /** #10946: a ride the viewer stays on is shown from another side now and then: by a slow move round it, else by a cut. */
  rideAnew(r: NonNullable<WorldBroadcast['ride']>, now: number, clear: (s: RideSide) => boolean, way: (a: RideSide, b: RideSide) => boolean) {
    const at = { azimuth: r.azimuth, near: r.near ?? 1 }; r.cut = false; r.since ??= now;
    if (r.move) { const k = (now - r.move.began) / r.move.lasts; Object.assign(r, goingRound(r.move.from, r.move.to, k)); if (k >= 1) { r.move = null; r.since = now; } return; }
    if (now - r.since < RIDE_ANEW) return;
    const to = otherSide(at, clear, way);
    // (none is clear now: asked again a little later)
    if (!to) { r.since = now - RIDE_ANEW + 3; return; }
    r.n = (r.n ?? 0) + 1;
    if (to.lasts) r.move = { from: at, to, began: now, lasts: to.lasts }; else Object.assign(r, { azimuth: to.azimuth, near: to.near, cut: true, since: now });
  }
}
