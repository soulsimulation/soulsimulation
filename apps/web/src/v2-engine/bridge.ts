// Stage 3 (#4153): the old page's data source for a world the new engine runs. It starts the v2 page's own stream reader
// (v2/web/src/source/worker.ts: the stream's pointer and parts, played on the replica's WASM in a worker), keeps the
// public nodes and body samples it hands on, and keeps the page's `takes` and Souls list as the old socket would: the
// last chunks of every Soul's body (takes.ts) and one PublicSoul a body. Nothing here draws or decides; LiveWorld does.
import type { PlayDelay } from '../play-delay.ts';
import type { FurtherBack } from '../further-back.ts';
import { GO_ON_US, STILL_US } from './still-time.ts';
import { caughtUp, lateStep, toItsLanding, toItsSeat, type Late } from './late-step.ts';
import { ownMadeChunk } from '../owned-live-chunks.ts';
import { inTime, quickTransfers } from './hand-line.ts';
import { overAnEdge } from '../../../../mars/viewer/app/engine-view/seat-transition.ts';
import { activityAt, chunkEnd, chunkOf, laddersOf, motionAt, positionAt, standingFacingAt, facingHandoffs, arrivals, TICK_US, type BeatGesture, heldToBeat, newestAt, type Body, type Frame, type RecordedChunk, type StandingFacing, type Thing, type Turn, type WorldSample } from './takes.ts';
import { placesOf } from './played-at.ts';
import { heldEntriesAt, bodySlotsOf, placeTimes, propOf, seatOf, seededLooksReady, SEAT_REACH, Players, type BodyPlace, type CatalogueBody, type Held, type Plays, type Seat } from './take-bodies.ts';
import { keptLook, sameFamily, type KeptLook } from './kept-look.ts';
import type { DefaultFamily } from './source/family-record.ts';
import type { GroundMsg } from './source/far-ground.ts';
import type { Change } from './source/early-rows.ts';
import { earshotOf, hearersOf, isPublic, saidKey, speechOf, talkOf, type Said, type Talk } from './take-speech.ts';
import { addGesture, REACH, reachAt, cut as cutGestures, endGesture, endReading, gestureFrom, readingFrom, isConsume, recordConsume, endConsumes, seatMoveFrom, recordSeatMove, turnAtSeat, cutSeatMoves, glideOf, riseLand, type Gesture, type SeatMove, type Shape } from './take-gestures.ts';
import { facingAt, facingKey, goesAt, keepPlaces, lastWay, placeAt, seatKey, type CourseAt, type CoursePlaces } from './course-samples.ts';
import { isDriven } from './driven-things.ts';
import { layerId } from './entity-id.ts';
import { MovedBodies, movedLook, onAFloor, setMovedBodies, type MovedOn } from './moved-bodies.ts';
import type { MovedRows, Roam } from './source/moving.ts';
import type { WindDown } from './source/wind-down.ts';
import { aroundOf, bodyShape, facesFor, groundAt, groundPosture, sleepsOf, thingsOf, turnsFor, type NearNode, type OnGround, type Rest } from './asleep-ground.ts';
import { roomOf } from './sleeper-room.ts';
import { needsCar, rideFacts, ringTurn, setSeatTurns, type RideFacts, type SeatTurn } from './seat-turns.ts';
import { privateTurnOf, tickerOf, turnKey } from './take-talk.ts';
import type { Heard } from './member-turns.ts';
import type { MoveRec } from './source/source.ts';
import type { CarryChange } from './source/carry-fields.ts';
import { reloadForFormat } from './stream-format.ts';
import { givenUp, holdClimbFrom, isLadderClimb, recordHoldClimb, toTopHold, type HoldClimb } from './take-holds.ts';
import { kindEntry } from './kind-entries.ts';
import { inTheWay, roomAngle, ROCKED, SWUNG, type Alongside } from '../../../../mars/viewer/app/engine-view/hanging.ts';
import type { Round } from '../../../../mars/viewer/app/engine-view/round-thing.ts';
import { holdOf, lentGrips, type HoldPoint } from '../../../../mars/viewer/app/engine-view/held-hold.ts';
import { KIND_BOUNDS, KIND_SLOTS, type BodySlot } from './source/kind-bounds.ts';
import { rowOnOutline } from '../gen-mesh/on-outline.ts';
import { localIsoAt } from './source/sky-record.ts';
import type { Fields } from './source/kinds-state.ts';
import { NodeTree } from './node-tree.ts';
import { isBody, mul, rotate, thingState } from './world-state.ts'; // (#8874: one copy of each, out of this chunk)
import { doingOf, nameOf, WOUND, type Doing, type Load, type Wound } from './doing.ts';
import { heldValue, type HeldEntry, type HeldSet, type ConsumeMove } from '../../../../mars/viewer/app/engine-view/held-entry.ts';
import { learnOwn } from '../../../../mars/viewer/app/engine-view/own-drawings.ts';

/** Since Souls 0.199 a body that stops has the way of its last step in its record; in what was recorded before, the way it faced before its walk. World µs. */
const STOPS_SAY_THE_WAY = Date.UTC(2026, 11, 27) * 1000;

/** What the reader's worker posts (v2/web/src/source/source.ts: NodeRec, PartRec, Pointer; only the fields read here). */
type NodeRec = { id: string; kind: string; parent: string | null; slot: number | null; pos: [number, number, number]; rot: [number, number, number, number];
  at: number | null; origin?: string; soul?: string | null; name?: string | null; description?: string | null; sky?: Record<number, unknown>;
  /** Slots `[n, x, y, z, yaw mdeg, capacity]`, mm in its own frame. */
  slots?: number[][];
  /** The outline it is placed on (`[x, z]`, mm in its own frame): a court's, a floor's laid by its size. */
  outline?: number[][];
  /** Creator-defined canonical entry, already supplied by the stream reader. */
  defines?: string; entry?: Uint8Array;
  fields?: Fields; tint?: [string, number][]; def?: string; params?: Record<string, unknown>;
  /** Exact recorded body-kind hash (field 32); absent is the stated default. */
  body?: string;
  /** V3: the Soul's own look's params (field 33, G2's `life:look`), JSON. */
  look?: string;
  /** The world node's default body family (#5068, field 146): which slot of a default body is which hand. */
  family?: DefaultFamily;
  /** #8127: its public links, `[type, other end]` (source.ts): an activity's member, a role on a thing. */
  links?: [string, string][];
  /** #11931: who plays it, in a look back (source.ts). */
  players?: string[];
  /** A moving node's course (field 80, #3603), its canonical bytes, for the replica's `courseAt`. */
  course?: Uint8Array;
  /** #11544: field 23, how large it is, parts per million of its kind's own size (source/shape-fields.ts). */
  scale?: number;
  /** #4932: its course says its headings (a thing driven over the ground): it turns as it goes, its riders stay seated. */
  turns?: true;
  /** #10179: the walk of a thing the world itself moves; the page draws such a thing by its rows (moved-bodies.ts). */
  roam?: Roam;
  /** #10989: how far a Soul's body has wound down, as it says itself (source/wind-down.ts). */
  windDown?: WindDown;
  /** N14: the courses of a ride's seats that move with their cabins (field 88), by slot, for `courseAt`. */
  seats?: Record<number, Uint8Array> };
export type { CourseAt };
type SampleRec = [string, string, number | null, number, number, number, number, [number,number,number,number]?];
/** A world record (sound/record.ts Happened); only the fields read here (B3-3). */
type Happened = { at: number; node: string; name?: string };
/** What a part tells beside its nodes; and a whole copy, of the parts it stands for (source/passed-parts.ts). */
type Passed = { said?: Said[]; happened?: Happened[]; moves?: MoveRec[]; runEnds?: { body: string; at: number; run?: string; how?: string }[] };
type PartRec = Passed & { number: number; from: number; to: number; nodes: NodeRec[]; removed: string[]; samples: SampleRec[];
  /** K4 (0.135): where each node on a course is over the part, as the reader's worker worked it out (course-samples.ts). */
  courses?: CoursePlaces;
  /** #10179: where each thing the world itself moves is over the part (source/moving.ts). */
  moved?: MovedRows;
  /** First-day round 4: when each still node on a course moves on, world µs (course-samples.ts `courseLeaves`). */
  leaves?: Record<string, number>;
  /** The world's dated changes of frame (its transfer records), with carry's: #8364 dates a take and a put by them. */
  carryChanges?: CarryChange[] };
/** #11544: how large a thing is, times its kind's own size. */
const timesOf = (n: { scale?: number }): number => (n.scale || 1_000_000) / 1_000_000;
/** #8364: a thing into (`take`) or out of a body's hand at the world's time `at`, on hand slot `slot`: where the hand meets
 *  it (a take's, read before the part's records are in), or its pose in the hand (a put's, met where it then rests). */
type HandChange = { node: string; at: number; body: string; slot: number | null; take: boolean; touch: [number, number, number] | null; inHand?: [number, number, number]; /** #11242: from hand to hand */ given?: boolean; /** #11415 */ shape?: Shape | null };
type Pointer = { newest: number | null; newestTo: number | null; period: number; anchorWorld: number; anchorWallMs: number; quietUntil: number | null; asleep?: true; stillUntil?: number | null;
  /** The world's time by its newest word, however far the page has played. */
  worldTo?: number;
  /** #9657: the world stands by this word, and the page draws on past it (still-time.ts). */
  stands?: true;
  /** N14: the courses' places up to the time a still world is still to (the worker's), since it writes no part; as far past
   *  it as the page draws on, while it stands. */
  courses?: CoursePlaces; leaves?: Record<string, number>; moved?: MovedRows;
  /** #8089: the reader's direct asks so far (part-ask.ts). */
  asks?: { asked: number; early: number; fallbacks: number; looks: number; lateTurns: number } };
type Msg = { t: 'pointer'; p: Pointer } | { t: 'part'; p: PartRec } | { t: 'snapshot'; s: { nodes: NodeRec[]; removed: string[]; passed?: Passed } } | { t: 'error'; message: string } | { t: 'format'; format: number }
  | { t: 'catching'; behind: number } | { t: 'out-of-step'; waits: boolean } | { t: 'ground'; g: GroundMsg } | { t: 'early'; e: Change };

/** N14: the def of a cabin a seat that moves with its cabin is drawn in (WorldRideCars, by LiveWorld). */
export const CABIN = 'ride-cabin';
/** #10093: the def of such a seat where the thing itself has its rider in or on it: a ride to the camera, no car drawn. */
const OWN_SEAT = 'ride-seat';

/** The page's view of the world, updated as parts arrive (read by the hook's 200 ms re-render). */
export type V2View = {
  /** Samples not drawn: in a frame the public copy cannot place. */
  unplaced: number;
  /** The last frames (node ids) a sample could not be placed in, and the slot it named, newest last: for checks. */
  unplacedFrames: string[];
  /** `playDelay`: the ticks the page plays behind serverTick (LiveWorld's live delay for this source, B3-4). */
  takes: { serverTick: number; chunks: RecordedChunk[]; receivedAt: number; playDelay: number; follow?: PlayDelay; back?: FurtherBack; quiet?: boolean };
  /** #8093, counted, never sent: the delay this viewer's page plays at now, and how often it has changed. */
  follow?: PlayDelay;
  /** #9657: how much further back it plays while a world is still or its music is heard, and where the playhead is. */
  back?: FurtherBack;
  souls: Map<string, V2Soul>;
  /** World time (µs) the parts reach. */
  newestTo: number | null;
  error: string | null;
  /** #4535: the stream's format this bundle cannot read, while the page shows its notice and reloads (stream-format.ts). */
  reloading?: number;
  parts: number;
  /** #5566, counted, never sent: parts that came more than LATE_PART_MS after the one before them (the page's clock),
   *  and samples whose time is inside a chunk already made (drawn in the next one instead). */
  lateParts: number;
  lateSamples: number;
  /** #8089, counted, never sent: parts asked for by number before the pointer named them, the asks answered "not there",
   *  and whether a cache that keeps such an answer has switched them off. */
  directAsks: number;
  earlyAsks: number;
  askFallbacks: number;
  /** #8096, counted, never sent: reads of the origin's own pointer where a generation may end, and generations whose first part came late. */
  originLooks: number;
  lateTurns: number;
  /** #4684: the reader is catching up: how many parts it was behind at its latest word, and how many words it has said
   *  (each one the stream alive); absent once a part or a snapshot has come since. */
  catching?: { behind: number; said: number };
  /** #8808: the reader met a part it cannot play: it is to take a fresh copy ('anew'), or could not play it from that either
   *  and waits for the stream's next start ('waits'); absent once a part or a snapshot has come since. */
  outOfStep?: 'anew' | 'waits';
  /** What the Souls said aloud, as the old socket's edge `speech` messages (the dock and the speech layer read them as
   *  public, with the speaker's name), once each, in order, as their chunks come in (take-speech.ts). */
  speech: ReturnType<typeof speechOf>[];
  /** R3 (take-talk.ts): private turns as the dock shows them to anyone (members, a `…` line a turn), and the ticker. */
  conversations: (NonNullable<ReturnType<typeof privateTurnOf>>[number] | TurnLine)[];
  ticker: { tick: number; text: string }[];
  /** G1 (0.133): the world's own node (the one with no parent), for the creator panel's weather. */
  world: string | null;
};

/** R3b: a private turn with its words, for a member's page (an edge `conversation.turn`, dialogue-threads.ts). */
type Who = { soulId: string; name: string };
type TurnLine = { type: 'edge'; conversation: string; tick: number; at: number }
  & ({ kind: 'conversation.start'; private: true; from: Who } | { kind: 'conversation.turn'; turn: { seq: string; from: Who; text: string; at: number; tick: number } });

/** One Soul as the old page's card shows it (B3-3): its public name and description, and what it is doing now. */
export type V2Soul = { id: string; entityId: string; name: string; description: string; doing: Doing; state: 'awake' | Wound };
/** First-day round 4: how near the place it was put a thing on a course stands to be at its stop, µm. */
const AT_STOP_UM = 500_000;
/** How long the public lines (and the keys that say each line once) are kept, in world time. */
const SAID_KEEP_US = 60_000_000;

const Q = 2 ** 30;
/** How far behind the newest part a chunk is made (B3-4): past a walker's next sample, which comes every 0.2 s (p99
 *  0.25 s at 100 Souls), so a walking body is never held at its last one; was the v2 page's 2 s, which with LiveWorld's
 *  1.5 s and one-second chunks showed an act about 3.5 s after the world's answer. A part ends on the half-second grid
 *  the chunks are on, so from 0.25 s to one chunk it makes the same chunk (PL, measured with 16 and 20 Souls walking);
 *  0.1 s adds holds (a pointer's quiet time is not on the grid), and none at all draws a walker held short of where it
 *  is in 10 % of its frames. */
export const BEHIND_US = STILL_US;
/** Ticks a chunk (B3-4): half a second, one stream part, so a new chunk is in as often as a part comes. */
export const CHUNK = 10;
/** Ticks the page plays behind the newest chunk's end (LiveWorld's live delay for this source, B3-4): one chunk and 0.1 s
 *  for a part that comes late, where the old socket's one-second chunks need 30. The least that holds no more frames
 *  (PL, measured: parts come 0.49 to 0.51 s apart nine times in ten; 11 ticks doubles the 0.1 s and longer holds). */
export const PLAY_DELAY = 12;
/** #5566: a part later than this after the one before it is counted late (`lateParts`): the play delay's 0.6 s. */
export const LATE_PART_MS = 600;
/** #11134: what stands within this of a place that hangs may be in its way (a wall's middle is far from its end), µm; and what is
 *  lower than this is under it, mm. */
const FAR_UM = 12_000_000, LOW_MM = 250;
/** Where in its beat a place that hangs starts, 0 to 1, from its name: the same on every page, another for the place beside it. */
const startOf = (name: string) => { let h = 2166136261; for (let i = 0; i < name.length; i++) h = Math.imul(h ^ name.charCodeAt(i), 16777619); h = Math.imul(h ^ h >>> 16, 0x85ebca6b); h = Math.imul(h ^ h >>> 13, 0xc2b2ae35); h ^= h >>> 16; return +((h >>> 0) / 2 ** 32).toFixed(4); };
type Mat = { p: [number, number, number]; q: [number, number, number, number] };
const samePlace = (a: NodeRec, b: NodeRec) => a.parent === b.parent && a.slot === b.slot && a.pos.every((v, i) => v === b.pos[i]);
/** World time the page keeps in chunks: 12 s, as useSouls keeps the socket's twelve one-second ones. */
const KEEP_CHUNKS_US = 12_000_000;

/** #10758: a boat within this of its mooring, µm, lies there. */
const MOORED = 10_000;

/** #11400: how long after its feet came onto the top hold a body whose climb is given up is still taken for one that has not left it, µs. */
const LEFT_IT = 400_000;

/** #11367: a body between a climb's top hold and the lying place it leads to is where it is drawn getting in or out: in the place, or on the hold.
 *  The world says where a body is every 0.2 s or so: from the first moment of such a while to its last it is there, and before and after where it was. */
