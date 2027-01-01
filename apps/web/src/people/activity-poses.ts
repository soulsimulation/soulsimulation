import type { Hug } from './hug-pose.ts';
import type { Work } from './at-work.ts';
import type { Alongside } from './hanging.ts';
import type { PlayedHands } from './played-hands.ts';
import * as THREE from 'three';
import { FLUTE_FADE, PIANO_FADE, PIANO_STEP, drumHands, pianoHands, pianoLanes, voiceAt, type Accompanist } from './piano-score.ts';
import {gameContact,type RecordedGame} from '../things/recorded-games.ts';
import {rowingStroke} from './rowing-motion.ts';
import {swingAngle} from './play-motion.ts';
import { DRINK_AT, drinkAt } from './at-a-thing.ts';
import { HANGS_BY_HANDS } from './one-hand-gestures.ts';
import {storytellingPose} from './storytelling-pose.ts';
import {WORLD_BEAT} from './clip-library.ts';
import {DRAWS} from '../v2-engine/draws.generated.ts';
import type {ConsumeMove} from './held-entry.ts';
import { OWN_LOOPS, OWN_ONCE, ownDrawing, type OwnPlace } from '../things/own-drawings.ts';
import { drawnPart } from '../start/drawn-part.ts';
// Body activities (ACTIVITIES-v1, Core `mars:pose_v1`) as a cosmetic, random-access renderer layer: hand goals
// relative to each shoulder, whole-body layouts (sitting on the ground, lying on the back), procedural cycles for
// exercise/dance ids, and small hand props. Pure function of (activity, base, prop, seconds, id): canonical
// roots, contacts, seats and hands stay the engine's; engine hand points / grips always win over this layer.

/** #6486: the drawings made of keys (`content/draws/<move>.json` with `keys`), by their activity id (`keys:<move>`, an id
 *  space of its own, so a keyed move never hides an activity drawn below or in humans.ts). */
const KEYED: ReadonlyMap<string, KeyedDrawing & { whole_body: boolean }> = new Map(Object.values(DRAWS).flatMap((d) => d.keys && d.us && d.activity ? [[d.activity, { keys: d.keys, us: d.us, loop: d.loop, whole_body: d.whole_body }]] : []));
const keyedIds = (wholeBody: boolean) => [...KEYED].filter(([, d]) => d.whole_body === wholeBody).map(([id]) => id);
/** #8128: the drawings that name a library clip, by their activity id (`clip:<move>`): clip-library.ts plays the clip,
 *  this layer draws nothing of its own over it. An overlay, so the body keeps its posture (standing, or on its seat). */
export const CLIPPED: ReadonlySet<string> = new Set(Object.values(DRAWS).flatMap((d) => d.clip && d.activity ? [d.activity] : []));
/** Overlay ids drawn on top of their base posture (sit / idle / sit-ground). #10933: a world's own movements are, all of
 *  them: a body makes them where it stands or sits. */
const OVERLAY_POSES: readonly string[] = ['row', 'ride', 'read', 'browse', 'write', 'play-piano', 'play-music', 'paint', 'eat', 'drink', 'cook', 'play-game', 'craft', 'handwork', 'post-letter', 'wave', 'operate', 'use-computer', 'sing', 'listen', 'fish', 'feed', 'garden', 'chalk', 'swing', 'seesaw', 'picnic', 'tell-story', 'bow', 'clap', 'nod', 'shake-head', 'cheer', 'point', 'pick-up', 'put-down', 'hug', 'handshake', 'high-five', 'fist-bump', 'give', 'take', 'shrug', 'look-around', DRINK_AT, 'slump', 'look', 'touch', 'reach'];
export const ACTIVITY_OVERLAYS: ReadonlySet<string> = new Set([...OVERLAY_POSES, ...keyedIds(false), ...CLIPPED, ...OWN_ONCE, ...OWN_LOOPS]);
/** Whole-body ids: the body point stays put and the viewer lays the body out from it along pose.yaw. */
export const LYING: ReadonlySet<string> = new Set(['lie', 'nap', 'situps', 'bench-press', 'hammock', 'stargaze']);
export const FACE_DOWN: ReadonlySet<string> = new Set(['pushups']);
/** Standing procedural cycles (Core may publish these ids; unknown ids simply stand). */
const CYCLE_POSES: readonly string[] = ['dance', 'jumping-jacks', 'jump', 'stretch', 'yoga', 'pull-ups', 'dips', 'lift-weights', 'play-volleyball', 'play-frisbee', 'play-petanque'];
export const CYCLES: ReadonlySet<string> = new Set([...CYCLE_POSES, ...keyedIds(true)]);
/** #6486: the poses written as code below, the ids a drawing file's `pose` may name. */
export const POSE_IDS: ReadonlySet<string> = new Set([...OVERLAY_POSES, ...LYING, ...FACE_DOWN, ...CYCLE_POSES]);
/** Seat height used for sitting on the ground (pelvis on the grass). */
export const GROUND_SEAT = 0.04;
export const PROPS = ['book', 'tome', 'basket', 'brush', 'pen', 'letter', 'cup', 'plate', 'tool', 'cards', 'flower', 'food', 'frisbee', 'boule', 'dumbbell', 'rod', 'bread', 'spoon', 'guitar', 'bass', 'violin', 'viola', 'cello', 'flute', 'drumsticks'] as const;
/** `thing`: a held thing the page has no stand-in for. Not one of PROPS, for it draws nothing: the hands hold the thing itself. */
export type PropKind = (typeof PROPS)[number] | 'thing';
const DEFAULT_PROP: Record<string, PropKind> = { read: 'book', browse: 'book', write: 'pen', paint: 'brush', eat: 'plate', drink: 'cup', cook: 'tool', 'play-game': 'cards', craft: 'tool', 'post-letter': 'letter', fish: 'rod', feed: 'bread', garden: 'tool', picnic: 'food' };

/** The posture an activity sits on, given the engine's baseActivity. */
export function activityBase(activity: string, base?: string): string {
  if (activity === 'sit-ground') return 'sit-ground';
  if (ACTIVITY_OVERLAYS.has(activity)) return base ?? 'idle';
  return activity;
}
/** The prop in the hands: the engine's `human.prop` when it names a known prop, else the activity's default. */
export function propFor(activity: string, prop?: string, instrument?:string): PropKind | null {
  if (prop === 'thing' || prop && (PROPS as readonly string[]).includes(prop)) return prop as PropKind;
  if(activity==='play-music'){
    if(instrument==='drums')return 'drumsticks';
    if(['guitar','bass','violin','viola','cello','flute'].includes(instrument??''))return instrument as PropKind;
  }
  return DEFAULT_PROP[activity] ?? null;
}
/** Extra inputs of a frame: seconds since the activity began (one-shot gestures; undefined = cycle on take time) and
 *  the distance to the partner of a paired gesture (body points; undefined = the contract gap). */
/** Recorded press phases; world µs, not a new action clock. An early cut gets only cosmetic recovery. #8129: a move with a
 *  phase between its contact and its recovery (a slide, a turn, a tug) keeps the hand on the thing and carries it to a
 *  second point by `second`, the end of that phase, then lowers it from there. */
/** #8300: `at`, where the world says the hand touches as contact begins, world metres [x, y, z]: the hand goes there. */
export type FormPress = { hand: 'left' | 'right'; start: number; contact: number; second?: number; end: number; cut?: number; current?: boolean; at?: [number, number, number];
  /** #10973: `at` is where the thing's kind declares the contact, not the record's own touch: the hand goes on from it to the second point (SECOND). */
  declared?: boolean;
  /** #11213: the hand goes along with that point of whoever is in a hanging place, as far as the arm goes. */
  along?: Alongside;
  /** #11060: a creator's own movement: the hand rests on the point until `second`, and there is no press without a point. */
  rests?: boolean;
  /** #11938: from when to when, world µs, the hand has one of the thing's own books in it, on its way out of the thing or back into it. */
  brings?: readonly [number, number] };
export function formPresses(value: unknown): readonly FormPress[] | undefined {
  if (!Array.isArray(value)) return undefined;
  const valid = value.filter((p): p is FormPress => !!p && (p.hand === 'left' || p.hand === 'right') && [p.start,p.contact,p.end,p.cut ?? p.end].every(Number.isFinite) && p.start < p.contact && p.contact < p.end && (p.second === undefined || Number.isFinite(p.second) && p.contact < p.second && p.second < p.end) && (p.cut === undefined || p.cut >= p.start && p.cut <= p.end));
  return valid.length ? valid : undefined;
}
export function pressWeight(p: FormPress, seconds: number): number {
  const t = seconds * 1_000_000;
  if (p.rests && !p.at) return 0;
  if (![t,p.start,p.contact,p.end,p.cut ?? p.end].every(Number.isFinite) || !(p.start < p.contact && p.contact < p.end)) return 0;
  const ease = (x: number) => S(Math.max(0,Math.min(1,x)));
  const off = p.second ?? p.contact;
  const at = (at: number) => at < p.contact ? ease((at-p.start)/(p.contact-p.start)) : at < off ? 1 : 1-ease((at-off)/(p.end-off));
  return p.cut !== undefined && t >= p.cut ? at(p.cut)*(1-ease((t-p.cut)/(p.end-off))) : at(t);
}
/** #10373: a bite of a held thing or a sip from it (the world's `consume` move) as such a press: the hand its record names
 *  goes up with the thing by the first end, has it at the mouth until the second, and is back by the last; where the world
 *  ended the move or its run sooner, it lowers from there. Undefined for a record that names no hand or not one alone. */
export function consumePress(m: ConsumeMove | undefined): FormPress | undefined {
  const hands = (m?.limbs ?? []).filter((l) => l === 'souls:hand-left' || l === 'souls:hand-right');
  if (!m || hands.length !== 1 || m.ends.length < 3) return undefined;
  const cut = Math.min(m.ended?.at ?? Infinity, m.runEnd?.at ?? Infinity), end = m.ends.at(-1)!;
  return { hand: hands[0] === 'souls:hand-left' ? 'left' : 'right', start: m.start, contact: m.ends[0], second: m.ends[1], end, ...(cut < end ? { cut } : {}) };
}
/** #8129: how far the hand has gone from the press's first point to its second, 0 to 1: none before the contact, all of
 *  it at `second`, where it stays while the hand lowers; a cut keeps the share it had reached. 0 for a press with one point. */
export function pressAlong(p: FormPress, seconds: number): number {
  if (p.second === undefined || p.rests) return 0;
  const t = Math.min(seconds * 1_000_000, p.cut ?? Infinity);
  return Number.isFinite(t) ? S(Math.max(0, Math.min(1, (t - p.contact) / (p.second - p.contact)))) : 0;
}

/** Where a hand meets another body, and how: `k` (0–1) of the way to `at` (world metres; absent: this body's own point), its palm `off` it,
 *  its fingers along `fingers`, its palm to `faces` ([forward, outward, up] of this body), the way there bent outward by `round`, m. */
