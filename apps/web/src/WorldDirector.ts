/** VF1: Broadcast's "what to look at" — a small, cheap director above the shot solver.
 *
 * WorldBroadcast used to frame whichever Soul ranked first by activity (then by id), so every Soul that started
 * walking took the camera, and an empty lake or sky was a valid shot. This module decides *what* is worth
 * watching and *for how long*; the existing shot solver (mars Director) still decides *how* to frame it.
 *
 * - Interest, highest first: a conversation (two-shot), a presentation, a balloon ride, a Soul doing something
 *   (reading, dancing, painting, eating…), a group, company on a bench, a swimmer, a walker.
 * - When nothing scores above "walking", or on arrival, it holds an establishing landmark of the town, chosen
 *   where people are, with a slow drift.
 * - A choice is held at least `MIN_HOLD` seconds (conversations longer), is only interrupted by something much
 *   more interesting, and is retired after `MAX_HOLD` so the camera tours what is happening.
 * - A subject the solver can only frame small (lost in water/sky/terrain) is dropped for a while.
 * - #2202: which candidate to cut to is a seeded weighted draw, not an argmax with an alphabetical tie-break, so two
 *   visits to the same world state give different cut orders. Priority is eventfulness (`eventfulness`) times novelty:
 *   a subject, place (a 20 m cell) and shot type shown recently weigh less (`exp(-age/90 s)`). The draw is among the
 *   candidates within 20 % of the best priority (Gumbel-max, one draw per cut), so an important event still comes
 *   first. With nothing eventful on, the town views are a plain shuffle (`drawLandmark`).
 * - #6508: each page leans toward the viewer's own Souls (`mine`): inside the draw's band, a candidate with one of them
 *   weighs more (`MINE_LEAN`); a candidate with several members closes on theirs; each of theirs is checked in on now
 *   and then (`mine:<id>`); all of it is off once their Souls had MINE_CAP of the last MINE_WINDOW seconds on screen.
 *   With no `mine` (or an empty one) no line runs differently.
 * - #6507: never repetitive. A memory of the last MEMORY seconds of shots (the rundown's records, `remember`) and hard
 *   bounds checked before each draw (`allowed`): no return of the same Souls within RETURN seconds (MINE_RETURN for
 *   the viewer's own) unless something new happened to them; no third shot running in one 20 m place unless tier 1;
 *   no town view again within MEMORY seconds while others exist. A candidate that breaks one leaves the draw unless
 *   nothing else is in it (`why: 'bound-N waived'`). A return after that is marked `returning` (the planner then opens
 *   on a clearly different framing: bound 2). Bounds 3 and 4 are the programme's (camera/broadcast-programme.ts).
 * Pure logic over plain data, so it is unit-tested without a renderer. */
import { rng } from './WorldTour.ts';
import { freshness, live, FRESH_DEVELOP, type Story } from './camera/broadcast-interest.ts';
import { overWide } from './camera/broadcast-wides.ts';
import { WholeLine } from './camera/whole-line.ts';

/** `riding`: standing in a ride carrier's basket this frame (WorldBroadcast knows the carriers), from boarding on.
 *  `inWater`: in water too deep to wade (WorldBroadcast asks the world's ground and waters); absent where that is not known.
 *  How high a body stands says neither: people live on hills, on upper floors and in valleys. */
/** `carries` (#10945): it has its hands on a load, as the world's record of the holds says: it carries, lifts or places it. */
export type DirectorBody = { id: string; p: readonly number[]; activity?: string; riding?: boolean; inWater?: boolean; carries?: boolean; /** #12035: the world has an act under way on it that lasts, and it is drawn */ acts?: boolean;
  /** #12191: what it does together with others, by the world's record: the same word on each of them (on two partners, one of their own). */ together?: string };
/** `rank` (#6511, camera/broadcast-views.ts): the night order, 0 lit, 1 the rest, 2 water and open ground; absent 1. */
export type Landmark = { id: string; label: string; p: readonly [number, number, number]; target: readonly [number, number, number]; rank?: number; dull?: true };
export type DirectorInput = {
  bodies: readonly DirectorBody[];
  /** entity id → conversation thread and when it last spoke, and until when that line can be read over its head (seconds, same clock as `now`). */
  speaking: ReadonlyMap<string, { thread: string; at: number; until?: number }>;
  /** Who is in the middle of a spoken line, and since when: nobody is left in it for less than twice what they are worth. */
  saying?: ReadonlyMap<string, number>;
  now: number;
  /** Establishing views available in this world (empty: never a landmark). */
  landmarks: readonly Landmark[];
  /** DIRECTOR2: entity id → when it arrived in the world (WorldDirector fills this from what it has seen). */
  arrivals?: ReadonlyMap<string, number>;
  /** #10979: Souls there as the page opened, whose figures may come later: one of them who can be filmed at last is no arrival. */
  waited?: ReadonlySet<string>;
  /** #11099: somebody awake is there who is not among `bodies` (the figure is still loading). */
  awakeUnseen?: boolean;
  /** #11099: whom the world itself calls asleep, whatever their bodies do: one afloat, on a chair. Who is not named is awake. */
  asleep?: ReadonlySet<string>;
  /** #10945: riders the page has looked for and no picture shows: shut in what they ride. */
  shut?: ReadonlySet<string>;
  /** #5182: the page's daylight (0 night, 1 noon), or null/absent when unknown (then never night). */
  daylight?: number | null;
  /** #11377: the scene is looked for behind the opening view: nobody sees a change of choice, so none waits for a cut. */
  behind?: boolean;
  /** #6508: the bodies of the viewer's own Souls present (empty or absent: the plain programme). */
  mine?: ReadonlySet<string>;
  /** #6506: what Souls are doing together, from the world's published facts (camera/broadcast-interest.ts); none or
   *  absent until the stage has loaded, and then the choices are exactly as without it. */
  stories?: readonly Story[];
  /** #6510: the choice on screen, if Souls together (tier 1), has had its close beat (the stage's sequence reached a
   *  close): from then on a fresh tier-2 story may take the camera. Absent: never. */
  closed?: boolean;
  /** #10946: the scene the viewer stays on, as one choice under a key of its own (`scene:<id>`): it is the choice, whatever
   *  else goes on, until it is no longer given. Absent: the director chooses. */
  stay?: SubjectChoice | null;
};
/** #6506: `tier` 1 is Souls together (a story, a conversation, a paired gesture); `why` what made it a choice, for the
 *  rundown; `story` the story a candidate is made from. */
export type SubjectChoice = { kind: 'subjects'; key: string; label: string; score: number; focus: string; members: string[]; phase: string; twoShot: boolean;
  tier?: 1 | 2 | 3 | 4; why?: string; story?: Story;
  /** #6507: these Souls were on screen in the last MEMORY seconds and are back (the planner opens clearly unlike). */
  returning?: true;
  /** #12191: of an act: who is at it, and everybody of it who is there; `members` are at most ACT_CAST of them. */
  act?: { busy: string[]; here: string[] } };
/** #6507: one shot as the rundown closed it, on the director's clock: its choice's key, its Souls (the subject first),
 *  start and end, scale (A/W/M/C), move, view id (a town view) and 20 m place, tier and whether a Soul of the viewer's
 *  was in it. */
export type ShotRecord = { key: string; souls: readonly string[]; t0: number; t1: number; scale: string | null; move: string;
  view: string | null; place: string | null; tier: number | null; mine?: boolean };
/** #6507: the last MEMORY seconds of shots. */
export class Memory {
  readonly list: ShotRecord[] = [];
  add(r: ShotRecord) { this.list.push(r); while (this.list.length && this.list[0].t1 < r.t1 - MEMORY) this.list.shift(); }
  clear() { this.list.length = 0; }
}
/** `bridge` (#6511): a view cut to while a story is live, the one nearest the next story; held BRIDGE_HOLD. `near` (#10945): cut to while
 *  somebody does something, for one of those is near it: the page films this one, not another that its tour would draw. */
export type LandmarkChoice = { kind: 'landmark'; key: string; label: string; score: number; landmark: Landmark; since: number; bridge?: true; near?: true };
export type DirectorChoice = SubjectChoice | LandmarkChoice;

/** #12191, seconds: a Soul who is here and was not on screen for the first has a turn; the second lies from one such turn to the next: a tenth of the time at most. */
export const PASSED_OVER = 300, PASSED_EVERY = 80;
/** DIRECTOR2: never two cuts within MIN_CUT seconds; an event is "fresh" (worth a visit) for FRESH seconds; arrivals score for ARRIVAL. */
export const MIN_CUT = 6, FRESH = 10, ARRIVAL = 12, PAIR_LINGER = MIN_CUT;
export const MIN_HOLD = 8, CONVERSATION_MIN_HOLD = 12, MAX_HOLD = 24, CONVERSATION_MAX_HOLD = 36, LANDMARK_HOLD = 14, DULL_HOLD = 8, OPENING = 7;
/** Below this, nothing is happening: show the town. */
export const LANDMARK_SCORE = 2.5;
/** C21 (`cast` option): a walking Soul's turn between town views lasts at most CAST_HOLD seconds; a walker moves at
 *  least CAST_SPEED m/s. */
export const CAST_HOLD = 18, CAST_SPEED = .6;
/** One Soul who only stands (or sits) there is shown this long from one side (s); while the choice stays with them, the shot then
 *  begins again from another. Whom the camera shows, and for how long in all, doesn't change by it. */
export const STILL_HOLD = 12;
/** While the same Souls at work stay on screen, a short look at something else is due every so often (s): who does something or walks elsewhere, those who
 *  sit together not shown for that long, else the town view nearest them; then back. */
export const BREATH_EVERY = 40;
/** Away from a scene for less than this (s) is still being at it. */
const MOMENT = 3;
/** Then the camera rather goes over to somebody who does something, if anybody does: one kept away until now by a ride's share
 *  (RIDE_SHARE) or because they were shown a moment ago (COOLDOWN) too. A ride gone over to has this long (s), its share used up or not. */
export const OVER_HOLD = 15;
/** #5708 (`cast` option; the owner): nothing is on screen longer than 30 s without a cut: a choice still on its first
 *  framing HOLD_LIMIT seconds after the last cut gives way to something else (the planner's own 25 s fresh angle comes
 *  first). A ride takes at most RIDE_SHARE of any RIDE_WINDOW seconds of air time (so of any 10 minutes too), and is
 *  started only with room for MIN_HOLD of it. */
export const ACT_HOLD = 50, HOLD_LIMIT = 28, RIDE_SHARE = .25, RIDE_WINDOW = 60;
const NEAR = 3.2, GROUP = 6, CONVERSATION_RECENT = 40, BAN_SECONDS = 40, COOLDOWN = 30;
/** #2202: novelty decays over NOVELTY seconds; the draw is among candidates within BAND of the best priority; a place is a
 *  PLACE_CELL-metre grid cell; activity changes count as motion for MOTION_WINDOW seconds. */
export const NOVELTY = 90, BAND = .2, PLACE_CELL = 20;
const MOTION_WINDOW = 20, SPEECH_RECENT = 10;
/** #5182: below NIGHT daylight it is night; a view is lit by people when a Soul is within VIEW_NEAR metres of its target. */
export const NIGHT = .2, VIEW_NEAR = 30;
/** #6508: the lean's strength (a candidate with a Soul of the viewer's weighs 1 + MINE_LEAN × (1 − their share of the
 *  Souls present) inside the band); a Soul of theirs is checked in on MINE_FIRST s after it first appears, then MINE_EVERY s
 *  after it was last on screen, for MINE_HOLD to MINE_HOLD + MINE_HOLD_MORE s; no check-in when they own over MINE_MOST of
 *  the Souls present; the lean and the check-ins stop while shots with theirs had MINE_CAP of the last MINE_WINDOW s. */
export const MINE_LEAN = 1, MINE_FIRST = 20, MINE_EVERY = 180, MINE_HOLD = 8, MINE_HOLD_MORE = 4, MINE_MOST = .5, MINE_CAP = .35, MINE_WINDOW = 180;
/** #6507: the memory's length; the Souls of a shot do not return within RETURN seconds of leaving the screen
 *  (MINE_RETURN when one of them is the viewer's own); at most PLACE_RUN shots in a row in one 20 m place. */
export const MEMORY = 300, RETURN = 120, MINE_RETURN = 60, PLACE_RUN = 2;
/** #6511: while a story is live, a view every VIEW_EVERY s (drawn in that range), held BRIDGE_HOLD, at most VIEW_SHARE of
 *  the live air time of the last FLOOR_WINDOW s. With no live story for QUIET_AFTER s (the quiet world), views hold
 *  while they have had under QUIET_SHARE of the last QUIET_WINDOW s, up to QUIET_RUN s at a time, and walkers take turns
 *  in between. */
export const VIEW_EVERY: readonly [number, number] = [60, 90], BRIDGE_HOLD = 8, VIEW_SHARE = .15;
export const QUIET_AFTER = 20, QUIET_SHARE = .6, QUIET_WINDOW = 120, QUIET_RUN = 40;
/** #7964: after Broadcast left a frame with no Soul in view (broadcast-empty.ts `none`), no town view is drawn for this
 *  long while there are Souls: the shots go to them. */
export const VIEW_REST = 40;
/** #6511: the activity score from which a Soul acts (talking, busy, riding, presenting; not walking, sitting or idle). */
export const ACTING = 4;
/** #6511: while Souls act, no view within WIDE_RECENT s of the end of a wide (A or W) shot. */
export const WIDE_RECENT = 45;
const night = (i: DirectorInput) => i.daylight != null && i.daylight < NIGHT;
/** #11099: nobody is awake: Souls are there and the world calls every one of them asleep. */
const allAsleep = (i: DirectorInput) => !i.awakeUnseen && !!i.asleep && i.bodies.length > 0 && i.bodies.every(b => i.asleep!.has(b.id));
/** #10939, #11099: a Soul doing nothing has a turn between the views: by night, and by day while nobody is awake. */
const idleTurns = (i: DirectorInput) => night(i) || allAsleep(i);
/** #11098: a refused Soul who is all there is to show is tried again after this long (s). */
const REFUSED_AGAIN = 6;
/** #10945: while somebody is busy no two views within this many seconds. */
export const VIEW_AGAIN = 30, BESIDE = 4;
/** Souls this far apart (m) are no one scene. */
const ELSEWHERE = 12;
/** #11099: by day a sleeper has a turn once no Soul has been on screen for this long (s): after two views, not after each. */
export const SLEEPER_EVERY = 2 * LANDMARK_HOLD;
const nearView = (l: Landmark, bodies: readonly DirectorBody[]) => bodies.filter(b => Math.hypot(b.p[0] - l.target[0], b.p[2] - l.target[2]) < VIEW_NEAR).length;
/** #5182: the town views with a Soul within VIEW_NEAR metres of their target (at night a view with nobody in it is dark ground). */
export function nearViews(input: DirectorInput): Landmark[] { return input.landmarks.filter(l => nearView(l, input.bodies) > 0); }
/** #12119: with nobody awake at night, this many sights are a show by themselves; a sleeper then has a turn once no Soul has been on screen for SLEEPER_NIGHT s, for DULL_HOLD s.
 *  LIT_ALONE lit ones are enough without a dark one. */
export const SIGHTS = 3, LIT_ALONE = 6, SLEEPER_NIGHT = 5 * LANDMARK_HOLD;
/** The sights of a night nobody is awake in, whoever sleeps near them: the lit ones, with too few of those all but the overviews. Null at any other time, and in a world with fewer. */
export function nightSights(input: DirectorInput): Landmark[] | null {
  if (!night(input) || !allAsleep(input)) return null;
  const all = input.landmarks.filter(l => l.rank !== 2), lit = all.filter(l => l.rank === 0), of = lit.length >= LIT_ALONE ? lit : all; return of.length >= SIGHTS ? of : null;
}
/** The views a night's are drawn from: those sights, else the ones with a Soul near. */
const nightViews = (input: DirectorInput): Landmark[] => night(input) ? nightSights(input) ?? nearViews(input) : [];

/** #11994: whether the one on screen does nothing (a walker's turn, or a shot whose key has changed since, too); of a group only one beside who holds something. */
const standsBy = (on: SubjectChoice, all: readonly SubjectChoice[], bodies: readonly DirectorBody[]) => { const b = /^(soul|group|cast):/.test(on.key) ? bodies.find(o => o.id === on.focus) : undefined;
  return !!b && !b.carries && doing(b).score < ACTING && (!all.some(c => c.focus === b.id && c.label === 'group') || bodies.some(o => o.carries && !o.inWater && flat(o.p, b.p) < GROUP)); };
const WORKING = /dance|paint|garden|plant|eat|read|write|cook|drink|play|craft|yoga|stretch|jump|pushup|situp|browse|piano|game|wave|post-letter|work|bow|clap|cheer|point|nod|shake-head|give|take|sing|fish|feed|swing|seesaw|picnic|tell-story/;
/** #12191: whether a body does something in an act it shares: a load, an act that lasts, or any movement drawn that is no standing, walking,
 *  sitting or lying and no talk (a talk is judged by its lines, below). */