function offTheLine(samples: WorldSample[], moves: readonly SeatMove[] | undefined): WorldSample[] {
  const ways = moves?.flatMap((m) => m.climbed?.drawn ?? []).filter((x) => x.from < x.to); if (!ways?.length) return samples;
  const at = (t: number): WorldSample | null => { // where the world has it, between two of its words
    const i = samples.findIndex((s) => s.at > t), a = samples[i - 1], b = samples[i]; if (!a || !b || b.seat) return null;
    if (a.seat) return moves!.some((m) => m.kind === 'rise' && m.climbed?.drawn.some((w) => w.from <= t && t <= w.to)) ? { ...b, at: t } : null; // (out of the place from the contact on, whenever the next word comes)
    const k = (t - a.at) / (b.at - a.at); return { ...a, at: t, p: a.p.map((v, n) => v + (b.p[n] - v) * k) as WorldSample['p'] };
  };
  const there = (s: WorldSample): WorldSample => { const w = s.seat ? undefined : ways.find((x) => x.from <= s.at && s.at < x.to); return w ? { ...s, p: [...w.p] } : s; };
  const ends = [...new Set(ways.flatMap((w) => [w.from - 1, w.from, w.to - 1, w.to]))].filter((t) => !samples.some((s) => s.at === t)).map(at).filter((s) => s !== null);
  return [...samples, ...ends].sort((a, b) => a.at - b.at).map(there);
}

/** A chunk as the page keeps it: frozen, and known as its own, so the page's next look at the list takes it as it is. (#8116:
 *  every look checked each chunk again into a new copy, and all the page had worked out from the old copies was worked out again,
 *  twice a second for each of 24 chunks.) One with a number that is none stays as it is: the page drops it, as before. */
const kept = (chunk: RecordedChunk): RecordedChunk => (ownMadeChunk(chunk) as RecordedChunk | null) ?? chunk;
/** Which hand slot `slot` of a body is, as its look names its hands. */
const handIn = (look: Record<string, unknown> | undefined, slot: number | null | undefined): 'left' | 'right' | undefined => {
  const r = (look as { nativeResources?: readonly (readonly [string, number, number?])[] } | undefined)?.nativeResources?.find((x) => x[1] === 2 && x[2] === slot)?.[0];
  return r === 'souls:hand-left' ? 'left' : r === 'souls:hand-right' ? 'right' : undefined;
};
/** #11237: how high a body of 1.75 m holds a hand out to another, mm: standing over its ground, sitting over its seat; and how far
 *  each of the two hands is from the middle of the thing between them. */
const MEET_UP = { stands: 1050, sits: 450, side: 40 };
/** #11263: the same for two who greet each other, by the activity drawn: their palms or fists meet in the middle. As MEET_UP a
 *  listed stand-in: the world says who, when and with which hand, not how high. */
const GREET_UP: Readonly<Record<string, typeof MEET_UP>> = { handshake: { stands: 1000, sits: 400, side: 0 }, 'high-five': { stands: 1700, sits: 1100, side: 0 }, 'fist-bump': { stands: 1150, sits: 550, side: 0 } };
/** How high the hand of a body of 1.75 m gets with another before it, mm over the ground, and over a seat: two of unequal height meet
 *  no higher than the smaller one reaches. */
const HAND_TOP = { stands: 1820, sits: 960 };
/** How tall a body is drawn, as a share of 1.75 m: its look's `height`; 1 for a look that names none. */
const tallOf = (look: Record<string, unknown> | undefined): number => {
  const h = (look?.params as { height?: unknown } | undefined)?.height;
  return typeof h === 'number' && Number.isFinite(h) && h > 0 ? h / 1.75 : 1;
};
export class V2Bridge {
  readonly view: V2View = { unplaced: 0, unplacedFrames: [], takes: { serverTick: 0, chunks: [], receivedAt: 0, playDelay: PLAY_DELAY }, souls: new Map(), newestTo: null, error: null, parts: 0, lateParts: 0, lateSamples: 0, directAsks: 0, earlyAsks: 0, askFallbacks: 0, originLooks: 0, lateTurns: 0, speech: [], conversations: [], ticker: [], world: null };
  private readonly nodes = new NodeTree();
  private readonly kindSlots = new Map<string, BodyPlace[]>(Object.entries(KIND_SLOTS));
  private readonly kindBounds = new Map<string, number[]>(Object.entries(KIND_BOUNDS));
  /** #8301: a creator's kind definitions in the stream, by kind, and each kind's contact points, mm in its frame, once read. */
  private readonly kindEntryBytes = new Map<string, Uint8Array>();
  private readonly kindContacts = new Map<string, Map<string, { role: string; at: [number, number, number] }>>();
  /** #10093: what each kind's entry says of its ride, once read (null: it has none). */
  private readonly kindRides = new Map<string, RideFacts | null>();
  private readonly kindDrives = new Map<string, boolean>();
  /** Each body's samples, its last record and, while the public copy cannot draw it (a frame that is not public, or it
   *  left), since when: it is not drawn from then until it is back. */
  private readonly tracks = new Map<string, { samples: WorldSample[]; node: NodeRec | null; gone: number | null; held: Held[]; heldEntries?: HeldSet[]; plays?: Plays[]; consumes?: ConsumeMove[]; said: Talk[]; gestures: BeatGesture[]; seatMoves?: SeatMove[]; holdClimbs?: HoldClimb[]; turns?: Turn[]; standing?: StandingFacing[]; /** A rally's hits, as its court's record says them. */ exchanges?: Body['exchanges']; /** #11275: how it was on the ground, by its own posture. */ onGround?: OnGround[]; /** The posture a place held it in, until its record says another. */ placed?: unknown; /** Its look, until what it is read from changes (#9681). */ drawn?: KeptLook }>();
  /** Each held thing's holder (a body node id). */
  private readonly heldBy = new Map<string, string>();
  /** Saids kept (saidKey, with when each was said: the last SAID_KEEP_US only, so a part played again is said once), and
   *  those not yet in a chunk; the talk lines' next id. */
  private readonly saidSeen = new Map<string, number>();
  private pendingSaid: Said[] = [];
  private talkId = 1;
  /** The v2 body catalogue by hash (`souls/bodies/1`), once given (`looks`): a body-kind hash's old-page look. */
  private catalogue: Map<string, CatalogueBody> | null = null;
  private readonly built = new Map<number, RecordedChunk>();
  /** When the last part came (performance.now), for `lateParts`. */
  private lastPartAt: number | null = null;
  /** #5566: chunks made before a sample inside them came: made again at the next publish if the page has not begun
   *  playing them, so the body is not held through one and jumped at the next. */
  private readonly stale = new Set<number>();
  /** #9657: whether the world's newest word is that it stands, as the reader has it (still-time.ts `stands`). */
  private still = false;
  /** #9657: up to where chunks are made of what the world has said (a tick), and the chunks past it: made with everything as
   *  it last was, for a still world or up to the playhead. A part makes these again, the one that plays too: up to the
   *  moment something moves the two draw the same, so only what the playhead has already passed is not seen moving. */
  private whole = 0;
  private readonly assumed = new Set<number>();
  /** #9792: the bodies whose first step came when the picture was past it, and how late they are drawn; by node. */
  private readonly late = new Map<string, Late>();
  /** Up to when the page had the world as it last made its chunks, world µs. */
  private known = 0;
  /** Public sentences still on (the last minute), and each body's newest wind-down words, the latest last (B3-3): the picture
   *  is behind the world, so the word before the newest is still the one it shows. */
  private said: Said[] = [];
  private readonly wound = new Map<string, WindDown[]>();
  private worker: Worker | null = null;
  /** World time of the first part played live: before it the reader caught up without samples, so no chunk is made. */
  private liveFrom: number | null = null;
  /** Wall time, ms (tests set it). */
  wallNow: () => number = () => Date.now();
  /** K4 (0.135): where each node on a course is, as the reader's worker posts it with the parts (course-samples.ts); the
   *  page never loads the replica itself. A thing on a course stands where it was placed until its places come. */
  private readonly places = new Map<string, number[]>();
  /** #4932: the things under way on a course that says its headings, as each stood when it was driven off, by node: a world whose
   *  replica is from before such courses has no places of it, and it stands there until it is put down ([`putDown`]). */
  private readonly driven = new Map<string, { n: NodeRec; at: number }>();
  /** First-day round 4: when each thing on a course that stood still as the worker last read it moves on, world µs. */
  private readonly leaves = new Map<string, number>();
  /** #10179: the things the world itself moves: a live world's newest minute of them, all of a past window (history.ts). */
  movers = new MovedBodies();
  /** K4: a `courseAt` to read a course with directly where no places were posted (a test's stand-in); `onCourse` is
   *  called once, when the first node with a course arrives. */
  courseAt: CourseAt | null = null;
  onCourse: (() => void) | null = null;
  /** #8088: called with `view.takes` each time it is replaced, inside the `receive` that did it, so the page's frame loop
   *  has a chunk when it is made, not at its next 200 ms look. Set before `start`; cleared by `stop`. */
  onTakes: ((takes: V2View['takes']) => void) | null = null;
  /** Called when a part of the stream has been taken in (look-clock.ts): the page looks at it then, not at its next turn
   *  by the clock. Cleared by `stop`. */
  onPart: (() => void) | null = null;
  /** K4: the page's entity id for a thing, given its `origin` and where it was placed (world metres): the layer's thing
   *  of that id, else the one standing there (a world whose page scenery was made apart from its engine world has its
   *  own ids); undefined while the page cannot say. Unset: the origin. */
  thingKey: ((origin: string | undefined, at: [number, number, number]) => string | undefined) | null = null;
  private readonly thingKeys = new Map<string, string>();
  /** #10147: the load a body has its hands on at a time, as the page's carry records have it (carry-page.ts `loadOf`). Unset: none. */
  loadOf: ((body: string, at: number) => Load | null) | null = null;

  /** The world time a pointer says the world is still up to: its quiet time, or, while it sleeps (S4p, #4264), the
   *  world's time now (one second a second from the pointer's anchors, as the v2 page's main.ts) up to its next due
   *  change, `stillUntil` (none: no end). Nothing in a sleeping world changes before then, so it plays as still. */
  private stillTo(p: Pointer): number | null {
    if (!p.asleep) return p.quietUntil;
    const now = p.anchorWorld + (this.wallNow() - p.anchorWallMs) * 1000;
    const t = p.stillUntil == null ? now : Math.min(now, p.stillUntil);
    return p.quietUntil === null ? t : Math.max(p.quietUntil, t);
  }
  /** Whether it keeps the list of Souls (`view.souls`) with each part. A look back does not: nobody reads it there. */
  listsSouls = true;
  private readonly frame: Omit<Frame, 'datetime'>;
  /** #9799: how far it had drawn when a chunk first asked about a hold, by the hold's moment, world µs: to the end of the chunks made
   *  of what the world had said, or to the playhead where that was further (the chunks past them are made again). By the ask, not by
   *  what the world has told: a window of the past, or the state read anew, may know of a hold before its own time gets there. */
  private readonly told = new Map<number, number>();
  private readonly hour: string | undefined;

  /** `hour` (HH:MM) shows the picture at that hour of the world's day; the world's clock is not changed. */
  /** Ticks a chunk: the live page's half second (CHUNK); a past window's one second, as the old `/v1/takes` (history.ts). */
  private readonly chunk: number;
  private readonly keep: number;
  constructor(frame: Omit<Frame, 'datetime'>, hour?: string, chunk = CHUNK) {
    const drawnTo = (t: number) => { let d = this.told.get(t); if (d === undefined) this.told.set(t, d = Math.max(this.whole, Math.ceil(this.head(performance.now()))) * TICK_US); return d; };
    this.frame = { ...frame, drawnTo }; this.hour = hour; this.chunk = chunk; this.keep = Math.round(KEEP_CHUNKS_US / (chunk * TICK_US));
  }

  start(stream: string, make: () => Worker): void {
    void seededLooksReady(); // #7620: loaded while the stream starts, for the Souls with no look of their own
    this.worker = make();
    this.worker.onmessage = (e: MessageEvent<Msg>) => this.receive(e.data);
    this.worker.onerror = (e) => { this.view.error = e.message || 'the v2 reader stopped'; };
    this.worker.postMessage({ stream: new URL(stream, location.href).href });
    // #6812: the live copy answers the page where its rides' seats have turned (seat-turns.ts)
    setSeatTurns({ at: (entity, t) => this.seatTurn(entity, t), entities: () => [...this.seatRings().keys()] });
    setMovedBodies(this.movers); // #10179
  }

  /** The world's body catalogue (its `bodies` rows), so each body is drawn in the look the v2 world gives it. */
  looks(bodies: readonly CatalogueBody[]): void { this.catalogue = new Map(bodies.map((b) => [b.hash, b])); }

  stop(): void { this.onTakes = null; this.onPart = null; this.worker?.terminate(); this.worker = null; setSeatTurns(null); setMovedBodies(null); }

  /** #6359: tells the reader the page has been hidden a while (it reads nothing), or is shown again (it reads at once). */
  hidden(flag: boolean): void { this.worker?.postMessage({ hidden: flag }); }
  /** The world has carried out an edit of this page's creator, with its log entries up to `to` (source/early-rows.ts). */
  edited(to: number): void { this.worker?.postMessage({ edited: to }); }

  /** #10197: a large world's ground as it comes (source/far-ground.ts): its sheets, the squares asked for with `wantGround`,
   *  and what is late. What came before the page listens is kept for it, in order. */
  ground(on: (m: GroundMsg) => void): void { this.onGround = on; for (const m of this.groundCame.splice(0)) on(m); }
  private onGround: ((m: GroundMsg) => void) | null = null;
  private readonly groundCame: GroundMsg[] = [];
  /** The squares whose full ground is wanted now: the whole list, nearest first, each time it changes. */
  wantGround(squares: readonly (readonly [number, number])[]): void { this.worker?.postMessage({ want: squares }); }

  /** #4535: reload the page for a stream format its bundle cannot read (stream-format.ts); a test replaces it. */
  reloadFor: (format: number) => boolean = (format) => reloadForFormat(format);

  receive(m: Msg): void {
    if (m.t === 'error') { this.view.error = m.message; return; }
    if (m.t === 'ground') { if (this.onGround) this.onGround(m.g); else this.groundCame.push(m.g); return; }
    if (m.t === 'early') { this.onPart?.(); return; } // what it changes, those who draw it have (use-v2-souls.ts); it is looked at now
    if (m.t === 'out-of-step') { this.view.outOfStep = m.waits ? 'waits' : 'anew'; return; }
    if (m.t === 'catching') { this.view.catching = { behind: m.behind, said: (this.view.catching?.said ?? 0) + 1 }; return; }
    // #4535: the worker posts this at each try at a baseline it cannot read; a reload refused (one a minute ago for the
    // same format) is tried again at a later one
    if (m.t === 'format') { if (this.view.reloading === undefined && this.reloadFor(m.format)) this.view.reloading = m.format; return; }
    // B2-3: a still world writes no part; its pointer says it is quiet up to a time (worldd view_out `idle`, every half
    // second). That is the world's time as surely as a part's end (the v2 page's clock.ts caughtUp), so the chunks it
    // completes are made, and a line said just before the world went still is shown, not held until something moves.
    if (m.t === 'pointer') {
      this.worldTo = m.p.worldTo ?? this.worldTo;
      if (m.p.asks) { this.view.directAsks = m.p.asks.asked; this.view.earlyAsks = m.p.asks.early; this.view.askFallbacks = m.p.asks.fallbacks; this.view.originLooks = m.p.asks.looks; this.view.lateTurns = m.p.asks.lateTurns; }
      keepPlaces(this.places, m.p.courses);
      this.keepLeaves(m.p.leaves);
      this.keepMoved(m.p.moved);
      const q = this.stillTo(m.p);
      if (typeof q !== 'number' || q <= (this.view.newestTo ?? -Infinity)) return;
      // B2-4: a world already still when the page opens plays no part (the reader posts a quiet time only once it has
      // played every part there is): its first quiet time makes the current chunk from the snapshot, once, so its Souls
      // and things are drawn where they are, not when something next moves
      if (this.liveFrom === null) { if (!this.nodes.size) return; this.liveFrom = (chunkEnd(q - BEHIND_US, this.chunk) - this.chunk) * TICK_US; }
      this.view.newestTo = q;
      this.still = !!m.p.stands;
      this.publish('word');
      return;
    }
    if (m.t === 'snapshot') { delete this.view.catching; delete this.view.outOfStep; this.nodesChanged(m.s.nodes, m.s.removed, this.view.newestTo ?? 0); this.movers.remove(m.s.removed, this.view.newestTo ?? 0); this.carryMoved(m.s.nodes, this.view.newestTo ?? 0, this.view.newestTo ?? 0); this.standingChanged(m.s.nodes, this.view.newestTo ?? 0); if (m.s.passed) { this.did(m.s.passed); this.hear(m.s.passed, this.view.newestTo ?? -Infinity); } this.publish('state'); return; }
    const p = m.p;
    this.liveFrom ??= p.from;
    keepPlaces(this.places, p.courses);
    this.keepLeaves(p.leaves);
    // K2: a record that changes a body's frame or slot (a sit, a stand, a step inside) lands after the part's own motion
    // samples of that body (its walk there), so the walk's last sample never draws a seated body standing again
    // A live part spans its time and its records are as at its end; a history bundle's state (history.ts) spans none:
    // its records are as at the moment it was read from, so a walker's is drawn there, before the bundle's motion.
    // Only a live part's nodes describe its end; a history bundle's nodes precede its motion.
    const sampleTimes = p.to > p.from ? new Map<string, number>() : undefined;
    if (sampleTimes) for (const [id, , , at] of p.samples) sampleTimes.set(id, Math.max(at, sampleTimes.get(id) ?? -Infinity));
    const quick = quickTransfers(p.carryChanges, p.removed), hands = this.handChanges(quick ?? p.carryChanges ?? [], quick && p.nodes);
    const moved = this.nodesChanged(p.nodes, p.removed, p.from, p.to > p.from ? 'walk' : 'frame', sampleTimes, p.to, hands);
    this.movers.remove(p.removed, p.to); if (p.to > p.from) this.carryMoved(p.nodes, p.from, p.to); this.keepMoved(p.moved);
    this.reach(hands);
    for (const [id, frame, slot, at, x, y, z] of p.samples) this.sample(id, frame, slot, at, [x, y, z]);
    for (const n of moved) this.sample(n.id, n.parent!, n.slot, Math.max(n.at ?? p.from, p.from, this.tracks.get(n.id)?.samples.at(-1)?.at ?? -Infinity), n.pos);
    this.standingChanged(p.nodes, p.from);
    this.did(p);
    this.hear(p, p.to);
    // 2 Dec: kept in the order the parts said them; every key older than the horizon was kept for good before
    for (const [k, at] of this.saidSeen) { if (at >= p.to - SAID_KEEP_US) break; this.saidSeen.delete(k); }
    // #6361: ticker and heard keys come out of time order (moves and happenings joined; a member's own stream), so each
    // map is walked whole; it holds about a minute of world time
    for (const [k, at] of this.tickerSeen) if (at < p.to - SAID_KEEP_US) this.tickerSeen.delete(k);
    for (const [k, at] of this.heardSeen) if (at < p.to - SAID_KEEP_US) this.heardSeen.delete(k);
    this.view.newestTo = Math.max(this.view.newestTo ?? p.to, p.to);
    this.still = false;
    this.view.parts++;
    const now = performance.now();
    if (this.lastPartAt !== null && now - this.lastPartAt > LATE_PART_MS) this.view.lateParts++;
    this.lastPartAt = now;
    delete this.view.catching;
    delete this.view.outOfStep;
    this.publish('part');
    this.onPart?.();
  }