export type Meet = { at?: readonly [number, number, number]; k: number; off: HandGoal; fingers: HandGoal; faces: HandGoal; round?: number; /** which way from the shoulder the elbow is */ elbow?: HandGoal };
export type FrameOpts = { /** #11292: how this body holds the one it hugs (hug-pose.ts). */ hug?: Hug; /** #8127: drawn over a library clip, which keeps the legs and the torso: only the arms. */ overClip?: boolean; groundSeat?: boolean; since?: number; gap?: number;
  /** #8249: a paired gesture's meeting point is on the line between the two bodies at the height between their shoulders:
   *  how far above this body's shoulders that is (half the partner's shoulder height less its own, m), and this body's
   *  shoulder half-width, so a short and a tall Soul's fists meet. Undefined: the frames' standard body. */
  meetUp?: number; shHalf?: number;
  /** #11263: two who greet each other by the world's own times, seconds from the act's start: their hands touch at `contact`, begin to
   *  let go at `leaves` and are back at `end`; `at`: where they meet, world metres. Undefined: the library's times (GREETS). */
  meets?: { contact: number; leaves: number; end: number; at?: readonly [number, number, number]; /** #11938: how high `at` is over the feet, in heights of this body's own shoulders. */ up?: number; /** #12300: those shoulders' height in the frames' standard body's. */ size?: number; /** #12300: a point for each hand, [left, right], world metres. */ each?: readonly [readonly [number, number, number], readonly [number, number, number]] };
instrument?:string;/** #12026 */ playedAt?:PlayedAt;game?:RecordedGame;gameTick?:number;gameDt?:number;actorId?:string;
  /** Entry 36: whom a singer sings along with (her voice and the head/breath motion follow its sung notes), and, after
   *  her singing ended, the seconds since (the hand lets go of the mic and the pose eases out). */
  accompanist?: Accompanist | null; released?: number; priorAge?:number;
  /** #6486: a drawing made of keys, played in place of a pose (a drawing file's `keys`, or the activity's own). */
  keys?: KeyedDrawing };
/** A hand in a key: its goal from the shoulder, a place on the body itself (#11059), or none. */
type KeyHand = readonly [number, number, number] | OwnPlace | null;
/** #6486: one key of a drawing file (`content/draws`): at a thousandth of the move's own length, each hand's goal from
 *  its shoulder in millimetres (as HandGoal; null leaves that arm, or both, to the base posture), the torso lean and
 *  the head pitch in milliradians, the hop in millimetres. */
export type DrawKey = { at_permille: number; hands: readonly [KeyHand, KeyHand] | null; lean_mrad?: number; look_mrad?: number; hop_mm?: number;
  /** #10933: the side lean in milliradians (+ to the right), each foot's way out from the middle, and how far each hand closes. */
  side_mrad?: number; feet_mm?: number; curl_permille?: readonly [number, number] };
/** A drawing made of keys over the move's own length (`us`, its phases); `loop` repeats it for as long as its record runs. */
export type KeyedDrawing = { keys: readonly DrawKey[]; us: number; loop: boolean };
/** #8128: a library clip the rig carries, as a drawing names it: looped or played once (fitted to `fit_us` when given),
 *  standing or on a seat. clip-library.ts plays it as it plays a pick of its own. */
export type DrawnClip = { clip: string; mode: 'loop' | 'once'; fit_us?: number; body: 'stand' | 'seat' };
/** A drawing file as the page reads it (`draws.generated.ts`): a pose of the code below by id, or keys, or a library
 *  clip; or a hand hold. `activity` is the activity id the take plays: the pose's id, `keys:<move>` for keys,
 *  `clip:<move>` for a clip; none for a hold. */
export type Drawing = { activity?: string; pose?: string; keys?: readonly DrawKey[]; us?: number; clip?: DrawnClip; whole_body: boolean; loop: boolean; seated_ok: boolean; pair: boolean; hold: boolean; /** #5064: drawn as the held thing's pieces tossed hand to hand */ toss?: boolean };
const GAP: Record<string, number> = { hug: 0.52, handshake: 0.85, 'high-five': 0.75, 'fist-bump': 0.8, give: 0.9, take: 0.9 };
/** #1977: a rider's hand on a basket's front rim, from the body root: [forward, outward, height above the floor]. */
export const RIDE_RIM_HAND: HandGoal = [0.3, 0.16, 1.04];
/** A thing carried in one hand (the engine's `human.prop` with no activity that poses the hands): that hand at the
 *  engine's carry point (apps/web/src/people/body/model.ts carryHand: 0.28 m ahead, 0.16 m out, 1.0 m up on a 1.75 m
 *  body), as a goal from its shoulder like the frames below: the forearm forward, the elbow bent. */
export const CARRY_HAND: HandGoal = [0.28, -0.03, -0.34];
/** The hand a carried prop is in: a plate in the left (as placeProp puts it), everything else in the right. */
export const carrySide = (kind: PropKind): 'left' | 'right' => (kind === 'plate' ? 'left' : 'right');
/** #8249: an instrument held across the body, its neck in one hand and its body at the other (placeProp). While a
 *  frame poses both hands it spans them, though the world holds it in one: that hand keeps its body. */
const ACROSS = new Set<string>(['guitar', 'bass', 'violin', 'viola', 'cello']);
export const spansHands = (kind: string | null | undefined, hands: readonly (unknown | null)[] | null | undefined): boolean => !!kind && ACROSS.has(kind) && !!hands?.[0] && !!hands?.[1];
/** The prop drawn for a carried `kind` outside the activities that use it: a book is carried closed, read open. */
export const carriedProp = (kind: PropKind, activity: string): PropKind => (kind === 'book' && activity !== 'read' && activity !== 'browse' ? 'tome' : kind);
/** Shoulder height and half width the hand goals below are written for (BODY_MODEL: shoulders at 1.34 m). */
const SH = 1.34, HALF = 0.19;
/** core/piano@1 highest keys: black centre .795 m + half thickness .01 m. */
export const PIANO_KEY_HEIGHT = .805;
/** #12026: the middle of the keys whoever plays has before it, m from its ground point (how far ahead, how high, how far to its right, looked at
 *  square to the keys), how many times its kind's size the thing is, and how far square is to the right of the way the body faces, radians: as the
 *  world says it (takes.ts `playedAt`), else the usual ones, from their bench. */
export type PlayedAt=readonly [number,number,number,number,number,/** #12041: or where each hand goes, where the thing's entry says that */PlayedHands?];
const USUAL:PlayedAt=[.55,.78,0,1,0];
/** Who stands at keys lower than this, m, bends to them: from there down the arms alone are too short. */
const STANDS_TO=.8;
/** Of such keys at their own size: the highest over that middle; how far a palm is short of it; and how far to a side a hand goes, all m. */
const KEYS_OVER=PIANO_KEY_HEIGHT-USUAL[1],PALM_SHORT=.13,KEYS_ASIDE=.6;
/** Ease free piano arms in/out on recorded activity age; explicit engine hand targets still win. */
export { PIANO_FADE };
/** #12041: the hands on a thing whose entry says where they go (played-hands.ts), fetched as somebody plays one. */
let playedFrame:typeof import('./played-hands.ts').playedFrame|undefined,playedAsked:Promise<void>|undefined;
export const playedReady=():Promise<void>=>playedAsked??=drawnPart('Hands on an instrument',()=>import('./played-hands.ts')).then((m)=>{playedFrame=m?.playedFrame;});

/** One hand goal relative to that arm's shoulder: [forward, outward (+ away from the body midline), up] metres. */
export type HandGoal = readonly [number, number, number];
export type OwnShare = Partial<Record<OwnPlace, number>>;
export type ActivityFrame = {
  /** This frame owns a physical contact with another body, rather than merely an aimed look/gesture. */
  pairedContact?: boolean;
  /** [left, right]; null = that arm is left to the base posture (dangling / hand on thigh). */
  handWeights?:[number,number];
  /** Piano contact plane and per-hand lift above it, from the shared audible score. */
  piano?:{height:number;lift:[number,number];weight:number;at:PlayedAt};
  flute?:{weight:number};
  /** #12041: whether the left and the right hand has a stick; and where the neck and the strings of what lies across the body are, m from its ground
   *  point (ahead, to its right, up), and how many times its usual size that is. */
  sticks?:readonly [boolean,boolean];across?:{neck:HandGoal;body:HandGoal;size:number};
  /** #2197: 0–1, how far the right hand has brought the food up to this rig's own mouth (humans.ts places it from the head). */
  mouth?: number;
  /** Where the hands of one at work are about the point the world names (at-work.ts); without a point they are where `hands` has them. */
  work?: Work;
  /** #8364: 0–1, how far the reaching hand is at the point the world names (a take's thing, a put's rest: humans.ts). */
  reach?: number;
  hands: [HandGoal | null, HandGoal | null] | null;
  /** #11059: [left, right]: how much of a hand's goal (of 1) is each place on the body itself, which humans.ts finds on its own
   *  bones; `hands` has the rest. */
  places?: [OwnShare | null, OwnShare | null];
  /** #8653: [left, right]: that hand's goal is only where it rests while the other does the work. When it holds a thing it
   *  keeps it where a carried thing is held instead (humans.ts). */
  rest?: [boolean, boolean];
  /** #11263: [left, right]: a hand that has a goal is on its way to where it meets another's. humans.ts puts it there. */
  meet?: [Meet | null, Meet | null];
  /** #11312: [left, right]: how far that hand is a closed fist, 0–1, over its `curl`. */
  fist?: [number, number];
  /** Feet apart (metres each side) and pelvis lift (metres, a hop) for standing cycles. */
  feetOut: number; hop: number;
  /** Torso lean (rad, + forward) and side lean (rad, + to the right). */
  lean: number; side: number;
  /** Whole-body layout: 'back' = lying face up, 'front' = face down (plank); `raise` lifts the upper body (rad). */
  lying: null | { face: 'back' | 'front'; raise: number; /** on a raised thing the feet stand on the ground beside it, else the legs lie on it */ planted?: true };
  /** Head pitch (rad, + down: looking at a book or the keys). */
  look: number;
  /** Head yaw about the world up axis (rad, + toward the body's left): a pointing Soul looking where it points. */
  lookYaw?: number;
  /** leisure: riding a playground swing (play-motion.ts): its angle now (rad). */
  ride?: { kind: 'swing'; angle: number };
  /** Entry 36: hand goals relative to the body root instead of the shoulder: [forward, outward, height above the floor]
   *  (a hand on a fixed thing at a set height: the mic stand's grip), and each arm's blend weight toward its goal (the
   *  arm eases from the base posture to the goal and back) and how far its fingers close. */
  rootHands?: [HandGoal | null, HandGoal | null]; handW?: [number, number]; curl?: [number, number];
  /** A standing body pitched forward about its feet (rad, 0 upright, π/2 face down): a yoga flow walking out to a plank
   *  and back without a change of posture. The feet stay on their point; hands near the ground lie flat on it. */
  pitch?: number;
};
const S = (x: number) => x * x * (3 - 2 * x);
const tri = (x: number) => 1 - Math.abs(((x % 2) + 2) % 2 - 1); // 0..1..0 over 2
/** Stable per-person phase in [0,1). */
export function idPhase(id: string): number { let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619); return ((h >>> 0) % 10007) / 10007; }

