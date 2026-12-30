import type { Strum } from './held-strum.ts';
import {HELD_ARM_EASE,bothHandsFree,heldArmBinding,type HeldArmOrigin} from './held-arm-origin.ts';
import { clipsAnew } from './clips-anew.ts';
import { firstRigs } from './rig-order.ts';
import { heldProjections, soleHeldHand, asHeld, heldBackExtent, HELD_HANDLE, heldBeside, heldGripBounds, heldHandle, inHand, placeHeld, type HeldPicture, type HeldPictureFactory, type NativeHands } from './held-projection.ts';
import {wavePose,WAVE_BLEND_SECONDS,type WaveSample} from './wave-blend.ts';
import {actuatorHand,handActuatorFrame,posterLocal,strokeWork,twoHanded,HAND_REACH_SECONDS,HAND_RELEASE_SECONDS,type HandActuatorMotion} from '../../engine/social/hand-actuator.ts';
import {insidePoint,itemPoseOf,ITEM_RECOVERY_SECONDS,type ItemPoseView} from '../../engine/items/presentation.ts';
import {wateringFrame,transferWeight,TRANSFER_HANDOFF,type HandTransfer,type WateringMotion} from '../../engine/items/watering.ts';
import { posterTexture, sheetGeometry, sheetLift as sheetLiftAt, tapeStrips, rollMesh, PAPERS } from './poster-sheet.ts';
import type {LetGoV1} from '../../engine/items/let-go.ts';
import {cupFrame,cupPose,cupYawAt,MUG,type CupMotion,type CupMarks} from '../../engine/items/cup.ts';
import {BODY_MODEL as ENGINE_BODY} from '../../engine/body/model.ts';
// Engine humans → animated rigs. Renderers only read world state (guide):
// after every fixed tick we snapshot pose + derive clip state; frames
// interpolate between the last two ticks, so visuals are a deterministic
// function of sim history (not of frame rate).
//
// Only Idle/Walk clips exist, so everything else is a procedural pose layer on top of the clip
// (after mixer.update, every frame; the clip values are restored first, so nothing accumulates).
// Docs: docs/engineering/POSES.md. Layers, in order:
// - legs / pelvis (one of):
//   · sit (sit / sit-down / stand-up, and eat / serve with baseActivity sit): body lowered onto the
//     seat, thighs forward, feet on the ground; a `legs-crossed` variant for about half the people
//     (hash of the id);
//   · stairs: on an engine stairs link the Walk clip's legs are replaced by a tread-by-tread gait
//     (stair-gait.ts): foot IK plants each foot on a tread top, the pelvis follows the feet;
//   · posture (posture.ts): crouch / squat, hip bend, heel raise — solved per tick from where the
//     hands must go (engine hand points or grip slot points) and the activity, blended over 0.4 s;
// - arms: two-bone IK to the engine's published hand points (`human.hands`), else to the grip slot
//   of the gripped part, else hands on thighs (seated) / held out to the fire (warm). Reach honesty:
//   full contact within 1.02 arm lengths (reach clamped at 0.97, carriers 0.88 — elbows bent),
//   fading to none by 1.25; beyond that the arm hangs as the clip has it. No stretching.
// - Walk clip only while the person actually moves over the ground (engine `human.speed` when
//   published, else the position delta), blended out within 0.2 s.
// All of it is a pure function of (world history, entity id): no randomness.
import * as THREE from 'three';
import { hashId, humanGroundAt, humanGroundSampler, setHumanGround, templateNameFor } from './people-light.ts';
import { NEARBY, seatedFootWeight, seatedSupportY } from './seated-ground.ts';
import { lowestOver } from './lowest-point.ts';
import { overAnEdge, seatTransition } from './seat-transition.ts';
import type { Entity, Pose, WorldState } from '../../engine/world/types.ts';
import type { Vec3 } from '../../engine/core/math.ts';
import type { Link } from '../../engine/spatial/types.ts';
import { CATALOG } from '../../engine/world/catalog.ts';
import { toWorld } from '../../engine/carry/formation.ts';
import { entityCorners } from '../../engine/spatial/service.ts';
import { handPoint, LIFT_HAND, PRONE_ACTIVITY, STATION_SLOT } from '../../engine/construction/hold-points.ts';
import { DT } from '../../engine/runtime/runtime.ts';
import { createRig, libAction, type Rig, type Template } from './people.ts';
import { MIRRORED } from './mirror-clip.ts';
import type { OwnPlace } from './own-drawings.ts';
import { OWN_HAND, layHand, type Way } from './own-hand.ts';
import { ASLEEP_DOWN, ASLEEP_UP, BOTH_ARMS, CLIP_BODY, CLIP_FADE, IDLE_VARIANTS, SPRINT_SPEED, WORLD_BEAT, clipTime, libraryPick, pickClip, type LibraryPick } from './clip-library.ts';
import {HumanActorAppearance} from './human-appearance.ts';
import {applyHumanFinish} from './content/details/human-presets/finish.ts';
import {BODY_DRAW,mergeRigBody,setBodyMerged} from './body-merge.ts';
import { PACK_BONE, packOf, packOff, placePack, packBeside, packTop, besideThem, type PackOff } from './pack.ts';
import { disposeSkeletons } from '../../lib/three-resources.ts';
import { seatHeight } from './fixtures.ts';
import {blendWaterFoot} from './water-foot-blend.ts';
import { closeRound, layRound } from './hand-round.ts';
import type { Round } from './round-thing.ts';
import { handUnder, layUnder, turnBack } from './hands-under.ts';
import type { Unders } from './plate-thing.ts';
import { BODY_MODEL, UP, ankleLocal, armLen, armTo, armWay, armsOf, byTheFront, clamp01, contact, curlHand, ik, legTo, legsOf, palm, palmToward, palmWay, place, restHand, setWorldQuat, smooth, spineOf, swing, turn, type Arm, type Leg, type Spine } from './rig.ts';
import { BEND_SHARE, KNEE_Y, KNEEL_SIDE, NEUTRAL, approach, downTime, kneelDrop, loadPosture, farIn, reachBend, reachDown, reachFar, reachTurn, shoulderAt, SQUAT_HIP, solvePosture, styleFor, type Dims, type Posture, type Target } from './posture.ts';
import { LOAD_REACH, stoopPosture, type Stoop } from './stoop.ts';
import { groundFootLift } from './ground-foot-fit.ts';
import { handsOnLap } from './hands-on-lap.ts';
import { PLAIN, inside, insideReady, stageOf, type LieIn } from './lie-in.ts';
import type { LaidIn } from './lie-within.ts';
import { lowestOf } from './lowest-point.ts';
import { flightOf, gaitAt, stairFootTarget, type Flight, type Gait } from './stair-gait.ts';
import {measureStairRigContact,stairContactEnvelope,stairBearingRotation,type StairRigContact} from './stair-rig-contact.ts';
import {stairSoleFit} from './stair-sole.ts';
import {stairShoeTrajectory} from './stair-trajectory.ts';
import {stairShoeRefs} from './stair-shoe-refs.ts';
import { frameCtx, framePose, stanceFacing, type FrameCtx, type FramePose } from './frame-gait.ts';
import { holdLinePose, type HoldLineTake } from './hold-line-pose.ts';
import { GIRDLE, LIP, PRONE_ACTS, engineTurn, lipAlong, RISE_STEP, approachProne, lerpProne, proneFrame, riseOf, solveProne, type ProneState } from './prone.ts';
import { expressionAt, type Expression } from './expression.ts';
import {waterMotionAt,type WaterMotion} from './water-motion.ts';
import type {WaterTransition} from './water-transition.ts';
import type {ShoreContactV1} from '../../../../packages/engine-contract/src/shore.ts';
import type { DepictionBeat } from './station-depiction.ts';
import { sleepGoal, sleepHands, sleepHeadPitch, sleepRestWeight, sleepHeadRestLift } from './sleep.ts';
import { handAtWork } from './at-work.ts';
import { ACTIVITY_OVERLAYS, CARRY_HAND, type HandGoal, GESTURE_RETURN, GROUND_SEAT, LOOPED, ONE_HAND_GESTURES, RETURNS, WAVE_CLIP_HAND, onRecordedHand, LYING, spansHands, PIANO_FADE, SING_LET_GO, activityFrame, carriedProp, carrySide, gameArmBlend, makeProp, placeProp, propFor, danceStyle, formPresses, consumePress, pressAlong, pressWeight, type FormPress, type ActivityFrame, type PlayedAt, type PropKind } from './activity-poses.ts';
import type { HeldSet, ConsumeMove } from './held-entry.ts';
import { seatTurn, type SeatTurn } from './seat-turn.ts';
import { accompanistOf } from './piano-score.ts';
import { ASLEEP, GETS_DOWN, GETS_UP, LIES, LIES_DOWN, LIES_UP, LAYS, ONCE_DOWN, asleepPose, asleepWeight, groundedWeight, settle, solesWeight, tipped, type AsleepPart } from './asleep-pose.ts';
import { ACT_BLEND, ACT_HISTORY, OWN_FADE, blendFrames, postureKind, postureNow, posturePhaseEnds, type PostureChange, type PostureNow } from './posture-transition.ts';
import { alongside } from './hanging.ts';
import type { Hug, Hugger, Trunk } from './hug-pose.ts';
import { closeFist, handGameActive, handGameGestureClock, handGameSuppress, poseHandGames, type HandGameDiag } from './hand-games.ts';
import type { HandHoldState } from '../../engine/social/hand-hold.ts';
import type { RpsState } from '../../engine/social/rps.ts';
import {recordedGame,type RecordedGame} from './recorded-games.ts';
import {runningGaitAt} from './running-gait.ts';
import { chooseGait, type GaitChoice } from './gait-choice.ts';
import {BIKE_SADDLE, PLAY_MOTION, playSeatAt, rideSeat} from './play-motion.ts';

/** #11292: how two hug is reckoned in a file of its own (hug-pose.ts), fetched once two bodies are here, so no page
 *  waits for it to show its first picture. Until it is here, or if it cannot be had, two who hug are drawn by the pose in activity-poses.ts. */
let hugs: typeof import('./hug-pose.ts') | undefined, hugsAsked: Promise<void> | undefined;
export const hugReady = (): Promise<void> => hugsAsked ??= import('./hug-pose.ts').then((m) => { hugs = m; }, () => {});

/** #11938: so is the old engine's bicycle (bicycle.ts), fetched as somebody rides one: until it is here the rider is drawn without it. */
let bikes: typeof import('./bicycle.ts') | undefined, bikesAsked: Promise<void> | undefined;
export const bikesReady = (): Promise<void> => bikesAsked ??= import('./bicycle.ts').then((m) => { bikes = m; }, () => {});

/** #12026: so is the hand on the keys (piano-hands.ts), fetched as somebody begins to play: until it is here the arms are at rest. */
let keysHand: typeof import('./piano-hands.ts').posePianoHand | undefined, keysAsked: Promise<void> | undefined;
export const keysReady = (): Promise<void> => keysAsked ??= import('./piano-hands.ts').then((m) => { keysHand = m.posePianoHand; }, () => {});

/** #11834: so is the stroke of a rally (stroke.ts), fetched as somebody stands ready for the ball: until it is here they stand at rest. */
let strokes: typeof import('./stroke.ts') | undefined, strokesAsked: Promise<void> | undefined;
export const strokeReady = (): Promise<void> => strokesAsked ??= import('./stroke.ts').then((m) => { strokes = m; }, () => {});

/** #11483: how a held guitar or bass is played (held-strum.ts). take-replay.ts fetches it once a body has one in its hand, before
 *  it plays, so no page waits for it to show its first picture. Until it is here the instrument is only held. */
let strums: typeof import('./held-strum.ts') | undefined;
export const strumWith = (how: typeof strums): void => { strums = how; };

/** #8653: the display moment a fade began, to the microsecond. */
const displayBoundaryOf=(time:number,age:number)=>Math.round((time-age)*1e6)/1e6;
/** #8856: plain data with every number to 10 ns (10 nm, 10 nrad). */
const even=<T,>(x:T):T=>typeof x==='number'?Math.round(x*1e8)/1e8 as T:Array.isArray(x)?x.map(even) as T
  :x&&Object.getPrototypeOf(x)===Object.prototype?Object.fromEntries(Object.entries(x).map(([k,y])=>[k,even(y)])) as T:x;

type Hands = { left?: Vec3; right?: Vec3 };
type Rounds = { left?: Round | null; right?: Round | null };
/** #6912: a wave's samples (take-replay.ts `waveSamples`) with the newest one's missing age, or its missing length once it
 *  has ended, taken from the take's record of that wave (`gestureSpan`, world µs) at world µs `now`; else as they are. */
export function gestureWaves(samples: readonly WaveSample[] | undefined, span: GestureSpan, now: number): readonly WaveSample[] | undefined {
  const last = samples?.at(-1);
  if (!last || span.activity !== 'wave') return samples;
  const filled = last.released === undefined ? { ...last, age: last.age ?? (now - span.start) / 1e6 } : { ...last, duration: last.duration ?? (span.end - span.start) / 1e6 };
  return [...samples!.slice(0, -1), filled];
}
/** Cosmetic point bearing, never a native hand endpoint. Coordinates are world metres ([x, z] or [x, z, the height aimed
 *  at]; an older chunk's two numbers aim level); times are world µs. */
/** #5624: a one-off gesture as v2's take records it (takes.ts `gestureSpanRec`): its activity, start and end, world µs. */
export type GestureSpan = { activity: string; start: number; end: number; /** #11263: when two who greet each other touch, begin to let go and are done, world µs, and where they meet (world m). */ meets?: { contact: number; leaves: number; end: number; at?: [number, number, number] }; /** at whom it is aimed */ with?: string };
export type PointAim = { target: string; at: [number, number] | [number, number, number]; hand: 'left' | 'right'; start: number; ends: number[]; cut?: number; contact?: string; run?: string };
export function pointAimOf(value: unknown): PointAim | undefined {
  const p = value as PointAim | null;
  if (!p || typeof p.target !== 'string' || !p.target || !['left','right'].includes(p.hand)
    || !Array.isArray(p.at) || (p.at.length !== 2 && p.at.length !== 3) || !p.at.every(Number.isFinite) || !Number.isFinite(p.start)
    || !Array.isArray(p.ends) || !p.ends.length || !p.ends.every((n,i) => Number.isFinite(n) && n > (i ? p.ends[i-1] : p.start))
    || p.cut !== undefined && (!Number.isFinite(p.cut) || p.cut < p.start || p.cut > p.ends.at(-1)!)) return undefined;
  return { target:p.target, at:[...p.at] as PointAim['at'], hand:p.hand, start:p.start, ends:[...p.ends], ...(p.cut === undefined ? {} : {cut:p.cut}),
    ...(typeof p.contact === 'string' ? {contact:p.contact} : {}), ...(typeof p.run === 'string' ? {run:p.run} : {}) };
}
type Snap = { p: [number, number, number]; yaw: number; walkW: number; walkT: number; idleT: number; sitW: number; warmW: number; expressionT: number; pose: Posture; hands: Hands; pr: ProneState | null };
const POSTURE_ORIGINS = new Set(['idle','pushups','situps','stargaze','lie','nap','jumping-jacks','stretch','yoga']);
/** Whether it goes from one way of lying to another, one of them a clip that lays the bones down, the other the whole body tipped over: faded
 *  into each other the body turned twice and stood on its head. It goes from the pose as drawn to the next instead (`blendPostureOrigin`). */
const liesOver = (v: View): boolean => v.prevAct !== undefined && v.prevAct !== v.activity && POSTURE_ORIGINS.has(v.prevAct) && POSTURE_ORIGINS.has(v.activity)
  && CLIP_BODY.has(v.prevAct) !== CLIP_BODY.has(v.activity) && postureKind(v.prevAct, v.prevBase) === 'back' && postureKind(v.activity, v.base) === 'back';
export type ClipOrigin = {
  age: number; sample: SampledHuman;
  /** Earlier contributing boundaries, newest first; no recursive sampled-human tree. */
  history?: readonly {offset:number;age:number;sample:SampledHuman}[];
  /** Identity of the immutable indexed recording context, invalidated when adjacent takes change. */
  context?: object;
  /** Internal collapsed pose, used only by the isolated iterative evaluator. */
  drawn?: DrawnOrigin;
};
export type DrawnOrigin = { bones: { p: THREE.Vector3; q: THREE.Quaternion }[]; offset: THREE.Vector3; q: THREE.Quaternion; tops?: Tops; feet?: THREE.Vector3[]; arms?: { name: string; p: THREE.Vector3; q: THREE.Quaternion }[]; palms?: THREE.Vector3[] };
function poseBones(model:THREE.Object3D) {
  const joints:THREE.Object3D[]=[];model.traverse(o=>{if((o as THREE.Bone).isBone)joints.push(o);});return joints;
}
/** #11334: where a body's trunk and feet are, from its own place in the world: they hang on none of its other bones. One pose lies by tipping the whole
 *  figure, another by turning its bones; blended each for itself the two halves swing the body up into the air between them, and its feet off its legs. */
type Tops = { p: THREE.Vector3; q: THREE.Quaternion }[];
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
/** The hand that is up in a wave. */
const raisedIn = (s: SampledHuman) => s.activity === 'wave' ? s.gestureHand ?? WAVE_CLIP_HAND : undefined;
/** #11203: a raised arm and what it does next are up to half a turn apart: turned by way of the hanging arm, it never finds a
 *  shorter way round in the middle. The turn of `o`, one of the arm's own three bones; undefined for any other. */
const byHanging = (v: View, arm: Arm, o: THREE.Object3D, from: THREE.Quaternion, to: THREE.Quaternion, k: number) => {
  const hangs = o === arm.upper || o === arm.lower || o === arm.hand ? v.made?.get(o)?.q : undefined;
  return hangs && from.clone().slerp(hangs, k).slerp(hangs.clone().slerp(to, k), k);
};
export type SeatGlide = { kind: 'sit' | 'rise'; key: string; u: number; after: number; ages: [number, number]; from: { p: [number, number, number]; yaw: number }; to: { p: [number, number, number]; yaw: number }; seatHeight?: number; startSample?: SampledHuman };
type Spot = { p: [number, number, number]; yaw: number };
/** #11264: a body on its way between standing beside a raised place and lying in it (take-replay.ts `layGlide`), `age` s after the change: over the edge
 *  towards the point `by`; `lies`: the heading it lies in; `stand`: where it was as it began. `back`: lying down given up on the way, which `age` now goes back through; how much of that is done, 0–1. `hold`: (#11367) it stands on the top hold of what it climbed, then. `high`: what is beside the place is such a hold, with nothing but air under it. */
export type LayGlide = { kind: 'lie' | 'rise'; key: string; age: number; up: number; by: [number, number, number]; lies: number; stand: Spot; place: Spot; back?: number; hold?: { line: HoldLineTake; at: number }; high?: true; /** #11741: how high the edge is, m over the ground beside it, where the entry says one higher than the place; and what it says of the place's ends */ edge?: number; within?: LieIn };
/** Over its edge (how long, and how a body goes: lie-in.ts `PLAIN`): how far in front of the hips the feet stand, m; how much less than half round the turn is, radians;
 *  LAY_END, how long a change of posture without a height is drawn, s. */
const LAY_FEET = 0.3, LAY_SIDE = 0.02;
export const LAY_END = 2;
type Laid = { bones: DrawnOrigin['bones']; p: THREE.Vector3; q: THREE.Quaternion; hip: THREE.Vector3 };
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
type View = {
  postureOrigins?: Map<string, DrawnOrigin>;
  layEnds?: { key: string; ends: [Laid, Laid] | Laid[] };
  clipOrigins?: Map<string, DrawnOrigin>;
  clipContext?: object;
  clipOrigin?: ClipOrigin;
  /** #11292: how it holds the one it hugs, for the two as they stand. */
  hug?: { pair: string; gap: number; how: Hug };
  seatSample?: SampledHuman;
  seatPlan?: ReturnType<typeof seatTransition>;
  /** #6871: the recorded sit or rise glide being drawn (SampledHuman.seatGlide), and each one's planted feet. */
  seatGlide?: SeatGlide;
  /** #11264: the lying down on a raised place, or the getting up from it, being drawn. */
  layGlide?: LayGlide;
  /** #11303: the point they get into, or out of, a lying place from, world m, for as long as that is drawn. */
  layBy?: [number, number, number];
  /** #11303: of who lies in a place: where one stands beside it, m from them: towards their feet, and to their one side. */
  layBeside?: [number, number];
  /** #11741: what the entry says of the place they lie in: its ends and its slope. */
  layIn?: LieIn;
  seatFeet?: Map<string, THREE.Vector3[][]>;
  seatOrigins?: Map<string, DrawnOrigin>;
  ownerArmBase?: NonNullable<DrawnOrigin['arms']>;
  /** This pose has a free canonical held/releasing arm above its attained seat base. */
  heldArmOwner?: boolean;
  clipReference?: {o:THREE.Object3D;p:THREE.Vector3;q:THREE.Quaternion;s:THREE.Vector3}[];
  rig: Rig;
  /** PERF-EDEN: posed at least once (a new body is never left in its bind pose by the pose-rate throttle). */
  posedOnce?: boolean;
  /** #11091: where the world had this body, and its heading, as it was last put there. */
  placed?: [number, number, number, number];
  /** V11 (#2618): how far out of the view it was at the last pose-rate decision, metres, at its sampled place or where it
   *  is drawn, whichever is nearer (HumanViews.outOf). */
  out?: number;
  /** #8118: the same for the nearest of it and its shadow. */
  shade?: number;
  /** V11: neither posed this frame nor in the view: its rig keeps the matrices and bone texture it was last drawn with. */
  held?: boolean;
  appearance?:HumanActorAppearance;
  appearanceSoulKey?:string;
  prev: Snap;
  cur: Snap;
  speed: number;
  activity: string;
  handActuator?:HandActuatorMotion;
  handActuatorTime?:number;
  itemPose?:ItemPoseView;
  /** entry 43: render time an opted-in put let go of its item (gestures come back only after the arm has). */
  itemReleasedAt?:number;
  /** Soul Actions 34: a watering-can stage (fill / pour), on the take clock. */
  watering?:WateringMotion;
  wateringTime?:number;
  /** Soul Actions 43: the last let-go before a reach (let-go.ts), on the take clock. */
  letGo?:LetGoV1;
  letGoTime?:number;
  /** Soul Actions 44: a mug drunk from or rinsed (cup.ts), on the take clock. */
  cup?:CupMotion;
  cupTime?:number;
  /** Soul Actions 44: the idle hand-off last frame, and the weight a let-go fades its gesture out from. */
  idleLast?:number;
  letGoFrom?:{tick:number;from:number};
  /** Soul Actions 44: the walk age last frame (a smaller one is a new walk), and the gesture level shown when it started. */
  walkKey?:number;
  handoffAtWalk?:number;
  /** Soul Actions 34: a handle-held item taken or put by hand (take_item / put_item), on the take clock. */
  transfer?:HandTransfer;
  transferTime?:number;
  /** Entry 38: the actuator that just ended, while its idle handoff is still fading in. */
  lastHandActuator?:HandActuatorMotion;
  sleepPose?: NonNullable<Entity['human']>['sleepPose'];
  shore?: ShoreContactV1;
  /** #7453: the climb along a line of holds it is drawn on (hold-line-pose.ts), and the world time, µs. */
  holdLine?: HoldLineTake;
  holdTime?: number;
  shoreTime?: number;
  waterTransition?: WaterTransition;
  readingGaze?: { prev: number; cur: number };
  /** Ticks since `activity` began (the prone rise clock, prone.ts riseOf, when the engine publishes no phaseK). */
  age: number;
  /** The engine's prone body turn / phaseK at the latest tick (diagnostics; undefined: not published). */
  proneEng?: { turn?: number; k?: number };
  /** The activity an overlay (eat / serve) is layered on (engine human.baseActivity). */
  base: string;
  grip?: string;
  /** Grip slot on that part (engine/construction: lift-far, foot-l/r, hold-N, lift-end/edge/corner-*, lift-station, handup-*). */
  gripSlot?: string;
  carryWeight?: number;
  stroke?: SampledHuman['stroke'];
  strokeProp?: THREE.Group;
  pedals?: SampledHuman['pedals'];
  rounds?: Rounds;
  under?: Unders;
  /** Per leg: where its foot is trodden on (treadOf). */
  treads?: Tread[];
  stoop?: Stoop;
  /** Rack-structure link stood on (engine human.on; readout). */
  on?: string;
  /** Pose on the rack structure (frame-gait.ts): climbing a frame, standing on its bracing, walking a beam. */
  frame?: FrameCtx | null;
  arms: Arm[];
  legs: Leg[];
  spine?: Spine;
  dims?: Dims;
  /** Per leg: ankle in the shin's frame, rest foot rotation relative to the holder, lateral offset (m, + = right). */
  ankle: THREE.Vector3[];
  footRest: THREE.Quaternion[];
  /** #11075: every bone as the figure is made, before any clip. */
  made?: Map<THREE.Object3D, { p: THREE.Vector3; q: THREE.Quaternion }>;
  footLat: number[];
  /** Skinned vertices of each foot / hand (by the side the leg / arm has: +1 left): the prone layer keeps them on the deck. */
  surf: { leg?: Map<number, VertexRefs>; foot: Map<number, VertexRefs>; hand: Map<number, VertexRefs>; body?: VertexRefs };
  /** #11213: the outermost samples where a hand lies on this body (`skinAt`). */
  skinCache?: RestCache;
  /** PERF-PASSES: restNeed's lowest samples from its last full pass (see restNeed). */
  restCache?: RestCache;
  /** #11395: the share of the seat's clips in the body drawn last, their way in and out in it: without a step, as `sitW` is not. */
  seatShare?: number;
  /** #11395: how far who lies on a mat was tipped onto it last, rad, how far they rose for it, m, and where (`limbsOnMat`). */
  onMat?: { key: string; tip: number; up: number };
  /** How this body sat when that was last worked out (`seatedAlready`). */
  seated?: Seated;
  /** #11741: how who lies settled in a place with ends and a slope was laid into it last, and where (`intoPlace`). */
  laidIn?: LaidIn;
  /** How far the head of who lies settled on a bed was tipped last, and where (`headOnBed`). */
  headTip?: { key: string; tip: number };
  /** #11075: the same for a sleeper on the ground, once it is settled. */
  asleepCache?: Partial<Record<AsleepPart, RestCache>>;
  stairShoes?:ReturnType<typeof stairShoeRefs>;
  stairContact?:StairRigContact|null;
  stairGoals?:[number,number,number][];
  stairResiduals?:{along:number;lift:number}[][];
  /** Sitting-surface height of the occupied seat (m). */
  seat: number;
  /** #11303: how far their backpack is off. */
  packOff?: PackOff;
  /** Lying on a bench (bench press, sit-ups on a bench): the bench top height from the spot's seatHeight; 0 = the ground. */
  bench?: number;
  /** Nearest campfire (centre x, z and ring radius) for `warm`. */
  fire?: [number, number, number];
  /** Per-person variation in [0, 1), from the id. */
  vary: number;
  /** Seated variant: one leg crossed over the other (deterministic per id). */
  cross: boolean;
  /** Bones the pose layers touch, with their clip-local transforms from the last mixer apply. */
  saved: { o: THREE.Object3D; p: THREE.Vector3; q: THREE.Quaternion }[];
  /** Diagnostics: per arm, shoulder→grip point distance / arm length at the last frame (null = no point). */
  reachRatio: (number | null)[];
  diag?: Diag; /** Works out `diag` of the last pose, once somebody asks (bones()). */ told?: () => Diag; posedJoints?: { of: THREE.Object3D[]; at: Float64Array };
  layered: boolean;
  gaze?: { prev: number; cur: number };
  /** Body activity layer (activity-poses.ts): the engine's prop, sitting on the ground, running, and the prop mesh. */
  propWanted?: string;
  /** Native public observation, retained separately from the legacy visual/contact owner. */
  heldEntries?: HeldSet;
  strum?: Strum;
  strumTurn?: readonly [number, number, number, number];
  nativeHands?: NativeHands;
  /** The last begun native consume move (a bite, a sip): the hand it names goes to the mouth by its phases (#10373). */
  consumeMove?: ConsumeMove;
  /** Take time (s) the body began to carry its prop in one hand (the carry pose eases in from it). */
  carrySince?: number;
  heldArmOrigin?:HeldArmOrigin;
  heldArmKnown?:boolean;
  heldArmCache?:Map<string,DrawnOrigin>;
  /** #8653: a held thing had no picture when this frame's pose was made (`heldAgain`). */
  heldRefused?:boolean;
  sip?: { hand: 'left' | 'right'; k: number }; // #11345: the hand that is on its way to the mouth with what it holds, and how far
  instrument?:string;
  /** #12026: where on its thing it plays */ playedAt?: PlayedAt;
  game?:RecordedGame;
  gameTick?:number;
  gameDt?:number;
  groundSeat?: boolean;
  running?: boolean;
  /** Walk or jog for a stretch (gait-choice.ts): the drawn gait, since when, and a change waiting out its dwell. */
  gait?: GaitChoice;
  /** todo (leisure): the dock bicycle under a cycling body, metres ridden (turns the cranks), when it last cycled (s). */
  bike?: THREE.Group; ridden?: number; bikeAt?: number;
  /** `arm`: whose palm it was put at, if it is in one hand (what lies across both goes with neither alone: `on`). */
  prop?: { kind: PropKind; obj: THREE.Object3D; arm?: Arm; /** #12055: in both hands: where it is on the chest that carries the arms */ on?: THREE.Matrix4 };
  /** Soul Actions entry 38: the poster in the hands while it goes up or comes down (sheet on the wall, roll between the palms). */
  sheet?: { key: string; group: THREE.Group; flat: THREE.Mesh; roll: THREE.Mesh; tapes: THREE.Mesh[] };
  /** Library clip layer (clip-library.ts): seconds since `activity` began (undefined: before the record), the activity
   *  and base before it (crossfade), the paired-gesture partner and where it is, metres walked, speaking now. */
  since?: number;
  /** #9684: seconds since the body went over into `activity` where that is later than its beginning: a move that was under way when a reach cut in goes on after it. */
  into?: number;
  /** #9684: how long the activity before was drawn, s, where what came right before that one is drawn by no clip (absent: not known, or by one). */
  prevDrawn?: number;
  /** What it did before `prevAct`, where the record says it (a change broken off halfway). */
  prevFrom?: string;
  formPress?: readonly FormPress[];
  pointAim?: PointAim;
  pointAimTime?: number;
  /** #6028: the hand the world recorded for the one-hand gesture now drawn (or returning); absent: none named. */
  gestureHand?: 'left' | 'right';
  /** #10373: the hand the world recorded for the looped move under way (eating), also while the other hand does something else. */
  loopHand?: 'left' | 'right';
  /** #10451: the hand the world recorded for the move that is drawn; absent: it names two, or none. */
  moveHand?: 'left' | 'right';
  /** #8301: where the world says the moving hand touches (a diner's bowl), world metres [x, y, z]. */
  handAt?: Place;
  /** #8653: while one hand reaches for a thing, where the body's other move under way touches, world metres. */
  otherAt?: Place;
  /** #8653: by hand, where the thing it last took had rested, world metres, and how long ago (s). */
  takenAt?: { left?: { at: Place; age: number }; right?: { at: Place; age: number } };
  /** #11242: by hand, how long ago (s; less than 0: how soon) the moment is of the give, hand to hand, that it reaches for. */
  given?: { left?: number; right?: number };
  /** #9685: by hand, where to and for how long (s) it has reached, where one reach begins before another is over; absent: one reach (`handAt`). */
  reaches?: SampledHuman['reaches'];
  lows?: SampledHuman['lows'];
  lowDepths?: Map<string, number>;
  /** #11415: by hand, in the frame that is drawn: where the grip of what it holds is from its palm, in the body's axes, m, by how much, and by which lean of the arm it is turned. */
  grips?: { [hand in 'left' | 'right']?: { w: number; rest: number; /** of one with no handle only the way it points there (`rest`) */ lean?: number; at?: THREE.Vector3 } };
  /** #8127: the activity this body does on the world's beat as a member of one (v2 takes.ts `onBeat`); absent: its own phase. */
  onBeat?: string;
  prevAct?: string;
  /** posture-transition.ts: the latest change of posture (activity before it, its base, the activity after) and its age. */
  postureChange?: PostureChange;
  waveSamples?: readonly WaveSample[];
  waveClock?: number;
  waveEvents?: {start:number;end?:number}[];
  prevWaveDuration?: number;
  waveRestAge?: number;
  prevBase?: string;
  prevDuration?: number;
  /** #5624: the take's newest one-off gesture and the world µs it is drawn at (SampledHuman `gestureSpan`). */
  gestureSpan?: GestureSpan;
  gestureSpanTime?: number;
  prevInstrument?: string;
  /** #10503: the hand the world recorded for what it did before (`moveHand` then). */
  prevMoveHand?: 'left' | 'right';
  /** #11263: the take's record of the greeting it did before, as long as that lasted. */
  prevSpan?: GestureSpan;
  restAge?: number;
  restFrom?: number;
  /** Idle variety weight drawn at the last render (Idle_Neutral + variant; diagnostics only). */
  variety?: number;
  /** Entry 36: the idle-variety onset level when the body last stood idle (a singer's gesture fades out from it). */
  singOnset?: number;
  /** Seconds since the current walk began (its weight left 0), and the rest clock then; undefined: not walking / long ago. */
  walkAge?: number;
  restAgeAtWalk?: number;
  /** #8856: the rest clock when the reach under way (at a place the world names) began out of an idle stand; absent: no such reach. */
  restAgeAtReach?: number;
  /** #8856: the reach (of each hand) that has just ended, or was cut short: where to, with which hand, and where (x, z) and which way the body stood then. */
  prevReach?: readonly ReachLeft[];
  partner?: string;
  /** The load it carries, perhaps along with others (SampledHuman `load`). */
  load?: string;
  partnerP?: THREE.Vector3;
  /** entry 35 (hand-games.ts): holding hands / an offered hand, and a rock-paper-scissors count; the tick drawn and the
   *  hand partner's drawn root. */
  handHold?: HandHoldState;
  rps?: RpsState;
  hgTick?: number;
  hgDt?: number;
  holdP?: THREE.Vector3;
  dist: number;
  speaking?: boolean;
  /** #9659: how much it talks with its hands: from `from` at clock `at` towards speaking or silent, over CLIP_FADE; `was`: the change before. */
  talking?: { on: boolean; from: number; at: number; was?: View['talking'] };
  /** #6913: the mixer's running actions in the order they were started, all of them started on the clip reference
   *  (undefined until the first frame resets the mixer). */
  mixOrder?: THREE.AnimationAction[];
};
/** Per-frame readout of the pose layers (lab hook `bones()`, e2e). */
export type Diag = {
  expression?: Expression;
  water?: WaterMotion;
  stairShoeCoverage?:{vertices:number;complete:boolean};
  stairContacts?:{goals:[number,number,number][];ankleErrors:number[];residuals:{along:number;lift:number}[][]};
  gait: { flight: string; u: number; weight: number; feet: { planted: boolean; k: number; top: number }[] } | null;
  /** Foot bones (ankles) and their soles (ankle − rest ankle height), left first. */
  feet: [number, number, number][];
  soles: number[];
  hipY: number;
  /** Head bone (rendered). */
  head: [number, number, number] | null;
  pose: Posture;
  arms: { side: 'left' | 'right'; shoulder: number[]; palm: number[]; len: number; target: number[] | null; source: Source; contact: number; err: number | null; ratio: number | null }[];
  /** Rack-structure layer (frame-gait.ts): kind, ladder rung coordinate, exit progress, blend weight, the planned soles. */
  frame: { kind: string; u: number; exit: number; weight: number; feet: { p: number[]; planted: boolean }[] | null } | null;
  /** Prone layer (prone.ts): rise coordinate, torso pitch and body turn (rad), rendered yaw, layer weight; what the
   *  engine published at the latest tick (its body turn angleDelta(pose.yaw, proneYaw), phaseK; null: not published). */
  prone: (ProneState & { engTurn: number | null; phaseK: number | null }) | null;
  /** entry 35: the hand-game layer drawn this frame (hold / offer / rps), its weight, the shaped hand's finger curls. */
  handGame?: HandGameDiag;
};
/** Where an arm's target came from: engine hand points, a grip slot, or private frame/balance/ground-sleep contacts. */
type Source = 'stroke' | 'hands' | 'grip' | 'frame' | 'sleep' | 'expression' | 'water' | 'carry' | null;
/** Seconds a carried thing's hand takes to come up to the carry point once it is held. */
const CARRY_EASE = 0.4;
/** #8653: a seated body holds a thing this far above where it took it from, m, while that place is this near, m (a listed
 *  stand-in: the world says which hand holds a thing, not where in the air), less and less to HELD_FAR: a seat that moves
 *  away from the place (a boat) lowers the hand with the way, not at one step of it. */