  /** What the bodies did with themselves: their moves, the runs that ended and the world's wind-down words. */
  private did(p: Passed): void {
    // A gesture move plays on its body (take-gestures.ts); a run that ends early ends its gesture then, and a held move
    // let go (its record again, ended: 0.134 T2) ends that move's gesture when it was let go.
    for (const m of p.moves ?? []) {
      const t = this.tracks.get(m.body);
      if (!t) continue;
      if (isConsume(m.name)) { t.consumes = recordConsume(t.consumes, m); continue; }
      // #7453: a climb along a line of holds draws each hand and foot on the hold the world names (take-holds.ts)
      let climb: HoldClimb | null = null;
      if (m.holds) { const c = holdClimbFrom(m.start, m.holds, (id) => this.world(id, 0, m.start), isLadderClimb(m.name)); if (c) climb = c; }
      // P5d: a sit, lie or rise is drawn on the world's glide (takes.ts), not as a gesture; its record again, ended, cuts it
      const seat = seatMoveFrom(m);
      const planned = climb, stood = positionAt(t.samples, m.start);
      if (seat?.kind === 'sit' && m.target && !m.holds) { const floor = this.floorIn(m.body, m.target, seat); if (floor !== undefined) seat.floor = floor; }
      if (seat && seat.kind !== 'sit' && m.target) climb = this.overEdge(m.body, m.target, seat, m.land, climb);
      if (planned && !planned.ladder && m.ended && stood) { // #11400: ended on the way up, it goes back down by the holds it came by
        const top = seat?.kind === 'lie' ? toTopHold(planned, null) : null, back = !top || m.ended.at < top.at + LEFT_IT ? givenUp(planned, m.ended.at, stood) : null;
        if (back) { climb = back.climb; if (seat && top) { seat.cut = seat.start; if (m.ended.at > top.at) seat.climbed = { said: m.start, drawn: [{ from: top.at, to: back.again(top.at), p: top.top }] }; } } // (just past its top hold it waits there)
      }
      if (seat?.kind === 'rise' && m.land && !m.holds) { const f = this.world(m.land.on, 0, m.land.at); if (f) { const v = rotate(f.q, m.land.position as [number, number, number]); seat.lands = [0, 1, 2].map((i) => (f.p[i] + v[i]) / 1000) as [number, number, number]; } }
      if (seat?.kind === 'sit' && m.target) this.seatAhead(m.body, m.target, seat);
      if (climb) recordHoldClimb(t.holdClimbs ??= [], climb);
      if (seat) { recordSeatMove(t.seatMoves ??= [], seat); turnAtSeat(t.turns, seat); continue; }
      if (m.ended) { endGesture(t.gestures, m.start, m.ended.at, m.run); continue; }
      // a move at a book in its own hand is reading it (the book's read form), drawn as the old read pose to the run's end
      const heldProp = m.target && this.heldBy.get(m.target) === m.body ? propOf(this.nodes.get(m.target)?.kind ?? '') : null;
      const g = readingFrom(m, heldProp) ?? gestureFrom(m, m.target === m.body ? null : this.toward(m.target));
      // #10386: a juggled set is in the hand whose slot the world has it in as the move begins, whichever hand its record names
      if (g?.juggle) {
        const n = this.nodes.get(m.target!), slot = heldEntriesAt(t.heldEntries, m.start)?.entries.find((e) => e.id === m.target)?.slot ?? (n?.parent === m.body ? n.slot : null);
        if (slot !== null) g.juggle.slot = slot;
      }
      // #8301: a move whose record names a contact is drawn with its hand on that point: where its touch (#8300) says, or
      // else where its target's kind declares the contact (a point that no part carries is where its kind puts it)
      const touch = !g || !m.target || m.target === m.body || !m.contact ? null
        : m.touch ? this.worldMm(m.touch.on, m.touch.at, m.start) : this.touchOf(m.target, m.contact);
      if (g && touch) g.touch = touch;
      // #11263: where the two meet; none for one who is on something under way, whom a place in the world would stay behind
      const goes = (id: string) => { const n = this.nodes.get(id); return this.aboard(id) || !!n && n.slot !== null && (this.onCourseFrame(n.parent, n.slot) || this.places.has(seatKey(n.parent ?? '', n.slot))); };
      const greet = g?.meets && !goes(m.body) && !goes(m.target!) && GREET_UP[g.activity!], meet = greet && this.handsMeet(m.body, m.target!, m.start, greet)?.[0];
      if (meet) g!.meets!.at = [meet[0] / 1000, meet[2] / 1000, meet[1] / 1000];
      // A later target/ancestor pose in this part cannot supply a point's earlier arm bearing.
      if (g?.point) for (let n = this.nodes.get(m.target!), depth = 0; n && depth <= 32; n = this.nodes.get(n.parent ?? ''), depth++) {
        if (n.at !== null && n.at > m.start) { delete g.point; break; }
      }
      // #8300: a press whose record says where on its thing it touches puts the hand there (take-gestures.ts `FormPress.at`)
      if (g?.press && m.touch) { const w = this.world(m.touch.on, 0, m.start); if (w) { const v = rotate(w.q, m.touch.at); g.press.at = [(w.p[0] + v[0]) / 1e6, (w.p[1] + v[1]) / 1e6, (w.p[2] + v[2]) / 1e6]; } }
      else if (g?.press && touch && !this.tracks.has(this.nodes.get(m.target!)?.parent ?? '') && !this.onCourseFrame(m.target!)) { g.press.at = [touch[0] / 1000, touch[2] / 1000, touch[1] / 1000]; g.press.declared = true; const along = g.press.second !== undefined && this.alongOf(m.target!, m.contact!); if (along) { g.press.along = along; g.toward = [touch[0], touch[1]]; } } // #10973: a contact no part carries is where the thing's kind declares it (`touchOf`), world mm [x, z, y]; none for a thing in a hand or under way: the point would stay behind
      if (g) addGesture(t.gestures, this.memberMove(m, t.gestures) ? heldToBeat(g) : g); // (a reach of this part is in the list already)
    }
    // #8127: a member's move held to the beat (takes.ts `heldToBeat`) is cut only by a run that ends before its record does
    // #8364: a reach is dated by the world's moment of its take or put, which a run's end (often on that tick) never moves
    for (const e of p.runEnds ?? []) { const t = this.tracks.get(e.body); if (t) { cutGestures(t.gestures.filter((g) => g.activity !== REACH && !(g.recorded !== undefined && e.at >= g.recorded)), e.at, e.run); if (t.seatMoves) cutSeatMoves(t.seatMoves, e.at, e.run); t.consumes = endConsumes(t.consumes, e); } }
    for (const h of p.happened ?? []) {
      const word = h.name === undefined ? undefined : WOUND.get(h.name);
      if (word) this.winds(h.node, { at: h.at, word });
    }
  }

  /** A body's newest wind-down word stands, whether the world said it as it happened or (#10989) its record says it. */
  private winds(node: string, said: WindDown): void {
    const had = this.wound.get(node) ?? [];
    if ((had.at(-1)?.at ?? -Infinity) <= said.at) this.wound.set(node, [...had.filter((w) => w.at < said.at), said].slice(-4));
  }

  /** What was said; `to`: the world's time as far as it is told. */
  private hear(p: Passed, to: number): void {
    this.said = [...this.said, ...(p.said ?? []).filter((x) => x.words !== null)].filter((x) => x.at + x.length > to - SAID_KEEP_US);
    for (const s of p.said ?? []) if (isPublic(s) && !this.saidSeen.has(saidKey(s))) { this.saidSeen.set(saidKey(s), s.at); this.pendingSaid.push(s); }
    this.talk(p);
  }

  /** `defer`: a body's record that changes its frame or slot ('frame'), or any place ('walk'), is returned, to be
   *  sampled after the part's motion samples. */
  private nodesChanged(nodes: NodeRec[], removed: string[], at: number, defer: 'frame' | 'walk' | null = null, sampleTimes?: ReadonlyMap<string, number>, observedAt = at, hands: readonly HandChange[] = []): NodeRec[] {
    const moved: NodeRec[] = [];
    if (nodes.length || removed.length) this.rings = null;
    // #5585: a removed body's track ends one chunk after those already made, not at the part's start: on a still world
    // the chunks run ahead of the parts, so `until` would fall in a chunk already made and no later one would carry its
    // `leaving` mark (takes.ts chunkOf). Any body that leaves the public stream is beamed; today that is a retire
    // (the world's life:leave).
    for (const id of removed) { this.nodes.delete(id); this.players.gone(id); const t = this.tracks.get(id); if (t) t.gone ??= Math.max(at, (this.view.takes.serverTick + this.chunk) * TICK_US); this.letGo(id, observedAt); }
    // V5 (0.133): every record first, so a body listed before the seat or room it is in is placed in it (a history
    // bundle's state lists a seated body before its bench: it was drawn nowhere for the whole bundle)
    for (const n of nodes) {
      this.nodes.set(n.id, n);
      if (n.windDown) this.winds(n.id, n.windDown);
      if (n.defines && n.entry) {
        try {
          const entry = JSON.parse(new TextDecoder().decode(n.entry)), bounds = entry?.geometry?.bounds_mm;
          this.kindSlots.set(n.defines, bodySlotsOf(entry));
          if (Array.isArray(bounds)) this.kindBounds.set(n.defines, bounds);
          this.players.learn(n.defines, entry?.state);
          learnOwn(n.defines, entry?.moves); // #10933: its own movements, before a record names one, now or looking back
        } catch { /* malformed entry supplies no metadata */ }
        this.kindEntryBytes.set(n.defines, n.entry); this.kindContacts.delete(n.defines); this.kindRides.delete(n.defines); this.kindDrives.delete(n.defines);
      }
    }
    if (this.onCourse && nodes.some((n) => n.course || n.seats)) { const f = this.onCourse; this.onCourse = null; f(); }
    for (const n of nodes) {
      if (n.turns) { if (!this.driven.has(n.id)) this.driven.set(n.id, { n, at }); } else if (this.driven.has(n.id)) this.putDown(n, observedAt);
      if (n.parent === null) this.view.world = n.id;
      if (!isBody(n)) {
        this.players.see(n);
        // A thing whose frame is a body is in its hand (souls:hold); put down, it is not. #8364: from the world's own time
        // of the take, and to that of the put (the layer draws it where it rests from that tick: picture-hands.ts). #8850: by
        // the last of its changes in the part; those before it are in already (handChanges)
        const holder = n.parent && this.tracks.has(n.parent) ? n.parent : null, h = hands.filter((x) => x.node === n.id).at(-1);
        if (this.heldBy.get(n.id) !== (holder ?? undefined)) this.letGo(n.id, h?.at ?? at);
        if (holder) { this.heldBy.set(n.id, holder); inTime(this.tracks.get(holder)!.held, { at: h?.at ?? at, prop: propOf(n.kind) }); }
        continue;
      }
      const t = this.tracks.get(n.id);
      if (t) {
        // Every later move of its record (a frame, slot or place) with no motion sample: the body is where its record has
        // it from then on, so a body first seen standing is not held there until its next motion sample (#4217). Never
        // before the part that shows the move: a sit moves the record into the seat's slot without a motion sample, so
        // its `at` (its newest motion sample) is older than the move, and a sample there would be dropped (#4175).
        // In a live part a walker's record moves too: it is where the part's last motion sample put it, so it lands after
        // them. Before them it dropped the part's earlier samples, and at a walk's end (no `at`) it put the end of the
        // walk at the part's start: a jog's burst of speed, then a step back.
        if (n.parent && (!t.node || !samePlace(t.node, n))) { if (defer && t.node && (defer === 'walk' || t.node.parent !== n.parent || t.node.slot !== n.slot)) moved.push(n); else this.sample(n.id, n.parent, n.slot, Math.max(n.at ?? at, at), n.pos); }
        // The world turned it where it stands (a walk to a thing ends facing it): the take turns it then, from its old
        // facing to its new one (takes.ts turnedAt). A turn into or in a seat is the seat's.
        const was = t.node;
        // #12039: so it is when it has come to rest with the turn it had before it moved: a stop writes the way of the last step, unless the world turned it back.
        if (was && was.parent === n.parent && was.slot === null && n.slot === null && (was.rot.some((v, i) => v !== n.rot[i]) || n.at === null && at >= STOPS_SAY_THE_WAY && (was.at !== null || sampleTimes?.has(n.id)))) {
          const up = this.world(n.parent);
          const yaw = (r: NodeRec['rot']) => { const q = mul(up!.q, [r[0] / Q, r[1] / Q, r[2] / Q, r[3] / Q]); return -2 * Math.atan2(q[2], q[0]); };
          // A completed motion clears the node's `at`; its part still carries the actual final body sample.
          // Using the overlapping part's start would put this turn before its last step, so takes would discard it.
          if (up) (t.turns ??= []).push({ at: Math.max(n.at ?? sampleTimes?.get(n.id) ?? at, at), from: yaw(was.rot), to: yaw(n.rot) });
        } else if (was && was.slot === null && n.slot !== null && !t.turns && t.samples.length) {
          // #11366: its record in a seat says the seat's way: how it stood before, if nothing else has said it, is kept
          const up = this.world(was.parent), q = up && mul(up.q, [was.rot[0] / Q, was.rot[1] / Q, was.rot[2] / Q, was.rot[3] / Q]);
          if (q) { const stood = -2 * Math.atan2(q[2], q[0]); t.turns = [{ at: t.samples[0].at, from: stood, to: stood }]; }
        }
        t.node = n; t.gone = null;
      }
      // A placed body with no motion yet stands where its record has it.
      else if (n.parent) this.sample(n.id, n.parent, n.slot, n.at ?? 0, n.pos);
      // #11275: its own posture changes without a step: dated by when it is seen, not by its last motion
      // (what a place held it in stays on its record until it has got up from there: on no ground meanwhile)
      const own = this.tracks.get(n.id), says = n.fields && (thingState(n)?.posture ?? n.fields[28]);
      if (own && (n.slot !== null || own.placed !== says)) own.placed = n.slot !== null ? says : undefined;
      const as = own && groundPosture(n.slot, own.placed === undefined ? says : undefined);
      if (own && as !== undefined && own.onGround?.at(-1)?.as !== as) inTime(own.onGround ??= [], { at: observedAt, as });
    }
    this.observeExchanges(observedAt);
    // All records/body tracks must exist before deriving ownership: transfers are one observation, independent of
    // input order. Live nodes are observed at the part's end; n.at only dates motion, never contents changes.
    if (removed.length || nodes.some(n => !isBody(n)) || [...this.tracks.values()].some(t => !t.heldEntries)) this.observeHeld(observedAt, hands.filter((h) => !removed.includes(h.node)));
    this.players.observe(observedAt, this.nodes, this.tracks, thingState, (id, t) => { const n = this.nodes.get(id); return placesOf(n && this.world(id, 0, t), rotate, n ? timesOf(n) : 1, n ? this.pointsOf(n.kind).values() : []); });
    return moved;
  }

  /** #11931: who plays what, by the things' own links. */
  private readonly players = new Players();