/** Entry 36: where the right hand holds the mic, from the body root: the mic stand's grip (core/mic-stand MIC_GRIP, out
 *  on the boom 0.252 m ahead of the pole, 1.41 m up) seen from the singer's place 0.55 m in front of the pole; the palm
 *  sits a little to the right of, behind and below the handle's axis (the fingers close round it). */
export const MIC_HAND: HandGoal = [0.55 - 0.252 - 0.014, 0.024, 1.402];
const SING_REACH = 1.1;
export const SING_LET_GO = 1.0;
/** One-off gestures whose pose is still out when their move ends (a greeting's bow and point are 1.15 s, their arcs
 *  2.5 s), and the seconds such a gesture takes to come back after it ends (`released`), from where it was at `priorAge`. */
export const RETURNS: ReadonlySet<string> = new Set(['bow', DRINK_AT, 'point', 'handshake', 'high-five', 'fist-bump', 'hug', 'pull-ups', 'dips']);
export const GESTURE_RETURN = 0.5;
/** #11263: the library's times of what two do to each other (content/moves), s: they touch, begin to let go, are back. Used where the
 *  take brings none (an old recording). */
const GREETS: Readonly<Record<string, readonly [number, number, number]>> = { handshake: [0.6, 1.8, 2.3], 'high-five': [0.4, 0.4, 0.8], 'fist-bump': [0.4, 0.4, 0.8], hug: [0.7, 2.2, 2.8] };
/** Where an empty hand hangs, from its shoulder: a greeting's hand sets out from there and comes back to it. */
const HANGS: HandGoal = [0.06, 0.02, -0.6];
export { LOOPED, ONE_HAND_GESTURES } from './one-hand-gestures.ts';
/** The arm the shared rigs' authored Wave clip (people.ts EXTRA_CLIPS) raises: the body's left. */
export const WAVE_CLIP_HAND = 'left';
/** A one-hand frame on the recorded hand: a frame whose right arm alone has a goal, or works while the left one only rests
 *  (`rest`), recorded on the left, has it on the left arm instead (mirrored across the body by that arm's outward sign), with
 *  its weights and curl; the right arm is left to the base posture, or rests. Any other frame, or the right hand, is returned as it is. Pure. */
export function onRecordedHand(f: ActivityFrame | null, hand: 'left' | 'right' | undefined): ActivityFrame | null {
  if (!f || hand !== 'left' || !f.hands || (f.hands[0] && !f.rest?.[0]) || !f.hands[1]) return f;
  const swap = <T>(pair: [T, T]): [T, T] => [pair[1], pair[0]];
  return { ...f, hands: swap(f.hands), ...(f.handW ? { handW: swap(f.handW) } : {}), ...(f.handWeights ? { handWeights: swap(f.handWeights) } : {}), ...(f.rest ? { rest: swap(f.rest) } : {}), ...(f.places ? { places: swap(f.places) } : {}),
    ...(f.curl ? { curl: swap(f.curl) } : {}), ...(f.rootHands ? { rootHands: swap(f.rootHands) } : {}), ...(f.meet ? { meet: swap(f.meet) } : {}), ...(f.fist ? { fist: swap(f.fist) } : {}), ...(f.work ? { work: { ...f.work, off: swap(f.work.off) } } : {}) };
}
/** Singing at a mic stand: the right hand eases onto the mic and holds it there; the left hangs easy and moves a little
 *  with the beat; she sways with the beat (one sway over two beats, eased in), leans a little toward the mic, her head
 *  lifts a touch on each sung note and her chest rises on the in-breath where a phrase ends (the rigs have no jaw). On
 *  `released` (her singing ended) the same frame eases out: the hand lets go and returns to the base posture. */
function singFrame(f: ActivityFrame, seconds: number, opts: FrameOpts): ActivityFrame {
  const since = opts.since ?? 9, k = opts.released === undefined ? S(Math.min(1, since / SING_REACH)) : 1 - S(Math.min(1, opts.released / SING_LET_GO));
  const swayK = opts.released === undefined ? S(Math.min(1, Math.max(0, since - 0.4) / 1.6)) : k, beat = (2 * Math.PI * seconds) / (4 * PIANO_STEP);
  const { open, breath } = voiceAt(opts.accompanist ?? null, seconds), sing = open * swayK;
  f.hands = [[0.06 + 0.012 * Math.cos(beat), 0.07, -0.56 + 0.01 * Math.sin(beat)], [0.06, 0.08, -0.56]];
  f.rootHands = [null, MIC_HAND]; f.handW = [k, k]; f.curl = [0.45 * k, 0.74 * k];
  f.side = 0.045 * swayK * Math.cos(beat);
  f.lean = (0.05 - 0.035 * breath) * k;
  f.look = (0.1 - 0.05 * sing - 0.03 * breath) * k;
  return f;
}

export function gameArmBlend(g:RecordedGame,tick:number,dt:number):number{const unit=(v:number)=>S(Math.max(0,Math.min(1,v)));return g.releaseTick===undefined?unit((tick-(g.joinedAt??g.since??tick))*dt/1.2):(g.releaseFrom??1)*(1-unit((tick-g.releaseTick)*dt/1.2));}

/** Where a hand is when both keys around a moment name a place on the body, for a body that has no such bone (mm). */
const AHEAD = [200, 0, 0] as const;
/** #6486: a drawing's keys at `since` seconds into its move: each value eased from one key to the next; before the first
 *  key it holds the first, after the last the last, unless it loops (the last eases back into the first). */
function keyed(f: ActivityFrame, d: KeyedDrawing, since: number): ActivityFrame {
  const ks = d.keys, len = d.us / 1e6, x = len > 0 ? since / len : 1, at = 1000 * (d.loop ? x - Math.floor(x) : Math.max(0, Math.min(1, x)));
  let a = ks[ks.length - 1], b = a, k = 0;
  const i = ks.findIndex((key) => key.at_permille > at);
  if (i === 0 && !d.loop) a = b = ks[0];
  else if (i > 0) { a = ks[i - 1]; b = ks[i]; k = S((at - a.at_permille) / (b.at_permille - a.at_permille)); }
  else if (d.loop && ks.length > 1) { b = ks[0]; const span = b.at_permille + 1000 - a.at_permille, from = at >= a.at_permille ? at - a.at_permille : at + 1000 - a.at_permille; k = span > 0 ? S(from / span) : 0; }
  const mix = (p = 0, q = 0) => p + (q - p) * k;
  const places: [OwnShare | null, OwnShare | null] = [null, null];
  const hand = (h: 0 | 1): HandGoal | null => {
    const p = a.hands?.[h], q = b.hands?.[h];
    if (!p || !q) return null;
    // #11059: a place on the body itself has a share and no numbers: between it and a key with numbers `hands` has those
    for (const [w, s] of [[p, 1 - k], [q, k]] as const) if (typeof w === 'string') { const l = places[h] ??= {}; l[w] = (l[w] ?? 0) + s; }
    const n = typeof p !== 'string' ? p : typeof q !== 'string' ? q : AHEAD, m = typeof q !== 'string' ? q : n;
    return [mix(n[0], m[0]) / 1000, mix(n[1], m[1]) / 1000, mix(n[2], m[2]) / 1000];
  };
  f.hands = a.hands && b.hands ? [hand(0), hand(1)] : null;
  if (places[0] || places[1]) f.places = places;
  f.lean = mix(a.lean_mrad, b.lean_mrad) / 1000; f.look = mix(a.look_mrad, b.look_mrad) / 1000; f.hop = mix(a.hop_mm, b.hop_mm) / 1000;
  f.side = mix(a.side_mrad, b.side_mrad) / 1000; f.feetOut = mix(a.feet_mm, b.feet_mm) / 1000;
  if (ks.some((key) => key.curl_permille)) f.curl = [0, 1].map((h) => mix(a.curl_permille?.[h], b.curl_permille?.[h]) / 1000) as [number, number];
  return f;
}

/** #8127: how much faster a member of an activity does a rhythmic pose than a body alone, so that its cycle is a whole
 *  number of the world's beats (0.5 s): a dance's 4, a jumping jack's 2, a jump's 4, a clap's 1. */
const ON_BEAT: Readonly<Record<string, number>> = { dance: 1 / 0.95, 'jumping-jacks': 1 / 1.15, jump: 1 / 0.9, clap: 2 / 2.2 };
/** #8127: the styles dancers on one beat are spread over, by body: 0 the dance clip's own arms, 1 arms high, 2 arms low. */
export const danceStyle = (id: string): 0 | 1 | 2 => Math.floor(idPhase(id) * 3) as 0 | 1 | 2;

/** `id`: whose phase the pose has; WORLD_BEAT for a member of an activity (`opts.actorId` is then the body). */
export function activityFrame(activity: string, base: string, seconds: number, id: string, opts: FrameOpts = {}): ActivityFrame | null {
  const f = frameOf(activity, base, seconds, id, opts);
  return f && (opts.groundSeat || base === 'sit-ground') ? overTheKnees(f, activity) : f;
}
/** #11314: acts whose hands have a place of their own on the ground (eat, read), or are at a thing or a place in the world: left as they are. */
const HANDS_PLACED: ReadonlySet<string> = new Set(['eat', 'read', 'reach', 'touch', 'pick-up', 'put-down', 'point', 'operate', 'post-letter', 'use-computer', 'play-piano', 'row', 'ride', 'swing', 'seesaw']);
/** #11314: the goals below are written for a body that stands or has a chair. On the ground its knees are up before it, a little lower than
 *  its shoulders: the lower a goal, the nearer to the chest and the midline it is held, and never lower than the knees. An arm that only
 *  hangs has its hand on the knee, where sitting has it. */
function overTheKnees(f: ActivityFrame, activity: string): ActivityFrame {
  if (!f.hands || f.pairedContact || f.rootHands || HANDS_PLACED.has(activity)) return f;
  const handW: [number, number] = [f.handW?.[0] ?? 1, f.handW?.[1] ?? 1];
  const hands = f.hands.map((g, i) => { if (!g) return null;
    const [ahead, out, up] = g, low = S(Math.max(0, Math.min(1, (0.3 - up) / 0.2)));
    handW[i] *= S(Math.min(1, Math.hypot(ahead - 0.05, out - 0.02, Math.max(0, up + 0.6)) / 0.3));
    return [Math.min(ahead, 0.14) + Math.max(0, ahead - 0.14) * (1 - 0.6 * low), Math.min(out, out + (-0.1 + 0.25 * (out + 0.1) - out) * low), up < 0.12 ? 0.12 - 0.16 * (1 - Math.exp((up - 0.12) / 0.16)) : up] as const;
  }) as unknown as ActivityFrame['hands'];
  return { ...f, lean: Math.min(f.lean, 0.2), feetOut: 0, hands, ...(f.handW || handW[0] < 1 || handW[1] < 1 ? { handW } : {}) };
}
/** One who let go falls, m/s² halved. */
const FALL = 9.81 / 2;
/** #12300: pull-ups at a bar where the world says it is, `up` of this body's shoulder heights over its feet, its shoulders `half` a width from the
 *  middle. By the move's contact both hands are on it and the body hangs; whole repetitions, each until its chin is at the bar, until the world
 *  has it let go; then down. Reckoned on the frames' standard body; `size`: how large this one is. */