const HELD_OVER = 0.06, HELD_NEAR = 0.6, HELD_FAR = 1.2;
/** How far a held thing stays above the ground its holder stands on, m. */
const HELD_CLEAR = 0.05;
/**
 * One person in a random-access frame (take replay / scrubbing). `walk` is the Walk clip weight
 * (0–1) and `walkDist` the metres walked along the track so far, so the Walk phase is a pure
 * function of take time: clip seconds = metres / clip ground speed (feet speed-matched).
 */
export type SampledHuman = {
  /** Native held metadata; absent on legacy takes, entries:[] only after observing no held things. */
  heldEntries?: HeldSet;
  strum?: Strum;
  nativeHands?: NativeHands;
  /** The last begun native consume move (a bite, a sip): the hand it names goes to the mouth by its phases (#10373). */
  consumeMove?: ConsumeMove;
  /** Public recorded Soul association, never inferred from a display name/id. */
  publicSoulKey?:string;
  bodyModel?:string;
  waterTransition?: WaterTransition;
  /** Renderer-owned seat surface above this root, supplied only by a matching recorded fixture counterpart. */
  seatHeight?: number;
  id: string;
  p: [number, number, number];
  yaw: number;
  walk: number;
  walkDist: number;
  activity?: string;
  grip?: string;
  gripSlot?: string;
  carryWeight?: number;
  /** #6499: on its way down to a load or up from one, with its hands not (or no longer) on it. */
  stoop?: Stoop;
  /** Engine hand points (take field `hands`): arms, posture and held items follow them as in the lab. */
  hands?: Hands;
  /** Observed exchange. Signed seconds from contact, or empty while ready. */
  stroke?: { seconds?: number };
  /** #11076: the round thing each hand is on (world m), if it is on one. */
  rounds?: Rounds;
  /** The underside of the flat piece each hand is on in a carry (world m), for a hand that holds it up from below. */
  under?: Unders;
  /** #10414: the tops of the pedals under its feet (world m), and how far the feet have come to them, 0–1. */
  pedals?: { left: readonly number[]; right: readonly number[]; weight: number };
  /** Activity an eat / serve overlay is layered on (take field `baseActivity`; 'sit' = seated). */
  baseActivity?: string;
  /** Rack-structure link the person stands on (take field `on`: `beam:…` / `climb:…`); readout only. */
  on?: string;
  /** Prone receiver (engine W32; take fields once the recorder carries them): lying heading (world yaw) and 0–1 progress
   *  within the engine phase — the prone layer's body turn and exact rise mid-phase (else each phase's end pose). */
  proneYaw?: number;
  phaseK?: number;
  handActuator?:HandActuatorMotion;
  handActuatorTime?:number;
  itemPose?:ItemPoseView;
  /** Soul Actions 34: a watering-can stage (fill / pour), on the take clock. */
  watering?:WateringMotion;
  wateringTime?:number;
  /** Soul Actions 43: the last let-go before a reach (let-go.ts), on the take clock. */
  letGo?:LetGoV1;
  letGoTime?:number;
  /** Soul Actions 44: a mug drunk from or rinsed (cup.ts), on the take clock. */
  cup?:CupMotion;
  cupTime?:number;
  /** Soul Actions 44: the idle hand-off last frame, and the weight a let-go fades its gesture out from. */
  idleLast?:number;
  letGoFrom?:{tick:number;from:number};
  /** Soul Actions 44: the walk age last frame (a smaller one is a new walk), and the gesture level shown when it started. */
  walkKey?:number;
  handoffAtWalk?:number;
  /** Soul Actions 34: a handle-held item taken or put by hand (take_item / put_item), on the take clock. */
  transfer?:HandTransfer;
  transferTime?:number;
  sleepPose?: NonNullable<Entity['human']>['sleepPose'];
  shore?: ShoreContactV1;
  /** #7453: a climb along a line of holds (hold-line-pose.ts) and the world time it is drawn at, µs. */
  holdLine?: HoldLineTake;
  holdTime?: number;
  shoreTime?: number;
  /** Small object in the hands for a body activity (engine human.prop, ACTIVITIES-v1). */
  prop?: string;
  instrument?:string;
  /** #12026: where on its thing it plays */ playedAt?: PlayedAt;
  game?:RecordedGame;
  gameTick?:number;
  gameDt?:number;
  /** Ground speed (m/s) over ±0.15 s; running (gait-choice.ts: above 2.3 m/s, for a stretch) plays the Run clip. */
  speed?: number;
  /** together/1: the other body of a paired gesture (hug, handshake, high-five, give/take, dance together). */
  /** #8118: the load this body's hands are on in a carry; the same for everybody who carries it. */
  load?: string;
  partner?: string;
  /** entry 35: take fields handHold / rps, and the absolute take tick (fractional) and tick length they are read at. */
  handHold?: HandHoldState;
  rps?: RpsState;
  handGameTick?: number;
  handGameDt?: number;
  /** Seconds since `activity` began in this take, and the activity / base before it (library clip crossfades and
   *  one-shots); absent when the activity began before the take. */
  activityAge?: number;
  /** Immutable prior drawn context at the newest activity boundary, including any still-visible origin. */
  clipOrigin?: ClipOrigin;
  /** #11068: its hands are on what it drives, which goes with the body. */
  steered?: boolean;
  /** Recorded seat before departure, retained separately from the current (now absent) seat. */
  seatOrigin?: { height?: number; tick?: number; phase?: number; sample?: SampledHuman };
  /** #6871: the world's glide of a recorded sit or rise this body is in, or within ACT_BLEND past: where the world has
   *  the body (its point and heading) at the glide's start and end, how far through it is now (`u`, 0–1), how long past
   *  its end (`after`, s), the seat's height, and (a sit) the body as drawn the moment before the sit. Read by the feet
   *  (HumanViews.plantSeatFeet); the world's track still moves the body. */
  seatGlide?: SeatGlide;
  /** #11264: the lying down on a raised place, or the getting up from it, being drawn. */
  layGlide?: LayGlide;
  layBy?: [number, number, number];
  layBeside?: [number, number];
  /** #11741: what the entry says of the place they lie in: its ends and its slope. */
  layIn?: LieIn;
  heldArmOrigin?:HeldArmOrigin;
  heldArmKnown?:boolean;
  /** Existing v2 press record, including its native hand and phase clock. */
  formPress?: readonly FormPress[];
  pointAim?: PointAim;
  pointAimTime?: number;
  /** #6028: the hand the world recorded for the one-hand gesture now drawn (or returning); absent: none named. */
  gestureHand?: 'left' | 'right';
  /** #10373: the hand the world recorded for the looped move under way (eating), also while the other hand does something else. */
  loopHand?: 'left' | 'right';
  moveHand?: 'left' | 'right';
  /** #8301: where the world says the moving hand touches (a diner's bowl), world metres [x, y, z]. */
  handAt?: Place;
  /** #8653: while one hand reaches for a thing, where the body's other move under way touches, world metres. */
  otherAt?: Place;
  /** #8653: by hand, where the thing it last took had rested, world metres, and how long ago (s). */
  takenAt?: { left?: { at: Place; age: number }; right?: { at: Place; age: number } };
  /** #11242: by hand, how long ago (s; less than 0: how soon) the moment is of the give, hand to hand, that it reaches for. */
  given?: { left?: number; right?: number };
  /** #9685: by hand, where to and for how long (s) it has reached, where one reach begins before another is over; absent: one reach (`handAt`).
   *  `begun`: how long ago the first of that hand's reaches in a row began, where it is on a later one. `gave`: how long ago the other
   *  hand set out after it, if it did. */
  reaches?: { [hand in 'left' | 'right']?: { at: Place; age: number; begun?: number; gave?: number } };
  /** #9788: what this body goes down for: the hand, where its thing is from the body at the world's moment (m ahead, to its right, up),
   *  how long ago that was, how long it has to go down, how much of that it stands, and how long after the moment it leaves, once it does (s). */
  lows?: readonly { hand: 'left' | 'right'; f: number; lat: number; up: number; t: number; has: number; stood: number; off?: number }[];
  /** #8127: the activity this body does on the world's beat as a member of one (v2 takes.ts `onBeat`); absent: its own phase. */
  onBeat?: string;
  /** #5624: the newest one-off gesture as the take records it (v2 takes.ts `gestureSpan`, world µs), from its start until
   *  its return is over, and the world µs this sample is drawn at: a bow's or a point's age and return come from these. */
  gestureSpan?: GestureSpan;
  gestureSpanTime?: number;
  /** The latest change of posture in the recorded history (posture-transition.ts): the activity and base before it,
   *  the activity it went into and its age (s); absent when there was none in the last second or so. */
  postureChange?: PostureChange;
  prevActivity?: string;
  /** Release-only shared-wave timing; derived from recorded activity history, never a renderer wall clock. */
  waveSamples?: readonly WaveSample[];
  waveClock?: number;
  prevWaveDuration?: number;
  waveRestAge?: number;
  prevBaseActivity?: string;
  /** Duration and instrument of the previous recorded activity, for an interrupted entry fade. */
  prevActivityDuration?: number;
  /** #9684: what the body did before the previous activity, where that one's duration is known. */
  prevActivityFrom?: string;
  prevInstrument?: string;
  /** #10503: the hand the world recorded for what it did before (`moveHand` then). */
  prevMoveHand?: 'left' | 'right';
  /** #11263: the take's record of the greeting it did before, as long as that lasted. */
  prevSpan?: GestureSpan;
  restAge?: number;
  /** Seconds since the current walk began (the Walk weight left 0; absent: not walking, or longer than a gesture fade). */
  walkAge?: number;
  /** The rest clock (restAge) when that walk began; absent: unknown. */
  restAgeAtWalk?: number;
  /** #8856: the rest clock when the reach under way (at a place the world names) began out of an idle stand; absent: no such reach. */
  restAgeAtReach?: number;
  /** #8856: the reach (of each hand) that has just ended, or was cut short: where to, with which hand, and where (x, z) and which way the body stood then. */
  prevReach?: readonly ReachLeft[];
  /** #8856: of a pose in or just after a reach that a fade starts from: `p` and `yaw` are where the body stood then, not where it is now. */
  stood?: boolean;
};
export type { Hands };
/** A gripped part's pose over the last two ticks (hand points follow the interpolated part). */
type Part = { def: string; prev: Pose; cur: Pose };
/** Nearest point of a gripped entity to a world point (components.ts nearestPoint). */
export type Reach = (entity: string, from: THREE.Vector3, out: THREE.Vector3) => boolean;

const BLEND = DT / 0.2; // Walk↔Idle crossfade: a stopped walker is standing within 0.2 s (§3)
const POSE_BLEND = DT / 0.4; // sit / warm / postures in and out over 0.4 s
/** #6499: a hand the world has on a load goes there as far as the arm can, this much farther than a hand that only reaches
 *  for a thing (rig.ts `contact`): under a sheet held at 2 m one arm hung and the other was half raised. */
const HELD_REACH = 1.4;
const WALK_EPS = 0.08; // m/s: Walk plays iff ground speed ≥ this (engine locomotion/walk.ts WALK_MIN, MOVEMENT.md §3)
const SEAT_DEFAULT = 0.45; // m, when the seat fixture is unknown (take replay)
const SEAT_MATCH = 0.8; // m, body point to nearest seat point (covers the sit-down / stand-up approach line)
const SEATED = new Set(['sit', 'sit-down', 'stand-up']);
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
const PELVIS = 0.09; // m from the hip joints down to the sitting surface (thigh/buttock thickness)
const PALM_LIFT = 0.02; // m: palm centre above a surface the hand lies flat on (half a hand's thickness)
const WARM_REACH = 1.2; // m from the fire's edge within which people hold their hands out
const HEEL = 0.06; // m: trailing heel lifted at the end of a stair stance (toe-off)
const BEAM_WALK_W = 0.5; // Walk clip weight on a beam (short steps: half the leg swing, the rest Idle)
const BEAM_CADENCE = 1.8; // Walk clip rate multiplier on a beam (half-length steps at the same ground speed)
const lerpAngle = (a: number, b: number, t: number) => a + (((b - a + Math.PI * 3) % (Math.PI * 2)) - Math.PI) * t;

// hashId, templateNameFor and the visual ground live in people-light.ts (a page loads them before this renderer)
export { templateNameFor, setHumanGround, humanGroundAt };

/** Stable template choice per actor id. */
export function templateFor(id: string, ts: Template[]) {
  const order=(ts as Template[]&{stableOrder?:readonly string[]}).stableOrder;return order?ts.find(t=>t.name===templateNameFor(id,order)):ts[hashId(id) % ts.length];
}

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

/** Base activity: what the body does under an eat / serve overlay. */
const baseOf = (act: string, base?: string) => act === 'cycle' ? 'sit' : OVERLAYS.has(act) ? (base ?? 'idle') : act;
/** #11275: how a body comes up that walks off from the ground, and in how many seconds; one that was still sitting down goes back up the same way, twice as fast. */
const UP_AND_OFF: LibraryPick = { clip: 'GroundSit_Exit', mode: 'once', fit: 1.1, body: 'stand' }, LAY_AND_OFF: LibraryPick = { ...UP_AND_OFF, clip: 'LayToIdle', fit: 1.4 }, BACK_UP = 2;
/** #11290: how far a body lies by the clip that lays it down on the open ground. */
const laidBy = (lib: LibPlan, cur: number, prev: number) => { let k = 0; for (const [x, w] of [[lib.cur, cur], [lib.prev, prev]] as const) if (x?.clip === 'LayToIdle' && x.pick.body === 'stand') k += w * (1 - smooth(x.time / (.3 * x.act.getClip().duration))); return k; };
/** #11290: seconds from sitting on the ground to lying there, and back. */
const SITS_TO_LIES = .9;
/** Sitting on the ground (sit-ground, or an overlay layered on it), or lying there: the seat is the grass. */
const onGround = (act: string, base?: string) => act === 'sit-ground' || act === LIES || (base === 'sit-ground' && OVERLAYS.has(act));
/** Idle variety: now and then (about 6 s in every 25, per person) the Idle_Neutral clip blends in. */
export const IDLE_VARIETY_ONSET = 1.2;
/** An idle gesture playing when a reach or a walk starts fades out over this long (s) instead of being cut. */
export const GESTURE_FADE = 1.4;
/** #8856: an idle gesture playing when a reach at the world's place starts fades out over this long, s: gone before
 *  the hand is on its way back (take-gestures.ts), so the reach's end finds none to cut. */
const GESTURE_REACH = 0.6;
/** #8856: a body on its feet leans over for a thing beyond its arm, this far at most, rad (farther, it folds over the table
 *  rather than leans); a near thing keeps the reach's own small lean (activity-poses.ts). A lean cut short straightens
 *  over REACH_LEAN_OUT, s. */
const REACH_LEAN = 0.12, REACH_LEAN_MAX = 50 * Math.PI / 180;
export const REACH_LEAN_OUT = 0.5;
/** #8856: a reach a standing body has left: where to, with which hand, where (x, z) and which way the body stood then, how long
 *  ago, and how long it had run (s; absent: not known). `moved`: that hand's reach goes on, to another place. */
/** #11415: a place in the world, m, and of a thing taken by its handle its shape too: its middle x and z, how far its side is from that, its top.
 *  With 0 for its side it has no handle there: then its middle says only which way it stands. */
export type Place = [x: number, y: number, z: number, midX?: number, midZ?: number, side?: number, top?: number];
export type ReachLeft = { at: Readonly<Place>; hand: 'left' | 'right'; from: readonly [number, number]; yaw: number; age: number; ran?: number; moved?: true; sits?: true };
/** #11415: what a body reaches for, turned and moved along with it from where it stood (`from`) to where it is drawn (`to`): a pose it goes over
 *  from is then the one it had, and does not reach behind itself as the body turns. */
type Stand=Pick<SampledHuman,'p'|'yaw'>;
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
// entry 35: a rock-paper-scissors count is standing still too (the onset clock runs on; the hand game fades gestures itself)
export const REST_ACTS = new Set(['idle', 'reach', 'operate', 'rps']);
/** #8129: where a two-point press's hand goes from its first point, metres from it: [forward, outward, up]. A listed
 *  stand-in (AGENTS.md, drawing follows the world's contacts): the world publishes the move's contact and phase times but
 *  no second point, so this offset places it; it moves only on the world's times and replaces no world fact. */
export const SECOND: readonly [number, number, number] = [-.08, .24, .02];
/** #10973: how far before the body, for each metre down, a hand is held towards a point at the feet that it cannot reach (30 degrees). */
const DOWN_OUT = Math.tan(Math.PI / 6);
/** Activities in which the body covers ground on its feet (walk.ts: `ex.gait ?? 'walk'`, wading). Idle variety fades out
 *  with the Walk weight's ease at a walk start; the onset clock restarts only from a full stride (take-replay restAge). */
export const GAIT_ACTS = new Set(['walk', 'wade', 'jog', 'run']);
/** Walk weight of a full stride (walk-ease.ts WALK_FULL; the live path's eased walkW). */
const WALK_FULL_LIVE = 0.98;
function neutralWeight(id: string, t: number) { const ph = (hashId(id) % 997) / 997, u = ((t / 25 + ph) % 1) * 25; return u < 1 ? smooth(u) : u < 6 ? 1 : u < 7 ? 1 - smooth(u - 6) : 0; }
const handList = (h: Hands): Vec3[] => [h.left, h.right].filter((q): q is Vec3 => !!q);
const copyHands = (h?: Hands): Hands => ({ ...(h?.left ? { left: [...h.left] as Vec3 } : {}), ...(h?.right ? { right: [...h.right] as Vec3 } : {}) });