  /** #4932: thing `n`, driven until now, stands where it was put down at `at`. With no places of its way (`driven`) it stood where the
   *  ride began until then: said as a way that ends here, so whoever is in it goes with it, and neither is there before the other. */
  private putDown(n: NodeRec, at: number): void {
    const was = this.driven.get(n.id)!, had = this.places.get(n.id); this.driven.delete(n.id);
    if (had && had[had.length - 4] > was.at || at <= was.at + 1) return;
    const faces = ({ rot }: NodeRec) => { const yaw = 2 * Math.atan2(rot[2], rot[0]); return [Math.sin(yaw) * 1e6, Math.cos(yaw) * 1e6, 0]; };
    const way = (from: readonly number[], to: readonly number[]) => [was.at, ...from, at - 1, ...from, at, ...to];
    keepPlaces(this.places, { [n.id]: way(was.n.pos, n.pos), [facingKey(n.id)]: way(faces(was.n), faces(n)) });
  }

  /** `hands`: #8364, the part's takes and puts, each by the world's time of it. */
  private observeHeld(observedAt: number, hands: readonly HandChange[] = []): void {
    // Same body-ancestor rule as world-state.inHand; keep each entry's raw immediate parent and local pose.
    const entryOf = (n: NodeRec): HeldEntry => {
      const translated = thingState(n);
      // thingState's display projection uses numbers. Omit unsafe display integers; raw fields remain lossless.
      const state = translated && Object.fromEntries(Object.entries(translated).filter(([, v]) => typeof v !== 'number' || Number.isSafeInteger(v)));
      return heldValue({ id: n.id, kind: n.kind, parent: n.parent, slot: n.slot, pos: n.pos, rot: n.rot,
        ...(n.scale && n.scale !== 1_000_000 ? { scale: n.scale } : {}), ...(n.fields ? { fields: n.fields } : {}), ...(state && Object.keys(state).length ? { state } : {}),
        ...(n.tint ? { tint: n.tint } : {}), ...(n.origin !== undefined ? { origin: n.origin } : {}),
        ...(n.def !== undefined ? { def: n.def } : {}), ...(n.params !== undefined ? { params: n.params } : {}) }) as unknown as HeldEntry;
    };
    for (const [id, t] of this.tracks) {
      const now = this.nodes.carriedBy(id).map(entryOf), was = t.heldEntries?.at(-1)?.entries ?? [], own = hands.filter((h) => h.body === id), last = Math.max(...own.map((h) => h.at));
      const push = (at: number, set: HeldEntry[]) => {
        const entries = set.sort((a, b) => a.id.localeCompare(b.id)), before = t.heldEntries?.at(-1);
        if (before && JSON.stringify(before.entries) === JSON.stringify(entries)) return;
        (t.heldEntries ??= []).push(Object.freeze({ observedAt: Math.max(at, before?.observedAt ?? -Infinity), entries: Object.freeze(entries) }));
      };
      // two changes in one part (a thing into each hand): each is seen from its own time. Until the last of them, a thing
      // whose own change is still to come is as it was, with all that is on it. Each thing is in the set once, and only on
      // the body itself or on a thing that is in the set
      for (const at of [...new Set(own.map((h) => h.at))].sort((a, b) => a - b)) {
        if (at === last) break;
        const done = new Set(own.filter((h) => h.at <= at).map((h) => h.node));
        const changed = (list: readonly HeldEntry[]) => (e: HeldEntry | undefined): boolean => !!e && (done.has(e.id) || changed(list)(list.find((x) => x.id === e.parent)));
        const kept = was.filter((e) => !changed(was)(e));
        let set = [...kept, ...now.filter((e) => changed(now)(e) && !kept.some((k) => k.id === e.id))];
        for (let n = -1; n !== set.length;) { n = set.length; const ids = new Set([id, ...set.map((e) => e.id)]); set = set.filter((e) => ids.has(e.parent!)); }
        push(at, set);
      }
      push(own.length ? last : observedAt, now);
    }
  }

  /** Thing `id` leaves its holder's hand at world time `at`; the holder still holds whatever else it holds. */
  private letGo(id: string, at: number): void {
    const holder = this.heldBy.get(id);
    if (holder === undefined) return;
    this.heldBy.delete(id);
    const t = this.tracks.get(holder);
    if (!t) return;
    endReading(t.gestures, at);
    const other = [...this.heldBy].find(([, h]) => h === holder)?.[0];
    inTime(t.held, { at, prop: other ? propOf(this.nodes.get(other)?.kind ?? '') : null });
  }

  /** The world frame of a node: its parents' places and turns composed (positions µm, turns `[w, x, y, z]`); null when
   *  its chain of frames is not all public in the copy (as the v2 page: a missing frame is never the world's). */
  /** An aimed move's target, where it stands now: world x, z and the height aimed at (1.4 m above a body's root, 1.0 m
   *  above a thing's base), mm (the takes' units); null when it is none or the copy cannot place it. */
  private toward(target: string | null | undefined): [number, number, number] | null {
    const n = target ? this.nodes.get(target) : undefined, w = target ? this.world(target) : null;
    return w ? [w.p[0] / 1000, w.p[2] / 1000, w.p[1] / 1000 + (n && isBody(n) ? 1400 : 1000)] : null;
  }

  /** #8301: contact point `contact` of thing `target` where it stands now, world mm `[x, z, y]` (the takes' units), from
   *  the point its kind's entry declares (`points`, role contact: a creator's definition in the stream, else the content
   *  kinds the page has); null when the page has no such point or cannot place the thing. */
  private touchOf(target: string, contact: string): [number, number, number] | null {
    const n = this.nodes.get(target);
    if (!n) return null;
    const p = this.pointsOf(n.kind).get(contact), at = p?.role === 'contact' ? p.at : null;
    const k = 1000 * timesOf(n);
    return at ? this.worldMm(target, [at[0] * k, at[1] * k, at[2] * k]) : null;
  }

  /** How large thing `n` is, mm: its kind's own measures (`kind`: of the one it borrows) at its own size. */
  private measured(n: { kind: string; scale?: number }, kind = n.kind): [number, number, number] | undefined {
    const size = this.kindBounds.get(kind) ?? this.kindBounds.get(kind.split('@')[0]), k = timesOf(n);
    return size && k !== 1 ? [size[0] * k, size[1] * k, size[2] * k] : size as [number, number, number] | undefined;
  }

  /** The points a kind's entry declares (a creator's definition in the stream, else the content kinds the page has), mm
   *  in its frame, by name; none from a malformed entry. */
  private pointsOf(kind: string): Map<string, { role: string; at: [number, number, number] }> {
    let points = this.kindContacts.get(kind);
    if (points === undefined) {
      const bytes = this.kindEntryBytes.get(kind) ?? kindEntry(kind.split('@')[0]);
      points = new Map();
      try {
        const e = bytes ? JSON.parse(new TextDecoder().decode(bytes)) as { points?: Record<string, { role?: string; at_mm?: unknown }> } : null;
        for (const [name, p] of Object.entries(e?.points ?? {})) {
          if (typeof p?.role === 'string' && Array.isArray(p.at_mm) && p.at_mm.length === 3 && p.at_mm.every(Number.isFinite)) points.set(name, { role: p.role, at: p.at_mm as [number, number, number] });
        }
      } catch { /* a malformed entry declares no points */ }
      if (bytes) this.kindContacts.set(kind, points); // (#8653: the content kinds can come after the first take: asked again till then)
    }
    return points;
  }

  /** #10093: what a kind's entry says of its ride (as `pointsOf`: asked again till the page has the entry). */
  private rideOf(kind: string): RideFacts | null {
    const known = this.kindRides.get(kind), bytes = known === undefined ? this.kindEntryBytes.get(kind) ?? kindEntry(kind.split('@')[0]) : undefined;
    if (known !== undefined || !bytes) return known ?? null;
    let ride: RideFacts | null = null;
    try { ride = rideFacts(JSON.parse(new TextDecoder().decode(bytes))); } catch { /* a malformed entry has no ride */ }
    this.kindRides.set(kind, ride);
    return ride;
  }

  /** #10758: whether a kind's entry says that somebody drives it, from which place (as `rideOf`: asked again till the page has it). */
  private driveOf(kind: string): boolean {
    const known = this.kindDrives.get(kind), bytes = known === undefined ? this.kindEntryBytes.get(kind) ?? kindEntry(kind.split('@')[0]) : undefined;
    if (known !== undefined || !bytes) return known ?? false;
    let drive = false;
    try { drive = typeof JSON.parse(new TextDecoder().decode(bytes))?.vehicle?.drive === 'string'; } catch { /* a malformed entry is driven by nobody */ }
    this.kindDrives.set(kind, drive);
    return drive;
  }

  /** #8364: where a hand holds thing `id` so that the thing does not move as it goes into or out of the hand, world mm
   *  `[x, z, y]` at time `t`: the grip its kind declares (its one `grip` point) where the thing is, less
   *  where the world has it in the hand (`inHand`, µm in the body's frame, turned as the body `holder` is). One held on both
   *  sides, or by its middle: where the hand of `slot` has it (held-hold.ts, as the picture in the hand). */
  private gripAt(id: string, holder: string, inHand: [number, number, number], t: number, slot: number | null | undefined): [number, number, number] | null {
    const n = this.nodes.get(id), b = this.world(holder, 0, t);
    if (!n || !b) return null;
    // #11542: a kind with no entry of its own is held as the one it borrows (field 27: a Mars cup's `eden:cup`), as it is drawn (creator-kinds.ts)
    const lent = n.fields?.[27], kind = typeof lent === 'string' && !this.kindEntryBytes.has(n.kind) && !kindEntry(n.kind.split('@')[0]) ? lent : n.kind;
    const m = 1000 / timesOf(n), grips = [...this.pointsOf(kind).values()].filter((p) => p.role === 'grip').map((p): HoldPoint => [p.at[0] / m, p.at[1] / m, p.at[2] / m]);
    const size = this.measured(n, kind), [w, h, d] = (size ?? []).map((v) => v / 1000);
    const box = size && { min: [-w / 2, 0, -d / 2] as const, max: [w / 2, h, d / 2] as const }, hold = holdOf(kind === n.kind ? grips : lentGrips(grips, box), box), hand = handIn(this.tracks.get(holder)?.drawn?.drawn.look, slot);
    const g = (hold.pair && hand ? hold.pair[hand === 'left' ? 0 : 1] : hold.grip).map((v) => v * 1000);
    const at = this.worldMm(id, [g[0] * 1000, g[1] * 1000, g[2] * 1000], t), off = rotate(b.q, inHand);
    return at ? [at[0] - off[0] / 1000, at[1] - off[2] / 1000, at[2] - off[1] / 1000] : null;
  }

  /** #8364: the takes and puts of a part, by the world's own time of each (its transfer records), read before its
   *  records are in: a thing whose frame was or now is a body's hand, with where its holder's hand meets it. A take's
   *  thing is met where it rests until then; a put's is met where it rests from then (`landed`, once the records are in).
   *  #8850 `steps`: the records of a part that do not say it all (`quickTransfers`). The copy and what each body holds
   *  follow each change at its own time, so every one is drawn, and met where the thing then is. One not in the copy (new,
   *  or back in the world) has no rest to be met at: only when it is in the hand. #8874: it is in the copy from its first
   *  change on, as its record has it, so a hand it leaves in the same part held it until then. */
  private handChanges(changes: readonly CarryChange[], steps?: readonly NodeRec[] | null): HandChange[] {
    const out: HandChange[] = [];
    for (const c of changes) {
      const r = steps?.find((x) => x.id === c.node), n = this.nodes.get(c.node) ?? (r && { ...r, parent: null });
      if (!c.pose || (n && isBody(n))) continue;
      const from = n?.parent && this.tracks.has(n.parent) ? n.parent : null, to = this.tracks.has(c.pose.parent) ? c.pose.parent : null;
      // a hand to another hand: each is a change of its own (a put from the one, a take into the other)
      const meet = from && to && to !== from ? this.handsMeet(from, to, c.at) : null;
      if (to && to !== from) {
        const touch = meet?.[1] ?? this.gripAt(c.node, to, c.pose.pos, c.at, c.pose.slot);
        out.push({ node: c.node, at: c.at, body: to, slot: c.pose.slot, take: true, touch, ...(meet ? { given: true } : touch ? { shape: this.handleOf(c.node, touch, c.at) } : {}) });
      }
      if (from && to !== from) out.push({ node: c.node, at: c.at, body: from, slot: n!.slot, take: false, touch: meet?.[0] ?? null, inHand: n!.pos, ...(meet ? { given: true } : {}) });
      if (!steps || !n) continue;
      this.nodes.set(c.node, { ...n, ...c.pose });
      if (from === to) continue;
      if (from) { const put = out.at(-1)!; put.touch = meet?.[0] ?? this.gripAt(c.node, from, n.pos, c.at, n.slot); if (put.touch && !meet) put.shape = this.handleOf(c.node, put.touch, c.at); this.letGo(c.node, c.at); }
      if (to) { this.heldBy.set(c.node, to); inTime(this.tracks.get(to)!.held, { at: c.at, prop: propOf(n.kind) }); }
      this.observeHeld(c.at);
    }
    return out;
  }

  /** #11237: where the giver's hand and the taker's are when a thing goes from the one into the other at `t`, world mm `[x, z, y]`.
   *  The world keeps a held thing at its holder's own point, on the ground: no place for a hand to go to. So they meet halfway
   *  between the two, at the height the two hold a hand out (MEET_UP), each on its own side of the thing. A listed stand-in:
   *  the world says who gives, who takes and when. Null while the page has not placed them both. */
  private handsMeet(giver: string, taker: string, t: number, meet = MEET_UP): [giver: [number, number, number], taker: [number, number, number]] | null {
    const [a, b] = [giver, taker].map((id) => {
      const track = this.tracks.get(id), p = track && positionAt(track.samples, t), seat = track?.samples.filter((s) => s.at <= t).at(-1)?.seat, tall = tallOf(track?.drawn?.drawn.look);
      const how = seat && !seat.ride ? 'sits' : 'stands', over = p && p[1] + (how === 'sits' ? seat!.height : 0);
      return p && { x: p[0], z: p[2], up: over! + meet[how] * tall, top: over! + HAND_TOP[how] * tall };
    });
    if (!a || !b) return null;
    const dx = b.x - a.x, dz = b.z - a.z, side = Math.min(0.5, meet.side / (Math.hypot(dx, dz) || 1)), up = Math.min((a.up + b.up) / 2, a.top, b.top);
    const on = (k: number): [number, number, number] => [a.x + dx * k, a.z + dz * k, up];
    return [on(0.5 - side), on(0.5 + side)];
  }

  /** #8364: each take's and put's reach on its holder's track, and the chunks it falls in made again (a reach starts
   *  before the part that names its moment is read). */
  private reach(changes: readonly HandChange[]): void {
    for (const h of changes) {
      const t = this.tracks.get(h.body);
      const touch = h.touch ?? (h.inHand && this.gripAt(h.node, h.body, h.inHand, h.at, h.slot));
      const shape = h.given || !touch ? null : h.shape ?? (h.take ? null : this.handleOf(h.node, touch, h.at));
      if (!t || !touch) continue;
      const g = reachAt(h.at, touch, h.slot, h.given, shape);
      addGesture(t.gestures, g);
      for (let from = Math.floor(g.start / TICK_US / this.chunk) * this.chunk; from * TICK_US < g.end; from += this.chunk) if (this.built.has(from) && !this.assumed.has(from)) this.stale.add(from);
    }
  }

  /** #11415: of a thing whose one grip stands out at its side as it rests upright at `t` (a cup by its handle), its shape for the hand
   *  that goes there (take-gestures.ts `Shape`). A flat or a long thing is taken from above, as it was: of a narrow one held off its
   *  middle (a bowl by its rim) only the middle, its side 0, which says the way it stands; null for any other. */
  private handleOf(id: string, touch: [number, number, number], t: number): Shape | null {
    const n = this.nodes.get(id), size = n && this.measured(n), at = size && this.worldMm(id, [0, 0, 0], t), top = size && this.worldMm(id, [0, size[1] * 1000, 0], t);
    if (!size || !at || !top) return null;
    const [w, h, d] = size, half = Math.min(w, d) / 2, up = top[2] - at[2], out = Math.hypot(touch[0] - at[0], touch[1] - at[1]);
    const stands: Shape | null = w < 300 && out >= 10 && up > 0.98 * h ? [at[0], at[1], 0, top[2]] : null;
    if (half >= 150 || h <= half || Math.max(w, d) >= 4 * half || up <= 0.98 * h || top[2] - touch[2] >= 120) return stands;
    // a size that has the handle in it (Eden's cup of coffee) does not say where the side is: a point its kind names on the rim does
    const k = timesOf(n), side = out >= half + 10 ? half : Math.min(...[...this.pointsOf(n.kind).values()].filter((p) => p.role === 'contact' && p.at[1] * k > 0.95 * h).map((p) => Math.hypot(p.at[0], p.at[2]) * k).filter((r) => r > 20));
    return out >= side + 10 ? [at[0], at[1], side, top[2]] : stands;
  }

  /** #8301: point `at` (µm in node `on`'s frame) in the world at time `t`, mm `[x, z, y]` (the takes' units); null when
   *  the copy cannot place the node. */
  private worldMm(on: string, at: [number, number, number], t?: number): [number, number, number] | null {
    const w = this.world(on, 0, t);
    if (!w) return null;
    const r = rotate(w.q, at);
    return [(w.p[0] + r[0]) / 1000, (w.p[2] + r[2]) / 1000, (w.p[1] + r[1]) / 1000];
  }