const HANG = 0.39, PULLED = 0.01, BEFORE = 0.2, A_PULL = 2.7;
function pullUps(f: ActivityFrame, since: number, m: { contact: number; leaves: number; end: number }, up: number, half: number, size = 1): ActivityFrame {
  const unit = (v: number) => Math.max(0, Math.min(1, v)), over = (up - 1) * SH, hang = Math.max(0, over - HANG * SH), top = Math.max(hang, over - PULLED * SH), lasts = m.leaves - m.contact;
  const into = unit(since / Math.max(1e-6, m.contact)), off = unit((since - m.leaves) / Math.max(1e-6, m.end - m.leaves)), sets = Math.max(1, Math.round(lasts / A_PULL));
  const pull = since > m.contact && since < m.leaves ? (1 - Math.cos(2 * Math.PI * sets * (since - m.contact) / lasts)) / 2 : 0;
  // (the arms go up, it jumps the last of the way, and drops as it lets go)
  const reached = S(into) * (1 - S(off)), free = 1 - S(unit(off / 0.5));
  f.hop = (hang + (top - hang) * pull) * S(unit((into - 0.4) / 0.6)) * (1 - unit(off / 0.6) ** 2);
  const grip: HandGoal = [BEFORE, 0.07, over - f.hop], hand = HANGS.map((v, i) => v + (grip[i] - v) * reached) as unknown as HandGoal, on: HandGoal = [0, half + 0.07, 0], k = S(unit((into - 0.3) / 0.7)) * free;
  f.hands = [hand, hand]; f.work = { off: [on, on], k }; f.curl = [k, k]; f.look = -0.15 * reached * (1 - pull); f.hop *= size;
  return f;
}
/** #12300: dips between two bars, a point of each for its own hand. The hands go onto them and the body pushes itself up by the move's contact; whole
 *  repetitions, the arms straight and bent; then it lowers itself and lets go. */