/** Entry 42: clip time advanced under a fade-out of length f, r s in: ∫0^r (1 − smoothstep(u/f)) du (f/2 once the fade is over). */
const heldClip = (r: number, f: number) => { const x = Math.min(1, Math.max(0, r / f)); return Math.max(0, Math.min(r, f)) - f * (x * x * x - x * x * x * x / 2); };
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
const contacts = (v: View) => !!(v.cur.hands.left || v.cur.hands.right || v.grip);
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
export class HumanViews {
  readonly group = new THREE.Group();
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
    if (v.grip) yield v.grip;
  }
  /** The views this draw poses. One that is linked to a posed one (a partner, another hand on the same load) goes with it. */
  private dueNow(): Set<View> {
    const due = new Set<View>(), ids = new Set<string>();
    for (const [id, v] of this.views) if (this.poseDue(v)) { due.add(v); const links = [...this.linked(v)]; if (links.length) { ids.add(id); for (const l of links) ids.add(l); } }
    if (ids.size) for (const [id, v] of this.views) if (!due.has(v) && (ids.has(id) || [...this.linked(v)].some((l) => ids.has(l)))) due.add(v);
    return due;
  }
  private drawing: { alpha: number; reach?: Reach } = { alpha: 1 };
  private posedNow = new Set<View>();
  /** Whether the last render() or catchUp() posed this body. */
  posedOnLastDraw(id: string): boolean { const v = this.views.get(id); return !!v && this.posedNow.has(v); }
  /** Poses a body the last draw left out, as that draw would have. */
  private poseLate(id: string, v: View) {
    v.held = false; this.pose(v, this.drawing.alpha, this.drawing.reach); v.placed = placeOf(v, this.drawing.alpha); this.posedNow.add(v);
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
    if (posed) this.pose(v, this.drawing.alpha, this.drawing.reach); else this.poseLate(id, v);
    if (posed) { h.position.copy(p); h.quaternion.copy(q); h.updateMatrixWorld(true); }
  }
  private stationBeat:DepictionBeat|null=null;
  /** Explicit renderer phase only; cannot admit an activity or replace hands. */
  setStationBeat(beat:DepictionBeat|null){this.stationBeat=beat?{...beat}:null;}
  private views = new Map<string, View>();
  /** #11302: the bodies whom an act may be aimed at: also for a pose worked out apart, by views that hold one body only. */
  private around = this.views;
  /** Authoritative draw identity; uploaded GLTF node names cannot masquerade as another actor. */
  bodyObject(id:string):THREE.Object3D|null{return this.views.get(id)?.rig.holder??null;}
  private templates: Template[] = [];
  private bodyTemplates:ReadonlyMap<string,Template>=new Map();
  setBodyTemplates(templates:ReadonlyMap<string,Template>){this.bodyTemplates=templates;}
  private parts = new Map<string, Part>();
  private fixtureHandling = new Map<string, import('../../engine/world/catalog.ts').Handling>();
  setFixtureHandling(handling: Record<string, import('../../engine/world/catalog.ts').Handling>) {
    this.fixtureHandling = new Map(Object.entries(handling));
  }
  private flights: Flight[] = [];
  private readingActors = new Set<string>();
  private climbs: { id: string; path: [number, number, number][] }[] = [];

  private heldPictureFactory?: HeldPictureFactory;
  private readonly heldPictures = new Map<string, Map<string, {key:string; picture:HeldPicture; hand:'left'|'right'}>>();
  setHeldPictureFactory(factory: HeldPictureFactory | undefined) { this.clearHeldPictures(); this.heldPictureFactory = factory; }
  private clearHeldPictures(id?: string) { for (const [actor, pictures] of this.heldPictures) if (id === undefined || id === actor) { for (const p of pictures.values()) p.picture.dispose(); this.heldPictures.delete(actor); } }

  private readonly humanPresets: boolean;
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
  private syncAppearance(v:View,key:string|undefined){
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

  /** Create/destroy rigs to match the world and take a first snapshot. */
  reset(world: WorldState) {
    this.clear();
    this.onTick(world);
  }

  private make(id: string, s: Snap, activity: string,publicSoulKey?:string,bodyModel?:string, sourceOnly = false): View {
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
    this.views.set(id, v); if (this.views.size > 1) void hugReady();
    if(!bodyModel)this.syncAppearance(v,publicSoulKey);
    return v;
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
        const s: Snap = { p: [...e.pose.p], yaw: e.pose.yaw, walkW: 0, walkT: 0, idleT: (e.id.length * 0.37) % 1, sitW: base === 'sit' ? 1 : 0, warmW: act === 'warm' ? 1 : 0, expressionT: world.tick * DT, pose: NEUTRAL, hands: copyHands(e.human.hands), pr: null };
        const key=(e.human as {soul?:unknown}).soul;
        v = this.make(e.id, s, act,typeof key==='string'?key:undefined);
        v.base = base;
        // A live/lab view joining an already active wave has no certified onset.
        // Retain full attained weight, as replay does for a pre-window wave.
        if(act==='wave'){v.waveEvents=[{start:world.tick*DT-WAVE_BLEND_SECONDS}];v.waveSamples=[{}];v.waveClock=world.tick*DT;}
        v.grip = e.human.grip?.entity;
        v.gripSlot = e.human.grip?.slot;
        v.cur.pose = v.prev.pose = this.postureGoal(v, e, world, false);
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
        const human=e.human,owner=human.hands?.left||human.hands?.right||human.grip||human.handHold||human.rps||human.heldItemsV1?.left||human.heldItemsV1?.right||human.on;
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
      if(v.handActuator&&!e.human?.handActuator)v.lastHandActuator=v.handActuator;else if(e.human?.handActuator)v.lastHandActuator=undefined;
      v.handActuator=e.human?.handActuator;v.handActuatorTime=world.tick*DT;v.watering=e.human?.wateringV1;v.wateringTime=world.tick*DT;v.letGo=e.human?.letGoV1;v.letGoTime=world.tick*DT;v.cup=e.human?.cupV1;v.cupTime=world.tick*DT;v.transfer=e.human?.handTransferV1;v.transferTime=world.tick*DT;
      v.itemPose=itemPoseOf(e.human?.itemTransferV1,e.human?.heldItemsV1,world.tick,DT);
      v.handHold=e.human?.handHold;v.rps=e.human?.rps;v.hgTick=world.tick;v.hgDt=DT;{const q=v.handHold?world.entities[v.handHold.with]:undefined;v.holdP=q?new THREE.Vector3(...q.pose.p):undefined;}
      v.sleepPose = e.human?.sleepPose;
      v.base = base;
      v.propWanted = (e.human as { prop?: string }).prop;
      v.nativeHands = undefined; v.strum = undefined;
      v.heldEntries = undefined; // old tick input makes no claim about native held metadata
      v.consumeMove = undefined;
      v.instrument=(e.human as {instrument?:string}).instrument;v.game=recordedGame((e.human as {game?:unknown}).game)??undefined;v.gameTick=world.tick;v.gameDt=DT;
      v.gait = chooseGait(v.gait, v.speed, world.tick * DT, act === 'jog' || act === 'run'); v.running = v.gait.running;
      v.grip = e.human.grip?.entity;
      v.gripSlot = e.human.grip?.slot;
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
        // lying / getting up (prone.ts): the posture waits kneeling, so stand_with_load blends out of a kneel
        pose: PRONE_ACTS.has(act) && v.dims ? { drop: kneelDrop(v.dims), bend: 0, rise: 0, kneel: 1 } : approach(c.pose, this.postureGoal(v, e, world, walking), POSE_BLEND),
        hands: copyHands(e.human.hands),
        pr: this.proneGoal(v, e, world, c.pr, false),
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
    this.trackParts((id) => world.entities[id]);
  }

  /**
   * Where the body should be (posture.ts) for this tick's hand targets: the engine's published hand
   * points, else each arm's grip slot point on the gripped part (from a standing shoulder estimate).
   * Seated people and people without targets stand neutral.
   */
  private postureGoal(v: View, e: Entity, world: WorldState, walking: boolean): Posture {
    const d = v.dims;
    if (!d || SEATED.has(v.base) || v.frame?.kind === 'ladder') return NEUTRAL;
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
      // Soul Actions 34: the free hand on a tap's valve (chest height) asks nothing of the body; only the can hand leans it
      if (hands.left && !e.human?.wateringV1) ts.push(toBody(hands.left[0], hands.left[1], hands.left[2], -1));
      if (hands.right) ts.push(toBody(hands.right[0], hands.right[1], hands.right[2], 1));
    } else if (v.grip && v.gripSlot !== STATION_SLOT) {
      const part = world.entities[v.grip];
      if (part) {
        for (const side of [-1, 1]) {
          const sh = new THREE.Vector3(o[0] + c * (d.sh.f) - s * side * d.shHalf, o[1] + d.pivotH + d.sh.up, o[2] + s * d.sh.f + c * side * d.shHalf);
          const out = new THREE.Vector3();
          const r = slotPoint(part, v.gripSlot ?? '', sh, o[1], out, this.fixtureHandling.get(part.def));
          if (r === false) continue;
          if (r === undefined && !boxNearest(part, sh, out)) continue;
          ts.push(toBody(out.x, out.y, out.z, side));
        }
      }
    }
    if(v.itemPose?.transfer&&!v.handActuator){
      // Opted-in item transfer: one posture toward the fixed grasp / placement point, on the reach hump; standing
      // before and after it. Solving against the moving hand hopped between grid minima and popped at its ends.
      const r=v.itemPose.posture;
      if(!r)return NEUTRAL;
      // entry 43: 'lean' (hips, little knee): a shorter body set a mug on a 0.75 m table in a 0.26 m squat with 'hips'
      const q=solvePosture(d,[toBody(r.target[0],r.target[1],r.target[2],r.hand==='left'?-1:1)],'lean');
      return {drop:q.drop*r.k,bend:q.bend*r.k,rise:q.rise*r.k,kneel:q.kneel*r.k};
    }
    // Entry 43: a handle-held vessel's fill or pour leans toward its one fixed hold point (under the tap, over the cup),
    // eased with the hand on the stage's own clock ('hips', as 34's per-frame solve: 'lean' squatted 0.16 m under a
    // 1.33 m hold close to the chest). A hold well above the hips (a kettle over a cup) is a standing hold: at most a small
    // lean ('walk': ≤ 25°, ≤ 8 cm); 'hips' squatted a taller body 12 cm to keep the kettle hand off its chest (take 5).
    // Solved per frame against the moving hand it hopped between grid minima:
    // a 0.26 m one-frame dip as the kettle hand passed 1.2 m on its way up to a pour.
    // Soul Actions 44: a mug at the lips or under a tap asks nothing of the body while drinking (it is brought to the
    // mouth, the mouth is not brought to it); under a tap the body leans a little toward the hold, on the frame's own ease
    // ('stand', entry 33's reach at or above the hips: under 'walk' the knees bent and the hips went back at the basin)
    if(v.cup&&!walking){const m=v.cup,c=cupFrame(m,(v.cupTime??0)-m.startTick*DT);if(m.stage==='drink'||!m.hold)return NEUTRAL;
      const k=(c.a==='hold'?1-c.k:0)+(c.b==='hold'?c.k:0),t=toBody(m.hold[0],m.hold[1]+MUG.wrapUp,m.hold[2],m.hand==='left'?-1:1),q=solvePosture(d,[t],'stand');
      return {drop:q.drop*k,bend:q.bend*k,rise:q.rise*k,kneel:q.kneel*k};}
    if(v.watering&&!v.handActuator&&!walking){const m=v.watering,k=wateringFrame(m,(v.wateringTime??0)-m.startTick*DT).right,t=toBody(m.hold[0],m.hold[1],m.hold[2],1),q=solvePosture(d,[t],t.up>d.hipH+0.15?'walk':'hips');return {drop:q.drop*k,bend:q.bend*k,rise:q.rise*k,kneel:q.kneel*k};}
    // A hand actuator whose hand points are all at or above the hip joints is a standing reach: lean, never dip.
    // Entry 40: doors too (a door's knob at 1.04 m is above every rig's hips). Entry 31's close from the push side stands 3 cm
    // farther from the leaf for wall clearance; under `knees` that 0.63 m push dipped the hips 0.17 m (0.086 before 31).
    // A latch below the hips keeps its small bend (`knees`).
    const style = styleFor(v.activity, walking), standing = style === 'knees' && !!v.handActuator && ts.length > 0 && ts.every((t) => t.up >= d.hipH);
    // entry 43: taking or putting a handle-held thing (a kettle) leans like the vessel stages: 'hips' flickered its hips 4 cm
    // A carrier is planned for LOAD_REACH, both its hands: the free search stopped its shoulders where the far hand of a held
    // beam fell up to 4 cm short of its contact. A walking carrier is planned as a standing one: the walk's own limits (8 cm, 25 degrees)
    // left that hand up to 8 cm short, and the hands stay on the load before the gait keeps its shape.
    const carried = v.carryWeight !== undefined && !!hands && !!(hands.left || hands.right);
    const pz = carried ? loadPosture(d, ts, LOAD_REACH) : solvePosture(d, ts, v.transfer && v.transfer.endTick === undefined && v.activity === 'reach' && !walking ? 'lean' : standing ? 'stand' : style);
    // A low latch may need a small bend as well as a hand reach. Ease the whole
    // solved posture on the same timeline so the torso cannot pop in/out.
    if(v.handActuator){const k=handActuatorFrame(v.handActuator,(v.handActuatorTime??0)-v.handActuator.startTick*DT).weight;for(const key of ['drop','bend','rise','kneel'] as const)pz[key]*=k;}
    // entry 43: a take's or put's posture rises over its reach and settles over the hand's way back (a hump, as 29's item
    // reach): at the put's full arm weight from its first frame the free arm swung 0.099 m in one sample as the bend
    // switched on; and once a take has ended the hand hangs at its carry point and asks nothing of the body (held at full
    // weight, a full kettle at the side kept a body 8 cm down, standing and walking, until the next put popped it up)
    if(v.transfer){const ts=(v.transferTime??0)-v.transfer.startTick*DT,r=v.transfer.reach,k=v.transfer.endTick!==undefined&&v.transfer.mode==='take'?0:ts<r?smooth(ts/r):1-smooth((ts-r)/r);for(const key of ['drop','bend','rise','kneel'] as const)pz[key]*=k;}

    // on a frame's bracing: crouch / bend on the rod, never kneel or rise onto the toes
    const weight = v.carryWeight;
    const blended = weight === undefined ? pz : {drop:pz.drop*weight, bend:pz.bend*weight, rise:pz.rise*weight, kneel:pz.kneel*weight};
    return v.frame?.kind === 'stance' ? { ...blended, kneel: 0, rise: 0 } : blended;
  }

  /**
   * Prone layer (prone.ts) for this tick: in a prone activity the rise coordinate from the engine's `phaseK` (exact),
   * else its phase clock (`v.age`; a take frame without phaseK has no clock, `settled`: the phase's end pose), the body
   * turn from the engine's lying heading (`proneYaw`; else searched), and the torso pitch that brings the shoulders
   * within reach of the engine's hand points; after it the last pose, fading out over 0.4 s while the posture layer
   * takes over (humans.ts pose blends the bones).
   */
  private proneGoal(v: View, e: Entity, world: WorldState, cur: ProneState | null, settled: boolean): ProneState | null {
    const d = v.dims, act = v.activity;
    if (!d) return null;
    if (e.human?.sleepPose) {
      v.proneEng = undefined;
      return sleepGoal(e.human.sleepPose, e.pose.yaw);
    }
    if (PRONE_ACTS.has(act)) {
      const k = e.human?.phaseK, turn = engineTurn(e.pose.yaw, e.human?.proneYaw);
      v.proneEng = { turn, k };
      const clock = riseOf(act, settled ? 1e6 : v.age, k), prev = settled ? null : cur;
      // getting up the body follows the engine's rise (smooth(phaseK); the fallback clock without it) but may wait for
      // the load it holds, never ahead of the engine and never back down (this rig's arms are not the engine's cylinder)
      const rising = act === PRONE_ACTIVITY.pushUp || act === PRONE_ACTIVITY.kneelUp;
      const rLo = rising && prev ? Math.min(prev.r, clock) : clock, rHi = rising && prev ? Math.min(clock, prev.r + RISE_STEP) : clock;
      const c = Math.cos(e.pose.yaw), s = Math.sin(e.pose.yaw), o = e.pose.p;
      const ts = handList(e.human?.hands ?? {}).map((q): Target => {
        const rx = q[0] - o[0], rz = q[2] - o[2];
        return { f: rx * c + rz * s, lat: -rx * s + rz * c, up: q[1] - o[1] };
      });
      // a turned body must still lie on the deck: installed sheets whose top is the level they lie on
      const decks = Object.values(world.entities).filter((q) => q.phase === 'installed' && q.def.startsWith('plywood') && Math.abs(q.pose.p[1] + (CATALOG[q.def]?.size[1] ?? 0) - o[1]) < 0.03 && !q.pose.roll && !q.pose.pitch);
      const onDeck = (f: number, lat: number) => {
        const x = o[0] + f * c - lat * s, z = o[2] + f * s + lat * c;
        return decks.some((q) => {
          const sz = CATALOG[q.def].size, dx = x - q.pose.p[0], dz = z - q.pose.p[2], qc = Math.cos(q.pose.yaw), qs = Math.sin(q.pose.yaw);
          return Math.abs(dx * qc + dz * qs) <= sz[0] / 2 + 1e-6 && Math.abs(-dx * qs + dz * qc) <= sz[2] / 2 + 1e-6;
        });
      };
      const g = solveProne(d, ts, rLo, rHi, onDeck, prev ?? undefined, turn);
      const next = approachProne(prev, { r: g.r, bend: g.bend, turn: g.turn, yaw: 0, w: 1, slide: g.slide }, POSE_BLEND, turn !== undefined);
      return { ...next, yaw: e.pose.yaw + next.turn };
    }
    v.proneEng = undefined;
    return cur && cur.w > 0 ? { ...cur, w: Math.max(0, cur.w - POSE_BLEND) } : null;
  }

  /** Keep the last two poses of every gripped part (and forget parts nobody grips). */
  private trackParts(get: (id: string) => Entity | undefined) {
    const held = new Set<string>();
    for (const v of this.views.values()) if (v.grip) held.add(v.grip);
    for (const id of this.parts.keys()) if (!held.has(id)) this.parts.delete(id);
    for (const id of held) {
      const e = get(id);
      if (!e) continue;
      const pose: Pose = { p: [...e.pose.p], yaw: e.pose.yaw, pitch: e.pose.pitch ?? 0, roll: e.pose.roll ?? 0 };
      const was = this.parts.get(id);
      this.parts.set(id, { def: e.def, prev: was?.def === e.def ? was.cur : pose, cur: pose });
    }
  }

  /**
   * Random-access pose for take replay: set every rig straight from a sampled frame (no tick
   * history, so scrubbing backwards or jumping gives the same picture as playing through; sit is
   * therefore fully in or out, at the default seat height — takes carry no fixtures; postures are
   * solved for the frame without the 0.4 s blend).
   * Rigs for ids missing from `frame` are removed. Follow with `render(1, reach)`.
   */
  setFrame(frame: SampledHuman[], t: number, parts: Record<string, Entity> = {}, rigBudget?:RigCreationBudget) {
    if (!this.templates.length&&!this.bodyTemplates.size) return;
    const seen = new Set<string>();
    const world = { entities: parts } as unknown as WorldState;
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
        v=this.make(f.id, { p: [...f.p], yaw: f.yaw, walkW: 0, walkT: 0, idleT: 0, sitW: 0, warmW: 0, expressionT: t, pose: NEUTRAL, hands: {}, pr: null }, act,f.publicSoulKey,f.bodyModel);if(rigBudget)rigBudget.remaining--;
      }
      if(!v)continue;
      if(!f.bodyModel&&v.rig.template===wanted)this.syncAppearance(v,f.publicSoulKey);
      const walkDur = v.rig.walk.getClip().duration, idleDur = v.rig.idle.getClip().duration;
      v.activity = act;
      if(v.handActuator&&!f.handActuator)v.lastHandActuator=v.handActuator;else if(f.handActuator)v.lastHandActuator=undefined;
      v.handActuator=f.handActuator;v.handActuatorTime=f.handActuatorTime;v.watering=f.watering;v.wateringTime=f.wateringTime;v.letGo=f.letGo;v.letGoTime=f.letGoTime;v.cup=f.cup;v.cupTime=f.cupTime;v.transfer=f.transfer;v.transferTime=f.transferTime;
      v.itemPose=f.itemPose; v.formPress=formPresses(f.formPress); v.pointAim=pointAimOf(f.pointAim); v.pointAimTime=f.pointAimTime; v.gestureHand=f.gestureHand; v.loopHand=f.loopHand; v.moveHand=f.moveHand; v.handAt=f.handAt; v.otherAt=f.otherAt; v.takenAt=f.takenAt; v.given=f.given; v.reaches=f.reaches; v.lows=f.lows; v.onBeat=f.onBeat; v.gestureSpan=f.gestureSpan; v.gestureSpanTime=f.gestureSpanTime;
      v.sleepPose = f.sleepPose;
      v.shore = f.shore;
      v.shoreTime = f.shoreTime;
      v.waterTransition = f.waterTransition;
      v.base = base;
      v.grip = f.grip;
      v.gripSlot = f.gripSlot;
      v.carryWeight = f.carryWeight; v.stoop = f.stoop; v.pedals = f.pedals; v.rounds = f.rounds; v.under = f.under; if (v.stroke = f.stroke) void strokeReady();
      v.on = f.on;
      v.frame = frameCtx(f.on, act, (id) => parts[id], this.climbs);
      v.holdLine = f.holdLine; v.holdTime = f.holdTime;
      const seatHeight = seatPlan?.activity === 'stand-up' ? f.seatOrigin?.height ?? f.seatHeight : f.seatHeight;
      v.seat = act==='cycle'?BIKE_SADDLE:SEATED.has(base)&&!f.on&&!f.grip&&typeof seatHeight==='number'&&Number.isFinite(seatHeight)&&seatHeight>0&&seatHeight<=1.2?seatHeight:SEAT_DEFAULT;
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
      v.seatPlan = seatPlan; v.seatGlide = f.seatGlide; v.layGlide = f.layGlide && !f.on && !f.grip && !f.handHold && !f.sleepPose ? f.layGlide : undefined; v.layBy = f.layBy; v.layBeside = f.layBeside; v.layIn = f.layIn; if (f.layIn || f.layGlide?.edge) void insideReady();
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
      v.handHold = f.handHold; v.rps = f.rps; v.hgTick = f.handGameTick; v.hgDt = f.handGameDt; v.holdP = undefined;
      v.dist = f.walkDist;
      const water=!!waterMotionAt(f.id,act,f.shoreTime??t,f.shore)&&!f.hands?.left&&!f.hands?.right&&!f.grip&&!f.on;
      const transition=f.waterTransition,targetWeight=transition?.weight??1,priorWater=transition?.origins.reduce((sum,x)=>sum+(x.pose?x.weight:0),0)??0;
      const free=!f.hands?.left&&!f.hands?.right&&!f.grip&&!f.on;
      const waterWeight=free?clamp01((water?targetWeight:0)+(1-targetWeight)*priorWater):0;
      const walk = SEATED.has(base) ? 0 : f.walk * (1-waterWeight);
      const e = { id: f.id, def: 'human', kind: 'human', pose: { p: f.p, yaw: f.yaw }, human: { activity: act, level: 0, hands: f.hands, proneYaw: f.proneYaw, phaseK: f.phaseK, sleepPose: f.sleepPose, wateringV1: f.watering } } as unknown as Entity;
      const snap: Snap = {
        p: [...f.p],
        yaw: f.yaw,
        walkW: walk,
        walkT: ((f.walkDist / v.rig.template.walkSpeed) % walkDur + walkDur) % walkDur,
        idleT: (t + (f.id.length * 0.37) % 1) % idleDur,
        sitW: base === 'sit' ? 1 : SEATED.has(base) ? 0.5 : 0, // sit-down / stand-up: halfway (no timing here)
        expressionT: t,
        warmW: 0, // no fire position in a take frame
        pose: this.postureGoal(v, e, world, walk > 0.5),
        hands: copyHands(f.hands),
        pr: null,
      };
      v.age = 0;
      snap.pr = this.proneGoal(v, e, world, null, true);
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
    this.parts.clear(); // random access: no tick history, so prev = cur
    this.trackParts((id) => parts[id]);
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
  render(alpha: number, reach?: Reach) {
    PLAY_MOTION.value.set(0, 0, 0, 0); // empty playground seats hang at rest; riders set theirs below
    this.players.length = 0;
    for (const [id, v] of this.views) if (v.activity === 'play-piano' || (v.activity === 'play-music' && v.instrument === 'drums')) this.players.push({ id, p: v.cur.p, kind: v.activity === 'play-piano' ? 'piano' : 'drums' });
    this.poseFrame++; const st = this.poseStats; st.posed = st.skipped = st.shown = st.entered = st.held = st.late = 0;
    this.drawing = { alpha, reach }; const now = this.posedNow = this.dueNow();
    for (const v of this.views.values()) {
      const due = now.has(v);
      // A resumed pose needs fresh matrices throughout reconstruction, including ground fitting.
      if (due) { v.held = false; this.pose(v, alpha, reach); v.placed = placeOf(v, alpha); v.posedOnce = true; st.posed++; } else { v.diag = v.told = undefined; st.skipped++; } // (what was read of its last pose is not this draw's)
      v.held = !due && v.out! > BODY_R; if (v.held) st.held++; else if (!due) this.takeAlong(v, alpha);
      for (const item of this.heldPictures.get(v.rig.holder.name)?.values() ?? []) item.picture.object.visible = v.rig.holder.visible;
    }
    // the dock shows one bicycle fewer for each one out under a rider (decorative-motion 'dock-bike')
    let out = 0; for (const v of this.views.values()) if (v.bike?.visible) out++; PLAY_MOTION.value.w = out;
  }

  private pose(v: View, alpha: number, reach?: Reach, sourcePose = false) {
    const a = v.prev, b = v.cur, h = v.rig.holder;
    // Animation bindings capture original values when activated. Reset before activating any clip so random-access
    // evaluation cannot capture a previous procedural layer as the next clip's reference pose (#6913: a frame that skips
    // this reset starts no clip and stops none; one that would resets below, before the mixer applies).
    // Transition layouts change the lowest torso vertex; a prior-pose shortlist is not a valid contact sample.
    if(v.postureChange)v.restCache=undefined;
    const nativeHandOwner=!!(a.hands.left||a.hands.right||b.hands.left||b.hands.right||v.itemPose||v.handActuator);
    const pointFree=!!v.pointAim&&!nativeHandOwner&&!v.formPress?.length&&!v.itemPose&&!v.handActuator&&!v.lastHandActuator&&!v.transfer&&!v.watering&&!v.cup&&!v.letGo&&!v.handHold&&!v.rps&&!v.propWanted&&!v.prop?.obj.visible&&!v.instrument&&!v.grip&&!v.on;
    const clipHistoryReset=!!v.clipOrigin&&!v.speaking&&!v.instrument&&!v.propWanted&&!v.prop?.obj.visible&&!v.itemPose&&!v.handActuator&&!v.transfer&&!v.watering&&!v.cup&&!v.letGo&&!v.lastHandActuator&&!v.handHold&&!v.rps&&!v.grip&&!v.on&&!v.formPress?.length&&v.cur.walkW<.01&&v.cur.sitW===0&&postureKind(v.activity,v.base)==='stand'&&postureKind(v.clipOrigin.sample.activity??'idle',v.clipOrigin.sample.baseActivity)==='stand';
    const plainIdle=v.activity==='idle'&&!pointFree&&!v.postureChange&&!clipHistoryReset&&!(v.heldArmKnown!==undefined&&(heldArmBinding(v)!==undefined||v.heldEntries===undefined));
    const seatReset=!!v.seatSample&&!v.itemPose&&!v.handActuator&&(SEATED.has(v.base)||!!v.seatPlan&&v.seatSample.postureChange!.age<v.seatPlan.end+ACT_BLEND);
    const mixReset=(!nativeHandOwner || seatReset) && !plainIdle;
    if(mixReset){
      clipsAnew(v.rig.mixer,v.rig.idle,v.rig.walk,v.clipReference??[]);v.layered=false;v.mixOrder=undefined;
    }
    h.position.set(a.p[0] + (b.p[0] - a.p[0]) * alpha, a.p[1] + (b.p[1] - a.p[1]) * alpha, a.p[2] + (b.p[2] - a.p[2]) * alpha);
    let yaw = lerpAngle(a.yaw, b.yaw, alpha);
    const engineYaw = yaw;
    // prone receiver (prone.ts): the lying / rising body may be turned about S toward the hands
    const pr = lerpProne(a.pr, b.pr, alpha);
    // library clips (clip-library.ts): what this body plays now, and what it played just before (crossfade)
    const tSec0 = lerp(a.expressionT, b.expressionT, alpha);
    const lib = this.libraryPlan(v, b, tSec0);
    const proneW = !lib.sleep && pr && v.dims && v.spine && v.legs.length >= 2 ? pr.w : 0;
    if (proneW > 0) yaw = lerpAngle(yaw, pr!.yaw, proneW);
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
    const opening=v.handActuator?.opening;
    const slide=v.handActuator?.slide;
    // pulling a door toward you or a drawer out, the body steps backwards
    const backwards=(opening&&opening.side*(opening.to-opening.from)<0)||(!!slide&&slide.to>slide.from);
    walk.time=backwards?(walk.getClip().duration-wt%walk.getClip().duration)%walk.getClip().duration:wt;
    idle.time = b.idleT;
    // Body activity layer (activity-poses.ts): free hands only (engine hand points / grips win), never on a frame or prone.
    const tSec = lerp(a.expressionT, b.expressionT, alpha);
    const recordedPress = !!v.formPress?.some(p=>p.current!==false);
    const engineHands = !!(b.hands.left || b.hands.right || a.hands.left || a.hands.right);
    const freeBody = !v.grip && !v.on && !fp && proneW === 0 && !v.sleepPose;
    // Shared Wave eases from its recorded onset and lowers from the attained
    // pose at a stop. Native hand/seat/walk owners keep the final authority.
    const waveReturn=(v.waveSamples?v.waveSamples.some(s=>s.released!==undefined):(v.prevAct==='wave'&&(v.since??Infinity)<WAVE_BLEND_SECONDS)) && (v.activity==='idle'||v.activity==='sit'||v.base==='sit'||GAIT_ACTS.has(v.activity)) && freeBody && !v.handHold && !v.rps;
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
    const pianoRelease=v.activity!=='play-piano'&&(v.prevAct==='play-piano'||v.prevAct==='play-music'&&(v.prevInstrument==='piano'||v.prevInstrument==='keyboard'))&&v.since!==undefined&&v.since<PIANO_FADE;
    // #5624: a one-off gesture is drawn from the record and the clock only, never from a frame drawn before: its age
    // (`since`, #6912) is the clock less the take's record of its start (`gestureSpan`); a bow's or a point's return to
    // rest over GESTURE_RETURN is the clock less its end (cut where it was interrupted). A take without that record (an
    // old recording) gives the age from its history; a bow or a point with neither began before this page joined, and
    // is drawn idle.
    const span=v.gestureSpan&&v.gestureSpanTime!==undefined&&v.gestureSpanTime>=v.gestureSpan.start&&RETURNS.has(v.gestureSpan.activity)?v.gestureSpan:undefined;
    const spanNow=v.gestureSpanTime??0;
    const back=(v.activity==='idle'||v.activity===v.base&&v.base.startsWith('sit'))&&span&&spanNow>=span.end?(spanNow-span.end)/1e6:-1, gestureBack=back>=0&&back<GESTURE_RETURN;
    const drawnAct=RETURNS.has(v.activity)&&v.since===undefined?'idle':v.activity;
    const meetsOf=({start,meets:m}:GestureSpan)=>m&&{meets:{contact:(m.contact-start)/1e6,leaves:(m.leaves-start)/1e6,end:(m.end-start)/1e6,...(m.at?{at:m.at,up:(m.at[1]-h.position.y)/(v.dims?v.dims.pivotH+v.dims.sh.up:1.34)}:{})}}, meets=span&&meetsOf(span);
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
    const armsFree = w < 0.5 || v.activity === 'reach' && !!v.handAt;
    const act1: ActivityFrame | null = !(recordedPress && v.activity === 'operate') && freeBody && !engineHands && armsFree && !waveClip && !interactClip && (!clipBody || styled) && !lib.sleep && lib.rise === undefined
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
      && a.sitW === 0 && b.sitW === 0 && !v.handHold && !v.rps && !v.partner && !v.propWanted && !v.prop?.obj.visible
      && !v.shore && !v.waterTransition?.origins.some(origin=>origin.pose!==null) && !v.transfer && !v.watering && !v.cup && !v.letGo && !v.instrument;
    const floorTransition = !!floorChange && (!!pn || floorAnchor) && floorKinds.some(kind=>kind==='back'||kind==='front')
      && floorKinds.every(kind=>['stand','back','front'].includes(kind)) && freeContactBody;
    const own = floorTransition || freeBody && !engineHands && armsFree && !waveClip && !interactClip && !lib.sleep && lib.rise === undefined && !letGo && !fluteRelease && !gestureBack && !pianoRelease && !waveActive;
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
    } else if (act && act.hop > 0 && b.sitW === 0) h.position.y += act.hop;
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
    // A hand actuator's reach out of an idle gesture (hand at the hair, folded arms): the gesture fades out over the reach
    // while the arm travels from it to the target. It was cut on the first actuator frame (engine hands, idleBlend 0): the
    // hand dropped from the hair to the hip in one frame, 0.747 m per 50 ms (entry 33, neon switch-off).
    const reachS = v.handActuator ? (v.handActuatorTime ?? tSec) - v.handActuator.startTick * DT : 0;
    const handoff = v.handActuator ? handActuatorFrame(v.handActuator, reachS) : null;
    // Over GESTURE_FADE, not the 0.65 s reach: folded arms opening in 0.65 s still swung the free hand 0.13 m per 50 ms (0.084 over 1.2 s).
    const transferS = v.transfer ? (v.transferTime ?? tSec) - v.transfer.startTick * DT : -1;
    // Soul Actions 34: an idle gesture fades out the same way over a hand-held item's reach (take_item / put_item)
    const reachFade = v.handActuator && v.handActuator.abortedAt === undefined && reachS >= 0 && reachS < GESTURE_FADE ? 1 - smooth(reachS / GESTURE_FADE)
      : v.transfer && transferS >= 0 && transferS < GESTURE_FADE ? 1 - smooth(transferS / GESTURE_FADE) : 0;
    // Idle variety also plays on into a walk start (scaled by 1 − walk weight, so it fades out with the walk's ease).
    // An opted-in item transfer (lantern, bowl) keeps its own clock (presentation.ts): idle variety plays on through its
    // turn and fades out over a pick-up from the reach start, as a hand actuator's does; 0 while an item is held.
    const itemReach = !!v.itemPose && v.activity === 'reach';
    // Entry 36: likewise a singer's reach for the mic out of an idle gesture that had begun while she turned to it: the
    // gesture fades out over GESTURE_FADE from the singing's start, at the onset level it had then (it was cut: 0.175 m
    // per 50 ms in take 3), while the arm eases onto the mic
    const singFade = v.activity === 'sing' && v.singOnset !== undefined && (v.since ?? 9) < GESTURE_FADE ? 1 - smooth((v.since ?? 9) / GESTURE_FADE) : 0;
    // entry 35: a hand game holds idle gestures off, fading them out from its start and back in after it (no pop at a
    // join, a count's start or a release); rps keeps the variety layer for that fade
    const reachOpen = (v.activity === 'reach' || v.activity === 'operate') && v.restAgeAtReach !== undefined && v.since !== undefined ? 1 - smooth(v.since / GESTURE_REACH) : 0;
    const hgOff = handGameSuppress(v), gT = handGameGestureClock(v, tSec);
    // Entry 4: carry reach/release converges to the same idle clip underneath the IK.
    // Otherwise an idle variation (e.g. hands on hips) appears in one frame at release end.
    const carryIdle = v.carryWeight !== undefined, idleShare = carryIdle ? 1 - v.carryWeight! : 1;
    // Entry 7 (frisbee clear-v1): the arms lower out of the game on its own recorded clock; idle variety fades in under them
    const gameBlend = v.game?.flightPolicy === 'clear-v1' ? gameArmBlend(v.game, v.gameTick ?? 0, v.gameDt ?? .05) : 1;
    const gameShare = v.activity === 'idle' || v.game?.flightPolicy !== 'clear-v1' ? 1 : 1 - gameBlend;
    const idleFree = !v.stroke && (recordedPress || waveActive || v.activity === 'idle' || gameBlend < 1 || carryIdle || itemReach || reachOpen > 0 || GAIT_ACTS.has(v.activity) || ((v.activity === 'operate' || v.activity === 'reach') && reachFade > 0) || singFade > 0 || (v.activity === 'rps' && hgOff < 1)) && b.sitW === 0 && (!engineHands || carryIdle || reachFade > 0 || (v.itemPose?.idleBlend ?? 0) > 0) && (freeBody || carryIdle) && !lib.cur && !lib.posture && !lib.fromGround;
    // Entry 43 (entry 41's M04 finding): a let-go before a reach fades the gesture out on its own clock; the reach after
    // it then fades none of its own (its gesture is already gone), and the act's own return of the idle (after the arm is
    // down) still applies. A reach with no let-go keeps the fade over the reach. A put of a handle-held item starts
    // holding it (no gesture): its reach never lets one in (34's fade let folded arms in at full weight as the put began).
    const lg = v.letGo, lgS = lg ? (v.letGoTime ?? tSec) - lg.startTick * DT : Infinity;
    const driverStart = Math.max(v.handActuator?.startTick ?? -Infinity, v.transfer?.startTick ?? -Infinity, v.watering?.startTick ?? -Infinity, v.cup?.startTick ?? -Infinity, v.itemPose?.start ?? -Infinity);
    // the let-go is the newest record: fading out over it, then off for a second (the reach is about to start); a reach
    // that never comes lets the idle back in over TRANSFER_HANDOFF. A reach begun within that second after it is `letGone`.
    const letGoing = !!lg && lg.startTick >= driverStart, letGone = !!lg && !letGoing && (driverStart - lg.startTick) * DT <= lg.seconds + 1;
    // entry 44: a let-go fades the gesture out from the weight it had when the let-go began, not from full weight: right
    // after a kettle was put down its gesture was still fading back in (0.03), and a let-go for the next pick-up switched it
    // on at 0.99 in one frame (the free arm swung behind the back) before fading it out
    if (letGoing && v.letGoFrom?.tick !== lg!.startTick) v.letGoFrom = {tick: lg!.startTick, from: lgS < 0.25 && v.idleLast !== undefined ? v.idleLast : 1};
    const letIdle = !letGoing ? 1 : lgS < lg!.seconds ? (v.letGoFrom?.from ?? 1) * (1 - smooth(lgS / lg!.seconds)) : smooth((lgS - lg!.seconds - 1) / TRANSFER_HANDOFF);
    const fadeOut = letGone ? 0 : v.transfer?.mode === 'put' && transferS >= 0 && !handoff ? 0 : reachFade;
    // entry 43 (entry 41's M04 finding): after an opted-in put the arm goes back over the recovery first, then idle
    // gestures fade in over TRANSFER_HANDOFF (29 blended both over the same 1.2 s: folded arms swept in as the arm fell)
    if (v.itemPose?.releasedFor !== undefined) v.itemReleasedAt = tSec - v.itemPose.releasedFor;
    const relS = v.itemReleasedAt === undefined ? Infinity : tSec - v.itemReleasedAt;
    const putReturn = relS < ITEM_RECOVERY_SECONDS + TRANSFER_HANDOFF ? smooth((relS - ITEM_RECOVERY_SECONDS) / TRANSFER_HANDOFF) : 1;
    if (relS >= ITEM_RECOVERY_SECONDS + TRANSFER_HANDOFF) v.itemReleasedAt = undefined;
    // Entry 38: an actuator that hands the body over soon after its arm is down (a board stroke and its step back) keeps
    // the idle handoff fading in after it ends, instead of switching idle variety on at full weight (a 0.31 m palm jump, take 5)
    const after = !handoff && v.lastHandActuator ? handActuatorFrame(v.lastHandActuator, (v.handActuatorTime ?? tSec) - v.lastHandActuator.startTick * DT).idleBlend : 1;
    if (after >= 1) v.lastHandActuator = undefined;
    const idleHandoff = Math.min(putReturn, letGoing ? letIdle : v.itemPose ? (letGone && v.itemPose.take ? 0 : v.itemPose.idleBlend) : (handoff ? (reachS < 0 ? 1 : Math.max(handoff.idleBlend, fadeOut)) : v.transfer?.endTick !== undefined ? smooth(((v.transferTime ?? tSec) - v.transfer.endTick * DT) / TRANSFER_HANDOFF) : v.transfer && transferS >= 0 ? fadeOut : singFade > 0 ? singFade : after));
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
      // Entry 38: and never above the idle handoff of an actuator that just ended (a board stroke handing over to its step back)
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
    // entry 42 (take 6): a gesture fading out under a hand actuator's reach also slows its own clip to a stop over the fade:
    // a look-around raising the hand kept moving it at its own speed while the arm reached for a drawer knob (0.095 m per 50 ms
    // together). Clip time = the reach start + ∫(1 − fade) — the same pose and speed at the reach start, at rest by its end.
    const slowed = reachFade > 0 ? heldClip(reachS, GESTURE_FADE) - reachS : 0;   // (weight 0 once the fade is over: back on the clock unseen)
    if (variantA) libAt(gestureAction(v.rig, variant!.clip), variantW, variantTime(variant!.clip, h.name, gT + slowed));
    if (neutralW > 0) libAt(gestureAction(v.rig, 'Idle_Neutral'), neutralW, gT);
    if (neutralW + variantW > 1e-4) libAt(idleBodyAction(v.rig), neutralW + variantW, b.idleT);
    if (armsN > 0) libAt(armsAction(v.rig, 'Idle_Neutral'), armsN, tSec);
    if (armsV > 0 && gv) libAt(armsAction(v.rig, gv.clip), armsV, variantTime(gv.clip, h.name, tSec + slowed));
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
    const part = v.grip ? this.parts.get(v.grip) : undefined;
    const gripping = !hasHands && !!((reach || part) && v.grip && v.arms.length);
    const gait = sitW > 0 ? null : this.gaitOf(h.position,v);
    // A grounded cosmetic layer yields to every existing support/locomotion/grip pose.
    const expression = !lib.cur && w < .05 && sitW === 0 && warmW === 0 && !v.grip && !v.on && !gait && !fp && proneW === 0 && pz.kneel === 0 && pz.bend < .1
      ? expressionAt(h.name,v.activity,lerp(a.expressionT,b.expressionT,alpha),hands,this.stationBeat) : null;
    const water=!lib.water&&!hasHands&&!gripping&&!v.grip&&!v.on&&!gait&&!fp&&proneW===0&&sitW===0&&warmW===0&&!posed?waterMotionAt(h.name,v.activity,v.shoreTime??lerp(a.expressionT,b.expressionT,alpha),v.shore):null;
    const gaze = v.gaze && !v.cup ? v.gaze.prev + (v.gaze.cur - v.gaze.prev) * alpha : 0;
    const waterOrigins=!lib.water&&!hasHands&&!gripping&&!v.grip&&!v.on&&!gait&&!fp&&proneW===0&&sitW===0&&warmW===0&&!posed&&v.waterTransition&&v.waterTransition.weight<1?v.waterTransition.origins:[];
    const waterFrom=waterOrigins.some(x=>x.pose!==null);
    // a carried item (engine human.prop) shows in the hand whenever it is set; an activity's own prop while it runs
    // #10451: only what draws the thing itself (an old item record, an instrument's pose, hands given by the engine) stands
    // in for its picture. Whatever else the body does, the thing it holds is drawn, as itself.
    const drawsHeld=!!(hasHands || v.itemPose || v.handActuator || v.transfer || v.watering || v.cup || v.letGo || v.lastHandActuator || v.instrument);
    const armsElsewhere=!!(gripping || v.grip || v.on || proneW || lib.sleep || fp || v.sleepPose);
    const heldArmBlocked=!!(drawsHeld || armsElsewhere || v.handHold || v.rps || v.formPress?.length);
    const canonicalHeld = this.prepareHeld(v,drawsHeld);
    // An observed empty native hand set cannot be replaced by a generic activity-default plate/book/tool.
    // Explicit instrument owners are independent; legacy worlds without a held observation keep their defaults. Who reads with empty hands
    // reads one of a thing's own books, before it (#11938, at-a-thing.ts `bookOf`): that open book is drawn, from the thing and back into it.
    const brings = v.formPress?.find((p) => p.brings && tSec * 1e6 >= p.brings[0] && tSec * 1e6 < Math.min(p.brings[1], p.cut ?? Infinity));
    const propActivity=brings ? 'read' : act || clipBody || lib.cur ? v.activity : '';
    const propKind = !hasHands && !gripping && proneW === 0 ? act?.flute ? 'flute'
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
      && !water && !waterFrom && !lib.water && !gait && !posed && !runFallback && !gripping && !hasHands && !warmW
      && !act?.hop && !act?.feetOut && !act?.lying && !act?.pitch && !pn?.flat && !pn?.tilt && lib.rise===undefined && !clipBody;
    const footFit = !water && !waterFrom && !lib.water && sitW <= 0 && !gait && !fp?.feet && !posed && !runFallback && !gripping && !hasHands && (freeStandingContacts || ['idle', 'walk', 'run', 'jog'].includes(v.activity) || recordedPress && v.activity === 'operate');
    // #8856: a reach at the world's place keeps its feet fitted when its thing comes to the hand or leaves it: the knees hitched there.
    // #8874: and lets go of them over REACH_LEAN_OUT once it is left (a wave or a nod cuts it short), not in that frame
    const fitOut = v.prevReach ? 1 - smooth(v.prevReach[0].age / REACH_LEAN_OUT) : 0, fitHeld = !v.propWanted || v.activity === 'reach' && !!v.handAt;
    const freeFootFit = !water && !waterFrom && !lib.water && freeBody && sitW <= 0 && !gait && !posed && !runFallback && !gripping && !hasHands
      && !lib.posture && !lib.still && !act?.lying && !act?.pitch && !act?.ride && !act?.pairedContact && !v.handHold && !v.rps && (fitHeld || fitOut > 0);
    const carryFeet = carryIdle && hasHands && freeBody && sitW === 0 && !water && !waterFrom && !lib.water && !gait && !fp && !runFallback
      && !lib.posture && !lib.still && !act?.lying && !v.handHold && !v.rps && !v.partner && !v.propWanted && !v.shore;
    const handGame = handGameActive(v) && freeBody && sitW === 0 && !hasHands && !gripping;
    // #8856: the lean of a reach, on top of everything else the body does: the bend its place asks for, by how far out the reach is
    // The reach it has left straightens whatever the body does next, sits down too; and from one place to another the body
    // goes over in the arms' time. #9685: of two hands the one that asks for more bends it, so a reach that ends or begins beside
    // the other's changes nothing at once; and each takes from the other as much of the chest's turn to its side as it is out
    // itself, which the other's bend makes up for.
    const gone = (hand: 'left' | 'right') => { const l = v.prevReach?.find((l) => l.moved && l.hand === hand); return l ? smooth(l.age / HELD_ARM_EASE) : 1; };
    const leansFree = freeBody && !posed && !gait && !fp && !gripping && !hasHands && proneW === 0 && v.dims && v.spine && !act?.lying;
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
    if (!(v.pedals || lean > 0 || down > 0 || leanLeft > 0 || v.formPress || footFit || freeFootFit || runFallback || waterFrom || water || expression || Math.abs(gaze) > 1e-5 || sitW > 0 || warmW > 0 || gripping || hasHands || posed || gait || fp || proneW > 0 || act || lib.cur || lib.prev || lib.talk || wantProp || canonicalHeld || handGame || floorTransition || freeStandingContacts)) return;
    for (const s of v.saved) { s.p.copy(s.o.position); s.q.copy(s.o.quaternion); }
    v.layered = true;
    const faces = () => { _fwd.set(Math.cos(yaw), 0, Math.sin(yaw)); _right.set(-Math.sin(yaw), 0, Math.cos(yaw)); }; // engine yaw 0 faces +x; holder.rotation.y = -yaw
    faces(); // #9684: and again after each pose worked out apart (below), which is of a body that may have faced elsewhere
    const struck = v.stroke && freeStandingContacts && !canonicalHeld && !act?.hands && !waveActive ? strokes?.drawStroke(v, h, treadOf) : undefined;
    if (struck) { v.diag = diagOf(v, null, '', { ...pz, ...struck.bent }, struck.targets, 'stroke', null); return; }
    const seatClip = this.libraryBody(v, lib, curW, prevW, talkW, yaw, libShare > 0 && lib.fade < 1 && lib.cur?.pick.body === 'seat');
    const seatHands = seatClip || !!v.seatSample && (lib.cur?.pick.body === 'seat' || lib.prev?.pick.body === 'seat');
    h.updateMatrixWorld(true);
    if (seatClip) handsOnLap(v.arms, v.legs, v.surf.leg, v.seatShare ?? 0, h);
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
    // legs / pelvis (lying / rising: the prone body, blended into the other layers over 0.4 s as it fades out)
    let keep: { p: THREE.Vector3; q: THREE.Quaternion }[] | null = null;
    if (proneW > 0) {
      proneBody(v, pr!);
      if (proneW < 1) {
        keep = v.saved.map((s) => ({ p: s.o.position.clone(), q: s.o.quaternion.clone() }));
        for (const s of v.saved) { s.o.position.copy(s.p); s.o.quaternion.copy(s.q); }
        h.updateMatrixWorld(true);
      }
    }
    if (proneW < 1) {
      if (seatClip) { /* the library sitting clip, lowered / raised onto the seat (libraryBody) */ }
      else if (sitW > 0) sitPose(v, sitW, h.position.y);
      else if (gait) stairLegs(v, gait.g, gait.f, h);
      else if (fp?.feet && fw > 0) frameLegs(v, fp, pz, fw);
      else if (posed) postureLegs(v, pz);
      else if (runFallback && v.dims && v.spine && !hasHands && !gripping) {
        place(v.spine.body,v.spine.body.getWorldPosition(V()).addScaledVector(UP,runFallback.bob*w));
        bendTorso(v.spine,runFallback.lean*w);h.updateMatrixWorld(true);
        v.legs.forEach((leg,i)=>{const f=runFallback.legs[leg.side>0?0:1],target=V().copy(h.position).addScaledVector(_fwd,f.forward).addScaledVector(_right,v.footLat[i]).addScaledVector(UP,v.dims!.ankleH+f.up);
          legTo(leg,v.ankle[i],target,V().copy(_fwd).addScaledVector(UP,.2),.97,footPitch(v,i,0));});
      }
      // Free upright clips/overlays share ground support. Dedicated owners and authored
      // kneeling/floor layouts retain their contacts; aimed partners alone do not own one.
      if (footFit && !seatClip) fitGroundFeet(v, h);
      else if (freeFootFit && !seatClip) { const support = uprightLegs(v, h) * (fitHeld ? 1 : fitOut); if (support > 0) fitGroundFeet(v, h, support); }
      if (sitW <= 0 && pz.bend > 1e-4 && v.spine) bendTorso(v.spine, pz.bend);
      if (lean > 0 || down > 0) leanOver(v, lean, leanTurn, down, leans, sitW > 0, Math.max(0, ...SIDES.map((hand) => leans.reduce((sum, l) => l.hand === hand ? sum + l.far : sum, 0))));
      if (leanLeft > 0) bendTorso(v.spine!, leanLeft);
    }
    if (keep) {
      v.saved.forEach((s, k) => (s.o.position.lerp(keep![k].p, proneW), s.o.quaternion.slerp(keep![k].q, proneW)));
      h.updateMatrixWorld(true);
      // blending a pointed foot into a planted / tucked one swings the toes down: keep the feet on the deck
      v.legs.forEach((l, i) => {
        const dip = h.position.y + 0.003 - lowestY(v.surf.foot.get(l.side));
        if (dip <= 0) return;
        const ankle = l.foot.getWorldPosition(V()), knee = l.lower.getWorldPosition(V()), hip = l.upper.getWorldPosition(V());
        legTo(l, v.ankle[i], ankle.setY(ankle.y + dip), knee.sub(hip.add(ankle).multiplyScalar(0.5)), 0.999, l.foot.getWorldQuaternion(new THREE.Quaternion()));
      });
    }
    // Seated continuity precedes existing native-hand, held-prop and selected-press
    // owners. Each applies once below, after the attained base has been blended.
    const seatHandOwner = !!(hasHands || v.propWanted || v.formPress?.length) && !v.itemPose && !v.handActuator && !v.transfer && !v.watering && !v.cup && !v.letGo;
    let seatOwnerShare = 1;
    if (v.seatSample && seatHandOwner && freeBody && !gripping && !v.handHold && !v.rps) {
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
    if (aside && v.spine && !hasHands && !gripping) { // (#11350: and leans a little away from one whose hand they take there: so near beside them the arm has no room)
      for (const o of [v.spine.abdomen, v.spine.torso]) { turn(o, UP, aside.trunk / 2); turn(o, turnedBy(aside.hands)[1], aside.k * aside.wide * .075); } h.updateMatrixWorld(true); }
    if (act && v.spine && !hasHands && !gripping) {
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
    h.userData.wateringTilt=0;h.userData.wateringFlow=0;h.userData.wateringYaw=0;h.userData.cupPose=undefined;
    const targets: (THREE.Vector3 | null)[] = v.arms.map(() => null); const meetings: THREE.Vector3[] = [];
    let source: Source = null;
    if (hasHands) {
      source = 'hands';
      v.arms.forEach((arm, i) => {
        const q = armSide(v, i) === 'left' ? hands.left : hands.right;
        if (q) targets[i] = new THREE.Vector3(q[0], q[1], q[2]);
        // an empty-handed item pick-up: from the drawn palm to the fixed grasp point on the reach clock (presentation.ts `goal`)
        const g = v.itemPose?.goal;
        if (g && q && armSide(v, i) === g.hand) {
          h.updateMatrixWorld(true); const from = palm(arm, V());
          // entry 42: into a container the goal takes the engine's arc over the lip (same control points, from the drawn palm)
          if (g.via) { const q = insidePoint([from.x, from.y, from.z], g.via, g.p, g.k); targets[i]!.set(q[0], q[1], q[2]); }
          else targets[i]!.set(g.p[0], g.p[1], g.p[2]).sub(from).multiplyScalar(g.k).add(from);
        }
      });
      // Soul Actions 44: the mug hand goes where the cup timeline puts the mug, resolved with this rig's own lips (its head
      // bone), its carry point and the tap's hold; the engine's hand point is the same pose on a 1.75 m body
      const cm=v.cup,cs=cm?(v.cupTime!==undefined?v.cupTime+(tSec-b.expressionT):tSec)-cm.startTick*DT:0,cf=cm?cupFrame(cm,cs):null;
      let cupPlan:{arm:number;pose:ReturnType<typeof cupPose>;marks:CupMarks}|null=null;
      if(cm&&cf){const arm=v.arms.findIndex((_,i)=>armSide(v,i)===cm.hand);if(arm>=0){h.updateMatrixWorld(true);
        const head=v.spine?.head?.getWorldPosition(V()),side=cm.hand==='left'?-1:1,sc=1;
        const lips=head?V().copy(head).addScaledVector(_fwd,CUP_LIPS.fwd*sc).addScaledVector(UP,CUP_LIPS.up*sc):V().copy(h.position).addScaledVector(_fwd,0.085).addScaledVector(UP,1.545*sc);
        const C=ENGINE_BODY.carryHand,carry=V().copy(h.position).addScaledVector(_fwd,C.fwd).addScaledVector(_right,side*C.side).addScaledVector(UP,C.up);
        const marks:CupMarks={o:[h.position.x,h.position.y,h.position.z],f:[_fwd.x,0,_fwd.z],r:[_right.x,0,_right.z],lips:[lips.x,lips.y,lips.z],carry:[carry.x,carry.y,carry.z],hold:cm.hold,side};
        const pose=cupPose(cf,marks);cupPlan={arm,pose,marks};targets[arm]=new THREE.Vector3(...pose.palm);}}
      // A hand on the engine's mouth landmark (items/body.ts: 0.15 m ahead of the body axis at 1.58 m,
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
      // a prone receiver's hand flat on the deck (engine point on the deck top, behind the lip): the palm centre a
      // hand's half-thickness above it, so the hand lies on the deck rather than in it
      // (how flat: 1 on the deck up to 3 cm before the lip, 0 just past it / 0.25 m up — the hand turning as it comes down, and once over the edge)
      const flat = targets.map((t) => {
        if (!t || proneW <= 0) return 0;
        const f = (t.x - h.position.x) * Math.cos(engineYaw) + (t.z - h.position.z) * Math.sin(engineYaw);
        const w = clamp01((LIP + 0.02 - f) / 0.05) * clamp01(1 - (t.y - h.position.y) / 0.25);
        if (w > 0) t.y = Math.max(t.y, h.position.y + PALM_LIFT * w);
        return w * proneW;
      });
      // prone: elbows up beside the chest for a hand on the deck, forward and out (off the edge) reaching over it
      const pa: ProneArms | undefined = proneW > 0 ? { girdle: GIRDLE * proneW, pole: (arm, t) => {
        const out = V().copy(_right).multiplyScalar(-arm.side * 0.5);
        const f = (t.x - h.position.x) * Math.cos(engineYaw) + (t.z - h.position.z) * Math.sin(engineYaw);
        return f < LIP ? out.add(UP) : out.add(_fwd).addScaledVector(UP, -0.2);
      } } : expression?.kind === 'planted-dance' ? {girdle:0,pole:arm=>V().copy(_right).multiplyScalar(-arm.side*(.35+expression.elbowLift)).addScaledVector(UP,-.5+expression.elbowLift).addScaledVector(_fwd,.15)} : undefined;
      // Blend the actual arm bones to/from the existing idle/walk clip; lowering a
      // Cartesian hand target alone leaves the elbow/shoulder snapping at release.
      const actW=v.handActuator?handActuatorFrame(v.handActuator,(v.handActuatorTime??tSec)-v.handActuator.startTick*DT).weight:undefined;
      const weight=v.itemPose?.weight??actW??v.carryWeight??1;
      // entry 42: carrying in one hand while the free hand works a drawer or door: that hand takes the actuator's clock,
      // the carrying hand the item's (one weight for both popped the free arm onto the knob in one frame)
      const actSide=v.itemPose&&v.handActuator&&actW!==undefined?actuatorHand(v.handActuator.opening,v.handActuator.hand):undefined;
      // Soul Actions 34: the can hand stays on the can; the free hand blends in to the valve and back out to the clip
      // between take frames: the frame's own time plus how far the render is past it (the hands interpolate the same way)
      const wf=v.watering?wateringFrame(v.watering,(v.wateringTime!==undefined?v.wateringTime+(tSec-b.expressionT):tSec)-v.watering.startTick*DT):null;
      // a handle-held item's reach blends that arm in from (and its release back out to) the clip's own pose
      const tw=v.transfer?transferWeight(v.transfer,(v.transferTime!==undefined?v.transferTime+(tSec-b.expressionT):tSec)-v.transfer.startTick*DT).weight:null;
      // entry 43: a handle-held transfer's record stays on the body after it ends (its idle handoff reads it), but a later
      // driver of that arm owns it: a hand actuator begun since (a kettle's switch), or a presented item (a mug in hand).
      // Before, the ended record's weight (0) kept the arm on the clip: the switch was pressed by a hand at the hip.
      const transferOwns=tw!==null&&!v.itemPose&&!(v.handActuator&&v.handActuator.startTick>=v.transfer!.startTick);
      const armW=(i:number)=>cf&&cm?(armSide(v,i)===cm.hand?1:cm.stage==='wash'?cf.left:weight):wf?(armSide(v,i)==='left'?wf.left:1):transferOwns&&armSide(v,i)===v.transfer!.hand?tw!:actSide&&armSide(v,i)===actSide?actW!:weight;
      h.userData.wateringTilt=wf?.tilt??0;h.userData.wateringFlow=wf?.flow??0;h.userData.wateringYaw=wf?.yaw??0;
      const armBase=v.arms.some((_,i)=>armW(i)<1)?v.arms.flatMap((arm,i)=>[...(arm.shoulder?[arm.shoulder]:[]),arm.upper,arm.lower,arm.hand].map(o=>({o,w:armW(i)}))).map(({o,w})=>({o,w,q:o.quaternion.clone(),p:o.position.clone()})):[];
      const restWays=armBase.length&&proneW===0?v.arms.map(armWay):null;
      if (sitW > 0 && v.rounds) leanToHold(v, targets, sitW * (v.carryWeight ?? 1));
      const k = reachTo(v, targets, pz.rise > 0, BODY_MODEL.maxExtension, undefined, pa, v.carryWeight===undefined?1:HELD_REACH);
      v.arms.forEach((arm, i) => {
        if (!targets[i] && sitW > 0 && !seatHands) handOnThigh(v, i, sitW);
      });
      // an opted-in item reach bends up to ~60° in 1 s: let the free arm hang from the first degree of bend,
      // not swing down between 30° and 63° in a fifth of a second; an idle gesture still fading out (folded arms at a
      // pick-up) keeps the free arm until it has gone: hung at the bend's rate, it dropped 0.11 m per 50 ms
      if (sitW <= 0) dangle(v, proneW > 0 ? Math.max(pz.bend * (1 - proneW), pr!.bend * proneW) : pz.bend, k, v.itemPose?.posture ? 0 : DANGLE_FROM, v.itemPose?.posture ? 1 - clamp01(v.variety ?? 0) : 1);
      // #11076: a hand on a round thing lies across it, and its fingers close on it (below)
      const rounds = v.arms.map((_, i) => targets[i] && k[i] > 0 && !v.itemPose && !v.handActuator && !cf ? v.rounds?.[armSide(v, i)] ?? null : null);
      v.arms.forEach((arm, i) => {
        if (!rounds[i]) return;
        const bones = [arm.upper, arm.lower, arm.hand], was = bones.map((o) => o.quaternion.clone());
        targets[i] = layRound(arm, rounds[i]!, BODY_MODEL.maxExtension, h, V().copy(_right).multiplyScalar(arm.side)) ?? targets[i];
        if (k[i] < 1) { bones.forEach((o, j) => o.quaternion.slerp(was[j], 1 - k[i])); arm.upper.updateMatrixWorld(true); }
      });
      v.arms.forEach((arm, i) => flat[i] > 0 && k[i] > 0 && flatHand(v, arm, targets[i]!, h.position.y, flat[i] * k[i], pa!.pole(arm, targets[i]!)));
      // a hand that holds a flat thing up from below lies flat on its underside, open (hands-under.ts): a listed stand-in
      const turns: number[] = [], unders = v.arms.map((arm, i) => {
        const on = targets[i] && k[i] > 0 && v.carryWeight !== undefined ? v.under?.[armSide(v, i)] : null, u = on && handUnder(on, arm.upper.getWorldPosition(V()), _fwd);
        if (!u) return 0;
        const bones = [arm.upper, arm.lower, arm.hand], was = bones.map((o) => o.quaternion.clone());
        const { w, turn } = layUnder(arm, targets[i]!, u, BODY_MODEL.maxExtension, h, (N) => highestAlong(v.surf.hand.get(arm.side), N), armW(i) * k[i]);
        turns[i] = turn * k[i];
        if (k[i] < 1) { bones.forEach((o, j) => { if (o !== arm.hand) o.quaternion.slerp(was[j], 1 - k[i]); else if (w > 0) turnBack(arm, was[j], k[i], turn); }); arm.upper.updateMatrixWorld(true); }
        return w;
      });
      const heldWays=restWays&&v.arms.map(armWay);
      for(const b of armBase){const i=v.arms.findIndex((arm)=>arm.hand===b.o);if(i>=0&&unders[i]>0)turnBack(v.arms[i],b.q,b.w,turns[i]);else b.o.quaternion.slerp(b.q,1-b.w);b.o.position.lerp(b.p,1-b.w);}if(armBase.length)h.updateMatrixWorld(true);
      if(restWays)v.arms.forEach((arm,i)=>targets[i]&&byTheFront(arm,restWays[i],heldWays![i],_fwd,armW(i)));
      // the drawn mug sits in the drawn hand: the planned pose moved by where the palm actually got to (an arm short of its
      // target carries the mug short with it, never leaves the hand off the mug)
      if(cupPlan&&cf&&cm){const pm=palm(v.arms[cupPlan.arm],V()),p=cupPlan.pose,dx=pm.x-p.palm[0],dy=pm.y-p.palm[1],dz=pm.z-p.palm[2];
        const base=new THREE.Vector3(p.base[0]+dx,p.base[1]+dy,p.base[2]+dz),axis=new THREE.Vector3(...p.axis);
        const q=new THREE.Quaternion().setFromUnitVectors(UP,axis).multiply(new THREE.Quaternion().setFromAxisAngle(UP,-cupYawAt(cm,cs)));
        h.userData.cupPose={item:cm.item,base,q,water:cf.water,outflow:cf.outflow,tilt:cf.tilt,atLips:cf.atLips,lips:cupPlan.marks.lips,rimNear:[p.rimNear[0]+dx,p.rimNear[1]+dy,p.rimNear[2]+dz],palm:[pm.x,pm.y,pm.z],target:p.palm,grip:cf.grip};}
      closeHands(v, k.map((c, i) => rounds[i] ? 0 : armW(i)*(expression?.kind === 'planted-dance' ? 0 : c * (1 - flat[i]) * (1 - unders[i]))));
      v.arms.forEach((arm, i) => rounds[i] && closeRound(arm, rounds[i]!, armW(i) * k[i]));
    } else if (v.sleepPose && pr && v.dims && proneW > 0) {
      // Free contact expression is private to the current rig, never authoritative hands/grips.
      source = 'sleep';
      const local = sleepHands(v.dims, pr);
      v.arms.forEach((arm, i) => {
        const q = local[armSide(v, i) === 'left' ? 0 : 1];
        targets[i] = V().copy(h.position).addScaledVector(_fwd, q.f).addScaledVector(_right, q.lat).addScaledVector(UP, q.up);
      });
      const rest=sleepRestWeight(pr);
      const pa: ProneArms = { girdle: GIRDLE * proneW * (1-rest), pole: (arm) => V().copy(_right).multiplyScalar(-arm.side * (0.5-0.3*rest)).addScaledVector(UP,1-1.15*rest) };
      const k = reachTo(v, targets, false, BODY_MODEL.maxExtension, undefined, pa);
      v.arms.forEach((arm, i) => {
        if (targets[i] && k[i] > 0) flatHand(v, arm, targets[i]!, h.position.y, proneW * k[i], pa.pole(arm, targets[i]!));
      });
      closeHands(v, k.map(() => 0));
    } else if (gripping) {
      source = 'grip';
      const grip = v.grip!, slot = v.gripSlot ?? '', floor = h.position.y;
      const q = part && lerpPose(part.prev, part.cur, alpha);
      const find = (from: THREE.Vector3, out: THREE.Vector3) => {
        const r = part ? slotPoint({ def: part.def, pose: q! } as Entity, slot, from, floor, out, this.fixtureHandling.get(part.def)) : undefined;
        return r ?? (reach ? reach(grip, from, out) : false);
      };
      v.arms.forEach((arm, i) => {
        arm.upper.getWorldPosition(_s);
        const t = V();
        if (find(_s, t)) targets[i] = v.carryWeight === undefined ? t : palm(arm,V()).lerp(t,v.carryWeight);
      });
      const k = reachTo(v, targets, pz.rise > 0, v.activity === 'carry' ? 0.88 : BODY_MODEL.maxExtension, find);
      if (sitW <= 0) dangle(v, pz.bend, k);
      closeHands(v, v.carryWeight === undefined ? k : k.map(x => x * v.carryWeight!));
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
    } else if (runFallback && !gait && !fp && !posed && proneW===0 && sitW===0) {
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
    if (canonicalHeld && !clipBody && !waveClip && !interactClip && !armsElsewhere && !act?.lying && !v.handHold && !v.rps && !v.partner) for (const [id,current] of this.heldPictures.get(h.name) ?? []) {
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
    if (v.formPress && freeBody && !hasHands && !gripping && !v.itemPose && !v.handActuator && (canonicalHeld || !v.propWanted && (!wantProp || !!brings)) && !v.handHold && !v.rps && !v.partner) for (const press of v.formPress) {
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
    // entry 35: hand games over whatever the arms do now (holding hands, an offered hand, a rock-paper-scissors count)
    const hgDiag = handGame ? poseHandGames(v, v.arms, (i) => armSide(v, i), h, _fwd, _right, h.position.y, v.spine?.head) : null;
    if (warmW > 0 && v.fire && !gripping && !hasHands) warmHands(v, warmW, h.position);
    if (v.sleepPose && pr && v.spine?.head && !lib.sleep) {
      turn(v.spine.head, _right, sleepHeadPitch(pr));
      if(source==='sleep')turn(v.spine.head, _fwd, (v.vary<.5?-1:1)*Math.PI*.48*sleepRestWeight(pr));
      h.updateMatrixWorld(true);
    }
    // A bounded book gaze uses the existing rig adapter only; seat/body authority is unchanged.
    if (v.spine?.head && v.readingGaze && sitW > .9) {
      const head=v.spine.head;
      const axis=_right.clone().applyQuaternion(head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert());
      head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(axis,-(v.readingGaze.prev+(v.readingGaze.cur-v.readingGaze.prev)*alpha)));
    }
    // #11302: who sits looks at whom their act is aimed at, wherever they looked before
    if (aside && v.spine?.head && !hasHands && !gripping) {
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
      }else placeProp(v.prop.obj, wantProp, namedHand === 'right' ? null : L, namedHand === 'left' ? null : R, V().copy(_fwd));
      // placeProp wrote a world matrix: express it in the holder's frame (the prop is the holder's child)
      v.prop.obj.matrix.premultiply(_inv.copy(h.matrixWorld).invert());
      const at = V().setFromMatrixPosition(v.prop.obj.matrix);
      v.prop.arm = !namedHand && spansHands(wantProp, [L, R]) ? undefined : v.arms.find((a) => h.worldToLocal(palm(a, V())).distanceTo(at) < 1e-3);
    };
    putProp?.();
    heldSheet(v, h, tSec);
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
    if(source==='sleep'&&pr&&v.sleepPose&&!water&&!waterFrom&&v.spine?.head){
      const lift=sleepHeadRestLift(pr,v.rig.template.name);
      if(lift>0){place(v.spine.head,v.spine.head.getWorldPosition(V()).addScaledVector(UP,lift));v.spine.head.updateWorldMatrix(true,true);}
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
    const noOwner = (floorTransition || (POSTURE_ORIGINS.has(pc?.from ?? v.activity)||walkingOrigin||phase!==undefined&&freeFloor) && (POSTURE_ORIGINS.has(v.activity)||floorToMove)) && freeBody && !engineHands && !gripping && !v.handHold && !v.rps && !v.partner && !v.propWanted && !v.prop?.obj.visible && !v.shore && !waterFrom && sitW === 0 && (w < .01 || floorToMove || offFloor || freeFloor);
    const lain = v.into ?? v.since, over = lain !== undefined && lain < ACT_BLEND && freeBody && !engineHands && !gripping && sitW === 0 && liesOver(v);
    if (over) { this.blendPostureOrigin(v, { from: v.prevAct!, ...(v.prevBase ? { fromBase: v.prevBase } : {}), to: v.activity, age: lain, ...(v.prevDuration !== undefined ? { fromAge: v.prevDuration } : {}),
      // broken off halfway: from as far as the change before it had come
      ...(v.prevFrom !== undefined && v.prevDuration !== undefined && v.prevDuration < ACT_BLEND ? { before: { from: v.prevFrom, to: v.prevAct!, age: lain + v.prevDuration } } : {}) }, tSec, alpha, reach, sourcePose, 0); faces(); }
    if (v.layGlide) { this.overTheEdge(v, v.layGlide, tSec, sourcePose); faces(); }
    else if (over) { /* drawn already */ }
    else if (pc && pc.age >= 0 && (pc.age < ACT_BLEND || phase !== undefined) && noOwner && ['stand','back','front'].includes(postureKind(pc.from,pc.fromBase)) && ['stand','back','front'].includes(postureKind(v.activity,v.base))) {
      this.blendPostureOrigin(v, pc, tSec, alpha, reach, sourcePose, phase ?? 0); faces();
    } else if (!noOwner) v.postureOrigins?.clear();
    // Upright library ownership changes also suppress idle/procedural layers at zero clip weight. Start from
    // their full immutable drawn origin, not merely the last named clip or the last rendered frame.
    const origin = v.clipOrigin;
    const originFrame = origin ? activityFrame(origin.sample.activity ?? 'idle', origin.sample.baseActivity ?? 'idle', tSec - origin.age, h.name, { since: origin.sample.activityAge }) : null;
    // #11203: a hand that is up, in a wave or while one stands about, goes over into any standing act, also one with a partner or a hop; two hands meet with nothing of it left (#11275: not on the way to the ground: by way of hanging it goes 13 cm in one picture there)
    const outOfFree = !!origin && origin.sample.activity !== v.activity && !originFrame?.pairedContact && ['wave', 'idle'].includes(origin.sample.activity ?? 'idle') && !ONCE_DOWN.has(v.activity), originFade = act?.pairedContact ? Math.min(CLIP_FADE, meets?.meets?.contact ?? CLIP_FADE) : CLIP_FADE;
    const clipBoundary = !!origin && origin.age >= 0 && origin.age < originFade && freeBody && !nativeHandOwner && !engineHands && !gripping && !v.transfer && !v.watering && !v.cup && !v.letGo && !v.lastHandActuator && !v.handHold && !v.rps && !v.propWanted && !v.prop?.obj.visible && !v.instrument && !talkedAt(v, tSec - origin.age) && !v.formPress?.length && !v.shore && !waterFrom && sitW === 0 && w < .01
      && (outOfFree || !act?.pairedContact && (!act?.hop || ACTIVITY_OVERLAYS.has(v.activity))) && !originFrame?.pairedContact && (!originFrame?.hop || ACTIVITY_OVERLAYS.has(origin.sample.activity ?? 'idle')) && !act?.ride && !originFrame?.ride && !lib.posture && !lib.still
      && postureKind(v.activity, v.base) === 'stand' && postureKind(origin.sample.activity ?? 'idle', origin.sample.baseActivity) === 'stand'
      && origin.sample.walk < .01 && !origin.sample.instrument;
    if (clipBoundary) {
      this.blendClipOrigin(v, origin!, tSec, sourcePose, originFade, outOfFree, meetings); faces();
    }
    if (v.seatSample && freeBody && !nativeHandOwner && !engineHands && !gripping && !v.handHold && !v.rps && !v.propWanted && !v.formPress?.length && !v.instrument && (outOfFree || !act?.pairedContact)) { this.blendSeat(v, tSec, sourcePose, originFade); faces(); }
    if (v.seatGlide && freeBody && !gripping && !v.handHold && !v.rps) this.plantSeatFeet(v, tSec, sourcePose);
    // #10414: over whatever the legs go through by themselves: sitting down, getting up, a gesture in the seat
    if (v.pedals && v.pedals.weight > 0 && v.dims && v.legs.length >= 2) pedalLegs(v, v.pedals);
    const freeContacts=noOwner||freeFloor&&freeBody&&!engineHands&&!gripping&&!v.handHold&&!v.rps&&!v.partner&&!v.propWanted&&!v.prop?.obj.visible&&!v.shore&&!waterFrom&&sitW===0;
    if (freeContacts && !v.layGlide && (act?.lying || pc && (pc.age < ACT_BLEND || phase !== undefined || lib.posture))) fitFreeGround(v, h, v.cur.p[1]);
    // #11075: asleep on the ground, over its sitting down there; or just woken (never in the source of a change: it would be laid on twice)
    const asleep = v.activity === ASLEEP, woken = !asleep && v.prevAct === ASLEEP;
    if ((asleep || woken || ONCE_DOWN.has(v.activity) || v.groundSeat || lib.up !== undefined || ONCE_DOWN.has(v.prevAct ?? '') && (v.since ?? 9) < 1) && freeBody && v.spine && v.dims && !sourcePose) {
      const age = v.since ?? Infinity, deep = asleep ? asleepWeight(age) : woken ? asleepWeight(age, true) * asleepWeight(v.prevDuration ?? Infinity) : 0, floor = v.cur.p[1];
      asleepPose({ spine: v.spine, legs: v.legs, arms: v.arms, holder: h, facing: new THREE.Quaternion().setFromAxisAngle(UP, -yaw), flat: v.footRest, ankle: v.dims.ankleH, shins: v.ankle, ground: (x, z) => groundUnder(x, z, floor), made: v.made!, tall: v.rig.template.bodyScale ?? 1 }, h.name, tSec, deep, v.groundSeat || asleep && onGround(v.prevAct ?? '', v.prevBase) ? 1 : lib.up !== undefined ? 1 - lib.up : groundedWeight(v.activity, age), (part) => groundNeed(v, floor, part, deep >= 1 || !!v.groundSeat && age > 1, LAYS.has(v.activity) || LAYS.has(v.prevAct ?? '')), solesWeight(v.activity, age), laidBy(lib, curW, prevW));
    }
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
      else if (freeBody && !canonicalHeld && !engineHands && !gripping && !v.handHold && !v.rps && !v.propWanted) {
        // let go of on the way up, the hand comes down from where it let go, at their side: the pack goes on behind their back
        const top = packTop(pack, V()), had = pack.userData.had as { by: number; at: THREE.Vector3 } | undefined;
        if (!lies && had && v.packOff.hand < 1 && v.packOff.hand <= had.by) { h.localToWorld(top.copy(had.at)); had.by = v.packOff.hand; } else pack.userData.had = { by: v.packOff.hand, at: h.worldToLocal(top.clone()) };
        const far = v.arms.map((arm) => arm.upper.getWorldPosition(V()).distanceTo(top)), arm = v.arms[pack.userData.arm ??= far[0] <= far[1] ? 0 : 1];
        armTo(arm, top, smooth(v.packOff.hand), BODY_MODEL.maxExtension, h); h.updateMatrixWorld(true);
      }
    }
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
    const { carryWeight, proneEng } = v, joints = v.posedJoints ??= jointsRead(v); placesOf(joints.of, joints.at);
    v.told = () => ({ ...asPosed(v, () => diagOf(v, gait?.g ?? null, gait?.f.id ?? '', pz, targets, source, fp, proneW > 0 ? pr : null, { carryWeight, proneEng })),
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
        const evaluator=new HumanViews(false); evaluator.around = this.around;evaluator.templates=[v.rig.template];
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

  private blendClipOrigin(v: View, c: ClipOrigin, time: number, sourcePose: boolean, fade = CLIP_FADE, free = false, meetings: readonly (THREE.Vector3 | undefined)[] = []) {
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
      const key=(i:number)=>JSON.stringify([boundary-sources[i].offset,sources[i].sample,v.cur.p,v.cur.yaw],(_k,value)=>typeof value==='number'?Math.round(value*1e6)/1e6:value);
      // A cached collapsed prefix is a complete fixed-size pose, including every earlier contribution.
      // Warm playback evaluates only new boundaries; a cold seek folds the retained chain once, without recursion.
      let start=sources.length-1;
      for(let i=0;i<sources.length;i++){const found=cache.get(key(i));if(found&&(!v.seatSample||found.feet)){origin=found;start=i-1;break;}}
      if(start>=0){
        const evaluator=new HumanViews(false); evaluator.around = this.around;evaluator.setTemplates([v.rig.template]);
        evaluator.setHeldPictureFactory(entry=>this.heldPictureFactory?.(entry,'probe')??null);
        try {
          for(let i=start;i>=0;i--){
            const source=sources[i],prior=sources[i+1];
            const sample={...source.sample,...handsAlong(source.sample,v.cur.p,v.cur.yaw),id:h.name,p:[...v.cur.p] as [number,number,number],yaw:v.cur.yaw,
              ...(origin&&prior?{clipOrigin:{age:prior.age,sample:prior.sample,drawn:origin}}:{})};
            if(sample.bodyModel)evaluator.setBodyTemplates(new Map([[sample.bodyModel,v.rig.template]]));
            evaluator.setFrame([sample],boundary-source.offset);talkAs(evaluator.views.get(h.name),v,boundary-source.offset);
            if(v.seatSample&&(v.cur.hands.left||v.cur.hands.right||v.formPress?.length))evaluator.pose(evaluator.views.get(h.name)!,1,undefined,true);else evaluator.render(1);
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
    const k=smooth(c.age/fade), isUp=(i:number)=>free&&(armSide(v,i)===raisedIn(c.sample)||!!origin?.palms&&!!v.dims&&origin.palms[i].y>v.dims.pivotH+v.dims.sh.up-.1);
    if(v.seatSample)blendSeatDrawn(v,joints,target,origin,k,root,nativeQ);else{
      blendDrawn(h,joints,target,origin,k,root,nativeQ);
      for(const [i,up] of v.arms.entries()){if(!isUp(i))continue;const from=origin.bones;joints.forEach((o,n)=>{const way=byHanging(v,up,o,from[n].q,target.bones[n].q,k);if(way)o.quaternion.copy(way);});h.updateMatrixWorld(true);}
      // Bone slerp can bow a free hand into nearby scenery even when both endpoint poses clear it.
      // Keep the immutable palm chord; the existing fixed-length solver retains its bend/reach policy.
      if(palms&&origin.palms?.length===v.arms.length)v.arms.forEach((arm,i)=>{
        if(isUp(i)&&meetings[i])palms[i].lerp(meetings[i]!.clone().sub(root).applyQuaternion(nativeQ.clone().invert()),1-k); // (straight to where two hands meet, not down first)
        const toLocal=nativeQ.clone().invert(), shoulder=arm.upper.getWorldPosition(V()).sub(root).applyQuaternion(toLocal);
        const goal=palmWay(origin.palms![i],palms[i],shoulder,V().set(0,0,armSide(v,i)==='left'?-1:1),armLen(arm),k).applyQuaternion(nativeQ).add(root);
        if(goal.distanceToSquared(palm(arm,V()))<1e-8)return;
        const pole=arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V()));
        armTo(arm,goal,1,BODY_MODEL.maxExtension,h,pole);
      });
    }
  }

  private blendPostureOrigin(v: View, pc: PostureChange, time: number, alpha: number, reach: Reach | undefined, sourcePose: boolean, phase: number) {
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
      const evaluator = new HumanViews(false); evaluator.around = this.around;evaluator.templates=[v.rig.template];
      const old=evaluator.make(h.name,snap,from,undefined,undefined,true);
      Object.assign(old,{prev:snap,cur:snap,activity:from,onBeat:v.onBeat,base:fromBase??from,since:age,prevAct:own?v.prevAct:before?.from,prevBase:own?v.prevBase:before?.fromBase,prevDuration:own?v.prevDuration:before?.fromAge,postureChange:before,bench:v.bench,moveHand:from===v.prevAct?v.prevMoveHand:undefined,gestureHand:from===v.prevAct?v.prevMoveHand:undefined,
        restAge:REST_ACTS.has(from)?age:undefined,restFrom:REST_ACTS.has(from)&&age!==undefined?boundary-age:undefined});
      try {
        evaluator.pose(old,1,undefined,true);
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
        const evaluator = new HumanViews(false); evaluator.setTemplates([v.rig.template]);
        try { evaluator.setFrame([{ id: h.name, ...f } as SampledHuman], time - g.age - age); const old = evaluator.views.get(h.name)!; evaluator.pose(old, 1, undefined, true); return taken(old); } finally { evaluator.clear(); }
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
      const evaluator = new HumanViews(false); evaluator.around = this.around; evaluator.setTemplates([v.rig.template]);
      if (s.bodyModel) evaluator.setBodyTemplates(new Map([[s.bodyModel, v.rig.template]]));
      try {
        evaluator.setFrame([s], t - 1e-6);
        const e = evaluator.views.get(h.name)!; evaluator.pose(e, 1, undefined, true); e.rig.holder.updateMatrixWorld(true);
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
      const evaluator = new HumanViews(false); evaluator.around = this.around; evaluator.setTemplates([v.rig.template]);
      evaluator.setHeldPictureFactory(entry=>this.heldPictureFactory?.(entry,'probe')??null);
      if(origin.bodyModel)evaluator.setBodyTemplates(new Map([[origin.bodyModel,v.rig.template]]));
      try {
        evaluator.setFrame([{ ...origin, id: h.name, p: [...v.cur.p], yaw: v.cur.yaw }], time - age! - 1e-6);
        const old = evaluator.views.get(h.name)!; talkAs(old, v, time - age!); evaluator.pose(old, 1, undefined, true);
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
    const out: LibPlan = { cur: null, prev: null, fade: 1, sleep: false, still: false, water: false };
    if (v.grip || v.on || v.frame || !this.templates.length) return out;
    const engineHands = !!(b.hands.left || b.hands.right);
    const sh = v.shore, buoyant = sh?.mode === 'buoyant';
    const water = !engineHands && sh && buoyant ? (v.activity === 'swim' ? 'swim' as const : v.activity === 'tread' ? 'tread' as const : undefined) : undefined;
    const phaseOf = (activity: string) => v.onBeat === activity ? WORLD_BEAT : v.partner && v.partner < v.rig.holder.name ? v.partner : v.rig.holder.name, phaseId = phaseOf(v.activity);
    const one = (pick: LibraryPick | null, since: number | undefined, phase = v.sleepPose?.standingFraction, id = phaseId, hand?: 'left' | 'right'): LibOne | null => {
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
    const pn = pc && !v.sleepPose && !v.layGlide && !engineHands && !water ? postureNow(pc, v.activity, v.base, { time: t, id: phaseId }) : null;
    out.posture = pn?.activity ? null : pn; // a seat's own phase is drawn as that activity (setFrame)
    const rise = out.posture?.rise;
    if (rise !== undefined && (out.cur = one({ clip: 'LayToIdle', mode: 'phase', body: 'lie' }, undefined, rise))) { out.rise = rise; out.still = true; return out; }
    const ctx = (activity: string, base: string, ground: boolean, speaking: boolean) => ({ activity, base, ground, seated: SEATED.has(base) && !ground, speaking, speed: v.speed, partner: !!v.partner });
    const now = (speaking: boolean) => libraryPick({ ...ctx(v.activity, v.base, !!v.groundSeat, speaking), ...(v.sleepPose ? { sleep: v.sleepPose.standingFraction } : {}), ...(water ? { water } : {}) });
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
    out.sleep = !!(out.cur && body === 'lie' && v.sleepPose);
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
        // rising (sleep → standing, or a posture change getting up from the back): keep the lying heading and hips-over-point
        // layout, easing to the plain stance by the end; lying down (posture-transition.ts) is the same, run backwards
        const frac = lib.rise ?? v.sleepPose?.standingFraction ?? 0;
        const up = one.pick.mode === 'phase' ? smooth((frac - 0.55) / 0.45) : 0;
        const phi = Math.atan2(p0.head.z - p0.hip.z, p0.head.x - p0.hip.x);
        // lie / nap: hips over the body point, head along −yaw (as the procedural layout); a sleeper on a mat: feet at the
        // body point, head along +yaw (as the engine's prone sleep pose, so the body stays on its mat)
        const sleeper = one.pick.mode === 'phase' && lib.rise === undefined, want = sleeper ? 0 : Math.PI;
        const turnBy = lerpAngle(want - phi, 0, up) * wgt, ly = yaw + turnBy;
        h.rotation.y = -ly;
        const c = Math.cos(ly), s = Math.sin(ly), k = (1 - up) * wgt;
        // sleeper: hips 0.24 m ahead of the body point, head further along +yaw (where the prone sleep pose had them)
        const reach = sleeper ? 0.24 : 0;
        const ox = p0.hip.x * c - p0.hip.z * s - Math.cos(yaw) * reach, oz = p0.hip.x * s + p0.hip.z * c - Math.sin(yaw) * reach;
        h.position.x -= ox * k; h.position.z -= oz * k;
        const ec = Math.cos(yaw), es = Math.sin(yaw);
        const fit = lyingFloor(h.position.y, h.position.x + ox, h.position.z + oz, ec, es), bench = v.bench ?? 0, floor = fit.y + bench;
        const rest = smooth(1 - frac / 0.35) * wgt;
        // on a slope the body lies along the ground (as the procedural lying layout, WN3-3b)
        if (fit.k !== 0 && !bench && rest > 0) h.quaternion.premultiply(_tilt.setFromAxisAngle(_axis.set(-es, 0, ec), Math.atan(fit.k) * rest));
        h.updateMatrixWorld(true);
        // the back / head rest on the ground under each part of them
        let need = -Infinity;
        need = restNeed(v, sleeper ? 'sleep' : 'lie', bench, floor);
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
    return [...this.views].map(([id, v]) => ({ id, template: v.rig.template.name, clipSpeed: +v.rig.template.walkSpeed.toFixed(3), forward: v.rig.template.forward, speed: +v.speed.toFixed(3), walkWeight: +v.cur.walkW.toFixed(2), activity: v.activity, base: v.base, grip: v.grip ?? null, gripSlot: v.gripSlot ?? null, reach: v.grip || v.cur.hands.left || v.cur.hands.right ? v.reachRatio : null, armLen: v.arms[0] ? +armLen(v.arms[0]).toFixed(3) : null, arms: v.arms.length, sit: +v.cur.sitW.toFixed(2), seat: v.cur.sitW > 0 ? +v.seat.toFixed(2) : null, crossed: v.cross, pose: { drop: +v.cur.pose.drop.toFixed(3), bend: +v.cur.pose.bend.toFixed(3), rise: +v.cur.pose.rise.toFixed(3), kneel: +v.cur.pose.kneel.toFixed(3) } }));
  }
}

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
type LibOne = { pick: LibraryPick; act: THREE.AnimationAction; clip: string; time: number;
  /** #10451: the clip that has the rest of it, and how much, while a hand holds something. */
  other?: { act: THREE.AnimationAction; clip: string; time: number; share: number } };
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
type LibPlan = { cur: LibOne | null; prev: LibOne | null; fade: number;
  /** #9684: how far `prev` had come in, after what no clip draws, when the body left it again (absent: all the way). */
  came?: number;
  /** #11275: how far it is up from the ground it walks off from (absent: all the way): its walk's share. */
  up?: number;
  /** #11275: the walk began on the ground: no idle turn fades out into it. */
  fromGround?: boolean;
  /** #9659: the talking clip while speech, or what the body does, comes or goes: its share, and what it leaves `cur` and `prev`. */
  talk?: LibOne & { share: number; cur: number; prev: number };
  /** #9659: speech is all on and what the body just left is the talking clip: `prev` is that clip, with all of its share. */
  prevTalks?: boolean; sleep: boolean; still: boolean; water: boolean;
  /** posture-transition.ts: the posture change drawn now, and LayToIdle's standing fraction while getting up or lying down. */
  posture?: PostureNow | null; rise?: number };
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

const V = () => new THREE.Vector3();
/** Soul Actions entry 38: the poster in a Soul's hands, from the recorded hand-actuator timeline (posterLocal) and the drawn
 *  palms. Putting up: a roll held between the palms is raised to the slot, its top edge pressed to the wall, and the sheet
 *  unrolls downward under the sliding palms; tape goes on the bottom corners, then the top. Taking down: the tape comes off,
 *  the sheet rolls up from the top under the palms and the roll is lifted away. The flat part is the same bent sheet the
 *  wall draws (poster-sheet.ts), 1.5 mm proud of it, so the handoff at the commit is invisible. */
const _sheetM = new THREE.Matrix4(), _sheetQ = new THREE.Quaternion(), _rollAxis = new THREE.Vector3(), _rollY = new THREE.Vector3(0, 1, 0);
function heldSheet(v: View, h: THREE.Object3D, tSec: number) {
  const m = v.handActuator, s = m?.stroke;
  if (!m || !s || !twoHanded(s) || !s.sheet || !v.arms.length) { if (v.sheet) { h.remove(v.sheet.group); v.sheet.flat.geometry.dispose(); v.sheet = undefined; } return; }
  const key = `${m.startTick}:${m.target}:${s.kind}`, el = (v.handActuatorTime ?? tSec) - m.startTick * DT, u = (el - HAND_REACH_SECONDS) / s.seconds, W = s.width, H = s.height, age = s.sheet.age ?? 0;
  if (!v.sheet || v.sheet.key !== key) {
    if (v.sheet) { h.remove(v.sheet.group); v.sheet.flat.geometry.dispose(); }
    const group = new THREE.Group(); group.name = 'held poster'; group.matrixAutoUpdate = false;
    const map = posterTexture(s.sheet.title, s.sheet.detail, s.sheet.name ?? '', s.sheet.paper, age);
    const flat = new THREE.Mesh(sheetGeometry(W, H, 1, age), new THREE.MeshStandardMaterial({ map: map ?? undefined, color: map ? '#ffffff' : PAPERS[s.sheet.paper % PAPERS.length].paper, roughness: 0.92, metalness: 0, side: THREE.DoubleSide }));
    const wall = new THREE.Group(); wall.name = 'held poster wall frame'; wall.add(flat);
    const tapes = tapeStrips(W, H, s.sheet.title + (s.sheet.name ?? '')); for (const t of tapes) wall.add(t);
    const roll = rollMesh(s.sheet.paper); roll.matrixAutoUpdate = false;
    group.add(wall, roll); h.add(group); v.sheet = { key, group, flat, roll, tapes };
  }
  const sh = v.sheet, wall = sh.group.children[0] as THREE.Group;
  // the wall frame: at the slot centre, turned to the wall (engine yaw is Three's rotation.y), 1.5 mm proud of the wall poster
  _sheetM.makeRotationY(s.yaw).setPosition(m.at[0], m.at[1], m.at[2]); _sheetM.multiply(new THREE.Matrix4().makeTranslation(0, 0, 0.0015));
  sh.group.matrix.copy(_inv.copy(h.matrixWorld).invert()).multiply(_sheetM); sh.group.matrixWorldNeedsUpdate = true;
  const local = posterLocal(s, Math.max(0, Math.min(1, u)), m.at);
  const w = strokeWork(s, u);   // the work's own progress (negative while the lead brings the hands up to the chest)
  const yH = local.y;   // the palms' height on the sheet (face-local)
  // how much of the sheet lies flat on the wall: [from, to] in v (0 = bottom edge, 1 = top edge)
  let from = 1, to = 1, rolled = 1;
  if (s.kind === 'poster') {
    if (w >= .45) { from = 0; rolled = 0; } else if (w > .09) { from = Math.max(0, Math.min(1, (yH - .006 + H / 2) / H)); rolled = from; } else { from = 1; rolled = 1; }
  } else {
    if (w < .15) { from = 0; to = 1; rolled = 0; } else if (w < .55) { from = 0; to = Math.max(0, Math.min(1, (yH + .006 + H / 2) / H)); rolled = 1 - to; } else { from = 0; to = 0; rolled = 1; }
  }
  const flatOn = to - from > .002;
  sh.flat.visible = flatOn; if (flatOn) sheetGeometryRange(sh.flat.geometry as THREE.BufferGeometry, W, H, from, to, age);
  // tape: putting up, bottom corners at u .50, top at .83 (the presses in posterLocal); taking down, top comes off at .12, bottom at .55
  const tapeOn = (i: number) => s.kind === 'poster' ? (i >= 2 ? w >= .5 : w >= .83) : (i >= 2 ? w < .55 : w < .12);
  sh.tapes.forEach((t, i) => { t.visible = tapeOn(i) && !(i === 3 && age >= 1.8); });
  // the roll: between the drawn palms, a paper tube as long as the sheet is wide; its radius follows how much is rolled
  const L = palmSide(v, 'left'), R = palmSide(v, 'right');
  const showRoll = rolled > .01 && !!L && !!R;
  if (!showRoll) { sh.roll.visible = false; return; }
  const f = handActuatorFrame(m, el), releaseAt = HAND_REACH_SECONDS + s.seconds;
  // appearing in the hands as they rise (putting up) and put away as they lower (taking down)
  const grow = s.kind === 'poster' ? smooth(clamp01(el / .35)) : 1 - smooth(clamp01((el - releaseAt - (s.release ?? HAND_RELEASE_SECONDS) * .35) / ((s.release ?? HAND_RELEASE_SECONDS) * .65)));
  if (grow <= .01 || (s.kind === 'poster' && f.weight <= 1e-3 && el > HAND_REACH_SECONDS)) { sh.roll.visible = false; return; }
  const r = (.006 + .022 * Math.sqrt(rolled)) * grow, len = W * grow;
  const mid = V().addVectors(L!, R!).multiplyScalar(.5);
  // the tube sits between the palms, toward the wall (the palms hold its ends from the room side)
  const out = V().set(Math.sin(s.yaw), 0, Math.cos(s.yaw)); mid.addScaledVector(out, -Math.min(.012, r * .4));
  _rollAxis.subVectors(R!, L!); if (_rollAxis.lengthSq() < 1e-6) _rollAxis.set(Math.cos(s.yaw), 0, -Math.sin(s.yaw)); _rollAxis.normalize();
  _sheetQ.setFromUnitVectors(_rollY, _rollAxis);
  const world = new THREE.Matrix4().compose(mid, _sheetQ, V().set(r, len, r));
  sh.roll.matrix.copy(_inv.copy(sh.group.matrixWorld.copy(h.matrixWorld).multiply(sh.group.matrix)).invert()).multiply(world); sh.roll.matrixWorldNeedsUpdate = true; sh.roll.visible = true;
  void wall;
}
function palmSide(v: View, side: 'left' | 'right') { const i = v.arms.findIndex((_, k) => armSide(v, k) === side); return i >= 0 ? palm(v.arms[i], V()) : null; }
/** sheetGeometry over a v range [from, to] (taking down rolls from the top, so the flat part is the bottom). */
function sheetGeometryRange(g: THREE.BufferGeometry, w: number, h: number, from: number, to: number, age: number) {
  sheetGeometry(w, h, from, age, g);
  if (to >= 1) return;
  const pos = g.getAttribute('position') as THREE.BufferAttribute, uv = g.getAttribute('uv') as THREE.BufferAttribute;
  for (let k = 0; k < pos.count; k++) { const v0 = uv.getY(k), v = from + (v0 - from) / Math.max(1e-6, 1 - from) * (to - from), y = (v - .5) * h, x = pos.getX(k); uv.setY(k, v); pos.setXYZ(k, x, y, sheetLiftAt(x, y, w, h, age)); }
  pos.needsUpdate = true; uv.needsUpdate = true; g.computeVertexNormals(); g.computeBoundingSphere();
}
const _s = V(), _fwd = V(), _right = V(), _ax = V(), _hip = V(), _knee = V(), _tmp = V(), _c = V();
const _goals: THREE.Vector3[] = [V(), V()];
const _qh = new THREE.Quaternion(), _qf = new THREE.Quaternion(), _qt = new THREE.Quaternion();

/** 'left' / 'right' for arm i, from where its shoulder sits (measured, not from bone names). */
function armSide(v: View, i: number): 'left' | 'right' {
  return v.arms[i].side > 0 ? 'left' : 'right';
}

/**
 * Rig measurements in the person's frame from the Idle clip at t = 0, holder at the origin facing
 * +x (right = +z): hip / pivot / ankle heights, leg and arm lengths, shoulder position, ankle in the
 * shin frame, rest foot rotation. Arms / legs are re-labelled left / right from where they are.
 */
function measure(v: View) {
  const { rig, legs, arms, spine } = v;
  if (legs.length < 2 || !arms.length || !spine) return;
  const h = rig.holder;
  const p0 = h.position.clone(), r0 = h.rotation.y;
  h.position.set(0, 0, 0);
  h.rotation.y = 0;
  rig.walk.setEffectiveWeight(0);
  rig.idle.setEffectiveWeight(1);
  rig.idle.time = 0;
  rig.mixer.update(0);
  h.updateMatrixWorld(true);
  const w = (o: THREE.Object3D) => o.getWorldPosition(V());
  const hips = legs.map((l) => w(l.upper)), knees = legs.map((l) => w(l.lower)), feet = legs.map((l) => w(l.foot));
  for (const [i, l] of legs.entries()) l.side = feet[i].z > 0 ? -1 : 1; // + = left (right is +z here)
  for (const a of arms) a.side = w(a.upper).z > 0 ? -1 : 1;
  const hipH = (hips[0].y + hips[1].y) / 2;
  const ankleH = (feet[0].y + feet[1].y) / 2;
  const thigh = (hips[0].distanceTo(knees[0]) + hips[1].distanceTo(knees[1])) / 2, shin = (knees[0].distanceTo(feet[0]) + knees[1].distanceTo(feet[1])) / 2;
  const legLen = thigh + shin;
  const pivot = w(spine.hips ?? spine.body);
  const sh = arms.map((a) => w(a.upper));
  const shMid = sh.reduce((s, q) => s.add(q), V()).multiplyScalar(1 / sh.length);
  const joints = [pivot, w(spine.abdomen), w(spine.torso), shMid];
  const hipMid = hips[0].clone().add(hips[1]).multiplyScalar(0.5);
  const limbSides = new Map<THREE.Object3D, number>();
  for (const limb of legs) for (const bone of [limb.upper, limb.lower, limb.foot]) limbSides.set(bone, limb.side);
  for (const limb of arms) for (const bone of [limb.upper, limb.lower, limb.hand, ...limb.fingers, ...limb.thumb]) limbSides.set(bone, limb.side);
  const shape = standingShape(rig,limbSides,()=>frontDepths(rig, hipMid.x, shMid.x, shMid.y, pivot, feet[legs[0].side > 0 ? 0 : 1], legs.flatMap((_, i) => [[hips[i], knees[i]], [knees[i], feet[i]]] as [THREE.Vector3, THREE.Vector3][])));
  const front=shape.front;
  v.dims = {
    hipH,
    pivotH: pivot.y,
    ankleH,
    legLen,
    thigh,
    shin,
    sh: { f: shMid.x - pivot.x, up: shMid.y - pivot.y },
    chain: joints.slice(1).map((q, i) => ({ f: q.x - joints[i].x, up: q.y - joints[i].y })),
    shHalf: sh.length > 1 ? Math.abs(sh[0].z - sh[1].z) / 2 : 0.19,
    armLen: armLen(arms[0]),
    pivotF: pivot.x - hipMid.x,
    pivotUp: pivot.y - hipH,
    lieHip: front.body,
    chestDepth: front.chest,
    trunk: { ...front.trunk, arm: armLengths(arms[0]) },
    foot: front.foot,
  };
  v.ankle = legs.map((l) => ankleLocal(l));
  v.footRest = legs.map((l) => l.foot.getWorldQuaternion(new THREE.Quaternion()));
  v.made = new Map(poseBones(rig.model).map((o) => [o, { p: o.position.clone(), q: o.quaternion.clone() }]));
  v.footLat = feet.map((f) => f.z);
  v.surf = shape.surf;
  v.stairShoes=stairShoeRefs(rig,v.legs);
  v.stairContact=measureStairRigContact(rig,v.legs,v.stairShoes,legLen);
  h.position.copy(p0);
  h.rotation.y = r0;
  h.updateMatrixWorld(true);
}

/** Body part of a skinned vertex, by the bone that weighs most on it (rig bone names, rig.ts). */
export type BodyPart = 'torso' | 'head' | 'arm' | 'hand' | 'leg' | 'foot' | 'pack';
function partOf(bone: string): BodyPart {
  if (/^(Wrist|Thumb|Index|Middle|Ring|Pinky)/.test(bone)) return 'hand';
  if (/^(Shoulder|UpperArm|LowerArm)/.test(bone)) return 'arm';
  if (/^(Neck|Head)/.test(bone)) return 'head';
  if (/^(UpperLeg|LowerLeg)/.test(bone)) return 'leg';
  if (/^(Foot|Toe)/.test(bone)) return 'foot';
  if (bone === PACK_BONE) return 'pack';
  return 'torso';
}

/** Skinned vertices of a rig in world space (every `stride`-th), each with its body part. */
function skinnedPoints(rig: Rig, stride: number, out: (p: THREE.Vector3, part: BodyPart, mesh: THREE.SkinnedMesh, i: number, bone: string) => void) {
  rig.holder.updateMatrixWorld(true);
  const p = V(), idx = new THREE.Vector4(), wt = new THREE.Vector4();
  rig.model.traverse((o) => {
    const m = o as THREE.SkinnedMesh;
    if (!m.isSkinnedMesh || !m.geometry.attributes.skinIndex || m.userData[BODY_DRAW]) return;
    const pos = m.geometry.attributes.position, si = m.geometry.attributes.skinIndex as THREE.BufferAttribute, sw = m.geometry.attributes.skinWeight as THREE.BufferAttribute;
    const indices=Array.from({length:Math.ceil(pos.count/stride)},(_,i)=>i*stride);let at=0;
    eachSkinnedWorld([{mesh:m,idx:indices}],p,p=>{
      const i=indices[at++];
      idx.fromBufferAttribute(si, i);
      wt.fromBufferAttribute(sw, i);
      let k = 0;
      for (let j = 1; j < 4; j++) if (wt.getComponent(j) > wt.getComponent(k)) k = j;
      const bone = m.skeleton.bones[idx.getComponent(k)]?.name ?? ''; out(p, partOf(bone), m, i, bone);
    });
  });
}

/** Skinned vertices of a mesh (indices). Bodies of one template share the lists, so nothing may write to them. */
type VertexRefs = { mesh: THREE.SkinnedMesh; idx: readonly number[] }[];
type RestCache = { key: string; n: number; refs: VertexRefs };
/** The same while its lists are being gathered. */
type GatheredRefs = { mesh: THREE.SkinnedMesh; idx: number[] }[];

type StoredRefs={mesh:number;idx:readonly number[]}[];
type ShapeStamp={geometry:THREE.BufferGeometry;attributes:(THREE.BufferAttribute|THREE.InterleavedBufferAttribute)[];versions:number[]};
type StandingShape={stamps:ShapeStamp[];front:ReturnType<typeof frontDepths>;body:StoredRefs;leg:Map<number,StoredRefs>;foot:Map<number,StoredRefs>;hand:Map<number,StoredRefs>};
const standingShapes=new WeakMap<Template,StandingShape>();
/** The same immutable template in Idle0 has the same surface measurements for every actor. Cache numbers and vertex
 * indices only: mesh references are rebound to this actor, never retained
 * from the actor that first measured them.
 * Attribute replacement/version changes invalidate the cache (kit shape edits and geometry updates). */
function standingShape(rig:Rig,limbSides:ReadonlyMap<THREE.Object3D,number>,measureFront:()=>ReturnType<typeof frontDepths>){
 const meshes:THREE.SkinnedMesh[]=[];
 rig.model.traverse(o=>{if((o as THREE.SkinnedMesh).isSkinnedMesh&&!o.userData[BODY_DRAW])meshes.push(o as THREE.SkinnedMesh);});
 const attributes=(m:THREE.SkinnedMesh)=>[...Object.values(m.geometry.attributes),...Object.values(m.geometry.morphAttributes).flat()];
 const version=(a:THREE.BufferAttribute|THREE.InterleavedBufferAttribute)=>'version'in a?a.version:a.data.version;
 const old=standingShapes.get(rig.template);
 const matches=old&&old.stamps.length===meshes.length&&old.stamps.every((s,i)=>{
  const a=attributes(meshes[i]);
  return s.geometry===meshes[i].geometry&&s.attributes.length===a.length&&a.every((v,k)=>v===s.attributes[k]&&version(v)===s.versions[k]);
 });
 if(old&&matches){
  const bind=(refs:StoredRefs):VertexRefs=>refs.map(r=>({mesh:meshes[r.mesh],idx:r.idx}));
  return{
   front:{...old.front,foot:old.front.foot.map(p=>[...p] as [number,number])},
   surf:{body:bind(old.body),leg:new Map([...old.leg].map(([side,r])=>[side,bind(r)])),foot:new Map([...old.foot].map(([side,r])=>[side,bind(r)])),hand:new Map([...old.hand].map(([side,r])=>[side,bind(r)]))},
  };
 }
 const front=measureFront(),surf=surfaceRefs(rig,limbSides),save=(refs:VertexRefs):StoredRefs=>refs.map(r=>({mesh:meshes.indexOf(r.mesh),idx:r.idx}));
 standingShapes.set(rig.template,{
  stamps:meshes.map(m=>{const a=attributes(m);return{geometry:m.geometry,attributes:a,versions:a.map(version)};}),
  front:{...front,foot:front.foot.map(p=>[...p] as [number,number])},
  body:save(surf.body),leg:new Map([...surf.leg].map(([side,r])=>[side,save(r)])),foot:new Map([...surf.foot].map(([side,r])=>[side,save(r)])),hand:new Map([...surf.hand].map(([side,r])=>[side,save(r)])),
 });
 return{front,surf};
}

/** Foot and hand vertices of a rig, per side (+1 = the person's left: z < 0 with the holder at the origin facing +x). */
function surfaceRefs(rig: Rig, limbSides: ReadonlyMap<THREE.Object3D, number>) {
  const out: { leg: Map<number, GatheredRefs>; foot: Map<number, GatheredRefs>; hand: Map<number, GatheredRefs>; body: GatheredRefs } = { leg:new Map(), foot: new Map(), hand: new Map(), body: [] };
  const p = V(), idx = new THREE.Vector4(), wt = new THREE.Vector4();
  rig.holder.updateMatrixWorld(true);
  rig.model.traverse((o) => {
    const m = o as THREE.SkinnedMesh;
    if (!m.isSkinnedMesh || !m.geometry.attributes.skinIndex || m.userData[BODY_DRAW]) return;
    const pos = m.geometry.attributes.position, si = m.geometry.attributes.skinIndex as THREE.BufferAttribute, sw = m.geometry.attributes.skinWeight as THREE.BufferAttribute;
    const contacts:{i:number;part:'foot'|'hand'|'leg';side?:number}[]=[];
    for (let i = 0; i < pos.count; i++) {
      idx.fromBufferAttribute(si, i);
      wt.fromBufferAttribute(sw, i);
      let k = 0;
      for (let j = 1; j < 4; j++) if (wt.getComponent(j) > wt.getComponent(k)) k = j;
      const bone = m.skeleton.bones[idx.getComponent(k)], part = partOf(bone?.name ?? '');
      // a sample of the torso, hips and head: what a body lying on the ground rests on
      if ((part === 'torso' || part === 'head') && i % 3 === 0) { let r = out.body.find((q) => q.mesh === m); if (!r) out.body.push((r = { mesh: m, idx: [] })); r.idx.push(i); }
      if (part !== 'foot' && part !== 'hand' && part !== 'leg') continue;
      // A crossed idle stance can put one foot's vertices across the body midline.
      // Support follows the owning limb, including toes/fingers under its bones.
      let owner: THREE.Object3D | null = bone ?? null;
      while (owner && !limbSides.has(owner)) owner = owner.parent;
      contacts.push({i,part,side:owner ? limbSides.get(owner) : undefined});
    }
    let at=0;eachSkinnedWorld([{mesh:m,idx:contacts.map(c=>c.i)}],p,p=>{
      const {i,part,side:ownedSide}=contacts[at++];
      const side = ownedSide ?? (p.z < 0 ? 1 : -1), map = out[part];
      const refs = map.get(side) ?? [];
      let r = refs.find((q) => q.mesh === m);
      if (!r) refs.push((r = { mesh: m, idx: [] }));
      r.idx.push(i);
      map.set(side, refs);
    });
  });
  return out;
}

/** PERF-PASSES: the lift that rests a lying body's back and head just on the ground: the largest (ground + 0.012 − y)
 *  over its sampled torso / head vertices (~1,000 a body). Every 8th pose, and whenever the layout or the floor rule
 *  changes (moved 5 cm, turned 0.01 rad), every sample is skinned and the REST_KEEP lowest relative to the ground are kept; the poses between read only
 *  those (in 8 frames breathing moves a back by well under a millimetre, so the lowest sample stays among them). */
const REST_KEEP = 48, REST_FULL_EVERY = 8;
export function restNeed(v: View, layout: string, bench: number, floor: number): number {
  const all = bench ? headAndTrunk(v).trunk : v.surf.body ?? []; // (#11264: on a bed the back lies, and the head after it, `headOnBed`)
  const h = v.rig.holder, key = `${layout}|${bench}|${Math.round(h.position.x * 20)}|${Math.round(h.position.z * 20)}|${Math.round(h.rotation.y * 100)}`, c = v.restCache, under = (x: number, z: number) => (bench ? floor : groundUnder(x, z, floor)) + 0.012;
  const r = restOn(c, key, REST_FULL_EVERY, all, under);
  v.restCache = r.cache;
  return r.need;
}
/** How far these vertices must rise to rest on `under`; with the REST_KEEP nearest to it, which are all it reads while `key` stays, `every` times. */
function restOn(c: RestCache | undefined, key: string, every: number, all: VertexRefs, under: (x: number, z: number, y: number) => number): { need: number; cache: RestCache } {
  let need = -Infinity;
  if (c && c.key === key && ++c.n < every) { eachSkinnedWorld(c.refs, _vp, (p) => { need = Math.max(need, under(p.x, p.z, p.y) - p.y); }); return { need, cache: c }; }
  const scored: { mesh: THREE.SkinnedMesh; i: number; n: number }[] = [];
  for (const r of all) { let k = 0; eachSkinnedWorld([r], _vp, (p) => { const n = under(p.x, p.z, p.y) - p.y; scored.push({ mesh: r.mesh, i: r.idx[k++], n }); if (n > need) need = n; }); }
  scored.sort((a, b) => b.n - a.n);
  const refs: GatheredRefs = [];
  for (const s of scored.slice(0, REST_KEEP)) { let r = refs.find((q) => q.mesh === s.mesh); if (!r) refs.push((r = { mesh: s.mesh, idx: [] })); r.idx.push(s.i); }
  return { need, cache: { key, n: 0, refs } };
}
/** #11264: what of a body's surface is its head (hair and hat too), and what its trunk. */
const parted = new WeakMap<VertexRefs, { head: VertexRefs; trunk: VertexRefs }>();
function headAndTrunk(v: View): { head: VertexRefs; trunk: VertexRefs } {
  const all = v.surf.body ?? []; let out = parted.get(all); if (out) return out;
  const on = new Set<THREE.Object3D>(); v.spine?.head?.traverse((o) => on.add(o));
  const split = (head: boolean) => all.map((r) => { const { skinIndex, skinWeight } = r.mesh.geometry.attributes, bones = r.mesh.skeleton.bones;
    return { mesh: r.mesh, idx: r.idx.filter((i) => { let k = 0; for (let j = 1; j < 4; j++) if (skinWeight.getComponent(i, j) > skinWeight.getComponent(i, k)) k = j; return on.has(bones[skinIndex.getComponent(i, k)]) === head; }) }; }).filter((r) => r.idx.length);
  parted.set(all, out = { head: split(true), trunk: split(false) }); return out;
}
/** #11395: a place to lie in that is lower than this is a mat or a carpet, m: flat, and walked on like the ground (the engine's `place::FLAT`). */
const LOW_PLACE = 0.22;
/** #11395: whoever lies on a mat lies on it with their legs too, as on the bare ground (`settle`): the clip holds them in the air, stiff from the head on. By share `k`;
 *  once they lie still, as far as it was then. */
function limbsOnMat(v: View, spine: Spine, floor: number, k: number): void {
  if (k <= 1e-4 || v.legs.length < 2 || !spine.head) return;
  const b = { spine, legs: v.legs, holder: v.rig.holder }, key = v.restCache!.key, y = b.holder.position.y, rise = (by: number) => { if (Number.isFinite(by)) b.holder.position.y += by; };
  if (k >= 1 && (v.since ?? Infinity) > HEAD_SETTLED && v.onMat?.key === key) { tipped(b, v.onMat.tip); rise(v.onMat.up); b.holder.updateMatrixWorld(true); return; }
  const tip = settle(b, k, (part) => groundNeed(v, floor, part, false, true, true), rise); v.onMat = { key, tip, up: b.holder.position.y - y };
}
/** The drawn skin of a part of a body, each point in the world. */
const skinOf = (refs: VertexRefs | undefined) => (each: (q: THREE.Vector3) => void) => eachSkinnedWorld(refs, _vp, each);
/** #11264: whoever lies with their back on a bed lies on it with their head too: it is behind the back's line, so it comes up at the neck as far as
 *  that takes (by share `k`), HEAD_UP at most. */
const HEAD_UP = .95, /** lying still from then on, s */ HEAD_SETTLED = 3;
function headOnBed(v: View, floor: number, k: number): void {
  const head = v.spine?.head, refs = headAndTrunk(v).head; if (!head || !refs.length) return;
  const pivot = head.getWorldPosition(V()), crown = pivot.clone().sub(v.spine!.body.getWorldPosition(V())).setY(0); if (crown.lengthSq() < 1e-4) return;
  crown.normalize(); const axis = V().crossVectors(crown, UP), rest = head.quaternion.clone(), at = V(), key = v.restCache!.key, settled = k >= 1 && (v.since ?? Infinity) > HEAD_SETTLED;
  // (settled, it goes on from where it was: one look at the head's points a picture in place of up to five)
  let tip = settled && v.headTip?.key === key ? v.headTip.tip : 0; if (tip > 0) turn(head, axis, tip);
  for (let n = 0; n < 5; n++) {
    let need = 0, lever = 0; eachSkinnedWorld(refs, _vp, (p) => { const under = floor + 0.012 - p.y; if (under > need) { need = under; lever = at.copy(p).sub(pivot).dot(crown); } });
    if (need < 0.002 || tip >= HEAD_UP) break;
    tip = Math.min(HEAD_UP, tip + need / Math.max(0.08, lever)); head.quaternion.copy(rest); turn(head, axis, tip);
  }
  v.headTip = settled ? { key, tip } : undefined;
  if (tip > 0 && k < 1) { head.quaternion.copy(rest); turn(head, axis, tip * k); }
}
/** #11075: the same for a part of one asleep on the ground. Settled, it only breathes. Its seat is what is near its hip joints, of its trunk and its thighs. */
const SEAT_ROUND = .22, _vq = V();
function groundNeed(v: View, floor: number, part: AsleepPart, settled: boolean, lies = false, flat = false): number {
  const h = v.rig.holder.position, { leg, foot, hand, body } = v.surf, seat = part === 'seat', hip = v.legs[0].upper.getWorldPosition(V()).add(v.legs[1].upper.getWorldPosition(_vq)).multiplyScalar(.5), round = (SEAT_ROUND * (v.rig.template.bodyScale ?? 1)) ** 2;
  const all = typeof part === 'number' ? [...leg?.get(part) ?? [], ...foot.get(part) ?? []] : [...leg?.values() ?? [], ...(seat ? [flat ? headAndTrunk(v).trunk : body ?? []] : [...foot.values(), ...hand.values()])].flat();
  const r = restOn(settled ? v.asleepCache?.[part] : undefined, `${v.activity}|${Math.round(h.x * 20)}|${Math.round(h.z * 20)}|${Math.round(v.rig.holder.rotation.y * 100)}|${floor}`, 90 + Math.floor(v.vary * 60), all, (x, z, y) => ((x - hip.x) ** 2 + (y - hip.y) ** 2 + (z - hip.z) ** 2 < round || lies && seat) === seat ? (flat ? floor : groundUnder(x, z, floor)) + .008 : -Infinity);
  if (settled) (v.asleepCache ??= {})[part] = r.cache; else v.asleepCache = undefined;
  return r.need;
}
/** How far the drawn skin reaches the way `N` points (world m, its dot product). */
function highestAlong(refs: VertexRefs | undefined, N: THREE.Vector3) {
  let high = -Infinity;
  eachSkinnedWorld(refs ?? [], _vp, (p) => { high = Math.max(high, p.dot(N)); });
  return high;
}
/** Lowest point (world y) of these vertices as rendered now (bone world matrices up to date): lowest-point.ts. */
export function lowestY(refs: VertexRefs | undefined) {
  let low = Infinity;
  for (const r of refs ?? []) low = Math.min(low, bonesOnly(r.mesh) ? lowestOf(r.mesh, r.idx) : lowestEach(r));
  return low;
}
/** How far the lowest of these vertices is over what a seated foot can rest on (`seatedSupportY`). */
function overSupport(refs: VertexRefs | undefined, rootY: number, ground: ((x: number, z: number) => number | null) | null) {
  const bears = (x: number, z: number) => seatedSupportY(rootY, ground?.(x, z)); let low = Infinity;
  for (const r of refs ?? []) if (!bonesOnly(r.mesh)) eachSkinnedWorld([r], _vp, (p) => { low = Math.min(low, p.y - bears(p.x, p.z)); });
    else low = Math.min(low, ground ? lowestOver(r.mesh, r.idx, rootY, NEARBY, bears) : lowestOf(r.mesh, r.idx) - rootY);
  return low;
}
/** The same, each vertex worked out whole: for a mesh with morphs, and what the test holds the other against. */
export function lowestEach(r: VertexRefs[number]) {
  let low = Infinity;
  eachSkinnedWorld([r], _vp, (p) => { low = Math.min(low, p.y); });
  return low;
}
/** Bones alone move its vertices. */
const bonesOnly = (m: THREE.SkinnedMesh) => m.isSkinnedMesh && !(m.geometry.morphAttributes.position && m.morphTargetInfluences) && !!m.geometry.attributes.skinIndex;
const _vp = new THREE.Vector3();
/** PERF-PASSES: each vertex's world position as rendered now, exactly `mesh.getVertexPosition(i, out).applyMatrix4(mesh.matrixWorld)`
 *  (three 0.186's SkinnedMesh.applyBoneTransform, the same operations in the same order), but each bone's skinning
 *  matrix (bone.matrixWorld × boneInverse) is formed once per call instead of once per vertex influence: a lying body
 *  rests on ~1,000 sampled torso / head vertices every pose (Eden 2026: most of humans.render while orbiting). */
const _skinM: THREE.Matrix4[] = [], _skinB = new THREE.Vector4(), _skinT = new THREE.Vector4(), _skinI = new THREE.Vector4(), _skinW = new THREE.Vector4();
let _skinMark = new Uint32Array(0), _skinGen = 0;
export function eachSkinnedWorld(refs: VertexRefs | undefined, out: THREE.Vector3, each: (p: THREE.Vector3) => void) {
  eachSkinned(refs,out,each,true);
}
function eachSkinned(refs: VertexRefs | undefined, out: THREE.Vector3, each: (p: THREE.Vector3) => void, world:boolean) {
  for (const r of refs ?? []) {
    const m = r.mesh as THREE.SkinnedMesh, g = m.geometry;
    if (!bonesOnly(m)) { for (const i of r.idx) {m.getVertexPosition(i,out);if(world)out.applyMatrix4(m.matrixWorld);each(out);} continue; }
    const bones = m.skeleton.bones, inverses = m.skeleton.boneInverses, pos = g.attributes.position, si = g.attributes.skinIndex, sw = g.attributes.skinWeight;
    if (_skinMark.length < bones.length) _skinMark = new Uint32Array(bones.length * 2);
    while (_skinM.length < bones.length) _skinM.push(new THREE.Matrix4());
    if (++_skinGen === 0xffffffff) { _skinMark.fill(0); _skinGen = 1; }
    for (const i of r.idx) {
      out.fromBufferAttribute(pos, i);
      _skinI.fromBufferAttribute(si as THREE.BufferAttribute, i); _skinW.fromBufferAttribute(sw as THREE.BufferAttribute, i);
      _skinB.set(out.x, out.y, out.z, 1).applyMatrix4(m.bindMatrix);
      out.set(0, 0, 0);
      for (let k = 0; k < 4; k++) {
        const w = _skinW.getComponent(k); if (w === 0) continue;
        const b = _skinI.getComponent(k), mat = _skinM[b];
        if (_skinMark[b] !== _skinGen) { mat.multiplyMatrices(bones[b].matrixWorld, inverses[b]); _skinMark[b] = _skinGen; }
        out.addScaledVector(_skinT.copy(_skinB).applyMatrix4(mat), w);
      }
      out.applyMatrix4(m.bindMatrixInverse);if(world)out.applyMatrix4(m.matrixWorld);each(out);
    }
  }
}

/** Three computes this on the first draw even for a body with frustum culling off (opaque depth sorting). The same
 * vertex order and Sphere.expandByPoint keep its result exact; only repeated bone-matrix multiplication is removed. */
export function computeBodySphere(this:THREE.SkinnedMesh){
 const sphere=this.boundingSphere??(this.boundingSphere=new THREE.Sphere());sphere.makeEmpty();
 const idx=Array.from({length:this.geometry.attributes.position.count},(_,i)=>i);
 eachSkinned([{mesh:this,idx}],new THREE.Vector3(),p=>sphere.expandByPoint(p),false);
}

/** Points [forward, right] of a cut → its convex outline. */
function outlineOf(points: readonly [number, number][]): [number, number][] {
  const p = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]), half = (list: readonly [number, number][]) => {
    const out: [number, number][] = [];
    for (const q of list) { while (out.length > 1 && (out.at(-1)![0] - out.at(-2)![0]) * (q[1] - out.at(-2)![1]) - (out.at(-1)![1] - out.at(-2)![1]) * (q[0] - out.at(-2)![0]) <= 0) out.pop(); out.push(q); }
    return out.slice(0, -1);
  };
  return p.length < 3 ? p : [...half(p), ...half([...p].reverse())];
}
/** #11292: the outlines of what is given of each mesh (vertex → where it is), every BAND from `low` up. */
const BAND = 0.05;
function cutsOf(meshes: ReadonlyMap<THREE.SkinnedMesh, ReadonlyMap<number, THREE.Vector3>>, low: number): Trunk['cuts'] {
  const cuts = new Map<number, [number, number][]>();
  for (const [mesh, at] of meshes) {
    const index = mesh.geometry.index, count = index?.count ?? mesh.geometry.attributes.position.count;
    for (let t = 0; t < count; t += 3) {
      const corners = [0, 1, 2].map((k) => at.get(index ? index.getX(t + k) : t + k)); if (corners.some((c) => !c)) continue;
      for (let k = 0; k < 3; k++) {
        const [a, b] = [corners[k]!, corners[(k + 1) % 3]!].sort((p, q) => p.y - q.y);
        for (let n = Math.ceil(Math.max(low, a.y) / BAND); n * BAND < b.y; n++) { const m = (n * BAND - a.y) / (b.y - a.y); let cut = cuts.get(n); if (!cut) cuts.set(n, cut = []); cut.push([a.x + (b.x - a.x) * m, a.z + (b.z - a.z) * m]); }
      }
    }
  }
  return [...cuts].sort((a, b) => a[0] - b[0]).map(([n, points]) => ({ up: n * BAND, outline: outlineOf(points) })).filter((c) => c.outline.length > 2);
}
/** #11292: Trunk.arm of an arm. */
function armLengths(a: Arm): Trunk['arm'] {
  const at = (o: THREE.Object3D) => o.getWorldPosition(V()), wrist = at(a.hand), middle = palm(a, V());
  return [at(a.upper).distanceTo(at(a.lower)), at(a.lower).distanceTo(wrist), wrist.distanceTo(middle), a.fingers.length < 16 ? 0.24 * armLen(a) : at(a.fingers[7]).distanceTo(middle)];
}
/**
 * Front depths of the body in the Idle pose (holder at the origin facing +x): `body` = how far the front of the
 * torso is ahead of the hip joints, or a leg's surface (above the shoes) from its bones, whichever is more (lying on
 * the stomach with the pelvis pitched 90° and the legs straight, the hip joints are this high above the floor);
 * `chest` = how far the front of the chest (torso vertices within 0.25 m below the shoulders) is ahead of the shoulder
 * joints (lying flat, the shoulder joints this high); `foot` = a sample of the foot's surface about its ankle.
 */
function frontDepths(rig: Rig, hipX: number, shX: number, shY: number, pivot: THREE.Vector3, ankle: THREE.Vector3, legBones: [THREE.Vector3, THREE.Vector3][]) {
  const seg = new THREE.Line3(), q = V();
  let body = 0, chest = 0;
  const foot: [number, number][] = [], worn = new Map<THREE.SkinnedMesh, Map<number, THREE.Vector3>>(), head = { low: Infinity, xs: [] as number[] };
  skinnedPoints(rig, 1, (p, part, mesh, i, bone) => {
    // (what is worn on the back goes with the trunk, also on a bone of its own (#11303), and so do the shoulder blades)
    if (part === 'torso' || /^(Shoulder|Pack)/.test(bone)) { let of = worn.get(mesh); if (!of) worn.set(mesh, of = new Map()); of.set(i, p.clone()); }
    if (part === 'head' && p.y > shY + 0.08) { head.low = Math.min(head.low, p.y); head.xs.push(p.x); }
    if (part === 'foot' && p.z * ankle.z > 0) foot.push([+(p.x - ankle.x).toFixed(4), +(p.y - ankle.y).toFixed(4)]);
    if (part === 'torso') body = Math.max(body, p.x - hipX);
    // a leg lies straight: its front is its radius about the bone (the Idle clip stands with a knee forward)
    if (part === 'leg' && p.y > 0.2) body = Math.max(body, Math.min(...legBones.map(([a, b]) => seg.set(a, b).closestPointToPoint(p, true, q).distanceTo(p))));
    if (part === 'torso' && p.y < shY + 0.02 && p.y > shY - 0.25) chest = Math.max(chest, p.x - shX);
  });
  const xs = head.xs.sort((a, b) => a - b), r = 0.11 * (shY / BODY_MODEL.shoulderHeight), trunk: Omit<Trunk, 'arm'> = { f: pivot.x, head: { f: xs.length ? xs[xs.length >> 1] : shX, up: (xs.length ? head.low : shY + 0.1) + r, r },
    cuts: cutsOf(worn, pivot.y) };
  return { body: body + 0.005, chest, trunk, foot: foot.filter((_, i) => i % 3 === 0) };
}

/** How a head stands on its trunk in the bind pose, where it looks straight ahead. */
const AHEAD = new WeakMap<THREE.Object3D, THREE.Quaternion>();
/** The head by `k` of the way to straight ahead on its trunk. The head alone: the neck carries the shoulders. */
function headStraight(head: THREE.Object3D, trunk: THREE.Object3D, k: number) {
  let ahead = AHEAD.get(head);
  if (!ahead) {
    let root = head, sk: THREE.Skeleton | undefined; while (root.parent) root = root.parent;
    root.traverse((o) => { const s = (o as THREE.SkinnedMesh).skeleton; if (!sk && s?.bones.includes(head as THREE.Bone) && s.bones.includes(trunk as THREE.Bone)) sk = s; });
    const inverse = (o: THREE.Object3D) => sk!.boneInverses[sk!.bones.indexOf(o as THREE.Bone)];
    AHEAD.set(head, ahead = sk ? new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().extractRotation(inverse(trunk).clone().multiply(inverse(head).clone().invert()))) : head.quaternion.clone());
  }
  head.quaternion.slerp(head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert().multiply(trunk.getWorldQuaternion(new THREE.Quaternion())).multiply(ahead), k);
}
/** The body's forward and right, turned by `yaw` rad to its left. */
function turnedBy(yaw: number): [THREE.Vector3, THREE.Vector3] {
  const c = Math.cos(yaw), s = Math.sin(yaw); return yaw ? [V().copy(_fwd).multiplyScalar(c).addScaledVector(_right, -s), V().copy(_right).multiplyScalar(c).addScaledVector(_fwd, s)] : [_fwd, _right];
}
/** Bend the upper body forward by `bend` rad at the hips (60 %), abdomen (20 %) and torso (20 %). */
function bendTorso(sp: Spine, bend: number) {
  _ax.crossVectors(UP, _fwd).normalize(); // rotating up about up×fwd tips it forward
  const [a, b, c] = BEND_SHARE;
  // #6499: three turns down one chain; the arms and the head are brought along once, after the last
  if (sp.hips) turn(sp.hips, _ax, bend * a, false);
  turn(sp.abdomen, _ax, bend * (sp.hips ? b - a : b), false);
  turn(sp.torso, _ax, bend * (c - b), false);
  (sp.hips ?? sp.abdomen).updateMatrixWorld(true);
}

/** Evaluate the recorded prior water pose before blending to this frame's target. */
function applyWaterPose(v:View,motion:WaterMotion){
 if(motion.kind==='surface-swim')surfaceSwimBody(v,motion);if(motion.floating)waterLegs(v,motion);
 const targets=v.arms.map((arm,i)=>{const q=motion.hands[armSide(v,i)==='left'?0:1];return V().copy(v.rig.holder.position).addScaledVector(_fwd,q[0]).addScaledVector(_right,q[1]).addScaledVector(UP,q[2]);});reachTo(v,targets,false);closeHands(v,targets.map(()=>0));
}

/** Cosmetic surface swim: turn the rig around its own hips and keep those
 * hips just below the recorded datum. Holder/root/contact remain untouched;
 * this is no horizontal capsule, collision or support authority. */
function surfaceSwimBody(v:View,motion:WaterMotion){
 if(!v.spine||v.legs.length<2||!v.dims)return;
 const sp=v.spine,h=v.rig.holder;
 _ax.crossVectors(UP,_fwd).normalize();
 turn(sp.body,_ax,motion.bodyPitch);
 h.updateMatrixWorld(true);
 const hipMid=v.legs.reduce((sum,l)=>sum.add(l.upper.getWorldPosition(V())),V()).multiplyScalar(1/v.legs.length);
 const goal=h.position.clone().addScaledVector(UP,motion.hipUp);
 place(sp.body,sp.body.getWorldPosition(V()).add(goal).sub(hipMid));
 if(sp.head)turn(sp.head,_ax,-motion.bodyPitch*.55);
 h.updateMatrixWorld(true);
}

/** Buoyant kicks solve baked foot targets. Surface strokes extend the legs behind
 * the rotated hips; treading retains the upright clip. Native root stays fixed. */
function waterLegs(v:View,motion:WaterMotion){
 if(v.legs.length<2||!v.dims)return;
 const goals=v.legs.map((l,i)=>{
  const kick=motion.feet[l.side>0?0:1];
  if(motion.kind==='surface-swim'){
   const hip=l.upper.getWorldPosition(V());
   const length=hip.distanceTo(l.lower.getWorldPosition(V()))+l.lower.getWorldPosition(V()).distanceTo(l.lower.localToWorld(v.ankle[i].clone()));
   return {p:hip.addScaledVector(_fwd,-length*.965*Math.sin(motion.bodyPitch)+kick[0]).addScaledVector(_right,kick[1]).addScaledVector(UP,-length*.965*Math.cos(motion.bodyPitch)+kick[2]),q:footPitch(v,i,-Math.PI/2-motion.bodyPitch)};
  }
  return {p:l.foot.getWorldPosition(V()).addScaledVector(_fwd,kick[0]).addScaledVector(_right,kick[1]).addScaledVector(UP,kick[2]),q:l.foot.getWorldQuaternion(new THREE.Quaternion())};
 });
 v.legs.forEach((l,i)=>{
  legTo(l,v.ankle[i],goals[i].p,motion.kind==='surface-swim'?V().copy(UP).negate().addScaledVector(_right,-l.side*.05):V().copy(_fwd).addScaledVector(UP,.2).addScaledVector(_right,-l.side*.15),motion.kind==='surface-swim'?.995:.97,goals[i].q);
  if(motion.kind==='surface-swim'){
   // The original three rigs' forefoot is bone-local +Y. Idle feet can toe out:
   // calibrate the pointed foot to its actual solved shin, not the Idle heading.
   const q=l.foot.getWorldQuaternion(new THREE.Quaternion()),toe=V().set(0,1,0).applyQuaternion(q),shin=l.foot.getWorldPosition(V()).sub(l.lower.getWorldPosition(V())).normalize();
   setWorldQuat(l.foot,new THREE.Quaternion().setFromUnitVectors(toe,shin).multiply(q));
  }
 });
}

/** Planted groove: solve both legs back to the clip's original world ankle
 * pose after moving/twisting the pelvis. No foot lift, root displacement or new
 * support. Existing hand IK runs afterward against unchanged recorded targets. */
/** Standing cycles: feet apart (each side) under a hopping pelvis; the feet keep their rest orientation. */
const _inv = new THREE.Matrix4();
/** Lying on the back: each leg nearly straight from its hip along the body, a hand's width apart, the knee toward
 * the sky, the heel resting on the ground at `floor` (the foot keeps its clip angle, so the toes point up). */
/** The ground a body lying along heading (c, s) from its hips at (x, z) rests on: the highest of the ground under
 * its head, back, hips and knees (so nothing sinks on a slope), never below the engine's own height. */
const _tilt = new THREE.Quaternion(), _axis = new THREE.Vector3();
/** The ground a body lying along heading (c, s) from its hips at (x, z) rests on: a straight-line fit of the visual
 * ground under its head, back, hips and knees — height at the hips (never below the engine's own) and rise per metre
 * along the heading (0 on flat ground or without a ground sampler). */
function lyingFloor(y: number, x: number, z: number, c: number, s: number) {
  const humanGround = humanGroundSampler();
  if (!humanGround) return { y, k: 0 };
  const pts: [number, number][] = [];
  for (const d of [-1.45, -0.9, -0.4, 0, 0.5]) { const g = humanGround(x + c * d, z + s * d); if (g !== null && Number.isFinite(g) && Math.abs(g - y) < 0.8) pts.push([d, g]); }
  if (pts.length < 2) return { y, k: 0 };
  const md = pts.reduce((a, p) => a + p[0], 0) / pts.length, mg = pts.reduce((a, p) => a + p[1], 0) / pts.length;
  let num = 0, den = 0; for (const [d, g] of pts) { num += (d - md) * (g - mg); den += (d - md) * (d - md); }
  const k = Math.max(-0.45, Math.min(0.45, den > 0 ? num / den : 0));
  return { y: Math.max(y, mg - k * md), k: Math.abs(k) < 0.01 ? 0 : k };
}
/** Ground under a point (the viewer's visual ground where known, else the given floor). */
const groundUnder = (x: number, z: number, floor: number) => { const g = humanGroundSampler()?.(x, z); return g !== null && g !== undefined && Number.isFinite(g) && Math.abs(g - floor) < 0.8 ? g : floor; };
/** Lift (or lower) a body lying on its back so its torso / head rests just on the ground under each part of it. */
function restOnGround(v: View, h: THREE.Object3D, floor: number, bench = 0) {
  h.updateMatrixWorld(true);
  let need = -Infinity;
  need = restNeed(v, 'back', bench, floor);
  if (!Number.isFinite(need) || Math.abs(need) < 0.003) return;
  h.position.y += need; h.updateMatrixWorld(true);
}

function lyingLegs(v: View, floor: number, up = 0, planted = false) {
  // on a raised thing the feet stand on the ground beside it (sit-ups), or the legs lie on the thing (the sky watched from a hammock)
  const bench = planted ? up : 0, under = (x: number, z: number) => (up > 0 ? floor : groundUnder(x, z, floor));
  const hips = v.legs.map((l) => l.upper.getWorldPosition(V()));
  const mid = hips[0].clone().add(hips[1]).multiplyScalar(0.5);
  // along the body, from the head end to the hips (the clip's feet lie that way)
  const feet = v.legs.map((l) => l.foot.getWorldPosition(V()));
  const down = feet[0].clone().add(feet[1]).multiplyScalar(0.5).sub(mid).setY(0);
  if (down.lengthSq() < 1e-6) return;
  down.normalize();
  const across = V().crossVectors(UP, down).normalize();
  v.legs.forEach((l, i) => {
    const knee = l.lower.getWorldPosition(V()), len = hips[i].distanceTo(knee) + knee.distanceTo(feet[i]);
    const q = l.foot.getWorldQuaternion(new THREE.Quaternion());
    const side = Math.sign(V().subVectors(hips[i], mid).dot(across)) || (i ? -1 : 1);
    // on a bench: knees bent over its end, feet planted on the ground either side; on the ground: legs out long
    const goal = bench > 0 ? hips[i].clone().addScaledVector(down, len * 0.55).addScaledVector(across, side * 0.24).setY(floor - bench + 0.1)
      : hips[i].clone().addScaledVector(down, len * 0.96).addScaledVector(across, side * 0.06);
    if (!bench) goal.setY(under(goal.x, goal.z) + 0.1);
    legTo(l, v.ankle[i], goal, V().copy(UP).addScaledVector(across, side * 0.25), 0.999, q);
    l.foot.updateMatrixWorld(true);
    // rest the heel on the ground: lift (or lower) by the shoe's lowest point
    const low = lowestY(v.surf.foot.get(l.side));
    const sole = bench > 0 ? floor - bench : under(goal.x, goal.z);
    if (Number.isFinite(low) && Math.abs(low - (sole + 0.01)) > 0.005) legTo(l, v.ankle[i], goal.setY(goal.y + sole + 0.01 - low), V().copy(UP).addScaledVector(across, side * 0.25), 0.999, q);
  });
}

/** A free plank owns both legs; the idle clip's asymmetric stride is not a planted stance. Solve each leg from
 * its own hip to its measured rest lateral position, then fit its actual skinned shoe to support. No native root
 * is moved, and this layer never runs for held/native hand targets, seats, locomotion or airborne activities. */
function frontLegs(v: View, h: THREE.Object3D, floor: number, weight: number) {
  if (!v.dims) return;
  const yaw = h.rotation.y, q = new THREE.Quaternion().setFromAxisAngle(UP, yaw);
  v.legs.forEach((leg, i) => {
    const goal = new THREE.Vector3(0, 0, v.footLat[i]).applyQuaternion(q).add(h.position);
    goal.y = groundUnder(goal.x, goal.z, floor) + v.dims!.ankleH;
    const original = leg.foot.getWorldPosition(V()), originalRotation = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    goal.lerp(original, 1 - weight);
    const rotation = originalRotation.slerp(q.clone().multiply(v.footRest[i]), weight);
    for (let j = 0; j < 3; j++) {
      legTo(leg, v.ankle[i], goal, V().copy(UP).addScaledVector(_right, -leg.side * .15), .999, rotation);
      h.updateMatrixWorld(true);
      const low = lowestY(v.surf.foot.get(leg.side));
      if (!Number.isFinite(low)) break;
      const delta = groundUnder(goal.x, goal.z, floor) + .003 - low;
      if (Math.abs(delta) < .001) break;
      goal.y += delta > 0 ? delta : delta * weight;
    }
  });
}

/** #11275: how thick an arm is round its elbow, m, at 1.75 m. */
const ELBOW = .05;
/** #11275: a hand in the ground comes up onto it; then an elbow in it turns up about the line from shoulder to palm, on its own side, until it lies on it. */
function armOnGround(v: View, h: THREE.Object3D, arm: Arm, share = 1) {
  h.updateMatrixWorld(true);
  const at = palm(arm, V()), dip = share * (groundUnder(at.x, at.z, v.cur.p[1]) + .002 - lowestY(v.surf.hand.get(arm.side)));
  if (dip > 0) { const q = arm.hand.getWorldQuaternion(new THREE.Quaternion()), bends = arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V())); armTo(arm, at.setY(at.y + dip), 1, BODY_MODEL.maxExtension, h, bends); setWorldQuat(arm.hand, q); h.updateMatrixWorld(true); }
  const from = arm.upper.getWorldPosition(V()), to = palm(arm, V()), n = to.clone().sub(from).normalize(), out = arm.lower.getWorldPosition(V()).sub(from), along = out.dot(n), round = out.addScaledVector(n, -along).length();
  const up = UP.clone().addScaledVector(n, -n.y).normalize(), side = V().crossVectors(n, up), foot = from.addScaledVector(n, along), steep = round * up.y, ground = groundUnder(foot.x + out.x, foot.z + out.z, v.cur.p[1]);
  const need = ground + ELBOW * (v.rig.template.bodyScale ?? 1) - foot.y; if (steep < .01 || out.y >= need) return;
  const c = Math.min(1, need / steep), q = arm.hand.getWorldQuaternion(new THREE.Quaternion());
  armTo(arm, to, 1, BODY_MODEL.maxExtension, h, up.multiplyScalar(c).addScaledVector(side, Math.sign(out.dot(side)) * Math.sqrt(1 - c * c)));
  setWorldQuat(arm.hand, q); h.updateMatrixWorld(true);
}

/** Pose interpolation can dip an otherwise clear free limb. Correct only actual penetration after blending;
 * unweighted limbs above support stay unweighted. Native hands, props, seats and locomotion never enter here. */
function fitFreeGround(v: View, h: THREE.Object3D, floor: number) {
  for (let pass = 0; pass < 3; pass++) {
    h.updateMatrixWorld(true);
    const feet = v.legs.map(leg=>({p:leg.foot.getWorldPosition(V()),q:leg.foot.getWorldQuaternion(new THREE.Quaternion()),pole:leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()))}));
    const legLow=Math.min(...v.legs.map(leg=>lowestY(v.surf.leg?.get(leg.side))));
    if(v.spine&&Number.isFinite(legLow)&&legLow<floor+.002){
      place(v.spine.body,v.spine.body.getWorldPosition(V()).addScaledVector(UP,floor+.002-legLow));
      h.updateMatrixWorld(true);
      v.legs.forEach((leg,i)=>legTo(leg,v.ankle[i],feet[i].p,feet[i].pole,.999,feet[i].q));
    }
    v.legs.forEach((leg, i) => {
      const at = leg.foot.getWorldPosition(V()), support = Math.max(floor, groundUnder(at.x, at.z, floor));
      const footLow = lowestY(v.surf.foot.get(leg.side)), legLow = lowestY(v.surf.leg?.get(leg.side));
      const low = Math.min(footLow, legLow);
      if (low >= support + .002 || !Number.isFinite(low)) return;
      const q = leg.foot.getWorldQuaternion(new THREE.Quaternion());
      const pole = leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()));
      legTo(leg, v.ankle[i], at.setY(at.y + support + .002 - low), pole, .999, q);
    });
    h.updateMatrixWorld(true);
    v.arms.forEach(arm => {
      const at = palm(arm, V()), support = Math.max(floor, groundUnder(at.x, at.z, floor));
      const low = lowestY(v.surf.hand.get(arm.side));
      if (low >= support + .002 || !Number.isFinite(low)) return;
      const q = arm.hand.getWorldQuaternion(new THREE.Quaternion());
      const pole = arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V()));
      armTo(arm, at.setY(at.y + support + .002 - low), 1, BODY_MODEL.maxExtension, h, pole);
      setWorldQuat(arm.hand, q);
    });
  }
  h.updateMatrixWorld(true);
}

