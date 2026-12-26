// #10946: Broadcast while its scenes are channels: what goes on, told to the page's line; the scene the viewer stays on, as the
// director's choice; its calm picture (scene-hold.ts), its plain view, and a ride's other sides. A piece of its own (scenes.ts),
// loaded once the line is due: until then Broadcast is as it was. It reads and turns Broadcast's own state (`b`), as one with it.
import type * as THREE from 'three';
import type { CameraPose } from '../../../mars/viewer/engine/camera/shots.ts';
import type { SampledEntity } from '../../../mars/viewer/engine/take/replay.ts';
import type { Entity } from '../../../mars/viewer/engine/world/types.ts';
import { speakingNow } from './dialogue-speaking.ts';
import { liftHorizon } from './broadcast-horizon.ts';
import type { inFrame, WorldBroadcast } from './WorldBroadcast.ts';
import type { activityScore, candidates, DirectorInput, SubjectChoice } from './WorldDirector.ts';
import { besides, goingRound, HOLD, otherSide, RIDE_ANEW, SceneHold, type HeldView, type RideSide } from './scene-hold.ts';
import { channels, groupScenes, SceneBook, type Scene } from './scene-channels.ts';
import { distinctNames, sceneName, SceneReader } from './scene-names.ts';
import { buildNodes } from './v2-engine/creator-build.ts';
import { entityOf } from './v2-engine/bridge.ts';
import type { NodeRec } from './v2-engine/source/source.ts';
import type { RoomPlans, Vantage } from './camera/interior.ts';

/** #10946: how often the scenes are worked out (s) while the page shows their line, and while the viewer stays on one; how
 *  long the picture may hold before the scene stayed on is shown plainly, and how long it is shown so. */
const SCENES_EVERY = 1, STAYING_EVERY = .5, STAY_WAIT = .6, PLAIN_HOLD = HOLD.quiet, PLAIN_TRIES = 2, FAST = 3.5, SLOWER = 2.5, WAY_WAIT = 2.5, SLOW = 1, WIDEST = 62;
/** A scene's row while only the number of scenes is shown. */
const bare = (s: Scene) => ({ id: s.id, name: '', detail: '', mine: false, idle: s.rank === 2, ended: false });

/** What Broadcast hands over of itself and its director: imported here, both would leave the page's first file for one that
 *  every piece shares. */
export type Handed = { activityScore: typeof activityScore; candidates: typeof candidates; inFrame: typeof inFrame; maxHold: number; fov: number };

