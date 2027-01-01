// What `HumanViews` (humans.ts) keeps of each person it draws, and the small measures its other files share.
import type { Strum } from './held-strum.ts';
import type { HeldArmOrigin } from './held-arm-origin.ts';
import type { NativeHands } from './held-projection.ts';
import type { WaveSample } from './wave-blend.ts';
import * as THREE from 'three';
import { seatTransition } from './seat-transition.ts';
import type { Vec3 } from '../../../../packages/protocol/src/math.ts';
import type { Rig } from './people.ts';
import type { LibraryPick } from './clip-library.ts';
import type { HumanActorAppearance } from './human-appearance.ts';
import type { PackOff } from '../things/pack.ts';
import type { Round } from '../things/round-thing.ts';
import type { Unders } from '../things/plate-thing.ts';
import type { Arm, Leg, Spine } from './rig.ts';
import type { Dims, Posture } from './posture.ts';
import type { Stoop } from './stoop.ts';
import type { TurnSteps } from './turn-steps.ts';
import type { LieIn } from './lie-in.ts';
import type { LaidIn } from './lie-within.ts';
import type { StairRigContact } from './stair-rig-contact.ts';
import { stairShoeRefs } from './stair-shoe-refs.ts';
import type { FrameCtx } from './frame-gait.ts';
import type { HoldLineTake } from './hold-line-pose.ts';
import type { Expression } from './expression.ts';
import type { WaterMotion } from './water-motion.ts';
import type { WaterTransition } from './water-transition.ts';
import type { ShoreContactV1 } from '../../../../packages/engine-contract/src/shore.ts';
import type { FormPress, PlayedAt, PropKind } from './activity-poses.ts';
import type { HeldSet, ConsumeMove } from './held-entry.ts';
import type { AsleepPart } from './asleep-pose.ts';
import type { PostureChange, PostureNow } from './posture-transition.ts';
import type { Hug } from './hug-pose.ts';
import type { HandGameDiag } from './hand-games.ts';
import type { HandHoldState } from './social/hand-hold.ts';
import type { RecordedGame } from '../things/recorded-games.ts';
import type { GaitChoice } from './gait-choice.ts';
import type { Tread } from './human-legs.ts';

export type Hands = { left?: Vec3; right?: Vec3 };
type Rounds = { left?: Round | null; right?: Round | null };
/** Cosmetic point bearing, never a native hand endpoint. Coordinates are world metres ([x, z] or [x, z, the height aimed
 *  at]; an older chunk's two numbers aim level); times are world µs. */
/** #5624: a one-off gesture as v2's take records it (takes.ts `gestureSpanRec`): its activity, start and end, world µs. */
export type GestureSpan = { activity: string; start: number; end: number; /** #11263: when two who greet each other touch, begin to let go and are done, world µs, and where they meet (world m). */ meets?: { contact: number; leaves: number; end: number; at?: [number, number, number]; /** #12300: and the other hand's own point, where the thing has one for each. */ other?: [number, number, number] }; /** at whom it is aimed */ with?: string };
export type PointAim = { target: string; at: [number, number] | [number, number, number]; hand: 'left' | 'right'; start: number; ends: number[]; cut?: number; contact?: string; run?: string };
export type Snap = { p: [number, number, number]; yaw: number; walkW: number; walkT: number; idleT: number; sitW: number; warmW: number; expressionT: number; pose: Posture; hands: Hands };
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
/** #11334: where a body's trunk and feet are, from its own place in the world: they hang on none of its other bones. One pose lies by tipping the whole
 *  figure, another by turning its bones; blended each for itself the two halves swing the body up into the air between them, and its feet off its legs. */
export type Tops = { p: THREE.Vector3; q: THREE.Quaternion }[];
export type SeatGlide = { kind: 'sit' | 'rise'; key: string; u: number; after: number; ages: [number, number]; from: { p: [number, number, number]; yaw: number }; to: { p: [number, number, number]; yaw: number }; seatHeight?: number; startSample?: SampledHuman };
type Spot = { p: [number, number, number]; yaw: number };
/** #11264: a body on its way between standing beside a raised place and lying in it (take-replay.ts `layGlide`), `age` s after the change: over the edge
 *  towards the point `by`; `lies`: the heading it lies in; `stand`: where it was as it began. `back`: lying down given up on the way, which `age` now goes back through; how much of that is done, 0–1. `hold`: (#11367) it stands on the top hold of what it climbed, then. `high`: what is beside the place is such a hold, with nothing but air under it. */