function activityLegs(v: View, out: number) {
  v.legs.forEach((leg, i) => {
    // the clip's planted foot moved out sideways; it rises with the hop (the whole body leaves the ground)
    const foot = leg.foot.getWorldPosition(V()).addScaledVector(_right, -leg.side * out), q = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    legTo(leg, v.ankle[i], foot, V().copy(_fwd).addScaledVector(UP, .2).addScaledVector(_right, -leg.side * .3), .999, q);
  });
}
function expressionLegs(v:View,expression:Expression) {
  if(!v.spine||v.legs.length<2)return;
  const feet=v.legs.map(l=>({p:l.foot.getWorldPosition(V()),q:l.foot.getWorldQuaternion(new THREE.Quaternion())}));
  place(v.spine.body,v.spine.body.getWorldPosition(V()).addScaledVector(_right,expression.side).addScaledVector(UP,-expression.drop));
  turn(v.spine.body,UP,-expression.hipTwist);
  v.legs.forEach((leg,i)=>legTo(leg,v.ankle[i],feet[i].p,V().copy(_fwd).addScaledVector(UP,.2).addScaledVector(_right,-leg.side*.25),.999,feet[i].q));
}

/**
 * Posture legs: pelvis down by `drop` (and back to balance a standing hip bend, up by `rise`), feet stay
 * planted (leg IK, knees forward). Kneeling (`kneel` → 1): one knee on the floor straight under its hip
 * joint (the pelvis is at kneelDrop), that shin back along the floor with the toes tucked; the other
 * foot planted out to its side (KNEEL_SIDE) with that knee up — so a person kneeling on a beam keeps
 * both on the beam line. Which knee goes down is fixed per person (id hash).
 */