const TALKS = /talk|listen|convers|present/;
const atIt = (b: DirectorBody) => { const a = (b.activity ?? '').replace(/^mars:/, ''); return !b.inWater && (!!b.carries || !!b.acts || !!a && !PLAIN.test(a) && !TALKS.test(a)); };
/** Of an act's Souls those no farther than this (m) from the middle one are one picture (as the planner's groups, ACT_REACH), at most this many. */
const ACT_WITHIN = 10, ACT_CAST = 6;
const EVENT = /^(conversation:|game:|pair:|arrival:|ride:|activity:|crowd:|change:|made:)/;
/** #6506: a story's candidate films at most STORY_CAST of its members (the nearest to its place). Its air time: −1 for
 *  every SHOWN_STEP seconds on screen in the last SHOWN_WINDOW, at most −SHOWN_MOST. The floor: while a story is live,
 *  tier-1 shots have FLOOR_LOW to FLOOR_HIGH of the air time over the last FLOOR_WINDOW seconds; over FLOOR_HIGH the
 *  camera leaves them only once a story has been live FLOOR_AFTER seconds. #7069: the floor holds its share at
 *  FLOOR_HIGH; the reel's social share (60 to 85%) reads higher, as any shot with one of an event's Souls counts there,
 *  so FLOOR_HIGH sits below that bar. */
export const STORY_CAST = 6, SHOWN_STEP = 15, SHOWN_WINDOW = 180, SHOWN_MOST = 4;
export const FLOOR_WINDOW = 120, FLOOR_LOW = .6, FLOOR_HIGH = .7, FLOOR_AFTER = 60;
/** #6510: a fresh tier-2 story (a Soul and a thing) takes the camera once the shot on screen has had TIER2_AFTER
 *  seconds (#6513, the owner's pick: 3 s, and Souls together no longer keep it until their close beat). A thing alone (tier 4) is shown THING_HOLD to
 *  THING_HOLD + THING_MORE seconds, at most once every THING_EVERY, only while no tier-1 or tier-2 story is on. */
export const TIER2_AFTER = 3, THING_HOLD = 6, THING_MORE = 2, THING_EVERY = 60;
/** #6513 (the owner's pick): the draw leans toward the busiest group, BUSY_LEAN of heat per member past the first. */
export const BUSY_LEAN = .35;
/** #6510: a tier-2 story's label and why, by its kind. */
const TIER2: Record<string, { label: string; why: string; phase: string }> = {
  change: { label: 'changing', why: 'state changed', phase: 'working' },
  made: { label: 'making', why: 'thing placed', phase: 'working' },
  arrival: { label: 'arriving', why: 'arrived', phase: 'walking' },
  going: { label: 'going', why: 'going to a thing', phase: 'walking' },
};
/** #10945: what Souls do with things and on ladders, by the activity it is drawn with. AT_LENGTH goes on for a while (pouring,
 *  filling, rowing, lifting weights, a world's own movement that repeats); HANDS is one short move (a push, a pull, a touch,
 *  taking and putting down, a step up a ladder, a world's own movement played once), HANDS_LINGER s of rest between two of
 *  them counted in. */
const AT_LENGTH = /^(clip:.+|own-loop:\d+|row|lift-weights)$/, HANDS = /^(operate|touch|reach|climb-up|climb-down|keys:.+|own-once:\d+)$/;
export const HANDS_LINGER = 5;
/** #12035: an act that has gone on so long with nothing new to it, s, is shown as a still scene is: STILL_HOLD s from one side; then somebody else who is at
 *  something, or another side; and for one who is alone at it a short look elsewhere after two of those. */
export const NEWS = 60;
/** #10945: after somebody awake did something, so long no Soul asleep alone and no view without one of those near it is a scene, s:
 *  as long as builders wait between two parts. One who carries is not left in the middle of it, for up to CARRY_HOLD s of one carry. */
export const SOMEBODY_AT_IT = 40, CARRY_HOLD = 45;
const RESTING = /^(sit|warm|sit-ground|rest)$/;
/** #6506: what is no gesture: standing, walking, sitting, lying. */
const PLAIN = /^(idle|stand|walk|jog|run|turn|stroll|sit|lie|sleep|rest)/;
export function activityScore(activity = ''): { score: number; label: string } {
  const a = activity.replace(/^mars:/, '');
  if (/present|talk-floor/.test(a)) return { score: 9, label: 'presenting' };
  if (/ride|balloon/.test(a)) return { score: 8, label: 'riding' };
  if (WORKING.test(a) || AT_LENGTH.test(a)) return { score: 6, label: 'busy' };
  if (HANDS.test(a)) return { score: ACTING, label: 'busy' };
  if (/convers|talk|listen/.test(a)) return { score: 5, label: 'talking' };
  if (RESTING.test(a)) return { score: 2.5, label: 'resting' }; // with company it becomes 4; alone, see candidates()
  if (/swim|tread/.test(a)) return { score: .8, label: 'swimming' };
  if (/sleep|lie|nap/.test(a)) return { score: .3, label: 'sleeping' }; // asleep on a mat at night is not a show
  if (/walk|run|stroll/.test(a)) return { score: 1.5, label: 'walking' };
  return { score: 0.5, label: 'idle' };
}
/** What a body does, for its score: one who carries is busy, whatever its legs do; so is one whose act has no name here (#12035). */
const doing = (b: DirectorBody) => { const a = activityScore(b.activity); return (b.carries && a.score < 6 || b.acts && /idle|resting/.test(a.label)) && !b.inWater ? { score: 6, label: 'busy' } : a; };
/** Awake, by the world's word where it is known, and out of the water. */
const isUp = (b: DirectorBody, i: DirectorInput) => !b.inWater && !i.asleep?.has(b.id) && !/sleeping|swimming/.test(doing(b).label);
const flat = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[2] - b[2]);

/** Every candidate worth a shot this moment, best first. */
export function candidates(input: DirectorInput): SubjectChoice[] {
  const bodies = input.bodies.filter(b => b.p.every(Number.isFinite));
  const byId = new Map(bodies.map(b => [b.id, b]));
  const out: SubjectChoice[] = [], inConversation = new Set<string>();
  // Conversations: Souls on the same thread who spoke recently and are still near one another.
  const threads = new Map<string, { ids: string[]; last: number }>();
  for (const [id, s] of input.speaking) {
    if (!byId.has(id) || input.now - s.at > CONVERSATION_RECENT) continue;
    const t = threads.get(s.thread) ?? { ids: [], last: -Infinity };
    t.ids.push(id); t.last = Math.max(t.last, s.at); threads.set(s.thread, t);
  }
  for (const [thread, t] of threads) {
    const ids = t.ids.sort();
    const anchor = byId.get(ids[0])!;
    const members = ids.filter(id => flat(byId.get(id)!.p, anchor.p) < 12).slice(0, 4);
    const recent = input.now - t.last < 10 ? 2 : 0;
    members.forEach(id => inConversation.add(id));
    out.push({ kind: 'subjects', key: 'conversation:' + thread, label: members.length > 1 ? 'conversation' : 'speaking', score: (members.length > 1 ? 10 : 7) + recent,
      focus: members[0], members, phase: 'conversing', twoShot: members.length > 1, tier: 1 });
  }
  // Native talk/listen circles (no edge feed): one candidate whose focus follows whoever is talking.
  for (const b of bodies) {
    if (inConversation.has(b.id) || !/talk|listen|convers/.test(b.activity ?? '') || /talk-floor/.test(b.activity ?? '')) continue;
    const circle = bodies.filter(o => !inConversation.has(o.id) && /talk|listen|convers/.test(o.activity ?? '') && flat(o.p, b.p) < NEAR).map(o => o.id).sort().slice(0, 4);
    if (circle.length < 2) continue;
    circle.forEach(id => inConversation.add(id));
    const speaker = circle.find(id => /^talk$|convers/.test(byId.get(id)!.activity ?? '')) ?? circle[0];
    out.push({ kind: 'subjects', key: 'talk:' + circle[0], label: 'conversation', score: 9, focus: speaker, members: circle, phase: 'conversing', twoShot: false, tier: 1 });
  }
  // #12191: Souls who do something together, by the world's word (`together`), whatever the act is called: one choice, of those who are at
  // it; with one alone at it (a teller, whose turn it is) of that one and the nearest others. While nobody does anything it is no scene.
  // Two who were just talking still get the act's own shot (a high five lasts 2.5 s; inside the conversation's framing it was never shown).
  const acts = new Map<string, DirectorBody[]>(), told = new Set((input.stories ?? []).map(s => s.key));
  for (const b of bodies) if (b.together && !told.has('activity:' + b.together)) { const l = acts.get(b.together); if (l) l.push(b); else acts.set(b.together, [b]); }
  for (const [act, all] of acts) {
    const mid = (k: 0 | 2) => { const v = all.map(b => b.p[k]).sort((x, y) => x - y), h = v.length >> 1; return v.length % 2 ? v[h] : (v[h - 1] + v[h]) / 2; };
    const mx = mid(0), mz = mid(2), here = all.filter(b => Math.hypot(b.p[0] - mx, b.p[2] - mz) <= ACT_WITHIN).sort((a, b) => a.id < b.id ? -1 : 1), busy = here.filter(atIt);
    if (here.length < 2 || !busy.length) continue;
    const cast = (busy.length > 1 ? busy : [busy[0], ...here.filter(b => b !== busy[0]).sort((a, b) => flat(a.p, busy[0].p) - flat(b.p, busy[0].p))]).slice(0, ACT_CAST).map(b => b.id);
    [...cast, ...busy.map(b => b.id)].forEach(id => inConversation.add(id));
    // (the key is the act's own: it stays the same while they take turns at it)
    out.push({ kind: 'subjects', key: (all.length === 2 ? 'pair:' : 'game:') + act, label: 'together', score: 8.5 + .3 * Math.max(0, Math.min(busy.length, ACT_CAST) - 2), focus: cast[0], members: cast, phase: 'working', twoShot: cast.length === 2, tier: 1, act: { busy: busy.map(b => b.id), here: here.map(b => b.id) } });
  }
  // Someone riding (in a carrier's basket, from boarding) and someone who just arrived are events of their own.
  for (const b of bodies) {
    if (inConversation.has(b.id)) continue;
    if (b.riding) { inConversation.add(b.id); out.push({ kind: 'subjects', key: 'ride:' + b.id, label: 'riding', score: 8.5, focus: b.id, members: [b.id], phase: 'working', twoShot: false }); continue; }
    const at = input.arrivals?.get(b.id);
    if (at !== undefined && input.now - at < ARRIVAL && !b.inWater) {
      inConversation.add(b.id);
      out.push({ kind: 'subjects', key: 'arrival:' + b.id, label: 'arriving', score: 8.5, focus: b.id, members: [b.id], phase: 'walking', twoShot: false });
    }
  }
  for (const b of bodies) {
    if (inConversation.has(b.id)) continue;
    const near = bodies.filter(o => o.id !== b.id && flat(o.p, b.p) < NEAR);
    // A group counts when at least two of its members are doing something (not a row of sleepers or standers).
    const crowd = bodies.filter(o => flat(o.p, b.p) < GROUP), active = crowd.filter(o => doing(o).score >= 2.5).length;
    let { score, label } = doing(b);
    if (label === 'resting') { if (near.some(o => doing(o).score >= 2.5)) { score = 4; label = 'company'; } else score = 2; } // alone on a bench: the tour is better
    // A body in the water (pond, lake): from Broadcast distance the shot is all water, whatever it is doing there. Never
    // worth a shot of its own.
    if (label === 'swimming' || b.inWater) { score = .8; label = 'swimming'; }
    if (label !== 'swimming' && label !== 'sleeping' && crowd.length >= 3 && active >= 2 && score < 4 + .5 * (crowd.length - 3)) {
      // (#11994: who only stands by one who holds something: the work is theirs, and they are the scene)
      score = !b.carries && crowd.some(o => o.carries && !o.inWater) ? Math.max(score, ACTING) : Math.min(6, 4 + .5 * (crowd.length - 3)); label = 'group';
    }
    const members = [b.id, ...near.map(o => o.id).sort()].slice(0, label === 'group' ? 6 : 3);
    if (label === 'group') for (const o of crowd) if (!members.includes(o.id) && members.length < 6) members.push(o.id);
    const phase = label === 'walking' || (b.carries && activityScore(b.activity).label === 'walking') ? 'walking' : label === 'presenting' ? 'presenting' : score >= 4 ? 'working' : 'idle';
    out.push({ kind: 'subjects', key: (label === 'group' ? 'group:' : 'soul:') + b.id, label, score, focus: b.id, members, phase, twoShot: false });
  }
  // #6506: each live story is one candidate; its members are not also offered alone
  const inStory = new Set<string>();
  for (const s of input.stories ?? []) {
    if (!live(s, input.now) || s.tier === 4) continue;
    const at = s.members.filter(id => byId.has(id));
    if (s.tier === 2) {
      // #6510: a Soul and a thing: its members are the Souls nearest the thing, the nearest first
      if (!at.length) continue;
      const t = TIER2[s.kind];
      at.forEach(id => inStory.add(id));
      out.push({ kind: 'subjects', key: s.key, label: t.label, score: s.base, focus: at[0], members: at.slice(0, STORY_CAST), phase: t.phase, twoShot: false, tier: 2, why: t.why, story: s });
      continue;
    }
    if (at.length < (s.kind === 'crowd' ? 3 : 2)) continue;
    const d = (id: string) => Math.hypot(byId.get(id)!.p[0] - s.place[0], byId.get(id)!.p[2] - s.place[1]);
    const near = new Set([...at].sort((a, b) => d(a) - d(b)).slice(0, STORY_CAST)), members = at.filter(id => near.has(id));
    // its focus: the member who spoke last, else the first (the director adds who began a gesture last)
    const spoke = members.map(id => ({ id, at: input.speaking.get(id)?.at ?? -Infinity })).sort((a, b) => b.at - a.at)[0];
    at.forEach(id => inStory.add(id));
    out.push({ kind: 'subjects', key: s.key, label: s.kind === 'crowd' ? 'crowd' : 'together', score: s.base, focus: Number.isFinite(spoke.at) ? spoke.id : members[0], members,
      phase: 'working', twoShot: false, tier: 1, why: s.kind === 'crowd' ? 'crowd forming' : 'activity started', story: s });
  }
  // One group per cluster: keep the best-scoring anchor of each overlapping group.
  const seen = new Set<string>();
  if (inStory.size) for (let i = out.length - 1; i >= 0; i--) if (!out[i].story && /^(soul|group|arrival):/.test(out[i].key) && inStory.has(out[i].focus)) out.splice(i, 1);
  return out.sort((a, b) => b.score - a.score || a.key.localeCompare(b.key)).filter(c => {
    if (!c.key.startsWith('group:')) return true;
    if (c.members.some(id => seen.has(id))) return false;
    c.members.forEach(id => seen.add(id)); return true;
  });
}

/** #2202: the next town view, a shuffle: none of the last half of the views shown, weighted by the people around each
 *  (1 + crowd), so with nobody about it is a plain shuffle. #5182: at night only views with a Soul near, when any has. */
export function drawLandmark(input: DirectorInput, recent: readonly string[], random: () => number, shown: ReadonlySet<string> = new Set(), next: readonly [number, number] | null = null, fresh = false): Landmark | null {
  // #6507 bound 5: a view shown in the memory is not drawn again while others are left
  // (#6511: `fresh`, the quiet world: nor at all; with every view shown, none)
  // #6511: at night, with no view with a Soul near, lit things first, water and open ground last
  const sights = nightSights(input), of = (l: Landmark[]) => l.some(x => !shown.has(x.id) && !recent.includes(x.id)) ? l : null;
  // (#12119: of the sights of a quiet night the lit ones first, then those somebody sleeps near, then the rest)
  const near = sights ? of(sights.filter(l => l.rank === 0)) ?? of(sights.filter(l => nearView(l, input.bodies) > 0)) ?? sights : nightViews(input), lowest = Math.min(...input.landmarks.map(l => l.rank ?? 1));
  const every = near.length ? near : night(input) ? input.landmarks.filter(l => (l.rank ?? 1) === lowest) : input.landmarks, unseen = every.filter(l => !shown.has(l.id)), all = unseen.length ? unseen : fresh ? [] : every;
  if (!all.length) return null;
  // #6511: the bridge: the view nearest the next story's place (a wide is followed by what it was a wide of)
  if (next) { let best: Landmark | null = null, d = Infinity; for (const l of all) { const e = Math.hypot(l.target[0] - next[0], l.target[2] - next[1]); if (e < d) { d = e; best = l; } } return best; }
  const skip = new Set(recent.slice(-Math.floor(all.length / 2)));
  const pool = all.filter(l => !skip.has(l.id));
  const from = pool.length ? pool : all;
  const w = from.map(l => 1 + nearView(l, input.bodies));
  let x = random() * w.reduce((a, b) => a + b, 0);
  for (let i = 0; i < from.length; i++) { x -= w[i]; if (x <= 0) return from[i]; }
  return from[from.length - 1];
}
const cell = (p: readonly number[]) => Math.floor(p[0] / PLACE_CELL) + ',' + Math.floor(p[2] / PLACE_CELL);
/** #6507: the 20 m place a point is in (the memory's `place`). */
export const placeOf = cell;

type TalkScene = { id: string; rawKey: string; members: readonly string[] };