  /** #8127: whether the world started this move on its own beat because the body is a member of something: its run is an
   *  activity's node (`<hex>.<n>`; a form's run is a plain number), or the body has a role (a kind's own public link) on
   *  the thing it stands in. Never by the record's start: the world writes a long move's record again at a repeat, off
   *  the beat, and a page opened midway has only that one. A run once so stays so, its record written again after
   *  the body left the role included. */
  private memberMove(m: { body: string; start: number; run?: string }, before: readonly BeatGesture[]): boolean {
    if (m.run?.includes('.') || (m.run !== undefined && before.some((g) => g.run === m.run && g.onBeat))) return true;
    const n = this.nodes.get(m.body);
    return !!n?.parent && !!n.links?.some(([type, thing]) => thing === n.parent && !type.startsWith('souls:'));
  }

  /** The side of a rally a place belongs to, by the entry the thing borrows (field 27) or its own: also where the world has the places' own rows. */
  private exchangePlace(n: NodeRec, slot: number) {
    for (const kind of [n.fields?.[27], n.kind]) {
      const places = typeof kind === 'string' ? this.kindSlots.get(kind) ?? this.kindSlots.get(kind.split('@')[0]) : undefined;
      if (places) return (places as BodyPlace[]).find((s) => s.row[0] === slot)?.exchange;
    }
    return undefined;
  }

  // Public roles bind the two ends. Never infer a shot from occupying a place.
  private observeExchanges(at: number) {
    const pairs = new Map<string, { id: string; role: string; turn: number; count: number }[]>();
    for (const [id, track] of this.tracks) {
      const body = track.node;
      if (!body?.parent || body.slot == null || track.gone != null) continue;
      const host = this.nodes.get(body.parent), slot = host && this.exchangePlace(host, body.slot);
      if (!slot || !host?.fields || typeof host.fields[slot.turn] !== 'string') continue;
      // Others may stand on the same court without a ball: whoever holds a role there that is not this place's own is not in the rally.
      const roles = body.links?.filter(([, thing]) => thing === body.parent).map(([type]) => type.split('@')[0].split(':').pop());
      if (roles?.length && !roles.includes(slot.role)) continue;
      const pair = pairs.get(body.parent) ?? [];
      pair.push({ id, ...slot });
      pairs.set(body.parent, pair);
    }
    const seen = new Set<string>();
    for (const [host, pair] of pairs) {
      if (pair.length !== 2 || pair[0].role === pair[1].role) continue;
      const fields = this.nodes.get(host)?.fields;
      const current = fields?.[pair[0].turn], count = fields?.[pair[0].count] ?? 0;
      if (typeof current !== 'string' || (typeof count !== 'number' && typeof count !== 'bigint')) continue;
      const state = { turn: current.split('@')[0].split(':').pop(), strokes: Number(count) };
      if (!Number.isSafeInteger(state.strokes) || state.strokes < 0 || !pair.some(p => p.role === state.turn)) continue;
      for (const [i, {id, role}] of pair.entries()) {
        const t = this.tracks.get(id)!, other = pair[1-i].id, a = this.world(id), b = this.world(other);
        if (!a || !b) continue;
        seen.add(id);
        const log = t.exchanges ??= [];
        let cursor = log.length;
        while (cursor > 0 && log[cursor - 1].at >= at) cursor--;
        const prev = log[cursor - 1], ready = role === state.turn;
        if (log[cursor]?.at === at) log.splice(cursor, 1);
        if (prev?.other === other && prev.host === host && prev.count === state.strokes && prev.ready === ready) continue;
        const same = prev && prev.other === other && prev.host === host && prev.at < at;
        const hit = same && prev.ready && !ready && prev.count + 1 === state.strokes;
        // The last flight is still arriving during the next player's backswing.
        // Retain its time only across two consecutive certified strokes.
        const arriving = same && !prev.ready && ready && prev.count + 1 === state.strokes ? prev.contact : undefined;
        inTime(log, { at, host, other, count: state.strokes, ready,
          yaw: Math.atan2(b.p[2] - a.p[2], b.p[0] - a.p[0]), ...(hit ? { contact: at + 550_000 } : {}),
          ...(arriving !== undefined ? { arriving } : {}) });
      }
    }
    for (const [id,t] of this.tracks) if (!seen.has(id) && t.exchanges?.at(-1)?.other)
      inTime(t.exchanges, { at, other: '', host: '', count: 0, ready: false, yaw: 0 });
  }

  /** `t` (world time µs): a node on a course is where its course has it then (K4); without, where it was placed. */
  private world(id: string | null, depth = 0, t?: number, frame = (up: string | null) => this.world(up, depth + 1, t)): Mat | null {
    if (id === null) return { p: [0, 0, 0], q: [1, 0, 0, 0] };
    const n = this.nodes.get(id);
    if (!n || depth > 32) return null;
    const up = this.inSlot(frame(n.parent), n.parent, n.slot, t);
    if (!up) return null;
    const q: Mat['q'] = (t !== undefined && this.courseTurn(n, t)) || [n.rot[0] / Q, n.rot[1] / Q, n.rot[2] / Q, n.rot[3] / Q], r = rotate(up.q, (t !== undefined && this.coursePos(n, t)) || n.pos);
    return { p: [up.p[0] + r[0], up.p[1] + r[1], up.p[2] + r[2]], q: mul(up.q, q) };
  }

  private keepLeaves(more: Record<string, number> | undefined): void {
    for (const [id, at] of Object.entries(more ?? {})) this.leaves.set(id, at);
  }

  /** First-day round 4: the whole seconds from world time `t` until the thing on a course that body `body` rides takes
   *  off, while it waits at its stop (where it was placed, its own loop's first station); undefined otherwise. Right after
   *  boarding a balloon waits out its boarding window, and the page said "Riding" over a basket still on the grass. */
  private takesOffIn(body: string, t: number): number | undefined {
    const on = this.nodes.get(this.nodes.get(body)?.parent ?? '');
    const leaves = on?.course ? this.leaves.get(on.id) : undefined;
    if (!on || leaves === undefined || !(leaves > t)) return undefined;
    const p = this.coursePos(on, t);
    if (!p || Math.hypot(p[0] - on.pos[0], p[1] - on.pos[1], p[2] - on.pos[2]) > AT_STOP_UM) return undefined;
    return Math.ceil((leaves - t) / 1_000_000);
  }

  /** #10179: keeps where the things the world itself moves are, each in its parent's frame and as its kind's entry says it
   *  looks. */
  private keepMoved(more: MovedRows | undefined): void { this.movers.keep(more, (id) => this.movedOn(id)); }

  private movedOn(id: string): MovedOn | null {
    const n = this.nodes.get(id), frame = n && this.world(n.parent);
    if (!n || !frame) return null;
    const on = n.parent, under = [...this.above(on)], goes = under.some((u) => u.course), look = movedLook(n.kind, this.kindEntryBytes.get(n.kind) ?? kindEntry(n.kind.split('@')[0]));
    // what it stands on is under way, or was till just now: it goes along
    const ride = goes || under.some((u) => this.places.has(u.id) || u.slot !== null && this.places.has(seatKey(u.parent ?? '', u.slot)));
    return { frame, look, in: on, floor: goes || onAFloor(on, (p) => this.nodes.get(p)), placed: !!n.roam?.stands, ...(ride ? { ride: (t: number) => this.world(on, 0, t) } : {}) };
  }

  /** What node `id` is in, itself first. */
  private *above(id: string | null): Generator<NodeRec> {
    for (let n = id === null ? undefined : this.nodes.get(id), d = 0; n && d < 32; n = n.parent === null ? undefined : this.nodes.get(n.parent), d++) yield n;
  }

  /** #10179: with `nodes` changed from world time `from` to `to`, what stands on one of them is where that is now. */
  private carryMoved(nodes: readonly NodeRec[], from: number, to: number): void {
    if (!this.movers.size || !nodes.length) return;
    const changed = new Set(nodes.map((n) => n.id));
    for (const id of this.movers.ids()) {
      if (![...this.above(this.nodes.get(id)?.parent ?? null)].some((u) => changed.has(u.id))) continue;
      const is = this.movedOn(id);
      if (is) this.movers.carried(id, is.ride ? from : to, is); // one that sets out stands at its landing till it does
    }
  }

  /** Where node `n`'s course has it at world time `t` (µm, its parent's frame); null with no course or no reader yet. */
  private coursePos(n: NodeRec, t: number): [number, number, number] | null {
    if (!n.course) return lastWay(this.places.get(n.id), t);
    const posted = placeAt(this.places.get(n.id), t);
    if (posted) return posted;
    const read = this.courseAt;
    if (!read) return null;
    try { const v = read(n.course, BigInt(Math.floor(t))); return [Number(v[0]), Number(v[1]), Number(v[2])]; } catch { return null; }
  }

  /** #4932: how node `n` is turned at world time `t` by a course that says its headings, in its parent's frame; null
   *  where it is turned as it was placed. */
  private courseTurn(n: NodeRec, t: number): Mat['q'] | null {
    const flat = this.places.get(facingKey(n.id));
    if (!flat || !n.turns && !lastWay(flat, t)) return null;
    const yaw = facingAt(flat, t);
    return yaw === null ? null : [Math.cos(yaw / 2), 0, Math.sin(yaw / 2), 0];
  }

  /** N14: where slot `slot` of node `id`, a ride's seat that moves with its cabin, is at world time `t` (µm, the node's
   *  frame): from its posted places, else its course read directly; null with no course or no reader yet. */
  private seatPos(id: string, slot: number, t: number): [number, number, number] | null {
    const course = this.nodes.get(id)?.seats?.[slot];
    if (!course) return null;
    const posted = placeAt(this.places.get(seatKey(id, slot)), t);
    if (posted) return posted;
    const read = this.courseAt;
    if (!read) return null;
    try { const v = read(course, BigInt(Math.floor(t))); return [Number(v[0]), Number(v[1]), Number(v[2])]; } catch { return null; }
  }

  /** #6812: the things whose seats move with their cabins round a ring, by the page's entity id (as `things` keys their
   *  cabins): node id and its moving seats' slot numbers. */
  private rings: Map<string, { id: string; slots: number[] }> | null = null;
  private seatRings(): Map<string, { id: string; slots: number[] }> {
    // asked each frame: made again only when the copy's nodes change, and while a ring's thing is not yet keyed
    if (this.rings && (!this.thingKey || [...this.rings.values()].every((r) => this.nodes.get(r.id)?.origin || this.thingKeys.has(r.id)))) return this.rings;
    const out = new Map<string, { id: string; slots: number[] }>();
    for (const n of this.nodes.values()) {
      if (!n.seats || isBody(n)) continue;
      const slots = Object.keys(n.seats).map(Number).filter((slot) => this.slotRow(n, slot));
      if (slots.length < 3) continue;
      out.set(this.pageKey(n), { id: n.id, slots });
    }
    return (this.rings = out);
  }

  /** The page's entity id for thing `n` (the layer's thing it draws): `thingKey`'s answer by its origin or where it was
   *  placed, kept once known; else the layer's own name for its node (entity-id.ts `layerId`): the past's bridge has no
   *  `thingKey`, and a creator's thing that is driven then stands elsewhere today. */
  private pageKey(n: NodeRec): string {
    let key = this.thingKeys.get(n.id);
    if (!key && this.thingKey) {
      const home = this.world(n.id);
      key = home ? this.thingKey(n.origin, [home.p[0] / 1e6, home.p[1] / 1e6, home.p[2] / 1e6]) : undefined;
      if (key) this.thingKeys.set(n.id, key);
    }
    return key ?? layerId(n);
  }

  /** #11025: each ring of seats as this copy has it, for a past window to keep (history.ts): its thing's entity id and node, and
   *  where its seats were declared (µm), by slot. */
  ringsHeld(): { entity: string; id: string; rests: Map<number, [number, number, number]> }[] {
    return [...this.seatRings()].map(([entity, { id, slots }]) => ({ entity, id, rests: new Map(slots.map((slot) => {
      const row = this.slotRow(this.nodes.get(id), slot)!; return [slot, [row[1] * 1000, row[2] * 1000, row[3] * 1000]]; })) }));
  }

  /** #6812: the turn of thing `entity`'s ring of seats at world time `t`: from their declared points to where their
   *  courses have them (seat-turns.ts `ringTurn`); null when the world moves none of its seats round a ring. */
  seatTurn(entity: string, t: number): SeatTurn | null {
    const ring = this.seatRings().get(entity), n = ring && this.nodes.get(ring.id);
    if (!ring || !n) return null;
    const rests: [number, number, number][] = [], now: [number, number, number][] = [];
    for (const slot of ring.slots) {
      const row = this.slotRow(n, slot), at = this.seatPos(ring.id, slot, t);
      if (!row || !at) return null;
      rests.push([row[1] * 1000, row[2] * 1000, row[3] * 1000]); now.push(at);
    }
    return ringTurn(rests, now);
  }

  /** #6812: how high a seat that moves with its cabin is over the cabin's floor: the lowest of its ride's moving seats'
   *  declared heights (where its riders board), the same at every point of its course. A seat's own declared height is
   *  where it is at rest, not over the floor it is carried on (a big wheel's top gondola is 27 m up). Where the entry says
   *  how high a rider's feet rest, that is the floor (#11183). */
  private movingSeatHeight(n: NodeRec, slot: number): number | undefined {
    if (!n.seats?.[slot]) return undefined;
    const heights = Object.keys(n.seats).flatMap((s) => { const row = this.slotRow(n, Number(s)); return row ? [row[2] - (this.declaredSlot(n, Number(s))?.feet ?? 0)] : []; });
    return heights.length ? Math.max(0, Math.min(...heights)) : undefined;
  }

  /** Whether node `id` or a frame above it is on a course (it moves with no sample of its own); with `slot`, also
   *  whether that slot of `id` is a seat that moves with its cabin (N14). */
  private onCourseFrame(id: string | null, slot: number | null = null): boolean {
    if (id !== null && slot !== null && this.nodes.get(id)?.seats?.[slot]) return true;
    for (let n = id ? this.nodes.get(id) : undefined, d = 0; n && d < 32; n = n.parent ? this.nodes.get(n.parent) : undefined, d++) if (n.course) return true;
    return false;
  }

  /** K4: the things on a course (a balloon), each where its course has it, as the takes carry them; keyed by the old
   *  page's entity id (the node's `origin`) where it has one, so the layer that draws it and the camera find it. */
  private things(): Thing[] {
    const out: Thing[] = [], goes = (n: NodeRec) => !!n.course || this.places.has(n.id);
    // #11015: and what stands in or on one (a loaf in a bicycle's basket) goes with it; not what its rider holds. By its frame,
    // whose answer is kept: most things of a world stand in a few
    const takes = new Map<string, boolean>();
    const along = (id: string | null, d = 0): boolean => {
      if (id === null || d > 32) return false;
      let is = takes.get(id);
      if (is === undefined) { const f = this.nodes.get(id); takes.set(id, is = !!f && !isBody(f) && (goes(f) || along(f.parent, d + 1))); }
      return is;
    };
    for (const n of this.nodes.values()) {
      const own = goes(n);
      if (!own && !along(n.parent) || isBody(n)) continue;
      const id = n.id;
      const plain = n.kind.split('@')[0].split(':').pop()!;
      const entity = this.pageKey(n);
      if (!own || n.turns || this.places.has(facingKey(id))) isDriven(entity);
      // #10758: a boat's course says no headings (it lies as it was moored): it is driven once it is away from its mooring
      const rowed = (t: number) => { const p = n.course && !n.turns && this.driveOf(n.kind) ? this.coursePos(n, t) : null; if (p && Math.hypot(p[0] - n.pos[0], p[1] - n.pos[1], p[2] - n.pos[2]) > MOORED) isDriven(entity); };
      out.push({ entity, label: n.name ?? plain.replace(/_/g, ' '), def: plain, carrier: own,
        at: (t) => { rowed(t); const w = this.world(id, 0, t); return w ? { p: [w.p[0] / 1000, w.p[1] / 1000, w.p[2] / 1000], yaw: -2 * Math.atan2(w.q[2], w.q[0]) } : null; } });
    }
    // N14: each seat of a ride that moves with its cabin, a cabin the page draws where the seat's course has it (its
    // rider sits in it, `sample`); keyed by the ride's entity id and the slot.
    for (const n of this.nodes.values()) {
      if (!n.seats || isBody(n)) continue;
      const id = n.id, plain = n.kind.split('@')[0].split(':').pop()!, slots = Object.keys(n.seats).map(Number);
      // #11632: an entry the page has and that names no ride: the thing was built by an older revision of its kind (Eden's
      // sailboats, whose seats still go between two landings), and it is nothing one rides in a cabin
      const ride = this.rideOf(n.kind), none = ride === null && this.kindRides.has(n.kind);
      const def = !none && needsCar(ride, slots.flatMap((slot) => this.slotRow(n, slot)?.[2] ?? [])) ? CABIN : OWN_SEAT;
      for (const slot of slots) {
        // its floor under the seat, where its rider's feet are (`sample`)
        const under = this.movingSeatHeight(n, slot) ?? seatOf(n.kind, n.slots?.find((x) => x[0] === slot)).height;
        out.push({ entity: `${n.origin ?? entityOf(id)}#cabin-${slot}`, label: `${n.name ?? plain.replace(/_/g, ' ')} cabin`, def, carrier: true,
          at: (t) => { const w = this.inSlot(this.world(id, 0, t), id, slot, t); return w ? { p: [w.p[0] / 1000, w.p[1] / 1000 - under, w.p[2] / 1000], yaw: -2 * Math.atan2(w.q[2], w.q[0]) } : null; } });
      }
    }
    return out;
  }