function postureLegs(v: View, pz: Posture, knees?: readonly (THREE.Vector3 | null)[], fwd = 0, steps: readonly { side: number; by: number; k: number }[] = []) {
  const d = v.dims;
  if (!d || !v.spine || v.legs.length < 2) return;
  const feet = v.legs.map((l, i) => l.foot.getWorldPosition(_goals[i]).clone());
  const floor = v.rig.holder.position.y;
  // heel raise: ankles up by `rise` (toes stay down)
  const back = shoulderAt(d, pz).back - fwd;
  for (const { side, by, k } of steps) v.legs.forEach((l, i) => { if (Math.sign(l.side) === side) feet[i].addScaledVector(_fwd, REACH_STEP * by * smooth(k)).addScaledVector(UP, REACH_STEP_LIFT * by * Math.sin(Math.PI * smooth(k))); });
  v.spine.body.getWorldPosition(_c);
  _c.addScaledVector(_fwd, -back);
  _c.y += pz.rise - pz.drop;
  place(v.spine.body, _c.clone());
  const pole = _tmp.copy(_fwd).addScaledVector(UP, 0.2).clone();
  const kn = smooth(pz.kneel), down = v.vary < 0.5 ? -1 : 1; // side of the kneeling leg (+1 = left)
  const centre = v.rig.holder.position;
  v.legs.forEach((l, i) => {
    const goal = feet[i];
    goal.y += pz.rise;
    let kp = knees?.[i]?.clone() ?? pole.clone().addScaledVector(_right, -l.side * 0.25); // knees a little apart in a squat
    let q = pz.rise > 0 ? footPitch(v, i, -Math.asin(Math.min(0.9, pz.rise / 0.13))) : undefined;
    if (kn > 0) {
      l.upper.getWorldPosition(_hip);
      if (l.side === down) {
        // knee on the floor under the hip joint, a little forward; shin back along the floor, toes tucked
        const kf = 0.05, kneeY = _hip.y - Math.sqrt(Math.max(0, d.thigh * d.thigh - kf * kf));
        const ankleY = floor + 0.11, dy = kneeY - ankleY;
        const run = Math.sqrt(Math.max(0, d.shin * d.shin - dy * dy));
        const ankle = V().copy(_hip).addScaledVector(_fwd, kf - run);
        ankle.y = ankleY;
        goal.lerp(ankle, kn);
        kp = kp.lerp(V().copy(_fwd).addScaledVector(UP, -0.3), kn);
        q = footPitch(v, i, -1.1 * kn);
      } else {
        // up-knee: foot planted out to its side, a little forward; the knee points forward and out
        const spot = V().copy(centre).addScaledVector(_right, -l.side * KNEEL_SIDE).addScaledVector(_fwd, 0.12);
        spot.y = floor + d.ankleH;
        goal.lerp(spot, kn);
        kp = kp.lerp(V().copy(_fwd).addScaledVector(UP, 0.4).addScaledVector(_right, -l.side * 0.6), kn);
      }
    }
    legTo(l, v.ankle[i], goal, kp, 0.999, q);
  });
}