export class WorldDirector {
  /** #2202: seeded once per page load; tests pass a seed. */
  constructor(seed: number = Date.now(), options: { cast?: boolean; stories?: boolean } = {}) { this.random = rng(seed); this.cast = !!options.cast; this.stories = !!options.stories; }
  private random: () => number;
  /** C21 (Broadcast on the planner, `?broadcast=new`): with nothing happening, town views and walking Souls take turns
   *  (`cast:<id>`). Without it no line runs differently. */
  private readonly cast: boolean;
  /** #6506 (`?director=stories`, off by default): stories are offered and the tier-1 floor holds. Off, `input.stories`
   *  is ignored and every choice is as before it. */
  private readonly stories: boolean;
  /** #2202: when each subject (entity), place (cell) and shot type (label) was last on screen; `focus`: whom a shot was of. */
  private shown = { subject: new Map<string, number>(), focus: new Map<string, number>(), place: new Map<string, number>(), type: new Map<string, number>() };
  /** #2202: one Gumbel draw per candidate key, kept until the next cut, so the choice is stable between cuts. */
  private noise = new Map<string, number>();
  /** #2202: entity → last activity, when it changed, last position and speed (motion energy). */
  private motion = new Map<string, { activity: string; seen: number; changed: number; p: readonly number[]; at: number; speed: number }>();
  current: DirectorChoice | null = null;
  /** #10946: every candidate of the last call, before anything is left out: what goes on (scene-channels.ts). */
  offered: readonly SubjectChoice[] | null = null;
  since = -Infinity;
  private started: number | null = null;
  /** Phone arrival (early-arrival.ts): the card lifted over the opening view seconds before the live world came, so that
   *  view was the establishing shot already. The first opening is then over at once: the first choice is the Souls, not
   *  7 to 14 s more of the same view. Survives reset() (the first take's scene resets the broadcast); used by one opening. */
  openingShown = false;
  /** #5182: the opening was skipped at night with Souls drawn; until the first choice, a walker beats a dark empty view.
   *  #7048: by day too when no awake Soul is near the opening view: the first choice is a Soul, not an empty town. */
  private soulFirst = false;
  /** #11377: since when views go on after an opening on the world's heart with nobody awake (-Infinity: it was no such opening). */
  private viewsFrom = -Infinity;
  /** #6511: when the last view began, the gap drawn to the next while Souls act, whether anyone acts (a live story, a
   *  voice, an event, an activity scored ACTING or more: not walking, sitting or standing), since when and when last. */
  private lastView = -Infinity;
  private viewGap = VIEW_EVERY[0];
  private lastLive = -Infinity;
  private acting = false;
  private actSince: number | null = null;
  private banned = new Map<string, number>();
  private cooling = new Map<string, number>();
  /** Only the preceding inferred-circle partition; explicit threads own their own identities. */
  private talkScenes: TalkScene[] = [];
  private nextTalkScene = 0;
  private talkRaw = new Map<string, string>();
  /** Separate raw namespaces: an entity named scene:1 must not alias opaque talk:scene:1. */
  private talkBanned = new Map<string, number>();
  private talkCooling = new Map<string, number>();
  private heldTalk: { id: string; rawKey: string } | null = null;
  private recentLandmarks: string[] = [];
  private landmarkRun = 0;
  /** #7964: until when town views rest (restViews). */
  private viewsRest = -Infinity;
  /** #7964: Broadcast left a frame with no Soul in view: views rest VIEW_REST s, and the next shot is of a Soul. */
  restViews(now: number) { this.viewsRest = now + VIEW_REST; }
  private resting(input: DirectorInput) { return input.now < this.viewsRest && input.bodies.length > 0; }
  /** DIRECTOR2: entity → [first seen, last seen] (an arrival is a body first seen after the opening, or back after a while away);
   *  event key → [first seen, last seen] (a new event is fresh: the camera visits it). */
  private seen = new Map<string, [number, number, number]>();
  private eventSeen = new Map<string, [number, number]>();
  private lastCut = -Infinity;
  /** #7069: the last cut Broadcast showed on screen (`noteCut`), whatever path made it. */
  private screenCut = -Infinity;
  /** #6883: the last fresh framing the programme glided to (`noteFresh`). */
  private freshAt = -Infinity;
  /** #10945: somebody is at something, and the picture on screen has stood CARRY_HOLD s without a cut. */
  private overdue = false;
  /** #10939, #11185: the turn of a Soul who stood idle when its shot began (`idleTurn`; by night any shot of one): it still does
   *  ('idle': as long as a view's), it has begun something since ('begun'), or it has, and its first framing has run HOLD_LIMIT
   *  ('anew'). null: any other shot. This alone says it is one: the clock's rules in `decide` ask nothing else. */
  private turn: 'idle' | 'begun' | 'anew' | null = null;
  /** #11099: the sleeper whose turn is on screen by day, while nobody was awake. */
  private dozer: string | null = null;
  /** The choice `idleTurn` gave last. */
  private idler: SubjectChoice | null = null;
  /** #10939: the shot on screen goes on, from a clearly different framing. */
  get anew(): boolean { return this.turn === 'anew' || this.turns > 0; }
  /** How often the shot on screen has been asked to begin again, from another side, because its Soul only stands there (STILL_HOLD); when last. */
  turns = 0;
  private turnedAt = -Infinity;
  /** DIRECTOR2: a paired gesture lasts 2.5-5 s; when it starts inside the cut window of an unrelated cut it would be over
   *  before the camera may move. It stays a candidate for PAIR_LINGER s after it ends (the two are still face to face). */
  private pairs = new Map<string, { c: SubjectChoice; until: number }>();
  /** #5708 (`cast` only): seconds a ride was on screen, by when (the last RIDE_WINDOW), and the last `choose` time. */
  private air: { t: number; dt: number }[] = [];
  private lastNow: number | null = null;
  /** #6508: seconds a Soul of the viewer's was on screen, by when (the last MINE_WINDOW); the last `choose` time for it;
   *  when each of theirs first appeared; this call's weight per candidate; and a check-in's drawn length. */
  private mineAir: { t: number; dt: number }[] = [];
  private mineLast: number | null = null;
  private mineSeen = new Map<string, number>();
  private lean: (c: SubjectChoice) => number = () => 1;
  private mineHold = MINE_HOLD;
  /** #6510: when a thing alone was last shown, and how long this one is held. */
  private thingAt = -Infinity;
  private thingHold = THING_HOLD;
  /** #6507: the shots of the last MEMORY seconds (WorldBroadcast hands each record as the rundown closes it). */
  readonly memory = new Memory();
  remember(r: ShotRecord) { this.memory.add(r); }
  /** #6506: the air time of each choice over the last SHOWN_WINDOW seconds (key and tier, by when), the last `choose`
   *  time it was counted at, and since when a story has been live (null: none is). */
  private ledger: { t: number; dt: number; key: string; tier: number | null; live: boolean; act?: boolean }[] = [];
  /** #6506: whether a story was live at the last call (its air time counts in the floor's share). */
  private wasLive = false;
  private ledgerAt: number | null = null;
  private liveSince: number | null = null;
  reset() { this.actOn = null; this.rested.clear(); this.offered = null; this.passed = { id: '', at: -Infinity }; this.over = null; this.work.clear(); this.loadedAt.clear(); this.atItAt.clear(); this.refusedFrom.clear(); this.hushed.clear(); this.breath = null; this.breathAt = -Infinity; this.scene = this.sceneOf = null; this.viewOn = -Infinity; this.thingAt = -Infinity; this.memory.clear(); this.mineAir = []; this.mineLast = null; this.mineSeen.clear(); this.lean = () => 1; this.ledger = []; this.ledgerAt = null; this.liveSince = null; this.wasLive = false; this.air = []; this.lastNow = null; this.shown.subject.clear(); this.shown.focus.clear(); this.shown.place.clear(); this.shown.type.clear(); this.noise.clear(); this.motion.clear(); this.pairs.clear(); this.current = null; this.since = -Infinity; this.started = null; this.banned.clear(); this.refusedSoul.clear(); this.cooling.clear(); this.recentLandmarks = []; this.landmarkRun = 0; this.seen.clear(); this.eventSeen.clear(); this.lastCut = this.screenCut = this.freshAt = -Infinity; this.turn = null; this.together = null; this.waited = this.away = false; this.shownAt = -Infinity; this.talkScenes = []; this.nextTalkScene = 0; this.talkRaw.clear(); this.talkBanned.clear(); this.talkCooling.clear(); this.heldTalk = null; this.soulFirst = false; this.lastView = -Infinity; this.viewGap = VIEW_EVERY[0]; this.lastLive = -Infinity; this.bridgeTo = null; this.viewAt.clear(); this.acting = false; this.actSince = null; this.viewsRest = -Infinity; }
  /** The solver could only frame this choice small or not at all: leave it alone for a while. `atOnce` (#7924): the shot
   *  on screen has had nothing to see for a while: it is left at once, not held to MIN_CUT after its cut. */
  reject(key: string, now: number, atOnce = false) {
    // (#10945: whoever is busy is soon there again: from another place, or with something new to show)
    const on = this.current, busy = this.cast && on?.kind === 'subjects' && on.key === key && !key.startsWith('ride:') && on.members.some(id => this.atItAt.has(id));
    if (on?.kind === 'subjects' && on.key === key) this.refusedFrom.set(on.focus, now);
    const until = now + (busy ? MIN_HOLD : BAN_SECONDS), raw = this.talkRaw.get(key) ?? (this.heldTalk?.id === key ? this.heldTalk.rawKey : undefined);
    // A downstream solver can reject the still-held choice after its partition disappeared.
    if (raw !== undefined && !this.talkRaw.has(key)) this.talkBanned.set(raw, Math.max(this.talkBanned.get(raw) ?? -Infinity, until));
    // (#7069: the choice on screen is left at once only when nothing was cut on screen for it: one the planner filmed
    // with a cut is left MIN_CUT after that cut, as any choice is; the rejected choice is held meanwhile, not filmed)
    else this.banned.set(key, until);
    if (this.current?.key === key && this.current.kind === 'subjects' && this.current.members.length === 1) this.refusedSoul.set(this.current.focus, until);
    if (this.current?.key === key) { this.since = -Infinity; this.lastCut = atOnce ? -Infinity : this.screenCut; } }

  /** The page has nothing new to show of the Soul on screen. One who is busy, with nobody else who is, is shown from another side (`turns`) and
   *  not barred, or left for a short look elsewhere when one is due (`lookDue`); asked again within MIN_HOLD s it is
   *  another matter: something is in the way. */
  goesOn(c: DirectorChoice, now: number): boolean {
    if (!this.cast || c.kind !== 'subjects' || c.key !== this.current?.key || c.tier != null || c.key.startsWith('ride:') || !this.atItAt.has(c.focus)) return false;
    // (a short look elsewhere is due now and then; else over to somebody else busy, though they pause)
    const due = this.lookDue(now), turned = now - Math.max(this.turnedAt, this.since) >= MIN_HOLD;
    if (!(due && turned) && this.offered?.some(o => o.focus !== c.focus && this.atItAt.has(o.focus) && this.refusedUntil(o) <= now)) { if (this.quietThere) this.breath = { from: c.key, of: c.members, view: c.key }; return false; }
    if (!turned) return false;
    if (due) this.breath = { from: c.key, of: c.members, view: null }; else { this.turns++; this.turnedAt = now; }
    return true;
  }

  /** C21 fix round (`?broadcast=new` only): a cut Broadcast showed at `now` on another path (the planner's own, a
   *  switch to a ride or back): the next change of choice keeps MIN_CUT from it too. One cut clock for every path. */
  noteCut(now: number) { this.lastCut = Math.max(this.lastCut, now); this.screenCut = Math.max(this.screenCut, now); }
  /** #11377: the camera is on its way to the choice, or has come to it at `now`: its hold counts from here, and the page has had its opening. */
  arrived(now: number) { this.started = now - OPENING; this.since = this.shownAt = this.lastCut = this.screenCut = now; }
  /** #6883: the programme moved the shot on screen to a clearly different framing at `now` (its fresh beat: a glide
   *  within one scene, not a cut, #5771). The framing changed, so the HOLD_LIMIT count starts again; MIN_CUT does not. */
  noteFresh(now: number) { this.freshAt = Math.max(this.freshAt, now); }

  private normalizeTalk(all: SubjectChoice[]) {
    const circles = all.filter(c => c.key.startsWith('talk:'));
    if (!circles.length && !this.talkScenes.length) return;
    const owners = new Map<string, number>();
    this.talkScenes.forEach((s, i) => { for (const id of s.members) owners.set(id, i); });
    const successors = new Map<number, number>();
    const parents = circles.map(c => {
      const overlap = new Map<number, number>();
      for (const id of c.members) { const old = owners.get(id); if (old !== undefined) overlap.set(old, (overlap.get(old) ?? 0) + 1); }
      const qualifying = [...overlap].filter(([, count]) => count >= 2).map(([i]) => i);
      for (const i of qualifying) successors.set(i, (successors.get(i) ?? 0) + 1);
      return qualifying;
    });
    const next = circles.map((c, i): TalkScene => {
      const parent = parents[i], old = parent.length === 1 && successors.get(parent[0]) === 1 ? this.talkScenes[parent[0]] : null;
      const scene = { id: old?.id ?? 'talk:scene:' + ++this.nextTalkScene, rawKey: c.key, members: c.members };
      c.key = scene.id;
      return scene;
    });
    const retained = new Set(next.map(s => s.id));
    for (const s of this.talkScenes) if (!retained.has(s.id)) {
      for (const [source, aliases] of [[this.banned, this.talkBanned], [this.cooling, this.talkCooling]]) {
        const until = source.get(s.id);
        if (until !== undefined) { aliases.set(s.rawKey, Math.max(aliases.get(s.rawKey) ?? -Infinity, until)); source.delete(s.id); }
      }
      this.noise.delete(s.id);
    }
    // Migrate retired policy first: a replacement born in this same decision must inherit it too.
    for (const scene of next) for (const [aliases, target] of [[this.talkBanned, this.banned], [this.talkCooling, this.cooling]]) {
      const until = aliases.get(scene.rawKey);
      if (until !== undefined) target.set(scene.id, Math.max(target.get(scene.id) ?? -Infinity, until));
    }
    this.talkScenes = next;
    this.talkRaw = new Map(next.map(s => [s.id, s.rawKey]));
  }
  private talkAlias(key: string, aliases: Map<string, number>) { const raw = this.talkRaw.get(key); return raw !== undefined && aliases.has(raw); }
  private isCooling(key: string) { return this.cooling.has(key) || this.talkAlias(key, this.talkCooling); }
  private rememberTalk() {
    const key = this.current?.key, raw = key === undefined ? undefined : this.talkRaw.get(key);
    if (raw !== undefined) this.heldTalk = { id: key!, rawKey: raw };
    else if (this.heldTalk?.id !== key) this.heldTalk = null;
  }

  private arrivals(input: DirectorInput): Map<string, number> {
    const now = input.now, first = this.seen.size === 0, out = new Map<string, number>();
    for (const b of input.bodies) {
      const s = this.seen.get(b.id);
      if (!s || now - s[1] > 20) this.seen.set(b.id, [first || input.waited?.has(b.id) || (this.started !== null && now - this.started < OPENING) ? -Infinity : now, now, now]);
      else s[1] = now;
      const at = this.seen.get(b.id)![0];
      if (Number.isFinite(at)) out.set(b.id, at);
    }
    return out;
  }