export type LayGlide = { kind: 'lie' | 'rise'; key: string; age: number; up: number; by: [number, number, number]; lies: number; stand: Spot; place: Spot; back?: number; hold?: { line: HoldLineTake; at: number }; high?: true; /** #11741: how high the edge is, m over the ground beside it, where the entry says one higher than the place; and what it says of the place's ends */ edge?: number; within?: LieIn };
export type Laid = { bones: DrawnOrigin['bones']; p: THREE.Vector3; q: THREE.Quaternion; hip: THREE.Vector3 };
export type View = {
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
  /** Soul Actions 44: the idle hand-off last frame. */
  idleLast?:number;
  /** Soul Actions 44: the walk age last frame (a smaller one is a new walk), and the gesture level shown when it started. */
  walkKey?:number;
  handoffAtWalk?:number;
  shore?: ShoreContactV1;
  /** #7453: the climb along a line of holds it is drawn on (hold-line-pose.ts), and the world time, µs. */
  holdLine?: HoldLineTake;
  holdTime?: number;
  shoreTime?: number;
  waterTransition?: WaterTransition;
  readingGaze?: { prev: number; cur: number };
  /** Ticks since `activity` began. */
  age: number;
  /** The activity an overlay (eat / serve) is layered on (engine human.baseActivity). */
  base: string;
  carryWeight?: number;
  stroke?: SampledHuman['stroke'];
  strokeProp?: THREE.Group;
  pedals?: SampledHuman['pedals'];
  rounds?: Rounds;
  /** #12300: holds on where it sits, as a rider does (round-thing.ts `seatHolds`), and drives nothing by it. */
  rider?: true;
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
  /** #12132: where its feet stand while it turns on its spot. */
  steps?: TurnSteps;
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
  /** #11883: how far it is asleep, 0 to 1, and whether on its feet; absent: awake. */
  dozes?: { share: number; stands: boolean };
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
  /** #11883: its eyes were shut at the last picture. */
  shut?: boolean;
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
  /** entry 35 (hand-games.ts): holding hands / an offered hand; the tick drawn and the hand partner's drawn root. */
  handHold?: HandHoldState;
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
  /** entry 35: the hand-game layer drawn this frame (hold / offer), its weight, the shaped hand's finger curls. */
  handGame?: HandGameDiag;
};
/** Where an arm's target came from: the world's hand points, or private frame/balance contacts. */
export type Source = 'stroke' | 'hands' | 'frame' | 'expression' | 'water' | 'carry' | null;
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
  carryWeight?: number;
  /** #6499: on its way down to a load or up from one, with its hands not (or no longer) on it. */
  stoop?: Stoop;
  /** Engine hand points (take field `hands`): arms, posture and held items follow them as in the lab. */
  hands?: Hands;
  /** Observed exchange. Signed seconds from contact, or empty while ready. */
  stroke?: { seconds?: number };
  /** #11076: the round thing each hand is on (world m), if it is on one. */
  rounds?: Rounds;
  /** #12300: holds on where it sits, as a rider does (round-thing.ts `seatHolds`), and drives nothing by it. */
  rider?: true;
  /** The underside of the flat piece each hand is on in a carry (world m), for a hand that holds it up from below. */
  under?: Unders;
  /** #10414: the tops of the pedals under its feet (world m), and how far the feet have come to them, 0–1. */
  pedals?: { left: readonly number[]; right: readonly number[]; weight: number };
  /** Activity an eat / serve overlay is layered on (take field `baseActivity`; 'sit' = seated). */
  baseActivity?: string;
  /** Rack-structure link the person stands on (take field `on`: `beam:…` / `climb:…`); readout only. */
  on?: string;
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
  /** entry 35: the take field handHold, and the absolute take tick (fractional) and tick length it is read at. */
  handHold?: HandHoldState;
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
  /** #11883: how far it is asleep, 0 to 1, and whether on its feet; absent: awake. */
  dozes?: { share: number; stands: boolean };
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
export const lerpAngle = (a: number, b: number, t: number) => a + (((b - a + Math.PI * 3) % (Math.PI * 2)) - Math.PI) * t;
/** #8856: a reach a standing body has left: where to, with which hand, where (x, z) and which way the body stood then, how long
 *  ago, and how long it had run (s; absent: not known). `moved`: that hand's reach goes on, to another place. */