/** #9788: how low this body may go for `l`, m below standing: a full squat, the bent shoulder no nearer than most of an arm above the thing
 *  (one far off is leaned for), and no more than keeps the hips under 18 m/s2 in the time they have; a deeper bend makes up for the rest. */
const lowest = (v: View, l: { up: number; stood: number }) => { const d = v.dims!; return Math.max(0, Math.min(d.hipH - SQUAT_HIP, 2.8 * l.stood ** 2, shoulderAt(d, { ...NEUTRAL, bend: REACH_LEAN_MAX }).up - l.up - 0.6 * d.armLen)); };
const lowTarget = (l: { hand: 'left' | 'right'; f: number; lat: number; up: number }): Target => ({ f: l.f, lat: l.hand === 'left' ? Math.min(l.lat, -0.01) : Math.max(l.lat, 0.01), up: l.up });
/** How far down it goes for `l`, m, worked out once for each. */
function depthFor(v: View, l: NonNullable<View['lows']>[number]): number {
  const known = v.lowDepths ??= new Map(), key = `${l.hand} ${l.f} ${l.lat} ${l.up} ${l.stood}`;
  let d = known.get(key); if (d === undefined) known.set(key, d = reachDown(v.dims!, lowTarget(l), REACH_LEAN, REACH_LEAN_MAX, 1, lowest(v, l)).drop);
  return d;
}
/** #9788: how far the hips are down for the low things this body takes or lays down, m. They have a clock of their own, by the world's
 *  moment and how far down it is: down when the world has the hand there (half of it on the last steps of a walk), for as long as the arm
 *  stays out, and up again; a body that leaves comes up as it goes. For several at once: as low as the lowest, never their sum. */
function hipsDown(v: View): number {
  if (!v.lows?.length) { v.lowDepths = undefined; return 0; }
  let down = 0, most = 1e-6;
  for (const l of v.lows) {
    const d = depthFor(v, l), off = l.off ?? Infinity, gone = (has: number) => smooth(1 + Math.min(l.t, off, 0) / Math.min(has, Math.max(0.4, downTime(d))));
    const now = d * 0.5 * (gone(l.has) + gone(l.stood)) * (1 - smooth(Math.max(0, l.t - Math.min(0.3, off)) / Math.max(0.5, 1.2 * downTime(d))));
    most = Math.max(most, d); down += now - down * now / most;
  }
  return down;
}

/** #11213: how far before its feet a body leans after what swings away from its hand, m. */
const LEAN_AFTER = .82, LEAN_BACK = .27;
/** and how far a palm's middle is from its skin, how much nearer a body leans than the arm needs, m. */
const PALM_THICK = .04, SKIN_SLOPE = .6, LEAN_SURE = .05;
/** `at` ([3]: how far the back leans away there) for the lean to it, which counts on a hand stretched out: this one is bent up on the back, so its
 *  wrist is under it, and the lean goes to where the hand would end stretched out from there. No further than LEAN_AFTER before the body; from what is far they come upright again. */
function near(v: View, at: readonly number[], yaw: number): [number, number, number] {
  const o = v.rig.holder.position, c = Math.cos(yaw), s = Math.sin(yaw), sh = shoulderAt(v.dims!, NEUTRAL), long = v.arms[0].palmLocal.length(), f = (at[0] - o.x) * c + (at[2] - o.z) * s;
  const wf = f - long * Math.sin(at[3]), wy = at[1] - long * Math.cos(at[3]), df = wf - sh.f, dy = wy - o.y - sh.up, k = long / Math.max(Math.hypot(df, dy), .01);
  const to = Math.min(wf + df * k + LEAN_SURE, LEAN_AFTER) - LEAN_BACK * smooth((f - LEAN_AFTER) / .6); return [at[0] + (to - f) * c, wy + dy * k, at[2] + (to - f) * s];
}

/** #8856: how much farther than the reach's own small lean this body, where it stands in a reach, bends for it, rad: with its hips as far
 *  down as they go for it (#9788), as much of that as it stands (`stands`). */
function reachLean(v: View, { at: place, hand, from, yaw }: Pick<ReachLeft, 'at' | 'hand' | 'from' | 'yaw'>, turns: number, stands: number): { bend: number; far: number } {
  const c = Math.cos(yaw), s = Math.sin(yaw), body = v.dims!, by = atHandle(v, hand, place, from, yaw), at = by ? by.wrist : place, d = by ? { ...body, armLen: body.armLen - by.hand } : body;
  const seen = (p: readonly [number, number, number, ...unknown[]]) => { const x = p[0] - from[0], z = p[2] - from[1]; return { f: x * c + z * s, lat: z * c - x * s, up: p[1] - v.rig.holder.position.y }; }, { f, lat, up } = seen(at), own = seen(place);
  // (of two low places of one hand, one soon after the other, the one it goes to)
  const off = (l: { f: number; lat: number }) => Math.hypot(l.f - own.f, l.lat - own.lat), low = v.lows?.filter((l) => l.hand === hand && Math.abs(l.up - own.up) < 0.02).sort((a, b) => off(a) - off(b))[0], drop = low ? depthFor(v, low) * stands : 0;
  const t: Target = by ? { f, lat, up, side: hand === 'left' ? -1 : 1 } : lowTarget({ hand, f, lat, up }); // (to a handle a hand goes across the body, too)
  // #11415: beyond that it goes farther in, as much as it stands
  const bend = reachBend(d, t, REACH_LEAN, REACH_LEAN_MAX, turns, drop), farther = stands <= 0 || !handled(place) ? null : reachFar(d, t, REACH_LEAN, REACH_LEAN_MAX, turns, drop);
  return { bend: bend + ((farther?.bend ?? bend) - bend) * stands - REACH_LEAN, far: (farther?.far ?? 0) * stands };
}

