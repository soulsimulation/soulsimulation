import {HELD_ARM_EASE,bothHandsFree,heldArmBinding,heldArmHands,type HeldArmOrigin} from './held-arm-origin.ts';
import { clipsAnew } from './clips-anew.ts';
import { firstRigs } from './rig-order.ts';
import { heldProjections, soleHeldHand, heldBackExtent, heldGripBounds, heldHandle, inHand, placeHeld, type HeldPicture, type HeldPictureFactory } from './held-projection.ts';
import {wavePose,WAVE_BLEND_SECONDS,type WaveSample} from './wave-blend.ts';
// Engine humans → animated rigs. Renderers only read world state (guide):
// after every fixed tick we snapshot pose + derive clip state; frames
// interpolate between the last two ticks, so visuals are a deterministic
// function of sim history (not of frame rate).
//
// Only Idle/Walk clips exist, so everything else is a procedural pose layer on top of the clip
// (after mixer.update, every frame; the clip values are restored first, so nothing accumulates).
// Docs: docs/architecture/people.md. Layers, in order:
// - legs / pelvis (one of):
//   · sit (sit / sit-down / stand-up, and eat / serve with baseActivity sit): body lowered onto the
//     seat, thighs forward, feet on the ground; a `legs-crossed` variant for about half the people
//     (hash of the id);
//   · stairs: on an engine stairs link the Walk clip's legs are replaced by a tread-by-tread gait
//     (stair-gait.ts): foot IK plants each foot on a tread top, the pelvis follows the feet;
//   · posture (posture.ts): crouch / squat, hip bend, heel raise — solved per tick from where the
//     hands must go (the world's hand points) and the activity, blended over 0.4 s;
// - arms: two-bone IK to the world's hand points (`human.hands`),
//   else hands on thighs (seated) / held out to the fire (warm). Reach honesty:
//   full contact within 1.02 arm lengths (reach clamped at 0.97, carriers 0.88 — elbows bent),
//   fading to none by 1.25; beyond that the arm hangs as the clip has it. No stretching.
// - Walk clip only while the person actually moves over the ground (engine `human.speed` when
//   published, else the position delta), blended out within 0.2 s.
// All of it is a pure function of (world history, entity id): no randomness.
import * as THREE from 'three';
import { hashId, humanGroundAt, setHumanGround, templateNameFor } from './people-light.ts';
import { overAnEdge, seatTransition } from './seat-transition.ts';
import type { Entity } from '../things/catalog/types.ts';
import type { Vec3 } from '../../../../packages/protocol/src/math.ts';
import type { Link } from '../../../../packages/protocol/src/spatial.ts';
import { DT } from './runtime.ts';
import { createRig, libAction, type Rig, type Template } from './people.ts';
import { MIRRORED } from './mirror-clip.ts';
import type { OwnPlace } from '../things/own-drawings.ts';
import { OWN_HAND, layHand, type Way } from './own-hand.ts';
import { ASLEEP_DOWN, ASLEEP_UP, BOTH_ARMS, CLIP_BODY, CLIP_FADE, IDLE_VARIANTS, SPRINT_SPEED, WORLD_BEAT, clipTime, libraryPick, pickClip, type LibraryPick } from './clip-library.ts';
import {HumanActorAppearance} from './human-appearance.ts';
import {applyHumanFinish} from './human-presets/finish.ts';
import { mergeRigBody, setBodyMerged } from './body-merge.ts';
import { packOf, packOff, placePack, packBeside, packTop, besideThem } from '../things/pack.ts';
import { disposeSkeletons } from '../drawing/three-resources.ts';
import {blendWaterFoot} from './water-foot-blend.ts';
import { closeRound, layRound } from './hand-round.ts';
import { handUnder, layUnder, turnBack } from './hands-under.ts';
import { BODY_MODEL, UP, armLen, armTo, armWay, armsOf, byTheFront, clamp01, contact, curlHand, legTo, legsOf, palm, palmToward, palmWay, place, restHand, setWorldQuat, smooth, spineOf, turn, type Arm } from './rig.ts';
import { NEUTRAL, kneelDrop, loadPosture, reachTurn, solvePosture, styleFor, type Dims, type Posture, type Target } from './posture.ts';
import { LOAD_REACH, stoopPosture } from './stoop.ts';
import { placeSteps, stepRound } from './turn-steps.ts';
import { PLAIN, inside, insideReady, stageOf } from './lie-in.ts';
import { flightOf, gaitAt, type Flight, type Gait } from './stair-gait.ts';
import { stairContactEnvelope } from './stair-rig-contact.ts';
import { frameCtx, framePose, stanceFacing, type FramePose } from './frame-gait.ts';
import { holdLinePose } from './hold-line-pose.ts';
import { expressionAt } from './expression.ts';
import { waterMotionAt } from './water-motion.ts';
import type { DepictionBeat } from '../things/station-depiction.ts';
import { handAtWork } from './at-work.ts';
import { HANGS_BY_HANDS } from './one-hand-gestures.ts';
import { ACTIVITY_OVERLAYS, CARRY_HAND, type HandGoal, GESTURE_RETURN, GROUND_SEAT, LOOPED, ONE_HAND_GESTURES, RETURNS, WAVE_CLIP_HAND, onRecordedHand, LYING, spansHands, PIANO_FADE, SING_LET_GO, activityFrame, carriedProp, carrySide, gameArmBlend, makeProp, placeProp, propFor, danceStyle, formPresses, consumePress, pressAlong, pressWeight, type ActivityFrame } from './activity-poses.ts';
import type { HeldSet, ConsumeMove } from './held-entry.ts';
import { seatTurn, type SeatTurn } from './seat-turn.ts';
import { accompanistOf } from './piano-score.ts';
import { handsShare, kneelShare } from './kneels.ts';
import { ASLEEP, GETS_DOWN, GETS_UP, LIES, LIES_DOWN, LIES_UP, LAYS, ONCE_DOWN, asleepPose, asleepWeight, groundedWeight, solesWeight } from './asleep-pose.ts';
import { ACT_BLEND, OWN_FADE, blendFrames, postureKind, postureNow, posturePhaseEnds, type PostureChange } from './posture-transition.ts';
import { alongside } from './hanging.ts';
import type { Hug, Hugger } from './hug-pose.ts';
import { closeFist, handGameActive, handGameGestureClock, handGameSuppress, poseHandGames } from './hand-games.ts';
import {runningGaitAt} from './running-gait.ts';
import { chooseGait } from './gait-choice.ts';
import {BIKE_SADDLE, PLAY_MOTION, playSeatAt, rideSeat} from './play-motion.ts';
import { type BodyPart, type ClipOrigin, type Diag, type DrawnOrigin, type GatheredRefs, type GestureSpan, type Hands, type Laid, type LayGlide, type LibOne, type LibPlan, type Place, type PointAim, type SampledHuman, type SeatGlide, type Snap, type Source, type Stand, type Tops, V, type View, _fwd, _right, _s, _tmp, armSide, lerp, lerpAngle } from './human-view.ts';
import { HEAD_SETTLED, LOW_PLACE, REST_FULL_EVERY, REST_KEEP, _vp, computeBodySphere, eachSkinnedWorld, groundNeed, groundUnder, headAndTrunk, headOnBed, highestAlong, limbsOnMat, lowestY, measure, poseBones, restNeed, skinOf, skinnedPoints } from './human-surface.ts';
import { GRASP, PALM_THICK, type Poles, REACH_AT, REACH_LEAN, REACH_LEAN_MAX, REACH_LEAN_OUT, REACH_TURN, type Reaching, SIDES, SKIN_SLOPE, _m, applyWaterPose, armLean, bendOf, besideAs, closeHands, dangle, flatHand, gripHandle, handOnThigh, handled, heldAs, heldShare, hipsDown, leanOver, leanToHold, lookAtReach, near, openFingers, reachFrame, reachHandle, reachLean, reachOut, reachOver, reachTo, rollBeside, sideOf, turnsTo, warmHands } from './human-arms.ts';
import { PELVIS, _axis, _inv, _tilt, activityLegs, armOnGround, bendTorso, expressionLegs, fitFreeGround, fitGroundFeet, fitSeatedFoot, footPitch, frameLegs, frontLegs, headStraight, kneeWay, lyingFloor, lyingLegs, pedalLegs, postureLegs, restOnGround, seatedAlready, seatedSo, sitPose, stairLegs, surfaceSwimBody, treadOf, turnedBy, uprightLegs, waterLegs } from './human-legs.ts';
import { drawnPart } from '../start/drawn-part.ts';
export { type GestureSpan, type PointAim, type Snap, type ClipOrigin, type DrawnOrigin, type SeatGlide, type LayGlide, type View, type Diag, type SampledHuman, type Place, type ReachLeft, type BodyPart } from './human-view.ts';
export { REACH_LEAN_OUT, REACH_TURN } from './human-arms.ts';
export { restNeed, lowestY, lowestEach, eachSkinnedWorld, computeBodySphere } from './human-surface.ts';

/** #11292: how two hug is reckoned in a file of its own (hug-pose.ts), fetched once two bodies are here, so no page
 *  waits for it to show its first picture. Until it is here, or if it cannot be had, two who hug are drawn by the pose in activity-poses.ts. */
let hugs: typeof import('./hug-pose.ts') | undefined, hugsAsked: Promise<void> | undefined;
export const hugReady = (): Promise<void> => hugsAsked ??= drawnPart('Hugs', () => import('./hug-pose.ts')).then((m) => { hugs = m ?? undefined; });
/** #11419, #11690: so is how idle hands lie on the thighs, fetched with the first body. Until it is here they stay where the clip has them. */
let naps: typeof import('./asleep-standing.ts') | undefined, napsAsked: Promise<void> | undefined;
export const napReady = (): Promise<void> => napsAsked ??= drawnPart('Sleep', () => import('./asleep-standing.ts')).then((m) => { naps = m ?? undefined; });
let laps: typeof import('./hands-on-lap.ts') | undefined, lapsAsked: Promise<void> | undefined;
export const lapReady = (): Promise<void> => lapsAsked ??= drawnPart('Hands on a lap', () => import('./hands-on-lap.ts')).then((m) => { laps = m ?? undefined; });

/** #11938: so is the old engine's bicycle (bicycle.ts), fetched as somebody rides one: until it is here the rider is drawn without it. */
let bikes: typeof import('../things/bicycle.ts') | undefined, bikesAsked: Promise<void> | undefined;
export const bikesReady = (): Promise<void> => bikesAsked ??= drawnPart('Bicycles', () => import('../things/bicycle.ts')).then((m) => { bikes = m ?? undefined; });

/** #12026: so is the hand on the keys (piano-hands.ts), fetched as somebody begins to play: until it is here the arms are at rest. */
let keysHand: typeof import('./piano-hands.ts').posePianoHand | undefined, keysAsked: Promise<void> | undefined;
export const keysReady = (): Promise<void> => keysAsked ??= drawnPart('Hands on keys', () => import('./piano-hands.ts')).then((m) => { keysHand = m?.posePianoHand; });

/** #11834: so is the stroke of a rally (stroke.ts), fetched as somebody stands ready for the ball: until it is here they stand at rest. */
let strokes: typeof import('./stroke.ts') | undefined, strokesAsked: Promise<void> | undefined;
export const strokeReady = (): Promise<void> => strokesAsked ??= drawnPart('Strokes in a rally', () => import('./stroke.ts')).then((m) => { strokes = m ?? undefined; });

/** #11483: how a held guitar or bass is played (held-strum.ts). take-replay.ts fetches it once a body has one in its hand, before
 *  it plays, so no page waits for it to show its first picture. Until it is here the instrument is only held. */
let strums: typeof import('./held-strum.ts') | undefined;
export const strumWith = (how: typeof strums): void => { strums = how; };

/** #8653: the display moment a fade began, to the microsecond. */
const displayBoundaryOf=(time:number,age:number)=>Math.round((time-age)*1e6)/1e6;
/** #8856: plain data with every number to 10 ns (10 nm, 10 nrad). */
const even=<T,>(x:T):T=>typeof x==='number'?Math.round(x*1e8)/1e8 as T:Array.isArray(x)?x.map(even) as T
  :x&&Object.getPrototypeOf(x)===Object.prototype?Object.fromEntries(Object.entries(x).map(([k,y])=>[k,even(y)])) as T:x;
/** #6912: a wave's samples (take-replay.ts `waveSamples`) with the newest one's missing age, or its missing length once it
 *  has ended, taken from the take's record of that wave (`gestureSpan`, world µs) at world µs `now`; else as they are. */
export function gestureWaves(samples: readonly WaveSample[] | undefined, span: GestureSpan, now: number): readonly WaveSample[] | undefined {
  const last = samples?.at(-1);
  if (!last || span.activity !== 'wave') return samples;
  const filled = last.released === undefined ? { ...last, age: last.age ?? (now - span.start) / 1e6 } : { ...last, duration: last.duration ?? (span.end - span.start) / 1e6 };
  return [...samples!.slice(0, -1), filled];
}
export function pointAimOf(value: unknown): PointAim | undefined {
  const p = value as PointAim | null;
  if (!p || typeof p.target !== 'string' || !p.target || !['left','right'].includes(p.hand)
    || !Array.isArray(p.at) || (p.at.length !== 2 && p.at.length !== 3) || !p.at.every(Number.isFinite) || !Number.isFinite(p.start)
    || !Array.isArray(p.ends) || !p.ends.length || !p.ends.every((n,i) => Number.isFinite(n) && n > (i ? p.ends[i-1] : p.start))
    || p.cut !== undefined && (!Number.isFinite(p.cut) || p.cut < p.start || p.cut > p.ends.at(-1)!)) return undefined;
  return { target:p.target, at:[...p.at] as PointAim['at'], hand:p.hand, start:p.start, ends:[...p.ends], ...(p.cut === undefined ? {} : {cut:p.cut}),
    ...(typeof p.contact === 'string' ? {contact:p.contact} : {}), ...(typeof p.run === 'string' ? {run:p.run} : {}) };
}
const POSTURE_ORIGINS = new Set(['idle','pushups','situps','stargaze','lie','nap','jumping-jacks','stretch','yoga']);
/** Whether it goes from one way of lying to another, one of them a clip that lays the bones down, the other the whole body tipped over: faded
 *  into each other the body turned twice and stood on its head. It goes from the pose as drawn to the next instead (`blendPostureOrigin`). */
const liesOver = (v: View): boolean => v.prevAct !== undefined && v.prevAct !== v.activity && POSTURE_ORIGINS.has(v.prevAct) && POSTURE_ORIGINS.has(v.activity)
  && CLIP_BODY.has(v.prevAct) !== CLIP_BODY.has(v.activity) && postureKind(v.prevAct, v.prevBase) === 'back' && postureKind(v.activity, v.base) === 'back';
const isTop=(o:THREE.Object3D)=>/^(Body|Foot[LR])$/.test(o.name);
function topsOf(holder:THREE.Object3D,joints:THREE.Object3D[],root:THREE.Vector3,nativeQ:THREE.Quaternion):Tops {
  const back=nativeQ.clone().invert();holder.updateMatrixWorld(true);
  return joints.filter(isTop).map(o=>({p:o.getWorldPosition(V()).sub(root).applyQuaternion(back),q:back.clone().multiply(o.getWorldQuaternion(new THREE.Quaternion()))}));
}
function drawnOrigin(model:THREE.Object3D,holder:THREE.Object3D,root:THREE.Vector3,nativeQ:THREE.Quaternion):DrawnOrigin {
  return {bones:poseBones(model).map(o=>({p:o.position.clone(),q:o.quaternion.clone()})),offset:holder.position.clone().sub(root).applyQuaternion(nativeQ.clone().invert()),q:nativeQ.clone().invert().multiply(holder.quaternion)};
}
function blendDrawn(holder:THREE.Object3D,joints:THREE.Object3D[],target:{bones:DrawnOrigin['bones'];tops?:Tops;p:THREE.Vector3;q:THREE.Quaternion},origin:DrawnOrigin,k:number,root:THREE.Vector3,nativeQ:THREE.Quaternion){
  target.bones.forEach((s,i)=>{joints[i].position.lerpVectors(origin.bones[i].p,s.p,k);joints[i].quaternion.slerpQuaternions(origin.bones[i].q,s.q,k);});
  holder.position.copy(root).add(origin.offset.clone().lerp(target.p.clone().sub(root).applyQuaternion(nativeQ.clone().invert()),k).applyQuaternion(nativeQ));
  holder.quaternion.copy(nativeQ).multiply(origin.q.clone().slerp(nativeQ.clone().invert().multiply(target.q),k));holder.updateMatrixWorld(true);
  if(origin.tops&&target.tops)joints.filter(isTop).forEach((o,i)=>{const a=origin.tops![i],b=target.tops![i];place(o,a.p.clone().lerp(b.p,k).applyQuaternion(nativeQ).add(root));setWorldQuat(o,nativeQ.clone().multiply(a.q.clone().slerp(b.q,k)));o.updateMatrixWorld(true);});
}
/** An act that leaves the ground now (m): a dance's bob on the beat does not, and it is faded out of like any act on the feet (#12068). */
const leaps = (f: { hop: number } | null | undefined) => (f?.hop ?? 0) > .05;
/** The hand that is up in a wave. */
const raisedIn = (s: SampledHuman) => s.activity === 'wave' ? s.gestureHand ?? WAVE_CLIP_HAND : undefined;
/** #11203: a raised arm and what it does next are up to half a turn apart: turned by way of the hanging arm, it never finds a
 *  shorter way round in the middle. The turn of `o`, one of the arm's own three bones; undefined for any other. */
const byHanging = (v: View, arm: Arm, o: THREE.Object3D, from: THREE.Quaternion, to: THREE.Quaternion, k: number) => {
  const hangs = o === arm.upper || o === arm.lower || o === arm.hand ? v.made?.get(o)?.q : undefined;
  return hangs && from.clone().slerp(hangs, k).slerp(hangs.clone().slerp(to, k), k);
};
/** Over its edge (how long, and how a body goes: lie-in.ts `PLAIN`): how far in front of the hips the feet stand, m; how much less than half round the turn is, radians;
 *  LAY_END, how long a change of posture without a height is drawn, s. */
const LAY_FEET = 0.3, LAY_SIDE = 0.02;
export const LAY_END = 2;
/** Root-sibling feet retain the authored shin-end offset during a seated pose blend. */
function seatFootOffsets(v: View) {
  v.rig.holder.updateMatrixWorld(true);
  return v.legs.map((leg, i) => leg.foot.getWorldPosition(V()).sub(leg.lower.localToWorld(v.ankle[i].clone())));
}
function armBases(v: View, hands?: ReadonlySet<'left'|'right'>) {
  return v.arms.flatMap((a,i) => hands&&!hands.has(armSide(v,i))?[]:[...(a.shoulder ? [a.shoulder] : []), a.upper, a.lower, a.hand, ...a.fingers, ...a.thumb]).map(o => ({ name: o.name, p: o.position.clone(), q: o.quaternion.clone() }));
}
const _seatArmFrom=new THREE.Quaternion(),_seatArmTo=new THREE.Quaternion();
/** Interpolate rotation without normalizing the actual attained skin endpoint at the first blend frame. */
function blendSeatArmQuaternion(out:THREE.Quaternion,from:THREE.Quaternion,to:THREE.Quaternion,k:number){
  const a=from.length(),b=to.length();if(!(a>0&&b>0&&Number.isFinite(a+b)))return;
  _seatArmFrom.copy(from).normalize();_seatArmTo.copy(to).normalize();
  out.copy(_seatArmFrom).slerp(_seatArmTo,k);const magnitude=a+(b-a)*k;
  out.set(out.x*magnitude,out.y*magnitude,out.z*magnitude,out.w*magnitude);
}
function blendSeatDrawn(v: View, joints: THREE.Object3D[], target: { bones: DrawnOrigin['bones']; p: THREE.Vector3; q: THREE.Quaternion }, origin: DrawnOrigin, k: number, root: THREE.Vector3, nativeQ: THREE.Quaternion) {
  const offsets = seatFootOffsets(v);
  const arms = v.cur.hands.left || v.cur.hands.right || v.formPress?.length || v.heldArmOwner ? new Map(origin.arms?.map(b => [b.name, b])) : null;
  const input = arms?.size ? { ...origin, bones: origin.bones.map((b, i) => arms.get(joints[i].name) ?? b) } : origin;
  blendDrawn(v.rig.holder, joints, target, input, k, root, nativeQ);
  if(v.heldArmOwner&&arms?.size){
    target.bones.forEach((bone,i)=>{const before=arms.get(joints[i].name);if(before)blendSeatArmQuaternion(joints[i].quaternion,before.q,bone.q,k);});
    v.rig.holder.updateMatrixWorld(true);
  }
  if (origin.feet) v.legs.forEach((leg, i) => place(leg.foot, leg.lower.localToWorld(v.ankle[i].clone()).add(origin.feet![i].clone().lerp(offsets[i], k))));
}
/** Seconds a carried thing's hand takes to come up to the carry point once it is held. */
const CARRY_EASE = 0.4;
/** #8653: a seated body holds a thing this far above where it took it from, m, while that place is this near, m (a listed
 *  stand-in: the world says which hand holds a thing, not where in the air), less and less to HELD_FAR: a seat that moves
 *  away from the place (a boat) lowers the hand with the way, not at one step of it. */
const HELD_OVER = 0.06, HELD_NEAR = 0.6, HELD_FAR = 1.2;
/** How far a held thing stays above the ground its holder stands on, m. */
const HELD_CLEAR = 0.05;
export type { Hands };

/** #6499: a hand the world has on a load goes there as far as the arm can, this much farther than a hand that only reaches
 *  for a thing (rig.ts `contact`): under a sheet held at 2 m one arm hung and the other was half raised. */
const HELD_REACH = 1.4;
export const SEAT_DEFAULT = 0.45; // m, when the seat fixture is unknown (take replay)
export const SEATED = new Set(['sit', 'sit-down', 'stand-up']);
const OVERLAYS = new Set(['eat', 'serve', 'drink', ...ACTIVITY_OVERLAYS]);
/** Soul Actions 44: the lips from the rig's head bone, in the body frame of a 1.75 m body (scaled by height). */
const CUP_LIPS = { fwd: 0.1, up: 0.02 } as const;
/** #2197: where the eating palm stops, from the head bone: in front of the chin, with the food above it at the lips. */
const EAT_PALM = { fwd: 0.11, up: -0.06, side: 0.02 } as const;
/** #8301: how far above the point the world says an eating hand touches (its bowl's rim) the palm is drawn, m: a
 *  stand-in for the spoon between them; it moves the hand only up, never off the point across. The page has no list of
 *  its stand-ins in one place yet (each is listed where it is drawn, as hold-line-pose.ts lists its own): this is its
 *  listing (AGENTS.md "Drawing follows the world's contacts"). */
const EAT_PALM_OVER = 0.05;
const INTERACT = new Set(['browse', 'post-letter', 'give', 'take', 'hand-over']);
const BEAM_WALK_W = 0.5; // Walk clip weight on a beam (short steps: half the leg swing, the rest Idle)

// hashId, templateNameFor and the visual ground live in people-light.ts (a page loads them before this renderer)
export { templateNameFor, setHumanGround, humanGroundAt };

/** Stable template choice per actor id. */
export function templateFor(id: string, ts: Template[]) {
  const order=(ts as Template[]&{stableOrder?:readonly string[]}).stableOrder;return order?ts.find(t=>t.name===templateNameFor(id,order)):ts[hashId(id) % ts.length];
}

/** Base activity: what the body does under an eat / serve overlay. */
export const baseOf = (act: string, base?: string) => act === 'cycle' ? 'sit' : OVERLAYS.has(act) ? (base ?? 'idle') : act;
/** #11275: how a body comes up that walks off from the ground, and in how many seconds; one that was still sitting down goes back up the same way, twice as fast. */
const UP_AND_OFF: LibraryPick = { clip: 'GroundSit_Exit', mode: 'once', fit: 1.1, body: 'stand' }, LAY_AND_OFF: LibraryPick = { ...UP_AND_OFF, clip: 'LayToIdle', fit: 1.4 }, BACK_UP = 2;
/** #11290: how far a body lies by the clip that lays it down on the open ground. */
const laidBy = (lib: LibPlan, cur: number, prev: number) => { let k = 0; for (const [x, w] of [[lib.cur, cur], [lib.prev, prev]] as const) if (x?.clip === 'LayToIdle' && x.pick.body === 'stand') k += w * (1 - smooth(x.time / (.3 * x.act.getClip().duration))); return k; };
/** #11290: seconds from sitting on the ground to lying there, and back. */
const SITS_TO_LIES = .9;
/** Sitting on the ground (sit-ground, or an overlay layered on it), or lying there: the seat is the grass. */
export const onGround = (act: string, base?: string) => act === 'sit-ground' || act === LIES || (base === 'sit-ground' && OVERLAYS.has(act));
/** Idle variety: now and then (about 6 s in every 25, per person) the Idle_Neutral clip blends in. */
export const IDLE_VARIETY_ONSET = 1.2;
/** An idle gesture playing when a reach or a walk starts fades out over this long (s) instead of being cut. */
export const GESTURE_FADE = 1.4;
/** #8856: an idle gesture playing when a reach at the world's place starts fades out over this long, s: gone before
 *  the hand is on its way back (take-gestures.ts), so the reach's end finds none to cut. */
const GESTURE_REACH = 0.6;
export const reachAlong=(s:Pick<SampledHuman,'handAt'|'otherAt'|'takenAt'|'reaches'>,from:Stand,to:Stand)=>{
  const c=Math.cos(to.yaw-from.yaw),n=Math.sin(to.yaw-from.yaw),go=(x:number,z:number)=>{const dx=x-from.p[0],dz=z-from.p[2];return [to.p[0]+dx*c-dz*n,to.p[2]+dx*n+dz*c] as const;};
  const at=(p:Readonly<Place>):Place=>{const [x,z]=go(p[0],p[2]),y=p[1]+to.p[1]-from.p[1];if(p.length<7)return [x,y,z];const [mx,mz]=go(p[3]!,p[4]!);return [x,y,z,mx,mz,p[5]!,p[6]!+to.p[1]-from.p[1]];};
  const each=<T extends {at:Place}>(by:{left?:T;right?:T}|undefined)=>by&&{...(by.left?{left:{...by.left,at:at(by.left.at)}}:{}),...(by.right?{right:{...by.right,at:at(by.right.at)}}:{})};
  return {...(s.handAt?{handAt:at(s.handAt)}:{}),...(s.otherAt?{otherAt:at(s.otherAt)}:{}),...(s.takenAt?{takenAt:each(s.takenAt)}:{}),...(s.reaches?{reaches:each(s.reaches)}:{})};
};
/** #6871: through a seat glide, the share of it the right foot's step waits after the left's begins, a stepping foot's
 *  lift at mid-step (m), and the share of its step it rises (and lands) before (after) it moves along. */
const SEAT_STEP_LAG = 0.25, SEAT_STEP_LIFT = 0.08, SEAT_STEP_RISE = 0.12;
/** Track names (three-sanitised bone names) of the arms and hands: shoulders to fingertips. */
const ARM_TRACK = /^(Shoulder|UpperArm|LowerArm|Wrist|Thumb|Index|Middle|Ring|Pinky)/;
/** An idle gesture (Idle_Neutral, fold arms, look around) is drawn on the arms, neck and head only; the body, hips and
 *  legs keep the Idle clip. The gesture clips stand in their own stance (fold arms / look around: feet 0.41 m apart, the
 *  other foot forward from Idle's 0.34 m stagger; Idle_Neutral: feet together), so every gesture fade in or out slid
 *  both feet 0.2–0.4 m across the ground and crossed them (entry 39, take 3: at the tap she reached while her feet slid
 *  from one split stance to the other). Their torso turn belongs to that stance too (25° off the legs without it). */
const GESTURE_TRACK = /^(Neck|Head|Shoulder|UpperArm|LowerArm|Wrist|Thumb|Index|Middle|Ring|Pinky)/;
/** Per rig, the upper-body (GESTURE_TRACK) copy of an idle gesture clip. */
function gestureAction(rig: Rig, name: string): THREE.AnimationAction | null {
  const key = name + '#gesture';
  let a = rig.lib.get(key);
  if (a === undefined) {
    const c = THREE.AnimationClip.findByName(rig.template.gltf.animations, name), tracks = c?.tracks.filter((t) => GESTURE_TRACK.test(t.name)) ?? [];
    a = c && tracks.length ? rig.mixer.clipAction(new THREE.AnimationClip(key, c.duration, tracks)) : null;
    rig.lib.set(key, a);
  }
  return a;
}
/** Per rig, the Idle clip without the gesture tracks: it carries the gesture's share of the body and legs, so their
 *  weights still sum to one (the mixer fills a bone's missing share with its bind pose). */
function idleBodyAction(rig: Rig): THREE.AnimationAction {
  const key = '#idle-body';
  let a = rig.lib.get(key);
  if (!a) {
    const c = rig.idle.getClip();
    a = rig.mixer.clipAction(new THREE.AnimationClip(key, c.duration, c.tracks.filter((t) => !GESTURE_TRACK.test(t.name))));
    rig.lib.set(key, a);
  }
  return a;
}
/** Per rig, an arms-only copy of a template clip (the gesture fades on the arms while the legs stride). */
function armsAction(rig: Rig, name: string): THREE.AnimationAction | null {
  const key = name + '#arms';
  let a = rig.lib.get(key);
  if (a === undefined) {
    const c = THREE.AnimationClip.findByName(rig.template.gltf.animations, name), tracks = c?.tracks.filter((t) => ARM_TRACK.test(t.name)) ?? [];
    a = c && tracks.length ? rig.mixer.clipAction(new THREE.AnimationClip(key, c.duration, tracks)) : null;
    rig.lib.set(key, a);
  }
  return a;
}
// 'operate' (a hand actuator) is standing too: an idle gesture fades out over its reach and back in after the release.
export const REST_ACTS = new Set(['idle', 'reach', 'operate']);
/** #8129: where a two-point press's hand goes from its first point, metres from it: [forward, outward, up]. A listed
 *  stand-in (AGENTS.md, drawing follows the world's contacts): the world publishes the move's contact and phase times but
 *  no second point, so this offset places it; it moves only on the world's times and replaces no world fact. */
export const SECOND: readonly [number, number, number] = [-.08, .24, .02];
/** #10973: how far before the body, for each metre down, a hand is held towards a point at the feet that it cannot reach (30 degrees). */
const DOWN_OUT = Math.tan(Math.PI / 6);
/** Activities in which the body covers ground on its feet (walk.ts: `ex.gait ?? 'walk'`, wading). Idle variety fades out
 *  with the Walk weight's ease at a walk start; the onset clock restarts only from a full stride (take-replay restAge). */
export const GAIT_ACTS = new Set(['walk', 'wade', 'jog', 'run']);
function neutralWeight(id: string, t: number) { const ph = (hashId(id) % 997) / 997, u = ((t / 25 + ph) % 1) * 25; return u < 1 ? smooth(u) : u < 6 ? 1 : u < 7 ? 1 - smooth(u - 6) : 0; }
const handList = (h: Hands): Vec3[] => [h.left, h.right].filter((q): q is Vec3 => !!q);
export const copyHands = (h?: Hands): Hands => ({ ...(h?.left ? { left: [...h.left] as Vec3 } : {}), ...(h?.right ? { right: [...h.right] as Vec3 } : {}) });


/** PERF-EDEN (2026-11-01): the eye, its view and the pose-rate distances (quality-tier.ts bodies). Null: every body is
 *  posed every frame, as before. */
export type HumanViewer = { eye: THREE.Vector3; frustum: THREE.Frustum; nearM: number; farM: number; /** The body of the Soul the viewer has chosen, which the camera follows. */ followed?: string | null;
  /** The way to the sun while it throws shadows (unit vector, y above 0): a body out of the view is posed as often as its
   *  shadow in it needs, however low the sun. */
  sun?: THREE.Vector3 | null };