  private readonly line = new WholeLine();
  choose(input: DirectorInput): DirectorChoice | null {
    if (!this.stories && input.stories) input = { ...input, stories: undefined };
    input = { ...input, bodies: this.stillAt(input) };
    const now = input.now;
    if (input.behind) { this.started = now - OPENING; this.lastCut = this.screenCut = -Infinity; }
    // #10945: while somebody awake is at something, a view with none of those who are near it is no scene (once the opening is over)
    // (but nobody holds the camera: once a picture has stood HOLD_LIMIT s without a cut, who only stands beside them counts again, and after CARRY_HOLD s any view)
    let aside = false; const views = input.landmarks, busy = this.atIt(input), stood = this.cast && this.current?.kind === 'subjects' ? now - Math.max(this.lastCut, this.freshAt, this.shownAt) : 0; this.overdue = busy && stood >= CARRY_HOLD;
    if (busy && stood < CARRY_HOLD && this.started !== null && now - this.started >= OPENING) { const who = input.bodies.filter(b => this.atItAt.has(b.id)); aside = views.length > 0; input = { ...input, landmarks: views.filter(l => nearView(l, who)) }; }
    // The opening starts when the town views are available (the Eden scenery may arrive a moment after people).
    // A placeholder framing before the scenery loads does not count against cut discipline: the opening is the real first cut.
    // #5182: at night with Souls drawn there is no opening hold either (the first view would be dark ground).
    // #7048: nor by day when Souls are awake and none of them is near the opening view (the first view would be an empty town).
    if (input.landmarks.length && this.started === null) {
      // (awake: not asleep, and out of the water, where a lone Soul is never a shot of its own)
      const awake = input.bodies.filter(b => isUp(b, input));
      // (#11099: with nobody awake the sleepers count, those out of the water)
      const there = allAsleep(input) ? input.bodies.filter(b => !b.inWater && doing(b).label !== 'swimming') : awake;
      // (#11377: a page that has just stood on its world's heart with nobody awake goes on to other views; a sleeper has its turn later)
      const slept = this.openingShown && allAsleep(input); this.viewsFrom = slept ? now : -Infinity;
      this.soulFirst = !slept && (night(input) ? input.bodies.length > 0 : there.length > 0 && !nearView(input.landmarks[0], there));
      this.started = this.openingShown || this.soulFirst ? now - OPENING : now; this.openingShown = false; this.lastCut = -Infinity;
    }
    for (const [k, until] of this.banned) if (until <= now) this.banned.delete(k);
    for (const [k, until] of this.cooling) if (until <= now) this.cooling.delete(k);
    for (const aliases of [this.talkBanned, this.talkCooling]) for (const [k, until] of aliases) if (until <= now) aliases.delete(k);
    // (#6510: with stories, an arrival is a story of its own, broadcast-events.ts)
    const raw = candidates({ ...input, arrivals: input.arrivals ?? (input.stories ? new Map() : this.arrivals(input)) });
    // (#10945: nor is a ride nobody is seen on, while there is anything else)
    if (input.shut?.size) { const open = raw.filter(c => !(c.key.startsWith('ride:') && input.shut!.has(c.focus))); if (open.length || views.length) raw.splice(0, raw.length, ...open); }
    for (const c of raw) if (c.act) this.castAct(c, c.act, now);
    this.normalizeTalk(raw); this.offered = [...raw];
    // (#10945: nor is a Soul asleep alone)
    // (#12020: nor, by the world's word, while anybody is awake; a shot that runs keeps its least time)
    const least = now - this.lastCut < MIN_HOLD ? this.current?.key : null, up = !!input.asleep?.size && input.bodies.some(b => isUp(b, input));
    const dozes = up || this.atItAt.size && (stood < CARRY_HOLD || views.length) ? new Set(input.bodies.filter(b => !isUp(b, input)).map(b => b.id)) : null;
    const free = raw.filter(c => !this.banned.has(c.key) && !this.talkAlias(c.key, this.talkBanned)), stirring = free.filter(c => !(dozes?.has(c.focus) && (c.members.length === 1 || c.members.every(id => dozes.has(id)))) || !this.atItAt.size && c.key === least);
    const all = stirring.length || views.length || this.atItAt.size ? stirring : free;
    for (const c of all) if (c.key.startsWith('pair:')) this.pairs.set(c.key, { c, until: now + PAIR_LINGER });
    const ids = new Set(input.bodies.map(b => b.id));
    for (const [k, p] of this.pairs) {
      if (p.until <= now || !p.c.members.every(id => ids.has(id))) this.pairs.delete(k);
      else if (!this.banned.has(k) && !all.some(c => c.key === k)) all.push(p.c);
    }
    // (#7007: an event is seen while it goes on, before the ride's air-time cap takes it out of the draw: a ride that
    // comes back into the draw is the ride already shown, not a fresh event that takes the camera from Souls together)
    for (const c of all) if (EVENT.test(c.key)) { const e = this.eventSeen.get(c.key); if (!e || now - e[1] > 5) this.eventSeen.set(c.key, [now, now]); else e[1] = now; }
    this.together = this.togetherOn(now, all);
    if (this.cast) this.restActs(input, all);
    const offered = [...all];
    if (this.cast) this.share(input, all);
    this.quietThere = this.cast && offered.some(c => this.silent(input, c));
    for (const [id, until] of this.hushed) if (until <= now) this.hushed.delete(id);
    // (one of the silent refused is all of them left: the next at the same table is no other scene)
    { const on = this.current; if (on?.kind === 'subjects' && this.refusedUntil(on) > now && this.silent(input, on)) for (const m of on.members) this.hushed.set(m, now + COOLDOWN); }
    if (this.hushed.size && all.some(c => this.atItAt.has(c.focus) && this.refusedUntil(c) <= now))
      all.splice(0, all.length, ...all.filter(c => c.key === this.current?.key || !c.members.some(id => this.hushed.has(id)) || !this.silent(input, c)));
    // (nor, with no view left, one who only stands about somewhere, in place of whoever is at it: the camera stays, from another side. Asked
    // once a ride whose share is used up is out: that one makes room for them)
    if (busy && views.length && (aside ? !input.landmarks.length : this.overdue) && all.some(c => c.score >= LANDMARK_SCORE)) {
      const who = input.bodies.filter(b => this.atItAt.has(b.id)), beside = (id: string) => { const p = input.bodies.find(b => b.id === id)?.p; return !!p && who.some(w => flat(w.p, p) <= VIEW_NEAR); };
      all.splice(0, all.length, ...all.filter(c => c.score >= LANDMARK_SCORE || stood >= HOLD_LIMIT && (this.stories || beside(c.focus)))); // (#6513: with stories no view comes while Souls act)
    }
    // (nor is there another town view soon after a short one, while somebody is at work and the rest sit in silence)
    if (this.quietThere && this.atItAt.size && now - this.breathAt < BREATH_EVERY) input = { ...input, landmarks: [] };
    // (and with nobody but such a ride there, the views are back)
    if (aside && !all.length) input = { ...input, landmarks: views };
    this.count(input);
    for (const [k, e] of this.eventSeen) if (now - e[1] > 5) this.eventSeen.delete(k);
    this.track(input);
    for (const c of all) if (c.story) c.focus = this.storyFocus(c, input);
    const mine = this.leanFor(input, all);
    if (input.stay) return this.staying(input.stay, input);
    this.letGo(input, all);
    const floor = this.floor(input, all);
    this.act(input, all);
    // (#11098: several of the rules keep the choice on screen; a Soul or scene the page has refused is none. A view's refusal only means: leave it now)
    const found = this.carrying(input, all) ?? this.turnAfter(input, all, this.decide(input, all, floor, mine), floor), turn = this.passedOver(input, found, floor), settled = turn ? turn : found && (found.kind === 'landmark' || this.refusedUntil(found) <= now) ? found : this.always({ ...input, landmarks: views }, raw);
    this.otherSide = false; if (this.cast) this.sceneNow(input);
    // (also in place of the change to somebody beside them)
    { const on = this.current, p = (id: string) => input.bodies.find(b => b.id === id)?.p;
      if (this.cast && !this.stories && !this.breath && on?.kind === 'subjects' && on.tier == null && settled?.kind === 'subjects' && this.refusedUntil(on) <= now && this.lookDue(now, this.sameFor(on, input) >= NEWS && [...this.atItAt.keys()].every(id => on.members.includes(id)) ? 2 * STILL_HOLD : BREATH_EVERY) && now - Math.max(this.lastCut, this.screenCut, this.turnedAt, this.since) >= MIN_HOLD && on.members.some(id => this.atItAt.has(id))
        && (settled.key === on.key || flat(p(settled.focus) ?? [Infinity, 0, 0], p(on.focus) ?? [0, 0, 0]) <= GROUP)) this.breath = { from: on.key, of: on.members, view: null, look: true }; }
    const begun = turn ? [] : this.newer(input, settled, offered), long = !turn && !begun.length && this.stoodLong(input, settled), over = begun.length || long ? this.goesOver(input, begun.length ? begun : offered, settled as SubjectChoice) : null, same = long && !over && !this.breath && this.sameFor(settled as SubjectChoice, input) > 0;
    // (#12035: nobody else is at anything: from another side, which begins its time on screen anew; the short look that is due now and then stays)
    if (same) { this.turns++; this.turnedAt = this.since = this.lastCut = now; }
    if (!over && !same && !begun.length) this.still(input, settled);
    const choice = turn ?? over ?? this.breathe({ ...input, landmarks: input.landmarks.length || this.breath?.look ? input.landmarks : views }, offered) ?? settled;
    if (choice) this.soulFirst = false;
    // (#10945: any town view whoever is at work is left for, with only silence besides, is a short one)
    if (this.quietThere && !this.breath && choice?.kind === 'landmark' && this.current?.kind === 'subjects' && this.atItAt.has(this.current.focus)) this.breath = { from: this.current.key, of: this.current.members, view: choice.key };
    if (!over && !same && this.stoodLong(input, choice) && !this.silent(input, choice as SubjectChoice)) { this.turns++; this.turnedAt = now; }
    if (busy && choice?.kind === 'landmark' && choice !== this.current) choice.near = true; // (#12020: also one that comes after CARRY_HOLD s)
    // Cut discipline: at most one cut per MIN_CUT seconds (a subject the solver rejected before any cut on screen is the only
    // exception, #7069).
    if (choice && choice.key !== this.current?.key) {
      // (#11098: nor is there haste to a Soul refused itself, all there is to show)
      if (this.current && now - (choice.kind === 'subjects' && this.refusedUntil(choice) > now ? Math.max(this.lastCut, this.shownAt) : this.lastCut) < MIN_CUT) { this.mark(this.current, input); this.rememberTalk(); return this.current; }
      // (nor in the middle of what somebody on screen says, but for something worth twice as much)
      const on = this.current;
      if (on?.kind === 'subjects' && input.saying && this.refusedUntil(on) <= now && (choice.kind === 'landmark' || choice.score < 2 * on.score)
        && this.line.waits(on.members.filter(id => ids.has(id)), choice.kind === 'subjects' ? choice.members : [], input.saying)) { this.mark(on, input); this.rememberTalk(); return on; }
      if (on?.kind === 'subjects' && this.silent(input, on)) for (const m of on.members) {
        this.hushed.set(m, now + COOLDOWN);
        if (choice.kind === 'subjects' && this.atItAt.has(choice.focus)) for (const k of ['soul:', 'group:']) this.cooling.set(k + m, now + COOLDOWN);
      }
      this.lastCut = now; this.noise.clear();
      if (turn) { this.passed = { id: turn.focus, at: now }; this.breath = null; } // (#12191: it counts once it is on screen, not while a line is still heard out)
    }
    this.line.done();
    // (over from one at work to another who is in the picture already: from another side)
    { const on = this.current; if (this.cast && !this.stories && choice?.kind === 'subjects' && on?.kind === 'subjects' && choice.key !== on.key && this.atItAt.has(choice.focus) && choice.focus !== on.focus && on.members.includes(choice.focus)) this.otherSide = true; }
    if (choice && choice !== this.current) { if (choice.key !== this.current?.key) { this.since = this.shownAt = now; if (this.otherSide) { this.turns++; this.turnedAt = now; } else this.turns = 0; this.turn = choice.kind === 'subjects' && (choice === this.idler || (choice.score < LANDMARK_SCORE && idleTurns(input))) ? 'idle' : null; this.dozer = this.turn && !night(input) && allAsleep(input) ? choice.key : null; } this.current = choice; }
    if (choice?.kind !== 'subjects' || choice.tier !== 1) this.waited = false;
    if (choice) this.mark(choice, input);
    this.rememberTalk();
    return choice;
  }
  /** #10945: the bodies, with whoever stands or sits for a moment between two moves at a thing (HANDS_LINGER) still at it. */
  private stillAt(input: DirectorInput): readonly DirectorBody[] {
    const now = input.now;
    for (const [id, w] of this.work) if (w.until <= now || w.until > now + HANDS_LINGER) this.work.delete(id);
    for (const id of this.loadedAt.keys()) if (!input.bodies.some(b => b.id === id && b.carries)) this.loadedAt.delete(id);
    return input.bodies.map((b) => {
      const a = b.activity ?? '';
      if (b.carries) { if (!this.loadedAt.has(b.id)) this.loadedAt.set(b.id, now); this.work.set(b.id, { activity: 'operate', until: now + HANDS_LINGER }); return b; }
      if (HANDS.test(a) || AT_LENGTH.test(a)) { this.work.set(b.id, { activity: a, until: now + HANDS_LINGER }); return b; }
      if (b.acts) { this.work.set(b.id, { activity: a, acts: true, until: now + HANDS_LINGER }); return b; }
      const was = this.work.get(b.id); if (!was) return b;
      if (a === '' || a === 'idle' || RESTING.test(a)) return { ...b, activity: was.activity, ...(was.acts ? { acts: true } : {}) };
      this.work.delete(b.id); return b;
    });
  }
  private work = new Map<string, { activity: string; acts?: true; until: number }>();
  /** #10945: since when each of those with a load in hand has it. */
  private loadedAt = new Map<string, number>();
  /** #10945: whether somebody awake does something, or did up to SOMEBODY_AT_IT s ago: moves something, carries, dances, rides, talks. */
  private atIt(input: DirectorInput): boolean {
    const now = input.now, says = (id: string) => { const s = input.speaking.get(id); return !!s && now - s.at < SPEECH_RECENT; };
    for (const b of input.bodies) if ((b.riding && !input.shut?.has(b.id)) || (isUp(b, input) && (doing(b).score >= ACTING || says(b.id)))) {
      // (one passed over while they did nothing, who begins something: there is something new to show of them)
      if (this.cast && !b.riding && !this.atItAt.has(b.id)) { this.banned.delete('soul:' + b.id); this.refusedSoul.delete(b.id); }
      this.atItAt.set(b.id, now);
      if (this.hushed.delete(b.id)) { this.cooling.delete('soul:' + b.id); this.cooling.delete('group:' + b.id); }
    }
    for (const [id, t] of this.atItAt) if (t > now || now - t >= SOMEBODY_AT_IT) this.atItAt.delete(id);
    return this.atItAt.size > 0;
  }
  /** Who that is, and when each last did. */
  private atItAt = new Map<string, number>();
  /** Who was on screen in silence with others, and until when they are not gone back to while somebody who is at something can be shown, though
   *  that one pauses between two moves. One of them who begins something is not kept waiting. */
  private hushed = new Map<string, number>(); private quietThere = false; private breathAt = -Infinity; private breath: { from: string; of: readonly string[]; view: string | null; /** due by itself, not in place of another side */ look?: true; at?: readonly number[] } | null = null; private otherSide = false;
  /** #10945: whoever carries is not left for another in the middle of it (CARRY_HOLD). */
  private carrying(input: DirectorInput, all: readonly SubjectChoice[]): SubjectChoice | null {
    const cur = this.current; if (cur?.kind !== 'subjects' || !(input.now - (this.loadedAt.get(cur.focus) ?? -Infinity) < CARRY_HOLD)) return null;
    return all.find(c => c.key === cur.key) ?? null;
  }
  /** #10946: the scene the viewer stays on is on screen, at once (a press is no cut of the director's). It goes on seeing
   *  and counting what is shown, so that it knows afterwards what has been on. */
  private staying(stay: SubjectChoice, input: DirectorInput): SubjectChoice {
    const now = input.now;
    if (this.current?.key !== stay.key) { this.since = this.shownAt = this.lastCut = now; this.noise.clear(); }
    this.turn = this.dozer = null; this.turns = 0; this.waited = this.away = this.soulFirst = false;
    this.started = Math.min(this.started ?? now, now - OPENING); // (the opening view is over)
    this.current = stay; this.mark(stay, input); this.rememberTalk();
    return stay;
  }
  /** #10946: automatic again: the scene stayed on is the director's own choice of those Souls, shown long enough; it goes on
   *  to something else as soon as a cut is due, and does not come back to them at once (its memory has their shots). */
  private letGo(input: DirectorInput, all: readonly SubjectChoice[]) {
    const cur = this.current;
    if (cur?.kind !== 'subjects' || !cur.key.startsWith('scene:')) return;
    const own = all.map(c => ({ c, n: c.members.filter(id => cur.members.includes(id)).length })).filter(x => x.n).sort((a, b) => b.n - a.n || b.c.score - a.c.score)[0]?.c;
    for (const c of all) if (c.members.every(id => cur.members.includes(id))) this.cooling.set(c.key, input.now + COOLDOWN);
    this.current = own ? { ...own, focus: own.members.includes(cur.focus) ? cur.focus : own.focus } : null;
    this.since = input.now - MAX_HOLD; this.rememberTalk();
  }
  /** #12191 (`cast` only): Souls together, whatever they do, are left after ACT_HOLD s on screen and then rest for as long as they were shown: never
   *  more than half the time, while anybody else is at something or talks (a ride has its own share; for who only walks by a talk is not left, #5708). */
  private restActs(input: DirectorInput, all: SubjectChoice[]) {
    if (this.stories) return;
    const now = input.now, cur = this.current, on = cur?.kind === 'subjects' && cur.tier === 1 ? cur.key : null;
    if (this.actOn && this.actOn.key !== on) { this.rested.set(this.actOn.key, now + Math.min(ACT_HOLD, now - this.actOn.from)); this.actOn = null; }
    if (on) this.actOn ??= { key: on, from: now };
    for (const [k, until] of this.rested) if (until <= now || k === on) this.rested.delete(k);
    const out = (c: SubjectChoice) => this.rested.has(c.key) || c.key === on && now - this.actOn!.from >= ACT_HOLD, of = new Set(all.filter(out).flatMap(c => c.members));
    if (of.size && all.some(c => !out(c) && !c.key.startsWith('ride:') && this.atItAt.has(c.focus) && !of.has(c.focus))) all.splice(0, all.length, ...all.filter(c => !out(c)));
  }
  private actOn: { key: string; from: number } | null = null; private rested = new Map<string, number>();
  /** #5708 (`cast` only): a ride's air time. The time since the last call counts for a ride when the choice on screen
   *  is a rider; a ride is then dropped from `all` once it has had RIDE_SHARE of the last RIDE_WINDOW seconds, and not
   *  started without room for MIN_HOLD more. One attraction for every ride: stricter than one per carrier. */
  private share(input: DirectorInput, all: SubjectChoice[]) {
    const now = input.now, cur = this.current, riding = new Set(input.bodies.filter(b => b.riding).map(b => b.id));
    if (this.lastNow !== null && cur?.kind === 'subjects' && riding.has(cur.focus)) this.air.push({ t: now, dt: Math.min(1, Math.max(0, now - this.lastNow)) });
    this.lastNow = now;
    while (this.air.length && this.air[0].t <= now - RIDE_WINDOW) this.air.shift();
    const used = this.air.reduce((a, x) => a + x.dt, 0), cap = RIDE_SHARE * RIDE_WINDOW;
    for (let i = all.length - 1; i >= 0; i--) if (riding.has(all[i].focus) && !(all[i].key === cur?.key && all[i].key === this.over?.key && now < this.over.until) && (all[i].key === cur?.key ? used >= cap : used + MIN_HOLD > cap)) all.splice(i, 1);
    // #7667: nor while Souls together are live on screen: the ride waits for their end or HOLD_LIMIT, then has its turn
    if (this.together) for (let i = all.length - 1; i >= 0; i--) if (riding.has(all[i].focus) && all[i].key !== cur?.key) all.splice(i, 1);
  }
  /** #7667: Souls together (tier 1) on screen, still live (a candidate now), for less than HOLD_LIMIT: neither the ride's
   *  share nor a town view (all are scheduled while Souls act, #6511) cuts in: cutting away and back to them is a return
   *  of the same Souls. Each waits for their end or HOLD_LIMIT on screen, then has its turn by the ordinary rules. Read
   *  once a call, before the floor narrows the candidates: the candidate on screen, or null. */
  private together: SubjectChoice | null = null;
  /** #7704: something waited for the Souls together on screen (the floor's turn-away, a view). */
  private waited = false;
  /** #7704: the floor has turned away: it stays away until tier-1 shots are back under FLOOR_HIGH, while there is another
   *  Soul to turn to (it waits HOLD_LIMIT for Souls together, so one turn is longer than MIN_CUT). */
  private away = false;
  /** #7704: when the choice on screen took it (`since` is moved back to hold a subject on; this is not). */
  private shownAt = -Infinity;
  /** #7704: what waited has its turn at the cut that leaves the Souls together, before the subject that cut was going
   *  to (the next story usually, fresh: it follows by the ordinary rules): a view due, as a bridge to it, else the best
   *  subject of none of their Souls, as the floor's turn-away would have taken. */
  private turnAfter(input: DirectorInput, all: SubjectChoice[], choice: DirectorChoice | null, floor: 'only' | 'away' | null): DirectorChoice | null {
    const now = input.now, cur = this.current;
    if (!this.waited || floor === 'only' || choice?.kind !== 'subjects' || cur?.kind !== 'subjects' || cur.tier !== 1 || choice.key === cur.key || now - this.lastCut < MIN_CUT) return choice;
    const theirs = (c: SubjectChoice) => c.members.some(id => cur.members.includes(id) || choice.members.includes(id));
    if (theirs(choice) && choice.members.some(id => cur.members.includes(id))) return choice;
    this.together = null; this.waited = false;
    if (this.stories && this.acting && input.landmarks.length && this.viewDue(now)) {
      const v = this.landmark(input, now, false, choice.story ? [choice.story.place[0], choice.story.place[1]] : null);
      if (v?.kind === 'landmark') { this.bridgeTo = choice.story?.key ?? choice.key; return v; }
    }
    const other = all.filter(c => c.tier !== 1 && !theirs(c)).sort((a, b) => this.effective(b, now) - this.effective(a, now) || a.key.localeCompare(b.key))[0];
    return other ? this.marked(other, 0, now) ?? choice : choice;
  }
  private togetherOn(now: number, all: readonly SubjectChoice[]): SubjectChoice | null {
    const cur = this.current;
    return cur?.kind === 'subjects' && cur.tier === 1 && now - this.shownAt < HOLD_LIMIT ? all.find(c => c.key === cur.key) ?? null : null;
  }
  /** #6508: the viewer's Souls present, their share of the Souls present, and whether the lean is on (their shots had
   *  under MINE_CAP of the last MINE_WINDOW s). Sets this call's weights, and gives a candidate with several members the
   *  first of theirs as its focus. With none, nothing is touched. */
  private leanFor(input: DirectorInput, all: SubjectChoice[]): { ids: string[]; share: number; on: boolean } | null {
    const set = input.mine, now = input.now;
    this.lean = () => 1;
    if (!set?.size) { this.mineLast = null; return null; }
    const ids = input.bodies.map(b => b.id).filter(id => set.has(id)).sort();
    for (const id of ids) if (!this.mineSeen.has(id)) this.mineSeen.set(id, now);
    const cur = this.current;
    if (this.mineLast !== null && cur?.kind === 'subjects' && cur.members.some(id => set.has(id))) this.mineAir.push({ t: now, dt: Math.min(1, Math.max(0, now - this.mineLast)) });
    this.mineLast = now;
    while (this.mineAir.length && this.mineAir[0].t <= now - MINE_WINDOW) this.mineAir.shift();
    if (!ids.length) return null;
    const share = ids.length / input.bodies.length, on = this.mineAir.reduce((a, x) => a + x.dt, 0) < MINE_CAP * MINE_WINDOW;
    for (const c of all) if (c.members.length > 1) { const m = c.members.find(id => set.has(id)); if (m) c.focus = m; }
    if (on) this.lean = c => c.members.some(id => set.has(id)) ? 1 + MINE_LEAN * (1 - share) : 1;
    return { ids, share, on };
  }
  /** #6508: the Soul of the viewer's due a check-in (the longest overdue), or null: last on screen MINE_EVERY s ago, or
   *  never and first seen MINE_FIRST s ago. */
  private mineDue(ids: readonly string[], now: number): string | null {
    let due: string | null = null, most = 0;
    for (const id of ids) {
      const last = this.shown.subject.get(id), over = last !== undefined ? now - last - MINE_EVERY : now - (this.mineSeen.get(id) ?? now) - MINE_FIRST;
      if (over >= 0 && (due === null || over > most)) { due = id; most = over; }
    }
    return due;
  }
  /** #6506: the time since the last call is the air time of the choice on screen. */
  private count(input: DirectorInput) {
    const now = input.now, cur = this.current;
    if (this.ledgerAt !== null && cur) this.ledger.push({ t: now, dt: Math.min(1, Math.max(0, now - this.ledgerAt)), key: cur.key, tier: cur.kind === 'subjects' ? cur.tier ?? null : null, live: this.wasLive, act: this.acting });
    this.ledgerAt = now;
    while (this.ledger.length && this.ledger[0].t <= now - SHOWN_WINDOW) this.ledger.shift();
  }
  /** #6506: seconds a choice was on screen since `from`. */
  private aired(key: string, from: number) { let a = 0; for (const x of this.ledger) if (x.key === key && x.t > from) a += x.dt; return a; }
  /** #6511: the share of the air time since `from` on views (of the time Souls acted, with `live`). */
  private viewShare(from: number, live: boolean) { let all = 0, views = 0; for (const x of this.ledger) if (x.t > from && (!live || x.act)) { all += x.dt; if (x.key.startsWith('landmark:')) views += x.dt; } return all > 0 ? views / all : 0; }
  /** #6511: Souls act (or did, QUIET_AFTER s ago) and no view is due: the views wait. While anyone acts a view is an
   *  establishing beat: one every VIEW_EVERY s, within VIEW_SHARE of that air time. */
  private viewHeld(now: number) { return this.stories && now - this.lastLive < QUIET_AFTER && !this.viewDue(now); }
  // (and only when no wide has established the scene in the last WIDE_RECENT s: the planner's own A or W shot is the beat)
  private viewDue(now: number) { return !overWide() && now - Math.max(this.lastView, this.actSince ?? this.lastLive) >= this.viewGap && !this.memory.list.some(r => (r.scale === 'A' || r.scale === 'W') && r.t1 > now - WIDE_RECENT) && this.viewShare(now - FLOOR_WINDOW, true) <= VIEW_SHARE - BRIDGE_HOLD / FLOOR_WINDOW; }
  /** #6511: the quiet world with every view shown in the last MEMORY s: a walker's turn, else the view on screen runs on
   *  (the tour's next move) up to QUIET_RUN, else the view shown longest ago (a view again, on another move, is better
   *  than a Soul standing idle: that reads as a frozen world). */
  private spent(input: DirectorInput, now: number, floor: 'only' | 'away' | null): DirectorChoice | null {
    if (!this.quiet(now) || !input.landmarks.length || this.resting(input)) return null;
    const turn = this.cast ? this.castTurn(input, floor) : null; if (turn) return turn;
    const cur = this.current; if (cur?.kind === 'landmark' && cur.key.startsWith('landmark:') && (now - this.since < (cur.landmark.dull ? DULL_HOLD : QUIET_RUN) || input.landmarks.length < 2)) return cur;
    // (#5182: at night one with a Soul near, when any has)
    let l: Landmark | null = null, at = Infinity; const near = nightViews(input);
    for (const x of near.length ? near : input.landmarks) { const t = cur?.kind === 'landmark' && cur.landmark.id === x.id ? Infinity : this.viewAt.get(x.id) ?? -Infinity; if (t < at) { at = t; l = x; } }
    if (!l || (cur && now - this.lastCut < MIN_CUT)) return cur;
    this.recentLandmarks = [...this.recentLandmarks, l.id].slice(-6); this.viewAt.set(l.id, now); this.lastView = now;
    return { kind: 'landmark', key: 'landmark:' + l.id, label: l.label, score: LANDMARK_SCORE, landmark: l, since: now };
  }
  /** #11098: until when a Soul filmed alone is refused, under whatever name it was (its walk, its arrival, a look at the viewer's own). */
  private refusedSoul = new Map<string, number>();
  /** #11098: until when the page's refusal of this choice holds. */
  private refusedUntil(c: SubjectChoice) {
    return Math.max(this.talkBanned.get(this.talkRaw.get(c.key) ?? '') ?? -Infinity, this.banned.get(c.key) ?? -Infinity, c.members.length === 1 ? this.refusedSoul.get(c.focus) ?? -Infinity : -Infinity);
  }
  /** #11098: the rules found nothing: never nothing while there is something to show (the page would keep a dead picture). The Soul on
   *  screen goes on (as it was: no cut, no new turn, so whatever happens takes over by the rules above), else the best other
   *  one awake, idle or not, else the view shown longest ago; with none of these the one refused longest ago, REFUSED_AGAIN s on. */
  private always(input: DirectorInput, raw: readonly SubjectChoice[]): DirectorChoice | null {
    const now = input.now, cur = this.current, until = (c: SubjectChoice) => this.refusedUntil(c);
    const bodies = input.bodies.filter(b => !b.inWater && !input.asleep?.has(b.id) && !/sleeping|swimming/.test(doing(b).label)), up = new Set(bodies.map(b => b.id));
    if (cur?.kind === 'subjects' && up.has(cur.focus) && until(cur) <= now) return cur;
    // (each alone too: of a refused circle its members may well be shown one by one)
    const alone = bodies.map((b): SubjectChoice => { const a = doing(b); return { kind: 'subjects', key: 'soul:' + b.id, label: a.label, score: a.score, focus: b.id, members: [b.id], phase: 'working', twoShot: false }; });
    for (const pool of [raw.filter(c => up.has(c.focus)), alone]) {
      const free = pool.filter(c => until(c) <= now), other = this.draw(free.filter(c => !this.isCooling(c.key)), input, c => c.score) ?? this.draw(free, input, c => c.score);
      if (other) return other;
    }
    if (cur?.kind === 'landmark' && input.landmarks.some(l => l.id === cur.landmark.id)) return cur;
    const at = this.stayWith(now, bodies); if (at) return at;
    const l = [...input.landmarks].sort((a, b) => +this.banned.has('landmark:' + a.id) - +this.banned.has('landmark:' + b.id) || (this.viewAt.get(a.id) ?? -Infinity) - (this.viewAt.get(b.id) ?? -Infinity))[0];
    if (l) { this.viewAt.set(l.id, now); this.lastView = now; return { kind: 'landmark', key: 'landmark:' + l.id, label: l.label, score: LANDMARK_SCORE, landmark: l, since: now }; }
    // (its refusal stands: refused again, the 40 s begin anew, so it is asked for once in REFUSED_AGAIN s)
    const again = alone.sort((a, b) => until(a) - until(b))[0];
    return again && now - (this.refusedFrom.get(again.focus) ?? -Infinity) >= REFUSED_AGAIN ? again : null;
  }
  /** #6511: the quiet world: stories are on (`?director=stories`) and nobody has acted for QUIET_AFTER s. */
  private quiet(now: number) { return this.stories && !this.acting && now - this.lastLive >= QUIET_AFTER; }
  /** #6511: whether anyone acts now (sets `lastLive`, the last time anyone did). */
  private act(input: DirectorInput, all: readonly SubjectChoice[]) {
    const now = input.now;
    this.acting = this.wasLive || input.speaking.size > 0 || all.some(c => EVENT.test(c.key)) || input.bodies.some(b => doing(b).score >= ACTING);
    if (!this.acting) { this.actSince = null; return; }
    this.lastLive = now; this.actSince ??= now;
  }
  /** #6511: the next story's place on the ground (the bridge's aim): the live story of the lowest tier, latest developed. */
  private nextStory(input: DirectorInput): [number, number] | null {
    let best: Story | null = null;
    for (const s of input.stories ?? []) if (live(s, input.now) && (!best || s.tier < best.tier || (s.tier === best.tier && s.developed > best.developed))) best = s;
    this.bridgeTo = best?.key ?? null;
    return best ? [best.place[0], best.place[1]] : null;
  }
  /** #6511: the story the last bridge led to (it is cut to when the bridge ends, whatever the bounds would draw). */
  private bridgeTo: string | null = null;
  /** #6511: when each view was last put on screen by `landmark` (the quiet world repeats none within MEMORY). */
  private viewAt = new Map<string, number>();
  /** #6506: a story's focus is the member who spoke or began a gesture (an activity other than standing, walking,
   *  sitting or lying) last; else the one its candidate named. Of the members who stay: one walking at CAST_SPEED or
   *  more is leaving (it is out of the story a moment later, and the planner would cut to a new lead), unless they all
   *  move, together. */
  private storyFocus(c: SubjectChoice, input: DirectorInput): string {
    const still = c.members.filter(id => (this.motion.get(id)?.speed ?? 0) < CAST_SPEED), from = still.length ? still : c.members;
    let best = from.includes(c.focus) ? c.focus : from[0], at = -Infinity;
    for (const id of from) {
      const m = this.motion.get(id), began = m && Number.isFinite(m.changed) && !PLAIN.test(m.activity.replace(/^mars:/, '')) ? m.changed : -Infinity;
      const t = Math.max(input.speaking.get(id)?.at ?? -Infinity, began);
      if (t > at) { at = t; best = id; }
    }
    return best;
  }
  /** #6506: the tier-1 floor. While a story is live: under FLOOR_LOW of the last FLOOR_WINDOW seconds on tier-1 shots,
   *  only tier-1 candidates are in the draw ('only'); over FLOOR_HIGH, once a story has been live FLOOR_AFTER seconds,
   *  the tier-1 shot on screen gives way to a candidate of another tier worth LANDMARK_SCORE (any, in a world with no
   *  views), or a view, when there is one ('away'). The share is of the air time while a story was live. Both are decided
   *  early enough to keep the share inside: a change of tier is a cut, held at least MIN_CUT, and over it the share can
   *  move twice as fast as it is filled (the window's other end drops out), so a tier-1 shot is left only with room for
   *  that (FLOOR_LOW + LEAVE) and returned to only with room for it (FLOOR_HIGH − LEAVE); the shot on screen changes
   *  tier a decision step (STEP) before a bound. */
  private floor(input: DirectorInput, all: SubjectChoice[]): 'only' | 'away' | null {
    const now = input.now;
    this.wasLive = (input.stories ?? []).some(s => s.tier === 1 && live(s, now));
    if (!this.wasLive) { this.liveSince = null; return null; }
    this.liveSince ??= now;
    // (the share is of the air time while a story was live, as the reel's yardstick counts it)
    let total = 0, first = 0;
    for (const x of this.ledger) if (x.live && x.t > now - FLOOR_WINDOW) { total += x.dt; if (x.tier === 1) first += x.dt; }
    const share = total > 0 ? first / total : 0;
    const on = this.current?.kind === 'subjects' && this.current.tier === 1, LEAVE = 2 * MIN_CUT / FLOOR_WINDOW, STEP = 1 / FLOOR_WINDOW;
    const keep = (f: (c: SubjectChoice) => boolean) => { const k = all.filter(f); all.length = 0; all.push(...k); };
    if (share < FLOOR_LOW + (on ? LEAVE : STEP)) {
      if (!all.some(c => c.tier === 1)) return null;
      // (#7724: nor when every one of them would be a return too soon: Souls just left are not brought back for it.
      // #7730: the share is filled from Souls together not shown lately first: one of a group's members on their own, a
      // shot of them that is no return of the group, before the floor gives up and the camera turns away)
      const others = all.filter(c => c.tier === 1 && c.key !== this.current?.key);
      if (others.length && !others.some(c => this.allowed(c, input) !== 1)) {
        const members = all.filter(c => c.tier === 1).flatMap(g => g.members.map((id): SubjectChoice => ({ kind: 'subjects', key: 'soul:' + id, label: g.label, score: g.score, focus: id, members: [id], phase: 'working', twoShot: false })))
          .filter((c, i, a) => a.findIndex(x => x.key === c.key) === i && input.bodies.some(b => b.id === c.focus) && this.allowed(c, input) !== 1);
        if (members.length) { const cur = all.find(c => c.key === this.current?.key && c.tier === 1); all.length = 0; all.push(...(cur ? [cur] : []), ...members); return 'only'; }
      }
      if (!all.some(c => c.tier === 1 && this.allowed(c, input) !== 1)) return null;
      // (#6510: and a fresh tier-2 story: it lives seconds, and the interrupt rule keeps it from Souls together)
      keep(c => (c.tier === 1 && this.allowed(c, input) !== 1) || (c.tier === 2 && this.fresh(c, now))); return 'only'; // (#7730: no return among them)
    }
    // (it cuts away from a tier-1 shot; the shot cut to then has the usual rules, as any other, so a story takes the
    // camera back after one cut, as the director's other turns away do)
    // (#7704: and not while they are live and shown under HOLD_LIMIT, as the ride and the views wait: it turns away after)
    const turn = (on || (this.away && all.some(c => c.tier !== 1))) && share > FLOOR_HIGH - STEP && now - this.liveSince >= FLOOR_AFTER;
    if (!turn) this.away = false;
    if (turn && this.together) this.waited = this.away = true; // (its turn is owed: taken after them)
    if (turn && !this.together) {
      // (in a world with no town views any subject is worth a shot, as everywhere in the director)
      const other = (c: SubjectChoice) => c.tier !== 1 && (!input.landmarks.length || this.effective(c, now) >= LANDMARK_SCORE);
      if (!all.some(other) && !input.landmarks.length) return null;
      // (#7069: and while views wait for their turn (#6511), any other Soul awake, whatever it is doing: else the floor
      // could never turn away in a world where nobody else is busy, and Souls together kept nine tenths of the air)
      const awake = (c: SubjectChoice) => c.tier !== 1 && !/sleeping|swimming/.test(c.label);
      keep(!all.some(other) && this.viewHeld(now) && all.some(awake) ? awake : other); this.away = true; return 'away';
    }
    return null;
  }
  /** #2202: activity changes and speed of every body, for motion energy. */
  private track(input: DirectorInput) {
    const now = input.now;
    for (const b of input.bodies) {
      const a = b.acts && PLAIN.test(b.activity || 'idle') ? 'act' : b.activity ?? '', m = this.motion.get(b.id);
      if (!m) { this.motion.set(b.id, { activity: a, seen: now, changed: -Infinity, p: b.p, at: now, speed: 0 }); continue; }
      if (m.activity !== a) { m.activity = a; m.changed = now; }
      const dt = now - m.at;
      if (dt >= .2) { m.speed = Math.min(5, Math.hypot(b.p[0] - m.p[0], b.p[2] - m.p[2]) / dt); m.p = b.p; m.at = now; }
    }
  }
  /** #12035: for how long all of them have been at the same act with nothing new to it: nobody began, spoke or has a load; 0: they are at none. */
  private sameFor(c: SubjectChoice, input: DirectorInput): number {
    if (!this.cast || this.stories || c.tier != null || c.phase !== 'working' || EVENT.test(c.key)) return 0;
    return Math.min(...c.members.map(id => {
      const b = input.bodies.find(x => x.id === id), m = this.motion.get(id);
      return b?.acts && !b.carries && m ? input.now - Math.max(m.seen, m.changed, input.speaking.get(id)?.at ?? -Infinity) : 0;
    }));
  }
  /** #12035: the picture of an act with nothing new to it has stood on screen for MAX_HOLD s, whatever was chosen since (somebody who is in it already
   *  changes nothing): from another side, and when the page finds none, a short look elsewhere. */
  private still(input: DirectorInput, c: DirectorChoice | null) {
    const now = input.now, from = Math.max(this.screenCut, this.lookedAt);
    if (c?.kind !== 'subjects' || c.key !== this.current?.key || this.breath || this.screenCut === -Infinity || now - from < MAX_HOLD || this.sameFor(c, input) <= 0) return;
    if (this.stillFor !== from) { if (now - this.since >= .5) { this.stillFor = from; this.turns++; this.turnedAt = now; } }
    // (a turn that never came to the screen was no cut, and this look need not wait for VIEW_AGAIN; one look, or a page slow to cut would be asked anew each time before it has)
    else if (now - Math.max(this.turnedAt, this.since) >= 1.5) { this.lookedAt = now; this.lastCut = this.screenCut; this.viewOn = -Infinity; this.breath = { from: c.key, of: c.members, view: null, look: true }; }
  }
  private stillFor = -Infinity; private lookedAt = -Infinity;
  /** Who has just begun something while nothing new comes to the act on screen: the camera goes to them as soon as it may cut, but not back at once to
   *  one it has just left. (To stop, walk or sit down is no beginning.) */
  private newer(input: DirectorInput, c: DirectorChoice | null, offered: readonly SubjectChoice[]): SubjectChoice[] {
    const now = input.now;
    if (c?.kind !== 'subjects' || c.key !== this.current?.key || now - Math.max(this.lastCut, this.screenCut) < MIN_CUT || this.sameFor(c, input) < NEWS) return [];
    return offered.filter(o => { const m = this.motion.get(o.focus);
      return !!m && now - m.changed < FRESH && o.score >= ACTING && !c.members.includes(o.focus) && this.atItAt.has(o.focus) && now - (this.shown.focus.get(o.focus) ?? -Infinity) >= BREATH_EVERY; });
  }
  /** #2202: what is on screen now counts as shown (subject members, the focus's place, the shot type). */
  private mark(c: DirectorChoice, input: DirectorInput) {
    const now = input.now;
    if (c.kind === 'landmark') { this.shown.type.set('landmark', now); this.shown.place.set(cell(c.landmark.target), now); return; }
    for (const id of c.members) this.shown.subject.set(id, now);
    this.shown.focus.set(c.focus, now);
    const f = input.bodies.find(b => b.id === c.focus);
    if (f) this.shown.place.set(cell(f.p), now);
    this.shown.type.set(c.label, now);
  }
  private novelty(map: Map<string, number>, key: string, now: number) { const t = map.get(key); return t === undefined ? 0 : Math.exp(-Math.max(0, now - t) / NOVELTY); }
  /** #2202: eventfulness E of a candidate: its effective score, plus 0.5 per active member beyond two, plus 2 for speech
   *  in the last 10 s (a conversation's score already counts it), plus up to 1.5 for motion (members' activity changes in
   *  the last 20 s, 0.5 each, and their mean speed). */
  eventfulness(c: SubjectChoice, input: DirectorInput, effective: number): number {
    const now = input.now, byId = new Map(input.bodies.map(b => [b.id, b]));
    const members = c.members.map(id => byId.get(id)).filter(b => !!b);
    const active = members.filter(b => doing(b).score >= 2.5).length;
    const speech = !c.key.startsWith('conversation:') && c.members.some(id => { const s = input.speaking.get(id); return !!s && now - s.at < SPEECH_RECENT; }) ? 2 : 0;
    const ms = c.members.map(id => this.motion.get(id)).filter(m => !!m);
    const changes = ms.filter(m => now - m.changed < MOTION_WINDOW).length, speed = ms.length ? ms.reduce((a, m) => a + m.speed, 0) / ms.length : 0;
    return effective + .5 * Math.max(0, active - 2) + speech + Math.min(1.5, .5 * changes + .25 * speed);
  }
  /** #2202: priority = E · (1 − 0.6·N_subject)(1 − 0.3·N_place)(1 − 0.2·N_type), N = exp(−age/90 s). */
  priority(c: SubjectChoice, input: DirectorInput, effective: number): number {
    const now = input.now, f = input.bodies.find(b => b.id === c.focus);
    const subject = Math.max(0, ...c.members.map(id => this.novelty(this.shown.subject, id, now)));
    const place = f ? this.novelty(this.shown.place, cell(f.p), now) : 0, type = this.novelty(this.shown.type, c.label, now);
    return Math.max(0, this.eventfulness(c, input, effective)) * (1 - .6 * subject) * (1 - .3 * place) * (1 - .2 * type);
  }
  /** #2202: a seeded weighted draw among the candidates within BAND of the best priority (Gumbel-max: argmax of log P plus
   *  a Gumbel draw per key, kept until the next cut). `pool` holds the candidates eligible at all. */
  private draw(pool: SubjectChoice[], input: DirectorInput, effective: (c: SubjectChoice) => number): SubjectChoice | null {
    if (!pool.length) return null;
    const scored = pool.map(c => ({ c, p: this.priority(c, input, effective(c)) }));
    const top = Math.max(...scored.map(x => x.p));
    if (!(top > 0)) return [...pool].sort((a, b) => effective(b) - effective(a))[0];
    let best: SubjectChoice | null = null, bestKey = -Infinity;
    for (const { c, p } of scored) {
      if (p < (1 - BAND) * top) continue;
      let g = this.noise.get(c.key);
      if (g === undefined) { g = -Math.log(-Math.log(Math.min(1 - 1e-12, Math.max(1e-12, this.random())))); this.noise.set(c.key, g); }
      const w = Math.log(p * this.lean(c)) + g;
      if (w > bestKey) { bestKey = w; best = c; }
    }
    return best;
  }
  /** Fresh: an event that started within FRESH seconds and the camera has not shown yet. #6506: or a story that
   *  developed within FRESH_DEVELOP seconds and has not been on screen since (once). */
  /** #6507: the Souls a candidate films as one set (a lone Soul's shot is its focus alone). */
  private static set(c: SubjectChoice): string { return [...new Set(c.members.length ? c.members : [c.focus])].sort().join(','); }
  /** The Souls of a remembered shot as one set (`set`), worked out once. */
  private readonly filmed = new WeakMap<ShotRecord, string>();
  /** #6507: when this candidate's Souls (its key, or the same set of Souls) last left the screen, or -Infinity. */
  private left(c: SubjectChoice): number {
    const set = WorldDirector.set(c), focus = c.focus;
    let at = -Infinity;
    for (const r of this.memory.list) {
      if (r.key.startsWith('mine:') || !r.souls.length) continue; // (a check-in is not a leaving: #6508)
      let rs = this.filmed.get(r); if (rs === undefined) this.filmed.set(r, rs = [...new Set(r.souls)].sort().join(','));
      if ((r.key === c.key || rs === set || (r.souls.length === 1 && r.souls[0] === focus && c.members.length <= 1)) && r.t1 > at) at = r.t1;
    }
    return at;
  }
  /** #6507: something new happened to a candidate's Souls since `since`: a fresh event, a story that developed (#6506),
   *  or a member who began doing something (not standing, walking, sitting or lying). */
  private developed(c: SubjectChoice, input: DirectorInput, since: number): boolean {
    if (this.fresh(c, input.now) || (c.story && c.story.developed > since)) return true;
    return c.members.some(id => { const m = this.motion.get(id); return !!m && m.changed > since && !PLAIN.test(m.activity.replace(/^mars:/, '')); });
  }
  /** #7724: an event new to a tier-1 candidate's Souls since `left`: it began after, and no live story of theirs began
   *  before (a dance their activity turned into, a talk renamed, is the event already shown). */
  private newToThem(c: SubjectChoice, input: DirectorInput, left: number): boolean {
    const born = c.story ? c.story.born : this.eventSeen.get(c.key)?.[0] ?? -Infinity;
    if (born <= left) return false;
    return !(input.stories ?? []).some(s => live(s, input.now) && s.born <= left && s.members.some(id => c.members.includes(id)));
  }
  /** #6507: the first hard bound a candidate breaks (1: a return too soon; 5: a third shot running in one place), or 0.
   *  The choice on screen breaks none (it is not a return). */
  allowed(c: SubjectChoice, input: DirectorInput): number {
    const now = input.now, mem = this.memory.list;
    if (!mem.length || c.key === this.current?.key) return 0;
    const left = this.left(c), mine = !!input.mine?.size && c.members.some(id => input.mine!.has(id));
    // (#7724: Souls together, tier 1, come back within it only for an event new to them: begun since they left, and not
    // a new key over an event of theirs already on then; a fresh key or a development is no new event)
    if (now - left < (mine ? MINE_RETURN : RETURN) && !(c.tier === 1 ? this.newToThem(c, input, left) : this.developed(c, input, left))) return 1;
    const f = input.bodies.find(b => b.id === c.focus), place = f ? cell(f.p) : null, last = mem.filter(r => !r.view).slice(-PLACE_RUN);
    if (place && c.tier !== 1 && last.length === PLACE_RUN && last.every(r => r.place === place && r.key !== c.key)) return 5;
    return 0;
  }
  /** #6507: `pool` without the candidates that break a bound; when that leaves none, the pool as it was, and the bound
   *  waived is written on what is drawn from it (`why`). The waiver changes nothing else (the lean, the floor). */
  private bounded(pool: SubjectChoice[], input: DirectorInput): { pool: SubjectChoice[]; waived: number } {
    if (!this.memory.list.length || !pool.length) return { pool, waived: 0 };
    const broken = pool.map(c => this.allowed(c, input)), kept = pool.filter((_, i) => !broken[i]);
    return kept.length ? { pool: kept, waived: 0 } : { pool, waived: Math.min(...broken) };
  }
  /** #6883: every candidate would bring Souls back too soon (bound 1) and a town view may be shown instead: the view is
   *  taken, not the waiver (not while only tier-1 shots may be drawn, #6506). #7069: when the camera must `leave` (the
   *  floor turns away, or HOLD_LIMIT) and views wait for their turn (#6511), the waiver: else it could never leave.
   *  #10945: nor in place of one who is busy, once a view has been there: back to them. */
  private returnOrView(waived: number, input: DirectorInput, floor: 'only' | 'away' | null, leave = false, pool: readonly SubjectChoice[] = []): boolean {
    if (!leave && pool.some(c => this.backTo(c))) return false;
    return waived === 1 && input.landmarks.length > 0 && floor !== 'only' && !(leave && this.viewHeld(input.now));
  }
  /** #10945: a view is on screen and this is somebody busy (no ride): back to them, however lately they were shown. */
  private backTo(c: SubjectChoice): boolean {
    return this.cast && this.current?.kind === 'landmark' && c.score >= ACTING && !c.key.startsWith('ride:') && this.atItAt.has(c.focus);
  }
  /** #10945: a view was shown under VIEW_AGAIN s ago and somebody is busy: of those the one passed over longest ago, from another side, not a second
   *  view. None refused under REFUSED_AGAIN s ago;
   *  then who is awake BESIDE them, whose picture shows them too. */
  private stayWith(now: number, bodies: readonly DirectorBody[]): SubjectChoice | null {
    if (!this.cast || now - this.lastView >= VIEW_AGAIN) return null;
    const busy = bodies.filter(b => !b.riding && this.atItAt.has(b.id) && doing(b).score >= ACTING), beside = (id: string) => { const p = bodies.find(b => b.id === id)?.p; return !!p && busy.some(b => flat(b.p, p) <= BESIDE); };
    const free = (this.offered ?? []).filter(c => c.tier == null && c.key === 'soul:' + c.focus && !/sleeping|swimming/.test(c.label) && now - (this.refusedFrom.get(c.focus) ?? -Infinity) >= REFUSED_AGAIN && beside(c.focus));
    const shown = (c: SubjectChoice) => this.shown.focus.get(c.focus) ?? -1e9; // (of neighbours alike the one shown longest ago)
    const c = free.sort((a, b) => +(b.score >= ACTING) - +(a.score >= ACTING) || this.refusedUntil(a) - this.refusedUntil(b) || shown(a) - shown(b) || a.key.localeCompare(b.key))[0];
    if (!c) return null;
    for (const id of c.members) { this.banned.delete('soul:' + id); this.refusedSoul.delete(id); } this.banned.delete(c.key); this.cooling.delete(c.key);
    if (c.key === this.current?.key && now - this.turnedAt >= MIN_HOLD) { this.turns++; this.turnedAt = now; } return c;
  }
  /** Whether a refusal of this choice is over (the page holds its own until then). */
  free(c: DirectorChoice, now: number): boolean { return c.kind === 'subjects' && this.refusedUntil(c) <= now; }
  /** When each was refused last. */
  private refusedFrom = new Map<string, number>();
  /** #6507: a drawn candidate, marked as a waiver of `waived` or as a return of Souls shown in the memory. */
  /** #12191: since when a Soul who is here has not been on screen, alone or with others (at first: since it is here). */
  private unseen(id: string, now: number): number { return Math.max(this.shown.subject.get(id) ?? -Infinity, this.seen.get(id)?.[2] ?? now); }
  /** #12191: which of an act's Souls are in the picture where they are more than fit: those not on screen for longest, one who is alone at it always.
   *  While they are on screen they stay, and who begins comes in while there is room. */
  private castAct(c: SubjectChoice, act: { busy: string[]; here: string[] }, now: number) {
    const cur = this.current, on = cur?.kind === 'subjects' && cur.key === c.key ? cur.members.filter(id => act.here.includes(id)) : [], alone = act.busy.length === 1;
    const first = on.length > 1 ? on : alone ? [act.busy[0]] : [], near = (id: string) => { const k = c.members.indexOf(id); return k < 0 ? ACT_CAST : k; };
    const more = (alone ? on.length > 1 ? [] : act.here : act.busy).filter(id => !first.includes(id)).sort((a, b) => this.unseen(a, now) - this.unseen(b, now) || near(a) - near(b));
    c.members = [...first, ...more].slice(0, ACT_CAST); c.twoShot = c.members.length === 2;
    c.focus = alone && c.members.includes(act.busy[0]) ? act.busy[0] : on.length > 1 && c.members.includes((cur as SubjectChoice).focus) ? (cur as SubjectChoice).focus : c.members[0];
  }
  /** #12191: the last Soul that had a turn after it was not on screen for PASSED_OVER s, and since when. */
  private passed: { id: string; at: number } = { id: '', at: -Infinity };
  /** Such a turn, of the one it is longest for: MIN_HOLD s in place of the next choice, one in PASSED_EVERY s at most; not in the middle of Souls together, nor in
   *  place of something that has just begun. Where many wait, first who is at something, then who walks. Also while others are busy, who only stands, sits or walks (the draw leaves those out). */
  private passedOver(input: DirectorInput, next: DirectorChoice | null, floor: 'only' | 'away' | null): SubjectChoice | null {
    const now = input.now, cur = this.current, held = now - this.shownAt, cut = now - Math.max(this.lastCut, this.screenCut);
    if (!this.cast || cur?.kind !== 'subjects' || floor === 'only' || next?.kind === 'subjects' && EVENT.test(next.key) && next.key !== cur.key && this.fresh(next, now)) return null;
    const here = (this.offered ?? []).filter(c => (c.key === 'soul:' + c.focus || c.key === 'group:' + c.focus) && !this.banned.has(c.key) && this.refusedUntil(c) <= now);
    if (cur.focus === this.passed.id && held < MIN_HOLD) return here.find(c => c.key === cur.key) ?? null;
    if (cur.tier != null && next?.key === cur.key || held < MIN_HOLD || cut < MIN_CUT || now - this.passed.at < PASSED_EVERY) return null;
    const waits = here.filter(c => now - Math.max(this.unseen(c.focus, now), this.refusedFrom.get(c.focus) ?? -Infinity) >= PASSED_OVER && input.bodies.some(b => b.id === c.focus && isUp(b, input)));
    // (no more of them than have a turn in ten minutes: it goes by how long they wait alone)
    const few = waits.length <= 600 / PASSED_EVERY, rank = (c: SubjectChoice) => (few || this.atItAt.has(c.focus) ? 0 : this.walker(input, c.focus) ? 1 : 2);
    return waits.sort((a, b) => rank(a) - rank(b) || this.unseen(a.focus, now) - this.unseen(b.focus, now) || a.key.localeCompare(b.key))[0] ?? null;
  }
  private marked(c: SubjectChoice | null, waived: number, now: number): SubjectChoice | null {
    if (!c || c.key === this.current?.key) return c;
    const back = this.left(c) > now - MEMORY;
    return waived || back ? { ...c, ...(waived ? { why: `bound-${waived} waived` } : {}), ...(back ? { returning: true as const } : {}) } : c;
  }
  private fresh(c: SubjectChoice, now: number) {
    if (this.current?.key === c.key) return false;
    // (#6510: a Soul and a thing are covered once)
    if (c.tier === 2 && c.story && this.aired(c.key, c.story.born - 1e-6) > 0) return false;
    const e = this.eventSeen.get(c.key);
    if (!!e && now - e[0] < FRESH) return true;
    const s = c.story;
    return !!s && now - s.developed < FRESH_DEVELOP && this.aired(c.key, s.developed) === 0;
  }
  /** A candidate's score now: cooling and freshness. #6506: a story's heat is its base, plus its freshness (falling in
   *  a line), less its air time over the last SHOWN_WINDOW seconds. */
  private effective(c: SubjectChoice, now: number) {
    const cooling = !this.isCooling(c.key) ? 0 : this.backTo(c) ? 1 : 3;
    // (#6513: a story leans toward the busiest group)
    if (c.story) return c.story.base + freshness(c.story, now) - Math.min(SHOWN_MOST, Math.floor(this.aired(c.key, now - SHOWN_WINDOW) / SHOWN_STEP)) - cooling + BUSY_LEAN * Math.max(0, c.members.length - 1);
    return c.score - cooling + (this.fresh(c, now) ? 4 : 0);
  }
  /** Whether the shot on screen is of one who only stands there, of several who are silent together, or of an act with nothing new to it (#12035), and
   *  has been from this side for STILL_HOLD s (MAX_HOLD while the act itself is new). */
  private stoodLong(input: DirectorInput, c: DirectorChoice | null): boolean {
    if (c?.kind !== 'subjects' || c.key !== this.current?.key) return false;
    const held = input.now - Math.max(this.turnedAt, this.lastCut, this.screenCut, this.since), same = this.sameFor(c, input);
    return held >= STILL_HOLD && (this.stands(input, c) || this.silent(input, c) || same >= NEWS) || held >= MAX_HOLD && same > 0;
  }
  /** Whom the camera goes over to from one who only stands there: of those who do something the one not shown for longest,
   *  of several never shown the nearest; null: nobody does. From several who are silent together only to who really does something, and not back to
   *  their silence for COOLDOWN s (a talk or a game of theirs is another choice). */
  private goesOver(input: DirectorInput, offered: readonly SubjectChoice[], from: SubjectChoice): SubjectChoice | null {
    const now = input.now, at = (id: string) => input.bodies.find((b) => b.id === id)?.p ?? [Infinity, 0, Infinity], here = at(from.focus);
    const silent = this.silent(input, from), same = this.sameFor(from, input) > 0;
    const to = offered.filter((c) => (c.score >= LANDMARK_SCORE && (!same || this.atItAt.has(c.focus)) || same && this.walker(input, c.focus) && now - (this.shown.focus.get(c.focus) ?? -Infinity) >= BREATH_EVERY || silent && this.atItAt.has(c.focus)) && !c.members.includes(from.focus) && !(silent && (this.silent(input, c) || c.members.some((m) => from.members.includes(m)))) && this.refusedUntil(c) <= now && !(this.away && c.tier === 1)) // (#7704: not back to those the floor has just turned away from)
      .map((c) => ({ c, shown: this.shown.focus.get(c.focus) ?? -Infinity, far: flat(at(c.focus), here) }))
      .sort((a, b) => (a.shown === b.shown ? 0 : a.shown - b.shown) || a.far - b.far || a.c.key.localeCompare(b.c.key))[0]?.c;
    if (!to) return null;
    this.cooling.delete(to.key); this.over = { key: to.key, until: now + OVER_HOLD };
    return this.marked(to, 0, now);
  }
  private over: { key: string; until: number } | null = null;
  /** Whether this is one Soul who only stands (or sits) there, and nothing more (STILL_HOLD). */
  private stands(input: DirectorInput, c: SubjectChoice): boolean {
    return this.cast && c.members.length === 1 && c.tier == null && c.score < LANDMARK_SCORE && !this.walker(input, c.focus);
  }
  /** Where whoever is at work on screen is, and since when the picture has not left there (a look elsewhere, or somebody far off, starts it anew). */
  private scene: { p: readonly number[]; since: number } | null = null;
  private sceneNow(input: DirectorInput): void {
    const on = this.current, p = on?.kind === 'subjects' && !on.key.startsWith('ride:') ? input.bodies.find(b => b.id === on.focus)?.p : undefined;
    if (on?.kind === 'landmark') this.viewOn = input.now;
    // (a choice refused at once, or on screen for a moment, is no leaving)
    if (!p) { if (input.now - this.sceneAt > MOMENT) this.scene = null; return; }
    this.sceneAt = input.now;
    if (!this.scene || flat(this.scene.p, p) > GROUP && this.sceneOf !== on!.key) this.scene = { p, since: input.now }; else this.scene.p = p;
    this.sceneOf = on!.key;
  }
  private sceneOf: string | null = null; private sceneAt = -Infinity; private viewOn = -Infinity;
  private lookDue(now: number, every = BREATH_EVERY): boolean { return !this.stories && !!this.scene && now - Math.max(this.breathAt, this.scene.since) >= every; }
  /** What a short look from those `of` the shot at `here` goes to: who does something, or walks, elsewhere and was not on screen for BREATH_EVERY s; else those who
   *  sit or stand together or the nearest view, whichever was shown longer ago. */
  private elsewhere(input: DirectorInput, offered: readonly SubjectChoice[], here: readonly number[], of: readonly string[]): DirectorChoice | null {
    const now = input.now, at = (id: string) => input.bodies.find(b => b.id === id)?.p, last = (c: SubjectChoice) => Math.max(...c.members.map(m => this.shown.focus.get(m) ?? -Infinity));
    const to = offered.filter(c => c.tier == null && !c.key.startsWith('ride:') && !/sleeping/.test(c.label) && this.refusedUntil(c) <= now && now - last(c) >= BREATH_EVERY && !c.members.some(m => { const p = at(m); return of.includes(m) || !p || flat(p, here) <= BESIDE; }))
      .map(c => ({ c, worth: c.score >= ACTING || this.atItAt.has(c.focus) ? 2 : this.walker(input, c.focus) ? 1 : c.members.length > 1 ? 0 : -1, last: last(c) })).filter(x => x.worth >= 0)
      .sort((a, b) => b.worth - a.worth || (a.last === b.last ? 0 : a.last - b.last) || a.c.key.localeCompare(b.c.key))[0];
    if (to && (to.worth > 0 || to.last <= this.viewOn)) return to.c;
    this.lastView = this.viewOn; // (one only chosen, never on screen, was no view)
    const v = this.landmark(input, now, false, [here[0], here[2]]); return v?.kind === 'landmark' ? v : to?.c ?? null;
  }
  /** That short look (`elsewhere`), in place of another side (`goesOn`), and back to them. None while somebody speaks or something has just begun: another
   *  side then. */
  private breathe(input: DirectorInput, offered: readonly SubjectChoice[]): DirectorChoice | null {
    const b = this.breath, now = input.now, on = this.current; if (!b) return null;
    if (b.view === null) {
      this.breath = null; if (on?.kind !== 'subjects' || on.key !== b.from) return null;
      const p = input.bodies.find(x => x.id === on.focus)?.p, near = (q: { p: readonly number[] }) => !!p && flat(q.p, p) <= ELSEWHERE;
      // (nor while somebody there carries)
      const busy = [...input.speaking.values()].some(x => now < (x.until ?? x.at + SPEECH_RECENT)) || input.bodies.some(x => x.carries && near(x)) || offered.some(c => c.members.some(m => b.of.includes(m)) && this.fresh(c, now));
      const v = busy || !p || now - this.lastCut < MIN_CUT ? null : this.elsewhere(input, offered, p, b.of);
      if (v) { this.breath = { ...b, view: v.key, at: p }; this.breathAt = now; return v; }
      if (b.look) return null;
      this.turns++; this.turnedAt = now; return null;
    }
    if (on?.key === b.view && this.since > -Infinity && now - Math.max(this.lastCut, this.since) < MIN_CUT) return on;
    this.breath = null; if (on?.key === b.view && b.view !== b.from) this.breathAt = now;
    // (back to them, not to somebody at work somewhere else)
    const to = offered.filter(c => this.atItAt.has(c.focus) && this.refusedUntil(c) <= now && (!b.at || input.bodies.some(x => x.id === c.focus && flat(x.p, b.at!) <= ELSEWHERE)));
    const next = to.find(c => c.key !== b.from && this.allowed(c, input) !== 1) ?? to.find(c => c.key === b.from) ?? to[0] ?? null; if (next) this.cooling.delete(next.key);
    // (over to one who is in the picture already, or back to them after a view: from another side)
    this.otherSide = !!next && next.members.some(m => b.of.includes(m)); return next;
  }
  /** #10945: whether these are several who only sit or stand together: none of them, nor anybody beside them, has done, said or carried anything for
   *  SOMEBODY_AT_IT s, or walks. A slow game, a meal and music are being at it (`atIt`); so is who comes or goes. */
  private silent(input: DirectorInput, c: SubjectChoice): boolean {
    if (!this.cast || c.tier != null || c.members.length < 2 || c.label !== 'company' && c.label !== 'group') return false;
    const here = input.bodies.find((b) => b.id === c.focus)?.p; if (!here) return false;
    return !input.bodies.some((b) => (c.members.includes(b.id) || flat(b.p, here) < GROUP) && (this.atItAt.has(b.id) || this.walker(input, b.id)));
  }
  private decide(input: DirectorInput, all: SubjectChoice[], floor: 'only' | 'away' | null = null, mine: { ids: string[]; share: number; on: boolean } | null = null): DirectorChoice | null {
    const now = input.now;
    const cur = this.current;
    const curNow = cur?.kind === 'subjects' ? all.find(c => c.key === cur.key) ?? null : null;
    // #10939: a Soul filmed while it stood idle begins something: its hold starts anew, once, so its beginning is
    // not cut off; until then its turn is as long as a view's (#11185: by day, to walk is to begin something too)
    if (this.turn === 'idle' && curNow && (curNow.score >= LANDMARK_SCORE || (!night(input) && this.walker(input, curNow.focus)))) { this.turn = 'begun'; this.since = now; this.cooling.delete(curNow.key); }
    // #11099: somebody wakes while a sleeper has its turn by day: the camera goes to them, as soon as a cut may come
    if (this.dozer && cur?.key !== this.dozer) this.dozer = null;
    if (this.dozer && !allAsleep(input) && now - this.lastCut >= MIN_CUT) {
      const up = all.find(c => c.key.startsWith('soul:') && c.label !== 'swimming' && !input.asleep?.has(c.focus)); if (up) this.dozer = null;
      if (up && up.key !== cur?.key) return up;
      if (up) this.turn = null; // (the sleeper itself: it stays on screen, its turn is over)
    }
    const held = now - this.since, longest = this.turn === 'idle' ? nightSights(input) ? DULL_HOLD : LANDMARK_HOLD : MAX_HOLD;
    const effective = (c: SubjectChoice) => this.effective(c, now);
    // Something happening: an event (conversation, game, paired gesture, arrival, ride) or a talk; one Soul busy alone is not.
    const happening = (c: SubjectChoice) => EVENT.test(c.key) || c.key.startsWith('talk:') || c.score >= 9;
    if (cur?.kind === 'subjects' && curNow && held >= (cur.phase === 'conversing' ? CONVERSATION_MAX_HOLD : longest)) {
      // Variety: a long-held subject gives way to something else that is happening, else to a wide view of the town; while
      // nothing else happens the camera stays with it (never an empty landmark while something happens).
      const other = all.some(c => c.key !== cur.key && happening(c));
      if (other || !happening(curNow)) { this.cooling.set(cur.key, now + COOLDOWN); if (!other && input.landmarks.length && !this.viewHeld(now)) { const v = this.landmark(input, now, false) ?? (idleTurns(input) || this.turn === 'idle' ? this.spent(input, now, floor) : null); if (v && this.turn === 'idle') this.cooling.delete(cur.key); if (v || !this.resting(input)) return v; } } // (#6511: not while views wait; #7964: nor while they rest; #10939: at night one shown already, after a Soul's turn; and one who stood idle may come back at once when it begins something)
      else this.since = now - (cur.phase === 'conversing' ? CONVERSATION_MIN_HOLD : MIN_HOLD);
    }
    const limit = this.cast && cur?.kind === 'subjects' && now - Math.max(this.lastCut, this.freshAt) >= HOLD_LIMIT;
    // #10939: one who began something in its turn stays for its hold; the camera has given it no fresh angle by now, so it
    // is asked for one
    if (limit && this.turn && this.turn !== 'idle' && curNow && held < MAX_HOLD) this.turn = 'anew';
    else if (limit) {
      // #5708: no cut on screen for HOLD_LIMIT seconds: another subject (none of these Souls), else a town view; with
      // neither, it stays (the planner's fresh angles are then the only change)
      // (#10945: the views that are back after CARRY_HOLD s come after whoever is awake, one shown a moment ago too)
      // (#7069: while views wait for their turn (#6511), any other Soul: the limit holds)
      // (#7704: a view that waited for them, due, has its turn first)
      if (this.waited && this.stories && this.acting && input.landmarks.length && floor !== 'only' && this.viewDue(now)) { const v = this.landmark(input, now, false, this.nextStory(input)); if (v?.kind === 'landmark') { this.waited = false; return v; } }
      const others = all.filter(c => !cur.members.includes(c.focus)), worthy = others.filter(c => effective(c) >= LANDMARK_SCORE);
      const b = this.bounded(worthy.length ? worthy : input.landmarks.length && !this.overdue && !this.viewHeld(now) ? [] : others, input);
      const next = !this.overdue && this.returnOrView(b.waived, input, floor, true) ? null : this.marked(this.draw(b.pool, input, effective), b.waived, now);
      // (#6506: while only tier-1 shots may be drawn, a town view does not take their place)
      // (#6511: while a story is live a view only when one is due; else it stays)
      if (next || (input.landmarks.length && floor !== 'only' && !this.viewHeld(now))) { this.cooling.set(cur.key, now + COOLDOWN); return next ?? this.landmark(input, now, false) ?? this.spent(input, now, floor) ?? cur; }
    }
    // #2202: the next subject is drawn by priority among those worth leaving the town for (all of them when none is), so
    // a walker never takes the place of someone busy and the landmark fallback below is exactly as before.
    const worth = all.filter(c => effective(c) >= LANDMARK_SCORE);
    // #6507: the hard bounds come first; the draw (the lean, the floor's pool) is among what they leave
    const bounded = this.bounded(worth.length ? worth : all, input);
    // (#6883: and rather than cut to a return, the subject on screen stays while it may: staying is no return)
    const stay = bounded.waived === 1 && !!curNow && !this.isCooling(curNow.key);
    // (#11994: but nobody who does nothing is stayed with, nor a view shown, in place of who has a load in hand, however lately they were on screen)
    const loaded = this.cast && bounded.waived === 1 && cur?.kind === 'subjects' && standsBy(cur, all, input.bodies) ? bounded.pool.filter(c => input.bodies.some(b => b.id === c.focus && b.carries && !b.inWater)) : [];
    const best = !loaded.length && (this.returnOrView(bounded.waived, input, floor, floor === 'away', bounded.pool) || stay) ? null : this.marked(this.draw(loaded.length ? loaded : bounded.pool, input, effective), bounded.waived, now);
    // Opening: an establishing view of the town before the first cut, unless something big is on (#6506: or on screen
    // already: once shown, its novelty lowers its draw, and the opening view cut away from it)
    // (#7964: not once an opening with no Soul in view was left: views rest)
    if (input.landmarks.length && this.started !== null && now - this.started < OPENING && (!best || best.score < 9) && !(this.stories && curNow && curNow.score >= 9) && !this.resting(input)) return this.landmark(input, now, true);
    // (#6513: a new event no longer waits for Souls together's close beat)
    const event = this.eventful(input, all, held);
    if (event) return event;
    // #6511: while a story is live, a view now and then (VIEW_EVERY), the one nearest the next story, within VIEW_SHARE
    if (this.stories && this.acting && input.landmarks.length && floor !== 'only' && cur?.kind === 'subjects' && held >= MIN_HOLD && now - this.lastCut >= MIN_CUT && this.viewDue(now)) {
      const v = this.landmark(input, now, false, this.nextStory(input)); if (v?.kind === 'landmark') return v;
    }
    if (cur?.kind === 'subjects' && cur.key.startsWith('mine:')) {
      // #6508: a check-in lasts its drawn length; a fresh event takes the camera from it by the ordinary rule; then it
      // cools and the ordinary rules choose
      const taken = !!best && held >= MIN_CUT && this.fresh(best, now) && effective(best) - cur.score > 0;
      if (!taken && held < this.mineHold && input.bodies.some(b => b.id === cur.focus)) return cur;
      this.cooling.set(cur.key, now + COOLDOWN); this.cooling.set('soul:' + cur.focus, now + COOLDOWN);
    } else if (mine?.on && mine.share <= MINE_MOST && floor !== 'only' && now - this.lastCut >= MIN_CUT && !(best && happening(best) && this.fresh(best, now))
      && (!cur || cur.kind === 'landmark' || !curNow || !happening(curNow) || held >= (cur.phase === 'conversing' ? CONVERSATION_MAX_HOLD : MAX_HOLD))) {
      // #6508: a check-in on a Soul of the viewer's that is due, taken from a view, from something not happening, or from
      // a choice at its longest hold (#6506: not while only Souls together may be drawn)
      const id = this.mineDue(mine.ids, now), b = id ? input.bodies.find(x => x.id === id) : null;
      if (b) { this.mineHold = MINE_HOLD + MINE_HOLD_MORE * this.random(); return this.checkIn(b); }
    }
    if (this.cast && cur?.kind === 'subjects' && cur.key.startsWith('cast:')) {
      // C21: a walker's turn lasts while it walks, at most CAST_HOLD; something happening takes over by the usual rules
      // (fresh after MIN_CUT, much better after 3 s, better after MIN_HOLD); then a town view
      const better = best && effective(best) >= LANDMARK_SCORE ? effective(best) - LANDMARK_SCORE : -Infinity;
      const taken = !!best && ((held >= MIN_CUT && this.fresh(best, now) && better > 0) || (held >= 3 && (better >= 4 || loaded.length > 0)) || (held >= MIN_HOLD && better >= 1));
      if (!taken) { if (held < CAST_HOLD && this.walker(input, cur.focus)) return cur; return input.landmarks.length && !(this.viewHeld(now) && best) ? this.landmark(input, now, false) ?? this.spent(input, now, floor) ?? best : best; }
    }
    // #11185: by day another Soul who begins to walk takes over from one who stands idle, as soon as a cut may come
    if (this.cast && this.turn === 'idle' && !night(input) && cur?.kind === 'subjects' && held >= MIN_CUT && !worth.length) { const walks = this.castTurn(input, floor); if (walks) return walks; }
    if (cur?.kind === 'subjects') {
      // (a new side of one who only stands is a shot too: nobody who only stands takes it over sooner than that)
      if (curNow && this.turns && now - this.turnedAt < MIN_HOLD && !worth.length) return this.keep(curNow);
      if (curNow && !this.isCooling(cur.key)) {
        // (#6510: a Soul and a thing take Souls on screen only by the rule above: at TIER2_AFTER s, never before a close)
        if (best?.tier === 2 && held < TIER2_AFTER) return this.keep(curNow);
        const better = best && best.key !== cur.key ? effective(best) - effective(curNow) : -Infinity;
        const min = cur.phase === 'conversing' ? CONVERSATION_MIN_HOLD : MIN_HOLD;
        const freshBest = !!best && best.key !== cur.key && this.fresh(best, now);
        if (!(held >= MIN_CUT && freshBest && better > 0) && !(held >= 3 && better >= 4) && !(held >= min && better >= 1)) return this.keep(curNow);
      } else if (!curNow && held < 2) return cur; // briefly lost (a moment between chunks): hold the framing
    }
    // #6511: a bridge is followed by the story it was a view of
    if (cur?.kind === 'landmark' && cur.bridge && held >= MIN_CUT) { const s = all.find(c => c.story?.key === this.bridgeTo); if (s && this.allowed(s, input) !== 1) return s; } // (#7724: not to a return)
    // (#6511: while Souls act a view is a beat of BRIDGE_HOLD)
    // (#10945: while somebody busy may be shown a view is a short look)
    const back = !!best && this.backTo(best) && held >= MIN_CUT;
    if (back) this.cooling.delete(best!.key); // (and they stay)
    if (cur?.kind === 'landmark' && !back && held < (cur.bridge || (this.stories && this.acting && cur.key.startsWith('landmark:')) ? BRIDGE_HOLD : this.viewHold(cur)) && !(best && effective(best) >= 6)) return cur;
    // Nothing is happening (walkers and idlers are not a show): the town tour.
    const threshold = !input.landmarks.length ? -Infinity : LANDMARK_SCORE;
    if (!best || effective(best) < threshold) {
      // #5182: the first choice at night, and no view has a Soul near: the best subject there is, whatever its score
      // (#7048: by day, with no awake Soul near the opening view, the same: an idle Soul is still the town's one person)
      // (#11099: nobody awake: a sleeper, never one in the water, whom the draw would take first)
      if (best && this.soulFirst && (!night(input) || !nightViews(input).length)) return (allAsleep(input) ? this.idleTurn(input, all, floor, input.landmarks[0]) : null) ?? best;
      // #6510: a thing that changed with nobody near, once a minute at most
      const thing = this.thing(input, now); if (thing) return thing;
      // C21: after a town view has had its time, the walker least recently shown (never shown first) takes a turn
      // #6511: while Souls act (or did, QUIET_AFTER s ago) and no view is due, a walker's turn rather than a view
      if (this.viewHeld(now)) { const turn = this.castTurn(input, floor); if (turn) return turn;
        // (and with no walker, the shot on screen stays up to MAX_HOLD, then the best other there is, else it stays: views
        // keep VIEW_SHARE of that time. #7069: when the floor turns away from Souls together, the other Soul it leaves to)
        const stays = cur?.kind === 'subjects' && input.bodies.some(b => b.id === cur.focus);
        if (stays && held < MAX_HOLD && !(floor === 'away' && best)) return cur;
        if (best && best.key !== cur?.key) return best;
        if (stays) return cur; }
      // #10939, #11185: after a view's hold, a Soul standing idle has a turn: by night, when the views drawn are few, and by
      // day in a world with one view, or (#11099) now and then while nobody is awake
      if (cur?.kind === 'landmark' && held >= LANDMARK_HOLD && (!allAsleep(input) || now - this.viewsFrom >= SLEEPER_EVERY && this.sleeperDue(input, now))) { const turn = this.idleTurn(input, all, floor, cur.landmark); if (turn) return turn; }
      // #6511: in the quiet world a view runs on (the tour's next move) while views have had under QUIET_SHARE
      if (cur?.kind === 'landmark' && cur.key.startsWith('landmark:') && this.quiet(now) && held < QUIET_RUN && !cur.landmark.dull && this.viewShare(now - QUIET_WINDOW, false) < QUIET_SHARE) return cur;
      if (this.cast && cur?.kind === 'landmark' && held >= LANDMARK_HOLD) { const turn = this.castTurn(input, floor); if (turn) return turn; }
      // (#7964: while views rest, the best Soul there is)
      return this.landmark(input, now, false) ?? this.spent(input, now, floor) ?? (this.resting(input) ? best ?? this.castTurn(input, floor) ?? all.find(c => c.key !== cur?.key) ?? cur : null);
    }
    this.landmarkRun = 0;
    return best.key === cur?.key ? this.keep(best) : best;
  }
  /** #6510: the tier-2 story that takes the camera now, or null: fresh (begun within FRESH seconds and not on screen
   *  since), no return too soon, while no story of Souls together is fresh, and once a shot of Souls on screen has
   *  had TIER2_AFTER seconds. The best of them by its heat. */
  private eventful(input: DirectorInput, all: SubjectChoice[], held: number): SubjectChoice | null {
    const now = input.now, cur = this.current;
    if (cur?.kind === 'subjects' && held < TIER2_AFTER) return null;
    if (all.some(c => c.tier === 1 && c.story && c.key !== cur?.key && freshness(c.story, now) > 0)) return null;
    // (of the hard bounds, a return too soon (1): a fresh event in the place just filmed is still news, bound 5 aside)
    const fresh = all.filter(c => c.tier === 2 && c.key !== cur?.key && this.fresh(c, now) && this.allowed(c, input) !== 1);
    if (!fresh.length) return null;
    return this.marked(fresh.sort((a, b) => this.effective(b, now) - this.effective(a, now) || a.key.localeCompare(b.key))[0], 0, now);
  }
  /** #6510: one shot of a thing alone (a tier-4 story, the newest), at most once every THING_EVERY seconds, only while
   *  no story of Souls together or of a Soul and a thing is on (a walk to a thing is none). */
  private thing(input: DirectorInput, now: number): LandmarkChoice | null {
    if (now - this.thingAt < THING_EVERY) return null;
    if (this.acting) return null; // (#6513: no thing alone while Souls act)
    const on = (input.stories ?? []).filter(s => live(s, now));
    if (on.some(s => s.tier === 1 || (s.tier === 2 && s.kind !== 'going'))) return null;
    const s = on.filter(x => x.tier === 4 && x.aim).sort((a, b) => b.born - a.born)[0];
    if (!s?.aim) return null;
    if (this.current && now - this.lastCut < MIN_CUT) return null;
    this.thingAt = now; this.thingHold = THING_HOLD + THING_MORE * this.random();
    return { kind: 'landmark', key: s.key, label: 'thing', score: LANDMARK_SCORE, landmark: { id: s.key, label: 'thing', p: s.aim.eye, target: s.aim.target }, since: now };
  }
  /** #6510: how long a view is held: a town view LANDMARK_HOLD (#11980: one with little in it DULL_HOLD, and it never runs on), a thing alone its drawn length. */
  private viewHold(c: LandmarkChoice): number { return c.key.startsWith('thing:') ? this.thingHold : c.landmark.dull ? DULL_HOLD : LANDMARK_HOLD; }
  /** #6508: a Soul of the viewer's alone, labelled and scored as `candidates` gives a lone Soul. */
  private checkIn(b: DirectorBody): SubjectChoice {
    const { score, label } = doing(b);
    const phase = label === 'walking' || (b.carries && activityScore(b.activity).label === 'walking') ? 'walking' : label === 'presenting' ? 'presenting' : score >= 4 ? 'working' : 'idle';
    return { kind: 'subjects', key: 'mine:' + b.id, label, score, focus: b.id, members: [b.id], phase, twoShot: false };
  }
  /** #12119: whether it is time for a sleeper again: by night with sights to go round seldom, by day after two views, on a night with next to none after each. */
  private sleeperDue(input: DirectorInput, now: number): boolean {
    const wait = nightSights(input) ? SLEEPER_NIGHT : night(input) ? 0 : SLEEPER_EVERY;
    return !wait || now - Math.max(-Infinity, ...this.shown.focus.values()) >= wait;
  }
  /** #10939, #11185: with nobody doing anything or walking, the Soul a shot was of longest ago (never first), then the one
   *  nearest `view`: at night only views with a Soul near are drawn, often a single one, and a small world has a single one by
   *  day too: it followed itself for as long as everybody stood idle. By day with more views than one, those go on in turn
   *  (#6511: a view again, never a Soul standing idle). One asleep only when nobody there is awake; not one in the water, which
   *  is never a shot of its own. #11099: by day with any number of views while everybody sleeps. */
  private idleTurn(input: DirectorInput, all: readonly SubjectChoice[], floor: 'only' | 'away' | null, view: Landmark): SubjectChoice | null {
    if ((!idleTurns(input) && input.landmarks.length > 1) || floor === 'only' || all.some(c => c.score >= LANDMARK_SCORE) || input.bodies.some(b => doing(b).score >= ACTING || this.walker(input, b.id))) return null;
    const far = (c: SubjectChoice) => { const b = input.bodies.find(x => x.id === c.focus)!; return Math.hypot(b.p[0] - view.target[0], b.p[2] - view.target[2]); };
    const dry = all.filter(c => c.label !== 'swimming'), awake = dry.filter(c => c.label !== 'sleeping');
    const turn = (awake.length && !allAsleep(input) ? awake : dry).map(c => ({ c, at: this.shown.focus.get(c.focus) ?? -1e9, far: far(c) })).sort((a, b) => a.at - b.at || a.far - b.far || a.c.key.localeCompare(b.c.key))[0]?.c;
    // (its last turn's cooling is over: it would be left at once)
    if (turn) this.cooling.delete(turn.key);
    return this.idler = turn ?? null;
  }
  /** C21: whether a body is walking: labelled so, moving at CAST_SPEED or more, out of the water. */
  private walker(input: DirectorInput, id: string): boolean {
    const b = input.bodies.find(x => x.id === id), m = this.motion.get(id);
    return !!b && !!m && doing(b).label === 'walking' && m.speed >= CAST_SPEED && !b.inWater;
  }
  /** C21: the walker least recently shown; ties (those never shown) are broken by the seeded draw. */
  private castTurn(input: DirectorInput, floor: 'only' | 'away' | null = null): SubjectChoice | null {
    if (floor === 'only') return null;
    // (#6506: a live story's members are not offered alone)
    const inStory = new Set((input.stories ?? []).filter(s => live(s, input.now)).flatMap(s => s.members));
    let best: { id: string; at: number; g: number } | null = null;
    for (const b of input.bodies) {
      if (inStory.has(b.id) || !this.walker(input, b.id)) continue;
      const at = this.shown.subject.get(b.id) ?? -Infinity, g = this.random();
      if (!best || at < best.at || (at === best.at && g > best.g)) best = { id: b.id, at, g };
    }
    if (!best) return null;
    return { kind: 'subjects', key: 'cast:' + best.id, label: 'walking', score: activityScore('walk').score, focus: best.id, members: [best.id], phase: 'walking', twoShot: false };
  }
  /** A held two-shot, and (#6506) a held story, keep their focus: the planner's beats run on one lead, with its own
   *  cuts (where its pans and pull-outs begin), not a new lead each time a member speaks. */
  private keep(c: SubjectChoice) { const cur = this.current as SubjectChoice; return { ...c, focus: (c.twoShot || c.story) && cur.focus && c.members.includes(cur.focus) ? cur.focus : c.focus }; }
  private landmark(input: DirectorInput, now: number, opening: boolean, next: readonly [number, number] | null = null): DirectorChoice | null {
    const cur = this.current;
    if (cur?.kind === 'landmark' && (opening || now - this.since < this.viewHold(cur))) return cur;
    if (!opening && this.resting(input)) return null;
    const at = opening ? null : this.stayWith(now, input.bodies.filter(b => isUp(b, input))); if (at) return at;
    // (#6513, the owner's pick: no town view while Souls act, the opening aside: they are what Broadcast films. A thing
    // alone is shown only while no story is on, as before; the quiet world keeps its tour)
    if (!opening && this.stories && this.acting) return null;
    if (this.together && !opening) { this.waited = true; return this.keep(this.together); } // (#7667: they stay; the view waits for its turn)
    // #6511: while a story is live every view is a bridge (the floor's turn away too)
    next ??= !opening && this.stories && this.wasLive ? this.nextStory(input) : null;
    // (#6511: in the quiet world no view repeats within MEMORY: the views put on screen here count, and the one on it)
    const quiet = !opening && this.quiet(now), shown = new Set(this.memory.list.filter(r => r.view && r.t1 > now - MEMORY).map(r => r.view!));
    if (quiet) { for (const [id, t] of this.viewAt) if (t > now - MEMORY) shown.add(id); if (cur?.kind === 'landmark') shown.add(cur.landmark.id); }
    const l = opening ? input.landmarks[0] : drawLandmark(input, this.recentLandmarks, this.random, shown, next, quiet);
    if (!l) return null;
    if (cur && now - this.lastCut < MIN_CUT) return cur;
    this.recentLandmarks = [...this.recentLandmarks, l.id].slice(-6); this.viewAt.set(l.id, now);
    this.landmarkRun = cur?.kind === 'landmark' ? this.landmarkRun + 1 : 1;
    this.lastView = now; if (next || (this.stories && this.acting)) this.viewGap = VIEW_EVERY[0] + (VIEW_EVERY[1] - VIEW_EVERY[0]) * this.random();
    return { kind: 'landmark', key: 'landmark:' + l.id, label: l.label, score: LANDMARK_SCORE, landmark: l, since: now, ...(next ? { bridge: true as const } : {}) };
  }
}

/** A landmark pose with a slow drift: a few degrees of orbit and a gentle push-in over the hold. */
export function landmarkPose(l: Landmark, seconds: number): { position: [number, number, number]; target: [number, number, number]; fov: number } {
  const [px, py, pz] = l.p, [tx, ty, tz] = l.target;
  const k = Math.min(1, Math.max(0, seconds / LANDMARK_HOLD));
  const ease = k * k * (3 - 2 * k);
  const angle = (ease - .5) * 0.07, push = 1 - 0.05 * ease;
  const dx = px - tx, dz = pz - tz, c = Math.cos(angle), s = Math.sin(angle);
  return { position: [tx + (dx * c - dz * s) * push, ty + (py - ty) * push, tz + (dx * s + dz * c) * push], target: [tx, ty, tz], fov: 45 };
}