  /** The places a thing's entry declares, and that entry's size. As the world has it (import-eden `slots_on`): a thing with no places of its
   *  own that borrows an entry (field 27: a ride drawn its own way) has that one's; without them everybody in it stood on its middle. */
  private placesOf(n: NodeRec): [BodyPlace[] | undefined, number[] | undefined] {
    const lent = n.slots?.length ? undefined : n.fields?.[27], of = <T>(m: Map<string, T>, kind: string) => m.get(kind) ?? m.get(kind.split('@')[0]);
    const kind = typeof lent === 'string' && of(this.kindSlots, lent) ? lent : n.kind;
    return [this.kindPlaces(n, kind), this.measured(n, kind)];
  }

  private readonly sizedPlaces = new WeakMap<BodyPlace[], Map<number, BodyPlace[]>>();
  /** The places kind `kind` declares, on thing `n`: at its own size where the thing has rows of its own, which are; in one without
   *  (a balloon on its course) the world takes the entry's places as they are. */
  private kindPlaces(n: NodeRec, kind = n.kind): BodyPlace[] | undefined {
    const own = this.kindSlots.get(kind) ?? this.kindSlots.get(kind.split('@')[0]), k = n.slots?.length ? timesOf(n) : 1; if (!own || k === 1) return own;
    const by = this.sizedPlaces.get(own) ?? this.sizedPlaces.set(own, new Map()).get(own)!;
    return by.get(k) ?? by.set(k, own.map((p) => placeTimes(p, k))).get(k);
  }

  private declaredSlot(n: NodeRec | undefined, slot: number | null): BodyPlace | undefined {
    return n && slot !== null ? this.placesOf(n)[0]?.find((s) => s.row[0] === slot) : undefined;
  }

  /** The world's own row of a place, else its entry's, laid on the outline a thing is placed on (as the world lays it). */
  private slotRow(n: NodeRec | undefined, slot: number | null): number[] | undefined {
    const own = n?.slots?.find((s) => s[0] === slot), declared = own && (own[4] || n!.outline || n!.fields?.[27]) ? undefined : this.declaredSlot(n, slot);
    // #11741: a place to lie on from before its kind said which way one lies there is turned as the entry says, as the world has it (`slot_yaw`)
    if (own) return declared?.posture === 'lie' && declared.row[4] ? [own[0], ...declared.row.slice(1, 5), ...own.slice(5)] : own;
    const row = declared?.row;
    return row && n?.outline ? rowOnOutline(row, n.outline, this.placesOf(n)[1]) : row;
  }

  /** A frame moved to its declared/recorded slot; slot yaw does not turn the child frame. */
  private inSlot(f: Mat | null, id: string | null, slot: number | null, t?: number): Mat | null {
    if (!f || slot === null || id === null) return f;
    // N14: a seat that moves with its cabin is where its course has it at `t`
    const run = t !== undefined ? this.seatPos(id, slot, t) : null;
    const s = this.slotRow(this.nodes.get(id), slot);
    if (!s && !run) return f;
    const r = rotate(f.q, run ?? [s![1] * 1000, s![2] * 1000, s![3] * 1000]);
    return { p: [f.p[0] + r[0], f.p[1] + r[1], f.p[2] + r[2]], q: f.q };
  }

  private recordStanding(id: string, at: number, free = false): void {
    const n = this.nodes.get(id), t = this.tracks.get(id);
    if (!n || !t) return;
    let heading: number | null = null;
    if (!free && this.declaredSlot(this.nodes.get(n.parent ?? ''), n.slot)?.posture === 'stand' && !this.onCourseFrame(n.parent, n.slot)) {
      // Final node poses in a part may be newer than an earlier sample within that same part.
      for (let p: NodeRec | undefined = n, depth = 0; p && depth <= 32; p = this.nodes.get(p.parent ?? ''), depth++) if (p.at !== null && p.at > at) return;
      // Occupying a slot resets body-local Q; its declared front is +Z turned by slot yaw, as for a seat.
      const frame = this.world(n.parent), half = (this.slotRow(this.nodes.get(n.parent ?? ''), n.slot)?.[4] ?? 0) / 1000 * Math.PI / 360;
      const forward = frame && rotate(mul(frame.q, [Math.cos(half), 0, Math.sin(half), 0]), [0, 0, 1]);
      if (forward && Math.hypot(forward[0], forward[2]) > 1e-9) heading = Math.atan2(forward[2], forward[0]);
    }
    const last = t.standing?.at(-1);
    if ((!last && heading === null) || last && (at < last.at || last.heading === heading)) return;
    const ordinary = facingHandoffs(t.samples, heading ?? 0, t.turns, t.standing, t.seatMoves, at, arrivals(t))(at)
      ?? motionAt(t.samples, at, heading ?? 0, t.turns, null, t.seatMoves).heading;
    const from = standingFacingAt(t.standing, at, ordinary) ?? ordinary;
    const record = { at, heading, from };
    if (last?.at === at) t.standing![t.standing!.length - 1] = record;
    else (t.standing ??= []).push(record);
  }

  /** A parent/local turn can change standing facing without a new position sample. */
  private standingChanged(nodes: readonly NodeRec[], at: number): void {
    if (!nodes.length) return;
    const changed = new Set(nodes.map(n => n.id));
    for (const [id, t] of this.tracks) {
      const n = this.nodes.get(id);
      if (!n || n.slot === null && t.standing?.at(-1)?.heading == null) continue;
      let changedAt = at, affected = false;
      for (let p: NodeRec | undefined = n, depth = 0; p && depth <= 32; p = this.nodes.get(p.parent ?? ''), depth++) {
        changedAt = Math.max(changedAt, p.at ?? at);
        if (changed.has(p.id)) affected = true;
      }
      if (affected) this.recordStanding(id, Math.max(changedAt, t.standing?.at(-1)?.at ?? at));
    }
  }

  /** One motion sample (µm, in `frame`'s frame) into the body's world track (mm); a sample in a frame the copy cannot
   *  place is not drawn. */
  private sample(id: string, frame: string, slot: number | null, at: number, pos: [number, number, number], ahead?: SeatMove): void {
    const into = Math.floor(at / TICK_US / this.chunk) * this.chunk;
    if (!ahead && this.built.has(into) && !this.assumed.has(into)) { this.view.lateSamples++; this.stale.add(into); }
    // K4: in a frame on a course (a balloon's rider) the body is where the course has its frame at each time
    const moving = this.onCourseFrame(frame, slot);
    const placeAt = (t?: number): [number, number, number] | null => {
      const f = this.inSlot(this.world(frame, 0, t), frame, slot, t);
      if (!f) return null;
      const r = rotate(f.q, pos);
      return [(f.p[0] + r[0]) / 1000, (f.p[1] + r[1]) / 1000, (f.p[2] + r[2]) / 1000];
    };
    const f = this.inSlot(this.world(frame, 0, moving ? at : undefined), frame, slot, moving ? at : undefined);
    if (!f) {
      this.view.unplaced++;
      const why = `${frame}${slot !== null ? `/${slot}` : ''}${this.nodes.has(frame) ? ' (a frame above it is not public)' : ' (not in the public copy)'}`;
      this.view.unplacedFrames = [...this.view.unplacedFrames.filter((x) => x !== why), why].slice(-16);
      return;
    }
    const r = rotate(f.q, pos);
    const p: [number, number, number] = [(f.p[0] + r[0]) / 1000, (f.p[1] + r[1]) / 1000, (f.p[2] + r[2]) / 1000];
    // A declared standing slot keeps its root; a seat/bed supplies the floor-relative root and seat height.
    const thing = slot !== null ? this.nodes.get(frame) : undefined;
    let seat: Seat | undefined;
    // a slot of a thing on a course is a ride's place: the body stands in it and rides (take-bodies.ts postureOf), unless its
    // entry says how a body is in it (#10758: whoever rows sits at the oars)
    if (thing) {
      const row = this.slotRow(thing, slot);
      const said = this.declaredSlot(thing, slot);
      seat = thing.course && !thing.turns && !(said && said.posture !== 'stand') ? { height: 0, lie: false, ride: true } : seatOf(thing.kind, row, said);
      // #6812: a seat carried round by its cabin is as high over the cabin's floor wherever it is
      const carried = seat && slot !== null ? this.movingSeatHeight(thing, slot) : undefined;
      if (seat && carried !== undefined) seat = { ...seat, height: carried };
      // #6812: a seat above what the seated pose reaches from the floor is drawn from a raised ground point, so the
      // body sits on the world's slot point with its feet off the floor (a carousel's horse), not on the floor under it
      if (seat && !seat.lie && !seat.ride && seat.height > SEAT_REACH) seat = { ...seat, height: SEAT_REACH };
      // #6812: the body is drawn in the drawn frame of the thing it is in (a moored boat's bob and roll)
      if (seat) { seat.in = this.pageKey(thing); seat.of = thing.kind; }
      if (seat) p[1] -= seat.height;
      // A sitter faces out of its seat: the thing's +z turned by the slot's yaw (as a stand point lies in front of it). So
      // does somebody lying (#10253): the feet that way and the head the other, whichever way it walked up
      if (seat && !seat.ride) {
        // #11118: a seat that moves has its turn from its kind's entry first: a ride placed before the entry said one keeps rows of its own without it
        const turn = (thing.seats?.[slot!] ? this.declaredSlot(thing, slot)?.row[4] : undefined) ?? row?.[4] ?? 0;
        const half = turn / 1000 * Math.PI / 360, out = rotate(mul(f.q, [Math.cos(half), 0, Math.sin(half), 0]), [0, 0, 1]);
        seat.heading = Math.atan2(out[2], out[0]);
        // #11303: and beside it is what whoever lies there took off
        const by = seat.lie && row && this.declaredSlot(thing, slot)?.by; if (by) { const x = by[0] / 1000 - row[1] / 1000, z = by[2] / 1000 - row[3] / 1000, s = Math.sin(half * 2), c = Math.cos(half * 2); seat.beside = [x * s + z * c, z * s - x * c]; }
        // #4932: whoever sits where the thing is driven from holds what it is steered by
        const declared = this.declaredSlot(thing, slot), high = seat.height;
        const from = (at: readonly number[]): [number, number, number] => [(at[2] - row![3]) / 1000, (at[1] - row![2] + high) / 1000, (row![1] - at[0]) / 1000];
        if (declared?.holds && row && !row[4]) {
          seat.holds = from(declared.holds);
          // #11076: and what is round there: its hands lie across it (hand-round.ts)
          if (declared.rounds) { const round = (x: Round | null): Round | null => x && { at: from(x.at), along: [x.along[2], x.along[1], -x.along[0]], r: x.r / 1000 }; seat.rounds = [round(declared.rounds[0]), round(declared.rounds[1])]; }
        }
        // #10414: and has its feet on the pedals, if the thing has any
        if (declared?.pedals && row && !row[4]) seat.pedals = { at: [from(declared.pedals[0]), from(declared.pedals[1])], of: [-row[3] / 1000, row[1] / 1000] };
        // #11068: and its hands on the two levers it is driven by, while it goes (levers.ts)
        if (declared?.levers && row) {
          const m = (at: readonly number[]) => [at[0] / 1000, at[1] / 1000, at[2] / 1000] as const, [a, b] = declared.levers;
          seat.levers = { at: [[m(a[0]), m(a[1])], [m(b[0]), m(b[1])]], seat: [row[1] / 1000, (row[2] - high) / 1000, row[3] / 1000, (row[4] ?? 0) / 180_000 * Math.PI], ...(declared.thick ? { r: declared.thick / 1000 } : {}), thing: frame, pulls: (t) => goesAt(this.places.get(frame), t) };
        }
        // #11134: and goes to and fro with it, if the place hangs, as far as there is room
        if (declared?.hang && row) {
          const h = declared.hang, side = Math.abs(Math.sin((row[4] ?? 0) / 180_000 * Math.PI)) > .7, aside = (h.axis === 'x') === side; let read = -1, was = SWUNG, now = SWUNG;
          seat.hang = { pivot: [h.pivot[0] / 1000, h.pivot[1] / 1000, h.pivot[2] / 1000], axis: h.axis, under: h.under / 1000, phase: startOf(`${thing.id}/${slot}`), ...(seat.holds && h.held ? { held: true as const } : {}), ...(aside ? { aside: true as const } : {}),
            // (what stands there is read again once a second of the world, not at each step; the room goes from what it was to that in this second, so a
            // thing put there or driven past does not make it jump)
            most: (t) => { const s = Math.floor(t / 1e6); if (s !== read) { const room = Math.min(SWUNG, this.roomToSwing(thing, h, aside)); was = read < 0 ? room : now; now = room; read = s; } const m = was + (now - was) * (t / 1e6 - s); return m < SWUNG ? m : Infinity; } };
        }
        // #4932: and turns with it once somebody drives it off, which writes no row of whoever sits in it
        // (from then on: also when it stands again and the ways it went are no longer kept)
        const out0 = rotate([f.q[0], -f.q[1], -f.q[2], -f.q[3]], out); let went = false;
        // #11118: and round with a ring that says how far its seat has turned (a merry-go-round's horse; a wheel's gondola says nothing)
        const round = facingKey(seatKey(frame, slot!));
        seat.turns = (t) => {
          went ||= this.places.has(facingKey(frame)); const w = went ? this.world(frame, 0, t) : null, yaw = facingAt(this.places.get(round), t);
          if (!w && yaw === null) return null;
          const o = rotate(w?.q ?? f.q, yaw === null ? out0 : rotate([Math.cos(yaw / 2), 0, Math.sin(yaw / 2), 0], out0)); return Math.atan2(o[2], o[0]);
        };
        if (this.places.has(round)) seat.heading = seat.turns(at) ?? seat.heading;
      }
    }
    // in a seat of a thing that stands it goes with it from when somebody drives it off, and stays with it after that
    let goes = moving;
    const on = moving || seat && !seat.ride ? (t: number) => { goes ||= this.places.has(frame); if (!goes) return null; const q = placeAt(t); if (q && seat) q[1] -= seat.height; return q; } : undefined;
    const t = this.tracks.get(id) ?? this.tracks.set(id, { samples: [], node: this.nodes.get(id) ?? null, gone: null, held: [], said: [], gestures: [] }).get(id)!;
    if (ahead) { if (seat?.lie || ahead.kind === 'sit' && seat && !seat.ride) ahead.goes = { at, p, seat, atSlot: true, ...(on ? { on } : {}) }; return; }
    const last = t.samples[t.samples.length - 1];
    // #7796, #7821: in any slot, a ride's included, the world holds the body at the slot's point, with no hover (takes.ts atSlotAt)
    const atSlot = slot !== null;
    if (last && at <= last.at) { if (at === last.at) { last.p = p; last.seat = seat; if (atSlot) last.atSlot = true; else delete last.atSlot; last.on = on; this.recordStandingSample(id, frame, slot, at); } return; }
    if (last?.seat && !seat) last.seat.left = last.seat.turns?.(at) ?? undefined;   // #4932: it gets up facing as it sat, not as it sat down
    t.samples.push({ at, p, ...(seat ? { seat } : {}), ...(atSlot ? { atSlot: true as const } : {}), ...(on ? { on } : {}) });
    this.recordStandingSample(id, frame, slot, at);
  }

  /** #11662: how high the feet rest of whoever sits in `thing`, world mm; undefined where its seats differ. */
  private floorIn(id: string, thing: string, m: SeatMove): number | undefined {
    const n = this.nodes.get(thing), own = { ...m }; let floor: number | undefined; if (!n || !this.world(thing, 0, m.start)) return undefined;
    for (const s of this.kindPlaces(n) ?? []) {
      if (s.posture !== 'sit') continue;
      delete own.goes; this.sample(id, thing, s.row[0], m.contact, [0, 0, 0], own); const at = (own as SeatMove).goes?.p[1]; if (at === undefined || floor !== undefined && Math.abs(at - floor) > 60) return undefined;
      floor ??= at;
    }
    return floor;
  }