/** Shared by every people update within one live animation frame; omitted for immediate random-access views. */
export type RigCreationBudget={remaining:number};
const BODY_R = 1.3;
/** #8118: a body whose shadow too falls further than this outside the view, metres, has nothing in the picture. */
const NEAR_VIEW_M = 12;
/** #8118: one draw in how many poses a body that far out (off screen but nearer: 8). */
const FAR_OUT_EVERY = 64;
/** Height of a body with its arms up, metres (on a roof or a bridge its height over the ground comes on top), and how
 *  much further its shadow may fall on falling ground than on flat. */
const SHADE_H = 2.4, SHADE_SLOPE = 2;
type Out = { out: number; shade: number };
/** (#12300: a rider's hold goes with the body, whatever draws that is posed on: like anybody seated, seldom when far or unseen) */
const contacts = (v: View) => !v.rider && !!(v.cur.hands.left || v.cur.hands.right);
const _bodyAt = new THREE.Vector3(), _shadeAt = new THREE.Vector3(), _from = new THREE.Vector3(), _along = new THREE.Matrix4();
/** Where the world has this body, and its heading, `alpha` of the way between its two samples. */
const placeOf = ({ prev: a, cur: b }: View, alpha: number): [number, number, number, number] => [lerp(a.p[0], b.p[0], alpha), lerp(a.p[1], b.p[1], alpha), lerp(a.p[2], b.p[2], alpha), lerpAngle(a.yaw, b.yaw, alpha)];
/** V11 (#2618): while `v.held`, the rig's world matrices and bone texture are left as last drawn (nothing in it changed:
 *  it was not posed and is out of the view, so idle life skips it too); a moved parent still updates it. */
function holdable(v: View) {
  const h = v.rig.holder, walk = h.updateMatrixWorld, parentAt = new THREE.Matrix4();
  h.updateMatrixWorld = function (force?: boolean) {
    const parent = h.parent;
    if (v.held && parent && parentAt.equals(parent.matrixWorld)) return;
    walk.call(h, force);
    if (parent) parentAt.copy(parent.matrixWorld);
  };
  h.traverse((o) => {
    const s = (o as THREE.SkinnedMesh).isSkinnedMesh ? (o as THREE.SkinnedMesh).skeleton : null; if (!s) return;
    const update = s.update; s.update = function () { if (!v.held) update.call(s); };
  });
}
/** #12300: of two points the one at the body's left, then the one at its right. */
const eachSide=<P extends readonly [number,number,number]>(a:P,b:P,{rotation:{y}}:THREE.Object3D):[P,P]=>(b[2]-a[2])*Math.cos(y)+(b[0]-a[0])*Math.sin(y)>0?[a,b]:[b,a];
export class HumanViews {
  readonly group = new THREE.Group();
  /** #12068: how two who face each other hold hands: take-replay.ts fetches it for the first such pair. */
  facingHold?: typeof import('./facing-hold.ts');
  /** Render-time pose rate only: a body further from the eye, or outside the view, keeps its last pose for a few frames
   *  (every 2nd frame to `farM`, every 4th beyond, every 8th off screen, every 64th where its shadow does not come
   *  near the view either; the skinned mesh itself is still drawn). Speaking
   *  bodies and bodies within `nearM` are posed every frame. Nothing here moves a body or owns a movement path.
   *  V11 (#2618): a body is in the view if it is at its sampled place or where it is drawn now, so a held pose never
   *  lingers in view; a body that comes into view is posed on that frame, whatever its rate; and a body neither posed
   *  this frame nor in the view is held: three's matrix walk and bone upload skip its rig (holdable), so its drawn pose
   *  and its shadow stay exactly what they were. */
  viewer: HumanViewer | null = null;
  /** #12055: how what is in the hands follows them, in a file of its own: take-replay.ts gives it to the bodies the page draws. */
  hands?: typeof import('./hands-follow.ts');
  private poseFrame = 0;
  /** Last render(): bodies posed / skipped by the pose-rate throttle, in the view, come into view, held (diagnostics). */
  readonly poseStats = { posed: 0, skipped: 0, shown: 0, entered: 0, held: 0, /** Posed by catchUp() besides. */ late: 0 };
  private poseDue(v: View): boolean {
    if (!this.viewer || !v.posedOnce || v.speaking) { v.out = v.shade = -Infinity; return true; }
    const p = v.cur.p, was = v.out!, now = this.outOf(v, p), due = this.due(v, p, now, contacts(v), this.poseFrame);
    v.out = now.out; v.shade = now.shade;
    if (v.out <= BODY_R) { this.poseStats.shown++; if (was > BODY_R) this.poseStats.entered++; }
    return due;
  }
  /** How far outside the view a body at `p` is, metres (0 or less inside), or where it is drawn now if that is nearer; and
   *  the same for what is nearest of it and its shadow. */
  private outOf(v: View, p: readonly number[]): Out {
    const at = v.rig.holder.position, sun = this.viewer!.sun, high = SHADE_H + Math.max(0, p[1] - (humanGroundAt(p[0], p[2]) ?? 0)); let out = Infinity, shade = Infinity;
    for (const q of [p, [at.x, at.y, at.z]]) {
      _bodyAt.set(q[0], q[1] + 0.9, q[2]);
      if (sun) _shadeAt.set(q[0], q[1] + SHADE_H, q[2]).addScaledVector(sun, -SHADE_SLOPE * high / Math.max(sun.y, 0.05)); else _shadeAt.copy(_bodyAt);
      let body = -Infinity, both = -Infinity;
      for (const plane of this.viewer!.frustum.planes) {
        const d = plane.distanceToPoint(_bodyAt);
        body = Math.max(body, -d); both = Math.max(both, -Math.max(d, plane.distanceToPoint(_shadeAt)));
      }
      out = Math.min(out, body); shade = Math.min(shade, both);
    }
    return { out, shade };
  }
  /** Whether the draw `frame` poses a body that will be at `p`. `hands`: a hand on something or a grip: contact chains
   *  follow moving targets every draw. A body that comes into the view, or near it, is posed on that draw. Outside the view it
   *  is posed as if it were in it while its shadow falls there, or while it is near and holds something that may reach there. */
  private due(v: View, p: readonly number[], now: Out, hands: boolean, frame: number): boolean {
    const w = this.viewer!, holds = hands || !!v.propWanted || !!v.heldEntries?.entries.length;
    const seen = (o: Out) => o.shade <= BODY_R || holds && o.shade <= NEAR_VIEW_M, near = now.shade <= NEAR_VIEW_M, was: Out = { out: v.out!, shade: v.shade! };
    if (seen(now) && (hands || !seen(was)) || now.out <= BODY_R && was.out > BODY_R || near && was.shade > NEAR_VIEW_M) return true;
    const d = Math.hypot(p[0] - w.eye.x, p[1] + 0.9 - w.eye.y, p[2] - w.eye.z);
    const breathes = v.asleepCache && v.activity === ASLEEP && p.every((x, i) => x === v.prev.p[i]); // #11075: settled asleep on the ground
    const every = seen(now) ? breathes ? d < w.nearM ? 4 : 8 : d < w.nearM ? 1 : d < w.farM ? 2 : 4 : near || holds ? 8 : FAR_OUT_EVERY; // (what one holds may give light, far)
    return every === 1 || (frame + Math.floor(v.vary * FAR_OUT_EVERY)) % every === 0;
  }
  /** Who this body does something together with, and what it holds along with others: those are posed on the same draws. */
  private *linked(v: View): Generator<string> {
    if (v.partner) yield v.partner;
    if (v.handHold?.with) yield v.handHold.with;
    if (v.load) yield v.load;
  }
  /** The views this draw poses. One that is linked to a posed one (a partner, another hand on the same load) goes with it. */
  private dueNow(): Set<View> {
    const due = new Set<View>(), ids = new Set<string>();
    for (const [id, v] of this.views) if (this.poseDue(v)) { due.add(v); const links = [...this.linked(v)]; if (links.length) { ids.add(id); for (const l of links) ids.add(l); } }
    if (ids.size) for (const [id, v] of this.views) if (!due.has(v) && (ids.has(id) || [...this.linked(v)].some((l) => ids.has(l)))) due.add(v);
    return due;
  }
  private drawing: { alpha: number } = { alpha: 1 };
  private posedNow = new Set<View>();
  /** Whether the last render() or catchUp() posed this body. */
  posedOnLastDraw(id: string): boolean { const v = this.views.get(id); return !!v && this.posedNow.has(v); }
  /** Poses a body the last draw left out, as that draw would have. */
  private poseLate(id: string, v: View) {
    v.held = false; this.pose(v, this.drawing.alpha); v.placed = placeOf(v, this.drawing.alpha); this.posedNow.add(v);
  }
  /** #8118: the page sets the camera after it poses the people (it follows a drawn body). Asked once the camera of this
   *  picture is final: the bodies a cut or a fast turn has brought into the view, or near it, are posed now, not a picture
   *  late. `viewer` holds the final view. Returns whom it posed. */
  catchUp(): string[] {
    const late: string[] = []; if (!this.viewer) return late;
    for (const [id, v] of this.views) {
      if (!v.posedOnce) continue;
      const now = this.outOf(v, v.cur.p), came = now.out <= BODY_R && v.out! > BODY_R || now.shade <= BODY_R && v.shade! > BODY_R || now.shade <= NEAR_VIEW_M && v.shade! > NEAR_VIEW_M;
      v.out = now.out; v.shade = now.shade;
      if (came && !this.posedNow.has(v)) { this.poseLate(id, v); late.push(id); }
    }
    this.poseStats.late = late.length;
    return late;
  }
  /** The readout of a body's pose at the last draw: by posing it once more, also one that draw left out (its last pose is an
   *  older moment's). Where the page has moved a posed body since (a boat under it), it stays. */
  private tell(id: string, v: View) {
    if (!v.posedOnce) return;
    const h = v.rig.holder, p = h.position.clone(), q = h.quaternion.clone(), posed = this.posedNow.has(v);
    if (posed) this.pose(v, this.drawing.alpha); else this.poseLate(id, v);
    if (posed) { h.position.copy(p); h.quaternion.copy(q); h.updateMatrixWorld(true); }
  }
  private stationBeat:DepictionBeat|null=null;
  /** Explicit renderer phase only; cannot admit an activity or replace hands. */
  setStationBeat(beat:DepictionBeat|null){this.stationBeat=beat?{...beat}:null;}
  protected views = new Map<string, View>();
  /** #11302: the bodies whom an act may be aimed at: also for a pose worked out apart, by views that hold one body only. */
  private around = this.views;
  /** Authoritative draw identity; uploaded GLTF node names cannot masquerade as another actor. */
  bodyObject(id:string):THREE.Object3D|null{return this.views.get(id)?.rig.holder??null;}
  protected templates: Template[] = [];
  private bodyTemplates:ReadonlyMap<string,Template>=new Map();
  setBodyTemplates(templates:ReadonlyMap<string,Template>){this.bodyTemplates=templates;}
  private flights: Flight[] = [];
  protected climbs: { id: string; path: [number, number, number][] }[] = [];

  private heldPictureFactory?: HeldPictureFactory;
  private readonly heldPictures = new Map<string, Map<string, {key:string; picture:HeldPicture; hand:'left'|'right'}>>();
  setHeldPictureFactory(factory: HeldPictureFactory | undefined) { this.clearHeldPictures(); this.heldPictureFactory = factory; }
  protected clearHeldPictures(id?: string) { for (const [actor, pictures] of this.heldPictures) if (id === undefined || id === actor) { for (const p of pictures.values()) p.picture.dispose(); this.heldPictures.delete(actor); } }

  private readonly humanPresets: boolean;
  /** Draws only a pose that a change starts from: what is laid over the finished picture (a sleeper's head) is left out, or it came twice. */
  private sources = false;
  private source(): HumanViews { const views = new HumanViews(false); views.sources = true; return views; }

  constructor(humanPresets = false) {
    this.humanPresets = humanPresets;
    this.group.name = 'engine humans';
  }

  setTemplates(ts: Template[]) {
    // Materials only: shared in-place surface finish on each template's own GLB materials (every clone shares
    // them), before any rig or appearance preset is prepared. Idempotent; rigs/geometry untouched.
    for (const t of ts) applyHumanFinish(t.name, t.gltf.scene);
    this.templates = ts;
  }
  /** Optional presentation readiness, never a simulation/action barrier. */
  async appearancesSettled(ids?:ReadonlySet<string>){await Promise.all([...this.views].filter(([id])=>!ids||ids.has(id)).flatMap(([,v])=>v.appearance?[v.appearance.ready]:[]));}
  appearanceStatus(){return [...this.views].map(([id,v])=>({id,...(v.appearance?.snapshot()??{state:'simple',presetId:null,template:v.rig.template.name,ownedMaterials:0})}));}
  protected syncAppearance(v:View,key:string|undefined){
    if(!this.humanPresets||v.appearance&&v.appearanceSoulKey===key)return;
    if(v.appearance&&!v.appearance.retire())return; // retain foreign-reference quarantine, never stack owners
    v.appearanceSoulKey=key;const a=v.appearance=new HumanActorAppearance(v.rig.model,v.rig.appearance,key);
    // a preset recolours the body's own primitives: draw those while it is attached (body-merge.ts)
    void a.ready.then(()=>{if(v.appearance===a)setBodyMerged(v.rig,a.snapshot().state!=='attached');});
  }

  /** Stair flights people may be on (the Spatial scene's usable stairs links; call when they change). */
  setStairs(links: Link[]) {
    this.flights = links.map(flightOf).filter((f): f is Flight => !!f);
    this.climbs = links.filter((l) => l.kind === 'climb').map((l) => ({ id: l.id, path: l.path as [number, number, number][] }));
  }
  private supplementalFlights:readonly Flight[]=[];
  setSupplementalStairs(flights:readonly Flight[]){this.supplementalFlights=flights;}

  /** Lab activity attention; a bounded head turn, never rotates a claimed seated body. Call once per tick. */
  setAttention(targets: Record<string, [number, number]>) {
    for (const [id, v] of this.views) {
      const q = targets[id];
      const want = q && v.cur.walkW < 0.1 ? Math.max(-0.65, Math.min(0.65, (Math.atan2(q[1] - v.cur.p[2], q[0] - v.cur.p[0]) - v.cur.yaw + Math.PI * 3) % (Math.PI * 2) - Math.PI)) : 0;
      const prior = v.gaze?.cur ?? 0;
      v.gaze = { prev: prior, cur: prior + Math.max(-0.1, Math.min(0.1, want - prior)) };
    }
  }
  attention() { return [...this.views].map(([id, v]) => ({ id, turn: v.gaze?.cur ?? 0 })); }
  /** Bodies speaking right now (viewer speech): seated and standing talkers gesture with the library talking clips. */
  setSpeaking(ids: ReadonlySet<string>) { for (const [id, v] of this.views) v.speaking = ids.has(id); }

  /** The flights in use (tests: tread tops). */
  stairs() {
    return [...this.flights,...this.supplementalFlights].map((f) => ({ id: f.id, o: f.o, dir: f.dir, going: f.going, width: f.width, yBottom: f.yBottom, yTop: f.yTop, treads: f.treads.map((t) => ({ ...t })) }));
  }

  clear() {
    this.clearHeldPictures();
    for (const v of this.views.values()) {
      v.appearance?.retire();
      v.rig.mixer.stopAllAction();
      v.rig.mixer.uncacheRoot(v.rig.model);
      disposeSkeletons(v.rig.model);
    }
    this.views.clear();
    this.group.clear();
  }

  protected make(id: string, s: Snap, activity: string,publicSoulKey?:string,bodyModel?:string, sourceOnly = false): View {
    const rig = createRig(bodyModel?this.bodyTemplates.get(bodyModel)!:templateFor(id, this.templates)!);
    if (!sourceOnly) mergeRigBody(rig);   // a classic body's primitives draw as one (body-merge.ts)
    rig.holder.name = id;
    rig.holder.traverse(o=>{
      o.userData.entity=id;const m=o as THREE.SkinnedMesh,p=THREE.SkinnedMesh.prototype;
      if(m.isSkinnedMesh&&m.computeBoundingSphere===p.computeBoundingSphere&&m.getVertexPosition===p.getVertexPosition&&m.applyBoneTransform===p.applyBoneTransform)m.computeBoundingSphere=computeBodySphere;
    });
    this.group.add(rig.holder);
    const arms = armsOf(rig), legs = legsOf(rig), spine = spineOf(rig);
    const touched = [...arms.flatMap((a) => [a.upper, a.lower, a.shoulder, a.hand, ...a.fingers, ...a.thumb]), ...legs.flatMap((l) => [l.upper, l.lower, l.foot]), spine?.body, spine?.hips, spine?.abdomen, spine?.torso, spine?.head, rig.model.getObjectByName('Root')];
    const saved = touched.filter((o): o is THREE.Object3D => !!o).map((o) => ({ o, p: o.position.clone(), q: o.quaternion.clone() }));
    const h = hashId(id);
    const v: View = { rig, prev: s, cur: { ...s }, speed: 0, activity, age: 0, base: activity, arms, legs, spine, seat: SEAT_DEFAULT, vary: (h % 1000) / 1000, cross: ((Math.imul(h, 2654435761) >>> 15) & 1) === 1, saved, layered: false, reachRatio: [], ankle: [], footRest: [], footLat: [], surf: { foot: new Map(), hand: new Map() }, dist: 0 };
    v.clipReference=[];rig.model.traverse(o=>{if((o as THREE.Bone).isBone)v.clipReference!.push({o,p:o.position.clone(),q:o.quaternion.clone(),s:o.scale.clone()});});
    // The reference is sampled in the standing Idle pose, which turns the whole-body bone about 27 degrees and squares the
    // chest again further up. The seated loops carry no track for that bone (it rests there), so they must fall back to
    // the rig's rest turn: with Idle's, every seated chest and head drew that far off the seat's forward.
    // #6913: the same holds for every bone and property a playing clip has no track for (the finger tips, the shoulders'
    // offsets): it rests where the rig puts it, as a page that played through has always drawn it.
    const rest=new Map<string,THREE.Object3D>();rig.template.gltf.scene.traverse(o=>{if((o as THREE.Bone).isBone)rest.set(o.name,o);});
    for(const s of v.clipReference){const r=rest.get(s.o.name);if(r){s.p.copy(r.position);s.q.copy(r.quaternion);s.s.copy(r.scale);}}
    measure(v);
    holdable(v);
    this.views.set(id, v); void lapReady(); if (this.views.size > 1) void hugReady();
    if(!bodyModel)this.syncAppearance(v,publicSoulKey);
    return v;
  }

  /**
   * Where the body should be (posture.ts) for this moment's hand targets: the hand points it is given.
   * Seated people and people without targets stand neutral.
   */
  protected postureGoal(v: View, e: Entity, walking: boolean): Posture {
    const d = v.dims;
    if (!d || SEATED.has(v.base) || v.frame?.kind === 'ladder') return NEUTRAL;
    const down = kneelShare(v); if (down > 0) return { drop: kneelDrop(d) * down, bend: 0, rise: 0, kneel: down };
    // (#9788: and out of a squat for a thing that lies low, no higher than that one still is)
    if (v.stoop) { const p = stoopPosture(d, v.stoop); return p.drop > 1e-4 || p.bend > 1e-4 ? { ...p, drop: Math.max(p.drop, hipsDown(v)) } : p; }
    // on a stance with a load the body turns on the rod toward it (frame-gait.ts): solve in that frame
    const turned = v.frame?.kind === 'stance' ? stanceFacing(v.frame, [e.pose.p[0], e.pose.p[2]], handList(e.human?.hands ?? {})) : null;
    const yaw = turned ?? e.pose.yaw, c = Math.cos(yaw), s = Math.sin(yaw), o = e.pose.p;
    const toBody = (x: number, y: number, z: number, side: number): Target => {
      const rx = x - o[0], rz = z - o[2], lat = -rx * s + rz * c;
      return { f: rx * c + rz * s, lat: side < 0 ? Math.min(lat, -0.01) : Math.max(lat, 0.01), up: y - o[1] };
    };
    const ts: Target[] = [];
    const hands = e.human?.hands;
    if (hands && (hands.left || hands.right)) {
      if (hands.left) ts.push(toBody(hands.left[0], hands.left[1], hands.left[2], -1));
      if (hands.right) ts.push(toBody(hands.right[0], hands.right[1], hands.right[2], 1));
    }
    const style = styleFor(v.activity, walking);
    // A carrier is planned for LOAD_REACH, both its hands: the free search stopped its shoulders where the far hand of a held
    // beam fell up to 4 cm short of its contact. A walking carrier is planned as a standing one: the walk's own limits (8 cm, 25 degrees)
    // left that hand up to 8 cm short, and the hands stay on the load before the gait keeps its shape.
    const carried = v.carryWeight !== undefined && !!hands && !!(hands.left || hands.right);
    const pz = carried ? loadPosture(d, ts, LOAD_REACH) : solvePosture(d, ts, style);

    // on a frame's bracing: crouch / bend on the rod, never kneel or rise onto the toes
    const weight = v.carryWeight;
    const blended = weight === undefined ? pz : {drop:pz.drop*weight, bend:pz.bend*weight, rise:pz.rise*weight, kneel:pz.kneel*weight};
    return v.frame?.kind === 'stance' ? { ...blended, kneel: 0, rise: 0 } : blended;
  }

  /**
   * Random-access pose for take replay: set every rig straight from a sampled frame (no tick
   * history, so scrubbing backwards or jumping gives the same picture as playing through; sit is
   * therefore fully in or out, at the default seat height — takes carry no fixtures; postures are
   * solved for the frame without the 0.4 s blend).
   * Rigs for ids missing from `frame` are removed. Follow with `render(1)`.
   */
  setFrame(frame: SampledHuman[], t: number, parts: Record<string, Entity> = {}, rigBudget?:RigCreationBudget) {
    if (!this.templates.length&&!this.bodyTemplates.size) return;
    const seen = new Set<string>();
    // #8116: of the bodies not built yet, which a capped frame builds: the followed one first, then the nearest in view
    const templateOf=(f:SampledHuman)=>f.bodyModel?this.bodyTemplates.get(f.bodyModel):templateFor(f.id,this.templates);
    const first=rigBudget&&this.viewer?firstRigs(frame.filter(f=>{const wanted=templateOf(f);return wanted&&this.views.get(f.id)?.rig.template!==wanted;}),this.viewer,rigBudget.remaining):null;
    for (const f of frame) {
      if(f.bodyModel?!this.bodyTemplates.has(f.bodyModel):!templateFor(f.id,this.templates))continue;
      seen.add(f.id);
      // a record that goes straight between standing and a seat draws the old engine's own sit-down / stand-up phase
      const pc = f.postureChange, seatPlan = seatTransition(pc, f.activity ?? 'idle', f.baseActivity);
      const seatMove = seatPlan ? pc!.age < seatPlan.end ? seatPlan : null : pc ? postureNow(pc, f.activity ?? 'idle', f.baseActivity) : null;
      const act = seatMove?.activity ?? f.activity ?? 'idle';
      const base = baseOf(act, seatMove?.activity ?? f.baseActivity);
      let v = this.views.get(f.id);
      const wanted=f.bodyModel?this.bodyTemplates.get(f.bodyModel):templateFor(f.id,this.templates);
      // A live arrival can finish many unique templates together. Defer only new rigs, keeping every existing actor
      // on the current sample (and its old body until a replacement can be made). No pose is queued across frames.
      if((!v||v.rig.template!==wanted)&&(!rigBudget||rigBudget.remaining>0&&(!first||first.has(f.id)))){
        if(v){v.rig.mixer.stopAllAction();v.rig.mixer.uncacheRoot(v.rig.model);v.appearance?.retire();disposeSkeletons(v.rig.model);v.rig.holder.removeFromParent();this.views.delete(f.id);this.clearHeldPictures(f.id);}
        v=this.make(f.id, { p: [...f.p], yaw: f.yaw, walkW: 0, walkT: 0, idleT: 0, sitW: 0, warmW: 0, expressionT: t, pose: NEUTRAL, hands: {} }, act,f.publicSoulKey,f.bodyModel);if(rigBudget)rigBudget.remaining--;
      }
      if(!v)continue;
      if(!f.bodyModel&&v.rig.template===wanted)this.syncAppearance(v,f.publicSoulKey);
      const walkDur = v.rig.walk.getClip().duration, idleDur = v.rig.idle.getClip().duration;
      v.activity = act;
      v.formPress=formPresses(f.formPress); v.pointAim=pointAimOf(f.pointAim); v.pointAimTime=f.pointAimTime; v.gestureHand=f.gestureHand; v.dozes=f.dozes; v.loopHand=f.loopHand; v.moveHand=f.moveHand; v.handAt=f.handAt; v.otherAt=f.otherAt; v.takenAt=f.takenAt; v.given=f.given; v.reaches=f.reaches; v.lows=f.lows; v.onBeat=f.onBeat; v.gestureSpan=f.gestureSpan; v.gestureSpanTime=f.gestureSpanTime;
      v.shore = f.shore;
      v.shoreTime = f.shoreTime;
      v.waterTransition = f.waterTransition;
      v.base = base;
      v.carryWeight = f.carryWeight; v.stoop = f.stoop; v.pedals = f.pedals; v.rounds = f.rounds; v.rider = f.rider; v.under = f.under; if (v.stroke = f.stroke) void strokeReady();
      v.on = f.on;
      v.frame = frameCtx(f.on, act, (id) => parts[id], this.climbs);
      v.holdLine = f.holdLine; v.holdTime = f.holdTime;
      const seatHeight = seatPlan?.activity === 'stand-up' ? f.seatOrigin?.height ?? f.seatHeight : f.seatHeight;
      v.seat = act==='cycle'?BIKE_SADDLE:SEATED.has(base)&&!f.on&&typeof seatHeight==='number'&&Number.isFinite(seatHeight)&&seatHeight>0&&seatHeight<=1.2?seatHeight:SEAT_DEFAULT;
      v.bench = LYING.has(act)||act==='bench-press'?(typeof f.seatHeight==='number'&&Number.isFinite(f.seatHeight)&&f.seatHeight>0?f.seatHeight:0):0;
      v.groundSeat = onGround(act, f.baseActivity);
      if (v.groundSeat) v.seat = GROUND_SEAT;
      v.propWanted = f.heldEntries?.entries.length===0 ? undefined : f.prop;
      v.heldEntries = f.heldEntries; v.strum = f.strum;
      v.nativeHands = f.nativeHands;
      v.consumeMove = f.consumeMove;
      v.instrument=f.instrument;v.playedAt=f.playedAt;v.game=f.game;v.gameTick=f.gameTick;v.gameDt=f.gameDt;
      v.speed = typeof f.speed === 'number' ? f.speed : 0;
      v.gait = chooseGait(v.gait, v.speed, t, act === 'jog' || act === 'run'); v.running = v.gait.running;
      // #6912: a one-off gesture's age is the clock less the take's record of its start (`gestureSpan`), never the take
      // window's history, which has none when the window began after the gesture did (a seek, a link to a moment). Once
      // it has ended, the body is back on its base activity from the record's end, and the gesture it comes from ran
      // from the record's start to its end.
      const span = f.gestureSpan, spanNow = f.gestureSpanTime, spanOn = !!span && spanNow !== undefined && spanNow >= span.start;
      const spanAge = spanOn && span!.activity === act && spanNow! < span!.end ? (spanNow! - span!.start) / 1e6 : undefined;
      const spanBack = spanOn && spanNow! >= span!.end && f.activityAge === undefined && (act === 'idle' || act === f.baseActivity);
      v.since = seatMove?.activity ? seatMove.since : spanAge ?? f.activityAge ?? (spanBack ? (spanNow! - span!.end) / 1e6 : undefined);
      v.into = spanAge !== undefined && f.prevActivity === 'reach' && f.activityAge !== undefined && f.activityAge < spanAge ? f.activityAge : undefined;
      v.clipOrigin = f.clipOrigin;
      v.seatSample = seatPlan || SEATED.has(base) || f.clipOrigin && SEATED.has(baseOf(f.clipOrigin.sample.activity ?? 'idle', f.clipOrigin.sample.baseActivity)) ? f : undefined;
      v.seatPlan = seatPlan; v.seatGlide = f.seatGlide; v.layGlide = f.layGlide && !f.on && !f.handHold ? f.layGlide : undefined; v.layBy = f.layBy; v.layBeside = f.layBeside; v.layIn = f.layIn; if (f.layIn || f.layGlide?.edge) void insideReady();
      v.heldArmOrigin=f.heldArmOrigin;v.heldArmKnown=f.heldArmKnown;
      v.postureChange = f.postureChange;
      v.restFrom = f.restAge === undefined ? undefined : t - f.restAge;
      v.restAge = f.restAge;
      v.walkAge = f.walkAge;
      v.restAgeAtWalk = f.restAgeAtWalk;
      v.restAgeAtReach = f.restAgeAtReach; v.prevReach = f.prevReach;
      v.prevAct = f.prevActivity ?? (spanBack ? span!.activity : undefined);v.prevInstrument=f.prevInstrument;v.prevMoveHand=f.prevMoveHand;v.prevSpan=f.prevSpan;
      v.prevDuration = spanOn && spanNow! >= span!.end && v.prevAct === span!.activity ? (span!.end - span!.start) / 1e6 : f.prevActivityDuration;
      v.prevFrom = f.prevActivityFrom;
      v.prevDrawn = f.prevActivityFrom !== undefined && !CLIP_BODY.has(f.prevActivityFrom) ? f.prevActivityDuration : undefined;
      v.prevWaveDuration=f.prevWaveDuration;v.waveRestAge=f.waveRestAge;v.waveSamples=spanOn?gestureWaves(f.waveSamples,span!,spanNow!):f.waveSamples;v.waveClock=f.waveClock;
      v.prevBase = v.prevAct === undefined ? undefined : baseOf(v.prevAct, f.prevBaseActivity ?? (f.postureChange ? undefined : f.baseActivity)); // #8653: no base recorded in the windows kept and no change of posture: the same one
      v.partner = f.partner; v.load = f.load;
      v.partnerP = undefined;
      v.handHold = f.handHold; v.hgTick = f.handGameTick; v.hgDt = f.handGameDt; v.holdP = undefined;
      v.dist = f.walkDist;
      const water=!!waterMotionAt(f.id,act,f.shoreTime??t,f.shore)&&!f.hands?.left&&!f.hands?.right&&!f.on;
      const transition=f.waterTransition,targetWeight=transition?.weight??1,priorWater=transition?.origins.reduce((sum,x)=>sum+(x.pose?x.weight:0),0)??0;
      const free=!f.hands?.left&&!f.hands?.right&&!f.on;
      const waterWeight=free?clamp01((water?targetWeight:0)+(1-targetWeight)*priorWater):0;
      const walk = SEATED.has(base) ? 0 : f.walk * (1-waterWeight);
      const e = { id: f.id, def: 'human', kind: 'human', pose: { p: f.p, yaw: f.yaw }, human: { activity: act, level: 0, hands: f.hands } } as unknown as Entity;
      const snap: Snap = {
        p: [...f.p],
        yaw: f.yaw,
        walkW: walk,
        walkT: ((f.walkDist / v.rig.template.walkSpeed) % walkDur + walkDur) % walkDur,
        idleT: (t + (f.id.length * 0.37) % 1) % idleDur,
        sitW: base === 'sit' ? 1 : SEATED.has(base) ? 0.5 : 0, // sit-down / stand-up: halfway (no timing here)
        expressionT: t,
        warmW: 0, // no fire position in a take frame
        pose: this.postureGoal(v, e, walk > 0.5),
        hands: copyHands(f.hands),
      };
      v.age = 0;
      v.prev = v.cur = snap;
    }
    for (const [id, v] of this.views)
      if (!seen.has(id)) {
        v.rig.mixer.stopAllAction();
        v.rig.mixer.uncacheRoot(v.rig.model);
        v.appearance?.retire();
        disposeSkeletons(v.rig.model);
        this.group.remove(v.rig.holder); if (v.bike) this.group.remove(v.bike);
        this.views.delete(id);this.clearHeldPictures(id);
      }
    for (const f of frame) { const v = this.views.get(f.id); if (v?.partner) { const q = frame.find((g) => g.id === v.partner); v.partnerP = q ? new THREE.Vector3(...q.p) : undefined; } }
    // entry 35: the hand partner's drawn root (both bodies draw their joined hands to one point between them)
    for (const f of frame) { const v = this.views.get(f.id); if (v?.handHold) { const q = frame.find((g) => g.id === v.handHold!.with); v.holdP = q ? new THREE.Vector3(...q.p) : undefined; } }
  }