/** #11415: a place in the world, m, and of a thing taken by its handle its shape too: its middle x and z, how far its side is from that, its top.
 *  With 0 for its side it has no handle there: then its middle says only which way it stands. */
export type Place = [x: number, y: number, z: number, midX?: number, midZ?: number, side?: number, top?: number];
export type ReachLeft = { at: Readonly<Place>; hand: 'left' | 'right'; from: readonly [number, number]; yaw: number; age: number; ran?: number; moved?: true; sits?: true };
/** #11415: what a body reaches for, turned and moved along with it from where it stood (`from`) to where it is drawn (`to`): a pose it goes over
 *  from is then the one it had, and does not reach behind itself as the body turns. */
export type Stand=Pick<SampledHuman,'p'|'yaw'>;

export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export type LibOne = { pick: LibraryPick; act: THREE.AnimationAction; clip: string; time: number;
  /** #10451: the clip that has the rest of it, and how much, while a hand holds something. */
  other?: { act: THREE.AnimationAction; clip: string; time: number; share: number } };
export type LibPlan = { cur: LibOne | null; prev: LibOne | null; fade: number;
  /** #9684: how far `prev` had come in, after what no clip draws, when the body left it again (absent: all the way). */
  came?: number;
  /** #11275: how far it is up from the ground it walks off from (absent: all the way): its walk's share. */
  up?: number;
  /** #11275: the walk began on the ground: no idle turn fades out into it. */
  fromGround?: boolean;
  /** #9659: the talking clip while speech, or what the body does, comes or goes: its share, and what it leaves `cur` and `prev`. */
  talk?: LibOne & { share: number; cur: number; prev: number };
  /** #9659: speech is all on and what the body just left is the talking clip: `prev` is that clip, with all of its share. */
  prevTalks?: boolean; still: boolean; water: boolean;
  /** posture-transition.ts: the posture change drawn now, and LayToIdle's standing fraction while getting up or lying down. */
  posture?: PostureNow | null; rise?: number };

export const V = () => new THREE.Vector3();
export const _s = V(), _fwd = V(), _right = V(), _ax = V(), _hip = V(), _knee = V(), _tmp = V(), _c = V();
export const _goals: THREE.Vector3[] = [V(), V()];
export const _qh = new THREE.Quaternion(), _qf = new THREE.Quaternion(), _qt = new THREE.Quaternion();

/** 'left' / 'right' for arm i, from where its shoulder sits (measured, not from bone names). */
export function armSide(v: View, i: number): 'left' | 'right' {
  return v.arms[i].side > 0 ? 'left' : 'right';
}

/** Body part of a skinned vertex, by the bone that weighs most on it (rig bone names, rig.ts). */
export type BodyPart = 'torso' | 'head' | 'arm' | 'hand' | 'leg' | 'foot' | 'pack';

/** Skinned vertices of a mesh (indices). Bodies of one template share the lists, so nothing may write to them. */
export type VertexRefs = { mesh: THREE.SkinnedMesh; idx: readonly number[] }[];
export type RestCache = { key: string; n: number; refs: VertexRefs };
/** The same while its lists are being gathered. */
export type GatheredRefs = { mesh: THREE.SkinnedMesh; idx: number[] }[];
/** How a body sat when that was last worked out: from what (`from`, `skin`), its joints then (`is`), its feet (`feet`, in its own frame) with the
 *  ground round them over its root (`under`), where in the world that was (`at`), and how many pictures ago. */
export type Seated = { from: number[]; skin: unknown; is: number[]; feet: THREE.Vector3[]; under: number[]; at: number[]; n: number };