const STRAIGHT = 0.5, BENT = 0.25, CLEAR = 0.05, A_DIP = 2.5;
function dips(f: ActivityFrame, since: number, m: { contact: number; leaves: number; end: number }, up: number, each: readonly [Meet['at'], Meet['at']], size = 1): ActivityFrame {
  const unit = (v: number) => Math.max(0, Math.min(1, v)), over = (up - 1) * SH, top = Math.max(CLEAR, over + STRAIGHT), low = Math.min(top, Math.max(CLEAR, over + BENT)), lasts = m.leaves - m.contact;
  const into = unit(since / Math.max(1e-6, m.contact)), off = unit((since - m.leaves) / Math.max(1e-6, m.end - m.leaves)), sets = Math.max(1, Math.round(lasts / A_DIP));
  const bent = since > m.contact && since < m.leaves ? (1 - Math.cos(2 * Math.PI * sets * (since - m.contact) / lasts)) / 2 : 0;
  const raised = S(unit(into / 0.5)) * (1 - S(unit((off - 0.6) / 0.4))), k = S(unit((into - 0.15) / 0.35)) * (1 - S(unit((off - 0.5) / 0.35)));
  f.hop = (top - (top - low) * bent) * S(unit((into - 0.5) / 0.5)) * (1 - S(unit(off / 0.5)));
  // (from over the bars, not from under them)
  const above: HandGoal = [0.1, 0, over - f.hop + 0.08], hand = HANGS.map((v, i) => v + (above[i] - v) * raised) as unknown as HandGoal;
  const on = (at: Meet['at']): Meet => ({ at, k, off: [0, 0, 0], fingers: [0.3, 1, -0.2], faces: [0, -0.2, -1], elbow: [-1, 0.25, 0] });
  f.hands = [hand, hand]; f.meet = [on(each[0]), on(each[1])]; f.curl = [0.8 * k, 0.8 * k]; f.lean = 0.16 * bent * k; f.hop *= size;
  return f;
}
function frameOf(activity: string, base: string, seconds: number, id: string, opts: FrameOpts): ActivityFrame | null {
  const inStep = id === WORLD_BEAT, ph = inStep ? 0 : idPhase(id), t = inStep ? seconds * (ON_BEAT[activity] ?? 1) : seconds + ph * 7, seated = base === 'sit' || base === 'sit-ground';
  const gap = Math.max(0.3, Math.min(1.6, opts.gap ?? GAP[activity] ?? 0.9)), mid = gap / 2;
  const MEET = opts.meetUp ?? 0, MH = opts.shHalf ?? HALF;
  const since = opts.since ?? ((seconds + ph * 7) % 5), env = (a: number, b: number) => S(Math.max(0, Math.min(1, since / a))) * (1 - S(Math.min(1, Math.max(0, since - b) / 0.5)));
  const f: ActivityFrame = { hands: null, feetOut: 0, hop: 0, lean: 0, side: 0, lying: null, look: 0 };
  if (opts.released !== undefined && RETURNS.has(activity)) {
    const out = activityFrame(activity, base, seconds, id, { ...opts, released: undefined, since: opts.priorAge });
    if (!out) return out;
    const w = 1 - S(Math.min(1, opts.released / GESTURE_RETURN));
    out.lean *= w; out.look *= w; out.side *= w; out.hop = HANGS_BY_HANDS.has(activity) ? Math.max(0, out.hop - FALL * opts.released ** 2) : out.hop * w; out.handW = [w * (out.handW?.[0] ?? 1), w * (out.handW?.[1] ?? 1)];
    // #11382: a hand cut off where it met another's goes back the way it came, as when they let go, and only then is the arm its own again:
    // faded from out there by its joints, the arm of one who sits swung round the other way, 60 cm in one picture
    out.meet?.forEach((m, i) => { if (m?.k) { out.handW![i] *= Math.min(1 / w, 2); out.meet![i] = { ...m, k: m.k * w }; } });
    return out;
  }
  const met = opts.meets ? [opts.meets.contact, opts.meets.leaves, opts.meets.end] as const : GREETS[activity] ?? [0, 0, 0];
  const greets = () => since <= met[0] ? S(Math.max(0, since / Math.max(1e-6, met[0]))) : 1 - S(Math.max(0, Math.min(1, (since - met[1]) / Math.max(1e-6, met[2] - met[1]))));
  const paired = (k: number, to: HandGoal, held: Omit<Meet, 'at' | 'k'>) => { f.pairedContact = true; const at = opts.meets?.at;
    f.hands = [null, at ? HANGS : [0, 1, 2].map((i) => HANGS[i] + (to[i] - HANGS[i]) * k) as unknown as HandGoal]; if (at) f.meet = [null, { at, k, ...held }];
    // it leaves the arm as it was found over the first half of the way: hanging or on a thigh
    f.handW = [1, S(Math.max(0, Math.min(1, since / Math.max(1e-6, met[0] / 2))))]; };
  const own = ownDrawing(activity), keys = opts.keys ?? KEYED.get(activity) ?? (own?.keys ? { keys: own.keys, us: own.us, loop: own.loop } : undefined);
  if (keys) return keyed(f, keys, since);
  if (own || CLIPPED.has(activity)) return f;
  const down = seated ? -0.36 : -0.34;
  if(opts.playedAt?.[5]&&(activity==='play-music'||activity==='play-piano')){if(playedFrame)return playedFrame(f,opts.playedAt[5],opts.playedAt[3],{seated,seconds,t,id:opts.actorId??id,since:opts.since,released:opts.released,priorAge:opts.priorAge});void playedReady();opts={...opts,playedAt:undefined};}
  if(opts.game&&['play-frisbee','play-petanque','play-volleyball'].includes(activity)){
    const g=opts.game,shownTick=opts.gameTick??0,tick=g.releaseFrameTick??shownTick,dt=opts.gameDt??.05;
    f.feetOut=g.flightPolicy==='clear-v1'?.12*gameArmBlend(g,shownTick,dt):.12;
    if(g.flightPolicy==='clear-v1'&&g.kind==='frisbee'&&g.throwTick!==undefined&&g.landTick!==undefined&&(!g.waiting||g.releaseTick!==undefined)){
      const unit=(v:number)=>S(Math.max(0,Math.min(1,v))),blend=gameArmBlend(g,shownTick,dt),{forward,height}=gameContact(g.kind),goal=(f:number):HandGoal=>[f,-HALF,height-SH];
      f.feetOut=.12*blend;f.handWeights=[0,0];
      if(opts.actorId===g.from){const k=unit(1+(tick-g.throwTick)*dt/.7),after=unit((tick-g.throwTick)*dt/.65),start=g.turn===0?unit((tick-(g.joinedAt??g.since??tick))*dt/.5):1;f.hands=[null,goal(.12+(forward-.12)*k)];f.handWeights=[0,blend*start*(1-after)];}
      else if(opts.actorId===g.to){const anticipation=unit(1-(g.landTick-tick)*dt/1.4),settle=unit((tick-g.landTick)*dt/.5);f.hands=[goal(.12+(forward-.12)*anticipation),goal(.12+(forward-.12)*anticipation-(forward-.12)*settle)];f.handWeights=[blend*anticipation*(1-settle),blend*anticipation];}
      return f;
    }
    if(g.waiting||g.throwTick===undefined||g.landTick===undefined)return f;
    if(opts.actorId===g.from){
      const windup=g.kind==='petanque' ? 1.6 : g.kind==='frisbee' ? .7 : .4;
      const k=S(Math.max(0,Math.min(1,1+(tick-g.throwTick)*dt/windup)));
      const after=Math.max(0,Math.min(1,(tick-g.throwTick)*dt/.6));
      const {forward,height}=gameContact(g.kind);
      f.hands=[null,[.12+(forward-.12)*k,-HALF,height-SH-.1*(1-k)]];f.lean=g.kind==='petanque' ? .12*(1-after) : 0;
      if(g.kind==='volleyball')f.hands=[[forward,-HALF,height-SH],[forward,-HALF,height-SH]];
      if(after>=1)f.hands=null;
    }else if(opts.actorId===g.to){
      const anticipation=1-Math.max(0,Math.min(1,(g.landTick-tick)*dt/1.4));
      const {forward,height}=gameContact(g.kind);
      f.hands=[[.12+(forward-.12)*anticipation,-HALF,height-SH],[.12+(forward-.12)*anticipation,-HALF,height-SH]];
    }
    return f;
  }
  switch (activity) {
    // standing in a balloon basket (carrier 'ride'): both hands on the rim in front, a slow lean and look over the side.
    // #1977: the hands rest at the rim's own height above the floor and inside its front wall, whatever the body's size (goals
    // from the body root, not the shoulder: shoulder-relative hands sat below the rim and 0.1 m through the wall). Riders stand
    // 0.45 m in from the front wall turned 0.35 rad (carrier/1 seats; core/balloon's wall is 0.65 m out, its rim 0.98–1.06 m
    // up), so 0.3 m forward and 0.16 m out reach at most 0.64 m: on the rim's inner edge, never past the wall.
    case 'ride': { const sway = Math.sin(t * 0.21);
      f.hands = [[0.36, 0.06, -0.38], [0.36, 0.06, -0.38]]; f.rootHands = [RIDE_RIM_HAND, RIDE_RIM_HAND];
      f.lean = 0.08 + 0.03 * sway; f.side = 0.03 * sway; f.look = 0.18 + 0.06 * Math.sin(t * 0.13); return f; }
    case 'row': { const {pull,lift}=rowingStroke(seconds);f.hands=[[.3+.16*pull,.06,-.3+.06*lift],[.3+.16*pull,.06,-.3+.06*lift]];f.lean=.06+.12*pull;f.look=.12;return f; }
    // leisure: cast and wait, with now and then a small lift of the rod; toss bread by the handful; work the soil with a trowel
    case 'fish': { const cyc = t % 14, cast = cyc < 1.6 ? S(cyc / 1.6) : 0, bite = Math.max(0, Math.sin(t * 0.43) - 0.93) * 9;
      f.hands = [[0.3, -0.12, -0.12 + 0.06 * bite], [0.34 + 0.22 * cast, 0.1, -0.02 + 0.26 * cast - 0.16 * bite]]; f.lean = 0.08 + 0.1 * cast; f.look = 0.2; return f; }
    case 'feed': { const k = (t * 0.55) % 1, scoop = k < 0.4 ? S(k / 0.4) : 0, toss = k >= 0.4 && k < 0.7 ? S((k - 0.4) / 0.3) : 0, rest = k >= 0.7 ? S((k - 0.7) / 0.3) : 0;
      f.hands = [[0.28, -0.12, -0.3 + 0.1 * scoop], [0.3 - 0.1 * scoop + 0.34 * toss - 0.2 * rest, 0.04 + 0.12 * toss, -0.38 + 0.26 * scoop + 0.1 * toss - 0.2 * rest]]; f.lean = 0.12 + 0.12 * toss; f.look = 0.3; return f; }
    // #430: stooped low over the pavement in front, the chalk hand drawing small loops near the ground, the other on a knee
    case 'chalk': { const a = t * 2.4, k = tri(t * 0.17);
      f.hands = [[0.2, -0.16, -0.62], [0.5 + 0.07 * Math.cos(a) + 0.05 * k, 0.04 + 0.07 * Math.sin(a), -1.08]]; f.lean = 0.88; f.feetOut = 0.17; f.look = 0.55; return f; }
    case 'garden': { const dig = Math.sin(t * 3.2), k = tri(t * 0.2);
      f.hands = [[0.42, -0.06, -0.62 + 0.02 * k], [0.46 + 0.08 * dig, 0.05, -0.64 + 0.06 * Math.abs(dig)]]; f.lean = 0.62 + 0.06 * dig; f.feetOut = 0.17; f.look = 0.2; return f; }
    // leisure: holding the swing's chains at shoulder height, leaning back as it goes forward; the see-saw's handle in
    // front; a picnic is eating sat low on the blanket; lying in a hammock
    // with the head propped, or flat on the grass, looking up
    // cycling (engine gait 'cycle'): hands on the bars, leaning forward a little; humans.ts puts the feet on the pedals
    case 'cycle': f.hands = [[0.34, 0.06, -0.36], [0.34, 0.06, -0.36]]; f.lean = 0.32; f.look = -0.12; return f;
    case 'tell-story': return Object.assign(f, storytellingPose(t));
    case 'swing': { const angle = swingAngle(t), v = Math.cos((t * 2 * Math.PI) / 2.7);
      f.hands = [[0.02, 0.03, 0.14], [0.02, 0.03, 0.14]]; f.lean = -0.1 * v; f.look = -0.05 - 0.08 * v; f.ride = { kind: 'swing', angle }; return f; }
    // #8444: the see-saw's own motion is the world's (its plank follows the kind's `low_end`); this pose only holds the handle
    case 'seesaw': f.hands = [[0.26, -0.1, -0.3], [0.26, -0.1, -0.3]]; f.lean = 0.08; f.look = -0.05; return f;
    case 'picnic': { const k = S(Math.max(0, Math.sin(t * 0.7)));
      f.hands = [[0.3, -0.1, down - 0.04], [0.32 - 0.14 * k, -0.08 - 0.08 * k, down + 0.48 * k]]; f.look = 0.25 * (1 - k); return f; }
    case 'hammock': f.lying = { face: 'back', raise: 0.22 }; f.hands = [[0.28, -0.1, 0.04], [0.3, -0.06, 0.04]]; f.look = 0.1; return f;
    case 'stargaze': f.lying = { face: 'back', raise: 0 }; f.hands = [[0.42, 0.1, -0.3], [0.42, 0.1, -0.3]]; f.look = -0.2; return f;
    case 'read': { const turn = Math.max(0, Math.sin(t * 0.21) - 0.96) * 6; // now and then a page turns
      // The open pages extend below the palms. Lift seated hands together so the whole book clears the lap,
      // including the shorter woman's shoulders; its prop still follows the actual palms after reach-honest IK.
      const bookUp = down + (opts.groundSeat || base === 'sit-ground' ? 0.46 : seated ? 0.26 : 0.04);
      f.hands = [[0.33, -0.13, bookUp], [0.33 + 0.04 * turn, -0.13 + 0.1 * turn, bookUp + 0.03 * turn]]; f.look = 0.38; f.lean = seated ? 0.06 : 0.03; return f; }
    case 'browse': { const k = S(tri(t * 0.45));
      f.hands = [null, [0.42 + 0.06 * k, 0.04, -0.02 - 0.2 * k]]; f.look = 0.1; return f; }
    case 'write': { const s = Math.sin(t * 7) * 0.02, r = tri(t * 0.25) * 0.08;
      f.hands = [[0.36, -0.16, -0.44], [0.4 + s, -0.05 + r, -0.42]]; f.lean = 0.16; f.look = 0.45; return f; }
    // Entry 14: the hands strike the keys at the score's own onsets (the same notes the visitor hears), moving along the
    // keys with pitch; between notes they lift a little. Clocked by world seconds, not the per-person phase.
    case 'play-piano': { const [l, r] = pianoHands(opts.actorId ?? id, seconds);
      // Standing where the world says no place for the hands: about the shoulders.
      if(!seated&&!opts.playedAt){f.hands=[[.42,-.02+l.along,-.36+.028*(1-l.press)],[.42,-.02-r.along,-.36+.028*(1-r.press)]];f.lean=.1;f.look=.3;return f;}
      const lift:[number,number]=[.028*(1-l.press),.028*(1-r.press)],[laneL,laneR]=pianoLanes(opts.actorId??id,seconds);
      const at=opts.playedAt??USUAL,height=at[1]+KEYS_OVER*at[3],on=(x:number)=>Math.max(at[2]-KEYS_ASIDE*at[3],Math.min(at[2]+KEYS_ASIDE*at[3],x)),palm=at[0]-PALM_SHORT,c=Math.cos(at[4]),n=Math.sin(at[4]);
      f.hands = [[palm,0,0],[palm,0,0]];const hand=(x:number,side:number):HandGoal=>[palm*c-x*n,side*(palm*n+x*c),height+.04];f.rootHands=[hand(on(-.17-laneL),-1),hand(on(.17-laneR),1)];
      f.curl=[0,0];const age=opts.released??opts.since??PIANO_FADE,k=Math.max(0,Math.min(1,age/PIANO_FADE));
      f.piano={height,at,lift,weight:opts.released===undefined?S(k):S(Math.max(0,Math.min(1,(opts.priorAge??PIANO_FADE)/PIANO_FADE)))*(1-S(k))};f.lean=seated?.1:.1+Math.max(0,Math.min(.6,5*(STANDS_TO-at[1])));f.look=.3;return f; }
    case 'play-music': { const s = Math.sin(t * 6) * 0.06;
      // Entry 26: the sticks meet the drums at the drum part's own hits (the sound the visitor hears), lifting between them
      if(opts.instrument==='drums'){const [l,r]=drumHands(opts.actorId ?? id,seconds);f.hands=[[.38,.05,-.26+l.lift*.16],[.38+r.reach*.06,.05+r.reach*.1,-.26+r.lift*.16+r.reach*.04]];f.look=.18;}
      else if(opts.instrument==='keyboard'||opts.instrument==='piano')return activityFrame('play-piano',base,seconds,id,opts);
      // #11931: the violin lies from under the chin out to the left hand, and the right hand draws the bow across it (placeProp)
      else if(['violin','viola'].includes(opts.instrument??'')){f.hands=[[.36,.19,.01],[.42+s*1.6,-.15+s*1.3,.11]];f.look=.14;}
      else if(opts.instrument==='cello'){f.hands=[[.3,-.02,-.14],[.38,.12+s*2,-.4]];f.look=.2;}
      else if(opts.instrument==='flute'){
        const k=S(Math.max(0,Math.min(1,(opts.released??opts.since??FLUTE_FADE)/FLUTE_FADE))),weight=opts.released===undefined?k:S(Math.max(0,Math.min(1,(opts.priorAge??FLUTE_FADE)/FLUTE_FADE)))*(1-k);
        f.flute={weight};f.hands=[[.18,0,.15],[.18,.2,.15]];f.handWeights=[weight,weight];f.curl=[.35+.08*Math.sin(seconds*6),.4+.08*Math.cos(seconds*6)];f.look=0;
      }
      else {f.hands=[[.3,-.02,-.18],[.22,-.16,-.36+s]];f.look=.2;}return f; }
    case 'paint': { const k = tri(t * 0.7), s = Math.sin(t * 3.1) * 0.06;
      f.hands = [[0.22, 0.06, -0.42], [0.5, 0.06 + s, -0.08 + 0.12 * k]]; f.look = 0.05; return f; }
    // #2197: seated, the hands rest above the lap (over the thighs, not in them) and the right hand lifts the food to the mouth
    // #10373: it goes to its place first, then to the mouth: a hand that comes from a reach is not flung there
    case 'eat': { const k = S(Math.max(0, Math.sin(t * 0.9))) * S(Math.min(1, opts.since ?? 1)), ground = opts.groundSeat || base === 'sit-ground', lap = ground ? 0.4 : seated ? 0.3 : 0, fwd = ground ? -0.14 : 0;
      f.hands = [[0.3 + fwd, -0.1, down - 0.08 + lap], [0.32 + fwd * (1 - k) - 0.14 * k, -0.08 - 0.08 * k, down - 0.04 + lap * (1 - k) + 0.48 * k]]; f.mouth = k; f.rest = [true, false]; f.look = 0.3 * (1 - k); return f; }
    case 'drink': { const k = S(Math.max(0, Math.sin(t * 0.6) * 1.3 - 0.3));
      f.hands = [null, [0.3 - 0.13 * k, -0.06 - 0.1 * k, down + 0.06 + 0.42 * k]]; f.look = -0.15 * k; return f; }
    case 'cook': { const a = t * 2.4;
      f.hands = [[0.42, -0.06, -0.4], [0.44 + Math.cos(a) * 0.06, -0.02 + Math.sin(a) * 0.06, -0.36]]; f.lean = 0.12; f.look = 0.4; return f; }
    case 'play-game': { const k = Math.max(0, Math.sin(t * 0.5) - 0.8) * 5;
      f.hands = [[0.3, -0.1, down + 0.02], [0.3 + 0.12 * k, -0.08, down + 0.02 - 0.06 * k]]; f.look = 0.35; return f; }
    case 'craft': { const s = Math.abs(Math.sin(t * 3)) * 0.08;
      f.hands = [[0.44, -0.08, -0.44], [0.46, 0.02, -0.36 + s]]; f.lean = 0.18; f.look = 0.45; return f; }
    // work that goes on for a while: one hand makes small strokes where the world has the work, its palm a hand's breadth short of it,
    // so that the fingers are there and not in it; the other lies by the work
    case 'handwork': { const s = 0.5 - 0.5 * Math.cos(t * 5), far = Math.sin(t * 0.7) * 0.05;
      f.hands = [[0.42, -0.08, -0.42], [0.44, 0.02 + far, -0.38 + 0.07 * s]]; f.work = { off: [null, [-0.1, far, 0.05 + 0.07 * s]], k: 1 }; f.rest = [true, false]; f.lean = 0.16; f.look = 0.4; return f; }
    case 'post-letter': { const k = S(tri(t * 0.5));
      f.hands = [null, [0.32 + 0.2 * k, 0.02, -0.25 + 0.05 * k]]; f.look = 0.1; return f; }
    case 'use-computer': { const ty = Math.sin(t * 11) * 0.012, mouse = S(Math.max(0, Math.sin(t * 0.37) - 0.55) * 2.2);
      f.hands = [[0.4, -0.12, -0.42 + ty], [0.4 - 0.02 * mouse, -0.1 + 0.2 * mouse, -0.42 - ty]]; f.lean = 0.07; f.look = 0.12; return f; }
    case 'sing': return singFrame(f, seconds, opts);
    case 'listen': { const nod = Math.max(0, Math.sin(t * 0.5) - 0.9) * 4;
      f.hands = [[0.24, -0.1, down + 0.02], [0.26, -0.08, down + 0.02]]; f.look = 0.05 + 0.15 * nod; return f; }
    // together/1 paired gestures: the meeting points are on the line between the two bodies (mid = half the gap)
    // #11263: what two do to each other goes by the world's times: out to where they meet until it has them touch, there until it lets
    // them go, back by its end. The way there is one for all; an act says only how the hand is held.
    case 'handshake': { const k = greets(), shake = Math.sin(Math.max(0, since - met[0]) * 9) * 0.035 * k;
      paired(k, [mid, -MH, 1.0 - SH + MEET + shake], { off: [0, 0.015, shake], fingers: [1, -0.3, 0.15], faces: [0, -1, 0] }); f.curl = [0, 0.65 * k]; f.lean = 0.05 * k; f.look = 0.12 * k; return f; }
    case 'high-five': { const k = greets();
      paired(k, [mid - 0.015, -MH, 1.7 - SH + MEET], { off: [-0.015, 0, 0], fingers: [0.1, 0, 1], faces: [1, 0, 0], ...(seated ? { elbow: [0.5, 0.35, -1] } : {}) }); f.curl = [0, 0]; f.look = -0.15 * k; return f; }
    case 'fist-bump': { const k = greets(); // #8129: the knuckles meet, the thumbs up: the wrists stay unturned
      paired(k, [mid - 0.085, -MH, 1.15 - SH + MEET], { off: [-0.085, 0, 0], fingers: [1, 0, 0], faces: [0, -1, 0] }); f.curl = [0.6, 0]; f.fist = [0, S(Math.min(1, k / 0.6))]; f.lean = 0.04 * k; f.look = 0.1 * k; return f; }
    case 'hug': { f.pairedContact = true; const k = greets(), sway = Math.sin(since * 1.6) * 0.05 * k, how = opts.hug;
      // #11292: each bends to the other until they touch, and holds them where their back is
      if (how) { const on = (h: Hug['hands'][number], s: -1 | 1): Meet => ({ k, off: [h.at[0], s * h.at[1], h.at[2]], fingers: [h.fingers[0], s * h.fingers[1], h.fingers[2]], faces: [h.faces[0], s * h.faces[1], h.faces[2]], elbow: [h.elbow[0], s * h.elbow[1], h.elbow[2]], round: 0.24 });
        f.hands = [HANGS, HANGS]; f.meet = [on(how.hands[0], -1), on(how.hands[1], 1)]; const out = S(Math.max(0, Math.min(1, since / Math.max(1e-6, met[0] / 2)))); f.handW = [out, out]; f.curl = [0.15 * k, 0.15 * k];
        f.lean = how.lean * k; f.side = how.side * k; f.look = -0.4 * how.lean * k; return f; }
      // both arms around the other's upper back: one over the shoulder, one under the arm; a little forward lean and sway
      // the hands reach past the partner's flanks to the middle of their back (gap + a torso's depth ahead)
      f.hands = [[0.08 + (mid * 2 + 0.02 - 0.08) * k, 0.1 - (HALF + 0.02) * k, -0.55 + (-0.1 + 0.55) * k], [0.08 + (mid * 2 - 0.04 - 0.08) * k, 0.1 - (HALF + 0.05) * k, -0.55 + (-0.36 + 0.55) * k]];
      f.lean = 0.1 * k; f.side = sway; f.look = -0.05 * k; return f; }
    case 'give': case 'take': { f.pairedContact = true; const k = env(0.7, 2.0), right = activity === 'give' ? 0.06 : -0.06;
      f.hands = [null, [0.1 + (mid - 0.1) * k, 0.04 - (MH + right) * k, -0.6 + (1.05 - SH + MEET + 0.6) * k]]; f.look = 0.3 * k; return f; }
    case 'clap': { const c = Math.abs(Math.sin(t * Math.PI * 2.2)), k = S(Math.min(1, since / 0.4));
      f.hands = [[0.32 * k + 0.02, (-HALF + 0.02 + 0.07 * c) * k + 0.08 * (1 - k), -0.18 * k - 0.5 * (1 - k)], [0.32 * k + 0.02, (-HALF + 0.02 + 0.07 * c) * k + 0.08 * (1 - k), -0.2 * k - 0.5 * (1 - k)]];
      f.look = 0.05; return f; }
    case DRINK_AT: return drinkAt(f, since, opts.meets);
    case 'bow': { const k = Math.sin(Math.PI * Math.min(1, since / 2.5));
      f.lean = 0.55 * S(k); f.look = 0.2 * k; f.hands = [[0.05, 0.02, -0.6], [0.05, 0.02, -0.6]]; return f; }
    case 'point': { const k = env(0.5, 2.6);
      f.hands = [null, [0.06 + 0.52 * k, 0.06 + 0.06 * k, -0.6 + 0.62 * k]]; f.look = -0.05 * k; return f; }
    case 'cheer': { const k = env(0.4, 2.6), s = Math.sin(t * 6) * 0.06 * k;
      f.hands = [[0.08, 0.1 + 0.12 * k, -0.6 + 1.2 * k + s], [0.08, 0.1 + 0.12 * k, -0.6 + 1.2 * k - s]]; f.hop = 0.04 * Math.abs(Math.sin(t * 6)) * k; return f; }
    case 'pick-up': case 'put-down': { const k = Math.sin(Math.PI * Math.min(1, since / 1.5));
      f.lean = 0.9 * S(k); f.hands = [null, [0.25 + 0.25 * k, 0.04, -0.6 - 0.55 * k]]; f.look = 0.5 * k; return f; }
    case 'operate': { const k = S(Math.min(1, since / .55)); f.hands = [null, [.6 * k, -.18, -.3 * k]]; f.lean = .12 * k; f.look = .08; return f; }
    // the mirror of the rigs' own Wave clip, which waves the other arm: the forearm upright over a level upper arm, an open hand;
    // it swings by the wave's own time (wave-blend.ts), no phase of the person's on top
    case 'wave': f.hands = [null, [0.03, 0.2 - 0.09 * Math.sin(seconds * 7), 0.37]]; f.curl = [0, 0]; return f;
    // together/1 gestures (ACTIVITIES-v1 §6a): Core faces the body to the partner/target; the arms do the rest
    case 'nod': f.hands = null; f.look = 0.28 * Math.max(0, Math.sin(t * 6)); return f;
    case 'shake-head': f.hands = null; f.side = 0.05 * Math.sin(t * 9); f.look = 0.05; return f;
    // 0.134 B2: small poses of their own for moves that borrowed another's
    case 'shrug': { const k = env(0.35, 1.0);
      f.hands = [[0.18, 0.22 * k, -0.6 + 0.28 * k], [0.18, 0.22 * k, -0.6 + 0.28 * k]]; f.side = 0; f.look = -0.08 * k; f.hop = 0.03 * k; return f; }
    case 'look-around': f.hands = null; f.side = 0.07 * Math.sin(since * 1.4); f.look = -0.12 + 0.08 * Math.sin(since * 0.9); return f;
    case 'slump': { const k = env(0.8, 3.5); f.lean = 0.28 * k; f.look = 0.4 * k; f.hands = [[0.02, 0.02, -0.64], [0.02, 0.02, -0.64]]; return f; }
    case 'look': { const k = env(0.3, 1.2); f.hands = null; f.look = -0.14 * k; f.lean = -0.03 * k; return f; }
    // #8364: a take's or a put's reach (take-gestures.ts REACH_IN, REACH_HOLD, REACH_OUT: 0.4 s out, kept 0.3 s past the
    // world's moment, 0.5 s back); humans.ts puts the palm where the world says with `reach`
    case 'reach': { const k = env(0.4, 0.7); f.hands = [null, [0.1 + 0.4 * k, 0.04, -0.6 + 0.3 * k]]; f.lean = 0.12 * k; f.look = 0.3 * k; f.reach = k; return f; }
    case 'touch': { const k = env(0.35, 0.9); f.hands = [null, [0.1 + 0.4 * k, 0.04, -0.6 + 0.3 * k]]; f.lean = 0.1 * k; f.look = 0.2 * k; return f; }
    case 'lie': f.lying = { face: 'back', raise: 0 }; f.hands = [[0.42, 0.1, -0.3], [0.42, 0.1, -0.3]]; return f;
    case 'nap': f.lying = { face: 'back', raise: 0 }; f.hands = [[0.3, -0.12, 0.06], [0.34, -0.08, 0.06]]; return f;
    case 'situps': { const k = S(tri(t * 0.55)); f.lying = { face: 'back', raise: 1.1 * k, planted: true }; f.hands = [[0.1, -0.12, 0.15], [0.1, -0.12, 0.15]]; return f; }
    case 'bench-press': { const k = S(tri(t * 0.45)); f.lying = { face: 'back', raise: 0, planted: true }; f.hands = [[0.22 + 0.38 * k, 0.16, -0.02], [0.22 + 0.38 * k, 0.16, -0.02]]; return f; }
    case 'pull-ups': { if (opts.meets?.at && opts.meets.up !== undefined) return pullUps(f, since, opts.meets, opts.meets.up, MH, opts.meets.size); const k = S(tri(t * 0.4)); f.hands = [[0.06, 0.16, 0.66 - 0.42 * k], [0.06, 0.16, 0.66 - 0.42 * k]]; f.hop = 0.12 + 0.42 * k; f.look = -0.15; return f; }
    case 'dips': { if (opts.meets?.each && opts.meets.up !== undefined) return dips(f, since, opts.meets, opts.meets.up, opts.meets.each, opts.meets.size); if (opts.meets?.at) return f; const k = S(tri(t * 0.5)); f.hands = [[0.0, 0.14, -0.32 - 0.14 * (1 - k)], [0.0, 0.14, -0.32 - 0.14 * (1 - k)]]; f.hop = 0.18 + 0.14 * k; f.lean = 0.12; return f; }
    case 'lift-weights': { const a = S(tri(t * 0.5)), b = S(tri(t * 0.5 + 1)); f.hands = [[0.18 + 0.12 * a, -0.04, -0.5 + 0.38 * a], [0.18 + 0.12 * b, -0.04, -0.5 + 0.38 * b]]; f.feetOut = 0.1; return f; }
    case 'play-volleyball': { const k = S(Math.max(0, Math.sin(t * 0.9) - 0.4) * 1.6), j = Math.max(0, Math.sin(t * 0.45) - 0.85) * 6;
      f.hands = j > 0 ? [[0.2, 0.18, 0.5 + 0.1 * j], [0.2, 0.18, 0.5 + 0.1 * j]] : [[0.32, -0.12, -0.42 + 0.12 * k], [0.32, -0.12, -0.42 + 0.12 * k]]; f.hop = 0.3 * j * j / 4; f.lean = 0.18 * (1 - j); f.feetOut = 0.16; return f; }
    case 'play-frisbee': { const k = tri(t * 0.35), throwing = S(Math.max(0, k * 2 - 1)); f.hands = [[0.14, 0.12, -0.38], [0.34 * throwing, -0.18 + 0.62 * throwing, -0.18 + 0.12 * throwing]]; f.side = -0.12 * throwing; f.feetOut = 0.12; return f; }
    case 'play-petanque': { const k = S(Math.max(0, Math.sin(t * 0.5))); f.hands = [[0.1, 0.08, -0.44], [0.12 + 0.32 * k, 0.02, -0.5 + 0.22 * k]]; f.lean = 0.12 + 0.2 * k; f.feetOut = 0.12; return f; }
    case 'pushups': { const k = S(tri(t * 0.6)); f.lying = { face: 'front', raise: 0.08 + 0.32 * k }; f.hands = [[0.05, 0.08, -0.6], [0.05, 0.08, -0.6]]; return f; }
    case 'jumping-jacks': { const k = S(tri(t * 1.15)), up = Math.abs(Math.sin(t * Math.PI * 1.15));
      f.hands = [[0.02, 0.18 + 0.32 * Math.sin(k * Math.PI * 0.5), -0.55 + 1.15 * k], [0.02, 0.18 + 0.32 * Math.sin(k * Math.PI * 0.5), -0.55 + 1.15 * k]];
      f.feetOut = 0.06 + 0.26 * k; f.hop = 0.1 * up; return f; }
    case 'jump': { const up = Math.max(0, Math.sin(t * Math.PI * 0.9));
      f.hands = [[0.15, 0.2, -0.2 + 0.7 * up], [0.15, 0.2, -0.2 + 0.7 * up]]; f.hop = 0.32 * up * up; return f; }
    case 'stretch': { const k = S(tri(t * 0.2)) * 2 - 1;
      f.hands = [[0.02, 0.05, 0.62], [0.02, 0.05, 0.62]]; f.side = 0.28 * k; return f; }
    case 'yoga': return yogaFrame(f, t);
    case 'dance': { const b = Math.sin(t * Math.PI * 2 * 0.95), c = Math.cos(t * Math.PI * 0.95), style = danceStyle(opts.actorId ?? id);
      if (opts.overClip) { const k = S(Math.min(1, since / 0.4)), up = style === 1; f.handW = [k, k];
        f.hands = up ? [[0.12, 0.22 + 0.12 * c, 0.42 + 0.12 * b], [0.12, 0.22 - 0.12 * c, 0.42 + 0.12 * b]] : [[0.3, 0.06 + 0.1 * c, -0.22 + 0.14 * b], [0.3, 0.06 - 0.1 * c, -0.22 - 0.14 * b]];
        return f; }
      const hi = style === 0 ? 0.35 : style === 1 ? 0.05 : 0.2;
      f.hands = [[0.2, 0.2 + 0.1 * c, hi * 0.6 + 0.25 * b], [0.2, 0.2 - 0.1 * c, hi * 0.6 - 0.25 * b]];
      f.hop = 0.035 * Math.abs(b); f.side = 0.12 * c; f.feetOut = 0.12; return f; }
    default: return null;
  }
}