  /** #11091: a body in the view that this draw does not pose, and that the world moves without its walking (it sits or
   *  stands on something that goes, or holds on to it), is put where the world has it, as a whole and in the pose it has,
   *  with what is drawn beside it: it goes as smoothly as what carries it, and costs no pose. One that walks, or is on its
   *  way to or from a seat, has its feet on the ground and waits for its next pose. */
  private takeAlong(v: View, alpha: number) {
    if (!v.placed || Math.max(v.prev.walkW, v.cur.walkW) > .01 || v.seatGlide && v.seatGlide.u < 1) return;
    const was = v.placed, now = placeOf(v, alpha); if (now.every((x, i) => x === was[i])) return;
    _along.makeRotationY(was[3] - now[3]); _from.set(-was[0], -was[1], -was[2]).applyMatrix4(_along);
    _along.setPosition(_from.x + now[0], _from.y + now[1], _from.z + now[2]);
    v.rig.holder.applyMatrix4(_along); v.bike?.applyMatrix4(_along);
    for (const { picture } of this.heldPictures.get(v.rig.holder.name)?.values() ?? []) picture.object.applyMatrix4(_along);
    v.placed = now;
  }

  /**
   * Apply interpolated pose/animation. alpha ∈ [0,1] = fraction of the next tick elapsed.
   * `reach`: nearest point of a gripped part (components.ts) for grips without a known slot.
   */
  /** Entry 36: who plays the piano or the drums now (a singer sings along with the nearest), rebuilt each render. */
  private players: { id: string; p: readonly number[]; kind: 'piano' | 'drums' }[] = [];
  render(alpha: number) {
    PLAY_MOTION.value.set(0, 0, 0, 0); // empty playground seats hang at rest; riders set theirs below
    this.players.length = 0;
    for (const [id, v] of this.views) if (v.activity === 'play-piano' || (v.activity === 'play-music' && v.instrument === 'drums')) this.players.push({ id, p: v.cur.p, kind: v.activity === 'play-piano' ? 'piano' : 'drums' });
    this.poseFrame++; const st = this.poseStats; st.posed = st.skipped = st.shown = st.entered = st.held = st.late = 0;
    this.drawing = { alpha }; const now = this.posedNow = this.dueNow();
    for (const v of this.views.values()) {
      const due = now.has(v);
      // A resumed pose needs fresh matrices throughout reconstruction, including ground fitting.
      if (due) { v.held = false; this.pose(v, alpha); v.placed = placeOf(v, alpha); v.posedOnce = true; st.posed++; } else { v.diag = v.told = undefined; st.skipped++; } // (what was read of its last pose is not this draw's)
      v.held = !due && v.out! > BODY_R; if (v.held) st.held++; else if (!due) this.takeAlong(v, alpha);
      for (const item of this.heldPictures.get(v.rig.holder.name)?.values() ?? []) item.picture.object.visible = v.rig.holder.visible;
    }
    // the dock shows one bicycle fewer for each one out under a rider (decorative-motion 'dock-bike')
    let out = 0; for (const v of this.views.values()) if (v.bike?.visible) out++; PLAY_MOTION.value.w = out;
  }

