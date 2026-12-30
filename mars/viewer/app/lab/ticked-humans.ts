// The lab's bodies: its own simulation runs in the page and is read after every tick (the site's bodies are drawn from a world's record, humans.ts
// setFrame). Moved here out of humans.ts (#12031), so the site does not load it.
import * as THREE from 'three';
import { CATALOG } from '../../engine/world/catalog.ts';
import { DT } from '../../engine/runtime/runtime.ts';
import type { WorldState } from '../../engine/world/types.ts';
import { disposeSkeletons } from '../../lib/three-resources.ts';
import { BIKE_SADDLE } from '../engine-view/play-motion.ts';
import { seatHeight } from '../engine-view/fixtures.ts';
import { frameCtx } from '../engine-view/frame-gait.ts';
import { chooseGait } from '../engine-view/gait-choice.ts';
import { GROUND_SEAT } from '../engine-view/activity-poses.ts';
import { GAIT_ACTS, HumanViews, REST_ACTS, SEATED, SEAT_DEFAULT, baseOf, copyHands, onGround, templateFor, type Snap } from '../engine-view/humans.ts';
import { NEUTRAL, approach } from '../engine-view/posture.ts';
import { ACT_HISTORY, postureKind } from '../engine-view/posture-transition.ts';
import { recordedGame } from '../engine-view/recorded-games.ts';
import { clamp01 } from '../engine-view/rig.ts';
import { WAVE_BLEND_SECONDS } from '../engine-view/wave-blend.ts';

const BLEND = DT / 0.2; // Walk↔Idle crossfade: a stopped walker is standing within 0.2 s (§3)
const POSE_BLEND = DT / 0.4; // sit / warm / postures in and out over 0.4 s
const WALK_EPS = 0.08; // m/s: Walk plays iff ground speed ≥ this (engine locomotion/walk.ts WALK_MIN, MOVEMENT.md §3)
const SEAT_MATCH = 0.8; // m, body point to nearest seat point (covers the sit-down / stand-up approach line)
const BEAM_CADENCE = 1.8; // Walk clip rate multiplier on a beam (half-length steps at the same ground speed)

type Fixtures = { seats: [number, number, number][]; fires: [number, number, number][] };

/** Seat points (x, z, sitting height) and campfires (x, z, ring radius) from the world's fixtures. */
function fixturesOf(world: WorldState): Fixtures {
  const out: Fixtures = { seats: [], fires: [] };
  for (const e of Object.values(world.entities)) {
    if (e.kind !== 'fixture') continue;
    const d = CATALOG[e.def];
    if (e.def === 'campfire') out.fires.push([e.pose.p[0], e.pose.p[2], (d?.size[0] ?? 1) / 2]);
    const h = seatHeight(e.def);
    if (h === undefined) continue;
    const c = Math.cos(e.pose.yaw), s = Math.sin(e.pose.yaw);
    for (const sl of d?.slots ?? [])
      if (sl.kind === 'seat') out.seats.push([e.pose.p[0] + sl.local[0] * c - sl.local[1] * s, e.pose.p[2] + sl.local[0] * s + sl.local[1] * c, e.pose.p[1] + h]);
  }
  return out;
}

function nearest(list: [number, number, number][], x: number, z: number) {
  let best: [number, number, number] | undefined, bd = Infinity;
  for (const f of list) {
    const d = Math.hypot(f[0] - x, f[1] - z);
    if (d < bd) [best, bd] = [f, d];
  }
  return { f: best, d: bd };
}
/** Walk weight of a full stride (walk-ease.ts WALK_FULL). */
const WALK_FULL_LIVE = 0.98;

export class TickedHumans extends HumanViews {
  private readingActors = new Set<string>();

  /** Create/destroy rigs to match the world and take a first snapshot. */
  reset(world: WorldState) {
    this.clear();
    this.onTick(world);
  }