/** One yoga shape: whole-body pitch about the feet, torso bend (+ forward), both hands' goal from the shoulder (as
 *  HandGoal, mirrored), feet apart, head pitch. */
type YogaShape = { pitch: number; lean: number; hands: HandGoal; feetOut: number; look: number };
const yoga = (pitch: number, lean: number, hands: HandGoal, look = 0, feetOut = 0.02): YogaShape => ({ pitch, lean, hands, feetOut, look });
const FLAT = Math.PI / 2;
const Y = {
  prayer: yoga(0, 0, [0.2, -0.16, -0.2], 0.05),
  salute: yoga(0, -0.15, [0.02, 0.02, 0.66], -0.25),
  fold: yoga(0, 1.45, [0.2, -0.02, -1.1], 0.3),
  half: yoga(0, 0.7, [0.15, 0, -0.6], -0.15),
  walk: yoga(0.6, 1.5, [0.3, 0, -0.9], 0.2),
  plank: yoga(FLAT - 0.4, 0, [0.02, 0.07, -0.62]),
  chaturanga: yoga(FLAT - 0.12, 0, [-0.14, 0.09, -0.3]),
  updog: yoga(FLAT - 0.22, -0.75, [-0.04, 0.08, -0.7], -0.3),
  downdog: yoga(FLAT - 1.05, 2.0, [0.4, 0.06, -0.45], 0.2),
  open: yoga(0, 0, [0.12, -0.12, -0.3], 0, 0.2),
  reach: yoga(0, 0, [0.12, -0.12, 0.6], 0, 0.02),
};
/** A sun salutation (vinyasa) and then the standing reach, on a loop: [shape, seconds held, seconds moving to the next].
 *  The body stays on its point: it walks its hands out to the plank and back in rather than stepping its feet. */