  private pose(v: View, alpha: number, sourcePose = false) {
    const a = v.prev, b = v.cur, h = v.rig.holder;
    // Animation bindings capture original values when activated. Reset before activating any clip so random-access
    // evaluation cannot capture a previous procedural layer as the next clip's reference pose (#6913: a frame that skips
    // this reset starts no clip and stops none; one that would resets below, before the mixer applies).
    // Transition layouts change the lowest torso vertex; a prior-pose shortlist is not a valid contact sample.
    if(v.postureChange)v.restCache=undefined;
    const nativeHandOwner=!!(a.hands.left||a.hands.right||b.hands.left||b.hands.right);
    const pointFree=!!v.pointAim&&!nativeHandOwner&&!v.formPress?.length&&!v.handHold&&!v.propWanted&&!v.prop?.obj.visible&&!v.instrument&&!v.on;
    const clipHistoryReset=!!v.clipOrigin&&!v.speaking&&!v.instrument&&!v.propWanted&&!v.prop?.obj.visible&&(!v.handHold||v.handHold.moves)&&!v.on&&!v.formPress?.length&&v.cur.walkW<.01&&v.cur.sitW===0&&postureKind(v.activity,v.base)==='stand'&&postureKind(v.clipOrigin.sample.activity??'idle',v.clipOrigin.sample.baseActivity)==='stand';
    const plainIdle=v.activity==='idle'&&!pointFree&&!v.postureChange&&!clipHistoryReset&&!(v.heldArmKnown!==undefined&&(heldArmBinding(v)!==undefined||v.heldEntries===undefined));
    const seatReset=!!v.seatSample&&(SEATED.has(v.base)||!!v.seatPlan&&v.seatSample.postureChange!.age<v.seatPlan.end+ACT_BLEND);
    const mixReset=(!nativeHandOwner || seatReset) && !plainIdle;
    if(mixReset){
      clipsAnew(v.rig.mixer,v.rig.idle,v.rig.walk,v.clipReference??[]);v.layered=false;v.mixOrder=undefined;
    }
    h.position.set(a.p[0] + (b.p[0] - a.p[0]) * alpha, a.p[1] + (b.p[1] - a.p[1]) * alpha, a.p[2] + (b.p[2] - a.p[2]) * alpha);
    let yaw = lerpAngle(a.yaw, b.yaw, alpha);
    // library clips (clip-library.ts): what this body plays now, and what it played just before (crossfade)
    const tSec0 = lerp(a.expressionT, b.expressionT, alpha);
    const lib = this.libraryPlan(v, b, tSec0);
    // rack structure: a climber faces the frame (the engine keeps the stance / link heading), a person on the bracing faces it
    // #7453: on a line of holds each hand and foot goes on the hold the world's record names (hold-line-pose.ts)
    const fp = v.frame ? framePose(v.frame, [h.position.x, h.position.y, h.position.z], yaw, handList(lerpHands(a.hands, b.hands, alpha)))
      : v.holdLine && v.holdTime !== undefined ? holdLinePose(v.holdLine, v.holdTime, [h.position.x, h.position.y, h.position.z], yaw) : null;
    const fw = fp?.weight ?? 0;
    if (fp?.facing != null && fw > 0) yaw = lerpAngle(yaw, fp.facing, fw);
    h.rotation.y = -yaw;
    const w = (a.walkW + (b.walkW - a.walkW) * alpha) * (fp?.kind === 'beam' ? BEAM_WALK_W : 1) * (lib.still || v.groundSeat ? 0 : lib.up ?? (!ONCE_DOWN.has(v.activity) ? 1 : GAIT_ACTS.has(v.prevAct ?? '') ? 1 - smooth((v.since ?? CLIP_FADE) / CLIP_FADE) : 0));
    const { walk, idle, mixer, extra } = v.rig;
    const wt = b.walkT >= a.walkT ? a.walkT + (b.walkT - a.walkT) * alpha : b.walkT;
    // pulling a door toward you or a drawer out, the body steps backwards
    walk.time=wt;
    idle.time = b.idleT;
    // Body activity layer (activity-poses.ts): free hands only (engine hand points / grips win), never on a frame or prone.
    const tSec = lerp(a.expressionT, b.expressionT, alpha);
    const recordedPress = !!v.formPress?.some(p=>p.current!==false);
    const engineHands = !!(b.hands.left || b.hands.right || a.hands.left || a.hands.right);
    const freeBody = !v.on && !fp;
    // Shared Wave eases from its recorded onset and lowers from the attained
    // pose at a stop. Native hand/seat/walk owners keep the final authority.
    const waveReturn=(v.waveSamples?v.waveSamples.some(s=>s.released!==undefined):(v.prevAct==='wave'&&(v.since??Infinity)<WAVE_BLEND_SECONDS)) && (v.activity==='idle'||v.activity==='sit'||v.base==='sit'||GAIT_ACTS.has(v.activity)) && freeBody && !v.handHold;
    const waveActive=v.activity==='wave'||waveReturn;
    const wave=waveActive?wavePose(v.waveSamples??[v.activity==='wave'?{age:v.since}:{released:v.since,duration:v.prevWaveDuration}],v.waveClock??tSec):null;
    const waveBlend=wave?.weight??0;
    const waveTime=wave?.fallbackTime??tSec;
    // #6028: the rig's Wave clip waves the left arm (WAVE_CLIP_HAND); a wave recorded on the other hand is the activity's pose on that arm.
    const waveClip = waveActive && !!extra.wave && !engineHands && b.sitW === 0 && (v.gestureHand ?? WAVE_CLIP_HAND) === WAVE_CLIP_HAND, interactClip = INTERACT.has(v.activity) && !!extra.interact && !engineHands && b.sitW === 0;
    // a library clip that does the whole body replaces the procedural frame; overlays (hands) stay on top of it
    const clipBody = !!lib.cur && CLIP_BODY.has(v.activity) && lib.cur.pick.body !== 'seat' && !(lib.cur.pick.body === 'ground-seat' && v.activity !== 'sit-ground');
    const pairPhase = v.partner && v.partner < h.name ? v.partner : h.name; // partners move in step
    const phaseOf = (activity: string) => v.onBeat === activity ? WORLD_BEAT : pairPhase; // #8127: so do an activity's members
    const styled = clipBody && v.onBeat === 'dance' && v.activity === 'dance' && danceStyle(h.name) !== 0; // #8127: its own arms over the dance clip
    // entry 36: a singer sings along with the nearest player (her head and breath follow the sung notes); just after her
    // singing ends, the singing frame eases out (the hand lets go of the mic) instead of snapping to the base posture
    const letGo = v.activity !== 'sing' && v.prevAct === 'sing' && (v.since ?? 9) < SING_LET_GO && !GAIT_ACTS.has(v.activity);
    const fluteRelease=v.activity==='idle'&&v.prevAct==='play-music'&&v.prevInstrument==='flute'&&v.since!==undefined&&v.since<.8;
    const pianoRelease=v.activity!=='play-piano'&&(v.prevAct==='play-piano'||v.prevAct==='play-music'&&(v.prevInstrument==='piano'||v.prevInstrument==='keyboard'||v.playedAt?.[5]))&&v.since!==undefined&&v.since<PIANO_FADE;
    // #5624: a one-off gesture is drawn from the record and the clock only, never from a frame drawn before: its age
    // (`since`, #6912) is the clock less the take's record of its start (`gestureSpan`); a bow's or a point's return to
    // rest over GESTURE_RETURN is the clock less its end (cut where it was interrupted). A take without that record (an
    // old recording) gives the age from its history; a bow or a point with neither began before this page joined, and
    // is drawn idle.
    const span=v.gestureSpan&&v.gestureSpanTime!==undefined&&v.gestureSpanTime>=v.gestureSpan.start&&RETURNS.has(v.gestureSpan.activity)?v.gestureSpan:undefined;
    const spanNow=v.gestureSpanTime??0;
    const falls=!!span&&HANGS_BY_HANDS.has(span.activity)&&spanNow>=span.end&&GAIT_ACTS.has(v.activity); // #12300: whoever hung by their hands and walks off comes down first as they who stay
    const back=(falls||v.activity==='idle'||v.activity===v.base&&v.base.startsWith('sit'))&&span&&spanNow>=span.end?(spanNow-span.end)/1e6:-1, gestureBack=back>=0&&back<GESTURE_RETURN;
    const drawnAct=RETURNS.has(v.activity)&&v.since===undefined?'idle':v.activity;
    const meetsOf=({start,meets:m}:GestureSpan)=>m&&{meets:{contact:(m.contact-start)/1e6,leaves:(m.leaves-start)/1e6,end:(m.end-start)/1e6,...(m.at?{at:m.at,...(()=>{const tall=v.dims?v.dims.pivotH+v.dims.sh.up:1.34;return{up:(m.at[1]-h.position.y)/tall,size:tall/1.34,...(m.other?{each:eachSide(m.at,m.other,h)}:{})};})()}:{})}}, meets=span&&meetsOf(span);
    const holds=this.hugOf(v),hug=holds&&{hug:holds},aside=this.seatTurnOf(v);
    const left=v.prevSpan&&v.prevSpan.activity===v.prevAct?{since:(v.prevSpan.end-v.prevSpan.start)/1e6,...hug,...meetsOf(v.prevSpan)}:undefined;
    const point = v.pointAim, pointNow = v.pointAimTime;
    // #6028: a one-hand gesture's frame on the arm the world recorded (the point below is aimed on its own recorded arm).
    const handed = (f: ActivityFrame | null, gesture: string, hand = v.gestureHand) => ONE_HAND_GESTURES.has(gesture) ? onRecordedHand(f, hand) : LOOPED.has(gesture) ? onRecordedHand(f, v.loopHand) : f;
    const pointEnd = point ? Math.min(point.ends.at(-1)!, point.cut ?? Infinity) : 0;
    const pointOwned = pointFree && point && pointNow !== undefined && Number.isFinite(pointNow) && pointNow >= point.start && pointNow < pointEnd + GESTURE_RETURN * 1e6
      && ['point','idle','sit'].includes(v.activity);
    const pointFrame = pointOwned ? activityFrame('point',v.base,tSec,h.name,{since:(pointNow-point.start)/1e6,
      ...(pointNow >= pointEnd ? {released:(pointNow-pointEnd)/1e6,priorAge:(pointEnd-point.start)/1e6} : {})}) : null;
    // P5e D2: while the point is out the head turns toward its target (up to 1.0 rad either way) with the arm's own
    // envelope and return; the chest keeps facing where the body faces.
    const pointHand = pointFrame?.hands?.[1];
    if (pointFrame && pointHand) {
      const turnTo = Math.atan2(point!.at[1] - h.position.z, point!.at[0] - h.position.x), d = Math.atan2(Math.sin(yaw - turnTo), Math.cos(yaw - turnTo));
      pointFrame.lookYaw = Math.max(-1, Math.min(1, d)) * Math.max(0, Math.min(1, (pointHand[2] + 0.6) / 0.62)) * (pointFrame.handW?.[1] ?? 1);
    }
    // #9637: a reach to the place of a thing the world hands over goes out over the last steps of the walk to it: the legs walk on
    const armsFree = w < 0.5 || falls || v.activity === 'reach' && !!v.handAt;
    const act1: ActivityFrame | null = !(recordedPress && v.activity === 'operate') && freeBody && !engineHands && armsFree && !waveClip && !interactClip && (!clipBody || styled) && lib.rise === undefined
      ? letGo ? activityFrame('sing', 'idle', tSec, pairPhase, { since: 9, released: v.since, accompanist: null })
      : fluteRelease ? activityFrame('play-music','idle',tSec-v.since!,pairPhase,{instrument:'flute',actorId:h.name,released:v.since,priorAge:v.prevDuration})
      : pointFrame ?? (gestureBack ? handed(activityFrame(span!.activity,v.base,tSec,phaseOf(span!.activity),{released:back,priorAge:(span!.end-span!.start)/1e6,...hug,...meets}),span!.activity)
      : pianoRelease ? activityFrame('play-piano',v.prevBase??'sit',tSec-v.since!,pairPhase,{actorId:h.name,playedAt:v.playedAt,released:v.since,priorAge:v.prevDuration})
      : handed(activityFrame(waveReturn?'wave':drawnAct, v.base, waveActive?waveTime:tSec, phaseOf(waveReturn?'wave':drawnAct), { overClip: styled, groundSeat: v.groundSeat, since: v.since, gap: v.partnerP ? Math.hypot(v.partnerP.x - h.position.x, v.partnerP.z - h.position.z) : undefined,...this.meetOf(v),...hug,...(span?.activity===v.activity?meets:{}),instrument:v.instrument,playedAt:v.playedAt,game:v.game,gameTick:v.gameTick,gameDt:v.gameDt,actorId:h.name, ...(v.activity === 'sing' ? { accompanist: accompanistOf(v.cur.p, this.players) } : {}) }),waveReturn?'wave':v.activity)) : null;
    // #9685: hands that reach at once go each to its own place by its own clock. The arm that begins later comes in from what it
    // did, and an empty one that is back first goes over to it, as an activity's frame does (no sooner than the other sets out:
    // almost back by then, it was there in one frame); one that holds a thing holds on.
    const act0 = act1?.reach === undefined || !v.reaches ? act1 : reachFrame(tSec, h.name, v.reaches, (hand, age, k) => {
      const { begun = age, gave } = v.reaches![hand]!;
      if (heldProjections(v.heldEntries, v.nativeHands).some((p) => p.hand === hand)) return 1;
      // A hand that goes on from one reach to its next is still that hand: neither eases again.
      return (begun < (v.since ?? 0) - .01 ? smooth(begun / ACT_BLEND) : 1) * (gave === undefined ? 1 : Math.max(smooth(k / .3), 1 - smooth(gave / ACT_BLEND)));
    });
    // posture-transition.ts: over a change of posture a face-down plank tilts up from (down to) the feet; after getting up
    // the standing activity's own frame eases in; between two standing activities their frames crossfade (ACT_BLEND)
    const pn = lib.posture;
    // A gesture owns its arm fade, not the free body's recorded floor-to-standing transition.
    const floorChange = v.layGlide ? undefined : v.postureChange;
    const floorAnchor = !!floorChange && posturePhaseEnds(floorChange,v.base,v.activity).some(end=>end<=floorChange.age&&floorChange.age-end<ACT_BLEND);
    const floorKinds = [postureKind(floorChange?.from??v.activity,floorChange?.fromBase),postureKind(v.activity,v.base)];
    const freeContactBody = freeBody && !nativeHandOwner && !v.formPress?.length && w < .01
      && a.sitW === 0 && b.sitW === 0 && !v.handHold && !v.partner && !v.propWanted && !v.prop?.obj.visible
      && !v.shore && !v.waterTransition?.origins.some(origin=>origin.pose!==null) && !v.instrument;
    const floorTransition = !!floorChange && (!!pn || floorAnchor) && floorKinds.some(kind=>kind==='back'||kind==='front')
      && floorKinds.every(kind=>['stand','back','front'].includes(kind)) && freeContactBody;
    const own = floorTransition || freeBody && !engineHands && armsFree && !waveClip && !interactClip && lib.rise === undefined && !letGo && !fluteRelease && !gestureBack && !pianoRelease && !waveActive;
    // #9684: what a clip drew fades with the clip, and the arms of a body that holds something from the record (below): never from the frame that clip stood in for
    const clipLeft = v.heldArmOrigin?.sample.activity === v.prevAct && CLIP_BODY.has(v.prevAct ?? 'idle') && !!lib.prev;
    const into = v.into ?? v.since, blendFrom = own && !pn && !clipLeft && !liesOver(v) && into !== undefined && into < ACT_BLEND && v.prevAct !== undefined && v.prevAct !== v.activity && !OWN_FADE.has(v.prevAct) && !OWN_FADE.has(v.activity) && !(recordedPress && (v.activity === 'operate' && v.prevAct === 'reach' || v.prevAct === 'operate'))
      && postureKind(v.prevAct, v.prevBase) === postureKind(v.activity, v.base) ? v.prevAct : null;
    let act: ActivityFrame | null = !own ? act0
      : pn?.tilt ? pn.frame ?? activityFrame(pn.tilt.act, v.base, tSec, phaseOf(pn.tilt.act), { actorId: h.name })
      : pn?.flat && clipBody && pn.flat.act === v.activity ? act0 // #11264: the clip has laid this body down already; the frame on top of it turned it over
      : pn?.flat ? pn.frame ?? blendFrames(null, activityFrame(pn.flat.act, v.base, tSec - (pn.flat.ago ?? 0), phaseOf(pn.flat.act), { actorId: h.name }), pn.flat.k)
      : pn ? blendFrames(null, act0, pn.settle)
      : blendFrom ? blendFrames(blendFrom === 'operate' && v.formPress?.length ? null : blendFrom === 'reach' && v.prevReach?.every((l) => l.ran !== undefined) ? reachFrame(tSec, h.name, Object.fromEntries(v.prevReach.map((l) => [l.hand, { age: l.ran! + l.age }]))) : handed(activityFrame(blendFrom, v.prevBase ?? 'idle', tSec, phaseOf(blendFrom), { actorId: h.name, since:v.prevDuration===undefined?undefined:v.prevDuration+v.since!, ...left }),blendFrom,v.prevMoveHand ?? v.gestureHand), act0, smooth(into! / ACT_BLEND))
      : act0;
    // #8439: a reach by a hand that holds the thing starts (a put) or ends (a take) at the carry point on its own envelope
    // (below), so that arm is never crossfaded with the plain posture, which would drop it, and the thing, to the side and
    // back: it follows the current frame alone (the reach, or after it the carry). The rest of the body crossfades as before.
    // #8653: so does any holding hand the current frame leaves free (no goal, or one where it only rests): it is drawn
    // holding (below), eased from the record by blendHeldArmOrigin. And how far a reach is out is the current frame's
    // alone, from the crossfade's first frame: taken from whichever frame is nearer, it jumped at the crossfade's middle.
    if (blendFrom && act) for (const {hand} of heldProjections(v.heldEntries, v.nativeHands)) {
      const k = hand === 'left' ? 0 : 1;
      if (!(v.activity === 'reach' || blendFrom === 'reach' ? v.reaches?.[hand] || hand === (v.gestureHand ?? 'right') : false) && act0?.hands?.[k] && !act0.rest?.[k]) continue;
      const hands: [HandGoal | null, HandGoal | null] = [act.hands?.[0] ?? null, act.hands?.[1] ?? null], handW: [number, number] = [act.handW?.[0] ?? 1, act.handW?.[1] ?? 1], rest: [boolean, boolean] = [act.rest?.[0] ?? false, act.rest?.[1] ?? false];
      hands[k] = act0?.hands?.[k] ?? null; handW[k] = act0?.handW?.[k] ?? 1; rest[k] = act0?.rest?.[k] ?? false;
      act = {...act, hands: hands[0] || hands[1] ? hands : null, handW, rest};
    }
    if (blendFrom && act && (v.activity === 'reach' || blendFrom === 'reach')) act = {...act, reach: v.activity === 'reach' ? act0?.reach : undefined};
    const tilt = pn?.tilt ? pn.tilt.k : 1;
    if(act&&pn?.tilt)act={...act,handW:[(act.handW?.[0]??1)*tilt,(act.handW?.[1]??1)*tilt]};
    if(act && waveActive && !waveClip)act.handW=act.hands?.[0]&&!act.hands[1]?[waveBlend,0]:[0,waveBlend];
    // #12300: and whoever goes from hanging straight into another act falls as far as they hung, whatever that act is
    const hung = !gestureBack && left && v.since !== undefined && HANGS_BY_HANDS.has(v.prevAct!) ? activityFrame(v.prevAct!, 'idle', tSec, h.name, { ...left, since: undefined, released: v.since, priorAge: left.since })?.hop : undefined;
    if (act && hung !== undefined) act = { ...act, hop: Math.max(act0?.hop ?? 0, hung) };
    h.rotation.z = 0; h.rotation.x = 0;
    let lieFloor = h.position.y;
    if (act?.lying) {
      // whole body on the ground along the heading: on the back (head behind the body point, hips over it) or face down
      // in a plank (feet at the body point); only the arms and the torso raise are layered on top
      const hip = v.dims?.hipH ?? 0.9, c = Math.cos(yaw), s = Math.sin(yaw);
      if (act.lying.face === 'back') { h.rotation.z = Math.PI / 2; h.position.x += c * hip; h.position.z += s * hip; const fit = lyingFloor(h.position.y, h.position.x, h.position.z, c, s); lieFloor = fit.y + (v.bench ?? 0); h.position.y = lieFloor + 0.1;
        // on a slope the whole body lies along the ground (head uphill or down), not level above its highest point
        if (fit.k !== 0 && !v.bench) h.quaternion.premultiply(_tilt.setFromAxisAngle(_axis.set(-s, 0, c), Math.atan(fit.k))); }
      else { h.rotation.z = -(Math.PI / 2 - act.lying.raise) * tilt; h.position.y += 0.06 * tilt; }
    } else if ((act?.hop ?? hung ?? 0) > 0 && b.sitW === 0) h.position.y += act?.hop ?? hung!;
    // a standing body pitched forward about its feet (a yoga flow's plank and dogs), still a standing posture
    if (act?.pitch && !act.lying && b.sitW === 0) h.rotation.z = -act.pitch;
    // leisure: a rider moves with the swing or the see-saw plank they sit on (play-motion.ts); the scenery seat follows
    if (act?.ride) { const seat = playSeatAt(act.ride.kind, h.position.x, h.position.z); if (seat) rideSeat(h, seat, act.ride.angle); }
    // clips: Run replaces Walk while running; Wave / Interact / Idle_Neutral take Idle's share
    // running: the library jog / sprint (speed-matched) where present, else the GLB's Run
    const jog = v.running ? libAction(v.rig, v.speed > SPRINT_SPEED && v.rig.template.sprintSpeed ? 'Sprint_Loop' : 'Jog_Fwd_Loop') : null;
    const runW = v.running && (jog || extra.run) ? w : 0;
    const runFallback = v.running && !jog && !extra.run && w > .05 ? runningGaitAt(Math.max(0,v.dist-v.speed*DT*(1-alpha)),v.speed) : null;
    const libShare = lib.cur || lib.prev || lib.talk ? 1 - w : 0;
    const curW = lib.cur ? libShare * (lib.talk?.cur ?? lib.fade) : 0, prevW = lib.prev ? libShare * (lib.talk?.prev ?? (1 - lib.fade) * (lib.came ?? 1)) : 0;
    const talkW = lib.talk ? libShare * lib.talk.share : 0, silent = 1 - (lib.talk?.share ?? (lib.prevTalks ? 1 - lib.fade : 0)); // (an idle gesture has only what the talking leaves)
    const waveW = waveClip && !lib.cur ? (1 - w)*waveBlend : 0, interactW = interactClip && !lib.cur ? 1 - w : 0;
    // Entry 36: a singer's reach for the mic out of an idle gesture that had begun while she turned to it: the
    // gesture fades out over GESTURE_FADE from the singing's start, at the onset level it had then (it was cut: 0.175 m
    // per 50 ms in take 3), while the arm eases onto the mic
    const singFade = v.activity === 'sing' && v.singOnset !== undefined && (v.since ?? 9) < GESTURE_FADE ? 1 - smooth((v.since ?? 9) / GESTURE_FADE) : 0;
    // entry 35: a hand game holds idle gestures off, fading them out from its start and back in after it (no pop at a
    // join or a release)
    const reachOpen = (v.activity === 'reach' || v.activity === 'operate') && v.restAgeAtReach !== undefined && v.since !== undefined ? 1 - smooth(v.since / GESTURE_REACH) : 0;
    const hgOff = handGameSuppress(v), gT = handGameGestureClock(v, tSec);
    // Entry 4: carry reach/release converges to the same idle clip underneath the IK.
    // Otherwise an idle variation (e.g. hands on hips) appears in one frame at release end.
    const carryIdle = v.carryWeight !== undefined, idleShare = carryIdle ? 1 - v.carryWeight! : 1;
    // Entry 7 (frisbee clear-v1): the arms lower out of the game on its own recorded clock; idle variety fades in under them
    const gameBlend = v.game?.flightPolicy === 'clear-v1' ? gameArmBlend(v.game, v.gameTick ?? 0, v.gameDt ?? .05) : 1;
    const gameShare = v.activity === 'idle' || v.game?.flightPolicy !== 'clear-v1' ? 1 : 1 - gameBlend;
    const idleFree = !v.stroke && (recordedPress || waveActive || v.activity === 'idle' || gameBlend < 1 || carryIdle || reachOpen > 0 || GAIT_ACTS.has(v.activity) || singFade > 0) && b.sitW === 0 && (!engineHands || carryIdle) && (freeBody || carryIdle) && !lib.cur && !lib.posture && !lib.fromGround;
    const idleHandoff = (1 - (v.dozes?.share ?? 0)) * (singFade > 0 ? singFade : 1);
    v.idleLast = idleHandoff;
    // Idle variety (Idle_Neutral, fold arms, look around) fades in from when the body came to rest: switched on at full
    // weight it raised or crossed the arms in one frame whenever a walk ended inside a person's variety window
    // (entry 29's shared idle-onset fix, carried by entry 33: a hand-to-hair flash at each walk stop before a reach).
    const normalRestOnset=v.restAge===undefined?1:smooth(v.restAge/IDLE_VARIETY_ONSET);
    const waveRestOnset=v.waveRestAge===undefined?1:smooth(v.waveRestAge/IDLE_VARIETY_ONSET);
    const restOnset = waveActive ? waveRestOnset : reachOpen > 0 ? smooth(v.restAgeAtReach! / IDLE_VARIETY_ONSET) * reachOpen : singFade > 0 ? v.singOnset! : normalRestOnset;
    if (v.activity === 'idle') v.singOnset = restOnset; else if (v.activity !== 'sing') v.singOnset = undefined;
    const neutralW = extra.idleNeutral && idleFree ? (1 - w) * neutralWeight(h.name, gT) * silent * idleHandoff * restOnset * (1 - hgOff) * idleShare * gameShare * (waveActive?1-waveBlend:1) : 0;
    // #10436: folded arms are half a gesture where a hand holds something: drawn only as far as both hands are free
    const both = bothHandsFree(v), variant = idleFree ? idleVariant(h.name, gT, both) : null, variantA = variant ? libAction(v.rig, variant.clip) : null;
    const variantW = variantA ? (1 - w - neutralW) * variant!.w * silent * idleHandoff * restOnset * (1 - hgOff) * idleShare * gameShare * (waveActive?1-waveBlend:1) : 0;
    v.variety = neutralW + variantW;
    // A walk starting out of an idle gesture: the legs take the walk's own ease (WALK_EASE, 0.55 s), but folded arms opening
    // that fast swung a hand 0.28 m per 50 ms. On the arms alone (arms-only copies of the gesture clips) the gesture fades
    // over GESTURE_FADE from the walk start: its share of the arm pose is (full-body share + A) / (1 + A) after the mixer
    // normalises, so A is chosen to make that share the gesture level at the walk start × the fade.
    let armsN = 0, armsV = 0;
    const gv = idleVariant(h.name, tSec, both);
    if ((v.activity === 'idle' || GAIT_ACTS.has(v.activity)) && v.walkAge !== undefined && v.walkAge < GESTURE_FADE && b.sitW === 0 && !engineHands && freeBody && !lib.cur && !lib.fromGround) {
      const g = 1 - smooth(v.walkAge / GESTURE_FADE), on = v.restAgeAtWalk === undefined ? 1 : smooth(Math.min(1, v.restAgeAtWalk / IDLE_VARIETY_ONSET));
      const n0 = extra.idleNeutral ? neutralWeight(h.name, tSec) * on : 0, v0 = gv && libAction(v.rig, gv.clip) ? (1 - n0) * gv.w * on : 0;
      // entry 44: the gesture level at the walk start is what was shown then: a gesture let go before setting off (let-go,
      // then the walk) is not put back on the arms (folded arms reappeared at full weight in one frame as she set off)
      if (v.walkKey === undefined || v.walkAge < v.walkKey - 0.05) v.handoffAtWalk = v.walkAge < 0.25 ? v.idleLast ?? 1 : 1;
      v.walkKey = v.walkAge;
      const want = (n0 + v0) * g * silent * Math.min(idleHandoff, v.handoffAtWalk ?? 1), have = neutralW + variantW;
      if (want > have + 1e-4 && hgOff < 1e-4) { const k = Math.min(20, (want - have) / Math.max(1e-3, 1 - want)) / (n0 + v0); armsN = n0 * k; armsV = v0 * k; }
    }
    // The clips this frame plays, in the order they start (#6913): times and weights are applied once the mixer is ready.
    const mixWant = new Map<THREE.AnimationAction, { time: number; weight: number }>();
    const libAt = (act: THREE.AnimationAction | null, weight: number, time: number, loop = true) => {
      if (!act || weight <= 1e-4) return;
      const d = act.getClip().duration, was = mixWant.get(act)?.weight ?? 0;
      mixWant.set(act, { time: loop ? ((time % d) + d) % d : Math.max(0,Math.min(d-1e-7,time)), weight: weight + was });
    };
    for (const [one, weight] of [[lib.cur, curW], [lib.prev, prevW]] as const) if (one) {
      libAt(one.act, weight * (1 - (one.other?.share ?? 0)), one.time, one.pick.mode==='loop');
      if (one.other) libAt(one.other.act, weight * one.other.share, one.other.time, one.pick.mode==='loop');
    }
    if (lib.talk) libAt(lib.talk.act, talkW, lib.talk.time);
    if (variantA) libAt(gestureAction(v.rig, variant!.clip), variantW, variantTime(variant!.clip, h.name, gT));
    if (neutralW > 0) libAt(gestureAction(v.rig, 'Idle_Neutral'), neutralW, gT);
    if (neutralW + variantW > 1e-4) libAt(idleBodyAction(v.rig), neutralW + variantW, b.idleT);
    if (armsN > 0) libAt(armsAction(v.rig, 'Idle_Neutral'), armsN, tSec);
    if (armsV > 0 && gv) libAt(armsAction(v.rig, gv.clip), armsV, variantTime(gv.clip, h.name, tSec));
    if (jog) { const sp = jog.getClip().name === 'Sprint_Loop' ? v.rig.template.sprintSpeed : v.rig.template.jogSpeed; libAt(jog, runW, sp ? v.dist / sp : tSec); }
    const clipAt = (k: 'wave' | 'run' | 'interact' | 'idleNeutral', weight: number, time: number) => {
      const c = extra[k];
      if (c && weight > 1e-4) mixWant.set(c, { time: ((time % c.getClip().duration) + c.getClip().duration) % c.getClip().duration, weight });
    };
    clipAt('run', jog ? 0 : runW, v.dist/(v.rig.template.runSpeed ?? 2.5));
    clipAt('wave', waveW, wave&&extra.wave?wave.phase*extra.wave.getClip().duration:0);
    clipAt('interact', interactW, tSec);
    clipAt('idleNeutral', 0, tSec); // drawn as a gesture (arms, neck, head) above
    // #6913: a binding takes its bone's value as its original when a clip starts it, mixes it in wherever the clips'
    // weights sum below 1, and puts it back when its last clip stops. So a clip starts or stops only on the clip
    // reference: when this frame's clips or their order differ from the running ones, the mixer is reset first. Otherwise
    // every bone a clip drives was started on the reference, and the frame is a function of the times and weights alone
    // (a jump in time, a body back in view), whatever earlier frames drew.
    const mixOrder = [idle, walk, ...[...mixWant.keys()].filter((x) => x !== idle && x !== walk)];
    const same = !!v.mixOrder && v.mixOrder.length === mixOrder.length && v.mixOrder.every((x, i) => x === mixOrder[i]);
    if (!same) {
      if (!mixReset) {
        const it = idle.time, wt = walk.time;
        mixer.stopAllAction();
        for(const s of v.clipReference??[]){s.o.position.copy(s.p);s.o.quaternion.copy(s.q);s.o.scale.copy(s.s);}
        idle.time = it; walk.time = wt;
      }
      for (const x of mixOrder) x.play();
      v.mixOrder = mixOrder;
    } else if (v.layered) {
      // The mixer only writes a bone when its clip value changed since the last apply, so undo last
      // frame's pose layers first (back to that clip value) or they would accumulate while paused.
      for (const s of v.saved) { s.o.position.copy(s.p); s.o.quaternion.copy(s.q); }
    }
    v.layered = false;
    for (const [x, { time, weight }] of mixWant) { x.time = time; x.setEffectiveWeight(weight); }
    walk.setEffectiveWeight(w - runW);
    idle.setEffectiveWeight(Math.max(0, 1 - w - waveW - interactW - neutralW - variantW - curW - prevW - talkW));
    v.diag = v.told = undefined;
    v.stairGoals=undefined;
    v.stairResiduals=undefined;
    mixer.update(0);
    const sitW = a.sitW + (b.sitW - a.sitW) * alpha, warmW = a.warmW + (b.warmW - a.warmW) * alpha;
    const pz: Posture = { drop: lerp(a.pose.drop, b.pose.drop, alpha), bend: lerp(a.pose.bend, b.pose.bend, alpha), rise: lerp(a.pose.rise, b.pose.rise, alpha), kneel: lerp(a.pose.kneel, b.pose.kneel, alpha) };
    const posed = pz.drop > 1e-4 || pz.bend > 1e-4 || pz.rise > 1e-4 || pz.kneel > 1e-4;
    const hands = lerpHands(a.hands, b.hands, alpha);
    const hasHands = !!(hands.left || hands.right);
    const gait = sitW > 0 ? null : this.gaitOf(h.position,v);
    // A grounded cosmetic layer yields to every existing support/locomotion/grip pose.
    const expression = !lib.cur && w < .05 && sitW === 0 && warmW === 0 && !v.on && !gait && !fp && pz.kneel === 0 && pz.bend < .1
      ? expressionAt(h.name,v.activity,lerp(a.expressionT,b.expressionT,alpha),hands,this.stationBeat) : null;
    const water=!lib.water&&!hasHands&&!v.on&&!gait&&!fp&&sitW===0&&warmW===0&&!posed?waterMotionAt(h.name,v.activity,v.shoreTime??lerp(a.expressionT,b.expressionT,alpha),v.shore):null;
    const gaze = v.gaze ? v.gaze.prev + (v.gaze.cur - v.gaze.prev) * alpha : 0;
    const waterOrigins=!lib.water&&!hasHands&&!v.on&&!gait&&!fp&&sitW===0&&warmW===0&&!posed&&v.waterTransition&&v.waterTransition.weight<1?v.waterTransition.origins:[];
    const waterFrom=waterOrigins.some(x=>x.pose!==null);
    // a carried item (engine human.prop) shows in the hand whenever it is set; an activity's own prop while it runs
    // #10451: only what draws the thing itself (an old item record, an instrument's pose, hands given by the engine) stands
    // in for its picture. Whatever else the body does, the thing it holds is drawn, as itself.
    const drawsHeld=!!(hasHands || v.instrument);
    const armsElsewhere=!!(v.on || fp);
    const heldArmBlocked=!!(drawsHeld || armsElsewhere || v.handHold || v.formPress?.length);
    const canonicalHeld = this.prepareHeld(v,drawsHeld);
    // An observed empty native hand set cannot be replaced by a generic activity-default plate/book/tool.
    // Explicit instrument owners are independent; legacy worlds without a held observation keep their defaults. Who reads with empty hands
    // reads one of a thing's own books, before it (#11938, at-a-thing.ts `bookOf`): that open book is drawn, from the thing and back into it.
    const brings = v.formPress?.find((p) => p.brings && tSec * 1e6 >= p.brings[0] && tSec * 1e6 < Math.min(p.brings[1], p.cut ?? Infinity));
    const propActivity=brings ? 'read' : act || clipBody || lib.cur ? v.activity : '';
    const propKind = !hasHands ? act?.flute ? 'flute' : act?.sticks ? 'drumsticks'
      : v.heldEntries?.entries.length===0&&!v.instrument&&propActivity!=='read' ? null : propFor(propActivity,v.propWanted,v.instrument) : null;
    // a thing the body carries (the engine's prop) with no activity posing the hands is in one hand at the carry point,
    // standing or walking (below); a book is carried closed and read open
    const held = !!propKind && propKind === v.propWanted;
    const canonicalArmFree = !act?.hands && !clipBody && !waveClip && !interactClip && !armsElsewhere;
    // #8653: a hand this frame leaves free: no goal of its own, one where it only rests, or the one that reaches
    // (by hand, how far out it is, where to, and for how long it has reached)
    v.grips = undefined;
    const reaching: { left?: Reaching; right?: Reaching } = act?.reach === undefined ? {} : v.reaches
      ? Object.fromEntries(Object.entries(v.reaches).map(([hand, r]) => [hand, { ...r, k: reachOut(tSec, h.name, r.age) }])) : { [v.gestureHand ?? 'right']: { at: v.handAt, age: v.since ?? 0, k: act.reach } };
    const handFree = (hand: 'left' | 'right') => { const k = hand === 'left' ? 0 : 1; return !act?.rootHands?.[k] && (!act?.hands?.[k] || !!act.rest?.[k] || !!reaching[hand]); };
    // #10451: the hand that holds stays with its thing through any animation of the standing body, unless the world's record
    // names it as the hand the move is made with (a sip, a kettle poured, a raised glass): then the thing goes along with it
    const works = (hand: 'left' | 'right') => !!reaching[hand] || v.moveHand === hand || v.gestureHand === hand && ONE_HAND_GESTURES.has(v.activity) || v.loopHand === hand && LOOPED.has(v.activity) || v.activity === 'read';
    const overClip = !armsElsewhere && !act?.hands && (clipBody && lib.cur!.pick.body === 'stand' || waveClip || interactClip);
    v.heldArmOwner = !heldArmBlocked && canonicalArmFree && (canonicalHeld || !!v.heldArmOrigin);
    const carried = (held || canonicalHeld) && canonicalArmFree && (sitW === 0 || canonicalHeld) && !fp && !gait;
    if (!carried) v.carrySince = undefined; else if (v.carrySince === undefined || v.carrySince > tSec) v.carrySince = tSec;
    const seatExit = v.seatPlan;
    const carryAge = seatExit?.activity === 'stand-up' ? v.seatSample!.postureChange!.age - seatExit.end : tSec - v.carrySince!;
    const carryW = carried ? smooth(Math.min(1, carryAge / CARRY_EASE)) : 0;
    // A thing the world's record names is drawn as itself or, till the page can (its look is not here yet, or it is still drawn
    // where it was taken), not at all: a stand-in is another thing. In a body whose hands the page does not know (its catalogue
    // entry has not come) nothing can be drawn as itself: there the stand-in stays.
    const wantProp = !held ? propKind : !drawsHeld && heldProjections(v.heldEntries, v.nativeHands).length ? 'thing' : carriedProp(propKind, v.activity);
    // #5068: while an arm owner keeps the canonical picture off, the carried stand-in goes in the hand the world names
    // for the thing's slot, never a default side (a right-held bowl stays right while the left hand waves).
    // #8249: a guitar the music pose holds across the body spans both hands (its body stays in the hand the world names)
    const namedHand = held && !canonicalHeld && !spansHands(wantProp, act?.hands) ? soleHeldHand(v.heldEntries, v.nativeHands) : undefined;
    if (v.prop && v.prop.kind !== wantProp) v.prop.obj.visible = false;
    // A free standing overlay shares ordinary idle's foot policy. Floor layout and
    // airborne frames keep their own contacts until the standing settle takes over.
    const freeStandingContacts = freeContactBody && postureKind(v.activity,v.base)==='stand' && !GAIT_ACTS.has(v.activity)
      && !water && !waterFrom && !lib.water && !gait && !posed && !runFallback && !hasHands && !warmW
      && !act?.hop && !act?.feetOut && !act?.lying && !act?.pitch && !pn?.flat && !pn?.tilt && lib.rise===undefined && !clipBody;
    const footFit = !water && !waterFrom && !lib.water && sitW <= 0 && !gait && !fp?.feet && !posed && !runFallback && !hasHands && (freeStandingContacts || ['idle', 'walk', 'run', 'jog'].includes(v.activity) || recordedPress && v.activity === 'operate');
    // #8856: a reach at the world's place keeps its feet fitted when its thing comes to the hand or leaves it: the knees hitched there.
    // #8874: and lets go of them over REACH_LEAN_OUT once it is left (a wave or a nod cuts it short), not in that frame
    const fitOut = v.prevReach ? 1 - smooth(v.prevReach[0].age / REACH_LEAN_OUT) : 0, fitHeld = !v.propWanted || v.activity === 'reach' && !!v.handAt;
    const freeFootFit = !water && !waterFrom && !lib.water && freeBody && sitW <= 0 && !gait && !posed && !runFallback && !hasHands
      && !lib.posture && !lib.still && !act?.lying && !act?.pitch && !act?.ride && !act?.pairedContact && !v.handHold && (fitHeld || fitOut > 0);
    const carryFeet = carryIdle && hasHands && freeBody && sitW === 0 && !water && !waterFrom && !lib.water && !gait && !fp && !runFallback
      && !lib.posture && !lib.still && !act?.lying && !v.handHold && !v.partner && !v.propWanted && !v.shore;
    const handGame = handGameActive(v) && freeBody && sitW === 0 && !hasHands;
    // #8856: the lean of a reach, on top of everything else the body does: the bend its place asks for, by how far out the reach is
    // The reach it has left straightens whatever the body does next, sits down too; and from one place to another the body
    // goes over in the arms' time. #9685: of two hands the one that asks for more bends it, so a reach that ends or begins beside
    // the other's changes nothing at once; and each takes from the other as much of the chest's turn to its side as it is out
    // itself, which the other's bend makes up for.
    const gone = (hand: 'left' | 'right') => { const l = v.prevReach?.find((l) => l.moved && l.hand === hand); return l ? smooth(l.age / HELD_ARM_EASE) : 1; };
    const leansFree = freeBody && !posed && !gait && !fp && !hasHands && v.dims && v.spine && !act?.lying;
    const leans = !leansFree ? [] : [
      ...(sitW === 0 && !SEATED.has(v.base) && act0?.reach ? SIDES.flatMap((hand) => { const r = reaching[hand]; return r?.at ? [{ at: r.at, hand, from: [h.position.x, h.position.z] as const, yaw, k: r.k * gone(hand) }] : []; }) : []),
      ...(v.formPress ?? []).flatMap((p) => { const at = p.along && alongside(p.along, PALM_THICK, this.skinAt), k = at ? pressWeight(p, tSec) : 0; return at && k > 0 ? [{ at: near(v, at, yaw), hand: p.hand, from: [h.position.x, h.position.z] as const, yaw, k }] : []; }),
      ...(v.prevReach ?? []).filter((l) => l.age < REACH_LEAN_OUT && !l.sits).map((l) => ({ ...l, k: l.moved ? (reaching[l.hand]?.k ?? 0) * (1 - gone(l.hand)) : reachOut(tSec, h.name, l.ran ?? 9) * (1 - smooth(l.age / REACH_LEAN_OUT)) })),
    ].filter((l) => l.k > 0).map((l, _, all) => { const turns = 1 - Math.min(1, all.reduce((k, o) => o.hand === l.hand ? k : k + o.k, 0)); const { bend, far } = reachLean(v, l, turns, 1 - sitW); return { ...l, turns, bend: bend * l.k, far: far * l.k, full: far }; });
    const down = leansFree ? hipsDown(v) * (1 - sitW) : 0;
    const lean = Math.min(Math.max(REACH_LEAN_MAX, ...leans.map((l) => l.bend)), Math.max(...SIDES.map((hand) => bendOf(leans, hand)))), leanTurn = leans.reduce((sum, l) => sum + (l.hand === 'left' ? 1 : -1) * l.turns * reachTurn(l.bend), 0);
    // (a walk draws no activity's frame: the reach's own small lean straightens here too)
    const leanLeft = v.activity !== 'reach' && !own && leans.length ? REACH_LEAN * Math.max(...leans.map((l) => l.k)) : 0;
    if (v.strokeProp) v.strokeProp.visible = false;
    if (!(v.pedals || lean > 0 || down > 0 || leanLeft > 0 || v.formPress || footFit || freeFootFit || runFallback || waterFrom || water || expression || Math.abs(gaze) > 1e-5 || sitW > 0 || warmW > 0 || hasHands || posed || gait || fp || act || lib.cur || lib.prev || lib.talk || wantProp || canonicalHeld || handGame || floorTransition || freeStandingContacts)) return;
    for (const s of v.saved) { s.p.copy(s.o.position); s.q.copy(s.o.quaternion); }
    v.layered = true;
    const faces = () => { _fwd.set(Math.cos(yaw), 0, Math.sin(yaw)); _right.set(-Math.sin(yaw), 0, Math.cos(yaw)); }; // engine yaw 0 faces +x; holder.rotation.y = -yaw
    faces(); // #9684: and again after each pose worked out apart (below), which is of a body that may have faced elsewhere
    const struck = v.stroke && freeStandingContacts && !canonicalHeld && !act?.hands && !waveActive ? strokes?.drawStroke(v, h, treadOf) : undefined;
    if (struck) { v.diag = diagOf(v, null, '', { ...pz, ...struck.bent }, struck.targets, 'stroke', null); return; }
    const seatClip = this.libraryBody(v, lib, curW, prevW, talkW, yaw, libShare > 0 && lib.fade < 1 && lib.cur?.pick.body === 'seat');
    const seatHands = seatClip || !!v.seatSample && (lib.cur?.pick.body === 'seat' || lib.prev?.pick.body === 'seat');
    h.updateMatrixWorld(true);
    const talks = Math.min(1, talkW + ([[lib.cur, curW], [lib.prev, prevW]] as const).reduce((sum, [one, share]) => one?.clip === 'Sitting_Talking_Loop' ? sum + share : sum, 0));
    // (#11419: by how much each hand has nothing to do: one that talks, holds, reaches, presses or has its place in what the body does is not laid down first)
    // (and not at all where nobody can see its fingers: laying it down is most of what one who sits costs)
    const shown = !seatClip || !this.viewer || v.speaking || !laps ? 1 : laps.handsShown(this.viewer, _bodyAt.set(v.cur.p[0], v.cur.p[1] + 0.9, v.cur.p[2]), (v.out ?? 0) > BODY_R);
    const idleHand = (arm: Arm) => {
      if (!shown) return 0;
      const side = armSide(v, v.arms.indexOf(arm)), k = side === 'left' ? 0 : 1;
      if (hands[side] || canonicalHeld && [...this.heldPictures.get(h.name) ?? []].some(([id, current]) => current.hand === side && heldAs(v, id, current))) return 0;
      const goal = act?.hands?.[k] || act?.rootHands?.[k] ? (act.handWeights?.[k] ?? 1) * (act.handW?.[k] ?? 1) : 0;
      return shown * (1 - talks) * (1 - Math.max(goal, carried && !canonicalHeld && side === (namedHand ?? carrySide(wantProp!)) ? carryW : 0, ...(v.formPress ?? []).map((press) => press.hand === side ? pressWeight(press, tSec) : 0)));
    };
    if (seatClip) laps?.handsOnLap(v.arms, v.legs, v.surf.leg, v.seatShare ?? 0, h, v.surf.hand, idleHand);
    let waterStart:{p:THREE.Vector3;q:THREE.Quaternion}[]|null=null;
    if(waterFrom){
      let total=0;const poses=new Map<string,{p:THREE.Vector3;q:THREE.Quaternion}[]>();
      for(const origin of waterOrigins){
        if(origin.weight<=0)continue;
        const m=origin.pose?waterMotionAt(h.name,origin.pose.activity,v.shoreTime??lerp(a.expressionT,b.expressionT,alpha),origin.pose.contact):null,key=JSON.stringify(m);
        let pose=poses.get(key);if(!pose){if(m)applyWaterPose(v,m);pose=v.saved.map(s=>({p:s.o.position.clone(),q:s.o.quaternion.clone()}));poses.set(key,pose);for(const s of v.saved){s.o.position.copy(s.p);s.o.quaternion.copy(s.q);}h.updateMatrixWorld(true);}
        const k=origin.weight/(total+origin.weight);if(!waterStart)waterStart=pose.map(s=>({p:s.p.clone(),q:s.q.clone()}));else pose.forEach((s,i)=>{waterStart![i].p.lerp(s.p,k);waterStart![i].q.slerp(s.q,k);});total+=origin.weight;
      }
    }
    // Carry hands own the arms/torso, while the feet retain ordinary standing support. Fit before the shared
    // crouch so its leg IK keeps those same soles planted; zero-weight release meets ordinary idle continuously.
    if(carryFeet&&!seatClip)fitGroundFeet(v,h);
    // legs / pelvis
    if (seatClip) { /* the library sitting clip, lowered / raised onto the seat (libraryBody) */ }
    else if (sitW > 0) sitPose(v, sitW, h.position.y);
    else if (gait) stairLegs(v, gait.g, gait.f, h);
    else if (fp?.feet && fw > 0) frameLegs(v, fp, pz, fw);
    else if (posed) postureLegs(v, pz, kneelShare(v) > 0 ? v.legs.map(kneeWay) : undefined);
    else if (runFallback && v.dims && v.spine && !hasHands) {
      place(v.spine.body,v.spine.body.getWorldPosition(V()).addScaledVector(UP,runFallback.bob*w));
      bendTorso(v.spine,runFallback.lean*w);h.updateMatrixWorld(true);
      v.legs.forEach((leg,i)=>{const f=runFallback.legs[leg.side>0?0:1],target=V().copy(h.position).addScaledVector(_fwd,f.forward).addScaledVector(_right,v.footLat[i]).addScaledVector(UP,v.dims!.ankleH+f.up);
        legTo(leg,v.ankle[i],target,V().copy(_fwd).addScaledVector(UP,.2),.97,footPitch(v,i,0));});
    }
    // #12132: whoever stands and turns steps round, whatever else it does (turn-steps.ts); not where the world or an act has the feet
    const stands = freeBody && !seatClip && sitW <= 0 && pz.kneel <= 1e-4 && !gait && !runFallback && !water && !waterFrom && !lib.water && !expression && !lib.posture && !lib.still && lib.rise === undefined && !clipBody && !pn?.flat && !pn?.tilt
      && !act?.lying && !act?.ride && !act?.pitch && !act?.hop && !act?.feetOut && v.speed < .05 && !GAIT_ACTS.has(v.activity) && v.activity !== 'ride' /* (a basket's floor turns with it) */ && v.legs.length === 2
      && !(this.viewer && this.viewer.eye.distanceTo(h.position) >= this.viewer.nearM); // (small in the picture, where it is not posed every draw either: it turns without steps)
    if (stands || v.steps) {
      const { state, off, lift } = stepRound(v.steps, yaw, tSec, stands, v.legs.map((l) => l.side), h.position); v.steps = state;
      if (off.some(Math.abs) || lift.some(Math.abs)) placeSteps(v.legs, v.ankle, h, off, lift);
    }
    // Free upright clips/overlays share ground support. Dedicated owners and authored
    // kneeling/floor layouts retain their contacts; aimed partners alone do not own one.
    if (footFit && !seatClip) fitGroundFeet(v, h);
    else if (freeFootFit && !seatClip) { const support = uprightLegs(v, h) * (fitHeld ? 1 : fitOut); if (support > 0) fitGroundFeet(v, h, support); }
    if (sitW <= 0 && pz.bend > 1e-4 && v.spine) bendTorso(v.spine, pz.bend);
    if (lean > 0 || down > 0) leanOver(v, lean, leanTurn, down, leans, sitW > 0, Math.max(0, ...SIDES.map((hand) => leans.reduce((sum, l) => l.hand === hand ? sum + l.far : sum, 0))));
    if (leanLeft > 0) bendTorso(v.spine!, leanLeft);
    // Seated continuity precedes existing native-hand, held-prop and selected-press
    // owners. Each applies once below, after the attained base has been blended.
    const seatHandOwner = !!(hasHands || v.propWanted || v.formPress?.length);
    let seatOwnerShare = 1;
    if (v.seatSample && seatHandOwner && freeBody && !v.handHold) {
      seatOwnerShare = this.blendSeat(v, tSec, sourcePose); faces();
      // #8653: holding a thing the world records in a hand, the arms already cross from the move before to this one (blendFrom, above): only what bends
      // the body waits for its share. Faded a second time, the working hand left its place and came back in two jumps.
      if (act && seatOwnerShare < 1) act = blendFrom && canonicalHeld && !hasHands && !v.formPress?.length
        ? { ...act, lean: act.lean * seatOwnerShare, side: act.side * seatOwnerShare, look: act.look * seatOwnerShare, feetOut: act.feetOut * seatOwnerShare, hop: act.hop * seatOwnerShare }
        : blendFrames(null, act, seatOwnerShare);
    }
    // Synthetic seat fallback retains truthful current metadata, but its old body base must precede
    // the selected held layer. The final held fold composes that owner once over the attained seat.
    const heldOwnerHands=sourcePose&&v.heldArmOwner?new Set([
      ...heldProjections(v.heldEntries,v.nativeHands).map(p=>p.hand),
      ...v.heldArmOrigin?.hands??[],...v.heldArmOrigin?.history?.flatMap(p=>p.hands)??[]]):undefined;
    // Where a holding hand keeps its thing: the carry point from its shoulder. Seated, the thing clears the actual posed
    // lap (never raise the body to fit it) and (#8653) whatever is in front of it, so it is not drawn in the table: it is
    // kept HELD_OVER above where the world had it rest when this hand took it there, and above the place the world says
    // the body's other hand works at; no higher than the shoulder. Both places are the record's: none, no lift.
    const workAt = v.activity === 'reach' ? v.otherAt : act0?.mouth !== undefined ? v.handAt : undefined;
    // Getting up or sitting down, both go with how high the drawn hips are, to none standing: `sitW` is one half all the way.
    let lapTop: number | undefined, seated = 0;
    // #10373: a bite or a sip takes the hand that holds the thing to the mouth, wherever the body is and whatever its other hand does
    const bite = consumePress(v.consumeMove), biteK = bite ? pressWeight(bite,tSec) : 0; v.sip = bite && biteK > 0 ? {hand:bite.hand,k:biteK} : undefined;
    const holdPoint = (i: number, current: {picture: HeldPicture}, entry: Parameters<typeof heldGripBounds>[1]) => {
      const t = carryPoint(i,current,entry);
      if (!(biteK > 0 && armSide(v,i) === bite!.hand && v.spine?.head)) return t;
      const at = v.heldEntries!.entries.find((e) => e.id === entry.id)!.pos; // #11345: the thing goes to the mouth, the hand beside it
      const own = lipsPalm(current,entry); if (own) return t.lerp(own,biteK);
      return t.lerp(mouthPalm(i).addScaledVector(_fwd,(at[0]-entry.pos[0])*1e-6).addScaledVector(_right,(at[2]-entry.pos[2])*1e-6),biteK);
    };
    const mouthPalm = (i: number) => v.spine!.head!.getWorldPosition(V()).addScaledVector(_fwd,EAT_PALM.fwd).addScaledVector(UP,EAT_PALM.up).addScaledVector(_right,armSide(v,i)==='left'?-EAT_PALM.side:EAT_PALM.side);
    // The palm that has the thing's own point at the lips: the one the record of the bite or sip names (a cup's `rim`, a loaf's `bite`),
    // where the thing's kind publishes it. Its height is that point's; the side of the thing nearest the face is at the lips, and the
    // thing stands before them. None: the fixed palm above, as for a thing without such a point.
    const lipsPalm = ({picture}: {picture: HeldPicture}, entry: Parameters<typeof heldGripBounds>[1]) => {
      const point = v.consumeMove?.contact ? picture.contacts?.[v.consumeMove.contact] : undefined, box = point && heldGripBounds(picture,entry);
      if (!point || !box) return undefined;
      const turn = new THREE.Quaternion(entry.rot[1],entry.rot[2],entry.rot[3],entry.rot[0]).normalize();
      const from = (x: number, y: number, z: number) => V().set(x-picture.grip[0],y-picture.grip[1],z-picture.grip[2]).applyQuaternion(turn).addScaledVector(V().fromArray(entry.pos),1e-6);
      return v.spine!.head!.getWorldPosition(V()).addScaledVector(_fwd,CUP_LIPS.fwd-box.min.x).addScaledVector(UP,CUP_LIPS.up-from(...point).y).addScaledVector(_right,-from(0,point[1],0).z);
    };
    // #11059: a way in the body's frame from `on`, along with the lean and the look of the frame (the head is bowed after the arms are drawn)
    const ownFrom = (on: string) => on === 'chest' ? v.arms.reduce((sum,a)=>sum.add(a.upper.getWorldPosition(V())),V()).divideScalar(v.arms.length) : v.spine![on==='hips'?'hips':'head']!.getWorldPosition(V());
    const ownWay = (i: number, on: string, [fwd,up,side]: Way, f: ActivityFrame) => {
      const out = V().addScaledVector(_fwd,fwd).addScaledVector(UP,up).addScaledVector(_right,armSide(v,i)==='left'?-side:side);
      return on === 'hips' ? out : out.applyAxisAngle(_right,-f.lean-(on==='head'?f.look:0)).applyAxisAngle(_fwd,f.side);
    };
    const carryPoint = (i: number, current: {picture: HeldPicture}, entry: Parameters<typeof heldGripBounds>[1]) => {
      const arm = v.arms[i], out = armSide(v,i) === 'left' ? -1 : 1, shoulder = arm.upper.getWorldPosition(V());
      const target = shoulder.clone().addScaledVector(_fwd,CARRY_HAND[0]+heldBackExtent(current.picture,entry))
        .addScaledVector(_right,out*CARRY_HAND[1]).addScaledVector(UP,CARRY_HAND[2]);
      const pair = current.picture.pair, bottom = heldGripBounds(current.picture,entry)?.min.y;
      if (pair) { // held on both sides: before the middle of the body, where its other hand reaches it as well
        const middle = v.arms.reduce((sum,a)=>sum.add(a.upper.getWorldPosition(V())),V()).multiplyScalar(1/v.arms.length);
        target.addScaledVector(_right,middle.sub(target).dot(_right)+sideOf(pair,armSide(v,i),entry).z/2);
      }
      if (bottom === undefined) return target;
      // one that is taller than the hand is high stands clear of the ground, as far as the arm goes up
      target.y += Math.max(0,Math.min(h.position.y+HELD_CLEAR-bottom,shoulder.y)-target.y)*(1-sitW);
      if (sitW <= 0) return target;
      if (lapTop === undefined) { lapTop = -Infinity; seated = 1-smooth((Math.min(1,...v.legs.map(l=>(l.upper.getWorldPosition(V()).y-h.position.y)/(v.dims?.hipH??Infinity)))-.8)/.2); for (const refs of v.surf.leg?.values() ?? []) eachSkinnedWorld(refs,V(),p=>{lapTop=Math.max(lapTop!,p.y);}); }
      if (Number.isFinite(lapTop)) target.y += Math.max(0,lapTop-bottom-target.y)*seated;
      const from = v.takenAt?.[armSide(v,i)], near = from ? (1-smooth((Math.hypot(from.at[0]-target.x,from.at[2]-target.z)-HELD_NEAR)/(HELD_FAR-HELD_NEAR)))*(1-smooth((from.age-50)/8)) : 0;
      let top = workAt ? workAt[1]-bottom : -Infinity;
      if (from && near > 0) top = Math.max(top,target.y+(from.at[1]+HELD_OVER-target.y)*near);
      target.y += Math.max(0,Math.min(top,shoulder.y)-target.y)*seated;
      return target;
    };
    const heldIn = (side: 'left' | 'right') => { for (const [id,current] of this.heldPictures.get(h.name) ?? []) if (current.hand === side) { const entry = heldAs(v,id,current); if (entry) return {id,current,entry}; } };
    v.ownerArmBase = sourcePose ? hasHands || v.formPress?.length ? armBases(v) : v.heldArmKnown!==false&&heldOwnerHands?.size ? armBases(v,heldOwnerHands) : undefined : undefined;
    if (aside && v.spine && !hasHands) { // (#11350: and leans a little away from one whose hand they take there: so near beside them the arm has no room)
      for (const o of [v.spine.abdomen, v.spine.torso]) { turn(o, UP, aside.trunk / 2); turn(o, turnedBy(aside.hands)[1], aside.k * aside.wide * .075); } h.updateMatrixWorld(true); }
    if (act && v.spine && !hasHands) {
      if (act.lying) {
        if (act.lying.face === 'back' && act.lying.raise > 0) bendTorso(v.spine, act.lying.raise);
        if (act.lying.face === 'back') restOnGround(v, h, lieFloor, v.bench ?? 0);
        // On the back the standing clip's stride (one foot forward, one back) would lift one leg and sink the other
        // foot through the ground (a shoe seemed to float apart): lay both legs out long, heels resting on the ground.
        if (act.lying.face === 'back' && v.legs.length >= 2) lyingLegs(v, lieFloor, v.bench ?? 0, act.lying.planted);
        if (act.lying.face === 'front' && v.legs.length >= 2) frontLegs(v, h, lieFloor, tilt);
      }
      else {
        if (act.feetOut > 0 && sitW === 0 && v.legs.length >= 2) activityLegs(v, act.feetOut);
        if (act.pitch && sitW === 0 && v.legs.length >= 2) frontLegs(v, h, lieFloor, smooth(act.pitch / 0.35));
        if (act.lean) bendTorso(v.spine, act.lean);
        if (act.side) turn(v.spine.abdomen, _fwd, act.side);
      }
      h.updateMatrixWorld(true);
    }
    // todo (leisure): cycling — the dock bicycle under the rider along the heading, cranks turned by the distance ridden, feet
    // on the pedals; it stays a moment between the legs of a ride (the body idles a tick between walk_to steps)
    {
      const cycling = v.activity === 'cycle';
      if (cycling) v.bikeAt = tSec;
      const show = cycling || (v.bikeAt !== undefined && tSec - v.bikeAt >= 0 && tSec - v.bikeAt < 0.6 && !['pick-up', 'put-down'].includes(v.activity));
      if (show && !bikes) void bikesReady();
      if (show && bikes) {
        if (!v.bike) { v.bike = bikes.makeBicycle(hashId(h.name) % 4); this.group.add(v.bike); }
        const crank = bikes.crankAngle(v.dist), pedalLocal = bikes.pedalLocal, by = a.p[1] + (b.p[1] - a.p[1]) * alpha;
        v.bike.visible = true; bikes.poseBicycle(v.bike, h.position.x, by, h.position.z, yaw, crank);
        if (cycling && v.legs.length >= 2) {
          v.legs.forEach((leg, i) => {
            const [lx, ly, lz] = pedalLocal(crank, -leg.side), goal = V().set(h.position.x, by, h.position.z).addScaledVector(_fwd, lx).addScaledVector(UP, ly).addScaledVector(_right, lz);
            legTo(leg, v.ankle[i], goal, V().copy(_fwd).addScaledVector(UP, .4).addScaledVector(_right, -leg.side * .1), .999, leg.foot.getWorldQuaternion(new THREE.Quaternion()));
          });
          h.updateMatrixWorld(true);
        }
      } else if (v.bike) v.bike.visible = false;
    }
    if (expression && v.spine) {
      if (expression.kind === 'planted-dance') expressionLegs(v,expression);
      turn(v.spine.hips ?? v.spine.abdomen,UP,-expression.torsoYaw);
      bendTorso(v.spine,expression.lean);
      h.updateMatrixWorld(true);
    }
    if(water?.kind==='surface-swim')surfaceSwimBody(v,water);
    if(water?.floating)waterLegs(v,water);
    // arms
    const targets: (THREE.Vector3 | null)[] = v.arms.map(() => null); const meetings: THREE.Vector3[] = [];
    let source: Source = null;
    if (hasHands) {
      source = 'hands';
      v.arms.forEach((arm, i) => {
        const q = armSide(v, i) === 'left' ? hands.left : hands.right;
        if (q) targets[i] = new THREE.Vector3(q[0], q[1], q[2]);
      });
      // A hand on the engine's mouth landmark (things/items/body.ts: 0.15 m ahead of the body axis at 1.58 m,
      // −0.45 seated) would cover the rig's face (its lips are ~7 cm further back and 3 cm lower): the
      // palm stops below and in front of the mouth and the spoon reaches the lips (components.ts).
      if (v.activity === 'eat') {
        const mouth = _tmp.copy(h.position).addScaledVector(_fwd, 0.15);
        mouth.y += 1.58 - (SEATED.has(v.base) ? 0.45 : 0);
        for (const t of targets) {
          if (!t) continue;
          const k = clamp01(1 - t.distanceTo(mouth) / 0.12);
          if (k > 0) t.addScaledVector(_fwd, 0.05 * k).addScaledVector(UP, -0.07 * k);
        }
      }
      const pa: Poles | undefined = expression?.kind === 'planted-dance' ? arm=>V().copy(_right).multiplyScalar(-arm.side*(.35+expression.elbowLift)).addScaledVector(UP,-.5+expression.elbowLift).addScaledVector(_fwd,.15) : undefined;
      // Blend the actual arm bones to/from the existing idle/walk clip; lowering a
      // Cartesian hand target alone leaves the elbow/shoulder snapping at release.
      const weight=v.carryWeight??1;
      const armBase=v.arms.length&&weight<1?v.arms.flatMap(arm=>[...(arm.shoulder?[arm.shoulder]:[]),arm.upper,arm.lower,arm.hand]).map(o=>({o,w:weight,q:o.quaternion.clone(),p:o.position.clone()})):[];
      const restWays=armBase.length?v.arms.map(armWay):null;
      if (sitW > 0 && v.rounds) leanToHold(v, targets, sitW * (v.carryWeight ?? 1));
      const k = reachTo(v, targets, pz.rise > 0, BODY_MODEL.maxExtension, pa, v.carryWeight===undefined?1:HELD_REACH);
      v.arms.forEach((arm, i) => {
        if (!targets[i] && sitW > 0 && !seatHands) handOnThigh(v, i, sitW);
      });
      if (sitW <= 0) dangle(v, pz.bend, k);
      // #11076: a hand on a round thing lies across it, and its fingers close on it (below)
      const rounds = v.arms.map((_, i) => targets[i] && k[i] > 0 ? v.rounds?.[armSide(v, i)] ?? null : null);
      v.arms.forEach((arm, i) => {
        if (!rounds[i]) return;
        const bones = [arm.upper, arm.lower, arm.hand], was = bones.map((o) => o.quaternion.clone());
        targets[i] = layRound(arm, rounds[i]!, BODY_MODEL.maxExtension, h, V().copy(_right).multiplyScalar(arm.side)) ?? targets[i];
        if (k[i] < 1) { bones.forEach((o, j) => o.quaternion.slerp(was[j], 1 - k[i])); arm.upper.updateMatrixWorld(true); }
      });
      // a hand that holds a flat thing up from below lies flat on its underside, open (hands-under.ts): a listed stand-in
      const turns: number[] = [], unders = v.arms.map((arm, i) => {
        const on = targets[i] && k[i] > 0 && v.carryWeight !== undefined ? v.under?.[armSide(v, i)] : null, u = on && handUnder(on, arm.upper.getWorldPosition(V()), _fwd);
        if (!u) return 0;
        const bones = [arm.upper, arm.lower, arm.hand], was = bones.map((o) => o.quaternion.clone());
        const { w, turn } = layUnder(arm, targets[i]!, u, BODY_MODEL.maxExtension, h, (N) => highestAlong(v.surf.hand.get(arm.side), N), weight * k[i]);
        turns[i] = turn * k[i];
        if (k[i] < 1) { bones.forEach((o, j) => { if (o !== arm.hand) o.quaternion.slerp(was[j], 1 - k[i]); else if (w > 0) turnBack(arm, was[j], k[i], turn); }); arm.upper.updateMatrixWorld(true); }
        return w;
      });
      const heldWays=restWays&&v.arms.map(armWay);
      for(const b of armBase){const i=v.arms.findIndex((arm)=>arm.hand===b.o);if(i>=0&&unders[i]>0)turnBack(v.arms[i],b.q,b.w,turns[i]);else b.o.quaternion.slerp(b.q,1-b.w);b.o.position.lerp(b.p,1-b.w);}if(armBase.length)h.updateMatrixWorld(true);
      if(restWays)v.arms.forEach((arm,i)=>targets[i]&&byTheFront(arm,restWays[i],heldWays![i],_fwd,weight));
      // the drawn mug sits in the drawn hand: the planned pose moved by where the palm actually got to (an arm short of its
      // target carries the mug short with it, never leaves the hand off the mug)
      closeHands(v, k.map((c, i) => rounds[i] ? 0 : weight*(expression?.kind === 'planted-dance' ? 0 : c * (1 - unders[i]))));
      v.arms.forEach((arm, i) => rounds[i] && closeRound(arm, rounds[i]!, weight * k[i]));
    } else if (act?.hands) {
      // body activity: each hand to a goal relative to its own shoulder (forward, outward, up), reach-honest IK;
      // an arm without a goal keeps the base posture (hand on thigh seated, hanging standing)
      source = 'expression';
      const floor = (act.lying ? (act.lying.face === 'back' ? lieFloor : h.position.y - 0.1) : h.position.y - act.hop) + 0.06;
      v.arms.forEach((arm, i) => {
        const left = armSide(v, i) === 'left', aimedPoint = !!pointFrame && !act.pairedContact;
        const q = aimedPoint ? (armSide(v,i) === point!.hand ? act.hands![1] : null) : act.hands![left ? 0 : 1], r = act.rootHands?.[left ? 0 : 1], wgt = act.handW?.[left ? 0 : 1] ?? 1;
        // #8653: a hand that holds a thing while the other does the work keeps holding it, in view: never hanging, on the
        // thigh or at the place an empty hand would rest at
        const holding = canonicalHeld && !act.lying && !reaching[armSide(v,i)] && (handFree(armSide(v,i)) || !works(armSide(v,i))) ? heldIn(armSide(v,i)) : undefined;
        if (holding) {
          const t = holdPoint(i,holding.current,holding.entry);
          restHand(arm, 1 - sitW);
          targets[i] = t; armTo(arm,t,1,.98,h,V().copy(_right).multiplyScalar(left?-.6:.6).addScaledVector(UP,-.5).addScaledVector(_fwd,-.2));
          return;
        }
        if (!q && !r) { if (sitW > 0 && !seatHands) handOnThigh(v, i, sitW); return; }
        // (#11263: a hand laid on its place takes its whole arm along: that arm is eased in and out as one)
        const m=act.meet?.[left?0:1], [toF,toR]=turnedBy(aside?.hands??0), weight=(act.handWeights?.[left?0:1]??1)*(m?wgt:1), pull=m?1:wgt;
        const saved=weight<1?[arm.upper,arm.lower,arm.hand].map(o=>({o,p:o.position.clone(),q:o.quaternion.clone()})):[];
        arm.upper.getWorldPosition(_s);
        // entry 36: a goal on a fixed thing (the mic's grip) is placed from the body root at its own height above the floor
        const t = r ? V().copy(h.position).addScaledVector(_fwd, r[0]).addScaledVector(_right, (left ? -1 : 1) * r[1]).addScaledVector(UP, r[2])
          : V().copy(_s).addScaledVector(toF, q![0]).addScaledVector(toR, (left ? -1 : 1) * q![1]).addScaledVector(UP, q![2]);
        if (aimedPoint && q) {
          const direction = V().set(point!.at[0]-_s.x,0,point!.at[1]-_s.z), level = direction.length(), reach = Math.hypot(q[0],q[1]);
          // P5e D1: aimed in three dimensions, the pitch to the height aimed at clamped to ±0.6 rad, eased in with the
          // arm's own envelope (k: 0 hanging, 1 fully out; a target at shoulder height is aimed as before); two numbers
          // (an older chunk) keep the level aim.
          if (level > 1e-6 && point!.at.length === 3) {
            const pitch = Math.max(-0.6, Math.min(0.6, Math.atan2(point!.at[2]-_s.y, level))), k = (q[2]+0.6)/0.62;
            t.copy(_s).addScaledVector(direction.normalize(),reach*Math.cos(pitch)).addScaledVector(UP,q[2]+k*reach*Math.sin(pitch));
          } else if (level > 1e-6) t.copy(_s).addScaledVector(direction.normalize(),reach).addScaledVector(UP,q[2]);
        }
        if(act.flute){
          const head=v.spine?.head?.getWorldPosition(V())??V().copy(h.position).addScaledVector(UP,1.525);
          t.copy(head).addScaledVector(_fwd,.125).addScaledVector(UP,.005).addScaledVector(_right,left?.14:.36);
        }
        // #2197: the eating hand ends just below and in front of this rig's lips, so the food held up in its fingers meets the mouth
        // #8301: away from the mouth it is at the point the world says it touches (its own bowl), the palm just above it
        // #8653: while a reach is drawn that point is the other move's own (`otherAt`), never the thing reached for
        const mouthAt=v.activity==='reach'?v.otherAt:v.handAt;
        // #10373: the eating hand is the one the record names
        const eats=armSide(v,i)===(v.loopHand??'right');
        if(act.mouth!==undefined&&eats&&mouthAt)t.set(mouthAt[0],mouthAt[1]+EAT_PALM_OVER,mouthAt[2]);
        if(act.work&&mouthAt&&q)handAtWork(t,act.work,left?0:1,mouthAt,_s,armLen(arm),toF,toR);
        // #8364: a take's or a put's reach puts the palm on the thing's grip where the world has it rest
        // #8439: a hand that holds the thing (a put's before its moment, a take's after) reaches from, and comes back to,
        // the carry point it is drawn at holding (CARRY_HAND), not from hanging: no drop of the arm and the thing between
        const out=reaching[armSide(v,i)];
        if(out){
          const at=out.at?V().set(out.at[0],out.at[1],out.at[2]):null;
          const held=canonicalHeld?heldIn(armSide(v,i)):undefined;
          if(held||at)restHand(arm,(held?1:out.k)*(1-sitW));
          if(held){const goal=at??V().copy(t);t.copy(holdPoint(i,held.current,held.entry)).lerp(goal,out.k);}
          else if(heldProjections(v.heldEntries,v.nativeHands).some(p=>p.hand===armSide(v,i))){
            const goal=at??V().copy(t);
            t.copy(_s).addScaledVector(_fwd,CARRY_HAND[0]).addScaledVector(_right,(left?-1:1)*CARRY_HAND[1]).addScaledVector(UP,CARRY_HAND[2]).lerp(goal,out.k);
          } else if(at)t.lerp(at,out.k);
        }
        if(act.mouth&&eats&&v.spine?.head)t.lerp(mouthPalm(i),act.mouth);
        const at=v.spine?.head&&v.spine.hips?act.places?.[left?0:1]:null;let elbow=-.5,laid=0;const fingers=V(),faces=V();
        // #11350: how far the arm of one who sits goes across their own chest (to 1), or out at its own side (to -1)
        const over=aside?.wide?Math.max(-1,Math.min(1,(left?-1.25:1.25)*(aside.hands-aside.trunk))):0,[ahead,beside]=turnedBy(aside?.trunk??0);
        // #11263: the hand of one who greets another goes to where the two meet, held as the act has it
        if(m){const way=(g:HandGoal,o:THREE.Vector3)=>o.addScaledVector(toF,g[0]).addScaledVector(toR,(left?-1:1)*g[1]).addScaledVector(UP,g[2]);
          const place=m.at?V().set(m.at[0],m.at[1],m.at[2]):V().copy(h.position);
          // (#11302: no hand goes round behind the back: the place as far round as the arm goes, short of the other's hand)
          if(aside?.short)place.sub(h.position).applyAxisAngle(UP,-aside.short).add(h.position);
          // (#11350: and sets out from where it lies in the lap of one who sits, and comes back there: hanging, it went through the thigh)
          if(sitW>0)t.lerp(palm(arm,V()),sitW);
          const goal=way(m.off,place);meetings[i]=goal;t.lerp(goal,m.k).addScaledVector(_right,(left?-1:1)*(m.round??0)*4*m.k*(1-m.k)).addScaledVector(ahead,Math.max(0,over)*.48*m.k*(1-m.k));way(m.fingers,fingers);way(m.faces,faces);laid=m.k;}
        if(at){let sum=1-Object.values(at).reduce((s,k)=>s+k,0);for(const p of Object.keys(at) as OwnPlace[]){const k=at[p]!,o=OWN_HAND[p];if(k<=1e-6)continue;sum+=k;laid+=k;
          t.lerp(ownWay(i,o.on,o.at,act).add(ownFrom(o.on)),k/sum);t.addScaledVector(_fwd,(o.round??0)*4*k*(1-k));fingers.addScaledVector(ownWay(i,o.on,o.fingers,act),k);faces.addScaledVector(ownWay(i,o.on,o.faces,act),k);if(o.out)elbow+=.5*k;}}
        if (t.y < floor) t.y = floor;
        if (wgt <= 0) return;
        targets[i] = t;
        // (#11275: on the ground the knees are up at its sides, so its elbows stay by its ribs, not out through its legs)
        const ribs=v.groundSeat&&!at;
        const pole=V().copy(beside).multiplyScalar(ribs ? 0 : left ? -0.6 : 0.6).addScaledVector(UP, ribs ? -.3 : elbow).addScaledVector(ahead, ribs ? -.8 : -0.2);
        // (#11302, #11350: an arm that goes aside has its elbow below, and behind it; across the chest, before it)
        pole.lerp(V().addScaledVector(ahead,.6*over).addScaledVector(UP,-.5),Math.abs(over));
        if(m?.elbow)pole.normalize().lerp(V().addScaledVector(_fwd,m.elbow[0]).addScaledVector(_right,(left?-1:1)*m.elbow[1]).addScaledVector(UP,m.elbow[2]).normalize(),m.k*(1-Math.abs(over)));
        if(!act.piano)armTo(arm, t, pull, 0.98, h, pole);
        layHand(arm,t,fingers,faces,laid*pull,h,pole);
        for(const b of saved){b.o.position.lerpVectors(b.p,b.o.position,weight);b.o.quaternion.slerpQuaternions(b.q,b.o.quaternion.clone(),weight);}
      });
      const fingerBase=act.handW?v.arms.map(arm=>[...arm.fingers,...arm.thumb].map(o=>({o,q:o.quaternion.clone()}))):null;
      closeHands(v, v.arms.map((_, i) => !targets[i] ? 0 : (act.curl ? act.curl[armSide(v, i) === 'left' ? 0 : 1] : 0.6) * (act.handWeights?.[armSide(v, i) === 'left' ? 0 : 1] ?? 1)));
      if (act.fist) v.arms.forEach((arm, i) => targets[i] && closeFist(arm, act.fist![armSide(v, i) === 'left' ? 0 : 1]));
      fingerBase?.forEach((bones,i)=>{const k=act.handW![armSide(v,i)==='left'?0:1];for(const b of bones)b.o.quaternion.slerpQuaternions(b.q,b.o.quaternion.clone(),k);});
      // #11159: a posed wave is the clip's on the other arm, or seated: its palm to the front too
      if (waveActive && !waveClip) v.arms.forEach((arm, i) => { if (targets[i]) palmToward(arm, _fwd, act.handW?.[armSide(v, i) === 'left' ? 0 : 1] ?? 1); });
      if (act.lying?.face === 'front' || act.pitch) v.arms.forEach((arm, i) => {
        const target = targets[i]; if (!target) return;
        const support = groundUnder(target.x, target.z, lieFloor);
        // pitched standing (yoga): only a hand down at the ground lies flat on it
        const flat = act.lying ? tilt : 1 - smooth((target.y - support - .06) / .2);
        if (flat <= 0) return;
        curlHand(arm, 0);
        target.y = Math.max(target.y, support + .04);
        for (let n = 0; n < 3; n++) {
          flatHand(v, arm, target, support, flat, V().copy(_right).multiplyScalar(-arm.side * .6).addScaledVector(UP, -.5).addScaledVector(_fwd, -.2));
          h.updateMatrixWorld(true);
        }
      });
      if(act.piano&&!keysHand)void keysReady();
      if(act.piano&&keysHand)v.arms.forEach((arm,i)=>{if(targets[i])keysHand!(arm,h.position,targets[i]!,_fwd,_right,h.position.y+act.piano!.height,act.piano!.at,act.piano!.lift[armSide(v,i)==='left'?0:1],act.piano!.weight,visit=>eachSkinnedWorld(v.surf.hand.get(arm.side),V(),visit));});
    } else if (carried && carryW > 0 && !canonicalHeld) {
      // a carried thing: its hand at the carry point from its own shoulder (forearm forward, elbow bent), walking or
      // standing; the other arm keeps the clip (its walk swing, its idle). The prop follows the drawn palm (below).
      source = 'carry';
      const side = namedHand ?? carrySide(wantProp!), i = v.arms.findIndex((_, k) => armSide(v, k) === side);
      if (i >= 0) {
        const arm = v.arms[i], out = side === 'left' ? -1 : 1;
        const t = arm.upper.getWorldPosition(V()).addScaledVector(_fwd, CARRY_HAND[0]).addScaledVector(_right, out * CARRY_HAND[1]).addScaledVector(UP, CARRY_HAND[2]);
        if (biteK > 0 && side === bite!.hand && v.spine?.head) t.lerp(mouthPalm(i), biteK);
        targets[i] = t;
        armTo(arm, t, carryW * seatOwnerShare, 0.98, h, V().copy(_right).multiplyScalar(out * 0.6).addScaledVector(UP, -0.5).addScaledVector(_fwd, -0.2));
        curlHand(arm, smooth((0.6 * carryW - 0.3) / 0.5) * seatOwnerShare);
      }
    } else if (runFallback && !gait && !fp && !posed && sitW===0) {
      source='expression';v.arms.forEach((arm,i)=>{const f=runFallback.hands[arm.side>0?0:1];targets[i]=arm.upper.getWorldPosition(V()).addScaledVector(_fwd,f.forward).addScaledVector(_right,-arm.side*.06).addScaledVector(UP,f.up);});reachTo(v,targets,false);closeHands(v,targets.map(()=>.45));
    } else if (sitW > 0 && !seatHands) v.arms.forEach((_, i) => handOnThigh(v, i, sitW));
    else if (fp && fw > 0 && (fp.hands[0] || fp.hands[1])) {
      // free hands on the frame (climbing: the ladder cycle's holds; on the bracing: column + brace) or held
      // out for balance on a beam — renderer-chosen, within reach by construction, reach-honest all the same
      source = 'frame';
      v.arms.forEach((arm, i) => {
        const q = fp.hands[armSide(v, i) === 'left' ? 0 : 1];
        // E205: blended from the clip's hand by the layer's weight, as the legs are (frameLegs), so a hold never snaps
        if (q) targets[i] = fw < 1 ? arm.hand.getWorldPosition(V()).lerp(new THREE.Vector3(q[0], q[1], q[2]), fw) : new THREE.Vector3(q[0], q[1], q[2]);
      });
      const k = reachTo(v, targets, false).map((c) => c * fw);
      if (fp.kind !== 'beam') closeHands(v, k);
    } else if(water){
      source='water';v.arms.forEach((arm,i)=>{const q=water.hands[armSide(v,i)==='left'?0:1];targets[i]=V().copy(h.position).addScaledVector(_fwd,q[0]).addScaledVector(_right,q[1]).addScaledVector(UP,q[2]);});reachTo(v,targets,false);closeHands(v,targets.map(()=>0));
    } else if (expression?.freeHands) {
      source='expression';
      v.arms.forEach((arm,i)=>{
        const q=expression.freeHands![armSide(v,i)==='left'?0:1];
        targets[i]=V().copy(h.position).addScaledVector(_fwd,q[0]).addScaledVector(_right,q[1]).addScaledVector(UP,q[2]);
      });
      reachTo(v,targets,false);closeHands(v,targets.map(()=>0));
    } else dangle(v, pz.bend, []);
    const beside: number[] = [], round: number[] = []; // #11345: by arm: how much it holds a thing that stands beside it, and by a handle
    // Canonical geometry replaces only the generic object. The declared holding hand keeps a real carry pose,
    // including seated holds; its opposite hand and every authoritative contact keep the attained base pose.
    if (canonicalHeld && (canonicalArmFree || overClip)) {
      const pictures = this.heldPictures.get(h.name);
      for (const [id,current] of pictures ?? []) {
        const entry = heldAs(v,id,current), i = v.arms.findIndex((_,i)=>armSide(v,i)===current.hand);
        if (!entry || i < 0 || overClip && works(current.hand)) continue;
        const arm = v.arms[i], out = current.hand === 'left' ? -1 : 1;
        const target = holdPoint(i,current,entry);
        // Recorded current ownership is factual even when its pickup predecessor is unknown.
        // Only the direct legacy path uses the live arrival fade; rising never invents a new pickup.
        const weight = (v.heldArmKnown !== undefined ? 1 : carryW) * (v.heldArmKnown === false ? seatOwnerShare : 1);
        if (weight <= 0) continue; // Leave the attained base untouched at the exact arrival boundary.
        current.picture.object.userData.heldReach = {requested:target.toArray(),reachable:arm.upper.getWorldPosition(V()).distanceTo(target)<=armLen(arm)*.98};
        restHand(arm, weight * (1 - sitW));
        targets[i]=target; source='carry'; armTo(arm,target,weight,.98,h,V().copy(_right).multiplyScalar(out*.6).addScaledVector(UP,-.5).addScaledVector(_fwd,-.2));
        curlHand(arm,smooth((.6*weight-.3)/.5)); h.updateMatrixWorld(true); beside[i]=weight*besideAs(v,id,current); round[i]=beside[i]*heldHandle(current.picture);
      }
    }
    // #11275: on the ground the sitting clip has the arms: a bite or a sip takes the hand that holds the thing from there to the mouth and back
    else if (canonicalHeld && biteK > 0 && v.groundSeat && clipBody && !armsElsewhere && !act?.hands && v.spine?.head && heldIn(bite!.hand)) {
      const i = v.arms.findIndex((_,k)=>armSide(v,k)===bite!.hand);
      const held = heldIn(bite!.hand)!, own = lipsPalm(held.current,held.entry);
      if (i >= 0) { targets[i]=own ?? mouthPalm(i); source='carry'; armTo(v.arms[i],targets[i]!,biteK,.98,h,V().copy(_right).multiplyScalar(bite!.hand === 'left' ? -.6 : .6).addScaledVector(UP,-.5).addScaledVector(_fwd,-.2)); h.updateMatrixWorld(true); }
    }
    // A thing held on both sides: the body's other hand goes to its own side of it while nothing else has that hand, once the
    // thing is in, and leaves it as the thing is laid down. The thing itself stays with the hand the world names.
    if (canonicalHeld && !clipBody && !waveClip && !interactClip && !armsElsewhere && !act?.lying && !v.handHold && !v.partner) for (const [id,current] of this.heldPictures.get(h.name) ?? []) {
      const other = current.hand === 'left' ? 'right' : 'left', of = (side: 'left' | 'right') => v.arms.findIndex((_,k) => armSide(v,k) === side), i = of(current.hand), j = of(other);
      const pair = current.picture.pair, entry = pair && i >= 0 && j >= 0 && !works(other) && handFree(other) && !heldIn(other) ? heldAs(v,id,current) : undefined;
      if (!entry) continue;
      const arm = v.arms[j], target = sideOf(pair!,other,entry).applyQuaternion(h.getWorldQuaternion(new THREE.Quaternion())).add(palm(v.arms[i],V()));
      const far = arm.upper.getWorldPosition(V()).distanceTo(target)/armLen(arm);
      const weight = (v.heldArmKnown !== undefined ? 1 : carryW) * (v.heldArmKnown === false ? seatOwnerShare : 1) * heldShare(v,current.hand) * (1-biteK) * (1-smooth((far-1)/.3));
      if (weight <= 0) continue;
      restHand(arm, weight * (1 - sitW));
      targets[j]=target; armTo(arm,target,weight,.98,h,V().copy(_right).multiplyScalar(other === 'left' ? -.6 : .6).addScaledVector(UP,-.5).addScaledVector(_fwd,-.2));
      curlHand(arm,smooth((.6*weight-.3)/.5)); h.updateMatrixWorld(true);
    }
    // The recorded press owns only its selected free hand, over the actual current base pose.
    // Its native recovery is inside the move; cancellation lowers from the attained weight.
    // Explicit hands, held props, grips and paired contacts always win.
    if (v.formPress && freeBody && !hasHands && (canonicalHeld || !v.propWanted && (!wantProp || !!brings)) && !v.handHold && !v.partner) for (const press of v.formPress) {
      const k = pressWeight(press,tSec), i = v.arms.findIndex((_,i) => armSide(v,i) === press.hand);
      if (k > 0 && i >= 0) {
        const arm = v.arms[i], from = palm(arm,V()), shoulder = arm.upper.getWorldPosition(V());
        const left = armSide(v,i) === 'left';
        // #8129: a press with a second point carries the hand from the first across and a little back (SECOND, a listed
        // stand-in: the world publishes no second point), over the world's phase between contact and recovery.
        const along = pressAlong(press,tSec);
        const offset = V().copy(_fwd).multiplyScalar(.6+SECOND[0]*along).addScaledVector(_right,(left?-1:1)*(-.18+SECOND[1]*along)).addScaledVector(UP,-.3+SECOND[2]*along);
        offset.clampLength(0,armLen(arm)*.98);
        // #8300: where the world says the hand touches (a door's handle on its leaf), the hand goes; the stand-in
        // above only where the world names no point.
        const goes = press.along && alongside(press.along, PALM_THICK, this.skinAt), target0 = goes ? V().set(goes[0],goes[1],goes[2]) : from, target = goes ? V().set(goes[0],goes[1],goes[2]) : press.at ? V().set(press.at[0],press.at[1],press.at[2]) : shoulder.clone().add(offset);
        // #10973: a point its kind declares: a hand that cannot get there is held out towards it, as far as the arm goes, and a
        // slide or a tug goes on from there as it does with no point named (SECOND). One at the feet is pointed at DOWN_OUT before
        // the body (a listed stand-in, while nobody bends for a press): an arm that hung by the side would show nothing.
        if (press.at && press.declared) {
          target.sub(shoulder);
          const reach = armLen(arm)*.98, along = goes ? 0 : pressAlong(press,tSec), down = -target.y, flat = Math.hypot(target.x,target.z);
          if (target.length() > reach && down > 0 && flat < down*DOWN_OUT) { target.y = 0; target.addScaledVector(_fwd,.05).normalize().multiplyScalar(down*DOWN_OUT); target.y = -down; }
          target.clampLength(0,reach).add(shoulder).addScaledVector(_fwd,SECOND[0]*along).addScaledVector(_right,(left?-1:1)*SECOND[1]*along).addScaledVector(UP,SECOND[2]*along);
        }
        const pole = arm.lower.getWorldPosition(V()).sub(shoulder.clone().add(from).multiplyScalar(.5));
        pole.lerp(V().copy(_right).multiplyScalar(left?-.6:.6).addScaledVector(UP,-.5).addScaledVector(_fwd,-.2),k);
        // #10973: and it swings about the shoulder on the way, forward past the body, for a straight line to a high point would fold it
        if (press.declared) {
          const a = from.sub(shoulder), b = target.clone().sub(shoulder), far = a.length()*(1-k)+b.length()*k; a.normalize(); b.normalize();
          const round = 4*k*(1-k)*Math.max(0,-a.dot(b));
          from.copy(a).multiplyScalar(1-k).addScaledVector(b,k).addScaledVector(_fwd,round).normalize().multiplyScalar(far).add(shoulder);
        } else from.lerp(target,k);
        if (goes) from.addScaledVector(_fwd,-Math.max(0,V().copy(from).sub(target0).dot(_fwd)+.16*4*k*(1-k))); // #11213: nor further than the back is on its way there and back, with room for the fingers, which point at it halfway
        armTo(arm,from,k,.98,h,pole);
        // #11213: on a back the palm lies flat, the fingers up along it
        if (goes) for (const f of [...arm.fingers, ...arm.thumb]) { const made = v.made?.get(f); if (made) f.quaternion.slerp(made.q,k); }
        if (goes) { const c = Math.cos(goes[3]), s = Math.sin(goes[3]); flatHand(v,arm,from,-Infinity,k,pole,{ F: V().copy(UP).multiplyScalar(c).addScaledVector(_fwd,s), N: V().copy(_fwd).multiplyScalar(c).addScaledVector(UP,-s) }); }
        h.updateMatrixWorld(true); targets[i] = target; source = 'expression';
      }
    }
    // entry 35: hand games over whatever the arms do now (holding hands, an offered hand)
    let hgDiag = handGame ? poseHandGames(v, v.arms, (i) => armSide(v, i), h, _fwd, h.position.y) : null;
    if (warmW > 0 && v.fire && !hasHands) warmHands(v, warmW, h.position);
    // A bounded book gaze uses the existing rig adapter only; seat/body authority is unchanged.
    if (v.spine?.head && v.readingGaze && sitW > .9) {
      const head=v.spine.head;
      const axis=_right.clone().applyQuaternion(head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert());
      head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(axis,-(v.readingGaze.prev+(v.readingGaze.cur-v.readingGaze.prev)*alpha)));
    }
    // #11302: who sits looks at whom their act is aimed at, wherever they looked before
    if (aside && v.spine?.head && !hasHands) {
      const head = v.spine.head; headStraight(head, v.spine.torso, aside.k);
      head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(UP.clone().applyQuaternion(head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert()), aside.head));
      h.updateMatrixWorld(true);
    }
    if (act && v.spine?.head && (act.look || act.lookYaw) && !act.lying && !(v.readingGaze && sitW > .9 && v.readingGaze.cur > 0)) {
      const head = v.spine.head, parentQ = head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert();
      if (act.look) head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(_right.clone().applyQuaternion(parentQ), -act.look));
      if (act.lookYaw) head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(UP.clone().applyQuaternion(parentQ), act.lookYaw));
      h.updateMatrixWorld(true);
    }
    if (lean > 0) for (const l of leans) lookAtReach(v, l.at, lean + leanLeft + (act?.lean ?? 0) + (act?.look ?? 0), leanTurn, smooth(lean / 0.35) * l.bend / leans.reduce((sum, o) => sum + o.bend, 0));
    if (canonicalHeld && v.prop) v.prop.obj.visible = false;
    const putProp = !wantProp || canonicalHeld ? undefined : () => {
      if (!v.prop || v.prop.kind !== wantProp) { if (v.prop) h.remove(v.prop.obj); v.prop = { kind: wantProp, obj: makeProp(wantProp) }; h.add(v.prop.obj); }
      const hand = (side: 'left' | 'right') => { const i = v.arms.findIndex((_, k) => armSide(v, k) === side); return i >= 0 ? palm(v.arms[i], V()) : null; };
      let L = hand('left'), R = hand('right');
      // a library eat / drink clip lifts one hand to the mouth: the item goes in that hand (the higher one over the clip).
      // Only when that clip owns the arms: seated, the sitting clip plays under the procedural frame, whose right hand rises.
      if (clipBody && lib.cur && (v.activity === 'eat' || v.activity === 'drink') && wantProp !== 'plate') {
        const d = lib.cur.act.getClip().duration;
        let up = 0;
        for (const k of [0.2, 0.4, 0.6, 0.8]) { const p = clipProbe(v.rig.template, lib.cur.clip, Math.round(d * k * 10) / 10); if (p) up += p.wristL.y - p.wristR.y; }
        if (up > 0) [L, R] = [R, L];
      }
      // #11938: a book on its way is in the hand that brings it, and between the two as they have it
      if (brings && L && R) { const k = pressWeight(brings, tSec); if (brings.hand === 'right') L.lerp(R, k); else R.lerp(L, k); }
      if(wantProp==='flute'&&act?.flute){
        const head=v.spine?.head?.getWorldPosition(V())??V().copy(h.position).addScaledVector(UP,1.525);
        const centre=head.addScaledVector(_fwd,.1).addScaledVector(UP,.02).addScaledVector(_right,.24);
        if(L&&R)centre.lerp(V().copy(L).add(R).multiplyScalar(.5),1-act.flute.weight);
        _m.makeBasis(_right,UP,V().copy(_fwd).negate()).setPosition(centre);v.prop.obj.matrixAutoUpdate=false;v.prop.obj.matrix.copy(_m);v.prop.obj.matrixWorldNeedsUpdate=true;v.prop.obj.visible=true;
      }else if(act?.across&&(wantProp==='guitar'||wantProp==='bass')){
        // #12041: it is where the thing says, and the hands come to it
        const at=(g:HandGoal)=>V().copy(h.position).addScaledVector(_fwd,g[0]).addScaledVector(_right,g[1]).addScaledVector(UP,g[2]);
        placeProp(v.prop.obj,wantProp,at(act.across.neck),at(act.across.body),V().copy(_fwd));v.prop.obj.matrix.scale(V().setScalar(act.across.size));
      }else if(act?.sticks){ // (in the fist, under the palm)
        const [l,r]=[L,R].map((p,i)=>p&&act.sticks![i]?p.addScaledVector(UP,-.03):null);placeProp(v.prop.obj,wantProp,l,r,V().copy(_fwd));
      }else placeProp(v.prop.obj, wantProp, namedHand === 'right' ? null : L, namedHand === 'left' ? null : R, V().copy(_fwd));
      // placeProp wrote a world matrix: express it in the holder's frame (the prop is the holder's child)
      v.prop.obj.matrix.premultiply(_inv.copy(h.matrixWorld).invert());
      const at = V().setFromMatrixPosition(v.prop.obj.matrix);
      v.prop.arm = !namedHand && spansHands(wantProp, [L, R]) ? undefined : v.arms.find((a) => h.worldToLocal(palm(a, V())).distanceTo(at) < 1e-3);
    };
    putProp?.();
    if (v.spine?.head && Math.abs(gaze) > 1e-5) {
      const head = v.spine.head;
      const axis = new THREE.Vector3(0, 1, 0).applyQuaternion(head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert());
      head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(axis, -gaze));
      h.updateMatrixWorld(true);
    }
    if((water||waterFrom)&&v.waterTransition){
      const weight=clamp01(v.waterTransition.weight);
      const swimReference=water?.kind==='surface-swim'?water:waterOrigins.map(origin=>origin.pose?waterMotionAt(h.name,origin.pose.activity,v.shoreTime??lerp(a.expressionT,b.expressionT,alpha),origin.pose.contact):null).find(m=>m?.kind==='surface-swim');
      v.saved.forEach((s,i)=>{
        s.o.position.lerp(waterStart?.[i].p??s.p,1-weight);
        const origin=waterStart?.[i].q??s.q,foot=swimReference?v.legs.findIndex(l=>l.foot===s.o):-1;
        if(foot>=0){
          const reference=footPitch(v,foot,-Math.PI/4-swimReference!.bodyPitch*.5);
          reference.premultiply(s.o.parent!.getWorldQuaternion(new THREE.Quaternion()).invert());
          blendWaterFoot(s.o.quaternion,origin,reference,weight);
        }else s.o.quaternion.slerp(origin,1-weight);
      });h.updateMatrixWorld(true);
      // Original Foot bones are Root siblings: reconnect to the blended shin
      // endpoint while retaining the eased foot orientation and fixed lengths.
      v.legs.forEach((leg,i)=>place(leg.foot,leg.lower.localToWorld(v.ankle[i].clone())));
    }
    // A transition starts from the pose actually drawn at its immutable activity boundary. The source evaluation
    // uses an isolated skeleton/mixer with the same immutable template; it never samples the previous frame.
    const pc = v.postureChange;
    const floorToMove=!!pc&&['back','front'].includes(postureKind(pc.from,pc.fromBase))&&GAIT_ACTS.has(v.activity);
    const freeFloor=['back','front'].includes(postureKind(v.activity,v.base))&&POSTURE_ORIGINS.has(v.activity);
    const phase = pc ? posturePhaseEnds(pc,v.base,v.activity).filter(end=>end<=pc.age&&pc.age-end<ACT_BLEND).at(-1) : undefined;
    // (#11429: whoever has got up goes over to what they do from there to its end, also as the few steps they came away by run out)
    const offFloor=phase!==undefined&&['back','front'].includes(postureKind(pc!.from,pc!.fromBase))&&postureKind(v.activity,v.base)==='stand';
    const walkingOrigin=!!pc&&GAIT_ACTS.has(pc.from)&&!!pc.fromWalk&&freeFloor&&pc.age<ACT_BLEND;
    // A known floor-phase endpoint is safe to sample even when its original entry came from locomotion.
    const noOwner = (floorTransition || (POSTURE_ORIGINS.has(pc?.from ?? v.activity)||walkingOrigin||phase!==undefined&&freeFloor) && (POSTURE_ORIGINS.has(v.activity)||floorToMove)) && freeBody && !engineHands && !v.handHold && !v.partner && !v.propWanted && !v.prop?.obj.visible && !v.shore && !waterFrom && sitW === 0 && (w < .01 || floorToMove || offFloor || freeFloor);
    const lain = v.into ?? v.since, over = lain !== undefined && lain < ACT_BLEND && freeBody && !engineHands && sitW === 0 && liesOver(v);
    if (over) { this.blendPostureOrigin(v, { from: v.prevAct!, ...(v.prevBase ? { fromBase: v.prevBase } : {}), to: v.activity, age: lain, ...(v.prevDuration !== undefined ? { fromAge: v.prevDuration } : {}),
      // broken off halfway: from as far as the change before it had come
      ...(v.prevFrom !== undefined && v.prevDuration !== undefined && v.prevDuration < ACT_BLEND ? { before: { from: v.prevFrom, to: v.prevAct!, age: lain + v.prevDuration } } : {}) }, tSec, alpha, sourcePose, 0); faces(); }
    if (v.layGlide) { this.overTheEdge(v, v.layGlide, tSec, sourcePose); faces(); }
    else if (over) { /* drawn already */ }
    else if (pc && pc.age >= 0 && (pc.age < ACT_BLEND || phase !== undefined) && noOwner && ['stand','back','front'].includes(postureKind(pc.from,pc.fromBase)) && ['stand','back','front'].includes(postureKind(v.activity,v.base))) {
      this.blendPostureOrigin(v, pc, tSec, alpha, sourcePose, phase ?? 0); faces();
    } else if (!noOwner) v.postureOrigins?.clear();
    // Upright library ownership changes also suppress idle/procedural layers at zero clip weight. Start from
    // their full immutable drawn origin, not merely the last named clip or the last rendered frame.
    const origin = v.clipOrigin;
    const originFrame = origin ? activityFrame(origin.sample.activity ?? 'idle', origin.sample.baseActivity ?? 'idle', tSec - origin.age, h.name, { since: origin.sample.activityAge }) : null;
    // #11203: a hand that is up, in a wave or while one stands about, goes over into any standing act, also one with a partner or a hop; two hands meet with nothing of it left (#11275: not on the way to the ground: by way of hanging it goes 13 cm in one picture there)
    const outOfFree = !!origin && origin.sample.activity !== v.activity && !originFrame?.pairedContact && ['wave', 'idle'].includes(origin.sample.activity ?? 'idle') && !ONCE_DOWN.has(v.activity), originFade = act?.pairedContact ? Math.min(CLIP_FADE, meets?.meets?.contact ?? CLIP_FADE) : CLIP_FADE;
    const walksOff = w >= .01; // #12094: then only what is above the legs comes out of that pose; hips, legs and place are the walk's own
    // (with a thing in one hand, only the other arm does: the hand that holds goes on as it is)
    const holding = walksOff && canonicalHeld ? heldArmHands(v) : [], alone = holding.length === 1 && ![...this.heldPictures.get(h.name)?.values() ?? []].some((x) => x.picture.pair) ? v.arms.findIndex((_, i) => armSide(v, i) !== holding[0]) : -1;
    const clipBoundary = !!origin && origin.age >= 0 && origin.age < originFade && freeBody && !nativeHandOwner && !engineHands && (!v.handHold || v.handHold.moves) && (alone >= 0 || !v.propWanted) && !v.prop?.obj.visible && !v.instrument && !talkedAt(v, tSec - origin.age) && !v.formPress?.length && !v.shore && !waterFrom && sitW === 0
      && (outOfFree || !act?.pairedContact && (!leaps(act) || ACTIVITY_OVERLAYS.has(v.activity))) && !originFrame?.pairedContact && (!leaps(originFrame) || ACTIVITY_OVERLAYS.has(origin.sample.activity ?? 'idle')) && !act?.ride && !originFrame?.ride && !lib.posture && !lib.still
      && postureKind(v.activity, v.base) === 'stand' && postureKind(origin.sample.activity ?? 'idle', origin.sample.baseActivity) === 'stand'
      && (walksOff || origin.sample.walk < .01) && !origin.sample.instrument;
    if (clipBoundary) {
      this.blendClipOrigin(v, origin!, tSec, sourcePose, originFade, outOfFree || walksOff, meetings, walksOff, alone); faces();
    }
    if (v.seatSample && freeBody && !nativeHandOwner && !engineHands && !v.handHold && !v.propWanted && !v.formPress?.length && !v.instrument && (outOfFree || !act?.pairedContact)) { this.blendSeat(v, tSec, sourcePose, originFade); faces(); }
    if (v.seatGlide && freeBody && !v.handHold) this.plantSeatFeet(v, tSec, sourcePose);
    // #10414: over whatever the legs go through by themselves: sitting down, getting up, a gesture in the seat
    if (v.pedals && v.pedals.weight > 0 && v.dims && v.legs.length >= 2) pedalLegs(v, v.pedals);
    const freeContacts=noOwner||freeFloor&&freeBody&&!engineHands&&!v.handHold&&!v.partner&&!v.propWanted&&!v.prop?.obj.visible&&!v.shore&&!waterFrom&&sitW===0;
    if (freeContacts && !v.layGlide && (act?.lying || pc && (pc.age < ACT_BLEND || phase !== undefined || lib.posture))) fitFreeGround(v, h, v.cur.p[1]);
    // #11075: asleep on the ground, over its sitting down there; or just woken (never in the source of a change: it would be laid on twice)
    const asleep = v.activity === ASLEEP, woken = !asleep && v.prevAct === ASLEEP;
    if ((asleep || woken || ONCE_DOWN.has(v.activity) || v.groundSeat || lib.up !== undefined || ONCE_DOWN.has(v.prevAct ?? '') && (v.since ?? 9) < 1) && freeBody && v.spine && v.dims && !sourcePose) {
      const age = v.since ?? Infinity, deep = asleep ? asleepWeight(age) : woken ? asleepWeight(age, true) * asleepWeight(v.prevDuration ?? Infinity) : 0, floor = v.cur.p[1];
      asleepPose({ spine: v.spine, legs: v.legs, arms: v.arms, holder: h, facing: new THREE.Quaternion().setFromAxisAngle(UP, -yaw), flat: v.footRest, ankle: v.dims.ankleH, shins: v.ankle, ground: (x, z) => groundUnder(x, z, floor), made: v.made!, tall: v.rig.template.bodyScale ?? 1 }, h.name, tSec, deep, v.groundSeat || asleep && onGround(v.prevAct ?? '', v.prevBase) ? 1 : lib.up !== undefined ? 1 - lib.up : groundedWeight(v.activity, age), (part) => groundNeed(v, floor, part, deep >= 1 || !!v.groundSeat && age > 1, LAYS.has(v.activity) || LAYS.has(v.prevAct ?? '')), solesWeight(v.activity, age), laidBy(lib, curW, prevW));
    }
    if ((v.dozes || v.shut) && !this.sources) { void napReady(); v.shut = !!v.dozes; naps?.shutEyes(v.rig.model, v.dozes?.share ?? 0); if (v.dozes?.stands && v.spine?.head) naps?.hangHead(v.spine.head, _right, v.dozes.share); }
    // one that kneels: its hands on its thighs, those that have nothing to do
    const rests = freeBody ? handsShare(v) : 0;
    if (rests > 1e-3) { h.updateMatrixWorld(true); laps?.kneelingHands(v.arms, v.legs, v.surf.leg, v.surf.hand, _fwd, v.rig.template.bodyScale ?? 1, h, (arm) => rests * idleHand(arm)); }
    // #8856: after a reach at the world's place both arms go from it to what comes next, whatever that draws them with
    const afterReach=!!v.heldArmOrigin&&!act?.lying&&[v.heldArmOrigin,...v.heldArmOrigin.history??[]].some(o=>o.sample.activity==='reach'&&o.sample.stood);
    // (what the hands take or give while a wave or a grasp is drawn by its clip changes nothing: the clip has the arms. #9684: they do go over into it as it begins)
    const inClip=(waveClip||interactClip)&&!v.heldArmOrigin?.hands.every(hand=>!works(hand))&&!(v.since!==undefined&&v.heldArmOrigin!==undefined&&v.heldArmOrigin.age>=v.since-.01);
    if(!heldArmBlocked&&(canonicalArmFree||afterReach||!act?.lying&&!inClip&&(!clipBody||lib.cur!.pick.body==='stand'||ONCE_DOWN.has(v.activity)||v.groundSeat)&&v.heldArmOrigin?.hands.every(hand=>handFree(hand)||!works(hand)))&&v.heldArmOrigin){const come=this.blendHeldArmOrigin(v,v.heldArmOrigin,tSec,sourcePose);beside.forEach((k,i)=>beside[i]=k*(come[armSide(v,i)]??1));faces();}
    // No recorded pickup predecessor: preserve the actual initial owner, not an invented open-arm base.
    if(sourcePose&&v.heldArmKnown===false&&heldOwnerHands?.size)v.ownerArmBase=armBases(v,heldOwnerHands);
    if(!act?.lying)v.arms.forEach((arm,i)=>{const side=armSide(v,i),r=reaching[side];if(r?.k&&r.at&&handled(r.at)&&arm.curlAxis&&v.dims)reachHandle(v,arm,r.at,r.k*gone(side),r.age,canonicalHeld?heldIn(side):undefined);else if(r?.k&&r.at){turnsTo(v,side,r.at,r.k*gone(side));reachOver(v,arm,r.at,r.k*gone(side),r.age>REACH_TURN,canonicalHeld?heldIn(side):undefined,r.age,v.given?.[side]!==undefined);}});
    // #11345: the palm to the thing that stands beside it, also while the hand reaches; from hand to hand both so, whatever the thing is.
    // Round a handle the fingers are closed, from the moment it is in the hand until it leaves it
    if(!act?.lying)v.arms.forEach((arm,i)=>{
      const side=armSide(v,i),r=reaching[side],given=r&&v.given?.[side]!==undefined,has=r&&canonicalHeld?heldIn(side):undefined,by=has?besideAs(v,has.entry.id,has.current):0;
      const near=v.grips?.[side]?.at?v.grips[side]!.w:0; // (#11415: at the place itself the hand is as the handle asks)
      rollBeside(v,arm,Math.max(given?smooth(r.k)*gone(side):0,beside[i]??by)*(1-near));
      gripHandle(arm,(round[i]??(has?Math.max(by,near)*heldHandle(has.current.picture):r&&handled(r.at)?1-smooth(Math.abs(r.age-REACH_AT)/GRASP):0))*(given?smooth(Math.abs(r.age-REACH_AT)/GRASP):1));
    });
    // #11275: the arm that holds a thing is bent at the side: on the ground its elbow went into it, and the other hand on their way over from the pose before
    // #11415: a hand that reaches, empty or not, keeps to that however its body is: it came off a cup at their feet through the ground
    if(freeBody&&!sourcePose){
      const low=canonicalHeld&&(v.groundSeat||ONCE_DOWN.has(v.activity)||(ONCE_DOWN.has(v.prevAct??'')||v.prevAct===LIES)&&(v.since??9)<1);
      v.arms.forEach((arm,i)=>{const side=armSide(v,i),r=reaching[side];
        // (but round a thing at its place: lifted there, the thing would hop)
        if(low||r)armOnGround(v,h,arm,low||!r?1:canonicalHeld&&heldIn(side)?1-smooth((r.k-.6)/.4):smooth(Math.abs(r.age-REACH_AT)/GRASP));
      });
    }
    // #8876: those two moved the arms: what is drawn in place of a thing the page has no picture of goes with the hand, as the thing itself does
    if(v.heldArmOrigin||act?.reach!==undefined)putProp?.();
    const pack = packOf(v.rig.model); // #11303: off while they lie on their back
    if (pack) {
      const g = v.layGlide, p = g?.place.p ?? v.cur.p, feet = g?.lies ?? v.cur.yaw; // on the way in: where they will lie
      const at = v.layBy ? besideThem(p, feet, v.layBy, g ? g.high && 'high' : 'low') : undefined, up = v.bench ?? 0, seen = v.layBeside && packBeside(...v.layBeside, overAnEdge(up, 0) || v.layIn ? undefined : up < 1 ? 'low' : 'high');
      const lies = postureKind(v.activity, v.base) === 'back' ? { x: p[0], y: v.cur.p[1], z: p[2], feet, raised: !!v.bench, at, seen } : null;
      h.updateMatrixWorld(true); v.packOff = sourcePose ? { k: 0, t: tSec, lies: false } : packOff(v.packOff, tSec, lies, v.since ?? Infinity, !!v.holdLine && v.holdTime !== undefined, lies ? undefined : at); placePack(pack, v.packOff, groundUnder);
      // the near hand sets it down and takes it up, if it has nothing else to do: the same one from when it goes there until it has let go
      if (!v.packOff.hand) pack.userData.arm = pack.userData.had = undefined;
      else if (freeBody && !canonicalHeld && !engineHands && !v.handHold && !v.propWanted) {
        // let go of on the way up, the hand comes down from where it let go, at their side: the pack goes on behind their back
        const top = packTop(pack, V()), had = pack.userData.had as { by: number; at: THREE.Vector3 } | undefined;
        if (!lies && had && v.packOff.hand < 1 && v.packOff.hand <= had.by) { h.localToWorld(top.copy(had.at)); had.by = v.packOff.hand; } else pack.userData.had = { by: v.packOff.hand, at: h.worldToLocal(top.clone()) };
        const far = v.arms.map((arm) => arm.upper.getWorldPosition(V()).distanceTo(top)), arm = v.arms[pack.userData.arm ??= far[0] <= far[1] ? 0 : 1];
        armTo(arm, top, smooth(v.packOff.hand), BODY_MODEL.maxExtension, h); h.updateMatrixWorld(true);
      }
    }
    if (handGame && v.handHold?.facing) hgDiag = this.facingHold?.facingHold(v, v.arms, h, (i) => armSide(v, i)) ?? null;
    // A solo is an overlay on the held picture. A move, another hand owner or an explicit band pose wins.
    v.strumTurn = undefined;
    const play = v.strum;
    if (play && strums && canonicalHeld && !heldArmBlocked && canonicalArmFree && !gait && !water && !v.sip && !v.partner
        && !v.layGlide && !v.given && !works('left') && !works('right') && (v.activity === 'idle' || v.activity === 'sit')) {
      const held = this.heldPictures.get(h.name)?.get(play.id);
      const pose = held?.hand === play.hand && !besideAs(v, play.id, held) && strums.strumPose(play, held.picture, h.name, v.dims?.chestDepth ?? .12, v.activity === 'sit');
      if (pose && v.arms.length === 2) {
        v.strumTurn = pose.rotation;
        strums.strumArms(play, pose, v.arms, (i) => armSide(v, i), h, _fwd, _right, openFingers).forEach((at, i) => { targets[i] = at; });
      }
    }
    this.hands?.posed(v);
    this.drawHeld(v);
    // The readout is for tests, the lab and the proof tools: worked out when one asks. What the page moves after this (a rider with the boat, its legs)
    // and what the next frame sets anew on the body is kept here, so it is this pose's all the same.
    const { carryWeight } = v, joints = v.posedJoints ??= jointsRead(v); placesOf(joints.of, joints.at);
    v.told = () => ({ ...asPosed(v, () => diagOf(v, gait?.g ?? null, gait?.f.id ?? '', pz, targets, source, fp, { carryWeight })),
      ...(expression ? { expression } : {}), ...(water ? { water } : {}), ...(hgDiag ? { handGame: hgDiag } : {}) });
  }

  /** #8249: where a paired gesture's hands meet, for this body: half the partner's standing shoulder height less its
   *  own (the meeting height is between their shoulders) and its own shoulder half-width (activity-poses FrameOpts). */
  private meetOf(v: View): { meetUp?: number; shHalf?: number } {
    const d = v.dims, p = v.partner ? this.views.get(v.partner)?.dims : undefined;
    if (!d) return {};
    const shoulder = (x: Dims) => x.pivotH + x.sh.up;
    return { shHalf: d.shHalf, ...(p ? { meetUp: (shoulder(p) - shoulder(d)) / 2 } : {}) };
  }
  /** #11302: how somebody who sits is turned to whom their act is aimed at, or was last. */
  private seatTurnOf(v: View): SeatTurn | undefined {
    return v.base.startsWith('sit') && v.gestureSpanTime !== undefined ? seatTurn([v.gestureSpan, v.prevSpan], v.gestureSpanTime, (id) => {
      const p = this.around.get(id)?.cur.p; if (!p || Math.hypot(p[0] - v.cur.p[0], p[2] - v.cur.p[2]) < 0.05) return undefined;
      const d = v.cur.yaw - Math.atan2(p[2] - v.cur.p[2], p[0] - v.cur.p[0]); return Math.atan2(Math.sin(d), Math.cos(d));
    }) : undefined;
  }
  /** #11292: how this body holds the one it hugs, or did last, both on their feet; the same as long as they stand as they do. */
  private hugOf(v: View): Hug | undefined {
    const last = v.gestureSpan?.activity === 'hug' ? v.gestureSpan : v.prevSpan?.activity === 'hug' ? v.prevSpan : undefined, p = this.views.get((v.activity === 'hug' ? v.partner : undefined) ?? last?.with ?? '');
    if (!p || !v.dims?.trunk || !p.dims?.trunk || v.cur.sitW > 0 || p.cur.sitW > 0) return undefined;
    if (!hugs) { void hugReady(); return undefined; }
    const gap = Math.round(Math.max(0.3, Math.min(1, Math.hypot(p.cur.p[0] - v.cur.p[0], p.cur.p[2] - v.cur.p[2]))) * 100) / 100, pair = [v, p].map((x) => `${x.rig.template.name} ${x.dims!.pivotH}`).join();
    // (once they let go it stays as it was: they walk apart, and each centimetre would reckon it anew)
    if (v.hug?.pair !== pair || v.activity === 'hug' && v.hug.gap !== gap) v.hug = { pair, gap, how: hugs.hugOf(v.dims as Hugger, p.dims as Hugger, gap) };
    return v.hug.how;
  }

  /** #8876: what is in the hands goes where they are drawn, after the page's own moves of the bodies and before the draw (hands-follow.ts). */
  followHands() { this.hands?.followHands(this.views.values(), this.heldPictures, (v) => this.drawHeld(v)); }

  /** #8653: asks once more, in the same frame, for what a hand holds and got no picture of. The page poses the people before
   *  its world layer gives up the copy it drew at the place, and while that is there no second is made: at every take the
   *  thing was in neither for a frame. Called once the layer is brought up to the frame; the pose is as it was. */
  heldAgain() {
    for (const v of this.views.values()) if (v.heldRefused && this.prepareHeld(v,false)) {
      if (v.prop) v.prop.obj.visible = false; // (this frame's pose put something in its place)
      this.drawHeld(v);
      for (const item of this.heldPictures.get(v.rig.holder.name)?.values() ?? []) item.picture.object.visible = v.rig.holder.visible;
    }
  }

  private prepareHeld(v: View, blocked: boolean): boolean {
    const id = v.rig.holder.name; v.heldRefused = false;
    if (blocked || !this.heldPictureFactory) { this.clearHeldPictures(id); return false; }
    const projections = heldProjections(v.heldEntries, v.nativeHands);
    if (!projections.length) { this.clearHeldPictures(id); return false; }
    let pictures = this.heldPictures.get(id);
    if (!pictures) this.heldPictures.set(id, pictures = new Map());
    const kept = new Set<string>();
    for (const {entry, hand} of projections) {
      if (!v.arms.some((_, i) => armSide(v,i) === hand)) continue;
      const key = JSON.stringify(entry); let current = pictures.get(entry.id);
      if (current?.key !== key || current.picture.current?.() === false) {
        current?.picture.dispose(); pictures.delete(entry.id);
        const picture = this.heldPictureFactory!(entry);
        if (picture) { this.group.add(picture.object); current = {key,picture:inHand(picture,hand),hand}; pictures.set(entry.id,current); }
        else { current = undefined; v.heldRefused = true; }
      }
      if (current) { if (current.hand !== hand) { v.carrySince = undefined; current.picture = inHand(current.picture,hand); } current.hand = hand; kept.add(entry.id); }
    }
    for (const [entry, current] of pictures) if (!kept.has(entry)) { current.picture.dispose(); pictures.delete(entry); }
    return pictures.size > 0;
  }

  private drawHeld(v: View) {
    const pictures = this.heldPictures.get(v.rig.holder.name); if (!pictures?.size) return;
    v.rig.holder.updateMatrixWorld(true);
    const rotation = v.rig.holder.getWorldQuaternion(new THREE.Quaternion());
    for (const [id, current] of pictures) {
      const i = v.arms.findIndex((_, i) => armSide(v,i) === current.hand), entry = i >= 0 && heldAs(v,id,current,armLean(v.arms[i],rotation));
      if (entry) {
        const turn = v.strum?.id === id ? v.strumTurn : undefined;
        placeHeld(current.picture, turn ? { ...entry, rot: turn } : entry, palm(v.arms[i], V()), rotation, this.group);
      }
    }
  }

  /** Fold immutable observed predecessors in an isolated rig, then affect only the declared arm bones. Returns how far each of those is over. */
  private blendHeldArmOrigin(v:View,c:HeldArmOrigin,time:number,sourcePose:boolean):{left?:number;right?:number}{
    const come:{left?:number;right?:number}={};if(c.age<0||c.age>=HELD_ARM_EASE)return come;
    const cache=v.heldArmCache??=new Map<string,DrawnOrigin>(),h=v.rig.holder,joints=poseBones(v.rig.model);
    // #9684: by hand, how long ago it was last given up and the pose it had then: where the one hand sets out while the other
    // is still on its way, that one goes on from where it began, not anew from where it is
    let arms=c.drawn;
    // #8653: to the microsecond: the frame's time less the fade's age differs in its last digits from frame to frame, and
    // the pose the fade starts from was worked out again on every frame of it. The boundary itself is rounded, not only
    // the key, so a pose kept from an earlier frame is exactly the one this frame would work out
    if(!arms){
      // #8856: to 10 ns, and worked out from the rounded values: the last digits of one moment differ from window to window
      const sources=even([{at:c.at,age:c.age,hands:c.hands,sample:c.sample},...(c.history??[]).map(s=>({...s,at:c.at-s.offset}))]),when=sources.map(s=>even(displayBoundaryOf(time,c.age)-(c.at-s.at)));
      // #8856: a reach is at a place in the world, so a pose in one is worked out where the body stood then, once: worked out
      // where a body that has walked off and turned is now, its arm followed the thing round the body, and the elbow flipped
      const stood=(s:SampledHuman)=>s.stood?{p:s.p,yaw:s.yaw}:{p:[...v.cur.p] as [number,number,number],yaw:v.cur.yaw};
      // #8653: all a pose is made from: its own moment and every one before it in the fade, so a pose is kept when the next
      // half-second window comes in the middle of a fade (twenty bodies worked theirs out again in that one frame)
      // #8856: the age and the hands of a fade belong to the pose that fades, not to the one it starts from: with them in its own
      // part of the key a pose kept a moment before was worked out again for each body as soon as another followed it
      const made=sources.map((s,i)=>JSON.stringify([s.at,s.sample,when[i],stood(s.sample),Math.round(talkedThen(v,when[i])*1e3)])),fade=sources.map(s=>JSON.stringify([s.age,s.hands])),here=sources.every(s=>s.sample.stood)?'':JSON.stringify([h.position.toArray(),v.cur.yaw,v.cur.p]);
      const key=(i:number)=>here+made[i]+made.slice(i+1).map((m,k)=>fade[i+1+k]+m).join();
      // for each hand the newest of the moments from the `i`th on that gave it up, `age` s after that one; undefined: a pose is unknown
      const from=(i:number,age:number):HeldArmOrigin['drawn']=>{
        const out:NonNullable<HeldArmOrigin['drawn']>[number][]=[];
        for(const hand of SIDES){
          const n=sources.findIndex((s,k)=>k>=i&&s.hands.includes(hand)),since=n<0?HELD_ARM_EASE:age+sources[i].at-sources[n].at;if(since>=HELD_ARM_EASE)continue;
          const origin=pose(n);if(!origin)return undefined;out.push({hand,age:since,...(raisedIn(sources[n].sample)===hand?{raised:true}:{}),origin});
        }
        return out;
      };
      const pose=(i:number):DrawnOrigin|undefined=>{
        const kept=cache.get(key(i));if(kept)return kept;
        const source=sources[i],prior=sources[i+1],drawn=prior&&from(i+1,prior.age);if(prior&&!drawn)return undefined;
        // #8653: its own evaluator for each predecessor: one that had just drawn the predecessor before it draws this one
        // with what it remembers of that, so a pose worked out from a kept one differed from the same pose worked out whole
        const evaluator=this.source(); evaluator.around = this.around;evaluator.templates=[v.rig.template];
        // A historical probe returns metadata on a non-rendered empty object, never a second visible held mesh.
        evaluator.setHeldPictureFactory(entry=>this.heldPictureFactory?.(entry,'probe')??null);
        try {
          // Missing exact historical contact geometry is unknown, never a legacy-prop origin.
          for(const projection of heldProjections(source.sample.heldEntries,source.sample.nativeHands)){
            const probe=this.heldPictureFactory?.(projection.entry,'probe');if(!probe)return undefined;probe.dispose();
          }
          const sample={...source.sample,id:h.name,...stood(source.sample),heldArmKnown:true,
            heldArmOrigin:drawn?{at:prior.at,age:prior.age,hands:[...new Set(sources.slice(i+1).flatMap(s=>s.hands))],sample:prior.sample,drawn,history:sources.slice(i+2).map(({at,...s})=>({...s,offset:prior.at-at})),context:c.context}:undefined};
          if(sample.bodyModel)evaluator.setBodyTemplates(new Map([[sample.bodyModel,v.rig.template]]));
          evaluator.setFrame([sample],when[i]);talkAs(evaluator.views.get(h.name),v,when[i]);evaluator.render(1);
          const old=evaluator.bodyObject(h.name);if(!old)return undefined;
          const origin=drawnOrigin(old,old,new THREE.Vector3(...v.cur.p),new THREE.Quaternion().setFromAxisAngle(UP,-v.cur.yaw));
          if(!sourcePose){if(cache.size>=32)cache.delete(cache.keys().next().value!);cache.set(key(i),origin);}
          return origin;
        }finally{evaluator.clear();}
      };
      arms=from(0,c.age);
    }
    for(const {hand,age,raised,origin} of arms??[]){
      const arm=v.arms.find((_,i)=>armSide(v,i)===hand);if(!arm)continue;
      const selected=new Set<THREE.Object3D>([arm.hand,...arm.fingers,...arm.thumb]);arm.upper.traverse(o=>selected.add(o));
      const weight=come[hand]=smooth(age/HELD_ARM_EASE);
      joints.forEach((bone,i)=>{if(selected.has(bone)){bone.position.lerpVectors(origin.bones[i].p,bone.position,weight);const way=raised&&byHanging(v,arm,bone,origin.bones[i].q,bone.quaternion,weight);if(way)bone.quaternion.copy(way);else bone.quaternion.slerp(origin.bones[i].q,1-weight);}});
    }
    h.updateMatrixWorld(true);return come;
  }

  private blendClipOrigin(v: View, c: ClipOrigin, time: number, sourcePose: boolean, fade = CLIP_FADE, free = false, meetings: readonly (THREE.Vector3 | undefined)[] = [], aboveLegs = false, alone = -1) {
    const h=v.rig.holder, root=new THREE.Vector3(...v.cur.p), nativeQ=new THREE.Quaternion().setFromAxisAngle(UP,-v.cur.yaw);
    const localPalm=(arm:Arm)=>palm(arm,V()).sub(root).applyQuaternion(nativeQ.clone().invert());
    const palms=v.seatSample?undefined:v.arms.map(localPalm);
    const joints=poseBones(v.rig.model);
    const target={bones:joints.map(o=>({p:o.position.clone(),q:o.quaternion.clone()})),p:h.position.clone(),q:h.quaternion.clone()};
    if(v.clipContext!==c.context){v.clipOrigins?.clear();v.clipContext=c.context;}
    const cache=v.clipOrigins??=new Map();let origin=c.drawn;
    if(!origin){
      const boundary=time-c.age, sources=[{offset:0,age:c.age,sample:c.sample},...c.history??[]];
      if(sources.some(source=>source.sample.bodyModel&&this.bodyTemplates.get(source.sample.bodyModel)!==v.rig.template))return;
      const key=(i:number)=>JSON.stringify([boundary-sources[i].offset,sources[i].sample,...(aboveLegs?['above']:[v.cur.p,v.cur.yaw])],(name,value)=>aboveLegs&&(name==='p'||name==='yaw')?undefined:typeof value==='number'?Math.round(value*1e6)/1e6:value);
      // A cached collapsed prefix is a complete fixed-size pose, including every earlier contribution.
      // Warm playback evaluates only new boundaries; a cold seek folds the retained chain once, without recursion.
      let start=sources.length-1;
      for(let i=0;i<sources.length;i++){const found=cache.get(key(i));if(found&&(!v.seatSample||found.feet)){origin=found;start=i-1;break;}}
      if(start>=0){
        const evaluator=this.source(); evaluator.around = this.around;evaluator.setTemplates([v.rig.template]);
        evaluator.setHeldPictureFactory(entry=>this.heldPictureFactory?.(entry,'probe')??null);
        try {
          for(let i=start;i>=0;i--){
            const source=sources[i],prior=sources[i+1];
            const sample={...source.sample,...handsAlong(source.sample,v.cur.p,v.cur.yaw),id:h.name,p:[...v.cur.p] as [number,number,number],yaw:v.cur.yaw,
              ...(origin&&prior?{clipOrigin:{age:prior.age,sample:prior.sample,drawn:origin}}:{})};
            if(sample.bodyModel)evaluator.setBodyTemplates(new Map([[sample.bodyModel,v.rig.template]]));
            evaluator.setFrame([sample],boundary-source.offset);talkAs(evaluator.views.get(h.name),v,boundary-source.offset);
            if(v.seatSample&&(v.cur.hands.left||v.cur.hands.right||v.formPress?.length))evaluator.pose(evaluator.views.get(h.name)!,1, true);else evaluator.render(1);
            const old=evaluator.bodyObject(h.name)!;origin=drawnOrigin(old,old,root,nativeQ);
            if(v.seatSample){const view=evaluator.views.get(h.name)!;origin.feet=seatFootOffsets(view);origin.arms=view.ownerArmBase;}
            else origin.palms=evaluator.views.get(h.name)!.arms.map(localPalm);
            if(!sourcePose){if(cache.size>=32)cache.delete(cache.keys().next().value!);cache.set(key(i),origin);}
          }
        } finally {evaluator.clear();}
      }
    }
    if(!origin)return;
    // a hand that waves, or that is above its shoulder
    const k=smooth(c.age/fade), isUp=(i:number)=>free&&(alone<0||i===alone)&&(armSide(v,i)===raisedIn(c.sample)||!!origin?.palms&&!!v.dims&&origin.palms[i].y>v.dims.pivotH+v.dims.sh.up-.1);
    if(v.seatSample)blendSeatDrawn(v,joints,target,origin,k,root,nativeQ);else{
      if(aboveLegs){const above=new Set<THREE.Object3D>(),{bones}=origin;(alone<0?v.spine?.abdomen:v.arms[alone].upper)?.traverse(o=>above.add(o));joints.forEach((o,i)=>{if(above.has(o)){o.position.lerpVectors(bones[i].p,target.bones[i].p,k);o.quaternion.slerpQuaternions(bones[i].q,target.bones[i].q,k);}});h.updateMatrixWorld(true);}
      else blendDrawn(h,joints,target,origin,k,root,nativeQ);
      for(const [i,up] of v.arms.entries()){if(!isUp(i))continue;const from=origin.bones;joints.forEach((o,n)=>{const way=byHanging(v,up,o,from[n].q,target.bones[n].q,k);if(way)o.quaternion.copy(way);});h.updateMatrixWorld(true);}
      // Bone slerp can bow a free hand into nearby scenery even when both endpoint poses clear it.
      // Keep the immutable palm chord; the existing fixed-length solver retains its bend/reach policy.
      if(palms&&origin.palms?.length===v.arms.length)v.arms.forEach((arm,i)=>{
        if(alone>=0&&i!==alone)return;
        if(isUp(i)&&meetings[i])palms[i].lerp(meetings[i]!.clone().sub(root).applyQuaternion(nativeQ.clone().invert()),1-k); // (straight to where two hands meet, not down first)
        const toLocal=nativeQ.clone().invert(), shoulder=arm.upper.getWorldPosition(V()).sub(root).applyQuaternion(toLocal);
        const goal=palmWay(origin.palms![i],palms[i],shoulder,V().set(0,0,armSide(v,i)==='left'?-1:1),armLen(arm),k).applyQuaternion(nativeQ).add(root);
        if(goal.distanceToSquared(palm(arm,V()))<1e-8)return;
        const pole=arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V()));
        armTo(arm,goal,1,BODY_MODEL.maxExtension,h,pole);
      });
    }
  }

  private blendPostureOrigin(v: View, pc: PostureChange, time: number, alpha: number, sourcePose: boolean, phase: number) {
    const delta=pc.age-phase+1e-6;
    const boundary = time - delta, h = v.rig.holder;
    const shifted = (c: PostureChange): PostureChange => ({...c,age:c.age-delta,...(c.before?{before:shifted(c.before)}:{})});
    const before = phase ? shifted(pc) : pc.before ? shifted(pc.before) : undefined;
    // #11429: at the end of a phase the body did what it does now, or what it did before that if this began later: getting up and a few steps away, then standing
    const earlier=phase>0&&v.since!==undefined&&v.since<delta&&v.prevAct!==undefined, own=phase>0&&!earlier&&v.since!==undefined&&v.since<pc.age-1e-3;
    const from = earlier ? v.prevAct! : phase ? v.activity : pc.from, fromBase=earlier?v.prevBase:phase?v.base:pc.fromBase;
    const nativeQ = new THREE.Quaternion().setFromAxisAngle(UP, -v.cur.yaw);
    const key = JSON.stringify([Math.round(boundary*1e6),pc.from,pc.fromBase,pc.fromAge,before,v.cur.p,v.cur.yaw,pc.fromWalk??null,phase],(_k,value)=>typeof value==='number'?Math.round(value*1e6)/1e6:value);
    const cache = v.postureOrigins ??= new Map();
    let origin = cache.get(key);
    const joints=poseBones(v.rig.model);
    const target = {tops:topsOf(h,joints,new THREE.Vector3(...v.cur.p),nativeQ),bones:joints.map(o=>({p:o.position.clone(),q:o.quaternion.clone()})),p:h.position.clone(),q:h.quaternion.clone()};
    const root = new THREE.Vector3(...v.cur.p);
    if (!origin) {
      const age = earlier ? v.prevDuration===undefined?undefined:Math.max(0,v.prevDuration+v.since!-delta) : phase ? v.since===undefined?undefined:v.since-delta : pc.fromAge===undefined?undefined:Math.max(0,pc.fromAge-1e-6);
      const snap = {...v.cur,...(!phase?GAIT_ACTS.has(from)&&pc.fromWalk?{walkW:pc.fromWalk.weight,walkT:((pc.fromWalk.distance/v.rig.template.walkSpeed)%v.rig.walk.getClip().duration+v.rig.walk.getClip().duration)%v.rig.walk.getClip().duration}:{walkW:0,walkT:0}:{}),expressionT:boundary,idleT:(boundary+(h.name.length*.37)%1)%v.rig.idle.getClip().duration};
      // A separate skeleton AND mixer keep source evaluation out of the displayed rig's property-binding cache.
      // This private evaluator is never attached to the world and never loads appearances, props or network assets.
      const evaluator = this.source(); evaluator.around = this.around;evaluator.templates=[v.rig.template];
      const old=evaluator.make(h.name,snap,from,undefined,undefined,true);
      Object.assign(old,{prev:snap,cur:snap,activity:from,onBeat:v.onBeat,base:fromBase??from,since:age,prevAct:own?v.prevAct:before?.from,prevBase:own?v.prevBase:before?.fromBase,prevDuration:own?v.prevDuration:before?.fromAge,postureChange:before,bench:v.bench,moveHand:from===v.prevAct?v.prevMoveHand:undefined,gestureHand:from===v.prevAct?v.prevMoveHand:undefined,
        restAge:REST_ACTS.has(from)?age:undefined,restFrom:REST_ACTS.has(from)&&age!==undefined?boundary-age:undefined});
      try {
        evaluator.pose(old,1, true);
        origin=drawnOrigin(old.rig.model,old.rig.holder,root,nativeQ);origin.tops=topsOf(old.rig.holder,poseBones(old.rig.model),root,nativeQ);
      } finally { evaluator.clear(); }
      // Cache only values derived from immutable boundaries. Eviction changes cost, never the evaluated pose.
      if(!sourcePose){if(cache.size>=32)cache.delete(cache.keys().next().value!);cache.set(key,origin!);}
    }
    const k=smooth((pc.age-phase)/ACT_BLEND);
    blendDrawn(h,joints,target,origin!,k,root,nativeQ);
  }

  /** #11264: into a raised place and out of it over its edge: from standing beside it the body sits down there, facing off it with the feet
   *  where they stood, and lays itself back as its legs come up; getting up is the same backwards. */
  private overTheEdge(v: View, g: LayGlide, time: number, sourcePose: boolean) {
    const h = v.rig.holder, joints = poseBones(v.rig.model), pc = v.postureChange!, hipOf = (view: View) => view.spine?.body.getWorldPosition(V()) ?? view.rig.holder.position.clone();
    const taken = (view: View): Laid => { view.rig.holder.updateMatrixWorld(true); return { bones: poseBones(view.rig.model).map((o) => ({ p: o.position.clone(), q: o.quaternion.clone() })), p: view.rig.holder.position.clone(), q: view.rig.holder.quaternion.clone(), hip: hipOf(view) }; };
    const dx = g.by[0] - g.place.p[0], dz = g.by[2] - g.place.p[2], off = Math.hypot(dx, dz), over = g.edge ? inside : undefined, key = over ? g.key + 'over' : g.key;
    let ends = v.layEnds?.key === key ? v.layEnds.ends : null;
    if (!ends) {
      const k = off > 1e-3 ? Math.max(0, off - LAY_FEET) / off : 0;
      const drawn = (f: Omit<SampledHuman, 'id'>, age: number) => {
        const evaluator = this.source(); evaluator.setTemplates([v.rig.template]);
        try { evaluator.setFrame([{ id: h.name, ...f } as SampledHuman], time - g.age - age); const old = evaluator.views.get(h.name)!; evaluator.pose(old, 1, true); return taken(old); } finally { evaluator.clear(); }
      };
      // who faces the place turns half round to sit: the way round that they lie down in, always, so by a hair less than half
      const out = Math.atan2(dz, dx), side = LAY_SIDE * Math.sign(Math.sin(g.lies - out));
      const lying = g.kind === 'rise' || g.back !== undefined, was = GAIT_ACTS.has(pc.from) || g.hold && !lying ? 'idle' : pc.from, from = lying ? g.place : g.stand;
      // an edge higher than their knees is sat on with the feet off the ground, not with the thighs down through it
      const [perch, hop] = over ? over.perchOn(g.edge!, v.legs, v.ankle) : [g.up, 0];
      ends = [drawn({ p: [...from.p], yaw: from.yaw, walk: 0, activity: was, baseActivity: pc.fromBase, ...(lying ? { seatHeight: g.up, layIn: g.within } : g.hold ? { holdLine: g.hold.line, holdTime: g.hold.at } : {}) } as unknown as SampledHuman, 0),
        drawn({ p: [g.place.p[0] + dx * k, g.stand.p[1], g.place.p[2] + dz * k], yaw: out + side, walk: 0, activity: 'sit', baseActivity: 'sit', seatHeight: perch } as unknown as SampledHuman, 0),
        ...(g.back !== undefined ? [drawn({ p: [...g.stand.p], yaw: g.stand.yaw, walk: 0, activity: 'idle', baseActivity: 'idle' } as unknown as SampledHuman, 0)] : [])];
      ends[1].p.y += hop; ends[1].hip.y += hop;
      if (!sourcePose) v.layEnds = { key, ends };
    }
    // `up`: 0 standing beside it, 1 sitting on its edge, 2 lying; what is drawn now is the end the body goes to
    const live = taken(v), going = over ?? PLAIN, up = stageOf(going, g.kind, g.age);
    if (g.back === undefined && (g.kind === 'lie' ? up >= 2 : up <= 0)) return;
    const swings = up > 1, q = swings ? Math.min(1, up - 1) : up, undone = g.back === undefined ? 1 : smooth(g.back);
    // given up: from where it stood as it began to where the world has it now
    const stand = g.kind === 'rise' ? live : g.back === undefined ? ends[0] : { bones: live.bones.map((o, i) => ({ p: ends[2].bones[i].p.clone().lerp(o.p, undone), q: ends[2].bones[i].q.clone().slerp(o.q, undone) })), p: ends[2].p.clone().lerp(live.p, undone), q: ends[2].q.clone().slerp(ends[1].q, undone).slerp(live.q, undone), hip: ends[2].hip.clone().lerp(live.hip, undone).setY(ends[2].hip.y + (live.hip.y - ends[2].hip.y) * undone ** 4) };
    const lie = g.kind === 'lie' && g.back === undefined ? live : ends[0], [a, b] = swings ? [ends[1], lie] : [stand, ends[1]];
    // the knees are straight before the legs come in over the edge, and bend once they are out again; the hips stay bent until they are in
    // #11741: over an edge that stands above the place they turn on it with their legs over it, and only then come down inside
    const way = going.course(q, swings, g.up, g.edge), { u, knee = u, hip = u, turn = u, up: lift = 0 } = way;
    const pace = new Map<THREE.Object3D, number>(v.legs.flatMap((leg) => [[leg.lower, knee], [leg.upper, hip]]));
    joints.forEach((o, i) => { const k = pace.get(o) ?? u; o.position.lerpVectors(a.bones[i].p, b.bones[i].p, k); o.quaternion.slerpQuaternions(a.bones[i].q, b.bones[i].q, k); });
    h.quaternion.slerpQuaternions(a.q, b.q, turn); h.position.lerpVectors(a.p, b.p, u); h.updateMatrixWorld(true);
    h.position.add(a.hip.clone().lerp(b.hip, u).sub(hipOf(v))); h.position.y += lift; h.updateMatrixWorld(true);
    v.legs.forEach((leg, i) => place(leg.foot, leg.lower.localToWorld(v.ankle[i].clone()))); h.updateMatrixWorld(true);
    over?.overIt(v, g, way, skinOf);
    // hips and feet each go straight, so the bent legs between would reach into the ground: the body goes over it instead
    const low = g.stand.p[1] - Math.min(...v.legs.map((leg) => lowestY(v.surf.foot.get(leg.side))));
    if (low > 0 && !g.high) { h.position.y += low; h.updateMatrixWorld(true); }
  }

  /**
   * #6871: the feet through a recorded sit's or rise's glide. The world glides the body between its stand point and its
   * seat; drawn as the clip has them, the feet rode that glide (277 mm, 295 mm) and swapped in a standing stance at the
   * sit's start. Here each foot holds where the body had it at the glide's start, takes one lifted step to where it is
   * at the glide's end, and holds there (the left foot first, the right overlapping it), then hands back to the clip
   * over ACT_BLEND. Both ends are the body as the page draws it then, at the world's point and heading there (a sit's
   * start: as drawn the moment before it), evaluated off screen once per move. The body stays on the world's track: only the legs reach for the feet (a listed stand-in:
   * the world records no foot contacts for a sit or a rise).
   */
  private plantSeatFeet(v: View, time: number, sourcePose: boolean) {
    const g = v.seatGlide!, h = v.rig.holder;
    const ends = v.seatFeet?.get(g.key) ?? this.seatFeetOf(v, g, time, sourcePose);
    if (!ends) return;
    // eased in over the glide's first tenth (a foot still swinging from the walk slows, not stops), out over ACT_BLEND
    const w = g.after > 0 ? 1 - smooth(g.after / ACT_BLEND) : g.kind === 'sit' ? smooth(Math.min(1, g.u / 0.1)) : 1;
    if (w <= 0) return;
    h.updateMatrixWorld(true);
    v.legs.forEach((leg, i) => {
      // the step's own phase; the foot leaves the ground before it moves along and is down again before it stops
      const q = Math.max(0, Math.min(1, (g.u - (i === 0 ? 0 : SEAT_STEP_LAG)) / (1 - SEAT_STEP_LAG)));
      const k = smooth(Math.max(0, Math.min(1, (q - SEAT_STEP_RISE) / (1 - 2 * SEAT_STEP_RISE))));
      const goal = ends[0][i].clone().lerp(ends[1][i], k).addScaledVector(UP, SEAT_STEP_LIFT * Math.sin(Math.PI * q));
      const ankle = leg.foot.getWorldPosition(V()), hip = leg.upper.getWorldPosition(V()), knee = leg.lower.getWorldPosition(V());
      const pole = knee.sub(hip.add(ankle).multiplyScalar(.5));
      if (pole.lengthSq() < 1e-8) pole.copy(_fwd).addScaledVector(UP, .35);
      legTo(leg, v.ankle[i], ankle.lerp(goal, w), pole, .999, leg.foot.getWorldQuaternion(new THREE.Quaternion()));
      h.updateMatrixWorld(true);
    });
  }

  /** The feet (world) at a glide's start and end (plantSeatFeet), drawn off screen; kept per move unless a source pose. */
  private seatFeetOf(v: View, g: SeatGlide, time: number, sourcePose: boolean): THREE.Vector3[][] | null {
    const h = v.rig.holder, f = v.seatSample, pc = f?.postureChange;
    if (!f || !pc) return null;
    const shift = (c: PostureChange, dt: number): PostureChange => ({ ...c, age: c.age - dt, ...(c.before ? { before: shift(c.before, dt) } : {}) });
    // the body as the page draws it `age` after the change, at the world's point there (no glide: no planting in it)
    const at = (age: number, place: SeatGlide['from']): [SampledHuman, number] => {
      const dt = pc.age - age;
      return [{ ...f, seatGlide: undefined, p: [...place.p], yaw: place.yaw, postureChange: shift(pc, dt), ...(f.activityAge !== undefined ? { activityAge: f.activityAge - dt } : {}) }, time - dt];
    };
    const first: [SampledHuman, number] | undefined = g.kind === 'sit' ? g.startSample && [{ ...g.startSample, id: h.name, p: [...g.from.p], yaw: g.from.yaw }, time - pc.age] : at(g.ages[0], g.from);
    if (!first) return null;
    const feet = ([s, t]: [SampledHuman, number]) => {
      const evaluator = this.source(); evaluator.around = this.around; evaluator.setTemplates([v.rig.template]);
      if (s.bodyModel) evaluator.setBodyTemplates(new Map([[s.bodyModel, v.rig.template]]));
      try {
        evaluator.setFrame([s], t - 1e-6);
        const e = evaluator.views.get(h.name)!; evaluator.pose(e, 1, true); e.rig.holder.updateMatrixWorld(true);
        return e.legs.map(l => l.foot.getWorldPosition(V()).clone());
      } finally { evaluator.clear(); }
    };
    const ends = [feet(first), feet(at(g.ages[1], g.to))];
    if (!sourcePose) { const m = v.seatFeet ??= new Map(); if (m.size >= 8) m.delete(m.keys().next().value!); m.set(g.key, ends); }
    return ends;
  }

  /** Seat phase endpoints and activity interruptions share immutable recorded origins. */
  private blendSeat(v: View, time: number, sourcePose: boolean, fade = CLIP_FADE): number {
    const sample = v.seatSample!, pc = sample.postureChange, plan = v.seatPlan;
    const endpoint = plan && pc && pc.age >= plan.end && pc.age - plan.end < ACT_BLEND ? plan.end : undefined;
    const initial = pc && pc.age < ACT_BLEND && plan ? 0 : undefined;
    const phase = endpoint ?? initial;
    let origin: SampledHuman | undefined, age: number;
    const shift = (p: PostureChange, dt: number): PostureChange => ({ ...p, age: p.age - dt, ...(p.before ? { before: shift(p.before, dt) } : {}) });
    if (phase !== undefined && sample.seatOrigin?.phase === phase && sample.seatOrigin.sample) {
      origin = sample.seatOrigin.sample; age = pc!.age - phase!;
    } else if (phase === 0 && sample.clipOrigin && Math.abs(sample.clipOrigin.age - pc!.age) < 1e-5) {
      this.blendClipOrigin(v, sample.clipOrigin, time, sourcePose);
      v.legs.forEach((_, i) => fitSeatedFoot(v, i, 1, true)); return smooth(sample.clipOrigin.age / CLIP_FADE);
    }
    else if (phase !== undefined && pc) {
      age = pc.age - phase;
      const delta = age + 1e-6;
      origin = phase > 0 ? { ...sample, activityAge: sample.activityAge === undefined ? undefined : Math.max(0, sample.activityAge - delta), postureChange: shift(pc, delta), clipOrigin: sample.clipOrigin && sample.clipOrigin.age >= delta ? { ...sample.clipOrigin, age: sample.clipOrigin.age - delta } : undefined }
        : { ...sample, activity: pc.from, baseActivity: pc.fromBase, activityAge: sample.activity === pc.from && sample.activityAge !== undefined ? Math.max(0, sample.activityAge - delta) : pc.fromAge, postureChange: pc.before ? shift(pc.before, delta) : undefined, clipOrigin: undefined,
          ...(sample.seatOrigin ? { seatHeight: sample.seatOrigin.height } : {}) };
    } else if (sample.clipOrigin && sample.clipOrigin.age < fade && postureKind(sample.activity ?? 'idle', sample.baseActivity) === postureKind(sample.clipOrigin.sample.activity ?? 'idle', sample.clipOrigin.sample.baseActivity)) {
      this.blendClipOrigin(v, sample.clipOrigin, time, sourcePose, fade);
      v.legs.forEach((_, i) => fitSeatedFoot(v, i, 1, true)); return smooth(sample.clipOrigin.age / fade);
    } else return 1;
    if(origin.bodyModel&&this.bodyTemplates.get(origin.bodyModel)!==v.rig.template)return 1;
    const h = v.rig.holder, root = new THREE.Vector3(...v.cur.p), nativeQ = new THREE.Quaternion().setFromAxisAngle(UP, -v.cur.yaw), joints = poseBones(v.rig.model);
    const target = { bones: joints.map(o => ({ p: o.position.clone(), q: o.quaternion.clone() })), p: h.position.clone(), q: h.quaternion.clone() };
    const key = JSON.stringify([time - age!, origin, v.cur.p, v.cur.yaw], (_key, value) => typeof value === 'number' ? Math.round(value * 1e6) / 1e6 : value);
    const cache = v.seatOrigins ??= new Map();
    let drawn = cache.get(key);
    if (!drawn) {
      const evaluator = this.source(); evaluator.around = this.around; evaluator.setTemplates([v.rig.template]);
      evaluator.setHeldPictureFactory(entry=>this.heldPictureFactory?.(entry,'probe')??null);
      if(origin.bodyModel)evaluator.setBodyTemplates(new Map([[origin.bodyModel,v.rig.template]]));
      try {
        evaluator.setFrame([{ ...origin, id: h.name, p: [...v.cur.p], yaw: v.cur.yaw }], time - age! - 1e-6);
        const old = evaluator.views.get(h.name)!; talkAs(old, v, time - age!); evaluator.pose(old, 1, true);
        drawn = drawnOrigin(old.rig.model, old.rig.holder, root, nativeQ); drawn.feet = seatFootOffsets(old); drawn.arms = old.ownerArmBase;
      } finally { evaluator.clear(); }
      if (!sourcePose) { if (cache.size >= 32) cache.delete(cache.keys().next().value!); cache.set(key, drawn); }
    }
    let share = smooth(age! / ACT_BLEND);
    blendSeatDrawn(v, joints, target, drawn, share, root, nativeQ);
    // A newer gesture can interrupt a still-blending seat endpoint. Its origin is
    // the whole attained endpoint blend, not just the outgoing chair clip.
    if (phase !== undefined && sample.clipOrigin && sample.clipOrigin.age < CLIP_FADE && pc!.age - sample.clipOrigin.age > phase + 1e-5) { this.blendClipOrigin(v, sample.clipOrigin, time, sourcePose); share *= smooth(sample.clipOrigin.age / CLIP_FADE); }
    // Bone interpolation must not bury a shoe cuff; never lower an already fitted origin twice.
    v.legs.forEach((_, i) => fitSeatedFoot(v, i, 1, true));
    return share;
  }

  /**
   * Library clips for this frame (clip-library.ts): the current activity's clip and, during the first CLIP_FADE seconds
   * of an activity, the previous one's, each with its clip time. Never on a frame, a grip or with engine hand points
   * for a standing clip (those poses stay the engine's).
   */
  private libraryPlan(v: View, b: Snap, t: number): LibPlan {
    const out: LibPlan = { cur: null, prev: null, fade: 1, still: false, water: false };
    if (v.on || v.frame || !this.templates.length) return out;
    const engineHands = !!(b.hands.left || b.hands.right);
    const sh = v.shore, buoyant = sh?.mode === 'buoyant';
    const water = !engineHands && sh && buoyant ? (v.activity === 'swim' ? 'swim' as const : v.activity === 'tread' ? 'tread' as const : undefined) : undefined;
    const phaseOf = (activity: string) => v.onBeat === activity ? WORLD_BEAT : v.partner && v.partner < v.rig.holder.name ? v.partner : v.rig.holder.name, phaseId = phaseOf(v.activity);
    const one = (pick: LibraryPick | null, since: number | undefined, phase?: number, id = phaseId, hand?: 'left' | 'right'): LibOne | null => {
      if (!pick || (engineHands && pick.body !== 'seat' && pick.body !== 'ground-seat')) return null;
      const drawn = (clip: string) => { const act = libAction(v.rig, clip); return act && { act, clip, time: clipTime(pick, act.getClip().duration, t, id, since, phase) }; };
      // #10451: a clip made with both arms is drawn as far as both hands are free, and another one of the same for the rest
      // #10503: and one made with one arm by the hand the world recorded
      const named = pickClip(pick, v.rig.holder.name), arm = hand && armOf(v.rig.template, named), own = arm && arm !== hand ? named + MIRRORED : named, both = BOTH_ARMS.has(own) ? bothHandsFree(v) : 1, one = drawn(own);
      const other = both < 1 ? drawn(pick.alt?.find((c) => !BOTH_ARMS.has(c)) ?? own) : null;
      return one && { pick, ...one, ...(other ? { other: { ...other, share: 1 - both } } : {}) };
    };
    // posture-transition.ts: a change of posture with no phase of its own in the record is drawn over the next second;
    // getting up from the back or lying down on it is LayToIdle by phase in place of the activity's own frame
    const pc = v.postureChange;
    const pn = pc && !v.layGlide && !engineHands && !water ? postureNow(pc, v.activity, v.base, { time: t, id: phaseId }) : null;
    out.posture = pn?.activity ? null : pn; // a seat's own phase is drawn as that activity (setFrame)
    const rise = out.posture?.rise;
    if (rise !== undefined && (out.cur = one({ clip: 'LayToIdle', mode: 'phase', body: 'lie' }, undefined, rise))) { out.rise = rise; out.still = true; return out; }
    const ctx = (activity: string, base: string, ground: boolean, speaking: boolean) => ({ activity, base, ground, seated: SEATED.has(base) && !ground, speaking, speed: v.speed, partner: !!v.partner });
    const now = (speaking: boolean) => libraryPick({ ...ctx(v.activity, v.base, !!v.groundSeat, speaking), ...(water ? { water } : {}) });
    // #11275: who walks off from the ground gets up first (its walk goes on under it meanwhile), and its legs go over to the walk at the end of that; one who
    // sits there already has sitting down behind it as it falls asleep
    const was = v.prevAct ?? '', ran = v.prevDuration, sat = onGround(was, v.prevBase), halfDown = (was === GETS_DOWN || was === LIES_DOWN || was === ASLEEP) && ran !== undefined && ran < ASLEEP_DOWN;
    const offGround = GAIT_ACTS.has(v.activity) && (sat || ONCE_DOWN.has(was)), upFirst = offGround && !halfDown && was !== GETS_UP && was !== LIES_UP, rises = was === LIES ? LAY_AND_OFF : UP_AND_OFF, turns = sat && onGround(v.activity, v.base) && (was === LIES) !== (v.activity === LIES);
    const fades = turns ? SITS_TO_LIES : !offGround ? CLIP_FADE : upFirst ? rises.fit! : CLIP_FADE + (halfDown ? ran / BACK_UP : Math.max(0, ASLEEP_UP - (ran ?? ASLEEP_UP)));
    // #11290: lying down, lying there and getting up are one clip, which goes on from where it was: nothing fades
    const goesOn = LAYS.has(was) && LAYS.has(v.activity), gone = !goesOn || was === LIES || ran === undefined ? 0 : v.activity === LIES_UP ? ASLEEP_UP * Math.max(0, 1 - ran / ASLEEP_DOWN) : v.activity === LIES_DOWN ? ASLEEP_DOWN * Math.max(0, 1 - ran / ASLEEP_UP) : 0;
    const into = v.into ?? v.since, changing = !goesOn && !liesOver(v) && into !== undefined && into < fades && v.prevAct !== undefined && v.prevAct !== v.activity;
    const before = (speaking: boolean) => changing ? libraryPick(ctx(v.prevAct!, v.prevBase ?? 'idle', onGround(v.prevAct!, v.prevBase), speaking)) : null;
    if (changing) out.fade = turns ? smooth(into! / fades) : smooth((into! - fades) / CLIP_FADE + 1);
    if (offGround) { out.fromGround = true; if (changing) out.up = out.fade; }
    // #9659: speech comes and goes over CLIP_FADE, as an activity does: the talking clip has its own share, and what the body
    // does in silence has the rest. With speech all on, or none, the plan is the clip's own or the silent one.
    const level = talkingAt(v, t), talks = (pick: (speaking: boolean) => LibraryPick | null) => { const a = pick(true), b = pick(false); return a && a.clip !== b?.clip ? a : null; };
    const talkNow = level > 0 ? talks(now) : null, talkBefore = level > 0 ? talks(before) : null, f = changing ? out.fade : 1;
    // #9684: what the body did before this may itself have begun in this fade, after something without the talking clip: that had come so far
    const back = v.prevDuration !== undefined && v.prevDuration < CLIP_FADE ? smooth(v.prevDuration / CLIP_FADE) : 1;
    const share = level * ((talkNow ? f : 0) + (talkBefore ? (1 - f) * back : 0)), all = share >= 1 - 1e-6;
    out.cur = one(now(all), v.activity === ASLEEP && sat ? Infinity : v.since === undefined ? undefined : v.since + gone, undefined, undefined, v.moveHand);
    if (changing) out.prev = one(upFirst ? rises : before(all), upFirst ? into : ran === undefined ? undefined : offGround && halfDown ? Math.max(0, ran - into! * BACK_UP) : ran + into!, undefined, phaseOf(v.prevAct!), v.prevMoveHand); // (#9684: a move left half way fades from there, not from its last picture)
    if (out.prev?.pick.body === 'stand' && CLIP_BODY.has(v.prevAct!) && v.prevDrawn !== undefined && v.prevDrawn < CLIP_FADE) out.came = smooth(v.prevDrawn / CLIP_FADE);
    out.prevTalks = all && !!out.prev && !!talkBefore && !talkNow;
    const talk = share > 1e-6 && !all ? one(talkNow ?? talkBefore, undefined) : null;
    if (talk) out.talk = { ...talk, share, cur: f * (talkNow ? 1 - level : 1), prev: (1 - f) * (talkBefore ? 1 - level * back : 1) };
    const body = out.cur?.pick.body;
    const movingFloorExit=!!pn&&!!pc&&GAIT_ACTS.has(v.activity)&&['back','front'].includes(postureKind(pc.from,pc.fromBase));
    out.still = body === 'lie' || body === 'swim' || body === 'tread' || movingFloorExit&&!!(pn.flat||pn.tilt);
    out.water = body === 'swim' || body === 'tread';
    return out;
  }

  /**
   * Place the library clip's body (after the mixer): a sitting clip lowered / raised so the pelvis rests on this seat (its
   * feet stay on the floor by leg IK, or dangle from a high seat); LayToIdle laid along the heading with the hips over
   * the body point and the back resting on the ground; swimming / treading with the body at the water surface.
   * Returns whether a sitting clip owns the legs: from the `first` picture it fades in from, where it has no weight yet (#11662: the half-sit under it
   * showed in that one).
   */
  private libraryBody(v: View, lib: LibPlan, curW: number, prevW: number, talkW: number, yaw: number, first: boolean): boolean {
    const h = v.rig.holder, t = v.rig.template;
    if (!v.spine || v.legs.length < 2) return false;
    let seatW = 0, seatShift = 0, seatX = 0, seatZ = 0, supportW = 0;
    for (const [one, wgt] of [[lib.cur, curW], [lib.prev, prevW], [lib.talk ?? null, talkW]] as [LibOne | null, number][]) {
      if (!one || wgt <= 1e-4 && !(first && one === lib.cur)) continue;
      const body = one.pick.body;
      if (body === 'seat') {
        const d = one.act.getClip().duration, k = one.clip === 'Sitting_Enter' ? smooth(one.time / d) : one.clip === 'Sitting_Exit' ? 1 - smooth(one.time / d) : 1;
        const rest = clipProbe(t, 'Sitting_Idle_Loop', 0), seat = v.seat;
        if (rest) {
          seatShift += wgt * k * (seat + PELVIS * (v.rig.template.bodyScale ?? 1) - rest.hip.y); seatW += wgt;
          // The clip sits its pelvis behind its standing origin. The native seat
          // point owns the pelvis, not that old origin: otherwise the shins pass
          // through the plank's front. Translate the fitted seated layout,
          // including foot goals, rather than stretching legs or moving a seat.
          if (body === 'seat') {
            supportW += wgt * k;
            seatX -= wgt * k * (rest.hip.x * Math.cos(yaw) - rest.hip.z * Math.sin(yaw));
            seatZ -= wgt * k * (rest.hip.x * Math.sin(yaw) + rest.hip.z * Math.cos(yaw));
          }
        }
      } else if (body === 'lie' && one === lib.cur) {
        const p0 = clipProbe(t, 'LayToIdle', 0);
        if (!p0) continue;
        // rising (a posture change getting up from the back): keep the lying heading and hips-over-point
        // layout, easing to the plain stance by the end; lying down (posture-transition.ts) is the same, run backwards
        const frac = lib.rise ?? 0;
        const up = lib.rise !== undefined ? smooth((frac - 0.55) / 0.45) : 0;
        const phi = Math.atan2(p0.head.z - p0.hip.z, p0.head.x - p0.hip.x);
        // lie / nap: hips over the body point, head along −yaw (as the procedural layout)
        const turnBy = lerpAngle(Math.PI - phi, 0, up) * wgt, ly = yaw + turnBy;
        h.rotation.y = -ly;
        const c = Math.cos(ly), s = Math.sin(ly), k = (1 - up) * wgt;
        const ox = p0.hip.x * c - p0.hip.z * s, oz = p0.hip.x * s + p0.hip.z * c;
        h.position.x -= ox * k; h.position.z -= oz * k;
        const ec = Math.cos(yaw), es = Math.sin(yaw);
        const fit = lyingFloor(h.position.y, h.position.x + ox, h.position.z + oz, ec, es), bench = v.bench ?? 0, floor = fit.y + bench;
        const rest = smooth(1 - frac / 0.35) * wgt;
        // on a slope the body lies along the ground (as the procedural lying layout, WN3-3b)
        if (fit.k !== 0 && !bench && rest > 0) h.quaternion.premultiply(_tilt.setFromAxisAngle(_axis.set(-es, 0, ec), Math.atan(fit.k) * rest));
        h.updateMatrixWorld(true);
        // the back / head rest on the ground under each part of them
        let need = -Infinity;
        need = restNeed(v, 'lie', bench, floor);
        if (Number.isFinite(need) && rest > 0) { h.position.y += need * rest; h.updateMatrixWorld(true); if (bench && inside && v.layIn && v.spine) inside.intoPlace(v, headAndTrunk(v), skinOf, yaw, floor, rest, (v.since ?? Infinity) > HEAD_SETTLED); else { if (bench && bench < LOW_PLACE && v.spine) limbsOnMat(v, v.spine, floor, rest); if (bench) headOnBed(v, floor, rest); } }
      } else if ((body === 'swim' || body === 'tread') && one === lib.cur && v.shore) {
        const p0 = clipProbe(t, one.clip, 0), root = v.rig.model.getObjectByName('Root');
        if (!p0 || !root) continue;
        const sub = v.shore.submergedHeightMetres;
        const dy = (body === 'swim' ? Math.max(sub - 0.06 - p0.hip.y, sub + 0.02 - p0.head.y) : sub + 0.16 - p0.head.y) * wgt; // swim: back at the surface, head out
        h.updateMatrixWorld(true);
        place(root, root.getWorldPosition(V()).addScaledVector(UP, dy));
      }
    }
    if (seatW <= 1e-4 && !first) return false;
    // #6871: a seat clip owns the legs from its first weight, its layout eased in by that weight (seatShift, seatX/Z):
    // handing them over at half weight popped the hips 67 mm in one frame, the procedural half-sit (sitPose) under it
    v.seatShare = supportW;
    const seatOffset = V().set(seatX, seatShift, seatZ);
    if (seatedAlready(v, seatOffset, supportW)) return true;
    h.updateMatrixWorld(true);
    // feet first (Root children: they stay where the clip put them), then the pelvis onto the seat, then the legs to the feet
    const feet = v.legs.map((l) => ({ p: l.foot.getWorldPosition(V()), q: l.foot.getWorldQuaternion(new THREE.Quaternion()) }));
    place(v.spine.body, v.spine.body.getWorldPosition(V()).add(seatOffset));
    h.updateMatrixWorld(true);
    const floorY = h.position.y + (v.dims?.ankleH ?? 0.08);
    v.legs.forEach((l, i) => {
      const goal = feet[i].p.clone(); goal.x += seatX; goal.z += seatZ;
      goal.y = Math.max(goal.y, floorY);
      legTo(l, v.ankle[i], goal, V().copy(_fwd).addScaledVector(UP, 0.35), 0.995, feet[i].q);
      fitSeatedFoot(v, i, supportW);
    });
    seatedSo(v);
    return true;
  }

  private gaitOf(p: THREE.Vector3,v:View): { g: Gait; f: Flight } | null {
    for (const f of [...this.supplementalFlights,...this.flights]) {
      // Only the verified ordinary Walk/Idle/native-climb layer has this bound.
      const ordinary=!v.running&&(['idle','walk'].includes(v.activity)||v.activity.startsWith('climb'));
      if(f.supports&&!ordinary)continue;
      const envelope=f.supports&&v.stairContact&&ordinary?stairContactEnvelope(v.stairContact,-v.rig.holder.rotation.y,f.dir):undefined;
      const g = gaitAt(f, p.x, p.z, p.y,envelope);
      if (g && g.weight > 0) return { g, f };
    }
    return null;
  }

  /** Rendered palm centre of a person's hand after the last render (items in hand attach here). */
  palmOf(id: string, hand: 'left' | 'right', out: THREE.Vector3): boolean {
    const v = this.views.get(id);
    if (!v) return false;
    const i = v.arms.findIndex((_, k) => armSide(v, k) === hand);
    if (i < 0) return false;
    palm(v.arms[i], out);
    return true;
  }

  /** Rendered yaw (engine convention) and mouth point (≈ lips) of a person after the last render. */
  headOf(id: string, out: THREE.Vector3): number | null {
    const v = this.views.get(id);
    if (!v?.spine?.head) return null;
    v.spine.head.getWorldPosition(out);
    const yaw = -v.rig.holder.rotation.y;
    out.x += Math.cos(yaw) * 0.09;
    out.z += Math.sin(yaw) * 0.09;
    out.y += 0.02;
    return yaw;
  }

  /** Per-person pose readout of the last render (lab hook `bones()`). */
  /** Entry 26: the instrument a body plays now (from its take frame), for the sound layer. */
  instrumentOf(id: string): string | undefined { return this.views.get(id)?.instrument; }
  /** Seconds the depicted activity has run (the age the activity frames use); absent when it began before known history. */
  activityAgeOf(id: string): number | undefined { return this.views.get(id)?.since; }
  bones(id?: string) {
    const out: Record<string, Diag & { activity: string; base: string; ankleH: number; armLen: number; walkW: number; variety: number; template: string; body: Record<string, number>; armFit: { k: number; before: number }[]; on: string | null; goal: Posture; dims: Dims | null }> = {};
    for (const [k, v] of this.views) {
      if (id && k !== id) continue;
      if (!v.diag && !v.told) this.tell(k, v);
      v.diag ??= v.told?.();
      if (!v.diag) { // (nothing drawn yet)
        v.rig.holder.updateMatrixWorld(true);
        v.diag = diagOf(v, null, '', NEUTRAL, v.arms.map(() => null), null, null);
      }
      const d = v.dims, r4 = (x: number) => +x.toFixed(4);
      // standing rig measurements (Idle, t = 0): the body model's numbers as this rig has them
      const body = d ? { shoulderH: r4(d.pivotH + d.sh.up), armLen: r4(d.armLen), hipH: r4(d.hipH), thigh: r4(d.thigh), shin: r4(d.shin), kneelHip: r4(d.hipH - kneelDrop(d)), shoulderHalf: r4(d.shHalf) } : ({} as Record<string, number>);
      out[k] = { ...v.diag, activity: v.activity, base: v.base, ankleH: r4(d?.ankleH ?? 0), armLen: r4(d?.armLen ?? 0), walkW: +v.cur.walkW.toFixed(3), variety: +(v.variety ?? 0).toFixed(3), template: v.rig.template.name, body, armFit: v.rig.template.arms, on: v.on ?? null, goal: v.cur.pose, dims: d ?? null };
    }
    return out;
  }

  /** #11213: how far behind (`way` -1) or before (1) its own middle the drawn body `id` reaches at `height`, world m, where a palm lies on it: from the
   *  skin as it was last drawn, in the body's own frame, so whatever carries the body does not matter. And how far
   *  it leans away from there with the height, rad. Null for one that is not drawn. */
  private skinAt = (id: string, height: number, way: number): [number, number] | null => {
    const v = this.views.get(id); if (!v || !v.surf.body) return null;
    const h = v.rig.holder, from = h.getWorldPosition(V()), back = h.getWorldQuaternion(new THREE.Quaternion()).invert(), up = height - v.cur.p[1], key = `${way}|${Math.round(up * 50)}`, c = v.skinCache, full = !c || c.key !== key || ++c.n >= REST_FULL_EVERY;
    // the outermost skin just under the palm's middle, and of what is over it as far as the fingers go the one that lets the hand lean least: the
    // palm lies on the line through both, so the back is behind all of it
    type Skin = { mesh: THREE.SkinnedMesh; i: number; x: number; y: number }; const under: Skin[] = [], over: Skin[] = [];
    for (const r of full ? headAndTrunk(v).trunk : c.refs) { let k = 0; eachSkinnedWorld([r], _vp, (p) => { const i = r.idx[k++]; p.sub(from).applyQuaternion(back); if (Math.abs(p.z) <= .07 && p.y >= up - .12 && p.y <= up + .16) (p.y < up ? under : over).push({ mesh: r.mesh, i, x: p.x * way, y: p.y }); }); }
    const lo = under.sort((a, b) => b.x - a.x)[0], out = (q: Skin) => lo ? (q.x - lo.x) / Math.max(q.y - lo.y, .03) : q.x, hi = over.sort((a, b) => out(b) - out(a))[0];
    if (full) { const refs: GatheredRefs = []; for (const s of [...under.slice(0, REST_KEEP), ...over.slice(0, REST_KEEP)]) { let q = refs.find((o) => o.mesh === s.mesh); if (!q) refs.push((q = { mesh: s.mesh, idx: [] })); q.idx.push(s.i); } v.skinCache = { key, n: 0, refs }; }
    if (!lo || !hi) return lo || hi ? [(lo ?? hi).x, 0] : null;
    const slope = THREE.MathUtils.clamp((lo.x - hi.x) / Math.max(hi.y - lo.y, .03), -SKIN_SLOPE, SKIN_SLOPE); return [lo.x - slope * (up - lo.y), Math.atan(slope)];
  };

  /** Rendered body surface after the last render: every `stride`-th skinned vertex (world) with its body part (e2e). */
  meshPoints(id: string, stride = 3) {
    const v = this.views.get(id);
    const out: { p: [number, number, number]; part: BodyPart }[] = [];
    if (v) skinnedPoints(v.rig, stride, (q, part) => out.push({ p: [+q.x.toFixed(4), +q.y.toFixed(4), +q.z.toFixed(4)], part }));
    return out;
  }

  /** Interpolated world positions (for labels/discs) keyed by actor id. */
  positions() {
    return new Map([...this.views].map(([id, v]) => [id, v.rig.holder.position]));
  }

  /** Read-only native metadata after sampling; no inferred grip or pose is added. */
  heldEntriesOf(id:string):HeldSet|undefined { return this.views.get(id)?.heldEntries; }
  consumeMoveOf(id:string):ConsumeMove|undefined { return this.views.get(id)?.consumeMove; }

  info() {
    return [...this.views].map(([id, v]) => ({ id, template: v.rig.template.name, clipSpeed: +v.rig.template.walkSpeed.toFixed(3), forward: v.rig.template.forward, speed: +v.speed.toFixed(3), walkWeight: +v.cur.walkW.toFixed(2), activity: v.activity, base: v.base, reach: v.cur.hands.left || v.cur.hands.right ? v.reachRatio : null, armLen: v.arms[0] ? +armLen(v.arms[0]).toFixed(3) : null, arms: v.arms.length, sit: +v.cur.sitW.toFixed(2), seat: v.cur.sitW > 0 ? +v.seat.toFixed(2) : null, crossed: v.cross, pose: { drop: +v.cur.pose.drop.toFixed(3), bend: +v.cur.pose.bend.toFixed(3), rise: +v.cur.pose.rise.toFixed(3), kneel: +v.cur.pose.kneel.toFixed(3) } }));
  }
}
/** #9659: how much body `v` talks with its hands at clock `t` (0 silent, 1 speaking): a change of speech is eased over CLIP_FADE
 *  from what was drawn. A body first drawn, or a clock set back, starts at what it does. */