/** #8856: the body bent at the hips by `bend`: the hips go back to balance it and down only as far as the legs need to
 *  stay on the feet, which stay where they are, or (#9788) by `down`; the chest turns the reaching
 *  shoulder forward by `aside` (to the right); the arm that does not reach hangs. `sits`: the seat has the hips' height.
 *  #11415: `far` (posture.ts `reachFar`): the hips come forward again, and from 1 on it steps in with the foot of the side it reaches by. */
function leanOver(v: View, bend: number, aside: number, down: number, leans: readonly { hand: 'left' | 'right'; bend: number; full: number; k: number }[], sits: boolean, far = 0) {
  const d = v.dims!, own = shoulderAt(d, { ...NEUTRAL, bend }).back, fwd = farIn(own, far), back = own - fwd;
  // each knee keeps the way it points (from the middle of hip and ankle): turned to a way of its own it snapped 8 cm aside
  // in the first and the last frame of every lean
  const knees = v.legs.map((l) => { const way = l.lower.getWorldPosition(V()).addScaledVector(l.upper.getWorldPosition(_hip), -0.5).addScaledVector(l.foot.getWorldPosition(_tmp), -0.5); return way.lengthSq() > 1e-8 ? way : null; });
  postureLegs(v, { ...NEUTRAL, bend, drop: sits ? 0 : Math.max(down, (d.hipH - d.ankleH - Math.sqrt(Math.max(0, (0.998 * d.legLen) ** 2 - back * back))) * smooth(bend / 0.2)) }, knees, fwd, leans.flatMap((l) => l.full > 1 ? [{ side: l.hand === 'left' ? 1 : -1, by: l.full - 1, k: l.k }] : []));
  bendTorso(v.spine!, bend);
  turn(v.spine!.torso, V().copy(UP).multiplyScalar(Math.cos(bend)).addScaledVector(_fwd, Math.sin(bend)), -aside);
  v.rig.holder.updateMatrixWorld(true);
  const most = Math.max(...SIDES.map((hand) => bendOf(leans, hand))), reaches = (hand: 'left' | 'right') => most > 0 ? bendOf(leans, hand) / most : 1;
  v.arms.forEach((_, i) => { const k = reaches(armSide(v, i)); if (k < 1) dangle(v, bend, v.arms.map((_, j) => i === j ? 0 : 1), 0, 1 - k); });
  v.rig.holder.updateMatrixWorld(true);
}

/** #11076: how far whoever sits leans forward at most for what they hold there, rad. */
const HOLD_LEAN = .7;
/** #11076: whoever sits and holds something round beyond their arms (a bicycle's bar) leans forward from the hips as far as it
 *  takes for both hands to be on it, by share `k`, the head kept up; within reach nobody leans. The legs stay. */
function leanToHold(v: View, targets: readonly (THREE.Vector3 | null)[], k: number) {
  const sp = v.spine; if (!sp || k <= 0) return;
  const pivot = (sp.hips ?? sp.abdomen).getWorldPosition(V()), lens = v.arms.map(armLen); let bent = 0;
  for (let n = 0; n < 6; n++) {
    let by = 0;
    v.arms.forEach((arm, i) => { const t = targets[i]; if (!t || !v.rounds![armSide(v, i)]) return;
      const s = arm.upper.getWorldPosition(V()), to = V().copy(t).sub(s), far = to.length() - lens[i] * HOLD_REACH; if (far <= 0) return;
      // how much nearer the shoulder comes for each radian: its way about the hips, along the line to the hand
      const nearer = V().copy(_fwd).multiplyScalar(s.y - pivot.y).addScaledVector(UP, -V().copy(s).sub(pivot).dot(_fwd)).dot(to.normalize());
      if (nearer > .05) by = Math.max(by, far / nearer); });
    by = Math.min(by, HOLD_LEAN - bent); if (by < .002) break;
    bendTorso(sp, by); bent += by;
  }
  if (!bent) return;
  if (k < 1) bendTorso(sp, bent * (k - 1));
  if (sp.head) turn(sp.head, V().crossVectors(UP, _fwd).normalize(), -bent * k * .8);
  v.rig.holder.updateMatrixWorld(true);
}
/** #11076: how much of its length an arm that holds something round is stretched at most. */
const HOLD_REACH = .93;

/** #8856: a head that a lean has pitched by `pitch` and turned to the right by `turned` looks at the thing reached for, as far as a neck turns, by share `k`. */
function lookAtReach(v: View, at: Readonly<Place>, pitch: number, turned: number, k: number) {
  const head = v.spine?.head; if (!head) return;
  const to = V().set(at[0], at[1], at[2]).sub(head.getWorldPosition(V())), f = to.dot(_fwd), side = to.dot(_right), parentQ = head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert();
  const down = Math.max(-0.7, Math.min(0.5, Math.atan2(-to.y, Math.max(0.05, Math.hypot(f, side))) - pitch)), aside = Math.max(-0.6, Math.min(0.6, Math.atan2(side, Math.max(0.05, f)) - turned));
  head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(_right.clone().applyQuaternion(parentQ), -down * k));
  head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(UP.clone().applyQuaternion(parentQ), -aside * k));
  v.rig.holder.updateMatrixWorld(true);
}

/** Foot pitch (rad about the right axis, − = toes down): pointed, the top of the foot on the deck — lying, and kneeling up from it. */
const LIE_FOOT = -2.6;
/** Ankle height that puts the lowest point of the foot, pitched by `pitch`, on the floor (the measured foot surface). */
function ankleFor(d: Dims, pitch: number) {
  const s = Math.sin(pitch), c = Math.cos(pitch);
  let low = 0;
  for (const [f, up] of d.foot) low = Math.min(low, f * s + up * c);
  return 0.003 - low;
}

/**
 * Prone body (prone.ts; the holder is at S, yawed to the prone yaw): pelvis pitched forward by the frame's pitch with
 * the hip joints on their point (lying on the deck / over the knees / standing), the spine bent to the torso pitch
 * (lying: the tip all at the Torso joint, just past the lip), legs by IK — knees on the deck, shins back along it,
 * feet pointed lying → toes tucked kneeling, then the clip's feet standing — along r.
 */
function proneBody(v: View, pr: ProneState) {
  const d = v.dims!, sp = v.spine!, h = v.rig.holder, floor = h.position.y;
  const fr = proneFrame(d, pr.r, pr.bend, lipAlong(d, pr.turn), pr.slide);
  const clipFeet = v.legs.map((l) => l.foot.getWorldPosition(V()));
  _ax.crossVectors(UP, _fwd).normalize(); // turning about up×fwd tips the body forward
  if (fr.pitch) turn(sp.body, _ax, fr.pitch);
  const hipMid = v.legs.reduce((s, l) => s.add(l.upper.getWorldPosition(_hip)), V()).multiplyScalar(1 / v.legs.length);
  const goal = h.position.clone().addScaledVector(_fwd, fr.hip.f);
  goal.y = floor + fr.hip.up;
  place(sp.body, sp.body.getWorldPosition(_c).add(goal).sub(hipMid));
  const b = pr.bend - fr.pitch, [s0, s1, s2] = fr.share;
  if (sp.hips) turn(sp.hips, _ax, b * s0);
  turn(sp.abdomen, _ax, b * (sp.hips ? s1 - s0 : s1));
  turn(sp.torso, _ax, b * (s2 - s1));
  // legs: from lying to kneeling each knee rests on the deck (KNEE_Y) a thigh from its hip joint, the shin back along
  // the deck to an ankle as high as the pointed foot needs (its measured surface on the deck: the instep, lying and
  // kneeling); standing up (r > 2) the kneeling legs blend into the clip's, the foot turning up as it leaves the deck
  const pitch = LIE_FOOT;
  const ankleY = ankleFor(d, pitch), run = Math.sqrt(Math.max(0, d.shin * d.shin - (ankleY - KNEE_Y) ** 2));
  v.legs.forEach((l, i) => {
    const H = l.upper.getWorldPosition(V());
    const K = H.clone().addScaledVector(_fwd, -Math.sqrt(Math.max(0, d.thigh * d.thigh - (H.y - floor - KNEE_Y) ** 2)));
    K.y = floor + KNEE_Y;
    let ankle = K.clone().addScaledVector(_fwd, -run).setY(floor + ankleY);
    let pole = K.clone().sub(H.clone().add(ankle).multiplyScalar(0.5)).addScaledVector(UP, -0.05);
    let q = pitch;
    if (pr.r > 2) {
      const k = smooth(pr.r - 2);
      ankle = ankle.lerp(clipFeet[i], k);
      pole = pole.normalize().lerp(V().copy(_fwd).addScaledVector(UP, 0.2), k);
      q = LIE_FOOT * (1 - k);
      ankle.y = Math.max(ankle.y, floor + ankleFor(d, q));
    }
    const fq = footPitch(v, i, q);
    legTo(l, v.ankle[i], ankle, pole, 0.999, fq);
    // the foot as rendered: lift the ankle by whatever of it dips below the deck (its surface, measured)
    const dip = floor + 0.003 - lowestY(v.surf.foot.get(l.side));
    if (dip > 0) legTo(l, v.ankle[i], ankle.setY(ankle.y + dip), pole, 0.999, fq);
  });
}

/**
 * A hand lying flat on the deck (by `w`): the wrist turned palm down, fingers forward and a little out (the rig's own
 * palm and finger-curl axes), the palm centre back on the point (the arm IK again after the wrist turns), then lifted
 * by whatever of the hand as rendered still dips below the deck. `way`: the fingers along F and the palm to N instead.
 */
function flatHand(v: View, arm: Arm, t: THREE.Vector3, floor: number, w: number, pole: THREE.Vector3, way?: { F: THREE.Vector3; N: THREE.Vector3 }) {
  if (!arm.curlAxis) return;
  const fl = V().copy(arm.palmLocal).normalize(), nl = V().crossVectors(arm.curlAxis, fl).normalize(), bl = V().crossVectors(fl, nl);
  const F = way?.F ?? V().copy(_fwd).addScaledVector(_right, -arm.side * 0.35).normalize(), N = way?.N ?? V().set(0, -1, 0);
  const laid = (F: THREE.Vector3, N: THREE.Vector3) => new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(F, N, V().crossVectors(F, N)).multiply(new THREE.Matrix4().makeBasis(fl, nl, bl).transpose())), flatQ = laid(F, N);
  // (from hanging down to upright it turns by the front, the palm down: half round, the shorter way changes sides from one picture to the next)
  const front = way && laid(V().copy(_fwd), V().set(0, -1, 0));
  const lay = () => { const q = arm.hand.getWorldQuaternion(new THREE.Quaternion()); setWorldQuat(arm.hand, front ? q.slerp(front, w).slerp(front.clone().slerp(flatQ, w), w) : q.slerp(flatQ, w)); };
  if (way) { // (the arm brings the wrist to where the palm, turned so, is on the point)
    lay(); const wrist = arm.hand.getWorldPosition(V()), to = V().copy(t).add(wrist).sub(palm(arm, V()));
    ik(arm.upper, arm.lower, wrist, to, pole, 1, BODY_MODEL.maxExtension); lay(); return;
  }
  for (let it = 0; it < 2; it++) {
    lay();
    armTo(arm, t, 1, BODY_MODEL.maxExtension, v.rig.holder, pole);
  }
  lay();
  const dip = Number.isFinite(floor) ? floor + 0.002 - lowestY(v.surf.hand.get(arm.side)) : 0;
  if (dip > 0) {
    armTo(arm, t.setY(t.y + dip), 1, BODY_MODEL.maxExtension, v.rig.holder, pole);
    lay();
  }
}

/** #9685: a hand on its way: where to (absent in an old recording), for how long (s), and how far out it is, 0 to 1. */
type Reaching = { at?: Readonly<Place>; age: number; k: number };
const SIDES = ['left', 'right'] as const;
const bendOf = (leans: readonly { hand: 'left' | 'right'; bend: number }[], hand: 'left' | 'right') => leans.reduce((sum, l) => l.hand === hand ? sum + l.bend : sum, 0);
/** #9658: the thing a hand holds, turned as it is held: not yet where it was taken, over the hand's way back from there (0.3 s after it
 *  the hand leaves, as in activity-poses.ts `reach`), and no more by the time it is laid down (0.4 s into that reach). */
function heldAs(v: View, id: string, { picture, hand }: { picture: HeldPicture; hand: 'left' | 'right' }, lean = 0) {
  const entry = v.heldEntries?.entries.find((e) => e.id === id);
  if (!entry) return entry;
  const by = v.grips?.[hand], share = heldShare(v, hand), as = asHeld(picture, entry, hand, share, (lean + ((by?.lean ?? lean) - lean) * (by?.w ?? 0)) * (1 - sipped(v, hand)));
  if (!by || !by.at && !heldBeside(picture, entry)) return as;
  // #11415: at the place it is taken from or goes to, its handle is in the fingers of the hand as that is there, and points as it does
  // there: from that way to the one it is held by it turns by the same share
  const turn = turnOf(as.rot).premultiply(new THREE.Quaternion().setFromAxisAngle(UP, roundTo(by.rest - headingOf(V().set(1, 0, 0).applyQuaternion(turnOf(entry.rot))), hand) * (1 - share) * by.w));
  return { ...as, rot: [turn.w, turn.x, turn.y, turn.z] as typeof as.rot, pos: as.pos.map((um, i) => um + ((by.at?.getComponent(i) ?? um / 1e6) * 1e6 - um) * by.w) as unknown as typeof as.pos };
}
/** A world turn (w first, whole numbers of any length) as one that turns, and which way about the vertical a direction points. */
const turnOf = ([w, x, y, z]: readonly [number, number, number, number]) => new THREE.Quaternion(x, y, z, w).normalize();
const headingOf = (d: THREE.Vector3) => Math.atan2(-d.z, d.x);
/** #11415: a turn the way round that a thing in `hand` takes: over the front and the hand's own side. The two ways part behind the other
 *  shoulder (a listed stand-in), not at a quarter turn, where things do stand. */
const WAY_ROUND = Math.PI / 2 + 0.5;
function roundTo(turn: number, hand: 'left' | 'right'): number {
  const side = hand === 'left' ? 1 : -1, whole = 2 * Math.PI, a = side * turn + WAY_ROUND;
  return side * (a - Math.floor(a / whole) * whole - WAY_ROUND);
}
/** #10373: how much of the way to the mouth `hand` is, 0 to 1. #11345: there the forearm points up at the face: by it a cup was drawn in the
 *  throat, so a thing beside the hand goes over to the way the body faces. */
const sipped = (v: View, hand: 'left' | 'right') => v.sip?.hand === hand ? v.sip.k : 0;
/** #11345: how much of it is turned to stand beside the hand now, 0 to 1. */
function besideAs(v: View, id: string, { picture, hand }: { picture: HeldPicture; hand: 'left' | 'right' }): number {
  const entry = v.heldEntries?.entries.find((e) => e.id === id);
  return entry ? heldBeside(picture, entry) * heldShare(v, hand) : 0;
}
/** #11345: how far (radians about the vertical) a forearm points off the way its body, turned `body`, faces; none where it points up,
 *  down or behind, and no more than ARM_LEAN (a listed stand-in: a wrist turns no further). */
const ARM_LEAN = Math.PI / 3;
function armLean(arm: Arm, body: THREE.Quaternion): number {
  const d = arm.hand.getWorldPosition(V()).sub(arm.lower.getWorldPosition(V())).applyQuaternion(body.clone().invert()), flat = Math.hypot(d.x, d.z);
  if (flat < 1e-6) return 0;
  return Math.max(-ARM_LEAN, Math.min(ARM_LEAN, Math.atan2(-d.z, d.x))) * smooth((flat / d.length() - .4) / .3) * smooth((d.x / flat + .8) / .3);
}
/** #11345: the hand rolled by `w` so that its palm looks to the thing that stands beside it, palm and elbow where they were. With its
 *  edge to a cup held by the handle, the hand went through the cup. */
function rollBeside(v: View, arm: Arm, w: number) {
  if (w <= 0) return;
  const body = v.rig.holder.getWorldQuaternion(new THREE.Quaternion()), at = palm(arm, V()), elbow = arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V()));
  palmToward(arm, V().set(-1, 0, 0).applyAxisAngle(UP, arm.side * Math.PI / 2 + armLean(arm, body) * (1 - sipped(v, arm.side > 0 ? 'left' : 'right'))).applyQuaternion(body), w);
  armTo(arm, at, 1, 1, v.rig.holder, elbow);
  v.rig.holder.updateMatrixWorld(true);
}
/** #11345: the fingers and the thumb, by `w`, closed round a handle: further than round a thing in the palm (FIST, a listed stand-in),
 *  and whatever the pose under it does with them. */
const FIST = 1.9;
function gripHandle(arm: Arm, w: number) {
  if (w <= 0) return;
  const own = arm.rest.slice(1), was = own.map(({ o }) => o.quaternion.clone());
  for (const { o, q } of own) o.quaternion.copy(q);
  arm.hand.updateMatrixWorld(true); curlHand(arm, FIST);
  own.forEach(({ o }, k) => o.quaternion.copy(was[k].slerp(o.quaternion, w)));
  arm.hand.updateMatrixWorld(true);
}
/** #11415: whether a hand goes to this place by a handle. */
const handled = (place?: Readonly<Place>) => !!place && place[5]! > 0;
/** #11415: a thing with no handle, held off its middle (a bowl by its rim), points at its place (`rest`) as the world has it there, taken
 *  or put down, by the reach's share `k`: `heldAs` turns it from that way to the one it is held, or back. */
function turnsTo(v: View, hand: 'left' | 'right', place: Readonly<Place>, k: number) {
  if (place.length < 7) return;
  const to = V().set(place[0] - place[3]!, 0, place[2] - place[4]!).applyQuaternion(v.rig.holder.getWorldQuaternion(new THREE.Quaternion()).invert());
  (v.grips ??= {})[hand] = { w: smooth(k / 0.12), rest: headingOf(to) };
}
/** #11415: how far a foot goes for a reach a body steps in for, at most, and how high on its way, m (listed stand-ins). */
const REACH_STEP = 0.5, REACH_STEP_LIFT = 0.07;
/** #11415: how a hand is at a thing with a handle (`place` with its shape), for a body at `from` turned `yaw`: beside it on the handle's
 *  side, the palm to it and the handle in the closed fingers, as it is held afterwards (HELD_HANDLE), the fingers along its side, down
 *  or as the arm comes. With the handle in the open palm the wrist was over the thing or in it. `handle`: which way the handle points,
 *  if the thing is turned. World axes: `palm` where it is, `wrist` where that is, as the fingers open if that is farther off; `hand`: how much of the arm that takes, m. */
function atHandle(v: View, hand: 'left' | 'right', place: Readonly<Place>, from: readonly [number, number], yaw: number, handle?: THREE.Vector3) {
  if (!handled(place)) return null;
  const arm = v.arms.find((a) => (a.side > 0 ? 'left' : 'right') === hand); if (!arm?.curlAxis) return null;
  const at = V().set(place[0], place[1], place[2]), u = handle ?? V().set(at.x - place[3]!, 0, at.z - place[4]!).normalize(), half = v.dims!.shHalf * arm.side;
  const way = V().set(at.x - from[0] - Math.sin(yaw) * half, 0, at.z - from[1] + Math.cos(yaw) * half).normalize(); // (its shoulder is `half` to the left)
  const off = Math.max(0, way.dot(u)), along = way.addScaledVector(UP, -1).addScaledVector(u, -way.dot(u)).normalize(), long = palm(arm, V()).distanceTo(arm.hand.getWorldPosition(V()));
  const at0 = at.clone().addScaledVector(u, HELD_HANDLE[0] / 1000).addScaledVector(along, HELD_HANDLE[1] / 1000), w = at0.clone().addScaledVector(along, -long).addScaledVector(u, off * HAND_OPENS);
  return { u, along, palm: at0, wrist: [w.x, w.y, w.z] as Place, hand: long + (1 - off) * LEAN_SHORT };
}
/** #11415: the hand on its way to a handle or from it (`atHandle`), by the reach's share `k`, over what the reach has drawn. An empty hand
 *  comes down on it from over the thing, and goes up from it and over it, where the thing is in its way. */
function reachHandle(v: View, arm: Arm, place: Readonly<Place>, k: number, age: number, has: { id: string; current: { picture: HeldPicture; hand: 'left' | 'right' } } | undefined) {
  const hand = arm.side > 0 ? 'left' : 'right', h = v.rig.holder, body = h.getWorldQuaternion(new THREE.Quaternion()), yaw = Math.atan2(_fwd.z, _fwd.x), from = [h.position.x, h.position.z] as const, rest = k > 0 && atHandle(v, hand, place, from, yaw);
  if (!rest) return;
  // (which way its handle points there, by the body: the thing in the hand, and so the hand, goes over from that way or into it)
  const all = smooth(k / 0.12), by = (v.grips ??= {})[hand] = { w: all, lean: armLean(arm, body), rest: headingOf(rest.u.clone().applyQuaternion(body.clone().invert())), at: V() };
  const held = has && heldAs(v, has.id, has.current, by.lean), to = held ? atHandle(v, hand, place, from, yaw, V().set(1, 0, 0).applyQuaternion(turnOf(held.rot)).applyQuaternion(body))! : rest;
  const t = palm(arm, V()), up = place[1] - t.y, round = held ? 1 : 1 - smooth(Math.abs(age - REACH_AT) / GRASP), w = smooth(k / 0.6);
  let level = 0, ahead = to.along;
  const bones = [arm.upper, arm.lower, arm.hand, ...arm.fingers], saved = bones.map((o) => o.quaternion.clone());
  // no lower than the place, as in reachOver, and by the place's own share to the side of it where the palm is
  if (up > 0) t.y += Math.min(up, REACH_LIFT) * smooth(k / (age > REACH_TURN ? REACH_DOWN : REACH_UP));
  // (what the arms still come from has them beside the place: none of that is left where the hand is on it. Sitting on the ground they are
  // so far beside it that all of that in the last fifth was a snatch, up to 0.19 m in a frame)
  const nears = v.groundSeat ? 0.2 : 0.8;
  t.lerp(V().set(place[0], place[1], place[2]), smooth((k - nears) / (1 - nears)));
  t.addScaledVector(V().set(to.palm.x - place[0], to.palm.y - place[1], to.palm.z - place[2]), k);
  if (!held) {
    const home = V().set(from[0], 0, from[1]).addScaledVector(_right, -arm.side * v.dims!.shHalf).sub(to.palm).setY(0), whole = home.length(), far = (1 - k) * Math.max(1, (whole - 0.2) / 0.5); home.normalize(); // (by how far it has gone, not by its share of a longer way)
    const mid = V().set(place[3]! - to.palm.x, 0, place[4]! - to.palm.z), on = mid.dot(home), beside = Math.sqrt(Math.max(0, mid.lengthSq() - on * on));
    const inWay = smooth((place[5]! + HAND_WIDE + HAND_OPENS - beside) / 0.04) * smooth(on / 0.02);
    // (from the handle's own side it stays on that side of it: straight at the thing's middle first, its fingers went through the thing)
    const short = V().copy(to.palm).sub(t).setY(0).dot(to.u);
    if (short > 0) t.addScaledVector(to.u, short * (1 - inWay) * smooth((to.u.dot(home) + 0.2) / 0.2) * smooth(k / 0.4));
    if (inWay > 0) {
      // straight up first, then along
      const go = 1 - inWay * (1 - smooth((far - 0.04) / 0.3)), over = Math.max(0, place[6]! - to.palm.y) + 0.06 + HAND_LONG * Math.max(0, -to.along.y);
      t.x = to.palm.x + (t.x - to.palm.x) * go; t.z = to.palm.z + (t.z - to.palm.z) * go;
      const past = smooth((V().copy(t).sub(to.palm).dot(home) - on - place[5]! - HAND_LONG) / Math.max(0.2, 0.6 * (whole - on - place[5]! - HAND_LONG))); // (level, its fingers go before it; from far off it rises on the way)
      t.y = Math.max(t.y, to.palm.y + over * inWay * smooth(far / 0.1) * (1 - past));
      level = inWay * smooth((far - 0.04) / 0.12); ahead = home.clone().negate(); // over it the hand goes level, the fingers ahead
    }
    t.addScaledVector(to.u, 4 * round * (1 - round) * HAND_OPENS);
  }
  const fl = V().copy(arm.palmLocal).normalize(), nl = V().crossVectors(arm.curlAxis!, fl).normalize(), own = new THREE.Matrix4().makeBasis(fl, nl, V().crossVectors(fl, nl)).transpose();
  const turn = (fingers: THREE.Vector3, face: THREE.Vector3) => new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(fingers, face, V().crossVectors(fingers, face)).multiply(own));
  const N = V().copy(to.u).negate(), q = turn(to.along, N); if (level > 0) q.slerp(turn(ahead, V().copy(UP).negate()), level);
  const pole = V().copy(_right).multiplyScalar(-arm.side * .6).addScaledVector(UP, -.5).addScaledVector(_fwd, -.2), was = (held && palmToward(arm, N, 1), h.updateMatrixWorld(true), arm.hand.getWorldQuaternion(new THREE.Quaternion()));
  // the fingers go straight from the one way to the other, and the palm turns about them as a forearm turns it, past the body's middle:
  // the shortest turn went now one way round, now the other, half a turn in one frame
  const across = V().copy(_right).multiplyScalar(arm.side), inward = (f: THREE.Vector3) => across.clone().addScaledVector(f, -across.dot(f)).normalize();
  const way = (o: THREE.Quaternion) => { const f = fl.clone().applyQuaternion(o), n = inward(f), a = -arm.side * Math.atan2(n.clone().cross(nl.clone().applyQuaternion(o)).dot(f), nl.clone().applyQuaternion(o).dot(n)); return { f, a: a > PALM_ROUND ? a - 2 * Math.PI : a }; };
  const came = way(was), goes = way(q), f = came.f.lerp(goes.f, w).normalize(), n = inward(f), a = came.a + (goes.a - came.a) * w;
  const now = turn(f, n.clone().multiplyScalar(Math.cos(a)).addScaledVector(V().crossVectors(f, n), -arm.side * Math.sin(a)));
  for (let i = 0; i < 4; i++) { setWorldQuat(arm.hand, now); armTo(arm, t, 1, .995, h, pole); }
  setWorldQuat(arm.hand, now);
  openFingers(arm, 1);
  bones.forEach((o, i) => o.quaternion.slerpQuaternions(saved[i], o.quaternion.clone(), all));
  h.updateMatrixWorld(true);
  // the thing with its handle in those fingers
  const along = palm(arm, V()).sub(arm.hand.getWorldPosition(V())).normalize();
  by.at.copy(to.u).multiplyScalar(-HELD_HANDLE[0] / 1000).addScaledVector(along, -HELD_HANDLE[1] / 1000).applyQuaternion(body.invert());
}
/** #11415: half a hand's width, how far open fingers reach beyond the palm, and how far it backs off for them to close round a handle or
 *  to open, m (listed stand-ins). */
const HAND_WIDE = 0.07, HAND_LONG = 0.1, HAND_OPENS = 0.045;
/** #11415: how far round, from facing the body's middle over the front, a palm turns at most to a handle, rad: farther round it goes the
 *  other way (a listed stand-in; between two of the ways a handle points when a body stands square before the thing). */
const PALM_ROUND = 2.75;
/** #11415: by how much a far lean, as it is drawn, falls short of the one that is worked out, m, where the open hand's way leaves no room for it. */
const LEAN_SHORT = 0.035;
/** How far (0 to 1) what `hand` took is in, by the same times. #11242: all of it through a give: there it neither comes from a surface nor
 *  goes onto one, and turned back a thing with a handle lay against the forearm. */
function heldShare(v: View, hand: 'left' | 'right'): number {
  if (v.given?.[hand] !== undefined) return 1;
  const age = v.activity !== 'reach' ? undefined : v.reaches ? v.reaches[hand]?.age : hand === (v.gestureHand ?? 'right') ? v.since : undefined;
  return smooth(((v.takenAt?.[hand]?.age ?? 1) - .3) / .5) * (age !== undefined && age < .5 ? 1 - smooth(age / .4) : 1);
}
/** Of a thing held on both sides: from the other hand's side of it to `hand`'s, in the body's own axes. */
function sideOf(pair: NonNullable<HeldPicture['pair']>, hand: 'left' | 'right', entry: { readonly rot: readonly [number, number, number, number] }): THREE.Vector3 {
  const k = hand === 'left' ? 0 : 1, [w, x, y, z] = entry.rot;
  return new THREE.Vector3(...pair[k]).sub(new THREE.Vector3(...pair[1 - k])).applyQuaternion(new THREE.Quaternion(x, y, z, w).normalize());
}
const reachOut = (seconds: number, id: string, age: number) => activityFrame('reach', 'idle', seconds, id, { since: age })!.reach!;
/** #9685: the frame of a body whose hands reach each by a clock of its own (`ages`, s): the lean and the look are those of the one
 *  farther out. `share`: how much of the arm the reach has. */
function reachFrame(seconds: number, id: string, ages: { [hand in 'left' | 'right']?: { age: number } }, share?: (hand: 'left' | 'right', age: number, k: number) => number): ActivityFrame {
  const f = SIDES.map((hand) => ages[hand] ? activityFrame('reach', 'idle', seconds, id, { since: ages[hand].age })! : null), far = (f[0]?.reach ?? -1) > (f[1]?.reach ?? -1) ? f[0]! : f[1]!;
  return { ...far, hands: [f[0]?.hands![1] ?? null, f[1]?.hands![1] ?? null], ...(share ? { handW: SIDES.map((hand, i) => f[i] ? share(hand, ages[hand]!.age, f[i]!.reach!) : 1) as [number, number] } : {}) };
}

/** #8653: seconds into a reach at which the hand is at the place and goes out no further (activity-poses.ts `reach`). */
export const REACH_TURN = 0.5;
/** #11242: seconds into a reach at which the world has the thing go into the hand or out of it, and how long the fingers take to close
 *  round it after that, or to open before (a listed stand-in: the world says the moment, not how a hand grasps). */
const REACH_AT = 0.4, GRASP = 0.12;
/** #8653: the fingers opened by `w` toward the way the palm points, each joint about the axis its finger bends about. */
function openFingers(arm: Arm, w: number) {
  if (!arm.curlAxis || arm.fingers.length < 16) return;
  const hq = arm.hand.getWorldQuaternion(new THREE.Quaternion()), axis = V().copy(arm.curlAxis).applyQuaternion(hq), ahead = V().copy(arm.palmLocal).applyQuaternion(hq).normalize();
  for (let f = 0; f < 4; f++) for (const j of [1, 2]) {
    const along = arm.fingers[f * 4 + j + 1].getWorldPosition(V()).sub(arm.fingers[f * 4 + j].getWorldPosition(V()));
    turn(arm.fingers[f * 4 + j], axis, -w * Math.atan2(axis.dot(V().crossVectors(ahead, along)), ahead.dot(along)));
  }
}

/** #8653: the share of a reach over which the hand comes up to the height of the place it reaches for (REACH_UP, and for a
 *  rise of more than REACH_RISE m as much more as it is higher, so that it goes up no faster), and over which it goes down
 *  again from it (listed stand-ins: the world says where the hand is at the moment, not its way there). It is
 *  lifted no more than REACH_LIFT m over its own way: where the grip is far above the thing's foot the way itself clears it. */
const REACH_UP = 0.2, REACH_RISE = 0.17, REACH_DOWN = 0.5, REACH_LIFT = 0.25;
/**
 * #8653: a hand on its way to or from the place the world names (`at`: where the palm is with the thing at rest there) stays
 * over the surface the thing lies on, whatever the pose before and the fades made of the way: the palm no lower than at that
 * place, and, where the thing is turned in the hand so that more of it hangs below the palm, higher by that. A hand that
 * points down at the place lies level there, palm down; its fingers open, since bent as they rest they reach into the surface.
 * Neither takes the palm away from the place: at full stretch a level hand adds no length to the arm, and it stays as it was.
 * Drawn last, over the attained pose, in by the reach's own share, so nothing jumps; at the place itself the palm is where
 * the world says.
 */
function reachOver(v: View, arm: Arm, at: Readonly<Place>, reach: number, back: boolean, held?: { current: { picture: HeldPicture }; entry: Parameters<typeof heldGripBounds>[1] }, age = 0, given = false) {
  const t = palm(arm, V());
  const hangs = held && heldGripBounds(held.current.picture, held.entry)?.min.y, rests = held && heldGripBounds(held.current.picture, { ...held.entry, rot: [1, 0, 0, 0] })?.min.y;
  const goal = V().set(at[0], at[1] + (hangs !== undefined && rests !== undefined ? Math.max(0, rests - hangs) : 0), at[2]), up = goal.y - t.y;
  // (what is left to rise at this share of the way gives the whole of it)
  const rise = Math.max(0, up) / Math.max(0.2, 1 - reach), w = smooth(reach / (back ? REACH_DOWN : Math.min(1, REACH_UP * Math.max(1, rise / REACH_RISE))));
  const down = arm.hand.getWorldPosition(V()).sub(t).normalize().y, level = smooth(down / 0.3);
  if (w <= 0) return;
  const bones = [arm.upper, arm.lower, arm.hand, ...arm.fingers], saved = bones.map(o => o.quaternion.clone());
  const noFarther = (from: THREE.Vector3, change: () => void) => {
    const miss = () => palm(arm, V()).distanceTo(from), before = miss(), plain = bones.map(o => o.quaternion.clone());
    change();
    const less = smooth((miss() - before) / 0.02);
    if (less > 0) bones.forEach((o, k) => o.quaternion.slerp(plain[k], less));
  };
  if (up > 0) t.y += Math.min(up, REACH_LIFT);
  const pole = V().copy(_right).multiplyScalar(-arm.side * .6).addScaledVector(UP, -.5).addScaledVector(_fwd, -.2);
  noFarther(goal, () => armTo(arm, t, 1, .98, v.rig.holder, pole));
  if (level > 0) noFarther(t, () => flatHand(v, arm, t, -Infinity, level, pole));
  // Where the hand could not be laid level, straight fingers reach further down than bent ones, through the surface: they stay bent.
  const low = () => Math.min(...arm.fingers.map(o => o.getWorldPosition(V()).y)), rest = low(), bent = arm.fingers.map(o => o.quaternion.clone());
  openFingers(arm, 1);
  const lower = smooth((rest - low()) / 0.02);
  if (lower > 0) arm.fingers.forEach((o, k) => o.quaternion.slerp(bent[k], lower));
  // #11242: from hand to hand there is no surface: the fingers are round the thing, close as it is taken, and open as it is given.
  const round = held && given ? smooth(Math.abs(age - REACH_AT) / GRASP) : 0;
  if (round > 0) arm.fingers.forEach((o, k) => o.quaternion.slerp(bent[k], round));
  bones.forEach((o, k) => o.quaternion.slerpQuaternions(saved[k], o.quaternion.clone(), w));
  v.rig.holder.updateMatrixWorld(true);
}