const YOGA_FLOW: readonly (readonly [YogaShape, number, number])[] = [
  [Y.prayer, 2, 1.6], [Y.salute, 1.5, 2], [Y.fold, 2.5, 1.4], [Y.half, 1.5, 1.4], [Y.fold, 0.6, 1.6], [Y.walk, 0.2, 1.4],
  [Y.plank, 2, 1.4], [Y.chaturanga, 1.2, 1.4], [Y.updog, 2.5, 1.8], [Y.downdog, 6, 1.6], [Y.walk, 0.2, 1.4],
  [Y.half, 1.5, 1.4], [Y.fold, 1, 2], [Y.salute, 1.5, 1.8], [Y.prayer, 2, 1.6],
  [Y.open, 1, 5], [Y.reach, 6, 5], [Y.open, 1, 1.6],
];
const YOGA_LENGTH = YOGA_FLOW.reduce((n, [, hold, move]) => n + hold + move, 0);
function yogaFrame(f: ActivityFrame, t: number): ActivityFrame {
  let u = ((t % YOGA_LENGTH) + YOGA_LENGTH) % YOGA_LENGTH, i = 0;
  while (u >= YOGA_FLOW[i][1] + YOGA_FLOW[i][2]) { u -= YOGA_FLOW[i][1] + YOGA_FLOW[i][2]; i++; }
  const [a, hold, move] = YOGA_FLOW[i], b = YOGA_FLOW[(i + 1) % YOGA_FLOW.length][0], k = S(Math.max(0, Math.min(1, (u - hold) / move)));
  const mix = (x: number, y: number) => x + (y - x) * k, hand: HandGoal = [mix(a.hands[0], b.hands[0]), mix(a.hands[1], b.hands[1]), mix(a.hands[2], b.hands[2])];
  f.hands = [hand, hand]; f.pitch = mix(a.pitch, b.pitch); f.lean = mix(a.lean, b.lean); f.feetOut = mix(a.feetOut, b.feetOut); f.look = mix(a.look, b.look);
  return f;
}