function talkingAt(v: View, t: number): number {
  const on = !!v.speaking;
  if (!v.talking || t < v.talking.at) v.talking = { on, from: on ? 1 : 0, at: t };
  else if (v.talking.on !== on) v.talking = { on, from: talkLevel(v.talking, t), at: t, was: { ...v.talking, was: undefined } };
  return talkLevel(v.talking, t);
}
const talkLevel = (c: NonNullable<View['talking']>, t: number) => c.from + ((c.on ? 1 : 0) - c.from) * smooth((t - c.at) / CLIP_FADE);
/** #9684: how much it talked with its hands at clock `t`, which may lie before the last change of speech (before the last but one: as when that came). */
const talkedThen = ({ talking: c }: View, t: number) => !c ? 0 : t >= c.at ? talkLevel(c, t) : c.was && t >= c.was.at ? talkLevel(c.was, t) : (c.was ?? c).from;
/** #9684: a pose of body `v` at clock `t`, worked out apart, talks as much as the body did. */
function talkAs(past: View | undefined, v: View, t: number) {
  if (!past) return;
  const from = talkedThen(v, t); past.speaking = from > 0.5; past.talking = { on: past.speaking, from, at: t };
}
/** #9659: whether the talking clip had a share at clock `t`, or has since. */
const talkedAt = (v: View, t: number) => !!v.talking && (v.talking.on || v.talking.from > 0 && t < v.talking.at + CLIP_FADE);
/** Playback rate of an idle variant clip. Idle_LookAround_Loop at the library's speed drops a hand from the head to the
 *  hip at up to 0.19 m per 50 ms (0.164–0.172 on 1.72 m bodies; entry 33, take 08: 0.158 m per 50 ms 1.2 s after a torch put-out; take 02:
 *  0.164), faster than any hand reach or release (≤ 0.15); at 0.7 it peaks at ≤ 0.14 on 1.65–1.85 m bodies (idle-gesture-speed.test.ts). */
