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

/** #10946: how often the scenes are worked out (s) while the page shows their line, and while the viewer stays on one; how
 *  long the picture may hold before the scene stayed on is shown plainly, and how long it is shown so. */
const SCENES_EVERY = 1, STAYING_EVERY = .5, STAY_WAIT = .6, PLAIN_HOLD = HOLD.quiet, PLAIN_TRIES = 2, FAST = 3.5, SLOWER = 2.5, WAY_WAIT = 2.5;
/** A scene's row while only the number of scenes is shown. */
const bare = (s: Scene) => ({ id: s.id, name: '', detail: '', mine: false, idle: s.rank === 2, ended: false });

/** What Broadcast hands over of itself and its director: imported here, both would leave the page's first file for one that
 *  every piece shares. */
export type Handed = { activityScore: typeof activityScore; candidates: typeof candidates; inFrame: typeof inFrame; maxHold: number; fov: number };

type V3 = readonly [number, number, number];
const off = (a: V3, b: V3) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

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
  sight: { of: string; eye: V3; head: V3; seen: boolean } | null = null; path: { places: readonly V3[]; next: number; since: number; free: boolean | null } | null = null;
  scenesAt = -Infinity;
  staying: { id: string; focus: string; since: number; plain: number; tried: number; view: CameraPose | null;
    /** Since when it is shown plainly; the planner's own shot came soon after; how long each of its Souls was the one shown, s. */
    plainAt: number; settled: boolean; seen: Map<string, number>; /** When the planner was last asked for another framing of them. */ anew: number;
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
    if (!this.staying || b.framing?.path === 'ride') { if (this.steadied && b.framing && !held) b.framing = { ...b.framing, cut: true }; this.hold.reset(); this.steadied = false; return null; }
    return pose && b.framing ? this.calmly(pose, cut, planned, frame, aspect, now, dt) : null;
  }
  /** Looks at what the hold asked for. Called inside Broadcast's own query of the drawn scene. */
  look(): void {
    const r = this.b.rendered, s = this.sight, w = this.path, open = (p: V3, head: V3) => r.reach(p, head) >= off(p, head) - .6;
    if (!this.staying || !s) return;
    s.seen = open(s.eye, s.head);
    for (let n = 0; n < 3 && w && w.free === null; n++) {
      const p = w.places[w.next], q = w.places[w.next - 1];
      if (!r.clear(p, .35) || !open(p, s.head) || q && r.reach(q, p) < off(q, p) - .05) w.free = false; else if (++w.next >= w.places.length) w.free = true;
    }
  }
  /** #10946: the scenes going on, told to the page's line at most once a second (twice while staying); and the scene the
   *  viewer stays on as the director's choice, or null. */
  scenes(input: DirectorInput, frame: Record<string, SampledEntity>, records: Record<string, Entity>, tick: number, dt: number, past: boolean): SubjectChoice | null {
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
      on = this.staying = { id: 'scene:' + id, focus: here.includes(scene.lead) ? scene.lead : here[0] ?? scene.lead, since: now, plain: -Infinity, tried: 0, view: null, plainAt: -Infinity, settled: false, seen: new Map(), anew: -Infinity };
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
    const tall = e.activity === 'sit' ? 1.35 : 1.75, head: [number, number, number] = [e.p[0], e.p[1] + tall * .92, e.p[2]];
    const heads = (but?: string) => this.b.people.flatMap(x => frame[x] && x !== but ? [[frame[x].p[0], frame[x].p[1] + (frame[x].activity === 'sit' ? 1.35 : 1.75) * .92, frame[x].p[2]]] : []);
    const line = (x: string) => this.b.speaking.get(x) ?? -Infinity, speaker = there.filter(x => line(x) > -Infinity).sort((a, b) => line(b) - line(a))[0];
    const out = this.hold.step({ now, dt, view: { position: view.position, target: planned ? view.target : liftHorizon(view.position, view.target), fov: view.fov } as HeldView, change: cut ? 'cut' : asked.id !== this.holdOn[1] ? 'framing' : null,
      at: [e.p[0], e.p[1] + tall * .6, e.p[2]], walks: /^(walk|jog|run)/.test(e.activity ?? ''), fast, quiet: choice.phase === 'idle' && !choice.members.some(x => now - (this.b.speaking.get(x) ?? -Infinity) < 20),
      sees: v => { const s = this.sight = { of: first, eye: v.position, head, seen: this.sight?.of === first ? this.sight.seen : true }; return this.of.inFrame(v as unknown as CameraPose, aspect, head) && s.seen; },
      covered: v => heads(first).some(h => besides(h, v.position, head) < .25),
      // (while one of them speaks it is that one's face; else whoever's)
      faces: v => Math.max(...(speaker ? [speaker] : there.length ? there : [first]).map(x => { const s = frame[x], dx = v.position[0] - s.p[0], dz = v.position[2] - s.p[2]; return (dx * Math.cos(s.yaw) + dz * Math.sin(s.yaw)) / Math.max(.01, Math.hypot(dx, dz)); })),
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
    this.holdOn = [on.id, asked.id]; this.steadied = out.own; if (!out.own) this.sight = this.path = null;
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
  /** #10946: a scene shown plainly: from the side with the most room, near enough to see faces, never through anything. */
  plainShot(choice: SubjectChoice, frame: Record<string, SampledEntity>, now: number, roots: readonly THREE.Object3D[]): { pose: CameraPose; shot: string; planned?: undefined; round?: undefined; held?: undefined } | null {
    const on = this.staying!, at = choice.members.flatMap(id => frame[id] ? [frame[id].p] : []);
    if (!at.length) return null;
    const centre = [0, 1, 2].map(i => at.reduce((a, p) => a + p[i], 0) / at.length) as [number, number, number], aim: [number, number, number] = [centre[0], centre[1] + 1.1, centre[2]];
    const far = Math.min(14, 6 + Math.max(...at.map(p => Math.hypot(p[0] - centre[0], p[2] - centre[2]))) * 1.6), moved = on.view && Math.hypot(on.view.target[0] - aim[0], on.view.target[2] - aim[2]) > 5;
    let cut = false;
    if (!on.view || moved) {
      this.b.rendered.prepare(roots);
      const face = at.length === 1 ? Math.PI / 2 - (frame[choice.focus]?.yaw ?? 0) : 0;
      const sides = [.12, -.12, .25, -.25, .4, -.4, .6, 1].map(k => face + k * Math.PI);
      const best = this.b.rendered.evaluate(() => sides.map((a, i) => {
        const out: [number, number, number] = [aim[0] + Math.cos(a) * far, aim[1] + far * .22, aim[2] + Math.sin(a) * far], full = Math.hypot(out[0] - aim[0], out[1] - aim[1], out[2] - aim[2]);
        const room = Math.min(1, (this.b.rendered.reach(aim, out) - .5) / full);
        return { room: room >= 1 && !this.b.rendered.clear(out, .4) ? .5 : room, i, out };
      }).sort((x, y) => Math.floor(y.room * 4) - Math.floor(x.room * 4) || x.i - y.i)[0]);
      if (best.room * far < 1.4) return null;
      const k = Math.min(1, best.room); cut = true;
      on.view = { position: [0, 1, 2].map(i => aim[i] + (best.out[i] - aim[i]) * k) as [number, number, number], target: aim, fov: this.of.fov };
    }
    this.b.opening = null; this.b.blank = null; this.b.staged = choice.focus;
    this.b.framing = { path: 'view', id: `${choice.key}|plain|${on.plain}`, cut, key: choice.key, why: 'stay', tier: 1, souls: choice.members, move: 'still' };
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