// ---------------------------------------------------------------- props (shared geometry/materials, one small mesh group per person)
let kit: { box: THREE.BoxGeometry; cyl: THREE.CylinderGeometry; sphere:THREE.SphereGeometry; mats: Record<string, THREE.MeshStandardMaterial> } | null = null;
function getKit() {
  if (kit) return kit;
  const m = (color: string, rough = 0.8) => new THREE.MeshStandardMaterial({ color, roughness: rough });
  kit = { box: new THREE.BoxGeometry(1, 1, 1), cyl: new THREE.CylinderGeometry(1, 1, 1, 10),sphere:new THREE.SphereGeometry(1,16,12), mats: { page: m('#f4eedc', 0.9), cover: m('#7a2f2a'), cover2: m('#2f4f7c'), wood: m('#8a5a36'), metal: m('#9aa0a6', 0.4), cup: m('#e9e2d0', 0.5), tea: m('#6b3f1f', 0.3), plate: m('#f2efe6', 0.5), food: m('#d9a24a'), bread: m('#e6c27e', 0.9), leaf: m('#6fae3f', 0.7), paint: m('#c8402f'), card: m('#fbfaf5', 0.6), red: m('#c0392b'), stem: m('#4f7a32'), petal: m('#e86a8e', 0.7), bloom: m('#f2c84b'), frisbee: m('#e9712e', 0.5), frisbee2: m('#f39a5c', 0.5) } };
  return kit;
}
const part = (geo: THREE.BufferGeometry, mat: THREE.Material, sx: number, sy: number, sz: number, x = 0, y = 0, z = 0, rz = 0, ry = 0) => {
  const o = new THREE.Mesh(geo, mat); o.scale.set(sx, sy, sz); o.position.set(x, y, z); o.rotation.set(0, ry, rz); o.castShadow = false; o.receiveShadow = false; o.frustumCulled = false; return o;
};
/** A prop in its own frame: x = away from the holder, y = up, z = the holder's right. Origin = where the hands are. */
export function makeProp(kind: PropKind): THREE.Group {
  const k = getKit(), g = new THREE.Group(), M = k.mats;
  g.name = 'activity prop: ' + kind;
  switch (kind) {
    case 'book': { // open book tilted toward the reader, chunky enough to read at Broadcast distance
      const tilt = new THREE.Group(); tilt.rotation.z = -0.85; g.add(tilt); // top edge tipped away: the open pages face the reader's eyes
      for (const s of [-1, 1]) { const leaf = new THREE.Group(); leaf.rotation.y = s * 0.18; leaf.add(part(k.box, M.page, 0.014, 0.29, 0.2, 0, 0, s * 0.102)); leaf.add(part(k.box, M.cover, 0.01, 0.3, 0.208, 0.01, 0, s * 0.106)); tilt.add(leaf); }
      break; }
    case 'tome': // a closed book carried in one hand, upright, its spine in the palm (held, not read: `book` is the open one)
      g.add(part(k.box, M.cover, 0.17, 0.24, 0.045, 0.06, 0.07, 0)); g.add(part(k.box, M.page, 0.16, 0.23, 0.036, 0.066, 0.07, 0)); break;
    case 'basket': // a small basket hanging from the hand by its handle
      g.add(part(k.cyl, M.wood, 0.13, 0.14, 0.13, 0, -0.2, 0)); g.add(part(k.box, M.wood, 0.014, 0.2, 0.014, 0, -0.06, 0)); break;
    case 'cup': g.add(part(k.cyl, M.cup, 0.04, 0.1, 0.04, 0, 0.03, 0)); g.add(part(k.cyl, M.tea, 0.034, 0.005, 0.034, 0, 0.08, 0)); break;
    case 'plate': g.add(part(k.cyl, M.plate, 0.12, 0.015, 0.12, 0.04, -0.02, 0)); g.add(part(k.box, M.food, 0.09, 0.03, 0.07, 0.04, 0.0, 0)); break;
    case 'brush': g.add(part(k.cyl, M.wood, 0.008, 0.26, 0.008, 0.06, 0.06, 0, -0.9)); g.add(part(k.cyl, M.paint, 0.012, 0.04, 0.012, 0.16, 0.13, 0, -0.9)); break;
    case 'pen': g.add(part(k.cyl, M.metal, 0.006, 0.15, 0.006, 0.02, 0.03, 0, -0.6)); break;
    case 'letter': g.add(part(k.box, M.card, 0.005, 0.12, 0.22, 0.06, 0.02, 0)); g.add(part(k.box, M.red, 0.007, 0.02, 0.02, 0.063, 0.02, 0)); break;
    case 'spoon': // a long wooden stirring spoon, bowl down
      g.add(part(k.cyl, M.wood, 0.01, 0.34, 0.01, 0.12, -0.02, 0, -1.2)); g.add(part(k.sphere, M.wood, 0.035, 0.012, 0.025, 0.27, -0.08, 0)); break;
    case 'tool': g.add(part(k.cyl, M.wood, 0.014, 0.24, 0.014, 0.05, 0.04, 0, -0.7)); g.add(part(k.box, M.metal, 0.05, 0.05, 0.1, 0.13, 0.12, 0)); break;
    case 'cards': for (let i = -1; i <= 1; i++) g.add(part(k.box, M.card, 0.004, 0.11, 0.075, 0, 0.02, i * 0.03, 0, i * 0.25)); break;
    case 'flower': // a stem with leaves and a bloom of petals, held upright
      g.add(part(k.cyl, M.stem, 0.006, 0.3, 0.006, 0.02, 0.12, 0)); g.add(part(k.box, M.stem, 0.004, 0.03, 0.05, 0.02, 0.08, 0.02, 0, 0.6));
      for (let i = 0; i < 5; i++) { const a = (i / 5) * Math.PI * 2; g.add(part(k.box, M.petal, 0.03, 0.012, 0.045, 0.02 + Math.cos(a) * 0.022, 0.28, Math.sin(a) * 0.022, 0, -a)); }
      g.add(part(k.cyl, M.bloom, 0.016, 0.02, 0.016, 0.02, 0.285, 0)); break;
    case 'food': // #2197: a sandwich held up in the fingers, above the palm so the hand does not hide it: two slices of
      // bread with lettuce and tomato between them, big enough to read at follow-camera distance
      for (const x of [0.012, 0.05]) g.add(part(k.box, M.bread, 0.016, 0.095, 0.105, x, 0.07, 0));
      g.add(part(k.box, M.leaf, 0.008, 0.1, 0.112, 0.027, 0.07, 0)); g.add(part(k.box, M.red, 0.008, 0.085, 0.1, 0.035, 0.068, 0)); break;
    case 'frisbee': g.add(part(k.cyl, M.frisbee, 0.12, 0.018, 0.12, 0.09, 0, 0)); g.add(part(k.cyl, M.frisbee2, 0.08, 0.02, 0.08, 0.09, 0.002, 0)); break;
    case 'rod': // a 2.4 m cane held out over the water, a line from its tip down to a red float on the surface
      g.add(part(k.cyl, M.wood, 0.009, 2.4, 0.009, 1.0, 0.49, 0, -1.15)); g.add(part(k.cyl, M.stem, 0.002, 2.3, 0.002, 2.09, -0.17, 0)); g.add(part(k.sphere, M.red, 0.025, 0.025, 0.025, 2.09, -1.32, 0)); break;
    case 'bread': // a few torn pieces of bread in the open hand
      for (let i = 0; i < 3; i++) g.add(part(k.box, M.food, 0.035, 0.02, 0.03, 0.04 + i * 0.015, 0.0 + i * 0.006, (i - 1) * 0.03, 0, i)); break;
    case 'boule': g.add(part(k.sphere,M.metal,.045,.045,.045)); break;
    case 'dumbbell': g.add(part(k.cyl,M.metal,.015,.22,.015,0,0,0,Math.PI/2));for(const side of [-1,1])g.add(part(k.cyl,M.metal,.06,.045,.06,side*.1,0,0,Math.PI/2));break;
    case 'guitar': case 'bass': {
      g.add(part(k.sphere,M.wood,.055,.2,.16,0,-.035));
      g.add(part(k.sphere,M.wood,.05,.13,.12,0,.17));
      const neck=kind==='bass'?.58:.43;
      g.add(part(k.box,M.cover,.028,neck,.05,0,.24+neck/2));
      g.add(part(k.box,M.wood,.035,.11,.075,0,.3+neck));
      g.add(part(k.box,M.metal,.006,.62,.012,.058,.24));
      g.add(part(k.sphere,M.cover,.008,.045,.045,.058,.03));break;
    }
    case 'violin': case 'viola': case 'cello': {
      const scale=kind==='cello'?2.2:kind==='viola'?1.15:1;
      g.add(part(k.sphere,M.wood,.035*scale,.13*scale,.085*scale,0,-.04*scale));
      g.add(part(k.sphere,M.wood,.03*scale,.09*scale,.07*scale,0,.12*scale));
      g.add(part(k.box,M.cover,.025,.28*scale,.03,0,.24*scale));
      g.add(part(k.sphere,M.wood,.024,.04,.025,0,.4*scale));
      const bow=part(k.cyl,M.wood,.005,.55*scale,.005,.055,0,0,Math.PI/2);bow.name='bow';g.add(bow);
      if(kind==='cello')g.add(part(k.cyl,M.metal,.005,.18,.005,0,-.47));break;
    }
    case 'flute': g.add(part(k.cyl,M.metal,.012,.58,.012,0,0,0,Math.PI/2));for(let i=0;i<7;i++)g.add(part(k.sphere,M.cover,.014,.005,.014,i*.055-.16,.012));break;
    case 'thing': break; // nothing is drawn in its place
    case 'drumsticks': for(const side of ['left','right']){const stick=part(k.cyl,M.wood,.006,.3,.006);stick.name=side+' stick';g.add(stick);}break;
  }
  return g;
}
const _m = new THREE.Matrix4(), _a = new THREE.Vector3(), _up = new THREE.Vector3(0, 1, 0), _rgt = new THREE.Vector3();
/** Put a prop at the hands: two-handed props (book, cards) between the palms, a plate in the left, others in the right. */
export function placeProp(obj: THREE.Object3D, kind: PropKind, left: THREE.Vector3 | null, right: THREE.Vector3 | null, fwd: THREE.Vector3) {
  if(kind==='drumsticks'){
    obj.matrixAutoUpdate=false;obj.matrix.identity();obj.matrixWorldNeedsUpdate=true;
    for(const [i,at]of[left,right].entries()){const stick=obj.children[i];stick.visible=!!at;if(at){stick.position.copy(at).addScaledVector(fwd,.12);stick.quaternion.setFromUnitVectors(_up,_a.copy(fwd).addScaledVector(_up,-.15).normalize());stick.updateMatrix();}}
    obj.visible=!!left||!!right;return;
  }
  const two = kind === 'book' || kind === 'cards', at = two && left && right ? _a.copy(left).add(right).multiplyScalar(0.5) : kind === 'plate' ? (left ?? right) : (right ?? left);
  if (!at) { obj.visible = false; return; }
  if((kind==='violin'||kind==='viola')&&left&&right){
    // the neck's far end in the left hand, the broad end back under the chin, the strings up; the bow from the right hand over them
    const size=kind==='viola'?1.15:1,side=new THREE.Vector3().crossVectors(_up,fwd).normalize(),neck=fwd.clone().multiplyScalar(.65).addScaledVector(side,.75).addScaledVector(_up,-.08).normalize();
    const over=_up.clone().addScaledVector(neck,-neck.y).normalize();_rgt.crossVectors(over,neck).normalize();
    _m.makeBasis(over,neck,_rgt).setPosition(_a.copy(left).addScaledVector(neck,-.3*size).addScaledVector(over,.03));
    obj.matrixAutoUpdate=false;obj.matrix.copy(_m);obj.matrixWorldNeedsUpdate=true;obj.visible=true;
    const bow=obj.getObjectByName('bow');
    if(bow){const hand=right.clone().applyMatrix4(_m.invert()),way=new THREE.Vector3(.05,.06,0).sub(hand).normalize();
      bow.quaternion.setFromUnitVectors(_up,way);bow.position.copy(hand).addScaledVector(way,.25*size);bow.updateMatrix();}
    return;
  }
  if(ACROSS.has(kind)&&left&&right){
    const neck=new THREE.Vector3().subVectors(left,right).normalize();
    const face=fwd.clone().addScaledVector(neck,-fwd.dot(neck)).normalize();
    if(neck.lengthSq()>.9&&face.lengthSq()>.9){_rgt.crossVectors(face,neck).normalize();_m.makeBasis(face,neck,_rgt).setPosition(right);obj.matrixAutoUpdate=false;obj.matrix.copy(_m);obj.matrixWorldNeedsUpdate=true;obj.visible=true;return;}
  }
  _rgt.crossVectors(fwd, _up).normalize();
  _m.makeBasis(fwd, _up, _rgt).setPosition(at);
  if (two) _m.setPosition(at.x + fwd.x * 0.03, at.y + 0.05, at.z + fwd.z * 0.03);
  obj.matrixAutoUpdate = false; obj.matrix.copy(_m); obj.matrixWorldNeedsUpdate = true; obj.visible = true;
}