  /** #11264: where body `id` goes over the edge of its lying place in `thing`: `by`, the point its entry has one stand at beside that place. The body
   *  itself may come from, and the world may set it down at `land`, further out than that. It is that point itself, if the body comes or goes another
   *  way or the entry has none. For who lies down also `goes`, the place: the nearest of the thing (a bed has two, each lain down in from its own
   *  side). The world says which only as it hands the body in, at the contact; until then it would be drawn walking on into the mattress. */
  private overEdge(id: string, thing: string, m: SeatMove, land: MoveRec['land'], climb: HoldClimb | null): HoldClimb | null {
    const n = this.nodes.get(thing), f = this.world(thing, 0, m.start), t = this.tracks.get(id), was = t?.samples[newestAt(t.samples, m.start)], at = was?.p; if (!n || !f || !at) return climb;
    // #11367: a place climbed into is got into from its top hold; the move said again, given up on the way, keeps the start it was given
    const before = t!.seatMoves?.find((x) => x.climbed?.said === m.start && x.kind === m.kind), rung = climb && m.cut === undefined && (m.kind === 'lie' || was!.seat?.lie) ? toTopHold(climb, m.kind === 'lie' ? null : m.contact) : null;
    if (before && !rung) {
      m.start = before.start; if (before.faces !== undefined) m.faces = before.faces; if (m.cut !== undefined) { m.cut = Math.max(m.cut, m.start); for (const d of before.climbed!.drawn) d.to = m.cut > m.start ? Math.min(d.to, m.cut + 1.5 * TICK_US) : d.from; }
      return (climb && toTopHold(climb, m.kind === 'lie' ? null : m.contact)?.climb) ?? climb;
    }
    const point = (w: Mat, p: readonly number[]) => { const v = rotate(w.q, [p[0], p[1], p[2]]); return [0, 1, 2].map((i) => (w.p[i] + v[i]) / 1e6) as [number, number, number]; };
    const down = land && this.world(land.on, 0, land.at), lands = land && down ? point(down, land.position) : null;
    let best = Infinity, goes: SeatMove['goes'], faces: number | undefined;
    for (const s of this.kindPlaces(n) ?? []) {
      // the world hands them the free one whose stand is nearest to them; who climbs, the one their line of holds ends at, wherever they came past
      if (s.posture !== 'lie' || m.kind === 'lie' && [...this.nodes.childrenOf(thing)].some((o) => o.id !== id && o.slot === s.row[0] && isBody(o))) continue;
      delete m.goes; this.sample(id, thing, s.row[0], m.contact, [0, 0, 0], m); if (!m.goes) continue;
      const { p, seat } = m.goes as WorldSample, stand = s.by && point(f, s.by.map((v) => v * 1000)), to = m.kind === 'lie' && stand ? stand.map((v) => v * 1000) : p;
      const off = m.kind === 'lie' && climb ? Math.hypot(...[p[0], p[1] + seat!.height, p[2]].map((v, i) => v - climb.line.at(-1)![i]))
        : (m.kind === 'lie' && s.climbed ? 1e6 : 0) + Math.hypot(to[0] - at[0], m.kind === 'rise' ? to[1] + seat!.height - at[1] - (was!.seat?.height ?? seat!.height) : 0, to[2] - at[2]); if (off >= best) continue;
      const other = m.kind === 'lie' ? [at[0] / 1000, at[1] / 1000, at[2] / 1000] as [number, number, number] : lands, out = (q: readonly number[]) => [q[0] - p[0] / 1000, q[2] - p[2] / 1000];
      const [a, b] = [stand && out(stand), other && out(other)];
      const along = a && b ? (a[0] * b[0] + a[1] * b[1]) / (Math.hypot(...a) * Math.hypot(...b)) : 1;
      // set down farther off than an edge can be: out by the place's own point, if that is on the same side
      const h = (seat!.edge ?? seat!.height) / 1000, far = m.kind === 'rise' && !!b && overAnEdge(h, 0) && !overAnEdge(h, Math.hypot(...b)), sameSide = along > (far ? 0 : .7);
      const by = rung ? rung.top.map((v) => v / 1000) as [number, number, number] : a && sameSide ? stand : other; if (!by) continue;
      best = off; m.by = by; faces = seat!.heading; goes = overAnEdge(rung ? (p[1] + seat!.height - rung.top[1]) / 1000 : (seat!.edge ?? seat!.height) / 1000, Math.hypot(...out(by))) ? m.goes : undefined;
    }
    if (rung && !goes) delete m.by;
    if (rung && goes) { // (what is drawn changes hands a tick after the contact, getting out; and getting in, the world hands them the place then)
      const p = [...goes.p] as [number, number, number], out = m.contact + 1.5 * TICK_US;
      m.climbed = { said: m.start, drawn: m.kind === 'lie' ? [{ from: rung.at + TICK_US / 2, to: out, p }] : [{ from: m.contact, to: out, p }, { from: out, to: rung.at, p: rung.top }] }; if (m.kind === 'lie') m.start = rung.at; }
    if (goes && m.kind === 'lie') m.goes = goes; else delete m.goes;
    if (faces !== undefined && m.kind === 'lie') m.faces = faces; // #11366: a flat place too: it turns to it as it goes down
    return m.climbed ? rung!.climb : climb;
  }

  /** #11213: a contact point behind or before a place that hangs goes with whoever is in it (hanging.ts `alongside`): the place whose way it lies on. */
  private alongOf(target: string, contact: string): Alongside | null {
    const n = this.nodes.get(target), w = n && this.world(target, 0), p = n && this.pointsOf(n.kind).get(contact); if (!w || !p) return null;
    const k = timesOf(n), m = p.at.map((x) => x * k / 1000) as [number, number, number], beside = (h: { axis: 'x' | 'z'; pivot: readonly number[] }) => Math.abs(h.axis === 'x' ? h.pivot[0] / 1000 - m[0] : h.pivot[2] / 1000 - m[2]);
    const slot = this.kindPlaces(n)?.filter((s) => s.hang).sort((a, b) => beside(a.hang!) - beside(b.hang!))[0], h = slot?.hang;
    return h && beside(h) < .3 ? { in: n.origin ?? entityOf(target), at: m, pivot: [h.pivot[0] / 1000, h.pivot[1] / 1000, h.pivot[2] / 1000], axis: h.axis, way: h.held ? SWUNG : ROCKED, seat: [slot.row[1] / 1000, slot.row[2] / 1000, slot.row[3] / 1000], faces: Math.round((h.axis === 'x' ? Math.cos : Math.sin)(slot.row[4] / 180_000 * Math.PI)), p: [w.p[0] / 1e6, w.p[1] / 1e6, w.p[2] / 1e6], yaw: 2 * Math.atan2(w.q[2], w.q[0]) } : null;
  }

  /** #11539: the seat of `thing` that body `id` goes to: the nearest free one of those that face as the world has turned the body for it, or of all, by which it sits down and turns from its start. The world says which
   *  only as it hands the body in, at the contact; until then it was drawn standing, its back to the seat it faces out of. A ride's place is none. */
  private seatAhead(id: string, thing: string, m: SeatMove): void {
    const n = this.nodes.get(thing), t = this.tracks.get(id), at = t && positionAt(t.samples, m.start); if (!n || !at) return;
    const taken = new Set([...this.nodes.childrenOf(thing)].flatMap((o) => o.id !== id && o.slot !== null && isBody(o) ? [o.slot] : [])), faces = t.turns?.filter((x) => x.at >= (m.from ?? m.start) && x.at <= m.contact).at(-1)?.to;
    let best = Infinity, goes: SeatMove['goes'];
    for (const s of this.kindPlaces(n) ?? []) {
      if (s.posture !== 'sit' || taken.has(s.row[0])) continue;
      delete m.goes; this.sample(id, thing, s.row[0], m.contact, [0, 0, 0], m); const to = m.goes as WorldSample | undefined; if (!to?.seat || to.seat.ride) continue;
      const heading = to.seat.heading, away = faces !== undefined && heading !== undefined && Math.cos(heading - faces) < .95;
      const off = Math.hypot(to.p[0] - at[0], to.p[1] - at[1], to.p[2] - at[2]) + (away ? 1e6 : 0); if (off < best) [best, goes] = [off, to];
    }
    if (goes) [m.goes, m.faces] = [goes, goes.seat!.heading]; else delete m.goes;
  }

  /** #11134: how far a place that hangs in `thing` may go, rad, for the things that stand about it: the nearest that is in its way,
   *  before or behind it, by its kind's measures; what hangs too comes to meet it, so the way between two is shared. What is round it or
   *  over it (its own frame, a roof, the ground it stands on) is not in its way. */
  private roomToSwing(thing: NodeRec, h: NonNullable<BodySlot['hang']>, aside: boolean): number {
    let most = Infinity; const back = [thing.rot[0] / Q, -thing.rot[1] / Q, -thing.rot[2] / Q, -thing.rot[3] / Q] as Mat['q'], along: 0 | 2 = h.axis === 'x' ? 2 : 0, over: 0 | 2 = h.axis === 'x' ? 0 : 2;
    for (const n of this.nodes.childrenOf(thing.parent)) {
      const size = n === thing || isBody(n) || n.slot !== null ? undefined : this.measured(n); if (!size || Math.abs(n.pos[0] - thing.pos[0]) > FAR_UM || Math.abs(n.pos[2] - thing.pos[2]) > FAR_UM) continue;
      const at: number[] = rotate(back, [n.pos[0] - thing.pos[0], n.pos[1] - thing.pos[1], n.pos[2] - thing.pos[2]]).map((v) => v / 1000), base = at[1], top = base + size[1];
      if (top < LOW_MM || base > h.pivot[1]) continue;
      const q = mul(back, [n.rot[0] / Q, n.rot[1] / Q, n.rot[2] / Q, n.rot[3] / Q]), x = rotate(q, [1, 0, 0]), z = rotate(q, [0, 0, 1]), half = (i: 0 | 2) => Math.abs(x[i]) * size[0] / 2 + Math.abs(z[i]) * size[2] / 2;
      const far = Math.abs(at[along] - h.pivot[along]), beside = Math.abs(at[over] - h.pivot[over]) - half(over); if (beside < 0 && far < half(along)) continue;
      const w = inTheWay(Math.max(0, beside) / 1000); if (w <= 0) continue;
      const room = (this.hangs(n) ? Math.min(far / 2, far - half(along)) : far - half(along)) / 1000, may = roomAngle(h.under / 1000, room, aside);
      most = Math.min(most, w >= 1 ? may : may + (SWUNG - Math.min(SWUNG, may)) * (1 - w));
    }
    return most;
  }
  /** Whether a place of `n` hangs. */
  private hangs(n: NodeRec): boolean { return !!(this.kindSlots.get(n.kind) ?? this.kindSlots.get(n.kind.split('@')[0]))?.some((s) => s.hang); }

  private recordStandingSample(id: string, frame: string, slot: number | null, at: number): void {
    const n = this.nodes.get(id);
    // A public free-frame sample is an explicit release even if this part's final node has reentered a slot.
    if (slot === null) { this.recordStanding(id, at, true); return; }
    // A live part's final record must not lend its facing to earlier samples in a different frame/slot.
    if (n?.parent === frame && n.slot === slot) this.recordStanding(id, at);
  }

  nativeBodies:ReadonlyMap<string,string>=new Map();
  private family: DefaultFamily | undefined;
  private bodies(): (Body & { node: string; description: string })[] {
    const out: (Body & { node: string; description: string })[] = [];
    let family: DefaultFamily | undefined; // #5068: the world node's own word on which slot of a default body is which hand
    for (const n of this.nodes.values()) if (n.parent === null && n.family) family = n.family;
    family = this.family = sameFamily(this.family, family);
    for (const [id, t] of this.tracks) {
      const n = this.nodes.get(id) ?? t.node;
      if (!n || !isBody(n)) continue;
      const w = this.nodes.has(id) ? this.world(id) : null;
      // The node's turn about +y as the old take's heading (the old model faces +x: heading = -rotation.y).
      const heading = w ? -2 * Math.atan2(w.q[2], w.q[0]) : 0;
      const { entity, soul, look, size } = keptLook(t, id, n, family, this.catalogue, () => ({ entity: entityOf(id), soul: soulIdOf(n.soul ?? id) }));
      // #8364: a reach is on the hand whose slot the world handed the thing into or out of, as the body's hands name it
      for (const g of t.gestures) {
        if (g.slot !== undefined && !g.hand) { const hand = handIn(look, g.slot); if (hand) g.hand = hand; }
        if (g.juggle?.slot !== undefined) g.juggle.hand = handIn(look, g.juggle.slot) ?? g.juggle.hand;
      }
      // (nobody's body is one the world has as a thing; a Soul's own kind of body is a Soul's, also while its link is not read)
      out.push({ node: id, entity, soul, ...(n.soul || /:body$/.test(n.kind.split('@')[0]) ? {} : { empty: true as const }), name: nameOf(id, n), description: n.description ?? '', samples: toItsLanding(toItsSeat(offTheLine(t.samples, t.seatMoves), t.seatMoves, t.holdClimbs, this.chunk > CHUNK), t.seatMoves), heading, ...(t.turns ? { turns: t.turns } : {}), held: t.held, said: t.said, gestures: t.gestures, ...(t.seatMoves ? { seatMoves: t.seatMoves } : {}), ...(t.holdClimbs ? { holdClimbs: t.holdClimbs } : {}),
        ...(t.standing ? { standing: t.standing } : {}), ...(t.onGround ? { onGround: t.onGround } : {}), ...(t.exchanges ? { exchanges: t.exchanges } : {}), ...(t.heldEntries ? { heldEntries: t.heldEntries } : {}), ...(t.plays ? { plays: t.plays } : {}), ...(t.consumes ? { consumes: t.consumes } : {}), ...(look ? { look } : {}), ...(t.gone !== null ? { until: t.gone } : {}), ...(size !== undefined ? { size } : {}) });
    }
    this.sitDown(out);
    this.nativeBodies=new Map(out.map(b=>[b.node,b.entity]));
    return out;
  }

  /** #11075: whether each sleeper has room to sit, and which way it faces then, chosen once a sleep, from what is around it then; who fell asleep first comes first. */
  private readonly rests = new Map<string, Rest>();
  private aboard(id: string): boolean {
    const on = this.nodes.get(id)?.parent ?? null;
    for (let n = this.nodes.get(on ?? ''), d = 0; n && d <= 32; n = this.nodes.get(n.parent ?? ''), d++) if (this.places.has(n.id)) return true;
    return this.onCourseFrame(on);
  }
  private sitDown(bodies: (Body & { node: string })[]): void {
    const asleep = bodies.flatMap((b) => sleepsOf(this.wound.get(b.node)).map((s) => ({ b, s, key: `${b.node} ${s.from}${b.look?.family === 'floater' ? ' floats' : ''}` }))).sort((a, c) => a.s.from - c.s.from || (a.b.node < c.b.node ? -1 : 1));
    const keep = new Set(asleep.map((x) => x.key)), stands = (b: Body, t: number) => { for (let k = b.samples.length - 1; k >= 0; k--) if (b.samples[k].at <= t) return b.samples[k]; return undefined; };
    for (const k of this.rests.keys()) if (!keep.has(k)) this.rests.delete(k);
    const faced = (b: Body, t: number) => motionAt(b.samples, t, b.heading, b.turns, null, b.seatMoves).heading;
    // #11440: the ground under it, mm: the world has a floating body at its hover, whose height its look names; in a seat or at a place, at that place's point
    const foot = (b: Body, x: WorldSample) => x.p[1] - (typeof b.look?.poseLift === 'number' && !x.seat && !x.atSlot ? 1000 * b.look.poseLift : 0);
    // one pass over the world, and only when somebody new has fallen asleep; a frame many things stand in is worked out once
    const frames = new Map<string | null, Mat | null>(), frame = (id: string | null) => { let f = frames.get(id); if (f === undefined) frames.set(id, f = this.world(id)); return f; };
    let things: ReturnType<typeof thingsOf> | null = null;
    for (const { b, s, key } of asleep) {
      let rest = this.rests.get(key); const x = stands(b, s.from) ?? b.samples[0];
      if (!rest) {
        if (!x) continue;
        // (#11275: who sat or lay on the ground already stays as it is)
        const sat = !x.atSlot && /^(sit-ground|lie-ground|lay-down)$/.test(groundAt(b.onGround, s.from) ?? '');
        rest = { ...s, sits: sat };
        if (!sat && !x.seat && !x.atSlot && !b.empty && !this.aboard(b.node)) { // (who fell asleep aboard rides on)
          const p: [number, number] = [x.p[0] / 1000, x.p[2] / 1000], inHand = (n: NearNode) => { for (let up = this.nodes.get(n.id), d = 0; up && d <= 32; up = this.nodes.get(up.parent ?? ''), d++) if (isBody(up)) return true; return false; };
          const around = aroundOf([p[0], foot(b, x) / 1000, p[1]], things ??= thingsOf(this.nodes.values(), (n) => this.world(n.id, 0, undefined, frame), (n) => this.measured(n)), (id) => this.nodes.get(id ?? ''), inHand);
          // (who came since has kept nobody standing: only where a body is known to have stood then)
          for (const o of bodies) { if (o.node === b.node) continue; const l = asleep.find((y) => y.b === o && y.s.from <= s.from && s.from < y.s.to), had = l && this.rests.get(l.key), at = stands(o, s.from) ?? (l && o.samples[0]);
            if (!at || Math.abs(foot(o, at) - foot(b, x)) > 1000 || Math.hypot(at.p[0] - x.p[0], at.p[2] - x.p[2]) > 3000) continue;
            (around.bodies ??= []).push(had?.sits ? bodyShape([at.p[0] / 1000, at.p[2] / 1000], had.faces!, roomOf(o.look, o.entity).asleep) : { at: [[at.p[0] / 1000, at.p[2] / 1000]], r: .3 }); }
          const faces = facesFor(p, faced(b, s.from), around, roomOf(b.look, b.entity)); if (faces !== null) rest = { ...rest, sits: true, faces };
        }
      }
      rest = { ...rest, to: s.to }; this.rests.set(key, rest); b.rests = [...b.rests ?? [], rest];
    }
    for (const b of bodies) { const own = b.rests ? turnsFor(b.rests, (t) => faced(b, t)) : []; if (own.length) b.turns = [...b.turns ?? [], ...own].sort((x, y) => x.at - y.at); }
  }

  /** #9657: the page calls this every 200 ms: while the world stands by its own word, its next chunk is made before the
   *  playhead comes to it, and no further than GO_ON_US past that word. `view.newestTo`, by which the page knows that the
   *  stream lives (stream-health.ts), is the world's word alone and never moves here. */
  goOn(): void {
    const t = this.view.takes;
    if (this.still && t.chunks.length && this.line(performance.now()) > t.serverTick) this.publish('on');
  }