const VARIANT_RATE: Readonly<Record<string, number>> = { Idle_LookAround_Loop: 0.7 };
/** Clip time of a person's idle variant at depicted seconds t (a per-person offset, at the clip's rate). */
export const variantTime = (clip: string, id: string, t: number) => (t + (hashId(id) % 7)) * (VARIANT_RATE[clip] ?? 1);
/** Idle variety from the library: about 9 s in every 37 s (per person, offset from Idle_Neutral) a person looks around
 *  or folds their arms, that as far as both hands are free (`both`, 0–1). */
function idleVariant(id: string, t: number, both: number): { clip: string; w: number } | null {
  const h = hashId(id), ph = ((h >>> 7) % 991) / 991, cyc = t / 37 + ph, u = (cyc % 1) * 37;
  const w = u < 1.2 ? smooth(u / 1.2) : u < 9 ? 1 : u < 10.2 ? 1 - smooth((u - 9) / 1.2) : 0;
  const clip = IDLE_VARIANTS[(Math.floor(cyc) + h) % IDLE_VARIANTS.length], share = BOTH_ARMS.has(clip) ? w * both : w;
  return share > 0 ? { clip, w: share } : null;
}
/** Library clip probe per template: holder-local hip mid, head and feet mid of a clip at a time (holder at the origin, yaw 0,
 *  facing +x), measured once on a private rig. */