  /** Call after every engine tick. Pure function of (previous snapshot, world). */
  onTick(world: WorldState) {
    if (!this.templates.length) return;
    this.readingActors = new Set(Object.values(world.entities).filter(e =>
      e.equipment?.kind === 'reading' && e.equipment.config.status === 'active' && e.equipment.config.phase === 'reading'
    ).map(e => String(e.equipment!.config.user)));
    let fx: Fixtures | undefined;
    for (const e of Object.values(world.entities)) {
      if (e.kind !== 'human' || !e.human || e.body?.family==='floater'||!templateFor(e.id,this.templates)) continue;
      const act = e.human.activity;
      const base = baseOf(act, e.human.baseActivity);
      let v = this.views.get(e.id);
      if (!v) {
        const s: Snap = { p: [...e.pose.p], yaw: e.pose.yaw, walkW: 0, walkT: 0, idleT: (e.id.length * 0.37) % 1, sitW: base === 'sit' ? 1 : 0, warmW: act === 'warm' ? 1 : 0, expressionT: world.tick * DT, pose: NEUTRAL, hands: copyHands(e.human.hands) };
        const key=(e.human as {soul?:unknown}).soul;
        v = this.make(e.id, s, act,typeof key==='string'?key:undefined);
        v.base = base;
        // A live/lab view joining an already active wave has no certified onset.
        // Retain full attained weight, as replay does for a pre-window wave.
        if(act==='wave'){v.waveEvents=[{start:world.tick*DT-WAVE_BLEND_SECONDS}];v.waveSamples=[{}];v.waveClock=world.tick*DT;}
        v.cur.pose = v.prev.pose = this.postureGoal(v, e, false);
        continue;
      }
      const priorReading = v.readingGaze?.cur ?? 0;
      const publicSoulKey=(e.human as {soul?:unknown}).soul;
      this.syncAppearance(v,typeof publicSoulKey==='string'?publicSoulKey:undefined);
      const wantedReading = this.readingActors.has(e.id) ? .35 : 0;
      v.readingGaze = {prev:priorReading,cur:priorReading+Math.max(-.04,Math.min(.04,wantedReading-priorReading))};
      const c = v.cur;
      // Ground speed: the engine's (walk_to publishes human.speed, W4) or the position delta.
      const inst = Math.hypot(e.pose.p[0] - c.p[0], e.pose.p[2] - c.p[2]) / DT;
      const ground = act === 'ride' || act === 'row' ? 0 : e.human.speed ?? inst; // a vehicle carries a rider: no gait from its motion
      v.speed += (ground - v.speed) * 0.6;
      if (act !== v.activity && postureKind(act, base) !== postureKind(v.activity, v.base)) { const was = v.postureChange; v.postureChange = { from: v.activity, ...(v.base ? { fromBase: v.base } : {}), to: act, age: 0, ...(was && was.age < ACT_HISTORY ? { before: { ...was, before: undefined } } : {}) }; }
      else if (v.postureChange) { v.postureChange.age += DT; if (v.postureChange.before) v.postureChange.before.age += DT; }
      if (act !== v.activity) {
        const clock=world.tick*DT;
        if(v.activity==='wave'&&v.waveEvents?.length)v.waveEvents[v.waveEvents.length-1].end=clock;
        if(act==='wave'){if(!v.waveEvents?.length)v.waveRestAge=v.restAge;(v.waveEvents??=[]).push({start:clock});}
        v.prevWaveDuration=v.activity==='wave'?v.since:undefined;
        v.prevAct = v.activity; v.prevBase = v.base; v.prevDuration=(v.age+1)*DT;v.prevInstrument=v.instrument;v.prevMoveHand=v.moveHand;
      }
      v.age = act === v.activity ? v.age + 1 : 0;
      v.pointAim = undefined; v.pointAimTime = undefined;
      v.since = v.age * DT;
      if(v.waveEvents){
        const human=e.human,owner=human.hands?.left||human.hands?.right||human.handHold||human.on;
        if(owner||(act!=='wave'&&act!=='idle'&&!GAIT_ACTS.has(act))){v.waveEvents=undefined;v.waveSamples=[];v.waveClock=undefined;v.waveRestAge=undefined;}
      }
      if(v.waveSamples?.length===0&&act!=='wave'&&(v.since??0)>=WAVE_BLEND_SECONDS)v.waveSamples=undefined;
      if(v.waveEvents){
        const clock=world.tick*DT;if(v.waveRestAge!==undefined)v.waveRestAge+=DT;v.waveEvents=v.waveEvents.filter(e=>e.end===undefined||clock-e.end<WAVE_BLEND_SECONDS);
        v.waveSamples=v.waveEvents.map(e=>e.end===undefined?{age:clock-e.start}:{released:clock-e.end,duration:e.end-e.start});v.waveClock=clock;
        if(!v.waveEvents.length){v.waveEvents=undefined;v.waveSamples=undefined;v.waveClock=undefined;v.waveRestAge=undefined;}
      }
      v.activity = act;
      v.groundSeat = onGround(act, e.human.baseActivity);
      v.partner = (e.human as { partner?: string }).partner;
      const pe = v.partner ? world.entities[v.partner] : undefined;
      v.partnerP = pe ? new THREE.Vector3(...pe.pose.p) : undefined;
      v.dist += Math.hypot(e.pose.p[0] - c.p[0], e.pose.p[2] - c.p[2]);
      v.shore = undefined;
      v.shoreTime = undefined;
      v.waterTransition = undefined;

      v.handHold=e.human?.handHold;v.hgTick=world.tick;v.hgDt=DT;{const q=v.handHold?world.entities[v.handHold.with]:undefined;v.holdP=q?new THREE.Vector3(...q.pose.p):undefined;}
      v.base = base;
      v.propWanted = (e.human as { prop?: string }).prop;
      v.nativeHands = undefined; v.strum = undefined;
      v.heldEntries = undefined; // old tick input makes no claim about native held metadata
      v.consumeMove = undefined;
      v.instrument=(e.human as {instrument?:string}).instrument;v.game=recordedGame((e.human as {game?:unknown}).game)??undefined;v.gameTick=world.tick;v.gameDt=DT;
      v.gait = chooseGait(v.gait, v.speed, world.tick * DT, act === 'jog' || act === 'run'); v.running = v.gait.running;
      v.on = e.human.on;
      v.frame = frameCtx(e.human.on, act, (id) => world.entities[id], this.climbs);
      // Honest clip mapping: Walk only while the body actually moves over the ground (walk, stairs,
      // carry on the move, a crew gathering), speed-matched; a walker pushed to a stop (engine 'wait',
      // speed 0) or anyone standing plays Idle within 0.2 s, with the pose layers of render() on top.
      // sit-down / stand-up (0.6 s, engine/social) slide the body point between the seat's approach
      // point and the seat: that is the sit pose blending in/out, not walking.
      const seated = SEATED.has(base);
      const walking = !seated && ground >= WALK_EPS;
      if (seated || act === 'warm') {
        fx ??= fixturesOf(world);
        if (seated) {
          const n = nearest(fx.seats, e.pose.p[0], e.pose.p[2]);
          v.seat = act === 'cycle' ? BIKE_SADDLE : onGround(act, e.human.baseActivity) ? GROUND_SEAT : n.f && n.d <= SEAT_MATCH ? n.f[2] - e.pose.p[1] : SEAT_DEFAULT;
        } else v.fire = nearest(fx.fires, e.pose.p[0], e.pose.p[2]).f;
      }
      const sitting = (base === 'sit' || base === 'sit-down') && !walking;
      const walkW = clamp01(c.walkW + (walking ? BLEND : -BLEND));
      // idle-variety onset clock: restarts from a full stride or anything other than standing; a walk start (weight still
      // easing in) or a short nudge does not restart it, so a gesture fades out with the walk's own blend
      if (GAIT_ACTS.has(act)) { if (v.walkAge === undefined) { v.walkAge = 0; v.restAgeAtWalk = v.restAge; } else v.walkAge += DT; }
      else v.walkAge = v.restAgeAtWalk = undefined;
      const moving = GAIT_ACTS.has(act) && walkW >= WALK_FULL_LIVE;
      v.restAge = moving || (!REST_ACTS.has(act) && !GAIT_ACTS.has(act)) ? 0 : v.restAge === undefined ? undefined : v.restAge + DT;
      // on a beam: short steps — the stride at half the Walk weight is about half the clip's, so the cadence doubles
      const rate = walking ? Math.max(0.35, v.speed / v.rig.template.walkSpeed) * (act === 'beam-walk' ? BEAM_CADENCE : 1) : 1;
      const dur = v.rig.walk.getClip().duration;
      v.prev = c;
      v.cur = {
        p: [...e.pose.p],
        yaw: e.pose.yaw,
        walkW,
        walkT: walkW > 0 ? (c.walkT + DT * rate) % dur : 0,
        idleT: (c.idleT + DT) % v.rig.idle.getClip().duration,
        sitW: clamp01(c.sitW + (sitting ? POSE_BLEND : -POSE_BLEND)),
        expressionT: world.tick * DT,
        warmW: clamp01(c.warmW + (act === 'warm' && !walking ? POSE_BLEND : -POSE_BLEND)),
        pose: approach(c.pose, this.postureGoal(v, e, walking), POSE_BLEND),
        hands: copyHands(e.human.hands),
      };
    }
    for (const [id, v] of this.views)
      if (!world.entities[id]) {
        v.rig.mixer.stopAllAction();
        v.rig.mixer.uncacheRoot(v.rig.model);
        v.appearance?.retire();
        disposeSkeletons(v.rig.model);
        this.group.remove(v.rig.holder); if (v.bike) this.group.remove(v.bike);
        this.views.delete(id);this.clearHeldPictures(id);
      }
  }
}
