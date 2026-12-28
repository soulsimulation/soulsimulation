// #10946: Broadcast while its scenes are channels: what goes on, told to the page's line; the scene the viewer stays on, as the
// director's choice; its calm picture (scene-hold.ts), its plain view, and a ride's other sides. A piece of its own (scenes.ts),
// loaded once the line is due: until then Broadcast is as it was. It reads and turns Broadcast's own state (`b`), as one with it.
import { softTurn } from './soft-turn.ts';
import type * as THREE from 'three';
import type { CameraPose } from '../../../mars/viewer/engine/camera/shots.ts';
import type { SampledEntity } from '../../../mars/viewer/engine/take/replay.ts';
import type { Entity } from '../../../mars/viewer/engine/world/types.ts';
import { speakingNow } from './dialogue-speaking.ts';
import { lively, share, WEIGH, type Span } from './camera/directors/lively.ts';
import { liftHorizon } from './broadcast-horizon.ts';
import type { CarrierPose, inFrame, ridingCarrier, WorldBroadcast } from './WorldBroadcast.ts';
import type { activityScore, candidates, DirectorInput, SubjectChoice } from './WorldDirector.ts';
import { besides, goingRound, HOLD, otherSide, RIDE_ANEW, SceneHold, type HeldView, type RideSide } from './scene-hold.ts';
import { channels, groupScenes, SceneBook, type Scene } from './scene-channels.ts';
import { distinctNames, sceneName, SceneReader } from './scene-names.ts';
import { futureOf } from './camera/future.ts';
import { buildNodes } from './v2-engine/creator-build.ts';
import { entityOf } from './v2-engine/bridge.ts';
import type { NodeRec } from './v2-engine/source/source.ts';
import type { RoomPlans, Vantage } from './camera/interior.ts';

/** #10946: how often the scenes are worked out (s) while the page shows their line, and while the viewer stays on one; how
 *  long the picture may hold before the scene stayed on is shown plainly, and how long it is shown so. */
const SCENES_EVERY = 1, STAYING_EVERY = .5, STAY_WAIT = .6, PLAIN_HOLD = 30, PLAIN_TRIES = 2, FAST = 3.5, SLOWER = 2.5, WAY_WAIT = 2.5, SLOW = 2;
/** In a room: how often the picture is judged (s; `SLOW` on a page that does not keep time), how long it may be worse before
 *  another place is looked for, and the lens (degrees tall), from the closest to the widest. */
/** Somebody comes to a ride: from so near and on its level (m), nearer by so much a second; who stops at its door gets so long (s).
 *  A ride that moves farther than `off` (m) has set off; who takes less than `step` (m) in the next second is in. Until it sets
 *  off the picture on the ground stands so long before the ride's own (s), and `least` s all the same. */
const BOARDING = { near: 12, level: 3, nearer: .3, pause: 2, off: .5, step: .3, stands: 4, least: 2.5 } as const;
const JUDGED = 1, WORSE = 3, LENS = [30, 62] as const;
/** An empty room is left at the picture that shows none of its people any more, for one that does. The picture taken instead stands this long before a room's can come back; `BLIND`:
 *  so long if it shows none of them, and so long stands every picture before that cut (s). A place that shows none of them isn't taken then: what is on screen stands. */
const STANDS = 3, BLIND = 2;
/** Nobody goes so far from one picture to the next (m). */
const JUMP = 8;
/** The camera of a room stands, and turns after its people: from so far off its middle (m), with this spring (1/s: no jerk at its
 *  start or its end), until they are in the middle again. Who only shifts about does not move it. It looks a little ahead of who walks
 *  (`LEAD`, s), and its lens leaves them so much room to each side (m): a phone's picture is narrow. */
const TURNS = .4, SPRING = 3, LEAD = 1 / 3, ROOM = .7;
/** A search for a place takes so long of one picture at most (ms, and the step it is at): the picture on screen stands meanwhile. */
const PER_PICTURE = 6;
/** Several who stand or sit together under the open sky: a place as in a room, without walls. */
const OPEN = -1;
/** What a back is worth (a face 2, a cheek 1.3) in a search begun because the picture shows nothing but backs: one face, the rest hidden, is better. */
const BACK = .3;
/** While a place shows only some of them, a better one is looked for so often (s), if none of them walks. */
const PARTLY = 15;
/** #11512: another side of them is one from which they are worth this much of what they are on screen, at least; who talk change their
 *  sides of the picture only where no other is found, and the side before is taken again only where there is no third. */
const AS_GOOD = .75, SIDES = 2, BEFORE = .3;
/** #11512: a talk isn't still in the pauses between its lines: only so long after its last line began, s. */
const TALK = 30;
/** So long the camera takes to go nearer where there is no other side (s): nobody notices it begin or end. */
const NEARER = 25;
/** Who stands takes less of the picture's height than this: small. */
const SMALL = .5;
/** Who tells the others something is seen from the front from here on (1: straight on), and what that is worth to the first picture, if of
 *  three nobody else shows only a back, of four one, of five two: more than two half turned faces and a back are above one face and two
 *  cheeks (.4). When a side follows another it counts for nothing: there two who talk keep theirs. */
const FRONT = .8, FRONTAL = .55;
/** The lines of sight the indoor camera's own search gets of one step: one look at the first of them (`INTERIOR.direct.lead`). */
export const LOOK = 24;
/** A scene's row while only the number of scenes is shown. */
const bare = (s: Scene) => ({ id: s.id, name: '', detail: '', mine: false, idle: s.rank === 2, ended: false });

/** What Broadcast hands over of itself and its director: imported here, both would leave the page's first file for one that
 *  every piece shares. */
export type Handed = { activityScore: typeof activityScore; candidates: typeof candidates; inFrame: typeof inFrame; ridingCarrier: typeof ridingCarrier; maxHold: number; fov: number };