const PROBES = new WeakMap<Template, { rig: Rig; at: Map<string, { hip: THREE.Vector3; head: THREE.Vector3; feet: THREE.Vector3; wristL: THREE.Vector3; wristR: THREE.Vector3 } | null> }>();
function clipProbe(t: Template, clip: string, time: number) {
  let p = PROBES.get(t);
  if (!p) { p = { rig: createRig(t), at: new Map() }; PROBES.set(t, p); }
  const key = clip + '@' + time.toFixed(2);
  if (p.at.has(key)) return p.at.get(key)!;
  const { rig } = p, act = libAction(rig, clip);
  let out: { hip: THREE.Vector3; head: THREE.Vector3; feet: THREE.Vector3; wristL: THREE.Vector3; wristR: THREE.Vector3 } | null = null;
  if (act) {
    rig.mixer.stopAllAction(); act.play(); act.time = time; act.setEffectiveWeight(1); rig.mixer.update(0);
    rig.holder.position.set(0, 0, 0); rig.holder.rotation.set(0, 0, 0); rig.holder.updateMatrixWorld(true);
    const w = (n: string) => rig.model.getObjectByName(n)?.getWorldPosition(V());
    const l = w('UpperLegL'), r = w('UpperLegR'), head = w('Head'), fl = w('FootL'), fr = w('FootR'), wl = w('WristL'), wr = w('WristR');
    if (l && r && head && fl && fr && wl && wr) out = { hip: l.add(r).multiplyScalar(0.5), head, feet: fl.add(fr).multiplyScalar(0.5), wristL: wl, wristR: wr };
    act.stop();
  }
  p.at.set(key, out);
  return out;
}
/** #10503: the one arm a clip is made with, by how far each wrist goes from the hips in it; null when both do, or none. */
const ARMS = new WeakMap<Template, Map<string, 'left' | 'right' | null>>();
function armOf(t: Template, clip: string): 'left' | 'right' | null {
  let known = ARMS.get(t); if (!known) ARMS.set(t, known = new Map());
  let arm = known.get(clip); if (arm !== undefined) return arm;
  const ways = [new THREE.Box3(), new THREE.Box3()], d = THREE.AnimationClip.findByName(t.gltf.animations, clip)?.duration ?? 0;
  for (let i = 0; i < 12; i++) { const p = clipProbe(t, clip, d * i / 12); if (p) [p.wristL, p.wristR].forEach((w, k) => ways[k].expandByPoint(w.clone().sub(p.hip))); }
  const [left, right] = ways.map((b) => b.isEmpty() ? 0 : b.getSize(V()).length());
  known.set(clip, arm = right > .3 && left < right / 2 ? 'right' : left > .3 && right < left / 2 ? 'left' : null);
  return arm;
}
function lerpHands(a: Hands, b: Hands, t: number): Hands {
  const one = (p?: Vec3, q?: Vec3): Vec3 | undefined => (q ? (p ? [lerp(p[0], q[0], t), lerp(p[1], q[1], t), lerp(p[2], q[2], t)] : q) : undefined);
  return { left: one(a.left, b.left), right: one(a.right, b.right) };
}