/** Closed hand on every arm that holds something (contact from 0.3, fully closed by 0.8). */
function closeHands(v: View, contacts: number[]) {
  v.arms.forEach((arm, i) => curlHand(arm, smooth(((contacts[i] ?? 0) - 0.3) / 0.5)));
}

/** World foot rotation = rest (relative to the holder) pitched by `pitch` rad about the person's right axis (− = toes down). */
function footPitch(v: View, i: number, pitch: number) {
  v.rig.holder.getWorldQuaternion(_qh);
  _qf.copy(_qh).multiply(v.footRest[i]);
  if (pitch) _qf.premultiply(_qt.setFromAxisAngle(_right, pitch));
  return _qf.clone();
}

/** Classify the drawn support, including library clips whose nominal body kind is 'stand'
 * but which actually kneel. No activity-name list can describe the pose being drawn. */
function uprightLegs(v: View, holder: THREE.Object3D) {
  if (!v.dims || v.legs.length < 2) return 0;
  holder.updateMatrixWorld(true);
  let weight = 1;
  for (const leg of v.legs) {
    const hip = (leg.upper.getWorldPosition(V()).y - holder.position.y) / v.dims.hipH;
    const knee = (leg.lower.getWorldPosition(V()).y - holder.position.y) / v.dims.shin;
    // Fade before the authored kneeling layout takes over. Both ends have zero
    // slope, so crossing the support boundary cannot switch the rig in a frame.
    weight = Math.min(weight, smooth(Math.max(0, Math.min(1,(hip-.6)/.2))), smooth(Math.max(0, Math.min(1,(knee-.25)/.5))));
  }
  return weight;
}

function fitGroundFeet(v: View, holder: THREE.Object3D, fullSkinWeight?: number) {
  if (!v.dims || v.legs.length < 2) return;
  holder.updateMatrixWorld(true);
  for (const [i, leg] of v.legs.entries()) {
    const ankle = leg.foot.getWorldPosition(V());
    if (fullSkinWeight === undefined) {
      const lift = groundFootLift(holder.position.y, lowestY(v.surf.foot.get(leg.side)), humanGroundSampler()?.(ankle.x, ankle.z));
      if (lift < .001) continue;
      const pole = leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()));
      legTo(leg, v.ankle[i], ankle.setY(ankle.y + lift), pole, .999, leg.foot.getWorldQuaternion(new THREE.Quaternion()));
      continue;
    }
    const originY = ankle.y, original = [leg.upper,leg.lower,leg.foot].map(b=>({p:b.position.clone(),q:b.quaternion.clone()}));
    const authoredOffset = ankle.clone().sub(leg.lower.localToWorld(v.ankle[i].clone()));
    const pole = leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()).add(ankle).multiplyScalar(.5));
    if (pole.lengthSq() < 1e-8) pole.copy(_fwd).addScaledVector(UP,.1);
    const rotation = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    let corrected = false;
    // Skin blends between shin and foot bones, so one ankle correction does not
    // necessarily lift the complete surface by the same amount. Recheck the real
    // skin with the same fixed-length IK, keeping the original 8 cm total bound.
    for (let pass = 0; pass < 4; pass++) {
      const low = Math.min(lowestY(v.surf.foot.get(leg.side)), lowestY(v.surf.leg?.get(leg.side)));
      const lift = Math.min(.08 - (ankle.y - originY), groundFootLift(holder.position.y, low, humanGroundSampler()?.(ankle.x, ankle.z)));
      if (lift < .0001) break;
      legTo(leg, v.ankle[i], ankle.setY(ankle.y + lift), pole, .999, rotation);
      corrected = true;
      holder.updateMatrixWorld(true);
      leg.foot.getWorldPosition(ankle);
    }
    if (corrected && fullSkinWeight < 1) {
      [leg.upper,leg.lower,leg.foot].forEach((bone,index)=>{
        bone.position.lerp(original[index].p,1-fullSkinWeight);
        bone.quaternion.slerp(original[index].q,1-fullSkinWeight);
      });
      holder.updateMatrixWorld(true);
      // Foot is a Root sibling. Fade its authored offset with support, not across a different endpoint path.
      place(leg.foot,leg.lower.localToWorld(v.ankle[i].clone()).addScaledVector(authoredOffset,1-fullSkinWeight));
    }
  }
}

/** The joints that sitting sets: the pelvis and both legs. */
const jointsOf = (v: View) => [v.spine!.body, ...v.legs.flatMap((l) => [l.upper, l.lower, l.foot])];
/** How a body sat when that was last worked out: from what (`from`, `skin`), its joints then (`is`), its feet (`feet`, in its own frame) with the
 *  ground round them over its root (`under`), where in the world that was (`at`), and how many pictures ago. */
type Seated = { from: number[]; skin: unknown; is: number[]; feet: THREE.Vector3[]; under: number[]; at: number[]; n: number };
/** So many pictures a seated body is taken to sit as before; then it is looked at again, for ground that changed between the places asked. */
const SEATED_ANEW = 60, /** and what counts as the same, m: a clip that stands still differs in its last digits */ STILL = 1e-7;
const same = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((x, i) => Math.abs(x - b[i]) <= STILL);
/** The ground round each foot, over the body's root: at the ankle and a foot's length round it; far below where there is none. */
function groundRound(h: THREE.Object3D, feet: readonly THREE.Vector3[]): number[] {
  const ground = humanGroundSampler(); if (!ground) return [];
  return feet.flatMap((f) => { const at = _tmp.copy(f).applyQuaternion(h.quaternion).add(h.position); return UNDER.map(([x, z]) => (ground(at.x + x, at.z + z) ?? -Infinity) - h.position.y); });
}
/** Whether ground like this bears the feet of `h` as it did. A body that is elsewhere now has other ground between the places asked too: so there
 *  it is level, or none of it comes near. */
function bornAlike(under: readonly number[], was: Seated, at: readonly number[]): boolean {
  const bears = (list: readonly number[]) => list.map((x) => seatedSupportY(0, x));
  if (!same(bears(under), bears(was.under))) return false;
  return same(at, was.at) || under.every((x) => Math.abs(x - under[0]) <= STILL) || under.every((x) => x < -.05 || x > NEARBY + .05);
}
const whereOf = ({ position: p, quaternion: q }: THREE.Object3D) => [p.x, p.y, p.z, q.x, q.y, q.z, q.w];
const UNDER = [[0, 0], [.15, 0], [-.15, 0], [0, .15], [0, -.15]];
/** Whoever sits still has the pelvis and the legs set once: while the clip's joints, the seat, the body's tilt and the ground under its feet are what
 *  they were then (not in the picture before, so nothing creeps), all as the body itself sees them, they are put where they were; the caller works
 *  out where that is in the world. So one in a boat or a bus sits still too. Says whether it was so; else the caller works it out and `seatedSo`. */
function seatedAlready(v: View, offset: THREE.Vector3, weight: number): boolean {
  if (v.grip || v.on || v.frame) { v.seated = undefined; return false; } // (`fitSeatedFoot` leaves these alone)
  const joints = jointsOf(v), h = v.rig.holder, from: number[] = [weight, h.scale.x], back = h.quaternion.clone().invert(), at = whereOf(h);
  const add = ({ position: p, quaternion: q }: THREE.Object3D) => { from.push(p.x, p.y, p.z, q.x, q.y, q.z, q.w); };
  for (const way of [offset, UP, _fwd]) { _tmp.copy(way).applyQuaternion(back); from.push(_tmp.x, _tmp.y, _tmp.z); }
  for (let o = v.spine!.body.parent; o && o !== h; o = o.parent) add(o);
  for (const o of joints) add(o);
  const was = v.seated;
  if (was && was.skin === v.surf && ++was.n < SEATED_ANEW && same(from, was.from) && bornAlike(groundRound(h, was.feet), was, at)) {
    joints.forEach((o, i) => { o.position.fromArray(was.is, i * 7); o.quaternion.fromArray(was.is, i * 7 + 3); });
    return true;
  }
  v.seated = { from, skin: v.surf, is: [], feet: [], under: [], at, n: Math.floor(v.vary * SEATED_ANEW / 2) }; return false;
}
/** Keeps how a body sits now for the pictures after this one. */
function seatedSo(v: View) {
  const { seated } = v, h = v.rig.holder; if (!seated) return;
  const back = h.quaternion.clone().invert();
  seated.is = jointsOf(v).flatMap(({ position: p, quaternion: q }) => [p.x, p.y, p.z, q.x, q.y, q.z, q.w]);
  seated.feet = v.legs.map((l) => l.foot.getWorldPosition(V()).sub(h.position).applyQuaternion(back)); seated.under = groundRound(h, seated.feet);
}
/** Seat-owned leg correction, after its pelvis fit. No root/pelvis/bearing or hand-contact target changes. */
function fitSeatedFoot(v: View, i: number, phase: number, liftOnly = false) {
  if (phase <= 0 || v.grip || v.on || v.frame) return;
  const leg = v.legs[i], holder = v.rig.holder, refs = v.surf.foot.get(leg.side);
  if (!refs?.length) return;
  holder.updateMatrixWorld(true);
  const ankle = leg.foot.getWorldPosition(V()), hip = leg.upper.getWorldPosition(V()), knee = leg.lower.getWorldPosition(V());
  const end = leg.lower.localToWorld(v.ankle[i].clone()), length = hip.distanceTo(knee) + knee.distanceTo(end);
  const ground = humanGroundSampler(), legRefs = v.surf.leg?.get(leg.side);
  const clearance = () => {
    // Trouser cuffs blend across the ankle; they must also clear the support.
    return Math.min(overSupport(refs, holder.position.y, ground) - (liftOnly ? 0 : .003), overSupport(legRefs, holder.position.y, ground));
  };
  const before = clearance();
  if (!Number.isFinite(before) || liftOnly && before >= 0) return;
  const supportGoal = ankle.clone(); supportGoal.y -= before;
  const weight = seatedFootWeight(hip.toArray(), supportGoal.toArray(), length, phase);
  if (weight <= 0) return;
  const targetClearance = before * (1 - weight), rotation = leg.foot.getWorldQuaternion(new THREE.Quaternion());
  for (let pass = 0; pass < 3; pass++) {
    const delta = targetClearance - clearance();
    if (Math.abs(delta) < .0001) break;
    leg.foot.getWorldPosition(ankle); ankle.y += delta;
    legTo(leg, v.ankle[i], ankle, V().copy(_fwd).addScaledVector(UP, .35), .995, rotation);
    holder.updateMatrixWorld(true);
  }
}

/**
 * Stairs: plant each foot on its tread (stair-gait.ts), lower the pelvis just enough that no leg has
 * to over-extend (it rises riser by riser with the body point), knees forward, feet flat except the
 * trailing heel lifting before toe-off. Blended with the clip's legs by the gait weight at the ends.
 */
function stairLegs(v: View, g: Gait, f: Flight, holder: THREE.Object3D) {
  const d = v.dims;
  if (!d || !v.spine || v.legs.length < 2) return;
  const w = g.weight;
  const goals: THREE.Vector3[] = [];
  const pitches: number[] = [];
  const clipRotations=v.legs.map(l=>l.foot.getWorldQuaternion(new THREE.Quaternion()));
  const bearings=f.supports?v.legs.map((l,i)=>{
    const rest=footPitch(v,i,0),normal=f.supports&&v.stairContact?.normals.get(l.side);
    return normal?stairBearingRotation(rest,normal):rest;
  }):undefined;
  v.legs.forEach((l, i) => {
    const { foot, point, facing } = stairFootTarget(f, g, l.side > 0 ? 'left' : 'right', v.footLat[i], -holder.rotation.y);
    const clip = l.foot.getWorldPosition(V());
    // toe-off: the trailing heel comes up over the last half-step of the stance, in the travel direction
    let heel = 0;
    if (foot.planted&&!f.supports) {
      const behind = (g.u - foot.k) * facing; // how far the body has passed this foot (spots)
      heel = HEEL * smooth((behind - (facing > 0 ? 0 : 0.2)) / 0.5);
    }
    pitches.push(heel > 0 ? -Math.asin(Math.min(0.9, heel / 0.13)) : 0);
    const measured=f.supports?v.stairContact?.shoePoints.get(l.side):undefined;
    const trajectory=measured&&stairShoeTrajectory(f,g,foot,point,measured.map(p=>p.clone().applyQuaternion(bearings![i])));
    goals.push(clip.lerp(trajectory?new THREE.Vector3(trajectory.point[0],trajectory.y,trajectory.point[1]):new THREE.Vector3(point[0],foot.y+d.ankleH+heel,point[1]),w));
  });
  // pelvis: as the clip has it, lowered until both legs reach their feet at 0.97 of their length
  const hipY = (v.legs[0].upper.getWorldPosition(_hip).y + v.legs[1].upper.getWorldPosition(_knee).y) / 2;
  let target = hipY;
  v.legs.forEach((l, i) => {
    l.upper.getWorldPosition(_hip);
    const dh = Math.hypot(goals[i].x - _hip.x, goals[i].z - _hip.z);
    const reach = 0.97 * d.legLen;
    target = Math.min(target, goals[i].y + Math.sqrt(Math.max(0, reach * reach - dh * dh)));
  });
  v.spine.body.getWorldPosition(_c);
  _c.y += (target - hipY) * w;
  place(v.spine.body, _c.clone());
  const pole = _tmp.copy(_fwd).addScaledVector(UP, 0.1).clone();
  const rotation=(i:number)=>{
    return f.supports&&v.stairContact?.normals.has(v.legs[i].side)?clipRotations[i].clone().slerp(bearings![i],w):footPitch(v,i,pitches[i]);
  };
  const rotations=v.legs.map((_,i)=>f.supports?rotation(i):w>.5?rotation(i):undefined);
  v.legs.forEach((l, i) => legTo(l, v.ankle[i], goals[i], pole, 0.999, rotations[i]));
  // Composed shoes include every vertex, including shin-weighted boot uppers.
  // A long boot may overhang the
  // lower side of a tread; shift it clear of the higher riser before fitting its
  // sole to the real top triangles. The native holder/root never moves.
  if(f.supports)v.stairResiduals=v.legs.map(()=>[]);
  if(f.supports&&w>0)for(let pass=0;pass<2;pass++){
    holder.updateMatrixWorld(true);
    v.legs.forEach((l,i)=>{
      const points:THREE.Vector3[]=[];
      const refs=v.stairShoes?(v.stairShoes.complete?v.stairShoes.refs.get(l.side):undefined):v.surf.foot.get(l.side);
      for(const r of refs??[])for(const idx of r.idx)points.push(r.mesh.getVertexPosition(idx,V()).applyMatrix4(r.mesh.matrixWorld));
      const fit=stairSoleFit(f,g.feet[l.side>0?0:1],points);
      v.stairResiduals![i].push(fit);
      if(Math.abs(fit.along)<.0001&&fit.lift<.0001)return;
      goals[i].x+=f.dir[0]*fit.along;goals[i].z+=f.dir[1]*fit.along;goals[i].y+=fit.lift;
      legTo(l,v.ankle[i],goals[i],pole,.999,rotations[i]??l.foot.getWorldQuaternion(new THREE.Quaternion()));
    });
  }
  if(f.supports)v.stairGoals=goals.map(p=>[p.x,p.y,p.z]);
}

/**
 * Rack structure (frame-gait.ts): each foot to its sole point (a rung of the ladder cycle, or the bracing
 * node of a stance), the pelvis over the body point, lowered by the posture's drop (a crouch on the rod)
 * and further until both legs reach their feet at 0.97 of their length; knees forward and up.
 * `w` blends it with the clip's legs (the first 0.2 m of a climb).
 */
function frameLegs(v: View, fp: FramePose, pz: Posture, w: number) {
  const d = v.dims;
  if (!d || !v.spine || v.legs.length < 2 || !fp.feet) return;
  const goals = v.legs.map((l) => {
    const f = fp.feet![l.side > 0 ? 0 : 1];
    return l.foot.getWorldPosition(V()).lerp(new THREE.Vector3(f.p[0], f.p[1] + d.ankleH, f.p[2]), w);
  });
  const hipY = (v.legs[0].upper.getWorldPosition(_hip).y + v.legs[1].upper.getWorldPosition(_knee).y) / 2;
  let target = hipY - pz.drop - (fp.crouch ?? 0);
  v.legs.forEach((l, i) => {
    l.upper.getWorldPosition(_hip);
    const dh = Math.hypot(goals[i].x - _hip.x, goals[i].z - _hip.z);
    const reach = 0.97 * d.legLen;
    target = Math.min(target, goals[i].y + Math.sqrt(Math.max(0, reach * reach - dh * dh)));
  });
  v.spine.body.getWorldPosition(_c);
  _c.y += (target - hipY) * w;
  place(v.spine.body, _c.clone());
  const pole = _tmp.copy(_fwd).addScaledVector(UP, 0.35).clone();
  v.legs.forEach((l, i) => legTo(l, v.ankle[i], goals[i], pole.clone().addScaledVector(_right, -l.side * 0.15), 0.999));
}

/**
 * Seated: lower the body so the hip joints sit PELVIS above the seat, then leg IK — thighs forward,
 * feet on the ground under the knees (the Foot bones are moved to the shin ends). Weight blends the
 * whole thing in/out (a crouch-down on the way). `cross`: one leg crossed over the other knee.
 */
function sitPose(v: View, w: number, ground: number) {
  if (!v.spine || v.legs.length < 2) return;
  const legs = v.legs;
  // leg geometry from the clip pose, before anything moves
  const ends = legs.map((l, i) => l.foot.getWorldPosition(_goals[i]).clone());
  const lens = legs.map((l) => {
    l.upper.getWorldPosition(_hip);
    l.lower.getWorldPosition(_knee);
    return _hip.distanceTo(_knee);
  });
  const hipY = legs.reduce((s, l) => s + l.upper.getWorldPosition(_hip).y, 0) / legs.length;
  const drop = Math.max(0, hipY - (ground + v.seat + PELVIS * (v.rig.template.bodyScale ?? 1))) * w; // a composed look's thighs scale with its height
  v.spine.body.getWorldPosition(_c);
  _c.y -= drop;
  place(v.spine.body, _c.clone());
  const pole = _tmp.copy(_fwd).addScaledVector(UP, 0.3).clone(); // knees forward
  // crossing leg (right when `cross`): its ankle rests beside the other shin, knee over the other knee
  const crossW = v.cross ? smooth((w - 0.6) / 0.4) : 0;
  const order = [...legs.keys()].sort((i, j) => legs[j].side - legs[i].side); // left (the support leg) first
  for (const i of order) {
    const l = legs[i];
    const foot0 = ends[i];
    l.upper.getWorldPosition(_hip);
    // sitting target: under the knee of a horizontal thigh, at the clip's ankle height
    const sitGoal = V().copy(_hip).addScaledVector(_fwd, lens[i] * 0.95);
    sitGoal.y = foot0.y;
    const goal = foot0.clone().lerp(sitGoal, w);
    let kp = pole;
    if (crossW > 0 && l.side < 0) {
      // over the support knee: ankle beside the support shin, a little up and across
      const sup = legs.find((m) => m.side > 0)!;
      const sk = sup.lower.getWorldPosition(V());
      const cross = sk.clone().addScaledVector(UP, -0.18).addScaledVector(_fwd, 0.12).addScaledVector(_right, -0.06);
      goal.lerp(cross, crossW);
      kp = pole.clone().addScaledVector(UP, 1.2 * crossW).addScaledVector(_right, -0.6 * crossW);
    }
    legTo(l, v.ankle[i], goal, kp, 0.995);
    if (crossW <= 0 || l.side > 0) fitSeatedFoot(v, i, w);
  }
}

/** How far a pedalling leg stretches: a pedal farther off is reached for, with the knee still bent. */
const PEDAL_REACH = .97;
type Tread = { ball: number; sole: number; level: THREE.Quaternion };
/** #10414: a foot as it treads, from its own surface: level as the body stands, but pointing ahead (a body may stand with a
 *  foot before the other, or turned out); from its ankle, how far ahead its ball is and how far below its sole, m. Measured once. */
function treadOf(v: View, i: number): Tread {
  const known = v.treads?.[i]; if (known) return known;
  const { foot, side } = v.legs[i], ankle = foot.getWorldPosition(V()), rest = foot.getWorldQuaternion(new THREE.Quaternion()).invert().premultiply(v.footRest[i]);
  const at: THREE.Vector3[] = []; eachSkinnedWorld(v.surf.foot.get(side), _vp, (p) => { at.push(p.clone().sub(ankle).applyQuaternion(rest)); });
  const long = Math.max(0, ...at.map((p) => Math.hypot(p.x, p.z))), toes = V(); for (const p of at) if (Math.hypot(p.x, p.z) > long * .8) toes.add(p);
  const ahead = new THREE.Quaternion().setFromAxisAngle(UP, Math.atan2(toes.z, toes.x));
  return (v.treads ??= [])[i] = { ball: long * .6, sole: Math.max(0, ...at.map((p) => -p.y)), level: ahead.multiply(v.footRest[i]) };
}
/** #10414: the balls of the feet on the pedals, soles level, knees ahead and up. */
function pedalLegs(v: View, pedals: NonNullable<View['pedals']>) {
  const { weight } = pedals;
  v.rig.holder.updateMatrixWorld(true);
  v.legs.forEach((leg, i) => {
    const { ball, sole, level } = treadOf(v, i), goal = V().fromArray(leg.side > 0 ? pedals.left : pedals.right).addScaledVector(UP, sole).addScaledVector(_fwd, -ball);
    const from = leg.foot.getWorldPosition(V()), flat = leg.foot.getWorldQuaternion(new THREE.Quaternion()).slerp(v.rig.holder.getWorldQuaternion(new THREE.Quaternion()).multiply(level), weight);
    legTo(leg, v.ankle[i], from.lerp(goal, weight), V().copy(_fwd).addScaledVector(UP, .35), .995 + (PEDAL_REACH - .995) * weight, flat);
  });
  v.rig.holder.updateMatrixWorld(true);
}

/** Seated hand resting on its thigh (arm i). */
function handOnThigh(v: View, i: number, w: number) {
  const leg = v.legs.find((l) => l.side === v.arms[i].side) ?? v.legs[i];
  if (!leg) return;
  leg.upper.getWorldPosition(_hip);
  leg.lower.getWorldPosition(_knee);
  const goal = _hip.clone().lerp(_knee, 0.6).addScaledVector(UP, 0.1);
  armTo(v.arms[i], goal, w * 0.9, 0.97, v.rig.holder);
}

/**
 * Arms onto their targets (world points; null = that arm free), reach-honest: contact weight by
 * shoulder distance (full within 1.02 arm lengths, none beyond 1.25); a small shoulder shrug toward
 * the target height (up to 5 cm when reaching overhead). `refind` recomputes a grip point from the
 * shrugged shoulder (nearest-point grips).
 */
type ProneArms = { girdle: number; pole: (arm: Arm, t: THREE.Vector3) => THREE.Vector3 };
function reachTo(v: View, targets: (THREE.Vector3 | null)[], overhead: boolean, maxExt: number = BODY_MODEL.maxExtension, refind?: (from: THREE.Vector3, out: THREE.Vector3) => boolean, prone?: ProneArms, farther = 1) {
  v.reachRatio = v.arms.map(() => null);
  const contacts = v.arms.map(() => 0);
  v.arms.forEach((arm, i) => {
    const t = targets[i];
    if (!t) return;
    const len = armLen(arm);
    arm.upper.getWorldPosition(_s);
    let k = contact(_s.distanceTo(t) / farther, len);
    v.reachRatio[i] = +(_s.distanceTo(t) / len).toFixed(2);
    if (k <= 0) return;
    if (arm.shoulder) {
      // shrug: up to BODY_MODEL.shrug when the hand goes ≥ 0.5 m above the shoulder (or heels are up), 2.5 cm down
      // (weighted by the contact the shrugged shoulder would have: the shrug is what brings the top of the reach in)
      const up = t.y - _s.y;
      const full = up >= 0 ? BODY_MODEL.shrug * (overhead ? 1 : clamp01(up / 0.5)) : -0.025 * clamp01(-up / 0.4);
      const dy = full * contact(_tmp.copy(_s).addScaledVector(UP, full).distanceTo(t) / farther, len);
      // turn the clavicle until the shoulder joint has risen by dy (a swing toward a raised point only
      // gets part of the way: the joint moves on a circle about the clavicle's root)
      const y0 = _s.y + dy;
      for (let it = 0; it < 6 && Math.abs(y0 - _s.y) > 0.001; it++) {
        swing(arm.shoulder, _s.clone(), _s.clone().addScaledVector(UP, 1.5 * (y0 - _s.y)), 1);
        arm.upper.getWorldPosition(_s);
      }
      // the circle tops out after ~3 cm: the rest is the shoulder girdle elevating (the clavicle root moves up)
      if (Math.abs(y0 - _s.y) > 0.001) {
        place(arm.shoulder, arm.shoulder.getWorldPosition(V()).addScaledVector(UP, y0 - _s.y));
        arm.upper.getWorldPosition(_s);
      }
      arm.upper.getWorldPosition(_s);
      // lying prone: the shoulder girdle reaches toward the hand (protraction), only as far as the arm falls short
      if (prone) {
        const short = Math.min(prone.girdle, _s.distanceTo(t) - maxExt * len);
        if (short > 0) {
          place(arm.shoulder, arm.shoulder.getWorldPosition(V()).addScaledVector(_tmp.subVectors(t, _s).normalize(), short));
          arm.upper.getWorldPosition(_s);
        }
      }
      if (refind) refind(_s, t);
      k = contact(_s.distanceTo(t) / farther, len);
    }
    contacts[i] = k;
    armTo(arm, t, k, maxExt, v.rig.holder, prone?.pole(arm, t));
  });
  return contacts;
}

/**
 * On a bent body a free arm (no target, or its target out of reach) hangs with gravity — straight
 * down from the shoulder, a little forward — instead of keeping the clip's arm pose, which would
 * point backwards on a torso pitched 80°. Only arms with no contact at all, from ~30° of bend.
 */
const DANGLE_FROM = 0.5, DANGLE_FULL = 1.1;
function dangle(v: View, bend: number, contacts: number[], from = DANGLE_FROM, keep = 1) {
  const b = smooth((bend - from) / (DANGLE_FULL - from)) * keep; // from ~30° of bend, fully by ~63°
  if (b <= 0) return;
  v.arms.forEach((arm, i) => {
    if ((contacts[i] ?? 0) > 0) return; // touching (even partly): the reach IK owns the arm
    const w = b;
    const len = armLen(arm);
    arm.upper.getWorldPosition(_s);
    const goal = _s.clone().addScaledVector(UP, -0.9 * len).addScaledVector(_fwd, 0.08 * len);
    armTo(arm, goal, w, 0.95, v.rig.holder, _tmp.copy(_fwd).multiplyScalar(-0.3).addScaledVector(UP, -0.2).clone());
  });
}

/** Warming: hands held out, a little down, toward the fire when its edge is within WARM_REACH. */
function warmHands(v: View, w: number, at: THREE.Vector3) {
  const [fx, fz, r] = v.fire!;
  const edge = Math.hypot(fx - at.x, fz - at.z) - r;
  const k = w * clamp01((WARM_REACH - edge) / 0.2);
  if (k <= 0) return;
  const dir = new THREE.Vector3(fx - at.x, 0, fz - at.z).normalize();
  const ext = 0.6 + 0.12 * v.vary; // per-person, seeded by id
  v.arms.forEach((arm) => {
    const len = armLen(arm);
    arm.upper.getWorldPosition(_s);
    const goal = _s.clone().addScaledVector(dir, len * ext).addScaledVector(UP, -len * 0.38);
    armTo(arm, goal, k * 0.85, 0.95, v.rig.holder);
  });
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

function diagOf(v: View, g: Gait | null, flight: string, pz: Posture, targets: (THREE.Vector3 | null)[], source: Source, fp: FramePose | null, pr: ProneState | null = null, { carryWeight, proneEng }: Pick<View, 'carryWeight' | 'proneEng'> = v): Diag {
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
    prone: pr ? { r: r4(pr.r), bend: r4(pr.bend), turn: r4(pr.turn), yaw: r4(pr.yaw), w: r4(pr.w), slide: r4(pr.slide), engTurn: proneEng?.turn !== undefined ? r4(proneEng.turn) : null, phaseK: proneEng?.k !== undefined ? r4(proneEng.k) : null } : null,
    frame: fp ? { kind: fp.kind, u: r4(fp.u), exit: r4(fp.exit), weight: r4(fp.weight), feet: fp.feet?.map((f) => ({ p: f.p.map(r4), planted: f.planted })) ?? null } : null,
    arms: v.arms.map((arm, i) => {
      const sh = arm.upper.getWorldPosition(V()), pm = palm(arm, V()), len = armLen(arm), t = targets[i];
      return { side: armSide(v, i), shoulder: a3(sh), palm: a3(pm), len: r4(len), target: t ? a3(t) : null, source: t ? source : null, contact: t ? r4(contact(sh.distanceTo(t) / (carryWeight === undefined ? 1 : HELD_REACH), len)) : 0, err: t ? r4(pm.distanceTo(t)) : null, ratio: t ? r4(sh.distanceTo(t) / len) : null };
    }),
  };
}

const lerpPose = (a: Pose, b: Pose, t: number): Pose => ({
  p: [a.p[0] + (b.p[0] - a.p[0]) * t, a.p[1] + (b.p[1] - a.p[1]) * t, a.p[2] + (b.p[2] - a.p[2]) * t],
  yaw: lerpAngle(a.yaw, b.yaw, t),
  pitch: lerpAngle(a.pitch ?? 0, b.pitch ?? 0, t),
  roll: lerpAngle(a.roll ?? 0, b.roll ?? 0, t),
});

/**
 * The upright frame's two column lines (base → top): mid-thickness edges at local x = ±size/2 of
 * the part's box (entityCorners order: x, then y, then z).
 */
function columns(e: Entity): [THREE.Vector3, THREE.Vector3][] {
  const c = entityCorners(e).map((k) => new THREE.Vector3(k[0], k[1], k[2]));
  const mid = (i: number, j: number) => c[i].clone().add(c[j]).multiplyScalar(0.5);
  return [0, 4].map((x) => [mid(x, x + 1), mid(x + 2, x + 3)] as [THREE.Vector3, THREE.Vector3]);
}

/** Nearest point of an entity's catalog box (engine pose) to `from`; false when the def is unknown. */
function boxNearest(e: Entity, from: THREE.Vector3, out: THREE.Vector3) {
  const d = CATALOG[e.def];
  if (!d) return false;
  const [sx, sy, sz] = d.size;
  _m.compose(_tmp.set(e.pose.p[0], e.pose.p[1], e.pose.p[2]), _qb.setFromEuler(_eu.set(e.pose.pitch ?? 0, -e.pose.yaw, e.pose.roll ?? 0, 'YXZ')), _one);
  _mi.copy(_m).invert();
  const l = out.copy(from).applyMatrix4(_mi);
  l.set(Math.min(sx / 2, Math.max(-sx / 2, l.x)), Math.min(sy, Math.max(0, l.y)), Math.min(sz / 2, Math.max(-sz / 2, l.z)));
  out.applyMatrix4(_m);
  return true;
}
const _m = new THREE.Matrix4(), _mi = new THREE.Matrix4(), _qb = new THREE.Quaternion(), _eu = new THREE.Euler(), _one = new THREE.Vector3(1, 1, 1);

/**
 * Hand point of an engine grip slot on part `e` (interpolated pose), nearest to `from` (a shoulder):
 * - `lift-far` / `hold-N` (raise_upright, construction/raise.ts): on the nearer column line, the point
 *   nearest the shoulder, kept ≤ LIFT_HAND (1.9 m) above the person's floor, as the engine holds it;
 * - `foot-l` / `foot-r`: the nearer column base (the engine's footers — at ground level: the body
 *   crouches for it, posture.ts);
 * - `lift-end-*` / `lift-edge-*` / `lift-corner-*` (construction/liftcrew.ts `handPoint`): that box
 *   feature at the part's underside;
 * - `lift-station`: false (a station hand, no contact; the arms hang).
 * undefined = not a slot we know (the caller falls back to the part's nearest point).
 */
function slotPoint(e: Entity, slot: string, from: THREE.Vector3, floor: number, out: THREE.Vector3, handling?: import('../../engine/world/catalog.ts').Handling): boolean | undefined {
  if (slot === STATION_SLOT) return false;
  const grips = (handling ?? CATALOG[e.def]?.capabilities?.fixtureCarry?.handling)?.grips;
  const authored = grips && Object.values(grips).flat().find((g) => g.id === slot);
  if (authored) {
    const span = authored.span ?? [0, 0, 0];
    const end = (sign: number) => new THREE.Vector3(...toWorld(e.pose, [authored.local[0] + sign * span[0], authored.local[1] + sign * span[1], authored.local[2] + sign * span[2]]));
    out.copy(nearestOnSegment(end(-0.5), end(0.5), from, floor + LIFT_HAND));
    return true;
  }
  if (slot.startsWith('lift-') && slot !== 'lift-far') {
    const h = handPoint(e, e.pose, slot);
    if (!h) return undefined;
    out.set(h.p[0], h.p[1], h.p[2]);
    return true;
  }
  const foot = slot === 'foot-l' || slot === 'foot-r';
  if (!(foot || slot === 'lift-far' || /^hold-\d+$/.test(slot))) return undefined;
  if (!CATALOG[e.def]) return undefined;
  let best = Infinity;
  for (const [a, b] of columns(e)) {
    const p = foot ? a.clone() : nearestOnSegment(a, b, from, floor + LIFT_HAND);
    const d = p.distanceTo(from);
    if (d < best) [best, out.x, out.y, out.z] = [d, p.x, p.y, p.z];
  }
  return true;
}

/** Point of segment a→b nearest `q`, then moved down the segment until it is at most `maxY` high. */
function nearestOnSegment(a: THREE.Vector3, b: THREE.Vector3, q: THREE.Vector3, maxY: number) {
  const ab = b.clone().sub(a), L2 = ab.lengthSq();
  let t = L2 > 1e-9 ? clamp01(q.clone().sub(a).dot(ab) / L2) : 0;
  const y = a.y + ab.y * t;
  if (y > maxY && Math.abs(ab.y) > 1e-6) t = clamp01(Math.min(t, (maxY - a.y) / ab.y));
  return a.clone().addScaledVector(ab, t);
}

/** #11068: hands on a thing that goes with the body (`rounds`, steered) are kept about the body while an earlier pose of it is drawn where it is now. */
function handsAlong(s: SampledHuman, p: readonly number[], yaw: number): Partial<SampledHuman> {
  if (!s.steered || !s.hands) return {};
  const a = yaw - s.yaw, c = Math.cos(a), n = Math.sin(a), turn = (q: readonly number[]) => [c * q[0] - n * q[2], q[1], n * q[0] + c * q[2]] as [number, number, number];
  const go = (q?: readonly number[]) => { if (!q) return undefined; const d = turn([q[0] - s.p[0], q[1] - s.p[1], q[2] - s.p[2]]); return [p[0] + d[0], p[1] + d[1], p[2] + d[2]] as [number, number, number]; };
  const round = (r: any) => r && { ...r, at: go(r.at), along: turn(r.along) }, r = (s as any).rounds;
  return { hands: { left: go(s.hands.left), right: go(s.hands.right) }, ...(r ? { rounds: { left: round(r.left), right: round(r.right) } } : {}) } as Partial<SampledHuman>;
}