type V3 = readonly [number, number, number];
const off = (a: V3, b: V3) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const at3 = (a: V3, b: V3, k: number): [number, number, number] => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
const tall = (s: SampledEntity) => s.activity === 'sit' ? 1.35 : 1.75, headOf = (s: SampledEntity): [number, number, number] => [s.p[0], s.p[1] + tall(s) * .92, s.p[2]];
/** How far somebody turns to a place: 1 into it, 0 side on, -1 their back. */
const turned = (s: SampledEntity, p: V3) => { const dx = p[0] - s.p[0], dz = p[2] - s.p[2]; return (dx * Math.cos(s.yaw) + dz * Math.sin(s.yaw)) / Math.max(.01, Math.hypot(dx, dz)); };
/** The lens (degrees tall) that holds all these heads from `p`, looking at `to`. */
const holds = (p: V3, to: V3, heads: readonly V3[], aspect: number) => { const way = Math.atan2(to[2] - p[2], to[0] - p[0]); return 2 * 180 / Math.PI * Math.max(...heads.map(h => { const d = Math.max(.3, Math.hypot(h[0] - p[0], h[2] - p[2])), a = Math.atan2(h[2] - p[2], h[0] - p[0]) - way; return Math.atan((Math.abs(Math.tan(Math.max(-1.4, Math.min(1.4, Math.atan2(Math.sin(a), Math.cos(a)))))) + .35 / d) / aspect); })); };
/** The indoor camera's choice (camera/interior.ts); `bodyView`: the one for several people at once, where the page has it. */
type Rooms = Pick<RoomPlans, 'map' | 'look' | 'corner' | 'insideView' | 'nearView' | 'of'> & { most?: number;
  bodyView?(room: number, bodies: readonly V3[], entry: null, front: number | null, avoid: readonly never[], others: readonly number[], out: { best: Vantage | null }, from: null, clear: null, aspect: number): Iterable<unknown> };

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
  slowAt = -Infinity; slowListed = -Infinity;
  scenesAt = -Infinity;
  staying: { id: string; focus: string; since: number; plain: number; tried: number; view: CameraPose | null;
    /** Since when it is shown plainly; the planner's own shot came soon after; how long each of its Souls was the one shown, s. */
    plainAt: number; settled: boolean; /** The plain view is looked for because they show their backs: one without a face is none. */ back: boolean; /** When a plain view was last looked for; the plain view is the wide one; when a bad picture last changed the view; since when it is bad. */ sought: number; wide: boolean; mended: number; badAt: number | null; seen: Map<string, number>; /** When the planner was last asked for another framing of them. */ anew: number;
    /** The Soul shown, where it was a frame ago, and how fast it goes, m/s. */ went?: { id: string; p: number[]; v: number; fast: boolean } } | null = null;
  /** The page shows the line; and another scene is asked for than the one that is on. */
  get wanted(): boolean { return channels.wanted; }
  get turned(): boolean { return channels.wanted && channels.on !== (this.staying?.id.slice(6) ?? null); }
  /** Broadcast begins anew. (Whether the line is shown now or not: in Follow it is not, and what was stayed on is over all the same.) */
  reset(): void { this.staying = null; this.hold.reset(); this.holdOn = ['', '']; this.steadied = false; this.sight = this.path = null; this.book.clear(); this.scenesAt = -Infinity; if (channels.wanted) channels.automatic(); }
  /** Nobody is there. */
  nobody(now: number): void { if (!channels.wanted) return; channels.hear(this.book.on(now).length ? this.rows(now) : [], null); this.staying = null; }
  /** Whether the plain view is due a try before the planner's; whether the planner is asked for another framing of the same
   *  people (their shot has stood its longest); whether the picture has waited long enough, and is a plain view now. */
  plainly(now: number): boolean { return !!this.staying && now - this.staying.plainAt >= PLAIN_TRIES; }
  stoodLong(now: number): boolean { const on = this.staying; if (!on || this.hold.age(now) < HOLD.long || now - on.anew < HOLD.quiet) return false; on.anew = now; return true; }
  waited(seconds: number, now: number): boolean { const on = this.staying; if (!on || seconds < STAY_WAIT) return false; on.plain = now + PLAIN_HOLD; on.plainAt = now; return true; }
  /** The picture on its way to the screen: while the viewer stays, its shots last longer and change calmly (a ride's shot is one
   *  long one already); null: as Broadcast has it. */
  picture(pose: CameraPose | null, held: boolean, planned: boolean, cut: boolean, frame: Record<string, SampledEntity>, aspect: number, now: number, dt: number): CameraPose | null {
    const b = this.b;
    if (!this.staying || b.framing?.path === 'ride') { if (this.steadied && b.framing && !held) b.framing = { ...b.framing, cut: true }; this.hold.reset(); this.steadied = false; this.sight = this.path = null; return null; }
    return pose && b.framing ? this.calmly(pose, cut, planned, frame, aspect, now, dt) : null;
  }
  /** Nothing stands between a place and somebody's head. */
  private open(p: V3, head: V3): boolean { return this.b.rendered.reach(p, head) >= off(p, head) - .6; }
  /** Under a roof, or a floor above. */
  private under(p: V3): boolean { return this.b.rendered.reach(p, [p[0], p[1] + 40, p[2]]) < 39; }
  /** The rooms and the indoor camera's places in them, once the page has them. */
  private get rooms(): Rooms | null { return (this.b.stage as unknown as { follow?: { interior?: { plans?: Rooms } } } | null)?.follow?.interior?.plans ?? null; }
  /** Whether a place is in a room (by the map; without one, whether something is over it). Asked for somebody's chest or a lens. */
  private indoors(p: V3): boolean { const r = this.rooms; return r ? r.map.roomAt(p[0], p[1], p[2]) !== 0 : this.under(p); }
  /** They are in a room and this place is not: through a door one sees half a head. (Without a map it is not known, and no rule.) */
  private outside(p: V3, chest: V3): boolean { return !!this.rooms && this.indoors(chest) && !this.indoors(p); }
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
    if (!this.staying || !this.sight || now - this.slowAt < SLOW && now >= this.slowAt) return;
    if (now - this.slowListed >= 5 || now < this.slowListed) { this.b.rendered.prepare(roots); this.slowListed = now; return; }
    this.slowAt = now; this.b.rendered.drawn(() => this.look(9));
  }
  /** The picture shows nobody, or the one it is about is hidden: first the planner's own view, then the plain one, then the wide
   *  one, which stays. One change in `HOLD.turns` s at most: a scene nobody can see into is no reason to cut on and on. */
  unseen(now: number, back = false): void {
    const on = this.staying; if (!on || now - on.mended < HOLD.turns) return;
    const s = this.sight, plain = now < on.plain;
    if (plain && on.wide) { on.plain = now + PLAIN_HOLD; return; }
    on.mended = now; on.badAt = null; if (!back) this.hold.lose(); this.b.blank = null;
    // (the camera stands on a view of its own, and the planner's is another that shows them)
    if (!plain && this.steadied && s?.shows && off(s.eye, s.other) > .5 && !this.coveredFrom(s.other, s.of) && !this.outside(s.other, [s.head[0], s.head[1] - .5, s.head[2]]) && !back) return;
    on.back = back; on.wide ||= plain; on.plain = now + PLAIN_HOLD; on.plainAt = -Infinity; on.tried = 0; on.view = null; if (!back) this.b.stage?.leave();
  }
  /** Somebody else stands between a place and this one's head. */
  private coveredFrom(p: V3, id: string): boolean { const f = this.frame, me = f[id] && headOf(f[id]); return !!me && this.b.people.some(x => x !== id && f[x] && besides(headOf(f[x]), p, me) < .25); }
  /** Who of them spoke last, while their line is up. */
  private speaker(of: readonly string[]): string | undefined { const line = (x: string) => this.b.speaking.get(x) ?? -Infinity; return of.filter(x => line(x) > -Infinity).sort((a, b) => line(b) - line(a))[0]; }
  private frame: Record<string, SampledEntity> = {};
  /** #10946: the scenes going on, told to the page's line at most once a second (twice while staying); and the scene the
   *  viewer stays on as the director's choice, or null. */
  scenes(input: DirectorInput, frame: Record<string, SampledEntity>, records: Record<string, Entity>, tick: number, dt: number, past: boolean): SubjectChoice | null {
    this.frame = frame;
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
      on = this.staying = { id: 'scene:' + id, focus: here.includes(scene.lead) ? scene.lead : here[0] ?? scene.lead, since: now, plain: -Infinity, tried: 0, view: null, plainAt: -Infinity, settled: false, back: false, sought: -Infinity, wide: false, mended: -Infinity, badAt: null, seen: new Map(), anew: -Infinity };
    }
    // (nobody of it is here any more: the last picture stays while the line counts down)
    if (!here.length) return this.b.choice?.kind === 'subjects' && this.b.choice.key === on.id ? this.b.choice : null;
    if (!here.includes(on.focus)) { on.focus = here[0]; on.since = now; }
    // (Souls the planner films one at a time take turns, as long as the director holds one)
    else if (here.length > 1 && this.b.lastBeat?.kind === 'soul' && now - on.since >= this.of.maxHold) { on.focus = here[(here.indexOf(on.focus) + 1) % here.length]; on.since = now; }
    const c = scene.choice, members = [on.focus, ...here.filter(m => m !== on.focus)].slice(0, 6);
    return { kind: 'subjects', key: on.id, label: c.label, score: c.score, focus: on.focus, members, phase: c.phase, twoShot: c.twoShot && members.length === 2, tier: 1, why: 'stay' };
  }
  /** #10946: the picture while the viewer stays: the shot on screen for its time, then what Broadcast shows by then. */
  calmly(view: CameraPose, cut: boolean, planned: boolean, frame: Record<string, SampledEntity>, aspect: number, now: number, dt: number): CameraPose | null {
    const on = this.staying!, choice = this.b.choice, was = this.b.rundownHeld(), asked = this.b.framing!, fresh = this.holdOn[0] !== on.id;
    if (choice?.kind !== 'subjects' || choice.key !== on.id) return null;
    if (fresh || on.settled) this.hold.reset();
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
    const chest: [number, number, number] = [e.p[0], e.p[1] + 1, e.p[2]];
    // (the planner's place is another than the one looked at: not known, till it is looked at; on a page that never looks, not for ever)
    const place = view.position as V3, known = !!kept && kept.shows !== null && off(kept.from, place) < .7, asked0 = kept && kept.shows === null ? kept.asked : now;
    const sight = this.sight = { of: first, eye: place, head, seen: kept?.seen ?? true, other: place, shows: known ? kept!.shows : now - asked0 >= WAY_WAIT ? true : null, from: known ? kept!.from : place, asked: asked0 };
    const out = this.hold.step({ now, dt, view: { position: view.position, target: planned ? view.target : liftHorizon(view.position, view.target), fov: view.fov } as HeldView, change: cut ? 'cut' : asked.id !== this.holdOn[1] ? 'framing' : null,
      at: [e.p[0], e.p[1] + tall(e) * .6, e.p[2]], walks: /^(walk|jog|run)/.test(e.activity ?? ''), fast, quiet: choice.phase === 'idle' && !choice.members.some(x => now - (this.b.speaking.get(x) ?? -Infinity) < 20),
      sees: v => { sight.eye = v.position; return this.of.inFrame(v as unknown as CameraPose, aspect, head) && sight.seen; }, blind: this.outside(place, chest) || (sight.shows === null ? null : !sight.shows),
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
    // (nobody to be seen, the one it is about hidden by another body, or nobody's face, for a while: the hold has left it if the planner's
    // view is better; the plain view may be, where it is not. From outside into their room: hardly for a moment)
    const hidden = !this.of.inFrame(out.view as unknown as CameraPose, aspect, head) || !sight.seen || covered(out.view), peeps = this.outside(out.view.position as V3, chest), plain = now < on.plain;
    if (hidden || peeps || !plain && faces(out.view) < -.35) { on.badAt ??= now; if (now - on.badAt >= (peeps ? HOLD.lost : HOLD.covered + 1)) this.unseen(now, !hidden && !peeps); } else { on.badAt = null; if (!plain) on.wide = false; }
    // (the shot on screen goes on in the rundown while it is held; what is moved to is Broadcast's)
    this.b.framing = out.own && this.hold.still && was?.key === on.id ? { ...was, cut: false } : { ...asked, cut: out.cut };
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
    return live.map((s, i) => ({ id: s.id, name: names[i], detail: s.name.detail, mine: s.facts.people.some(p => p.mine), idle: s.rank === 2, ended: false }));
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
  /** Where the indoor camera would stand for these people in their room (camera/interior.ts): it knows the walls, the doors and the
   *  things in it. None: they are in no room, or the page has no map yet. Its lines are asked of the query that runs now. */
  private roomPlaces(ids: readonly string[], wide: boolean, aspect: number): Vantage[] {
    const plans = this.rooms, f = this.frame, me = f[ids[0]!];
    const room = me && plans ? plans.map.roomAt(me.p[0], me.p[1] + 1, me.p[2]) : 0, plan = plans && room ? plans.of(room) : null;
    if (!plans || !plan) return [];
    const { look, most } = plans, out: { best: Vantage | null } = { best: null }, some = (...v: (Vantage | null)[]) => v.filter(x => !!x);
    plans.look = (ax, ay, az, bx, by, bz) => this.b.rendered.reach([ax, ay, az], [bx, by, bz]) >= off([ax, ay, az], [bx, by, bz]) - .05;
    try {
      const middle: [number, number, number] = [plan.cx, plan.y0, plan.cz], p = (id: string) => f[id].p as [number, number, number];
      if (wide) return some(plans.corner(room, middle, null, null), plans.insideView(room, middle, null, null, true));
      if (plans.bodyView) { plans.most = Infinity; for (const _ of plans.bodyView(room, ids.map(p), null, me.yaw, [], this.b.people.filter(x => f[x] && !ids.includes(x)).flatMap(x => [...f[x].p]), out, null, null, aspect)) { /* to its end */ } }
      return some(out.best, plans.corner(room, p(ids[0]!), null, me.yaw), plans.insideView(room, p(ids[0]!), null, me.yaw), ...ids.slice(0, 2).map(id => plans.nearView(room, p(id), f[id].yaw, f[id].activity === 'sit')));
    } finally { plans.look = look; plans.most = most; }
  }
  /** #10946: a scene shown plainly: from where most of its people are seen, their faces first and the speaker's most of all; under
   *  their roof while they are under one; never through anything. `wide`: the place, with whoever is seen in it. */
  plainShot(choice: SubjectChoice, frame: Record<string, SampledEntity>, now: number, roots: readonly THREE.Object3D[], aspect = 16 / 9, dt = 0): { pose: CameraPose; shot: string; planned?: undefined; round?: undefined; held?: undefined } | null {
    const on = this.staying!, ids = choice.members.filter(id => frame[id]), at = ids.map(id => frame[id].p);
    if (!at.length) return null;
    const centre = [0, 1, 2].map(i => at.reduce((a, p) => a + p[i], 0) / at.length) as [number, number, number], aim: [number, number, number] = [centre[0], centre[1] + 1.1, centre[2]];
    const far = Math.min(14, 6 + Math.max(...at.map(p => Math.hypot(p[0] - centre[0], p[2] - centre[2]))) * 1.6) * (on.wide ? 2 : 1), moved = on.view && off([on.view.target[0], 0, on.view.target[2]], [aim[0], 0, aim[2]]) > 5;
    let cut = false;
    if (!on.view || moved && now - on.mended >= HOLD.turns) {
      if (now - on.sought < 1 && now >= on.sought) return null;
      on.sought = now; this.b.rendered.prepare(roots); if (moved) on.mended = now;
      const face = frame[choice.focus]?.yaw ?? 0, sides = [.12, -.12, .25, -.25, .4, -.4, .6, 1].map(k => face + k * Math.PI), speaker = this.speaker(ids), heads = ids.map(id => headOf(frame[id])), first = [...new Set([speaker ?? choice.focus, ...ids])].filter(id => frame[id]);
      const best = this.b.rendered.evaluate(() => {
        const inside = this.indoors(aim), places = this.roomPlaces(first, on.wide, aspect).map(v => ({ p: v.shot.anchor as [number, number, number], fov: Math.max(v.shot.fov ?? 0, Math.min(WIDEST, holds(v.shot.anchor!, aim, heads, aspect))), room: 1 }));
        const all: { p: [number, number, number]; fov: number; room: number }[] = places.length ? places : sides.flatMap(a => {
          const out: [number, number, number] = [aim[0] + Math.cos(a) * far, aim[1] + far * (on.wide ? .4 : .22), aim[2] + Math.sin(a) * far]; let k = Math.min(1, (this.b.rendered.reach(aim, out) - .5) / off(out, aim)), p = at3(aim, out, k);
          // (nearer, till it is under their roof: a doorway is not the side with the most room)
          for (let n = 0; inside && n < 3 && !this.indoors(p); n++) p = at3(aim, out, k *= .6);
          return k * far < 1.4 || inside && !this.indoors(p) ? [] : [{ p, fov: this.of.fov, room: k >= 1 && !this.b.rendered.clear(p, .4) ? .5 : k }];
        });
        const worth = (v: { p: V3; fov: number; room: number }) => v.room * .3 + ids.reduce((sum, id, i) => sum + (i > 5 || !this.of.inFrame({ position: v.p, target: aim, fov: v.fov } as unknown as CameraPose, aspect, heads[i]) || !this.open(v.p, heads[i]) || this.coveredFrom(v.p, id) ? 0 : (turned(frame[id], v.p) > 0 ? 2 : 1) * (id === speaker ? 2 : 1)), 0);
        return all.map((v, i) => ({ ...v, i, worth: worth(v) })).sort((x, y) => y.worth - x.worth || x.i - y.i)[0] ?? null;
      });
      if (on.back && !on.wide && !(best && ids.some((id, i) => turned(frame[id], best.p) > 0 && this.of.inFrame({ position: best.p, target: aim, fov: best.fov } as unknown as CameraPose, aspect, heads[i])))) { on.plain = -Infinity; return null; }
      // (it shows nobody: only the wide one may, and it is next)
      if (!best || best.worth < 1 && !on.wide) { on.wide = true; return null; }
      cut = true; this.hold.lose(); on.view = { position: best.p, target: aim, fov: best.fov };
    } else on.view = { ...on.view, target: at3(on.view.target as V3, aim, Math.min(1, dt / 1.5)) };
    this.b.opening = null; this.b.blank = null; this.b.staged = choice.focus;
    this.b.framing = { path: 'view', id: `${choice.key}|plain|${on.view.position.map(x => x.toFixed(1))}`, cut, key: choice.key, why: 'stay', tier: 1, souls: choice.members, move: 'still' };
    return { pose: on.view as CameraPose, shot: `${choice.label}:plain` };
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