type V3 = readonly [number, number, number];
const off = (a: V3, b: V3) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const at3 = (a: V3, b: V3, k: number): [number, number, number] => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
/** On a seat, also while they play, read or sip there. */
const seated = (s: SampledEntity) => s.activity === 'sit' || s.state?.baseActivity === 'sit', tall = (s: SampledEntity) => seated(s) ? 1.35 : 1.75, headOf = (s: SampledEntity): [number, number, number] => [s.p[0], s.p[1] + tall(s) * .92, s.p[2]];
/** Whether two pictures are not one that moved on: another place, or another way it looks (from 8 degrees on), or another lens. */
const differs = (a: CameraPose, b: CameraPose) => { const way = (v: CameraPose) => { const d = [0, 1, 2].map(i => (v.target as V3)[i] - (v.position as V3)[i]), l = Math.hypot(...d) || 1; return d.map(x => x / l) as unknown as V3; }; return off(a.position as V3, b.position as V3) > .3 || off(way(a), way(b)) > .14 || Math.abs(a.fov - b.fov) > 5; };
/** How far down the picture a point is seen from `p`, looking at `to` with this lens: 0 its top, 1 its bottom. */
const down = (p: V3, to: V3, fov: number, q: V3) => { const f = [0, 1, 2].map(i => to[i] - p[i]), flat = Math.hypot(f[0], f[2]) || 1e-6, d = [0, 1, 2].map(i => q[i] - p[i]), along = (d[0] * f[0] + d[2] * f[2]) / flat; return .5 - (d[1] * flat - along * f[1]) / (along * flat + d[1] * f[1]) / Math.tan(fov * Math.PI / 360) / 2; };
/** The page's own bar takes so much of the picture's top, half a name plate with it (wide, upright); a plate hangs so far over a head (sitting, standing; WorldTagAnchor.ts), m. */
const BAR = [.15, .08] as const, PLATE = [.23, .42] as const;
/** How far somebody turns to a place: 1 into it, 0 side on, -1 their back. */
const turned = (s: SampledEntity, p: V3) => { const dx = p[0] - s.p[0], dz = p[2] - s.p[2]; return (dx * Math.cos(s.yaw) + dz * Math.sin(s.yaw)) / Math.max(.01, Math.hypot(dx, dz)); };
/** The lens (degrees tall) that holds these heads whole from `p`, looking at `to`. */
const holds = (p: V3, to: V3, heads: readonly V3[], aspect: number) => {
  const way = Math.atan2(to[2] - p[2], to[0] - p[0]), tilt = Math.atan2(to[1] - p[1], Math.hypot(to[0] - p[0], to[2] - p[2]));
  return 2 * 180 / Math.PI * Math.max(...heads.map(h => { const d = Math.max(.3, Math.hypot(h[0] - p[0], h[2] - p[2])), a = Math.atan2(h[2] - p[2], h[0] - p[0]) - way, round = Math.min(1.4, Math.abs(Math.atan2(Math.sin(a), Math.cos(a))));
    return Math.max(Math.atan((Math.tan(round) + .4 / d) / aspect), Math.abs(Math.atan2(h[1] - p[1], d) - tilt) + Math.atan(.35 / d)); }));
};
/** The camera's place in a room: since when, who was there and whom it is of, how many it showed and what it was worth then; when it was last judged, since when it is worse. `turn`: where it looked and where its people's middle was when it was chosen, and how fast it turns now (m/s; null: it stands); `was`, `goes`: where that middle was a picture ago and how fast it goes, evened out. */
type Place = { room: number; pose: CameraPose; turn: { look: V3; middle: V3; v: V3 | null; was: V3; goes: V3 }; since: number; /** An empty room nothing better was found for is asked about again then. */ again?: number; who: string; of: string[]; seen: number; worth: number; judged: number; listed: number; badAt: number | null; /** Since when nobody of them is there. */ empty?: number | null; /** When another side of them was last looked for, and where the camera stood before. */ sideAt: number; before: V3 | null; /** The slow way nearer it went, where they have no other side. */ goes?: { from: V3; to: V3; at: number }; /** When a better one was last looked for because it shows only some of them. */ all: number };
type Judged = { seen: number; worth: number };
type Found = { pose: CameraPose; of: string[]; seen: number; worth: number } | null;
/** A search under way: in which room, for whom, and what the place on screen was worth when it began. */
type Search = { room: number; ids: string[]; is: Judged; partly: boolean; side: boolean; steps: Generator<undefined, Found> };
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
  scenesAt = -Infinity;
  staying: { id: string; focus: string; since: number; plain: number; tried: number; view: CameraPose | null;
    /** Since when it is shown plainly; the planner's own shot came soon after; how long each of its Souls was the one shown, s. */
    plainAt: number; settled: boolean; /** When a plain view was last looked for; another one is wanted; since when it is bad. */ sought: number; again: boolean; badAt: number | null; room: Place | null; search: Search | null; /** No place in their room: asked again then. */ roomless: number; /** When a place was left for the planner. */ left?: number; /** Where the first of them was in the last picture. */ stood?: { id: string; p: V3 }; seen: Map<string, number>; /** When the planner was last asked for another framing of them. */ anew: number;
    /** The Soul shown, where it was a frame ago, and how fast it goes, m/s. */ went?: { id: string; p: number[]; v: number; fast: boolean } } | null = null;
  /** The page shows the line; and another scene is asked for than the one that is on. */
  get wanted(): boolean { return channels.wanted; }
  get turned(): boolean { return channels.wanted && channels.on !== (this.staying?.id.slice(6) ?? null); }
  /** Broadcast begins anew. (Whether the line is shown now or not: in Follow it is not, and what was stayed on is over all the same.) */
  reset(): void { this.staying = this.group = this.waits = this.served = this.door = null; this.hold.reset(); this.holdOn = ['', '']; this.steadied = false; this.sight = this.path = null; this.book.clear(); this.scenesAt = -Infinity; if (channels.wanted) channels.automatic(); }
  /** Nobody is there. */
  nobody(now: number): void { if (!channels.wanted) return; channels.hear(this.book.on(now).length ? this.rows(now) : [], null); this.staying = null; }
  /** Whether the plain view is due a try before the planner's; whether the planner is asked for another framing of the same
   *  people (their shot has stood its longest); whether the picture has waited long enough, and is a plain view now. */
  plainly(now: number): boolean { return !!this.staying && now - this.staying.plainAt >= PLAIN_TRIES; }
  stoodLong(now: number): boolean { const on = this.staying; if (!on || this.hold.age(now) < HOLD.long || now - on.anew < PLAIN_HOLD) return false; on.anew = now; return true; }
  waited(seconds: number, now: number): boolean { const on = this.staying; if (!on || seconds < STAY_WAIT) return false; on.plain = now + PLAIN_HOLD; on.plainAt = now; return true; }
  /** The last cut on screen, whoever made it: the planner, a place, the hold itself. */
  private cutAt = -Infinity;
  /** The picture on its way to the screen: while the viewer stays, its shots last longer and change calmly (a ride's shot is one
   *  long one already); null: as Broadcast has it. */
  picture(...a: Parameters<SceneStay['calm']>): CameraPose | null { const made = this.calm(...a); if (this.b.framing?.cut) this.cutAt = a[6]; return made; }
  private calm(pose: CameraPose | null, held: boolean, planned: boolean, cut: boolean, frame: Record<string, SampledEntity>, aspect: number, now: number, dt: number): CameraPose | null {
    const b = this.b;
    // (a ride that starts has its own place and lens: the picture jumps there)
    const starts = !!this.staying && !!pose && !!b.onScreen && b.framing?.path === 'ride' && b.rundownHeld()?.path !== 'ride' && differs(b.onScreen, pose);
    // (a place from before a ride is over, and what comes after it stands its time too; a held picture carries the framing before it: the ride's last one is no ride)
    if (this.staying && !held && b.framing?.path === 'ride') { this.staying.room = this.staying.search = null; this.staying.left = now; this.staying.stood = undefined; }
    if (!this.staying || b.framing?.path === 'ride') { if ((this.steadied || starts) && b.framing && !held) b.framing = { ...b.framing, cut: true }; this.hold.reset(); this.steadied = false; this.sight = this.path = null; return null; }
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
    if (plain) { on.plain = now + PLAIN_HOLD; on.again = true; return; }
    this.hold.lose(); this.b.blank = null;
    // (the camera stands on a view of its own, and the planner's is another that shows them)
    if (this.steadied && s?.shows && off(s.eye, s.other) > .5 && !this.coveredFrom(s.other, s.of)) return;
    on.plain = now + PLAIN_HOLD; on.plainAt = -Infinity; on.tried = 0; on.view = null; this.b.stage?.leave();
  }
  /** Somebody else stands between a place and this one's head. */
  private coveredFrom(p: V3, id: string): boolean { const f = this.frame, me = f[id] && headOf(f[id]); return !!me && this.b.people.some(x => x !== id && f[x] && besides(headOf(f[x]), p, me) < .25); }
  /** #11512: whom the others listen to (who tells them something, holds a lecture): the only one of them who does not listen, or who does something. */
  private teller(of: readonly string[]): string | undefined {
    const does = (x: string) => this.frame[x].activity ?? '', rest = of.filter(x => !/listen/.test(does(x))), busy = rest.filter(x => !/^(idle|stand|walk|jog|run|turn|sit|lie|sleep|$)/.test(does(x)));
    return rest.length === of.length ? undefined : rest.length === 1 ? rest[0] : busy.length === 1 ? busy[0] : undefined;
  }
  /** Somebody of them does something at this moment: by what each does, not by what the director calls it. */
  private doing(of: readonly string[]): boolean { return of.some(x => !/^(idle|stand|wait|turn|look|stargaze|sit|read|warm|rest|lie|sleep|nap|listen|$)/.test(this.frame[x]?.activity ?? '')); }
  /** Little happens: nobody of them has done much lately, or has spoken for a while. It goes by what each does, never by
   *  what the director calls it: to him four who sit together are at work, and so is every joint activity. */
  private quiet(choice: SubjectChoice, now: number): boolean {
    const was = this.does, same = !!was && was.key === choice.key && now >= was.at && now - was.at <= WEIGH, does = this.doing(choice.members);
    // (first seen: as they are now, so they have been)
    const spans: Span[] = same ? was.spans.filter(([, to]) => to > now - WEIGH) : does ? [[now - WEIGH, now]] : [], last = spans.at(-1);
    if (same && does && now > was.at) { if (last && last[1] === was.at) spans[spans.length - 1] = [last[0], now]; else spans.push([was.at, now]); }
    const on = lively(share(spans, now), same && was.lively); this.does = { key: choice.key, at: now, spans, lively: on };
    // (by when the last line of each began, not by the one on screen: between the lines of a talk pass 6 to 19 s with none)
    return !on && !choice.members.some(x => { const s = now - (this.lines.get(x)?.at ?? -Infinity); return s >= 0 && s < TALK; });
  }
  /** Somebody of them is in the middle of something short, a throw say: it began a moment ago and goes on. Steady work isn't waited for. */
  private begun(): boolean { const last = this.does?.spans.at(-1); return !!last && last[1] === this.does!.at && last[1] - last[0] < HOLD.pause; }
  private lines: DirectorInput['speaking'] = new Map();
  private does: { key: string; at: number; spans: Span[]; lively: boolean } | null = null;
  /** Who of them spoke last, while their line is up. */
  private speaker(of: readonly string[]): string | undefined { const line = (x: string) => this.b.speaking.get(x) ?? -Infinity; return of.filter(x => line(x) > -Infinity).sort((a, b) => line(b) - line(a))[0]; }
  private frame: Record<string, SampledEntity> = {};
  /** #10946: the scenes going on, told to the page's line at most once a second (twice while staying); and the scene the
   *  viewer stays on as the director's choice, or null. */
  scenes(input: DirectorInput, frame: Record<string, SampledEntity>, records: Record<string, Entity>, tick: number, dt: number, past: boolean): SubjectChoice | null {
    this.frame = frame;
    this.lines = input.speaking;
    const now = input.now, asked = channels.on, came = asked !== (this.staying?.id.slice(6) ?? null);
    if (now - this.scenesAt >= (asked ? STAYING_EVERY : SCENES_EVERY) || now < this.scenesAt) {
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
      const cost = ((globalThis as unknown as { __soulsScenesCost?: number[] }).__soulsScenesCost ??= []); cost.push(performance.now() - started); if (cost.length > 600) cost.shift();
    }
    const id = channels.on, scene = this.book.get(id);
    if (!id || !scene) { this.staying = null; return null; }
    const here = scene.members.filter(m => frame[m]);
    let on = this.staying?.id === 'scene:' + id ? this.staying : null;
    if (!on) {
      // a press (or the scene its people joined): the picture goes there at once, whatever was cut to a moment ago
      if (came) { this.b.stage?.leave(); this.b.cutClock = -Infinity; this.b.blank = null; this.b.refused = null; this.b.round = null; this.b.tracker.reset(); }
      this.waits = this.served = this.door = null;
      on = this.staying = { id: 'scene:' + id, focus: here.includes(scene.lead) ? scene.lead : here[0] ?? scene.lead, since: now, plain: -Infinity, tried: 0, view: null, plainAt: -Infinity, settled: false, sought: -Infinity, again: false, badAt: null, room: null, search: null, roomless: -Infinity, seen: new Map(), anew: -Infinity };
    }
    // (nobody of it is here any more: the last picture stays while the line counts down)
    if (!here.length) return this.b.choice?.kind === 'subjects' && this.b.choice.key === on.id ? this.b.choice : null;
    // (who still comes to a ride is filmed, also where the two are too far apart for one scene; a ride that set off, or for which
    // nobody comes any more, is shown with who sat in it first: the other may only stand at its door)
    if (this.waits && !this.stillWaits(frame, tick, dt, now)) this.overWaiting(frame, now);
    if (this.served && !this.aboard(this.served, frame)) this.served = null;
    if (!this.waits && !here.includes(on.focus)) { on.focus = here[0]; on.since = now; }
    // (Souls the planner films one at a time take turns, as long as the director holds one; a ride's shot stays with who sits in it)
    else if (!this.waits && !this.b.ride && !on.room && here.length > 1 && this.b.lastBeat?.kind === 'soul' && now - on.since >= this.of.maxHold) { on.focus = here[(here.indexOf(on.focus) + 1) % here.length]; on.since = now; }
    const c = scene.choice, members = [on.focus, ...here.filter(m => m !== on.focus)].slice(0, 6);
    return { kind: 'subjects', key: on.id, label: c.label, score: c.score, focus: on.focus, members, phase: c.phase, twoShot: c.twoShot && members.length === 2, tier: 1, why: 'stay' };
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
      at: [e.p[0], e.p[1] + tall(e) * .6, e.p[2]], walks: /^(walk|jog|run)/.test(e.activity ?? ''), fast, quiet: this.quiet(choice, now), says: !!speaker || this.begun(),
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
  mostSeen(): string | null { const on = this.staying; return this.waits ? this.waits.of : on && this.b.ride ? on.focus : on ? [...on.seen].sort((a, b) => b[1] - a[1])[0]?.[0] ?? on.focus : null; }
  /** Who said something a moment ago (the director's own window for a talk), and whether it was for everyone. */
  said() {
    const out = new Map<string, { private: boolean; ago: number }>(), hints = this.b.hints?.(), now = performance.now();
    if (hints) for (const [soulId, sp] of speakingNow) { const id = hints.soulEntity(soulId); if (id && now - sp.since < 40_000) out.set(id, { private: !!sp.private, ago: (now - sp.since) / 1000 }); }
    return out;
  }
  rows(now: number, live: readonly Scene[] = this.book.on(now)) {
    const names = distinctNames(live.map(s => ({ name: s.name.name, facts: s.facts })));
    return live.map((s, i) => ({ id: s.id, name: names[i], detail: s.name.detail, mine: s.facts.people.some(p => p.mine), idle: s.rank === 2, ended: false }));
  }
  /** #10946: the scene stayed on could not be filmed as asked: another of its Souls, and once each has been tried a plain view
   *  of it for a while. The scene itself is never left. */
  elsewhere(now: number) {
    const on = this.staying, here = this.b.choice?.kind === 'subjects' ? this.b.choice.members : [];
    if (!on) return;
    this.hold.lose(true); this.b.stage?.leave(); this.b.blank = null; this.b.lastPick = -Infinity;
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
    const plans = this.rooms!, f = this.frame, me = f[ids[0]], heads = ids.map(id => headOf(f[id])), p = (id: string) => f[id].p as [number, number, number];
    const mid = [0, 1, 2].map(i => heads.reduce((a, h) => a + h[i], 0) / heads.length), aim: [number, number, number] = [mid[0], mid[1] - .2, mid[2]];
    const ring = (y: number, far: readonly number[], n = 12) => far.flatMap(r => Array.from({ length: n }, (_, i): V3 => [aim[0] + Math.cos(me.yaw + i * 2 * Math.PI / n) * r, y, aim[2] + Math.sin(me.yaw + i * 2 * Math.PI / n) * r])).filter(q => plans.map.roomAt(q[0], q[1], q[2]) === Math.max(0, room));
    const lens = (at: readonly V3[], to = aim) => at.map(q => ({ position: [...q], target: to, fov: Math.min(LENS[1], Math.max(LENS[0], holds(q, to, heads, aspect) + 6, 360 / Math.PI * Math.atan(ROOM / off(q, to) / aspect))) }) as unknown as CameraPose);
    if (room === OPEN) {
      const wide = Math.max(...heads.map(h => Math.hypot(h[0] - aim[0], h[2] - aim[2]))); // (aimed at their middle, so that they are seen from head to foot: there is room, and the names stand by the feet; twice as many places as in a room: of four in a square every twelfth of the way round hides one)
      return lens(ring(Math.min(...ids.map(id => f[id].p[1])) + 1.6, [2.6, 3.6, 5].map(r => r + wide), 24), [mid[0], mid[1] - .75, mid[2]]); }
    const plan = plans.of(room)!, middle: [number, number, number] = [plan.cx, plan.y0, plan.cz];
    const out: { best: Vantage | null } = { best: null }, found: (Vantage | null)[] = [], one = ids[0];
    for (const _ of plans.bodyView(room, ids.map(p), null, me.yaw, [], this.b.people.filter(x => f[x] && !ids.includes(x)).flatMap(x => [...f[x].p]), out, null, null, aspect)) yield; found.push(out.best);
    for (const ask of [() => plans.corner(room, p(one), null, me.yaw), () => plans.insideView(room, p(one), null, me.yaw), ...ids.slice(0, 2).map(id => () => plans.nearView(room, p(id), f[id].yaw, seated(f[id]))), () => plans.corner(room, middle, null, null), () => plans.insideView(room, middle, null, null, true)]) { yield; found.push(ask()); }
    return lens([...found.flatMap(v => v ? [v.shot.anchor as V3] : []), ...ring(Math.min(plan.y0 + 1.6, plan.y1 - .25), [3.4, 2.4, 1.7])]);
  }
  /** The best place for these people: the likeliest first, and one from which a body takes little of the picture's height (`SMALL`) only where it shows clearly more; of two as good the one that shows the face of who speaks, and before all the face of who tells the others something; once none can be better than the best, nothing more is asked. */
  private *find(room: number, of: string[], aspect: number, back = 1, other: { at: Place; is: Judged; now: number } | null = null): Generator<undefined, Found> {
    // (`other`: only from a clearly other side of them than `at`, and none that shows them worse)
    const mid = this.middle(of), from = other?.at.pose.position as V3, way = (p: V3) => Math.atan2(p[2] - mid[2], p[0] - mid[0]), near = (p: V3, q: V3) => { const a = way(p) - way(q); return Math.abs(Math.atan2(Math.sin(a), Math.cos(a))) < HOLD.side; };
    const said = (x: string, s: number) => { const d = other!.now - (this.lines.get(x)?.at ?? -Infinity); return d >= 0 && d < s; };
    // (also in the pause between two lines, and who spoke before the last one: they are the two who talk)
    const talk = other && of.some(x => said(x, TALK)) ? of.filter(x => said(x, 2 * TALK)) : [], pair = talk.length > 1 ? talk : talk.length && of.length === 2 ? of : [];
    // (who of two stands to the left, seen from there)
    const left = (p: V3, a: string, b: string) => { const x = this.frame[a].p, y = this.frame[b].p; return (x[0] - p[0]) * (y[2] - p[2]) - (x[2] - p[2]) * (y[0] - p[0]) > 0; };
    const kept = (v: CameraPose) => { const p = v.position as V3; return (pair.every((x, i) => !i || left(p, pair[i - 1], x) === left(from, pair[i - 1], x)) ? SIDES : 0) - (other?.at.before && near(p, other.at.before) ? BEFORE : 0); };
    const speaker = this.speaker(of), teller = this.teller(of), shows = (v: CameraPose, x: string | undefined) => !!x && turned(this.frame[x], v.position as V3) > .2;
    const front = (v: CameraPose) => { const t = of.map(x => turned(this.frame[x], v.position as V3)); return !!teller && t[of.indexOf(teller)] > FRONT && t.filter(x => x <= -.35).length <= Math.max(0, of.length - 3) && this.judge(v, [teller], aspect, false).seen ? FRONTAL : 0; }; // (and in the picture)
    // (the face of who tells before those of all who listen, but nobody hidden for it)
    const told = (v: CameraPose) => (shows(v, speaker) ? .1 : 0) + (shows(v, teller) ? of.length - 1 + (other ? 0 : front(v)) : 0);
    const small = (v: CameraPose) => 1.75 / (2 * off(v.position as V3, v.target as V3) * Math.tan(v.fov * Math.PI / 360)) < SMALL ? .25 - told(v) : -told(v), worse = (v: CameraPose) => small(v) - (other ? kept(v) : 0);
    const all = (yield* this.places(room, of, aspect)).filter(v => !other || !near(v.position as V3, from)).map(pose => ({ pose, most: this.judge(pose, of, aspect, false, back).worth - worse(pose) })).sort((a, b) => b.most - a.most);
    let top: Found = null, rank = 0;
    for (const { pose, most } of all) {
      if (top && most <= rank) break;
      yield; if (!this.b.rendered.clear(pose.position, .25)) continue;
      const j = this.judge(pose, of, aspect, true, back), r = j.worth - worse(pose); if (other && (j.seen < other.is.seen || j.worth < other.is.worth * AS_GOOD)) continue; if (!top || r > rank) { top = { pose, of, ...j }; rank = r; }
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
  /** #11512: they have no other side: once, slowly nearer (`NEARER`), as far as every head stays whole and every name clear of the page's bar with the lens as it is; there it stays till the next cut. */
  private nearer(at: Place, ids: readonly string[], aspect: number, now: number): void {
    const p = at.pose.position as V3, to = at.pose.target as V3, heads = ids.map(id => headOf(this.frame[id])), bar = BAR[aspect < 1 ? 1 : 0];
    // (nor does a name that can be read go under the page's bar)
    const plate = (q: V3, i: number) => down(q, to, at.pose.fov, [heads[i][0], heads[i][1] + PLATE[seated(this.frame[ids[i]]) ? 0 : 1], heads[i][2]]), named = (q: V3) => ids.every((_, i) => plate(p, i) < bar || plate(q, i) >= bar);
    const fits = (q: V3) => holds(q, to, heads, aspect) <= at.pose.fov && heads.every(h => off(q, h) > 1.3) && named(q) && this.b.rendered.clear(q, .25);
    const on = at.goes ? undefined : this.b.rendered.drawn(() => [.2, .14, .07].map(k => at3(p, to, k)).find(fits)); if (on) at.goes = { from: p, to: on, at: now };
  }
  /** #10946: a scene in a room: the best place for all of its people there at once, kept, the camera turning after them, until they are gone or hidden; then,
   *  after some seconds, the best one by then, with a cut. The planner is not asked. Null: they are in no room. */
  roomShot(choice: SubjectChoice, frame: Record<string, SampledEntity>, now: number, roots: readonly THREE.Object3D[], aspect: number, dt: number): { pose: CameraPose; shot: string; planned?: undefined; round?: undefined; held?: true } | null {
    const on = this.staying, plans = this.rooms, r = this.b.rendered, here = choice.members.filter(id => frame[id]);
    if (!on || !plans || !here.length || now < on.roomless) return null;
    // (somebody is somewhere else from one picture to the next, a viewer who jumps ahead in the past say: the place is over)
    const p = frame[here[0]].p as unknown as V3, then = on.stood; on.stood = { id: here[0], p: [...p] }; if (then?.id === here[0] && off(then.p, p) > JUMP) { on.room = on.search = null; on.left = undefined; }
    const fresh = now - this.cutAt < BLIND, blind = (v: CameraPose | null | undefined) => !v || !r.drawn(() => this.judge(v, here, aspect)).seen, stands = (since: number, v: CameraPose | null | undefined) => now - since < STANDS && (now - since < BLIND || !blind(v));
    if (on.left !== undefined && (fresh || stands(on.left, this.b.onScreen) || now - this.cutAt < HOLD.shot && !blind(this.b.onScreen))) return null;
    const roomOf = (id: string) => plans.map.roomAt(frame[id].p[0], frame[id].p[1] + 1, frame[id].p[2]), was = on.room, wait = now - this.slowPage < 1 ? SLOW : JUDGED, still = here.filter(id => !roomOf(id) && !/^(walk|jog|run)/.test(frame[id].activity ?? ''));
    const within = (room: number) => room === OPEN ? still.length > 1 ? still : [] : here.filter(id => roomOf(id) === room), first = () => roomOf(here[0]) || (still.length > 1 ? OPEN : 0);
    const from = performance.now(), who = (of: readonly string[]) => [...of].sort().join(); let cut = false, listed = false;
    if (on.search && (on.search.room !== (was && within(was.room).length ? was.room : first()) || on.search.ids.some(id => !frame[id]))) on.search = null;
    if (was) was.empty = within(was.room).length ? null : was.empty ?? now; // (seen at every picture: who steps again and again isn't gone)
    // (an empty room is left at the picture that shows none of them any more, not at the next look; one that still shows them, through a door say, after WORSE)
    const gone = !!was && was.room !== OPEN && was.empty != null && !on.search && now >= (was.again ?? 0) && !fresh && (now - was.empty >= WORSE && now - this.cutAt >= STANDS || blind(was.pose));
    if (!on.search && (!was || gone || now - was.judged >= wait)) {
      let room = was?.room ?? first(), ids = within(room);
      let is: Judged = { seen: 0, worth: 0 }, search = !was, back = 1, partly = false, side = false;
      if (was) {
        if (now - was.listed >= 5) { r.prepare(roots); was.listed = now; } was.judged = now; is = r.drawn(() => this.judge(was.pose, ids, aspect));
        // (who has come since is judged with them: shown already, they are no reason for another place)
        // (nor do all of them turn their backs to it: seen side on at first, that is worth hardly less)
        const backs = ids.length > 0 && ids.every(id => turned(frame[id], was.pose.position as V3) < -.35);
        if (backs) { back = BACK; is = { ...is, worth: is.worth - (1 - BACK) * is.seen }; }
        if (backs || who(ids) !== was.who || is.worth < was.worth * .6) was.badAt ??= now; else was.badAt = null;
        // (while as many are seen as before, somebody who turns about say, a shot has its time)
        search = was.badAt !== null && now - was.badAt >= WORSE && (is.seen < was.seen || now - was.since >= HOLD.turns);
        // (nobody of them is here, or stands: all take a step at once, say. That counts by itself, or a picture that was worse before is given up for it at once. In a room there is nothing to
        // wait for once none of them can be seen)
        if (!ids.length) search = room === OPEN ? now - was.empty! >= WORSE : gone;
        // (a place shows only some of them, the best there was then: one worth clearly more is taken once there is one, more people alone are no reason)
        if (!search && was.badAt === null && is.seen < ids.length && now - was.all >= PARTLY && !ids.some(id => /^(walk|jog|run)/.test(frame[id].activity ?? ''))) { search = partly = true; was.all = now; back = BACK; is = r.drawn(() => this.judge(was.pose, ids, aspect, true, BACK)); }
        // (#11512: its time is up: another side of the same people, not in the middle of a line or a throw)
        const over = now - Math.max(was.since, was.sideAt) - (this.quiet(choice, now) ? HOLD.quiet : HOLD.least);
        if (!search && was.badAt === null && over >= (this.speaker(ids) || this.begun() ? HOLD.pause : 0)) { search = side = true; was.sideAt = now; }
        if (search && !ids.length) { room = first(); ids = within(room); }
      }
      if (search) {
        if (!room || room !== OPEN && !plans.of(room)) { on.room = null; if (was) on.left = now; return null; }
        if (!was) { r.prepare(roots); listed = true; }
        on.search = { room, ids, is, partly, side, steps: this.find(room, ids, aspect, back, side ? { at: was!, is, now } : null) };
      }
    }
    if (on.search) {
      const { room, ids, is, partly, side, steps } = on.search, none = !was && !this.b.onScreen, best = listed && !none ? null : this.goOn(steps, from, none);
      // (not at its end, or the scene was listed on this picture: what is on screen stands; the first place in a room is waited for on the picture before)
      if (best?.done) {
        on.search = null;
        const top = best.value; if (!top && !partly && !side) { on.room = null; on.roomless = now + 5; return null; }
        const better = !!top && (!was || side || room !== was.room || top.worth > is.worth * 1.3 || !partly && top.seen > is.seen);
        if (top && !top.seen && (was ? was.room !== OPEN && was.empty != null : on.left !== undefined)) { // (shows nobody either: what is on screen stands; an empty room not for ever)
          if (!was) { on.roomless = now + JUDGED; return null; }
          if (now - was.empty! >= HOLD.turns) { on.room = null; on.left = now; on.roomless = now + 5; return null; } was.again = now + JUDGED;
        } else if (better) { on.left = undefined; on.room = { room, pose: top.pose, turn: { look: top.pose.target as V3, middle: this.middle(top.of), v: null, was: this.middle(top.of), goes: [0, 0, 0] }, since: now, who: who(ids), of: top.of, seen: top.seen, worth: top.worth, judged: now, listed: was?.listed ?? now, badAt: null, all: now, sideAt: now, before: was ? was.pose.position as V3 : null }; cut = true; this.b.stage?.leave(); }
        // (nothing better: it stands; while it is worth less than it was, that is asked again when its time is up)
        else if (side) this.nearer(was!, ids, aspect, now);
        else if (!partly) {
          if (ids.some(id => !was!.of.includes(id))) { const middle = this.middle(ids); was!.of = ids; was!.worth = is.worth; was!.turn = { ...was!.turn, look: was!.pose.target as V3, middle, was: middle }; }
          Object.assign(was!, { since: now, who: who(ids), seen: is.seen, badAt: null });
        }
      } else if (!was) { // (a room was left: the planner films on meanwhile)
        if (on.left !== undefined) return null; this.b.framing = this.b.rundownHeld(); return { pose: this.b.onScreen!, shot: `${choice.label}:hold`, held: true }; }
    }
    // (a plain view from before is over too: the planner starts anew after a place)
    on.badAt = null; on.plain = -Infinity; on.view = null;
    const at = on.room!, way = at.goes, k = way ? Math.min(1, (now - way.at) / NEARER) : 1; if (way) at.pose = { ...at.pose, position: at3(way.from, way.to, k * k * k * (k * (6 * k - 15) + 10)) };
    if (!cut) this.turnAfter(at, at.of.filter(id => within(at.room).includes(id)), dt); this.b.opening = null; this.b.blank = null; this.b.staged = choice.focus;
    this.b.framing = { path: 'view', id: `${choice.key}|room|${(way?.from ?? at.pose.position as V3).map(x => x.toFixed(1))}`, cut, key: choice.key, why: 'stay', tier: 1, souls: here, move: 'still' };
    return { pose: at.pose, shot: `${choice.label}:room` };
  }
  /** #11109: automatic, the planner cuts to several who stand or sit together outdoors: the place the search finds for them, if it
   *  shows more of them than the planner's own, for as long as that framing lasts; the picture before stands while it is looked
   *  for. Null: the planner's, as it is. */
  groupShot<T extends { pose: CameraPose; shot: string; planned?: { cut: boolean } }>(made: T, frame: Record<string, SampledEntity>, now: number, roots: readonly THREE.Object3D[], aspect: number, dt: number): T | { pose: CameraPose; shot: string; planned?: undefined; held: true } {
    const f = this.b.framing!, r = this.b.rendered, plans = this.rooms;
    // (another kind of shot came between: that one's place is over)
    if (this.group && now - this.group.asked > .5) this.group = null;
    const was = this.group; if (was) was.asked = now;
    const still = (id: string) => !!frame[id] && !/^(walk|jog|run)/.test(frame[id].activity ?? '') && !plans!.map.roomAt(frame[id].p[0], frame[id].p[1] + 1, frame[id].p[2]);
    const as = (pose: CameraPose, cut: boolean) => { this.b.framing = { ...f, cut }; return { ...made, pose, planned: { ...made.planned!, cut } }; };
    // (another framing of the same people: the place stands)
    if (was?.at && this.b.lastBeat?.kind === 'scene' && f.souls.length === was.ids.length && f.souls.every(id => was.ids.includes(id))) was.id = f.id;
    if (was?.id !== f.id) {
      // (from its place to the planner's next picture is a cut, however near)
      this.group = null; const cut = f.cut || !!was?.at;
      if (!cut || !plans || !this.outdoors || this.b.lastBeat?.kind !== 'scene' || f.souls.length < 2 || !f.souls.every(still)) return was?.at ? as(made.pose, true) : made;
      this.frame = frame; r.prepare(roots); this.group = { id: f.id, ids: [...f.souls], steps: this.find(OPEN, [...f.souls], aspect), at: null, asked: now };
      if (this.b.onScreen) { this.b.framing = this.b.rundownHeld(); return { pose: this.b.onScreen, shot: `${made.shot}:hold`, held: true }; }
    }
    const g = this.group; if (!g) return made;
    this.frame = frame;
    if (g.steps) {
      const best = this.goOn(g.steps, performance.now(), !this.b.onScreen);
      if (!best.done) { this.b.framing = this.b.rundownHeld(); return { pose: this.b.onScreen!, shot: `${made.shot}:hold`, held: true }; }
      const top = best.value, own = r.drawn(() => this.judge(made.pose, g.ids, aspect)); g.steps = null;
      if (top && top.worth > own.worth) { const middle = this.middle(g.ids); g.at = { room: OPEN, pose: top.pose, turn: { look: top.pose.target as V3, middle, v: null, was: middle, goes: [0, 0, 0] }, since: now, who: '', of: g.ids, seen: top.seen, worth: top.worth, judged: now, listed: now, badAt: null, all: now, sideAt: now, before: null }; }
      return as(g.at?.pose ?? made.pose, true);
    }
    const at = g.at; if (!at) return made;
    if (now - at.judged >= JUDGED) {
      if (now - at.listed >= 5) { r.prepare(roots); at.listed = now; } at.judged = now;
      if (!g.ids.every(still) || r.drawn(() => this.judge(at.pose, g.ids, aspect)).worth < at.worth * .6) at.badAt ??= now; else at.badAt = null;
      if (at.badAt !== null && now - at.badAt >= WORSE) { g.at = null; return as(made.pose, true); }
    }
    this.turnAfter(at, g.ids.filter(id => frame[id]), dt); return as(at.pose, false);
  }
  /** Whether automatic does so (not yet: it is measured by itself first); the framing it is for, the search, the place. */
  outdoors = false; private group: { id: string; ids: string[]; steps: Search['steps'] | null; at: Place | null; /** When the planner's picture last came by. */ asked: number } | null = null;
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
        const worth = (v: { p: V3; fov: number; room: number }) => v.room * .3 + ids.reduce((sum, id, i) => sum + (i > 5 || !this.open(v.p, heads[i]) || this.coveredFrom(v.p, id) ? 0 : (turned(frame[id], v.p) > 0 ? 2 : 1) * (id === speaker ? 2 : 1)), 0);
        return all.map((v, i) => ({ ...v, i, worth: worth(v) })).sort((x, y) => y.worth - x.worth || x.i - y.i)[0] ?? null;
      });
      if (!best && !on.view) return null;
      if (best) { cut = true; on.view = { position: best.p, target: aim, fov: best.fov }; }
    }
    const view = cut ? on.view! : on.view = { ...on.view!, target: at3(on.view!.target as V3, aim, Math.min(1, dt / 1.5)) };
    this.b.opening = null; this.b.blank = null; this.b.staged = choice.focus;
    this.b.framing = { path: 'view', id: `${choice.key}|plain|${view.position.map(x => x.toFixed(1))}`, cut, key: choice.key, why: 'stay', tier: 1, souls: choice.members, move: 'still' };
    return { pose: view, shot: `${choice.label}:plain` };
  }
  /** Who sits in a ride that waits for who else of the scene, and when that one last came nearer. `served`: whose ride was waited
   *  for in vain, once is enough while they sit in it. `door`: the ride somebody got into, where it stood then. */
  private waits: { of: string; who: string; came: number } | null = null; private served: string | null = null; private door: { of: string; at: V3; last: number } | null = null;
  private aboard(id: string, frame: Record<string, SampledEntity>): CarrierPose | null { return frame[id] ? this.of.ridingCarrier(frame[id].p, this.b.hints?.().carriers ?? []) : null; }
  /** Where somebody is as far ahead as the page knows, about a second, and in how many seconds. */
  private soon(id: string, tick: number, dt: number): { s: number; p: number[] } | null { const [s, ...p] = futureOf(this.b.hints?.().chunks ?? [], id, tick, dt).slice(-4); return p.length ? { s, p } : null; }
  private steps(id: string, frame: Record<string, SampledEntity>, tick: number, dt: number): boolean { const p = frame[id].p, then = this.soon(id, tick, dt)?.p; return !!then && Math.hypot(then[0] - p[0], then[2] - p[2]) > BOARDING.step; }
  private comes(id: string, ride: CarrierPose, frame: Record<string, SampledEntity>, tick: number, dt: number): boolean {
    const p = frame[id]?.p, then = p && this.soon(id, tick, dt), far = (q: readonly number[]) => Math.hypot(q[0] - ride.p[0], q[2] - ride.p[2]);
    if (!then || far(p) > BOARDING.near || Math.abs(p[1] - ride.p[1]) > BOARDING.level) return false;
    return far(p) - far(then.p) > BOARDING.nearer * then.s || !!this.of.ridingCarrier(then.p, [ride]);
  }
  /** The ride somebody sits in has set off: from where it stood when they got in, or by the end of what the page knows. */
  private setsOff(id: string, ride: CarrierPose, tick: number, dt: number, now: number): boolean {
    const of = `${id} ${ride.id}`, d = this.door?.of === of && now >= this.door.last && now - this.door.last < 1 ? this.door : this.door = { of, at: [...ride.p] as unknown as V3, last: now }, then = ride.id ? this.soon(ride.id, tick, dt)?.p : null; d.last = now;
    return off((then ?? ride.p) as unknown as V3, d.at) > BOARDING.off || off(ride.p as V3, d.at) > BOARDING.off;
  }
  /** How long the picture before the ride's stands by now, if it is one of this scene. */
  private stood(now: number): number { return this.b.rundownHeld()?.key === this.staying!.id ? now - this.cutAt : Infinity; }
  /** The ride still stands there, and that one still comes or gets in (or the picture of them is too young to be left). */
  private stillWaits(frame: Record<string, SampledEntity>, tick: number, dt: number, now: number): boolean {
    const w = this.waits, ride = w && this.aboard(w.of, frame), age = this.stood(now);
    if (!w || !ride || !frame[w.who]) return false;
    const gone = this.setsOff(w.of, ride, tick, dt, now);
    if (age < BOARDING.least) return true;
    if (gone || now < w.came) return false;
    const is = this.aboard(w.who, frame); if (!is && this.comes(w.who, ride, frame, tick, dt)) w.came = now;
    return age < BOARDING.stands || now - w.came < BOARDING.pause && (!is || this.steps(w.who, frame, tick, dt));
  }
  /** The wait is over: the camera is on the first of them again. */
  private overWaiting(frame: Record<string, SampledEntity>, now: number): void { const w = this.waits!, on = this.staying!; this.waits = null; if (!this.aboard(w.who, frame)) this.served = w.of; if (frame[w.of]) { on.focus = w.of; on.since = now; } }
  /** The one the camera is on sits in a ride: the picture stays on the ground while they still get in (or out), or somebody else of the scene is
   *  on the way to it (then with that one), and for its own time. The ride's shot begins when all are in, when it sets off, or when
   *  nobody comes any more; only what was cut to a moment ago stands `least` s all the same. */
  boarding(ride: CarrierPose, focus: string, frame: Record<string, SampledEntity>, tick: number, dt: number, now: number): boolean {
    const on = this.staying!;
    if (this.waits && (this.waits.of === focus || this.waits.who === focus)) {
      if (this.stillWaits(frame, tick, dt, now)) return true;
      // (the camera was on the second: it is chosen anew at the next picture, for the first; what follows is asked of that one)
      const second = this.waits.who === focus; this.overWaiting(frame, now); if (second) { this.b.lastPick = -Infinity; return true; }
    }
    const gone = this.setsOff(focus, ride, tick, dt, now), age = this.stood(now);
    if (age < BOARDING.least) return true;
    if (gone) return false;
    if (this.steps(focus, frame, tick, dt)) return true;
    const who = this.served === focus ? undefined : this.book.get(on.id.slice(6))?.members.find(id => id !== focus && !this.aboard(id, frame) && this.comes(id, ride, frame, tick, dt));
    if (who) { this.waits = { of: focus, who, came: now }; on.focus = who; on.since = now; return true; }
    return age < BOARDING.stands;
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