/** The joints diagOf reads and all they hang on, up to the body's holder, with room for the place of each. */
function jointsRead(v: View): NonNullable<View['posedJoints']> {
  const of = new Set<THREE.Object3D>();
  for (const joint of [...v.legs.flatMap((l) => [l.upper, l.foot]), ...v.arms.flatMap((a) => [a.upper, a.lower, a.hand]), v.spine?.head])
    for (let o: THREE.Object3D | null | undefined = joint; o; o = o === v.rig.holder ? null : o.parent) of.add(o);
  return { of: [...of], at: new Float64Array(of.size * 10) };
}
function placesOf(of: readonly THREE.Object3D[], at: Float64Array): Float64Array {
  let i = 0;
  for (const { position: p, quaternion: q, scale: s } of of) { at[i++] = p.x; at[i++] = p.y; at[i++] = p.z; at[i++] = q.x; at[i++] = q.y; at[i++] = q.z; at[i++] = q.w; at[i++] = s.x; at[i++] = s.y; at[i++] = s.z; }
  return at;
}
const putAt = (of: readonly THREE.Object3D[], at: Float64Array) => of.forEach((o, i) => { const k = i * 10; o.position.fromArray(at, k); o.quaternion.fromArray(at, k + 3); o.scale.fromArray(at, k + 7); });
/** Reads the body as its last pose left it; whoever has moved it since finds it where they had put it. */
function asPosed<T>(v: View, read: () => T): T {
  const { of, at } = v.posedJoints!, now = placesOf(of, new Float64Array(at.length));
  if (now.every((x, i) => x === at[i])) return read();
  putAt(of, at);
  try { return read(); } finally { putAt(of, now); v.rig.holder.updateMatrixWorld(true); }
}

function diagOf(v: View, g: Gait | null, flight: string, pz: Posture, targets: (THREE.Vector3 | null)[], source: Source, fp: FramePose | null, { carryWeight }: Pick<View, 'carryWeight'> = v): Diag {
  const r4 = (x: number) => +x.toFixed(4);
  const a3 = (q: THREE.Vector3) => [r4(q.x), r4(q.y), r4(q.z)] as [number, number, number];
  const ankleH = v.dims?.ankleH ?? 0;
  const feet = v.legs.map((l) => a3(l.foot.getWorldPosition(V())));
  const order = [...v.legs.keys()].sort((i, j) => v.legs[j].side - v.legs[i].side); // left first
  return {
    ...(v.stairShoes?{stairShoeCoverage:{vertices:v.stairShoes.vertices,complete:v.stairShoes.complete}}:{}),
    ...(v.stairGoals?{stairContacts:{goals:order.map(i=>v.stairGoals![i]),ankleErrors:order.map(i=>v.legs[i].foot.getWorldPosition(V()).distanceTo(new THREE.Vector3(...v.stairGoals![i]))),residuals:order.map(i=>v.stairResiduals?.[i]??[])}}:{}),
    gait: g ? { flight, u: r4(g.u), weight: r4(g.weight), feet: g.feet.map((f) => ({ planted: f.planted, k: f.k, top: r4(f.top) })) } : null,
    feet: order.map((i) => feet[i]),
    soles: order.map((i) => r4(feet[i][1] - ankleH)),
    hipY: r4(v.legs.length ? v.legs.reduce((s, l) => s + l.upper.getWorldPosition(V()).y, 0) / v.legs.length : 0),
    head: v.spine?.head ? a3(v.spine.head.getWorldPosition(V())) : null,
    pose: { drop: r4(pz.drop), bend: r4(pz.bend), rise: r4(pz.rise), kneel: r4(pz.kneel) },
    frame: fp ? { kind: fp.kind, u: r4(fp.u), exit: r4(fp.exit), weight: r4(fp.weight), feet: fp.feet?.map((f) => ({ p: f.p.map(r4), planted: f.planted })) ?? null } : null,
    arms: v.arms.map((arm, i) => {
      const sh = arm.upper.getWorldPosition(V()), pm = palm(arm, V()), len = armLen(arm), t = targets[i];
      return { side: armSide(v, i), shoulder: a3(sh), palm: a3(pm), len: r4(len), target: t ? a3(t) : null, source: t ? source : null, contact: t ? r4(contact(sh.distanceTo(t) / (carryWeight === undefined ? 1 : HELD_REACH), len)) : 0, err: t ? r4(pm.distanceTo(t)) : null, ratio: t ? r4(sh.distanceTo(t) / len) : null };
    }),
  };
}


/** #11068: hands on a thing that goes with the body (`rounds`, steered) are kept about the body while an earlier pose of it is drawn where it is now. */
function handsAlong(s: SampledHuman, p: readonly number[], yaw: number): Partial<SampledHuman> {
  if (!s.steered || !s.hands) return {};
  const a = yaw - s.yaw, c = Math.cos(a), n = Math.sin(a), turn = (q: readonly number[]) => [c * q[0] - n * q[2], q[1], n * q[0] + c * q[2]] as [number, number, number];
  const go = (q?: readonly number[]) => { if (!q) return undefined; const d = turn([q[0] - s.p[0], q[1] - s.p[1], q[2] - s.p[2]]); return [p[0] + d[0], p[1] + d[1], p[2] + d[2]] as [number, number, number]; };
  const round = (r: any) => r && { ...r, at: go(r.at), along: turn(r.along) }, r = (s as any).rounds;
  return { hands: { left: go(s.hands.left), right: go(s.hands.right) }, ...(r ? { rounds: { left: round(r.left), right: round(r.right) } } : {}) } as Partial<SampledHuman>;
}