  /** #9657: the page's own estimate of the world's tick, run on from the last chunk that came by whole chunks while the
   *  world stands: the picture's clock keeps its pace, whenever the edge's copies of its words come. */
  private line(now: number): number {
    const t = this.view.takes, on = Math.floor((now - t.receivedAt) * 1000 / TICK_US / this.chunk) * this.chunk;
    return Math.max(t.serverTick, Math.min(t.serverTick + on, chunkEnd(this.view.newestTo! + GO_ON_US, this.chunk) - this.chunk));
  }

  /** The furthest the playhead can be, a tick, within the chunks the page has. */
  private head(now: number): number {
    const t = this.view.takes, end = t.chunks.at(-1)?.toTick ?? -Infinity;
    return Math.min(end, this.view.back?.tick ?? t.serverTick + Math.min(2, Math.max(0, (now - t.receivedAt) / 1000)) / (TICK_US / 1e6) - t.playDelay);
  }

  /** Rebuilds the chunks the parts now cover in full; a chunk once whole is kept as it is. `why`: a part, a still world's
   *  word (its pointer moved its time on, #8093), the stream's state read anew, or the page going on by that word (#9657). */
  private publish(why: 'part' | 'word' | 'state' | 'on' | 'heard'): void {
    const to = this.view.newestTo;
    if (to === null) return;
    // A body's samples come at its turns and steps, not every tick: a chunk is made once the world is BEHIND_US past its
    // end, so the sample after it is in and a walking body is not held at its last one.
    const whole = chunkEnd(to - BEHIND_US, this.chunk), bodies = this.bodies(), things = this.things();
    const first = Math.max(whole - this.keep * this.chunk, Math.ceil((this.liveFrom ?? Infinity) / TICK_US / this.chunk) * this.chunk);
    // what each is doing at the time the page shows (the world's newest time less the page's lag)
    const shown = to - BEHIND_US;
    // First day (25 Nov): a body-kind node with no Soul link (an imported resident figure) is drawn but is not a Soul:
    // the Souls panel, the navbar and the card list only bodies a Soul drives.
    const souls = new Map((this.listsSouls ? bodies : []).filter((b) => !!this.nodes.get(b.node)?.soul).map((b) => {
      const doing = doingOf(this.nodes.get(b.node) ?? null, b.samples, shown, this.said.some((x) => x.speaker === b.node && x.at <= shown && shown < x.at + x.length), this.wound.get(b.node)?.filter((w) => w.at <= shown).at(-1), activityAt(b, shown), this.takesOffIn(b.node, shown), this.loadOf?.(b.node, shown));
      const state = doing === 'idle' || doing === 'zombie' || doing === 'asleep' ? doing : 'awake';
      return [b.soul, { id: b.soul, entityId: b.entity, name: b.name, description: b.description, doing, state } satisfies V2Soul];
    }));
    if (JSON.stringify([...souls.values()]) !== JSON.stringify([...this.view.souls.values()])) this.view.souls = souls;
    // The page plays a little behind serverTick + the time since it came: it moves (and its time restarts) only when a
    // whole new chunk is in, so the page's estimate of the world's tick never steps back.
    const t = this.view.takes, now = performance.now();
    let line = whole, at = now, end = whole;
    if (this.still) {
      // #9657: a still world's chunks go on along the line the last part set, one ahead of it. A word further on than that
      // line sets a new one; so does one a second or more behind it (the world stood while the page went on).
      const est = t.serverTick + (now - t.receivedAt) * 1000 / TICK_US;
      if (t.chunks.length && whole <= est && (why !== 'word' || est * TICK_US <= to + 1_000_000)) { line = this.line(now); at = t.receivedAt + (line - t.serverTick) * TICK_US / 1000; }
      end = line + this.chunk;
    } else if (whole === this.whole && t.chunks.length) { line = t.serverTick; at = t.receivedAt; end = Math.max(whole, t.chunks.at(-1)!.toTick); }
    // the playhead past what the world has said: the clock never steps back, so the chunk it is in stays
    const head = this.head(now);
    if (head > end) { line = Math.max(line, Math.floor(head / this.chunk) * this.chunk); end = line + this.chunk; }
    let made = false;
    // #9792: what the picture is already past in a chunk drawn ahead, a body does from where it is drawn. How late it is
    // changes for the chunk that plays too, so that it goes on from the same place
    let anew = false;
    for (const b of bodies) {
      const was = this.late.get(b.node), l = lateStep(b, this.known, head * TICK_US, was);
      if (l === was) continue;
      if (l) this.late.set(b.node, l); else this.late.delete(b.node);
      anew = true;
    }
    if (anew) for (const from of [...this.built.keys()]) if (from + this.chunk > head) this.built.delete(from);
    for (const [id, l] of this.late) if (l.until <= first * TICK_US) this.late.delete(id);
    this.known = to;
    const drawn = this.late.size ? bodies.map((b) => { const l = this.late.get(b.node); return l ? caughtUp(b, l) : b; }) : bodies;
    const ladders = whole !== this.whole || end !== t.chunks.at(-1)?.toTick || this.stale.size || this.assumed.size || anew ? laddersOf(this.nodes.values(), (id) => this.world(id)) : []; // E205: the floors' ladder rows, world mm
    const make = (from: number, datetime: string | null) => { this.built.set(from, kept(chunkOf(drawn, from, { ...this.frame, datetime }, this.chunk, things, ladders))); made = true; };
    // #5566: a chunk a late sample fell in is made again while the page has not reached it (LiveWorld's live target, with
    // a tick to spare); one playing or played is kept, so nothing jumps mid-chunk. The page's clock is left as it was.
    // #8093: by the shortest delay, also where the page follows a longer one: just after a raise its clock is still ahead.
    if (this.stale.size) {
      const playing = t.serverTick + Math.min(2, Math.max(0, (now - t.receivedAt) / 1000)) / (TICK_US / 1e6) - t.playDelay + 1;
      for (const from of this.stale) if (from > playing && this.built.has(from)) make(from, this.datetime((from + this.chunk) * TICK_US));
      this.stale.clear();
    }
    this.speak(whole); // also where the time stands: what was said long before may come after it (source/passed-parts.ts)
    // #9657: what was drawn ahead of a still world holds once the world has said so; after a part it is made again
    for (const from of [...this.assumed]) {
      if (why === 'part' || why === 'state' || from >= end) this.built.delete(from);
      if (!this.built.has(from) || from + this.chunk <= whole) this.assumed.delete(from);
    }
    const datetime = this.datetime(whole * TICK_US);
    for (let from = first; from < end; from += this.chunk) if (from >= 0 && !this.built.has(from)) {
      make(from, from < whole ? datetime : this.datetime((from + this.chunk) * TICK_US));
      if (from >= whole) this.assumed.add(from);
    }
    const same = line === t.serverTick && whole === this.whole && end === t.chunks.at(-1)?.toTick;
    this.whole = whole;
    if (same) { if (made) this.take({ ...t, chunks: this.list() }); return; }
    for (const from of [...this.built.keys()]) if (from < first) this.built.delete(from);
    // samples kept a body: a minute of world time before the oldest chunk kept
    const cut = first * TICK_US - KEEP_CHUNKS_US - 60_000_000;
    keepPlaces(this.places, undefined, cut);
    // #4932: a way that ended before all that is kept is no longer read: of a thing put down, or gone. Not dropped as it
    // goes: the second before is made after that, and one taken up and set down in one moment is both gone and there
    for (const [k, flat] of this.places) {
      const [id, of] = k.split('#'), n = this.nodes.get(id);
      if (flat[flat.length - 4] <= cut && (!n || !n.course && (!of || k === facingKey(id)))) this.places.delete(k);
    }
    for (const [id, d] of this.driven) if (d.at <= cut && !this.nodes.has(id)) this.driven.delete(id);
    for (const t of this.told.keys()) if (t < cut) this.told.delete(t);
    for (const [id, t] of this.tracks) {
      if (t.gone !== null && t.gone < cut) { this.tracks.delete(id); continue; }
      let k = 0;
      while (k + 1 < t.samples.length && t.samples[k + 1].at < cut) k++;
      if (k) t.samples.splice(0, k);
      let h = 0;
      while (h + 1 < t.held.length && t.held[h + 1].at < cut) h++;
      if (h) t.held.splice(0, h);
      let hi = 0;
      while (t.heldEntries && hi + 1 < t.heldEntries.length && t.heldEntries[hi + 1].observedAt < cut) hi++;
      if (hi) t.heldEntries!.splice(0, hi);
      this.players.forget(t.plays, cut);
      // Retain the last begun consume before the window, including its recorded endings.
      let ci = 0;
      while (t.consumes && ci + 1 < t.consumes.length && t.consumes[ci + 1].start < cut) ci++;
      if (ci) t.consumes!.splice(0, ci);
      // the newest turn before the cut still says how it stands
      let r = 0;
      while (t.turns && r + 1 < t.turns.length && t.turns[r + 1].at < cut) r++;
      if (r) t.turns!.splice(0, r);
      let f = 0;
      while (t.standing && f + 1 < t.standing.length && t.standing[f + 1].at < cut) f++;
      if (f) t.standing!.splice(0, f);
      let o = 0;
      while (t.onGround && o + 1 < t.onGround.length && t.onGround[o + 1].at < cut) o++;
      if (o) t.onGround!.splice(0, o);
      while (t.exchanges && t.exchanges.length > 1 && t.exchanges[1].at < cut) t.exchanges.shift();
      t.said = t.said.filter((l) => l.tick >= first);
      t.gestures = t.gestures.filter((g) => g.end >= cut);
      if (t.seatMoves) t.seatMoves = t.seatMoves.filter((m) => Math.max(m.end, glideOf(m)?.[1] ?? -Infinity, m.kind === 'rise' ? riseLand(m) : -Infinity) >= cut);
      // the newest climb before the cut still says which holds a body standing at the top holds
      if (t.holdClimbs) { let c = 0; while (c + 1 < t.holdClimbs.length && t.holdClimbs[c + 1].start < cut) c++; if (c) t.holdClimbs.splice(0, c); }
    }
    this.take({ serverTick: line, chunks: this.list(), receivedAt: at, playDelay: PLAY_DELAY, ...(this.view.follow ? { follow: this.view.follow } : {}), ...(this.view.back ? { back: this.view.back } : {}), ...(this.still || why === 'word' ? { quiet: true } : {}) });
  }

  private list(): RecordedChunk[] { return [...this.built.values()].sort((a, b) => a.fromTick - b.fromTick); }

  private take(takes: V2View['takes']): void { this.view.takes = takes; this.onTakes?.(takes); }

  /** R3: a part's private turns (take-talk.ts) and what its bodies did (the ticker), each once. */
  private talk(p: Passed): void {
    const who = (id: string) => { const n = this.nodes.get(id) ?? this.tracks.get(id)?.node; return n ? { soulId: soulIdOf(n.soul ?? id), name: nameOf(id, n) } : null; };
    for (const s of p.said ?? []) {
      if (!s.private || this.saidSeen.has(saidKey(s))) continue;
      this.saidSeen.set(saidKey(s), s.at);
      const p = s.private as { conversation: string };
      const turn = privateTurnOf(s, Math.floor(s.at / TICK_US), this.worldTo === null ? Date.now() : Date.now() - Math.max(0, this.worldTo - s.at) / 1000, who)
        ?.filter((m) => m.kind !== 'conversation.talking' || !this.heardSeen.has(turnKey(p.conversation, s.speaker, s.at))); // R3b: its words are shown
      if (turn) this.view.conversations = [...this.view.conversations, ...turn].slice(-300);
    }
    const did = [...(p.moves ?? []).map((m) => ({ node: m.body, name: m.name, at: m.start })), ...(p.happened ?? []).filter((h) => h.name).map((h) => ({ node: h.node, name: h.name!, at: h.at }))];
    for (const d of did) {
      const n = this.nodes.get(d.node), key = `${d.node}|${d.name}|${d.at}`;
      if (!n || !isBody(n) || this.tickerSeen.has(key)) continue;
      this.tickerSeen.set(key, d.at);
      const line = tickerOf(Math.floor(d.at / TICK_US), nameOf(d.node, n), d.name);
      if (line) this.view.ticker = [...this.view.ticker, line].slice(-40);
    }
  }
  private worldTo: number | null = null;
  /** Ticker lines shown (node|name|at, with its world time): the last SAID_KEEP_US only, as saidSeen. */
  private readonly tickerSeen = new Map<string, number>();

  /** R3b (member-turns.ts): a private turn one of the signed-in person's Souls heard, with its words, as the old page
   *  showed a member its conversation (a `conversation.turn`); its public record then adds no `…` line. Once each. */
  heard(h: Heard): void {
    const k = turnKey(h.conversation, h.speaker, h.at), n = this.nodes.get(h.speaker) ?? this.tracks.get(h.speaker)?.node;
    if (this.heardSeen.has(k) || !n || this.isSoulAudience(h.conversation)) return;
    this.heardSeen.set(k, h.at);
    const tick = Math.floor(h.at / TICK_US), from = { soulId: soulIdOf(n.soul ?? h.speaker), name: nameOf(h.speaker, n) };
    const conversation = `v2:${h.conversation}`, at = Date.now();
    // its thread is private (as the old page drew a member's sealed conversation), then the line with its words
    const lines: TurnLine[] = [{ type: 'edge', kind: 'conversation.start', conversation, private: true, from, tick, at },
      { type: 'edge', kind: 'conversation.turn', conversation, turn: { seq: k, from, text: h.words, at, tick }, tick, at }];
    this.view.conversations = [...this.view.conversations, ...lines].slice(-300);
    this.publish('heard');
  }
  /** Heard turns shown (turnKey, with its world time): the last SAID_KEEP_US only, pruned at a part (by its clock). */
  private readonly heardSeen = new Map<string, number>();
  /** Whether audience `id` is a Soul's own or its body's (a whisper to it, B11), not a conversation's. */
  private isSoulAudience(id: string): boolean {
    const n = this.nodes.get(id), soul = soulIdOf(`soul-${id.replace('.', '-')}`);
    return (!!n && isBody(n)) || [...this.nodes.values()].some((x) => !!x.soul && soulIdOf(x.soul) === soul);
  }

  /** #10161: whether node `n` is in the same frame and slot in the last record received of it. */
  hasIn(n: Pick<NodeRec, 'id' | 'parent' | 'slot'>): boolean { const w = this.nodes.get(n.id); return !!w && w.parent === n.parent && w.slot === n.slot; }

  /** R3b: the bodies the stream says the Souls of `grants` (the view token's) drive, as the page keys them. */
  bodiesOf(grants: readonly string[]): string[] {
    const souls = new Set(grants.map(soulIdOf));
    return [...this.nodes.values()].filter((n) => isBody(n) && n.soul && souls.has(soulIdOf(n.soul))).map((n) => n.id);
  }

  /** The saids before chunk tick `end` become talk lines, in world-time order, each once: on its speaker's body (the
   *  take's events) and in the page's talk, timed by the wall clock at which the page draws its tick. */
  private speak(end: number): void {
    const now = Date.now(), due = this.pendingSaid.filter((s) => s.at < end * TICK_US).sort((a, b) => a.at - b.at);
    if (!due.length) return;
    this.pendingSaid = this.pendingSaid.filter((s) => s.at >= end * TICK_US);
    for (const s of due) {
      const t = this.tracks.get(s.speaker), n = this.nodes.get(s.speaker) ?? t?.node;
      if (!t || !n) continue;
      const tick = Math.floor(s.at / TICK_US), line = talkOf(s, this.talkId++, soulIdOf(n.soul ?? s.speaker), nameOf(s.speaker, n), TICK_US, now + (tick - end) * TICK_US / 1000);
      t.said.push(line);
      const others = [...this.tracks].filter(([id, o]) => id !== s.speaker && (o.gone === null || o.gone > s.at))
        .flatMap(([id, o]) => { const m = this.nodes.get(id) ?? o.node; return m && isBody(m) ? [{ soul: soulIdOf(m.soul ?? id), p: positionAt(o.samples, s.at) }] : []; });
      const heardBy = hearersOf(positionAt(t.samples, s.at), earshotOf(s.reach ?? 0) * 1000, others).filter((h) => h !== line.from);
      this.view.speech = [...this.view.speech, speechOf(line, s.reach ?? 0, heardBy)].slice(-300);
    }
  }

  /** The world's local time at world time `t` µs, from the world node's calendar and zone (sky-record.ts localIsoAt). */
  private datetime(t: number): string | null {
    for (const n of this.nodes.values()) {
      if (n.parent !== null) continue; // the world's own node holds the calendar (other kinds may use fields 60, 61)
      const iso = localIsoAt(n.sky, t);
      if (iso === null) continue;
      return this.hour ? `${iso.slice(0, 11)}${this.hour}${iso.slice(16)}` : iso;
    }
    return null;
  }
}

/** A body's name as the page lists it: its public name, else `Soul <n>` until the name is known. */

/** The take entity id of a v2 body node (`<scope>.<counter>`). */
export const entityOf = (id: string) => `v2_${id.replace(/[^0-9a-z]/gi, '_')}`;
/** The page's public Soul id (`s_…`, what its chips, cards and follow accept) for a v2 Soul grant (`soul-<scope>-<n>`). */
export const soulIdOf = (grant: string) => `s_${grant.replace(/^soul-/, '').replace(/[^0-9a-z_-]/gi, '_')}`;
