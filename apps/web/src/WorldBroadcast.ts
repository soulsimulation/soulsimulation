import * as THREE from 'three';
import {WorldRenderedVisibility} from './WorldRenderedVisibility.ts';
import { arrivalOver, cardGone, whenMarked } from './arrival-marks.ts';
import type { SampledEntity } from '../../../mars/viewer/engine/take/replay.ts';
import type { Entity } from '../../../mars/viewer/engine/world/types.ts';
import type { SpatialScene } from '../../../mars/viewer/engine/spatial/types.ts';
import type { CameraPose } from '../../../mars/viewer/engine/camera/shots.ts';
import type { SceneStay } from './scene-stay.ts';
import { scenesPiece } from './scenes-load.ts';
import { WorldDirector, MIN_CUT, MAX_HOLD, activityScore, candidates, placeOf, landmarkPose, type DirectorBody, type DirectorChoice, type Landmark, type SubjectChoice } from './WorldDirector.ts';
import { WORLD_PLACE_VIEWS, REGION_PLACE_VIEWS } from './WorldPlaces.ts';
import { WorldTour, openingMove, type TourView } from './WorldTour.ts';
import { speakingNow, speaksNow } from './dialogue-speaking.ts';
import { BALLOON } from './WorldBalloonRide.ts';
import { liftHorizon } from './broadcast-horizon.ts';
import { besides, HOLD, SceneHold, type HeldView, type RideSide } from './scene-hold.ts';
import { PAUSE, STANDS } from './camera/directors/lively.ts';
import { sequencesOn, staysDirector, storiesFirst } from './camera/stream-tap.ts';
import type { BroadcastStage, StageRound, StageShot } from './camera/broadcast-page.ts';
import { Tracker } from './broadcast-tracking.ts';
import type { Sequences } from './camera/broadcast-sequences.ts';
import type { Director } from './camera/directors/newsroom.ts';
import { FIGURE_WAIT, FIRST, firstPose, OVERVIEW_LATE, OVERVIEW_STANDS, Waiting, wantedOf, type FirstPicture, type FirstTour, type Overview } from './camera/broadcast-opening.ts';
import type { Drawn, Opener } from './camera/first-move.ts';
import { errorText, retryImport } from './retry-import.ts';
import { loadAlone } from './quietly.ts';
import type { ChunkLike } from './camera/follow-page.ts';
import type { Vec3 } from './camera/planner/subject.ts';
import type { Backdrop, FoundView } from './camera/broadcast-views.ts';
import { COVER_AREA, COVER_GRID, EMPTY_GRID, EMPTY, emptyWhy, EmptyWatch, FramePace, acrossShare, bodyPoints, coverShare, type EmptyWhy } from './broadcast-empty.ts';
/** #6511: the found views' module (its own chunk). */
type ViewsModule = typeof import('./camera/broadcast-views.ts');
type MapTile = Parameters<ViewsModule['builtFromMap']>[0] extends Iterable<infer T> ? T : never;
type Views = { tour: WorldTour; views: readonly TourView[]; landmarks: readonly Landmark[] };
type Hints = NonNullable<ReturnType<NonNullable<WorldBroadcast['hints']>>>;
/** #10945: a first picture is looked at for `ms` in each picture before the cut to it, for `wait` s in all, then it is cut to as it is; so many other `tries`; a list of what is drawn is good for `old` s. */
const BEFORE = { ms: 1, wait: .3, tries: 2, old: 2 };
/** #10945: the camera has so long to arrive at a director's choice before its picture is held (s); a Soul counts as going fast
 *  from the first of these, until it is under the second (m/s). */
const ARRIVES = 5, FAST = 3.5, SLOWER = 2.5;
/** #10945: the shares of the frame's height at which a Soul is far too large or small in a held picture (planner.ts `KEEP`), for so long (s); and how much
 *  larger or smaller another picture is clearly another. */
const BAD = { large: 1.15, small: .12, lasts: 1, other: 1.35 };
/** #11298: a Soul slower than `soul` stays where it is (m/s). Round those who stay a move of the planner's (over `glide`, m/s) is shown to its end, slowed
 *  to `most`; and the picture goes to another place by itself only so far (`way`, m:
 *  at most `most` in the hold's time for it), farther is a cut. */
const RESTS = { soul: .3, glide: .1, most: .5, way: .8 }, WALKS = /^(walk|jog|run)/;
/** #11298: with no cut the aim turns by no more than `turn` degrees from one picture to the next (`pace` degrees a second in a slow one), unless it was turning so
 *  already: what is over is faded away over `fade` seconds; over `cut` degrees it is a cut, or waits until one may be. */
const AIM = { turn: 1, pace: 30, fade: 1.5, cut: 20 };
/** #11346: a face is seen within 75 degrees of the camera, a back from over 105 (cosines); a better picture of the same talk has been there so long (s). */
const FACES = { seen: Math.cos(75 * Math.PI / 180), back: Math.cos(105 * Math.PI / 180), lasts: 1 };
/** Within MIN_CUT of a cut the camera goes along with a Soul who walks (a stand would soon have them past it): it takes up their pace and loses it over
 *  `eases` seconds, and looks `ahead` seconds on every `look` seconds whether the way is free. */
const ALONG = { eases: .5, ahead: .7, look: .2 };
/** What hides a head from a place is looked up again after this long (s), or once the place is so far from the last (m). */
const LOOKS = .25, MOVED = .7;
/** #10945: so long (s) a picture of one alone stands at least while the director stays: while they do something, and where little happens. */
const ALONE = { least: 15, quiet: 30 };
/** #10948: the same side of them, by the cosine of the angle between two pictures (35 degrees). */
const SIDE = .82;
/** What the calm hold keeps of the choice of a director that stays. */
type Steady = { id: string; choice: SubjectChoice; begun?: number; /** It began with a cut. */ cutIn?: boolean; eye?: [number, number, number]; /** The planner's move on screen, slowed: where the camera is, and where the move has got to. */ run?: { id: string; eye: number[]; goal: CameraPose; live: boolean }; /** It goes along with a Soul who walks: from where, how fast, and when the way was looked at. */ along?: { id: string; eye: [number, number, number]; target: [number, number, number]; v: [number, number, number]; p: number[]; fov: number; looked: number }; /** Where the hold goes by itself. */ to?: CameraPose; /** #10948: from which side they are filmed (radians; null: not several of them), and were before. */ side?: number | null; sides?: number[]; /** When another place was last asked for. */ asked?: number; /** Since when the planner has a picture with more faces. */ faces?: number; went?: { id: string; p: number[]; v: number; fast: boolean } };
/** #10665: how long a frame may look for places worth showing. */
const LOOK_MS = 3;

/** C21 (#5361): which kinds of choice the planner films. Souls and scenes are the planner's (#5366: Broadcast has no
 *  other path for them); rides and town views stay on their own shots (the owner likes them). */
const ROUTE = { soul: 'new', scene: 'new', ride: 'old', view: 'old' } as const;
/** The lens the planner composes Broadcast's shots for (the page's own, LiveWorld's logicalFov). */
const PLANNER_FOV = 45;
/** #6511: how far (m) a found view (an aerial over Souls who walk on) moves before its kept tour is remade. */
const VIEW_MOVED = 15;
/** What the camera log is told of a planner shot (camera/log.ts `mark`). */
export type PlannedMark = { shot: string; reason: string; high: boolean; cut: boolean };

export type WorldCameraMode = 'broadcast' | 'manual' | 'follow';
export type CarrierPose = { p: readonly number[]; yaw: number };
/** A body standing in a carrier's basket (within its footprint, at its floor) rides it. */
export function ridingCarrier(p: readonly number[], carriers: readonly CarrierPose[]): CarrierPose | null {
  const { length, width, height } = BALLOON.basket, reach = Math.hypot(length, width) / 2 + .15;
  for (const c of carriers) if (Math.hypot(p[0] - c.p[0], p[2] - c.p[2]) <= reach && p[1] > c.p[1] - .4 && p[1] < c.p[1] + height) return c;
  return null;
}
/** The water at a place: how high it stands and the ground under it (m); null where there is none or the page cannot say. */
export type WaterAt = (x: number, z: number) => { level: number; ground: number } | null;
/** The deepest water a body wades in (m), as the world has it; and how far over the water's face its feet may be while it swims. */
const WADES = .3, AFLOAT = .05;
/** A body in water too deep to wade: no higher than the water's face. One on a bridge or a pier is over it, and one that sits
 *  has something under it (a boat). (A hovering body is over water, never in it: asked of no floater.) */
export function inDeepWater(p: readonly number[], activity: string | undefined, water: WaterAt | undefined): boolean {
  if (!water || /sit|ride/.test(activity ?? '')) return false;
  const w = water(p[0], p[2]);
  return !!w && w.level - w.ground > WADES && p[1] <= w.level + AFLOAT;
}
/** Whom Broadcast films: a Soul's body. One that is nobody's is part of the scene: takes.ts calls it `empty`, or (#11099: a
 *  Soul's kind of body with no Soul) it is not on the page's list of Souls, once there is one. */
type Souls = ReadonlyMap<string, boolean> | null;
const LISTED = 3;
const isSoul = (e: Entity | undefined, id: string, souls: Souls): boolean => e?.kind === 'human' && !e.human?.empty && (!souls?.size || souls.has(id));
/** The frame without the bodies that are nobody's: one that stands beside a Soul is no company of it, so the planner and
 *  the director's stories never count, group or film it. (The planner is told where it stands: `PlanFrame.nearby`.) */
function withSouls(frame: Record<string, SampledEntity>, records: Record<string, Entity>, souls: Souls): Record<string, SampledEntity> {
  let out = frame;
  for (const id in frame) if (records[id]?.human?.empty || records[id]?.kind === 'human' && !isSoul(records[id], id, souls)) { if (out === frame) out = { ...frame }; delete out[id]; }
  return out;
}
/** #10946: the frame with these bodies only: a scene the viewer stays on is all the planner knows, so it films no other group. */
const only = (frame: Record<string, SampledEntity>, ids: readonly string[]) => Object.fromEntries(ids.flatMap(id => frame[id] ? [[id, frame[id]]] : [])) as Record<string, SampledEntity>;
/** A drawn body as the director judges it: what it is doing, whether it rides, whether it is in deep water. */
export function directed(id: string, e: SampledEntity, record: Entity | undefined, carriers: readonly CarrierPose[], water: WaterAt | undefined): DirectorBody {
  const floats = record?.body?.family === 'floater';
  // (one who sits in a boat and reads, eats or waves has that activity: the seat is its base. A swimmer has none under it)
  const seated = e.state?.baseActivity === 'sit' && !/swim|tread/.test(e.activity ?? '');
  return { id, p: e.p, activity: e.activity, riding: !floats && !!ridingCarrier(e.p, carriers), inWater: !floats && !seated && inDeepWater(e.p, e.activity, water) };
}
/** V1 (3.2 walk): a rider's shot. A ridden carrier gets its own side-on shot: the eye a little above the
 * basket floor (under the envelope mouth), RIDER_DISTANCE out, looking at the basket and lower envelope. It holds for
 * any carrier (Eden 2026's native ride and god balloons alike) because it uses only the carrier's pose. */
export const RIDER_EYE_MAX = 4, RIDER_EYE = 3.6, RIDER_DISTANCE = 14, RIDER_AIM = 3;
export function riderPose(c: CarrierPose, azimuth: number, near = 1): CameraPose {
  const [x, y, z] = c.p;
  return { position: [x + Math.cos(azimuth) * RIDER_DISTANCE * near, y + RIDER_EYE, z + Math.sin(azimuth) * RIDER_DISTANCE * near], target: [x, y + RIDER_AIM, z], fov: 45 };
}
/** The side of the basket: perpendicular to the carrier's heading, then the other side, then the diagonals and ends. */
export const riderAzimuths = (yaw: number) => [.5, -.5, .25, -.25, .75, -.75, 0, 1].map(k => yaw + k * Math.PI);
/** #6977: the side a ride shot opens on. Each time the ride is shown again it starts from the next side of
 *  `riderAzimuths` after the one it last opened on (`from`), so coming back to a ride is not the same shot again; the
 *  first clear side from there. `next` is where the following entry starts. */
export function rideEntry(yaw: number, from: number, clear: (azimuth: number) => boolean): { azimuth: number; next: number } {
  const sides = riderAzimuths(yaw), n = sides.length;
  for (let k = 0; k < n; k++) { const i = (from + k) % n; if (clear(sides[i])) return { azimuth: sides[i], next: (i + 1) % n }; }
  return { azimuth: sides[from % n], next: (from + 1) % n };
}
/** The ride shot drifts slowly round the basket (radians per second) so a long ride is not a still. */
const RIDER_DRIFT = .03;
/** #5366: a choice nothing has filmed for this long (the planner's part not loaded, or it answers null) is rejected. */
export const STAGE_WAIT = 3;
/** #6577: how long a move round a story may be planned (the view on screen held meanwhile) before it is refused (s). */
export const ROUND_WAIT = 1;
/** #5366: how long the planner's part waits before its one more try to load. */
const STAGE_RETRY_MS = 5000;
/** The planner's part (camera/broadcast-page.ts, its own lazy chunk); a test hands its own. */
export type StageLoader = { views?: () => Promise<ViewsModule>; first?: () => Promise<{ Opener: new () => Opener }>; load?: () => Promise<{ BroadcastStage: new (seed: number, sequences?: Sequences) => BroadcastStage;
  /** #6509: the sequences only (not `?shots=timetable`). */
  sequences?: (seed: number) => Promise<Sequences> }>; /** #10945. */ director?: () => Promise<Pick<typeof import('./camera/directors/newsroom.ts'), 'Newsroom'>>; retryMs?: number;
  /** #10665: ms a frame may look for the found views (Infinity: they are found in the frame that asks). */
  lookMs?: number };

/** VF1: Broadcast's opening and "nothing is happening" views: authored establishing views of Eden's town
 * (water-dominated views such as the lake and pier are left out). The first is the opening shot. */
const EDEN_LANDMARKS: readonly Landmark[] = (['commons', 'homes', 'market', 'bandstand', 'library', 'courtyard', 'farm', 'amphitheatre', 'domequarter', 'rooftops', 'kiosks', 'teahouse'] as const)
  .map(id => ({ id, label: WORLD_PLACE_VIEWS[id].label, p: WORLD_PLACE_VIEWS[id].p, target: WORLD_PLACE_VIEWS[id].target }));
/** VF5: the idle tour's views: Eden's town places (not the interior previews) and every Regions district. */
const TOUR_VIEWS: readonly TourView[] = [
  ...Object.entries(WORLD_PLACE_VIEWS).filter(([id]) => !['libraryroom', 'homecourtyard', 'roofseating', 'presentation', 'classroom'].includes(id)).map(([id, v]) => ({ id, label: v.label, p: v.p, target: v.target })),
  ...Object.entries(REGION_PLACE_VIEWS).map(([id, v]) => ({ id, label: v.label, p: v.p, target: v.target })),
];
/** 0.135: the scene a world drawn from its stream gives the director when it has no old scene (every world made on the new
 *  engine): the open ground's rectangle at ground level, with no solids of its own. What blocks or hides a shot there is
 *  the drawn scenery (the terrain, buildings and things the entity layer draws: WorldRenderedVisibility). The same
 *  object for the same rectangle, so the director sees one scene, not a new one each frame. */
let openGround: { key: string; scene: SpatialScene } | null = null;
export function openGroundScene(extent: readonly [number, number, number, number] | null): SpatialScene | null {
  if (!extent || !(extent[0] < extent[2] && extent[1] < extent[3])) return null;
  const key = extent.join(',');
  if (openGround?.key !== key) openGround = { key, scene: { bounds: [extent[0], extent[1], extent[2], extent[3]], levels: [{ id: 0, y: 0, label: 'ground' }], surfaces: [], obstacles: [], links: [] } };
  return openGround.scene;
}
/** DIRECTOR2: what took the director off its rhythm (resets, rejections, the planner's part failing), for the cut
 *  logger; last 50. */
const broadcastLog = (ev: string, key: string) => { const l = ((globalThis as unknown as { __soulsBroadcastLog?: { t: number; ev: string; key: string }[] }).__soulsBroadcastLog ??= []); l.push({ t: Date.now() / 1000, ev, key }); if (l.length > 50) l.shift(); };
const projector = new THREE.PerspectiveCamera(), projected = new THREE.Vector3();
/** How much of the frame height a standing body at `p` fills from `pose` (0 when behind or outside the frame). */
/** #7924: whether a point is inside the frame of `pose` (in front of the lens, within its edges). */
export function inFrame(pose: CameraPose, aspect: number, p: readonly number[]): boolean {
  projector.fov = pose.fov; projector.aspect = aspect; projector.near = .1; projector.far = 2000; projector.updateProjectionMatrix();
  projector.position.fromArray(pose.position as number[]); projector.lookAt(pose.target[0], pose.target[1], pose.target[2]); projector.updateMatrixWorld();
  const q = projected.set(p[0], p[1], p[2]).project(projector);
  return q.z < 1 && Math.abs(q.x) <= 1 && Math.abs(q.y) <= 1;
}
/** #7964: the share of the frame's height a body standing at `p`, `height` tall, spans from `pose` when some of it (feet,
 *  middle or head) is inside the frame; 0 when none is, or it is behind the lens. */
export function spanInFrame(pose: CameraPose, aspect: number, p: readonly number[], height: number): number {
  projector.fov = pose.fov; projector.aspect = aspect; projector.near = .1; projector.far = 2000; projector.updateProjectionMatrix();
  projector.position.fromArray(pose.position as number[]); projector.lookAt(pose.target[0], pose.target[1], pose.target[2]); projector.updateMatrixWorld();
  const at = [0, .5, 1].map(k => projected.set(p[0], p[1] + height * k, p[2]).project(projector).clone());
  if (at[0].z > 1 || at[2].z > 1 || !at.some(q => Math.abs(q.x) <= 1 && Math.abs(q.y) <= 1)) return 0;
  return Math.abs(at[2].y - at[0].y) / 2;
}
/** #7924: `?empty=keep`: the shot with nothing to see is measured, not left (a capture's before arm); `?empty=off`: not
 *  measured at all (the check's cost, against the page without it). */
const emptyMode = () => typeof location === 'undefined' ? 'on' : new URLSearchParams(location.search).get('empty') ?? 'on';
/** #7926: how much of the frame's height a standing body at `p` spans from `pose`, cropped or not (0 behind the lens). */
export function heightShare(pose: CameraPose, aspect: number, p: readonly number[], height: number): number {
  projector.fov = pose.fov; projector.aspect = aspect; projector.near = .1; projector.far = 2000; projector.updateProjectionMatrix();
  projector.position.fromArray(pose.position as number[]); projector.lookAt(pose.target[0], pose.target[1], pose.target[2]); projector.updateMatrixWorld();
  const feet = projected.set(p[0], p[1], p[2]).project(projector).clone(), head = projected.set(p[0], p[1] + height, p[2]).project(projector);
  return feet.z > 1 || head.z > 1 ? 0 : Math.abs(head.y - feet.y) / 2;
}
export function subjectFraction(pose: CameraPose, aspect: number, p: readonly number[], height: number): number {
  projector.fov = pose.fov; projector.aspect = aspect; projector.near = .1; projector.far = 2000; projector.updateProjectionMatrix();
  projector.position.fromArray(pose.position as number[]); projector.lookAt(pose.target[0], pose.target[1], pose.target[2]); projector.updateMatrixWorld();
  const feet = projected.set(p[0], p[1], p[2]).project(projector).clone(), head = projected.set(p[0], p[1] + height, p[2]).project(projector);
  if (feet.z > 1 || head.z > 1 || Math.abs(head.x) > 1 || Math.abs(feet.x) > 1 || Math.min(head.y, feet.y) > 1 || Math.max(head.y, feet.y) < -1) return 0;
  return Math.abs(head.y - feet.y) / 2;
}

/** #6505: Broadcast's rundown, `window.__soulsRundown`: one record per framing, the last RUNDOWN_KEEP, always kept (a few
 *  numbers a shot) for the camera reel's yardstick (tools/camera-reel/score.mjs `scoreRundown`). Times are wall seconds
 *  (`Date.now() / 1000`); a record closes when the next opens, so records cover the time Broadcast films with no gap.
 *  `cut`: the record began with a cut. `souls`: the page's ids of the bodies the shot is of, its subject first (empty for
 *  a town view). `scale` is measured once, SCALE_AFTER s after the record opens (or when it closes, if sooner): `A` a
 *  town view or a camera AERIAL_ABOVE m or more over the subject, else by the subject's share of the frame height, `W`
 *  under 25%, `M` 25 to 60%, `C` above. `tier` and `why` (#6506) come from the choice when it has them (1: Souls
 *  together). `ask` (#6509): the scale the programme asked, beside the one measured. `beat` (#7010): the programme's
 *  step that asked the shot (`establish`, `whole`, `medium`, `close`, ...), so wides can be counted by rule. `mine` (#6508): the choice
 *  filmed has a Soul of the viewer's among its members (for the tests and the reel only; nothing about the viewer leaves
 *  the page). */
export type RundownScale = 'A' | 'W' | 'M' | 'C';
export type RundownRecord = { t0: number; t1: number; cut: boolean; key: string; tier: number | null; why: string; souls: string[]; things: string[];
  scale: RundownScale | null; ask?: RundownScale; beat?: string; move: string; mine?: boolean; eye0: number[]; look0: number[]; eye1: number[]; look1: number[] };
/** The framing on screen: which path filmed it (a change of path is a cut), its identity, and what the record keeps. */
export type Framing = { path: 'planner' | 'view' | 'ride' | 'track'; id: string; cut: boolean; key: string; why: string; souls: readonly string[]; move: string; tier?: number | null; mine?: boolean;
  /** #6509: the scale the programme asked (the planner's shots only). */
  ask?: RundownScale;
  /** #7010: the programme's step that asked the shot. */
  beat?: string;
  /** #6577: the scale it is recorded at, not measured (a move round a story: W, or A from AERIAL_ABOVE m up). */
  scale?: RundownScale };
export const RUNDOWN_KEEP = 400, SCALE_AFTER = 2, AERIAL_ABOVE = 25;
/** A shot's scale from its pose and its first subject (`subject` null: a town view, or a subject not in the frame data). */
export function shotScale(pose: CameraPose, aspect: number, subject: { p: readonly number[]; height: number } | null): RundownScale {
  if (!subject || pose.position[1] - subject.p[1] >= AERIAL_ABOVE) return 'A';
  const f = subjectFraction(pose, aspect, subject.p, subject.height);
  return f < .25 ? 'W' : f <= .6 ? 'M' : 'C';
}
const at2 = (v: readonly number[]) => v.map(x => Math.round(x * 100) / 100);
/** Keeps the rundown: a framing whose identity holds (and that the path does not cut) extends the open record; anything
 *  else closes it and opens the next. A ride framing cuts whenever it changes; the planner and the town views say
 *  whether they cut. */
export class Rundown {
  readonly list: RundownRecord[];
  constructor(list: RundownRecord[]) { this.list = list; }
  private open: { path: Framing['path']; id: string; pose: CameraPose; framing: Framing } | null = null;
  /** The framing of the open record (a held shot extends it). */
  get current(): Framing | null { return this.open ? { ...this.open.framing, cut: false } : null; }
  /** Extends or opens a record; the record it closed (#6507: the director's memory is filled from it), or null. */
  note(f: Framing, pose: CameraPose, now: number, scale: (pose: CameraPose, soul: string | null) => RundownScale): RundownRecord | null {
    const r = this.list.at(-1), o = this.open;
    if (r && o && o.id === f.id && o.path === f.path && !f.cut) {
      r.t1 = now; r.eye1 = at2(pose.position); r.look1 = at2(pose.target); o.pose = pose;
      if (r.scale === null && now - r.t0 >= SCALE_AFTER) r.scale = f.scale ?? scale(pose, r.souls[0] ?? null);
      return null;
    }
    if (r && o) { r.t1 = now; if (r.scale === null) r.scale = o.framing.scale ?? scale(o.pose, r.souls[0] ?? null); }
    const cut = !o || f.cut || o.path !== f.path || f.path === 'ride';
    this.list.push({ t0: now, t1: now, cut, key: f.key, tier: f.tier ?? null, why: f.why, souls: [...f.souls], things: [], scale: f.scale ?? null, ...(f.ask ? { ask: f.ask } : {}), ...(f.beat ? { beat: f.beat } : {}), move: f.move, ...(f.mine ? { mine: true } : {}),
      eye0: at2(pose.position), look0: at2(pose.target), eye1: at2(pose.position), look1: at2(pose.target) });
    if (this.list.length > RUNDOWN_KEEP) this.list.shift();
    this.open = { path: f.path, id: f.id, pose, framing: f };
    return r && o ? r : null;
  }
}
const rundownList = () => ((globalThis as unknown as { __soulsRundown?: RundownRecord[] }).__soulsRundown ??= []);
/** The camera's cost per frame is kept for this many frames; with `?camera-log=1` (the reel) a five-minute take whole. */
const costKeep = () => typeof location !== 'undefined' && new URLSearchParams(location.search).get('camera-log') === '1' ? 20_000 : 600;

const smooth = (x: number) => { const k = Math.max(0, Math.min(1, x)); return k * k * (3 - 2 * k); };
/** How far the look turns between two pictures (degrees). */
function turned(e: readonly number[], a: readonly number[], f: readonly number[], b: readonly number[]): number {
  const u = [0, 1, 2].map(i => a[i] - e[i]), v = [0, 1, 2].map(i => b[i] - f[i]);
  return Math.acos(Math.min(1, (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]) / (Math.hypot(...u) * Math.hypot(...v) || 1))) * 180 / Math.PI;
}

/** A presentation-only camera over the same public take frame the viewer draws.
 * Recorded activities nominate shots; selection/private intention never does.
 * WorldDirector chooses; the planner (camera/broadcast-page.ts) films Souls and scenes; rides and town views have their
 * own shots. Nothing else films. */
export class WorldBroadcast {
  /** `seed`: the director's, the planner's and the town tour's draws (#6515: a take that names Broadcast passes its range's first tick,
   *  so the same take gives the same cuts twice); a page's own Broadcast is seeded by its load time.
   *  #10665: with a seed the found views are found in the frame that asks, so no cut hangs on the machine's speed. */
  constructor(loader: StageLoader = {}, given?: number) {
    const seed = given ?? Date.now(); this.lookMs = loader.lookMs ?? (given === undefined ? LOOK_MS : Infinity);
    broadcastLog('mount', ''); void whenMarked('card-done').then(() => { this.cardAt = performance.now() / 1000; });
    this.rundown = new Rundown(rundownList());
    this.picker = new WorldDirector(seed, { cast: true, stories: this.storiesFirst });
    this.tracker = new Tracker(seed);
    this.tour = new WorldTour(TOUR_VIEWS, seed);  // #8653: it took the clock, so one seed still gave other town views each time
    // C21: the planner is its own lazy chunk; #5366: tried once more after STAGE_RETRY_MS, a second failure reported
    // once, and Broadcast goes on with views and rides
    this.firstModule = loader.first ?? (() => loadAlone(() => import('./camera/first-move.ts')));
    const load = loader.load ?? (() => loadAlone(() => import('./camera/broadcast-page.ts')));
    void retryImport('Broadcast camera', () => load().then(async m => new m.BroadcastStage(seed, sequencesOn() && m.sequences ? await m.sequences(seed) : undefined)), loader.retryMs ?? STAGE_RETRY_MS)
      .then(async s => { const m = staysDirector() && await retryImport('Broadcast director', loader.director ?? (() => loadAlone(() => import('./camera/directors/newsroom.ts'))), loader.retryMs ?? STAGE_RETRY_MS).catch(() => broadcastLog('director-failed', '')); // (then the one from before goes on)
        if (m) this.picker = new m.Newsroom(seed, () => s.follow.world, this.picker); this.stage = s; })
      .catch((e: unknown) => { broadcastLog('stage-failed', errorText(e)); console.warn(`Broadcast: the camera planner did not load (${errorText(e)}); showing views and rides only`); });
    // #6511: the found views (areas where Souls are, the world itself) are their own chunk; until it loads, the named views
    void (loader.views ?? (() => loadAlone(() => import('./camera/broadcast-views.ts'))))().then(m => { this.viewsModule = m; }).catch((e: unknown) => broadcastLog('views-failed', errorText(e)));
  }
  /** #11377: the page's one move from its overview to the first scene (camera/first-move.ts, a chunk of its own, asked for when there is an
   *  overview); the scene's picture while another is on screen; whom it can't go to: asleep, afloat, aboard or in a room. */
  private opener: Opener | null = null; private asked = false; private readonly firstModule: NonNullable<StageLoader['first']>; private behind: CameraPose | null = null;
  private setOff(shot: Shot, frame: Record<string, SampledEntity>, now: number, roots: readonly THREE.Object3D[]): Shot {
    const o = this.overview, over = this.over; this.behind = null; this.unseen = false; if (o?.view.id === FIRST) return shot; // (a phone's: it goes nowhere)
    if (!o || !over) { if (this.opener) this.settled();
      // (the overview or the move gave way to a cut: this is its first picture, whatever the planner, which filmed on behind it, says)
      if (this.broke && shot?.pose && !shot.held) { this.broke = false; if (this.framing) this.framing = { ...(this.framing as Framing), cut: true }; if (shot.planned) return { ...shot, planned: { ...shot.planned, cut: true } }; }
      return shot; }
    this.unseen = true; const since = this.uncovered(now); if (since === null) return shot;
    this.blank = null;
    const filmed = !!shot && 'planned' in shot, film = this.framing as Framing | null;
    const r = this.opener?.step({ now, over: over.pose, since, still: lessMotion() || !!o.view.indoors, awaits: this.wait.size > 0, bodies: this.people.flatMap(id => frame[id] ? [frame[id].p] : []),
      scene: filmed && this.choice?.kind === 'subjects' && frame[this.choice.focus] ? { key: this.choice.key, pose: shot.pose } : null, alone: !this.stirs, rays: (anew, run) => { if (anew) this.rendered.prepare(roots);
        return this.rendered.drawn(() => run(this.stands({ clear: (p, r) => this.rendered.clear(p, r), open: (a, b) => this.rendered.reach(a, b) === Infinity }, filmed ? shot.pose.position : null))); } }) ?? (since !== null && now - since >= (!this.stirs ? ALONE_STANDS : this.wait.size && !this.choice ? FIGURE_WAIT : OVERVIEW_STANDS) ? { on: 'cut' as const, pose: over.pose, kept: false } : { on: 'over' as const, pose: over.pose });
    if (r.refuse) this.chosen = true;
    if (r.refuse) { this.picker.reject(r.refuse, now, true); this.choice = null; this.lastPick = -Infinity; }
    (globalThis as unknown as { __soulsFirstMove?: unknown }).__soulsFirstMove = { on: r.on, why: this.opener?.why ?? '', since, t: this.opener?.move?.t ?? 0, m: this.opener?.move?.m ?? null, met: this.opener?.move?.met ?? null, rounds: this.opener?.move?.rounds.length ?? 0 };
    const f = r.on === 'move' && this.choice?.kind === 'subjects' ? frame[this.choice.focus]?.p : null, e = r.pose.position;
    this.unseen = r.on !== 'scene' && r.on !== 'cut' && !(f && 1.7 / (2 * Math.hypot(e[0] - f[0], e[1] - f[1] - 1, e[2] - f[2]) * Math.tan(r.pose.fov * Math.PI / 360)) >= KNOWN);
    this.leaving = r.on === 'move'; if (this.stage) this.stage.arriving = this.leaving ? 'going' : 'choosing';
    if (r.on === 'scene' || r.on === 'cut') {
      broadcastLog('first-move', `${r.on} ${this.opener?.why ?? ''}`); this.overview = null; this.settled(); this.picker.arrived(now); this.cutClock = now;
      if (r.on === 'scene') { // (where something goes on, or Souls are together, the picture it came to stands for a good while)
        const c = this.choice; if (c?.kind === 'subjects' && (c.members.length > 1 || activityScore(frame[c.focus]?.activity).score >= 2.5)) this.stays = now + STAYS;
        if (this.stage) this.stage.stays = this.stays; return shot;
      }
      this.broke = true; this.stage?.leave(); if (!r.kept) { this.picker.reset(); this.openingShown(); this.owed = now + FIGURE_WAIT; this.choice = null; this.lastPick = -Infinity; this.refused = null; }
    }
    // (the scene goes on behind the picture on screen; the planner is given its own view of it, never this one)
    this.behind = filmed ? shot.pose : over.pose;
    this.framing = r.on === 'move' && film ? { ...film, id: 'first-move', cut: false, move: 'travel', scale: 'A' } : { ...over.framing, path: filmed ? 'planner' : 'view' };
    return { pose: r.pose as CameraPose, shot: r.on === 'move' ? 'first-move' : over.shot, asShown: true as const, ...(filmed && shot.planned ? { planned: { ...shot.planned, cut: false } } : {}) };
  }
  /** What is drawn and what the world says stands there: the page draws small things only from near, the world's map has them from the
   *  start. In the last metres before `to` only what is drawn counts: a table under a lamp is one block on the map. */
  private stands(drawn: Drawn, to: readonly number[] | null): Drawn {
    const map = (this.stage?.follow as { world?: { space?: { map?: { sight?(ax: number, ay: number, az: number, bx: number, by: number, bz: number): number } } } } | undefined)?.world?.space?.map; if (!map?.sight) return drawn;
    const near = (p: readonly number[]) => !!to && Math.hypot(p[0] - to[0], p[1] - to[1], p[2] - to[2]) < 5;
    return { clear: drawn.clear, open: (a, b) => (near(b) || map.sight!(a[0], a[1], a[2], b[0], b[1], b[2]) === 0) && drawn.open(a, b) };
  }
  /** The overview's picture of this frame. */
  private over: { pose: CameraPose; shot: string; asShown: true; framing: Framing } | null = null;
  /** Since when the whole world is on screen: built, and the page's card really gone (null: not yet). The move's code comes meanwhile. */
  private uncovered(now: number): number | null {
    if (!this.asked) { this.asked = true; void this.firstModule().then(m => { this.opener = new m.Opener(); }).catch((e: unknown) => broadcastLog('first-move-failed', errorText(e))); }
    if (this.seen === null && this.built !== null && typeof this.overview?.since === 'number' && (this.cardAt < Infinity || cardGone(CARD_AT_MOST))) {
      // (the card is marked as done when its light begins to go: that light is over the world for seconds more)
      this.ready ??= now; if (now - this.ready < LIGHT_AT_MOST && covered()) this.lit = now; else this.seen = Math.max(this.overview.since, this.built, this.lit, Math.min(now, this.cardAt));
    }
    return this.seen;
  }
  private seen: number | null = null; private lit = -Infinity; private ready: number | null = null;
  /** #10946: the viewer presses a channel while the overview or the move is on: that is over for good, and what comes is cut to. */
  private interrupted(now: number) {
    this.stays = -Infinity; if (this.stage) this.stage.stays = -Infinity;
    if (!this.overview && !this.heart) return;
    if (this.overview?.view.id !== FIRST) { this.opened = this.broke = true; this.settled(); this.unseen = false; this.stage?.leave(); this.openingShown(); this.overviewAt = now; }
    this.overview = null; if (this.heart) this.opening = null;
  }
  private settled() { this.opener = null; this.leaving = false; if (this.stage) this.stage.arriving = false; }
  private leaving = false; private stays = -Infinity; private chosen = false; private travels: ReadonlySet<string> = new Set();
  /** The Soul it is about can't be recognised yet: smaller than KNOWN of the picture's height, from the overview or on the way. */
  private unseen = false; private broke = false;
  /** Whether anybody there is awake. */
  private stirs = false;
  /** Whom the first move can't go to. */
  private unfit(b: DirectorBody, asleep: ReadonlySet<string> | undefined): boolean {
    const map = (this.stage?.follow as { world?: { space?: { map?: { roomAt?(x: number, y: number, z: number): number } } } } | undefined)?.world?.space?.map;
    return !!asleep?.has(b.id) || !!b.riding || !!b.inWater || /sleeping|swimming/.test(activityScore(b.activity).label) || !!map?.roomAt?.(b.p[0], b.p[1] + 1, b.p[2]);
  }
  /** Where each was half a second ago or more, and whether it was on its way somewhere. Whoever walks is gone when the camera comes, or behind
   *  something: gone to only where nobody stays. */
  private readonly went = new Map<string, { p: readonly number[]; at: number; walks: boolean }>();
  private walks(b: DirectorBody, now: number): boolean {
    const w = this.went.get(b.id), dt = w ? now - w.at : 0; if (w && dt >= 0 && dt < .5) return w.walks;
    const walks = !!w && Math.hypot(b.p[0] - w.p[0], b.p[2] - w.p[2]) > .7 * dt; this.went.set(b.id, { p: [...b.p], at: now, walks }); return walks;
  }
  /** #6511: the found views' module once loaded; what was drawn at the last pick (its Souls, scene, roots and clock); and
   *  the found views made from it (remade once a second), with the tour that films them where nothing is named. */
  private viewsModule: ViewsModule | null = null;
  private drawn: { bodies: { p: readonly number[] }[]; scene: SpatialScene; roots: readonly THREE.Object3D[]; now: number } | null = null;
  private found: { at: number; base: string; merged: Views | null } | null = null;
  private foundTour: WorldTour | null = null;
  private readonly lookMs: number;
  /** No picture was drawn for a while (the page was hidden): the views found before are of another scene, and the next search goes in one go. */
  private back = false;
  /** #10665: the found views being looked for: when it began and last went on, what it began from, the views to check (null: not listed yet), how
   *  many of them are done with, which passed, and whether the scene was listed for the checks. */
  private search: { at: number; last: number; base: string; bodies: { p: readonly number[] }[]; changes: number; all: readonly FoundView[] | null; done: number; step: number; ok: FoundView[]; ready?: boolean } | null = null;
  /** #6511: a bridge films its one view (the tour would draw its own two times in three). */
  /** #6511: a tour of each view the director chose, kept, so a view shown again opens on another move (the tour never
   *  makes the same move type twice running) from a side drawn again; remade, between shots only, when the view has
   *  moved VIEW_MOVED metres (an aerial follows its Souls). */
  private viewTours = new Map<string, { at: readonly number[]; tour: WorldTour }>();
  /** (the `since` of the view choice on screen: its tour is kept through the shot) */
  private viewOn: number | null = null;
  /** C21: Broadcast's planner once its chunk has loaded; and the Soul it films this frame. */
  stage: BroadcastStage | null = null;
  staged: string | null = null;
  /** #6505: the rundown, and the framing this frame's shot is (set where `direct` returns a shot). */
  private rundown: Rundown;
  framing: Framing | null = null;
  private readonly costKeep = costKeep();
  /** #6506: `?director=stories` (off by default): the director's stories and its tier-1 floor. */
  private readonly storiesFirst = storiesFirst();
  /** #5765: the bodies speaking at the last pick (the stage pushes in on a Soul who starts). */
  speaking: ReadonlyMap<string, number> = new Map();
  /** #6508: the bodies of the viewer's own Souls drawn at the last pick (empty: the plain programme). */
  mine: ReadonlySet<string> = new Set();
  /** The drawn scenery, for the ride shot's and the town views' checks. */
  rendered=new WorldRenderedVisibility();
  /** #6577: the group tracker, for the establish beat that is a move round a story; the beat it films (and since when,
   *  whether its move has shown), and when the drawn scenery was last gathered for it (10 Hz). */
  tracker: Tracker;
  round: { key: string; since: number; begun: boolean } | null = null;
  private trackPrepared = -Infinity;
  private lastTick = -Infinity;
  picker: Director;
  /** #10945: the calm hold of a staying director's picture (scene-hold.ts): the choice held; whose framing it last saw, and
   *  whether the picture was its own. */
  private readonly hold = new SceneHold(); private holdOn = ['', '']; private holdPrepared = -Infinity; private steadied = false; private steady: Steady | null = null;
  /** The picture shown last while a director stays, how far the aim turned to it (degrees), and what is left of a jump. */
  private aim: { eye: [number, number, number]; target: [number, number, number]; turn: number; off: { by: [number, number, number]; at: number } | null; now: number; /** How fast the camera goes (m/s). */ v: [number, number, number] } | null = null;
  /** #11216: the lens belongs to the shot, also while a picture is held: the one on screen, the planner's, how large the
   *  shot's first Soul was when it began, and since when it has been far too large or small. */
  private lens: { fov: number; asked: number; fills: number; badAt: number | null } | null = null; private lensView: HeldView | null = null; private spaced = false;
  /** Whether one head was seen from the place held, and from the planner's, when last looked. */
  private looks: { of: string; at: number; from: readonly number[]; seen: boolean }[] = [];
  private tour: WorldTour;
  choice: DirectorChoice | null = null;
  lastPick = -Infinity;
  /** #11099: the page's list of Souls by their bodies and whether each sleeps (`sleep`), read four times a second. One stays on it
   *  LISTED s longer: the picture runs behind the list when a Soul leaves, or puts on another body. */
  private souls: Souls = null; private soulsAt = -Infinity; private listed = new Map<string, number>();
  ride: { azimuth: number; checked: number; /** The choice it was begun for. */ key?: string;
    /** #10946: while the viewer stays on it: how near, since when this side, which side it is, and a slow move to the next. */
    near?: number; since?: number; badAt?: number; n?: number; cut?: boolean; move?: { from: RideSide; to: RideSide; began: number; lasts: number } | null } | null = null;
  /** #6977: where the next ride shot starts in `riderAzimuths` (rideEntry). */
  private rideSide = 0;
  /** C21: the planner's beat last frame, for the cut log. */
  lastBeat: { kind: string; lead: string; wide: boolean } | null = null;
  /** C21 fix round: the one cut clock, the wall second of the last cut on screen whatever made it (the planner's own,
   *  a switch between the planner and a ride or a view); the director, the programme and the planner's limiter all
   *  keep their spacing from it. And whether the last frame was the planner's (null before any), and the choice it
   *  showed. */
  cutClock = -Infinity;
  /** #10939: the shot on screen has been begun again (the director's `anew`). */
  private begunAnew = false;
  private wasPlanned: boolean | null = null;
  /** The epoch's seconds less Broadcast's clock, taken once: the rundown's records are stamped with their frame's time. */
  private epoch: number | null = null;
  private shownKey: string | null = null;
  /** The pose last put on screen, before the horizon lift (the planner starts from it) and as shown (a hold keeps it). */
  private shown: CameraPose | null = null;
  onScreen: CameraPose | null = null;
  /** #5366: since when nothing has filmed this choice (the planner not loaded, or answering null), wall seconds. */
  blank: { key: string; since: number } | null = null;
  /** #7069: the choice the stage (or STAGE_WAIT) refused: held on screen, not filmed again, until the director leaves it
   *  (at once when nothing was cut on screen for it, else MIN_CUT after that cut). */
  refused: string | null = null;
  /** #10946: the scenes as channels, and staying on one: a piece of its own (scenes-load.ts), null until it is there. */
  private stay: SceneStay | null = null;
  /** #7926: when the lead's share of the frame was last measured (wall seconds). */
  private sharedAt = -Infinity;
  /** #7924: how long the shot on screen has had nothing to see (broadcast-empty.ts). */
  private readonly empty = new EmptyWatch();
  emptyPrepared = -Infinity; private emptyRoots = 0;
  /** #7964: the Souls drawn this frame (their page ids), for whether any is in view. */
  people: readonly string[] = [];
  /** #7924: the page's frame times: the check runs only while it keeps time. */
  private readonly pace = new FramePace();
  /** #11376: the view the arrival camera shows (arrival-shot.ts: the phone's poster, LiveWorld's first frames), or null. The viewer
   *  sets it once a page; it is Broadcast's first shot (overviewShot), by day and by night, whoever is about. */
  opening: Overview['view'] | FirstTour | null = null;
  /** The overview it is to open on; not a phone's, whose tour only begins at the view on screen. */
  private get heart(): Overview['view'] | null { return this.opening && !('tour' in this.opening) ? this.opening : null; }
  private overview: Overview | null = null;
  /** Whether the page opens on an overview of its world (still to come, or on screen): nobody's figure is needed for its first picture. Not in
   *  a recording, nor where a phone only stands on its own first picture. It knows nothing of the other cameras: ask it in Broadcast only. */
  get opensOnOverview(): boolean { return !!(this.heart ?? (this.overview?.view.id === FIRST ? null : this.overview)) && !this.hints?.()?.past; }
  /** When it was last filmed, since when the rest of the world is built, and when the page's card went (wall seconds). */
  private overviewAt = -Infinity; private opened = false; private built: number | null = null; private cardAt = Infinity;
  /** Set by the viewer: Soul → entity (for who is speaking) and whether Eden's town views apply. */
  hints?: () => { soulEntity(soulId: string): string | null; eden: boolean; daylight?: number | null;
    /** R4-LIVE: a god world's own establishing views (its named buildings, plazas, landmarks); Eden's when `eden`. */
    views?: readonly TourView[];
    /** V1: where the world's ride carriers are this frame (basket floor centre and yaw): Eden's balloon, a god's balloons. */
    carriers?: readonly CarrierPose[];
    /** The world's water: who swims is told by it. Absent: only a body's activity tells. */
    water?: WaterAt;
    /** C21: the page's chunks, for the planner's forecast of where bodies are going. */
    chunks?: readonly ChunkLike[];
    /** #5365: the page plays the past: the planner films what is drawn, without the present's facts. */
    past?: boolean;
    /** #6508: the bodies of the viewer's own Souls in this world (none: the plain programme). */
    mine?: () => readonly string[];
    /** #10979: the Souls marked by a stand-in, their figures not drawn yet; and the page's first picture, while only the ground round it is built. */
    undrawn?: () => ReadonlySet<string>; first?: FirstPicture | null;
    /** #11099: every body a Soul plays, by entity, and whether the world itself calls that Soul asleep; null: not known (a
     *  past moment), and everybody counts as awake. */
    sleep?: () => ReadonlyMap<string, boolean> | null };
  /** #10979 (camera/broadcast-opening.ts): who waits for a figure; the first picture, since when it is on screen and since when the rest is built; whether its viewer still waits for a Soul. */
  private readonly waiting = new Waiting(); private wait: ReadonlySet<string> = new Set(); private owed = -Infinity; private want: readonly string[] = [];
  /** Whom Broadcast would show if their figures were there, best first, as of its last choice (4 a second): whose figure to fetch first. Empty when every figure is drawn. */
  get wanted(): readonly string[] { return this.want; }
  private godViews: { key: string; tour: WorldTour; views: readonly TourView[]; landmarks: readonly Landmark[] } | null = null;
  /** The establishing views of this world: Eden's town, a god world's own landmarks, or none. */
  private viewsOf(hints: ReturnType<NonNullable<WorldBroadcast['hints']>> | undefined): Views | null {
    if (!hints) return null;
    return this.withFound(hints, this.namedOf(hints));
  }
  /** The world's named views: Eden's town, a god world's own landmarks, or none. */
  private namedOf(hints: Hints): Views | null {
    if (hints.eden) return { tour: this.tour, views: TOUR_VIEWS, landmarks: EDEN_LANDMARKS };
    if (!hints.views?.length) return null;
    const key = JSON.stringify(hints.views.map(v => [v.id, v.p, v.target]));
    if (this.godViews?.key !== key) this.godViews = { key, tour: new WorldTour(hints.views), views: hints.views, landmarks: hints.views.map(v => ({ id: v.id, label: v.label, p: v.p, target: v.target })) };
    return this.godViews;
  }
  /** #6511 (camera/broadcast-views.ts): the named views and the found ones, an aerial over each cluster of Souls and,
   *  where nothing is named, the world itself; remade once a second from what was drawn, each found view checked
   *  against the drawn scene before it is offered (its first and last pose, as `tourShot` checks a move). The tour keeps
   *  its memory across a remake (WorldTour.setViews); a move running keeps the view it began with.
   *  #10665: they are looked for a few ms a frame (`look`); until they are found, those found before, or the named views
   *  alone, as until the module has loaded. */
  private withFound(hints: Hints, named: Views | null): Views | null {
    const d = this.drawn;
    if (!this.viewsModule || !d) return named;
    const base = named ? named.views.map(v => v.id).join('|') : '', kept = this.found?.base === base ? this.found : null;
    if (kept && d.now - kept.at < 1 && d.now >= kept.at) return kept.merged;
    if (this.search?.base !== base || d.now < this.search.at) this.search = { at: d.now, last: d.now, base, bodies: d.bodies.map(b => ({ p: [...b.p] })), changes: this.space?.stats?.changes ?? 0, all: null, done: 0, step: 0, ok: [] };
    // (nothing to show yet, no named view and none found: at once, or the camera would wait at its arrival picture)
    if (this.lookMs === Infinity || this.back || !named && !this.found) { this.back = false; this.look(hints, named, Infinity); }
    return this.found?.base === base ? this.found.merged : named;
  }
  /** The planner's map of open space, once it has one. */
  private get space() { return (this.stage?.follow as { world?: { space?: { map?: { tiles?: Map<number, MapTile> }; stats?: { changes: number } } } } | undefined)?.world?.space; }
  /** #10665: goes on with the search for up to `lookMs`: lists what is built and the views, then checks one view after the
   *  other against the scene as it is drawn now. The map of open space changed meanwhile: from the start again (for up to
   *  a second), so no view is offered into something just built. */
  private look(hints: Hints, named: Views | null, ms = this.lookMs) {
    const m = this.viewsModule, d = this.drawn, s = this.search;
    if (!m || !d || !s || s.base !== (named ? named.views.map(v => v.id).join('|') : '')) return;
    const until = performance.now() + ms, over = () => performance.now() >= until, client = this.space, changes = client?.stats?.changes ?? 0;
    if (d.now - s.last > 2) { this.search = null; return; }  // (Broadcast was off meanwhile: whoever asks next begins anew)
    s.last = d.now;
    if (s.changes !== changes && d.now - s.at < 1) { s.changes = changes; s.ready = false; s.all = null; s.done = s.step = 0; s.ok = []; }
    if (!s.all) {
      const built = m.builtOf(d.scene);
      // (where things are built: the drawn scene's obstacles, else the space map's; only a world with nothing named asks)
      if ((!named || m.astray(s.bodies)) && !built.things.length && client?.map?.tiles) { const things = m.builtFromMap(client.map.tiles.values(), until); if (!things) return; built.things = things; }
      if (!built.built && built.things.length) { const xs = built.things.map(t => t.p[0]), zs = built.things.map(t => t.p[2]); built.bounds = [Math.min(...xs) - 4, Math.min(...zs) - 4, Math.max(...xs) + 4, Math.max(...zs) + 4]; built.built = built.things.length; }
      const space = (this.stage?.follow as { space?: { backdrop?: Backdrop } } | undefined)?.space;
      s.all = m.viewsFor({ named: named?.views ?? [], bodies: s.bodies, bounds: built.bounds, built: built.built, things: built.things, daylight: hints.daylight ?? null,
        sun: d.roots.length ? m.sunOf(d.roots as unknown as Parameters<ViewsModule['sunOf']>[0]) : null, backdrop: space?.backdrop ? space.backdrop.bind(space) : null,
        lights: d.roots.length ? m.lightsOf(d.roots as unknown as Parameters<ViewsModule['lightsOf']>[0]) : [],
        ground: (x, z) => { const s = d.scene.surfaces.find(f => f.level === 0 && Math.abs(f.obb.c[0] - x) <= f.obb.half[0] + 1e-6 && Math.abs(f.obb.c[1] - z) <= f.obb.half[1] + 1e-6); return s ? s.y : null; } });
      if (over()) return;
    }
    const all = s.all, found = all.filter(v => v.kind !== 'named'), r = this.rendered;
    if (!d.roots.length) s.ok = found;
    else if (s.done < found.length) {
      // (once a search and after each change, not once a frame: it walks the whole scene)
      if (!s.ready) { r.prepare(d.roots); s.ready = true; }
      const ends = found.map(v => openingMove(v).at(1).position);
      if (ms < Infinity && !r.warm(found.slice(s.done).map((v, i) => ({ near: [v.p, ends[s.done + i]], eye: v.p, target: v.target })), .8, until)) return;
      // (one check at least, so it always gets on; the matrices are those `prepare` brought up to date, then those of the frame last drawn)
      r.drawn(() => { do { const v = found[s.done];
        const ok = s.step === 0 ? r.clear(v.p, .8) : s.step === 1 ? r.clear(ends[s.done], .8) : r.reach(v.p, v.target) >= Math.min(Math.hypot(v.p[0] - v.target[0], v.p[1] - v.target[1], v.p[2] - v.target[2]) * .6, 25);
        if (ok && ++s.step < 3) continue;
        if (ok) s.ok.push(v);
        s.done++; s.step = 0;
      } while (s.done < found.length && !over()); });
      if (s.done < found.length) return;
      // (changed after the first second: what has passed is looked at once more, in the frame that offers it)
      if (s.changes !== changes && s.ok.length) { r.prepare(d.roots); s.ok = r.drawn(() => s.ok.filter(v => { const end = openingMove(v).at(1).position; return r.clear(v.p, .8) && r.clear(end, .8) && r.reach(v.p, v.target) >= Math.min(Math.hypot(v.p[0] - v.target[0], v.p[1] - v.target[1], v.p[2] - v.target[2]) * .6, 25); })); }
    }
    this.search = null;
    const rank = new Map(all.map(v => [v.id, v.rank]));
    const landmarks: Landmark[] = [...(named?.landmarks ?? []).map(l => ({ ...l, rank: rank.get(l.id) ?? m.nightRank(l) })), ...s.ok.map(v => ({ id: v.id, label: v.label, p: v.p, target: v.target, rank: v.rank }))];
    const views = [...(named?.views ?? []), ...s.ok];
    const tour = named?.tour ?? (s.ok.length ? this.foundTour ??= new WorldTour(views) : null);
    tour?.setViews(views);
    this.found = { at: d.now, base: s.base, merged: tour && { tour, views, landmarks } };
  }

  /** Phone arrival: the opening view was on screen under the lifted card already; the first shot with Souls goes to them
   *  (WorldDirector.openingShown). */
  openingShown() { this.picker.openingShown = true; }

  /** #892: the body the current shot is about (its focus), or null for a landmark or no shot. */
  get subject(): string | null { return this.unseen ? null : this.staged ?? (this.choice?.kind === 'subjects' ? this.choice.focus : null); }

  reset() {
    broadcastLog('reset', this.choice?.key ?? '');
    this.settled(); this.seen = null; this.stays = -Infinity; this.asked = this.chosen = this.stirs = this.unseen = this.broke = false; this.went.clear(); this.behind = null; this.over = null;
    this.rendered.reset();
    this.lastTick = this.soulsAt = -Infinity; this.souls = null; this.listed.clear();
    this.first = this.cutFrom = this.stood = null; this.shownFirst = ''; this.holdPrepared = -Infinity;
    this.hold.reset(); this.holdOn = ['', '']; this.steadied = false; this.steady = null; this.looks = [];
    this.stage?.leave(); this.staged = null;
    this.picker.reset(); this.tour.reset(); this.godViews?.tour.reset(); this.foundTour?.reset(); this.viewTours.clear(); this.viewOn = null; this.found = null; this.search = null; this.choice = null; this.lastPick = -Infinity; this.ride = null; this.rideSide = 0; this.shown = this.onScreen = null; this.blank = null; this.refused = null;
    this.waiting.reset(); this.wait = new Set(); if (this.overview?.since !== null || this.overview?.view.id === FIRST) this.overview = null; this.owed = -Infinity; this.want = []; this.tracker.reset(); this.empty.reset(); this.emptyPrepared = -Infinity; this.round = null; this.trackPrepared = -Infinity;
    // (#10946: whether the line is shown now or not: in Follow it is not, and what was stayed on is over all the same)
    this.stay?.reset();
  }

  /** The shot for this frame, its aim lifted toward the horizon (C1, broadcast-horizon.ts). */
  sample(frame: Record<string, SampledEntity>, records: Record<string, Entity>, scene: SpatialScene | null,
    tick: number, dt: number, aspect: number, wallSeconds: number, movementDt: number,renderRoots:readonly THREE.Object3D[]=[] ) {
    const started = performance.now();
    this.staged = null; this.framing = null;
    if (this.leaving) { this.picker.arrived(wallSeconds); this.cutClock = wallSeconds; }
    let shot = this.setOff(this.direct(frame, records, scene, tick, dt, aspect, wallSeconds, movementDt, renderRoots), frame, wallSeconds, renderRoots), steady = false;
    // (`direct` sets the framing; read it back through its declared type, not the null it was cleared to above)
    const framing = this.framing as Framing | null;
    if (framing && this.mine.size && this.choice?.kind === 'subjects' && this.choice.members.some(id => this.mine.has(id))) this.framing = { ...framing, mine: true };
    const held = !!shot && 'held' in shot; if (!held) this.stood = null;
    // (#6577: a move round a story is the stage's beat, filmed by the tracker)
    if (!shot || !('planned' in shot) && !held && !('round' in shot)) this.stage?.leave();
    // (#10945: a director that stays, and the stage under it, reckon with the cuts on screen, not with those the hold keeps from it;
    //  #11377: nothing is held while its scene is filmed behind the overview, nor on the way there)
    const on = this.behind || shot && 'asShown' in shot ? this.steady = null : this.steadyOn(framing?.souls), hushed = !!on && framing?.path !== 'ride'; let jumped = false;
    if (this.stage && shot?.pose && !held) {
      // C21 fix round: one cut clock for every path (a hold is no cut; #7069: a view's own cut to its next move is one)
      const planned = 'planned' in shot, key = this.choice?.key ?? null;
      const cut = 'planned' in shot ? !!shot.planned?.cut : key !== this.shownKey || !!framing?.cut;
      if (this.wasPlanned !== null && (cut || planned !== this.wasPlanned)) { if (hushed) jumped = planned !== this.wasPlanned; else { this.cutClock = wallSeconds; this.picker.noteCut(wallSeconds); } }
      this.wasPlanned = planned; this.shownKey = key;
    }
    if (!held) this.shown = this.behind ?? shot?.pose ?? null;
    // (#10945: while a director that stays holds its choice, its shots last longer and change calmly; a ride's shot is one long one already)
    if (!on || framing?.path === 'ride') { if (this.steadied && this.framing && !held) this.framing = { ...this.framing, cut: true }; this.hold.reset(); this.steadied = false; this.lens = null; }
    else if (shot?.pose && !held && this.framing) { const calm = this.calmly(on, shot.pose, 'planned' in shot ? !!shot.planned?.cut : !!framing?.cut, 'planned' in shot, frame, aspect, wallSeconds, movementDt, renderRoots); if (calm) { shot = { ...shot, pose: calm } as typeof shot; steady = true; if (this.steadied && !this.hold.still) this.picker.noteMove?.(wallSeconds); } }
    // (#10946: while the viewer stays on a scene its shots last longer and change calmly; a ride's shot is one long one already)
    const calm = this.stay?.picture(shot?.pose && !held ? shot.pose : null, held, !!shot && 'planned' in shot, shot && 'planned' in shot ? !!shot.planned?.cut : !!framing?.cut, frame, aspect, wallSeconds, movementDt);
    if (calm) { shot = { ...shot, pose: calm } as typeof shot; steady = true; }
    // (after both: the cut that is on screen counts)
    if (hushed && !held && (jumped || this.framing?.cut)) { this.cutClock = wallSeconds; this.picker.noteCut(wallSeconds); }
    // (#6506 A5: a record is stamped with its frame's time, the clock its cuts are decided on, on the epoch's scale: stamped
    // when the frame's work was done, two cuts MIN_CUT apart read 5.99 s apart on the reel)
    this.epoch ??= Date.now() / 1000 - wallSeconds;
    const closed = shot?.pose && this.framing ? this.rundown.note(this.framing, shot.pose, wallSeconds + this.epoch, (pose, id) => {
      const e = id ? frame[id] : null;
      return shotScale(pose, aspect, e ? { p: e.p, height: e.activity === 'sit' ? 1.35 : 1.75 } : null);
    }) : null;
    // #6507: the director remembers each shot as the rundown closes it (on its own clock: wall seconds)
    if (closed) { const k = -this.epoch, p = closed.souls[0] ? frame[closed.souls[0]]?.p : undefined;
      this.picker.remember({ key: closed.key, souls: closed.souls, t0: closed.t0 + k, t1: closed.t1 + k, scale: closed.scale, move: closed.move,
        view: closed.key.startsWith('view:') ? closed.key.slice(5) : null, place: p ? placeOf(p) : null, tier: closed.tier, ...(closed.mine ? { mine: true } : {}) }); }
    // #2202: the camera's own cost per frame (ms), last 600 frames (#6505: 20,000 with ?camera-log=1, for the reel).
    const cost = ((globalThis as unknown as { __soulsBroadcastCost?: number[] }).__soulsBroadcastCost ??= []); cost.push(performance.now() - started); if (cost.length > this.costKeep) cost.shift();
    // (a planner pose is the planner's own composition, and a hold is the pose already shown: no lift)
    const out = shot?.pose && !('planned' in shot) && !held && !steady && !('asShown' in shot) ? { ...shot, pose: { ...shot.pose, target: liftHorizon(shot.pose.position, shot.pose.target) } } : shot;
    this.onScreen = out?.pose ?? null;
    // #7926: the share of the frame's height the shot's first Soul fills, twice a second (`__soulsBroadcastShare`, last 600)
    const lead = this.framing?.souls[0], e = lead ? frame[lead] : undefined;
    if (out?.pose && e && wallSeconds - this.sharedAt >= .5) { this.sharedAt = wallSeconds;
      const l = ((globalThis as unknown as { __soulsBroadcastShare?: { t: number; key: string; beat: string; aspect: number; share: number }[] }).__soulsBroadcastShare ??= []);
      l.push({ t: Date.now() / 1000, key: this.framing!.key, beat: this.framing!.beat ?? this.framing!.path, aspect: Math.round(aspect * 100) / 100, share: Math.round(heightShare(out.pose, aspect, e.p, e.activity === 'sit' ? 1.35 : 1.75) * 1000) / 1000 }); if (l.length > 600) l.shift(); }
    // (#7924: only while the page keeps time; its state in `__soulsBroadcastEmptyGate`)
    const paced = this.pace.frame(wallSeconds);
    (globalThis as unknown as { __soulsBroadcastEmptyGate?: unknown }).__soulsBroadcastEmptyGate = { paced, p95Ms: Math.round(this.pace.p95 * 1000) };
    // (#7964: a page that does not keep time still measures where the Souls are on the frame, with no ray: an empty wide
    // costs it nothing to leave)
    if (out?.pose && !this.behind && this.framing && emptyMode() !== 'off' && this.empty.due(wallSeconds)) {
      const t = performance.now(); this.watchEmpty(out.pose, this.framing, frame, aspect, wallSeconds, paced ? renderRoots : []);
      // (#7924: the check's own cost per frame it works on, ms, last 600)
      const c = ((globalThis as unknown as { __soulsBroadcastEmptyCost?: number[] }).__soulsBroadcastEmptyCost ??= []); c.push(performance.now() - t); if (c.length > 600) c.shift();
    }
    if (!paced) this.stay?.slowly(renderRoots, wallSeconds);
    return out;
  }
  /** #7924: the shot on screen measured on the drawn scene (broadcast-empty.ts); one with nothing to see for EMPTY.hold
   *  s is left at once: the director rejects its choice and draws the next, with no MIN_CUT hold on a blank frame. */
  private watchEmpty(pose: CameraPose, framing: Framing, frame: Record<string, SampledEntity>, aspect: number, now: number, roots: readonly THREE.Object3D[]) {
    // (#7964: with nobody in the world a view is all there is)
    if (!this.people.length) return;
    // (cost, #7924: the drawn meshes are gathered again at most once a second, on a frame of their own; a measure is
    // then one query (one bounds pass, its dear part) for its 15 rays and the lines to the lead's body and the Souls in
    // view, on the matrices of the frame last drawn, not a fresh walk of the whole scene. A shot of Souls asks only what
    // is near the lens: its rays end at EMPTY.near; a view's reach for a facade. With no roots (a page that does not keep
    // time) only where the Souls fall on the frame is measured.)
    const rays = roots.length > 0;
    if (rays && (now - this.emptyPrepared >= 1 || now < this.emptyPrepared || roots.length !== this.emptyRoots)) { this.rendered.prepare(roots); this.emptyPrepared = now; this.emptyRoots = roots.length; return; }
    const tall = (b: SampledEntity) => b.activity === 'sit' ? 1.35 : 1.75;
    const body = (x: string, b: SampledEntity, short = 0) => ({ [x]: { p: [b.p[0], b.p[1], b.p[2]] as [number, number, number], yaw: 0, points: bodyPoints(b.p, tall(b), pose.position, short) } });
    const sighted = (x: string, b: SampledEntity, short = 0) => this.rendered.seen(pose, [x], body(x, b, short)) >= EMPTY.clear;
    // (#7964: the Souls a viewer can make out on the frame, the largest first; the first few are looked for on the scene)
    const framed = this.people.flatMap(x => { const b = frame[x], s = b ? spanInFrame(pose, aspect, b.p, tall(b)) : 0; return b && s >= EMPTY.least ? [{ x, b, s }] : []; }).sort((a, b) => b.s - a.s);
    const id = framing.souls[0] ?? null, e = id ? frame[id] : undefined;
    const head = e ? [e.p[0], e.p[1] + tall(e) * .92, e.p[2]] as [number, number, number] : null;
    // (#7980: what stands between the lens and the subject is measured against the subject's own distance; a shot of
    // Souls casts its rays that far, no further than EMPTY.near short of it)
    const subject = e ? Math.hypot(e.p[0] - pose.position[0], e.p[1] + tall(e) * .6 - pose.position[1], e.p[2] - pose.position[2]) : Math.hypot(pose.target[0] - pose.position[0], pose.target[1] - pose.position[1], pose.target[2] - pose.position[2]);
    const far = framing.souls.length ? Math.max(EMPTY.near, EMPTY.short * subject) + .05 : EMPTY.wall + 1;
    // (#7991: the share of the frame's area covered, on the finer COVER_GRID, only once the depth grid meets a near, facing
    // solid in a shot of Souls: most frames meet none and cast no more rays)
    // (#11329: nor is what lies on the ground they stand on in the way)
    const filmed = framing.souls.filter(x => frame[x]), ground = filmed.length ? Math.min(...filmed.map(x => frame[x].p[1])) + EMPTY.foot : -Infinity;
    const planes: number[] = [];
    const [depths, lead, souls, cover, across, all] = !rays ? [[], null, framed.length > 0, 0, 0, true] as const : this.rendered.drawn(() => {
      this.stay?.look();
      const d = this.rendered.depths(pose, aspect, EMPTY_GRID, far, ground), c = framing.souls.length && acrossShare(d, subject) > 0 ? this.rendered.depths(pose, aspect, COVER_GRID, far, ground, planes) : [];
      return [d, !id ? null : !!e && !!head && inFrame(pose, aspect, head) && sighted(id, e), framed.slice(0, EMPTY.look).some(f => sighted(f.x, f.b)),
        coverShare(d, subject) > 0 ? coverShare(c, subject, COVER_AREA) : 0, acrossShare(c, subject, planes), filmed.every(x => x === id || sighted(x, frame[x], EMPTY.about))] as const;
    });
    const look = Math.hypot(pose.target[0] - pose.position[0], pose.target[1] - pose.position[1], pose.target[2] - pose.position[2]);
    const why: EmptyWhy | null = emptyWhy(depths, look, lead, souls, subject, cover, across);
    // #7980: a shot of the planner's covered near the lens: the planner is asked for another place for the same subject
    // at once (the shot is left below if it is still covered EMPTY.hold s on)
    if (why === 'cover' && framing.path === 'planner' && emptyMode() !== 'keep') this.stage?.screened?.([pose.position[0], pose.position[1], pose.position[2]]);
    // #11329: covered, or another Soul of the shot than its first hidden: the planner cuts away from it as from any bad
    // picture, where it finds a better one
    if (this.stage) this.stage.spoilt = framing.path === 'planner' && emptyMode() !== 'keep' && (why === 'cover' || !all);
    const log = ((globalThis as unknown as { __soulsBroadcastEmpty?: { t: number; key: string; why: string; cover: number }[] }).__soulsBroadcastEmpty ??= []);
    log.push({ t: Date.now() / 1000, key: framing.key, why: why ?? '', cover: Math.round(cover * 100) / 100 }); if (log.length > 4000) log.shift();
    if (!this.empty.update(now, framing.key, why) || emptyMode() === 'keep') return;
    const key = this.choice?.key;
    if (!key) return;
    // (#7964: a frame with no Soul in view was left: the next shots go to Souls, not to another view)
    // (#7991: a leave for the camera's place gives that place up for the subject for a while: chosen again, it is filmed
    // from elsewhere)
    if (why !== 'none' && framing.path === 'planner' && id) this.stage?.screen?.(id, [pose.position[0], pose.position[1], pose.position[2]], now + EMPTY.rest);
    if (this.stay?.staying && key === this.stay.staying.id) { broadcastLog('empty', `${key} ${why}`); this.stay.unseen(now); this.empty.reset(); return; }
    broadcastLog('empty', `${key} ${why}`); this.picker.reject(key, now, true); if (why === 'none') this.picker.restViews(now); this.lastPick = -Infinity; this.refused = key; this.stage?.leave(); this.empty.reset();
  }
  private direct(frame: Record<string, SampledEntity>, records: Record<string, Entity>, scene: SpatialScene | null,
    tick: number, dt: number, aspect: number, wallSeconds: number, movementDt: number,renderRoots:readonly THREE.Object3D[]=[] ) {
    if (!scene || !Number.isFinite(tick) || !Number.isFinite(dt) || dt <= 0) return null;
    // (nothing found yet, or a seek that drops it: there is nothing old to offer, and the search goes on in pieces)
    if (this.found && tick >= this.lastTick && this.drawn && wallSeconds - this.drawn.now > 2) this.back = true;
    if (tick < this.lastTick) this.reset(); // seek/epoch, never blend old and new scenes
    if (!(wallSeconds - this.soulsAt < .25)) {
      const told = this.hints?.()?.sleep?.() ?? null; this.soulsAt = wallSeconds; told?.forEach((_, id) => this.listed.set(id, wallSeconds));
      this.souls = told && new Map([...[...this.souls ?? []].filter(([id]) => wallSeconds - this.listed.get(id)! < LISTED), ...told]);
    }
    const people = Object.keys(frame).filter(id => isSoul(records[id], id, this.souls)).sort(); this.people = this.wait.size ? people.filter(id => !this.wait.has(id)) : people;
    const scenes = this.stay ??= scenesPiece() ? new (scenesPiece()!.SceneStay)(this, { activityScore, candidates, inFrame, maxHold: MAX_HOLD, fov: PLANNER_FOV }) : null; if (!people.length) scenes?.nobody(wallSeconds);
    // (#10946: a channel the viewer presses comes before the page's first picture, and #11377 before its move: once an opening, so automatic
    //  goes on from there; a phone that still builds its world has its first picture again)
    const asked = !!scenes && (scenes.turned || !!scenes.staying); if (asked) this.interrupted(wallSeconds);
    // (#11377: while it stands, the first scene is filmed behind it: `setOff`. Not while a phone still builds the world, nor under the card,
    //  where a second picture's programs would hold the first one up)
    const first = this.over = asked ? null : this.overviewShot(wallSeconds, tick, dt, people, frame, records); if (first && (this.overview?.view.id === FIRST || this.uncovered(wallSeconds) === null)) return first;
    if (first) this.shown ??= first.pose;
    this.drawn = { bodies: people.map(id => ({ p: frame[id].p })), scene, roots: renderRoots, now: wallSeconds };
    if (this.search) { const hints = this.hints?.(); if (hints) this.look(hints, this.namedOf(hints)); }
    if (!people.length) { this.want = []; this.stirs = false; // nobody here at all: the town tour (Eden), else nothing to direct
      const hints = this.hints?.(), v = this.viewsOf(hints);this.lastTick = tick;
      return v ? this.tourShot(wallSeconds, hints?.daylight ?? null, v.views.find(x => x.id === this.opening?.id) ?? null, renderRoots, v.tour) : null;
    }
    // VF1: WorldDirector decides what is worth watching and for how long (4x a second; cheap, no rays).
    if (wallSeconds - this.lastPick >= .25 || !this.choice || scenes?.turned) {
      this.lastPick = wallSeconds;
      // DIRECTOR2: speakingNow.since is on the performance.now() clock; the director's `now` is wall seconds.
      const hints = this.hints?.(), speaking = new Map<string, { thread: string; at: number }>(), perfNow = performance.now();
      if (hints) for (const [soulId, sp] of speakingNow) { const id = hints.soulEntity(soulId); if (id && frame[id]) speaking.set(id, { thread: sp.thread, at: wallSeconds - (perfNow - sp.since) / 1000 }); }
      const before = this.choice?.key;
      const carriers = hints?.carriers ?? [];
      // (#7010: the stage is told who speaks now, a line whose pop-up is still up; the last line of each Soul is kept for
      // good, so a close "held to the end of the line" was held its full 30 s on anyone who had ever spoken)
      if (this.stage) { const said = new Map<string, number>();
        if (hints) for (const [soulId, sp] of speakingNow) { const id = hints.soulEntity(soulId); if (id && frame[id] && speaksNow(sp, perfNow)) said.set(id, wallSeconds - (perfNow - sp.since) / 1000); }
        this.speaking = said; }
      // #10979: a Soul without its figure waits, while there is another or a place to film
      const landmarks = this.viewsOf(hints)?.landmarks ?? [], late = hints?.undrawn?.(), wait = this.waiting.now(people, late, landmarks.length > 0, wallSeconds), here = wait.size ? people.filter(id => !wait.has(id)) : people;
      const bodies = people.map(id => directed(id, frame[id], records[id], carriers, hints?.water));
      // #11377: behind the overview a scene is looked for that the camera can travel to
      const asleep = this.souls ? new Set(people.filter(id => this.souls!.get(id))) : undefined; // (#11099)
      if (this.overview && !this.leaving) { this.stirs = bodies.some(b => !asleep?.has(b.id) && awake(frame[b.id])); const fit = bodies.filter(b => !this.unfit(b, asleep)), stay = fit.filter(b => !this.walks(b, wallSeconds)); this.travels = new Set((stay.length ? stay : fit).map(b => b.id)); }
      const to = this.overview ? this.travels : null;
      this.want = late?.size ? wantedOf({ bodies, speaking, now: wallSeconds, landmarks }, late) : [];
      this.wait = wait; this.people = here; for (const id of wait) speaking.delete(id);
      // #6506: what Souls are doing together, from the world's published facts (none until the stage has loaded)
      const told = this.storiesFirst ? this.stage?.stories(withSouls(frame, records, this.souls), tick, dt, speaking, wallSeconds, !!hints?.past).filter(x => !x.members.some(id => wait.has(id))) ?? [] : [], stories = to ? told.filter(x => x.members.every(id => to.has(id))) : told;
      this.mine = new Set((hints?.mine?.() ?? []).filter(id => frame[id] && isSoul(records[id], id, this.souls) && !wait.has(id)));
      // #10979: whoever waited through the page's first picture waits for its Souls: the first of them who is awake and drawn is filmed at once, not after the view's hold
      // (#10946: the channels too are of those who can be filmed; of all of them, whomever the first move can go to)
      const film = wait.size ? bodies.filter(b => !wait.has(b.id)) : bodies;
      const stay = scenes?.wanted ? scenes.scenes({ bodies: film, speaking, now: wallSeconds, landmarks: [], stories: told }, frame, records, tick, dt, !!hints?.past) : null;
      const go = wallSeconds < this.owed && here.some(id => awake(frame[id]));
      const pick = (landmarks: readonly TourView[]) => this.picker.choose({ mine: this.mine, waited: this.waiting.waited, asleep, awakeUnseen: [...wait].some(id => !asleep?.has(id)), bodies: to ? film.filter(b => to.has(b.id)) : film, speaking, now: wallSeconds, landmarks, ...(to ? { behind: true } : {}), daylight: hints?.daylight ?? null, stories, us: tick * dt * 1e6, past: !!hints?.past, ...(stay ? { stay } : {}),
        ...(this.stage && this.choice?.kind === 'subjects' && this.stage.closedOn?.(this.choice.key) ? { closed: true } : {}) });
      if (to) for (const id of speaking.keys()) if (!to.has(id)) speaking.delete(id);
      // (it is chosen once more when the overview has stood a second and the world is known better, and then kept)
      const once = !!this.overview?.since && !this.chosen && wallSeconds - this.overview.since >= 1; if (once) { this.chosen = true; this.picker.reset(); }
      if (!stay && wallSeconds < this.stays && this.choice?.kind === 'subjects' && frame[this.choice.focus] && this.refused !== this.choice.key) { /* it stays */ } else if (to && !once && this.choice?.kind === 'subjects' && (this.leaving || to.has(this.choice.focus))) this.picker.arrived(wallSeconds); else this.choice = pick(to ? [] : landmarks);
      if (go) { this.owed = -Infinity; if (this.choice?.kind === 'landmark') { this.picker.reject(this.choice.key, wallSeconds, true); this.choice = pick([]) ?? pick(landmarks); } }
      if (this.choice?.key !== this.refused) this.refused = null;
      if (this.choice?.key !== before) { const cuts = ((globalThis as unknown as { __soulsBroadcastCuts?: { t: number; key: string; label: string }[] }).__soulsBroadcastCuts ??= []); cuts.push({ t: Date.now() / 1000, key: this.choice?.key ?? '', label: this.choice?.label ?? '' }); if (cuts.length > 400) cuts.shift(); }
    }
    const choice = this.choice;
    if (!choice) return null;
    if (this.shownFirst !== choice.key) this.shownFirst = '';
    if (choice.kind === 'landmark' && choice.key.startsWith('thing:')) { // #6510: a thing alone, from the page's camera for it
      this.lastTick = tick; this.opening = null; this.blank = null;
      const at = landmarkPose(choice.landmark, wallSeconds - choice.since);
      this.framing = { path: 'view', id: choice.key, cut: this.shownKey !== choice.key, key: choice.key, why: 'thing', tier: 4, souls: [], move: 'drift' };
      return { pose: { position: at.position, target: at.target, fov: at.fov } as CameraPose, shot: 'thing:' + choice.landmark.id };
    }
    if (choice.kind === 'landmark') { // nothing interesting: the cinematic town tour (now and then where the people are)
      this.lastTick = tick;
      const hints = this.hints?.();
      const v = this.viewsOf(hints);
      if (!v) { this.choice = null; return null; }
      const prefer = v.views.find(x => x.id === choice.landmark.id) ?? null;
      // #6511: a bridge, and with the director's stories on any view, films the director's view (the tour's moves of it),
      // not one the tour draws instead: the director keeps the views' rhythm and that none repeats in the quiet world
      if ((choice.bridge || this.storiesFirst) && prefer) {
        const kept = this.viewTours.get(prefer.id), on = this.viewOn === choice.since;
        const moved = !kept || Math.hypot(kept.at[0] - prefer.target[0], kept.at[2] - prefer.target[2]) > VIEW_MOVED;
        const t = kept && (on || !moved) ? kept.tour : new WorldTour([prefer], Math.floor(wallSeconds * 1000));
        if (kept?.tour !== t) this.viewTours.set(prefer.id, { at: prefer.target, tour: t });
        this.viewOn = choice.since;
        return this.tourShot(wallSeconds, hints?.daylight ?? null, prefer, renderRoots, t); }
      return this.tourShot(wallSeconds, hints?.daylight ?? null, prefer, renderRoots, v.tour);
    }
    // (#7069: a refused choice the director still holds, the cut on screen too recent to leave: the view on screen holds)
    if (this.refused === choice.key && this.onScreen) { this.lastTick = tick; this.framing = this.rundownHeld(); return { pose: this.onScreen, shot: `${choice.label}:refused`, held: true as const }; }
    // (#10946: what the viewer stays on, now)
    const on = () => scenes?.staying ?? null;
    const { focus } = choice, members = choice.members.filter(id => frame[id]);
    const ridden = frame[focus] && records[focus]?.body?.family !== 'floater' ? ridingCarrier(frame[focus].p, this.hints?.().carriers ?? []) : null;
    // (C21 fix round: while the planner films, a Soul getting on a ride is a switch to the ride shot, a cut: it waits
    // MIN_CUT after the last cut on screen, and the planner films the rider meanwhile)
    if (ridden && !(this.stage?.filming && !on() && wallSeconds - this.cutClock < MIN_CUT)) { this.lastTick = tick; this.opening = null; this.blank = null;
      this.framing = { path: 'ride', id: choice.key, cut: false, key: choice.key, why: 'ride', tier: choice.tier ?? null, souls: [focus], move: 'drift' };
      const was = this.ride, pose = this.riderShot(ridden, frame[focus].p, wallSeconds, movementDt, renderRoots);
      if (on() && this.ride) this.framing = { ...this.framing, id: `${choice.key}|ride|${this.ride.n ?? 0}`, cut: !!this.ride.cut };
      else if (this.ride?.cut || choice.stays && this.ride !== was) this.framing = { ...this.framing, cut: true };
      return { pose, shot: `${choice.label}:ride-side` }; }
    this.ride = null;
    // (#10946: a plain view gives way to the planner's own shot in its first moments; after that it is a whole shot)
    const plainly = () => { if (!scenes || wallSeconds >= (on()?.plain ?? -Infinity)) return null; const plain = scenes.plainShot(choice, frame, wallSeconds, renderRoots, aspect, dt); if (plain) this.lastTick = tick; return plain; };
    { const room = scenes?.roomShot(choice, frame, wallSeconds, renderRoots, aspect, dt); if (room) { this.lastTick = tick; return room; } }
    if (scenes?.plainly(wallSeconds)) { const plain = plainly(); if (plain) return plain; }
    if (this.stage) {
      // C21: the planner films the choice (camera/broadcast-page.ts); null holds the view on screen (below)
      const view = this.shown, p = frame[focus]?.p ?? [0, 0, 0];
      const eye: Vec3 = view ? [view.position[0], view.position[1], view.position[2]] : [p[0] + 12, p[1] + 6, p[2] + 12];
      const look: Vec3 = view ? [view.target[0], view.target[1], view.target[2]] : [p[0], p[1] + 1, p[2]];
      // (#10939: a shot that goes on from another framing is begun again on the stage as a return, which opens on one)
      // (#10946: and one stayed on that has stood its longest, with nothing new from the planner)
      if (scenes?.stoodLong(wallSeconds)) this.begunAnew = false;
      const anew = on() ? on()!.anew > -Infinity : !!this.picker.anew, told = anew ? { ...choice, returning: true as const } : choice.stays ? { ...choice, held: this.steady?.id === choice.key ? this.hold.age(wallSeconds) : 0 } : choice;
      if (anew && !this.begunAnew) this.stage.leave(); this.begunAnew = anew;
      if (this.over && !this.stage.arriving) this.stage.arriving = 'choosing'; // (#11377: from its first picture on, or that one sets a lens of its own)
      // (#10945: while the first picture of a new scene is looked at, before it is on screen, the stage goes on from that one)
      const next = choice.stays && !on() && this.onScreen && !this.stage.arriving && renderRoots.length > 0; if (this.first && (!next || this.first.key !== choice.key)) this.first = null;
      const seen = this.first?.out ?? null, begins = !this.stage.filming, from: Vec3 = seen ? [seen.eye[0], seen.eye[1], seen.eye[2]] : eye, to: Vec3 = seen ? [seen.look[0], seen.look[1], seen.look[2]] : look, lens = seen?.fov ?? view?.fov, cutAt = this.first ? this.first.at : this.cutFrom?.cut === this.cutClock ? this.cutFrom.at : this.cutClock;
      this.stage.held = this.steadied;
      const film = () => this.stage!.shot(told, { id: focus, entities: on() ? only(frame, choice.members) : withSouls(frame, records, this.souls), nearby: frame, chunks: this.hints?.().chunks ?? [], past: !!this.hints?.().past, tick, dt, step: movementDt, fov: PLANNER_FOV, shown: lens, aspect, roots: renderRoots }, from, to, wallSeconds, cutAt, kind => ROUTE[kind] === 'new', this.speaking, this.rundown.list.slice(-2), this.mine, choice.story?.key);
      let out = film();
      if (this.overview && out && out !== 'reject' && 'round' in out) { this.stage.refuse(); out = film(); }
      if (out && out !== 'reject' && 'round' in out) {
        // #6577: a move round the story; none clear: refused, and the stage gives its wide this frame
        const moving = this.roundShot(choice, out, frame, tick, wallSeconds, renderRoots);
        if (moving) return moving;
        this.stage.refuse(); this.round = null; this.tracker.reset();
        out = film();
      }
      if (next && out && out !== 'reject' && !('round' in out)) {
        const at = this.beforeCut(choice, out, begins, frame, aspect, wallSeconds, renderRoots);
        if (at === 'look') { this.lastTick = tick; this.framing = this.rundownHeld(); return { pose: this.onScreen!, shot: `${choice.label}:look`, held: true as const }; }
        if (at === 'reject') out = 'reject'; else if (at) out = { ...out, pose: { ...out.pose, cut: true } };
      }
      if (out === 'reject' && on()) { broadcastLog('reject', choice.key); scenes!.elsewhere(wallSeconds); }
      else if (out === 'reject') { broadcastLog('reject', choice.key); this.picker.reject(choice.key, wallSeconds); this.lastPick = -Infinity; this.refused = choice.key; }
      else if (out && !('round' in out)) {
        { const s = on(); if (s && wallSeconds < s.plain) { s.plain = -Infinity; s.settled = true; } }
        if (this.round) { this.round = null; this.tracker.reset(); }
        this.lastTick = tick; this.opening = null; this.blank = null; this.staged = out.lead;
        const b = out.beat, last = this.lastBeat;
        if (!last || last.lead !== b.lead || last.kind !== b.kind || last.wide !== b.wide) {
          const cuts = ((globalThis as unknown as { __soulsBroadcastCuts?: Record<string, unknown>[] }).__soulsBroadcastCuts ??= []);
          cuts.push({ t: Date.now() / 1000, key: choice.key, label: choice.label, beat: b.kind, lead: b.lead, wide: b.wide, why: b.why }); if (cuts.length > 400) cuts.shift();
        }
        // #6883: a fresh beat (a new framing of the Souls on screen, glided to) restarts the director's hold count: before,
        // only cuts did, so Souls together were cut away from at HOLD_LIMIT and, tier 1, came straight back (a return)
        if (b.fresh && b !== last) this.picker.noteFresh(wallSeconds);
        this.lastBeat = b;
        const q = out.pose;
        this.framing = { path: 'planner', id: `${choice.key}|${b.kind}|${b.lead}|${b.wide}${out.scale ? '|' + out.scale : ''}`, cut: !!q.cut, key: choice.key, why: choice.why ?? b.why, tier: choice.tier ?? null, ask: out.scale, ...(out.wide ? { scale: 'W' as const } : {}), beat: b.why,
          souls: out.souls.length ? out.souls : [out.lead],
          move: out.move ?? (q.shot === 'track' || q.shot === 'lead' || q.shot === 'trail' ? q.shot : 'still') };
        const made = { pose: { position: [q.eye[0], q.eye[1], q.eye[2]], target: [q.look[0], q.look[1], q.look[2]], fov: q.fov } as CameraPose, shot: `${choice.label}:${b.kind}:${q.shot}${out.move ? '+' + out.move : ''}`, planned: { shot: q.shot, reason: q.reason, high: q.high, cut: q.cut } as PlannedMark };
        // (#11109: several together outdoors: from the place that shows them best)
        return scenes && !on() ? scenes.groupShot(made, frame, wallSeconds, renderRoots, aspect, dt) : made;
      }
    }
    const plain = plainly(); if (plain) return plain;
    this.lastBeat = null; this.lastTick = tick;
    // #5366: nothing films this choice this frame (the planner not loaded yet, failed, or answering null): the view on
    // screen holds; with none, the opening town view. A choice nothing has filmed for STAGE_WAIT s is rejected, as a
    // planner rejection is, and the next is drawn.
    if (this.blank?.key !== choice.key) this.blank = { key: choice.key, since: wallSeconds };
    // (#10946: the line says another scene already: the old picture goes at once, for a plain view of the new one)
    else if (on()) { if (scenes!.waited(wallSeconds - this.blank.since, wallSeconds)) this.blank = null; }
    else if (wallSeconds - this.blank.since >= STAGE_WAIT) { broadcastLog('reject', choice.key); this.picker.reject(choice.key, wallSeconds); this.lastPick = -Infinity; this.blank = null; this.refused = choice.key; }
    if (this.onScreen) { this.framing = this.rundownHeld(); return { pose: this.onScreen, shot: `${choice.label}:hold`, held: true as const }; }
    const hints = this.hints?.(), v = this.viewsOf(hints);
    return v ? this.tourShot(wallSeconds, hints?.daylight ?? null, v.views.find(x => x.id === this.opening?.id) ?? null, renderRoots, v.tour) : null;
  }
  /** #10945: the scene whose first picture is looked at before it is cut to: since when, how many places were tried, that picture, when it was
   *  made, and how many of its Souls are seen in it. `shownFirst`: the last scene whose first picture has been on screen. `cutFrom`: the stage
   *  reckons a cut from when its picture was made, not from when it came on screen. */
  private first: { key: string; since: number; at: number; tries: number; out: StageShot['pose'] | null; n: number } | null = null;
  private shownFirst = ''; /** Since when the picture on screen has stood for such looks, whichever scenes they were at. */ private stood: number | null = null; private cutFrom: { cut: number; at: number } | null = null;
  /** #10945: the first picture of a scene its director stays with, before it is cut to: where something hides one of its Souls they are filmed from
   *  elsewhere; from nowhere free, and nothing going on there: 'reject'. A little of this in each picture (`BEFORE`), mostly all of it in the first; where
   *  it takes more, the picture on screen stands: 'look'. true: it is cut to now; false: there was nothing to look at (`begins`: the stage did not film the picture before). */
  private beforeCut(choice: DirectorChoice & { kind: 'subjects' }, out: StageShot, begins: boolean, frame: Record<string, SampledEntity>, aspect: number, now: number, roots: readonly THREE.Object3D[]): 'look' | 'reject' | boolean {
    if (this.shownFirst === choice.key) return false;
    const show = (cut: boolean) => { this.first = null; this.shownFirst = choice.key; return cut; };
    if (!this.first) { if (!out.pose.cut && !begins) return show(false); this.first = { key: choice.key, since: this.stood ??= now, at: now, tries: 0, out: null, n: 0 }; }
    const f = this.first; if (!f.out || out.pose.cut) { f.at = now; f.n = 0; } f.out = out.pose;
    const cut = () => { this.cutFrom = { cut: now, at: f.at }; return show(true); };
    if (now - f.since >= BEFORE.wait) return cut();
    // (the list of what is drawn has a picture of its own, and so has another place for the camera)
    if (this.gather(roots, now, BEFORE.old)) return 'look';
    const { eye, look, fov } = out.pose, pose = { position: [...eye], target: [...look], fov } as CameraPose, them = (out.souls.length ? out.souls : [out.lead]).filter(x => frame[x]), until = performance.now() + BEFORE.ms;
    const hidden = this.rendered.drawn(() => { do { const x = them[f.n]; if (!x) return false; const e = frame[x], tall = e.activity === 'sit' ? 1.35 : 1.75;
      // (for the first the same as leaves a shot, for the others too, `EMPTY.about`)
      if (inFrame(pose, aspect, [e.p[0], e.p[1] + tall * .92, e.p[2]]) && this.rendered.seen(pose, [x], { [x]: { p: [e.p[0], e.p[1], e.p[2]], yaw: 0, points: bodyPoints(e.p, tall, pose.position, f.n ? EMPTY.about : 0) } }) < EMPTY.clear) return true;
      f.n++; } while (performance.now() < until); return false; });
    if (!hidden) return f.n >= them.length ? cut() : 'look';
    const none = ++f.tries > BEFORE.tries; if (none && choice.phase !== 'idle') return cut();
    this.stage!.screen?.(choice.focus, eye, now + EMPTY.rest); this.stage!.leave(); f.out = null; if (none) this.first = null; return none ? 'reject' : 'look';
  }
  /** What is drawn is listed for the looks at it, unless that was done within `age` s, for whichever of them; true: it was done now. */
  private gather(roots: readonly THREE.Object3D[], now: number, age = 1): boolean {
    const at = Math.max(this.holdPrepared, this.emptyRoots === roots.length ? this.emptyPrepared : -Infinity);
    if (now - at < age && now >= at) return false;
    this.rendered.prepare(roots); this.holdPrepared = now; return true;
  }
  /** #6577: the establish beat as a move round the story, by the group tracker over the drawn scenery (gathered at 10 Hz,
   *  one evaluate a frame). While its first move is planned the view on screen holds, for at most ROUND_WAIT s; null: no
   *  clear move (refused), or the tracker cut away mid-beat (a second cut; held until MIN_CUT after the first). */
  private roundShot(choice: DirectorChoice & { kind: 'subjects' }, r: StageRound, frame: Record<string, SampledEntity>, tick: number, now: number, roots: readonly THREE.Object3D[]) {
    if (this.round?.key !== choice.key) { this.round = { key: choice.key, since: now, begun: false }; this.tracker.reset(); }
    const at = r.souls.flatMap(id => frame[id] ? [frame[id].p] : []);
    if (!at.length) return null;
    const centre = [0, 1, 2].map(i => at.reduce((a, p) => a + p[i], 0) / at.length), spread = Math.max(...at.map(p => Math.hypot(p[0] - centre[0], p[2] - centre[2])));
    if (now - this.trackPrepared >= .1 || now < this.trackPrepared) { this.rendered.prepare(roots); this.trackPrepared = now; }
    const moving = this.rendered.evaluate(() => this.tracker.pose(choice.key, centre, spread, now, { clear: p => this.rendered.clear(p, .8), reach: (a, b) => this.rendered.reach(a, b) }));
    if (moving === 'pending') {
      // (a move round that has begun and plans its next one, after the tracker's retry, holds its last frame until a cut
      // is allowed on Broadcast's one clock, as a move that stops mid-beat does: handed to the planner at once, it cut
      // 3.8 s after the round's own cut on the reel)
      if (this.round.begun) {
        if (this.onScreen && now - this.cutClock < MIN_CUT) { this.framing = this.rundownHeld(); return { pose: this.onScreen, shot: `${choice.label}:round-held`, held: true as const }; }
        return null;
      }
      if (now - this.round.since >= ROUND_WAIT || !this.onScreen) return null;
      this.framing = this.rundownHeld();
      return { pose: this.onScreen, shot: `${choice.label}:round-planning`, held: true as const };
    }
    if (!moving || (moving.cut && this.round.begun)) {
      // (a move that stops mid-beat holds its last frame until a cut is allowed on Broadcast's one clock)
      if (this.round.begun && this.onScreen && now - this.cutClock < MIN_CUT) { this.framing = this.rundownHeld(); return { pose: this.onScreen, shot: `${choice.label}:round-held`, held: true as const }; }
      return null;
    }
    if (!this.round.begun) { this.round.begun = true; this.stage?.begun(now); }
    this.lastTick = tick; this.opening = null; this.blank = null; this.staged = r.lead;
    const first = frame[r.souls[0]]?.p;
    this.framing = { path: 'track', id: `${choice.key}|round`, cut: moving.cut, key: choice.key, why: choice.why ?? r.round.why, tier: choice.tier ?? null, souls: r.souls, move: moving.type, ask: 'W', beat: r.round.why,
      scale: first && moving.pose.position[1] - first[1] >= AERIAL_ABOVE ? 'A' : 'W' };
    return { pose: moving.pose, shot: `${choice.label}:round-${moving.type}`, round: true as const };
  }
  /** #10945: a choice its director stays with (`stays`; none of automatic's own does) has its picture held. Until the stage
   *  films one of it (`souls`), the choice before it is on screen still. */
  private steadyOn(souls: readonly string[] = []): Steady | null {
    const c = this.choice; if (c?.kind !== 'subjects' || !c.stays) return this.steady = null;
    if (this.steady && this.steady.id !== c.key && !souls.some(x => c.members.includes(x))) return this.steady;
    return this.steady = this.steady?.id === c.key ? Object.assign(this.steady, { choice: c }) : { id: c.key, choice: c };
  }
  /** #10945: the picture while its director stays: the shot on screen for its time, then what the planner shows by then. */
  private calmly(on: Steady, view: CameraPose, cut: boolean, planned: boolean, frame: Record<string, SampledEntity>, aspect: number, now: number, dt: number, roots: readonly THREE.Object3D[]): CameraPose | null {
    const choice = on.choice, was = this.rundownHeld(), asked = this.framing!, fresh = this.holdOn[0] !== on.id;
    if (fresh && this.steadied) cut = true; // (the picture held till now was not the planner's: a jump)
    const along = this.goAlong(on, was, cut, fresh, frame, now, dt, roots); if (along) { view = along; cut = false; } else if (along === false) cut = this.spaced = true;
    // (the choice is held once the camera has arrived there, and shows more than one where there are more)
    const eye = view.position, pace = on.eye && dt > 0 ? Math.hypot(eye[0] - on.eye[0], eye[1] - on.eye[1], eye[2] - on.eye[2]) / dt : 0; if (on.begun === undefined) { on.begun = now; on.cutIn = cut; }
    // (cut to, the camera is there at once: a glide of the planner's round Souls who stay is no arrival. And a picture that is held already is not let go
    // again for this, but for more of them)
    const calm = (on.went?.v ?? 0) < RESTS.soul && !asked.souls.some(x => WALKS.test(frame[x]?.activity ?? '')), glide = pace > RESTS.glide, glides = !!on.cutIn && glide && calm;
    // (a move of the planner's: along its way at `most` at most, and to its end also where the planner is on to the next)
    let over = false; const copy = (v: CameraPose): CameraPose => ({ ...v, position: [...v.position], target: [...v.target] }), away = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    if (cut || fresh || along) on.run = on.to = undefined;
    else if (!on.run && !on.to && calm && !this.steadied && glide && (on.cutIn || now - on.begun >= ARRIVES)) on.run = { id: asked.id, eye: [...on.eye!], goal: view, live: true };
    on.eye = [eye[0], eye[1], eye[2]];
    if (on.run) { const run = on.run; run.live = !calm || run.live && run.id === asked.id; if (run.live) run.goal = copy(view);
      const g = run.goal.position, far = away(g, run.eye), k = Math.min(1, (calm ? Math.min(RESTS.most, far / .5 + .05) : pace + .8) * dt / Math.max(1e-6, far));
      run.eye = run.eye.map((x, i) => x + (g[i] - x) * k);
      if (away(g, run.eye) < .003 && (!run.live || !glide)) { over = !run.live; on.run = undefined; } else view = { ...run.goal, position: run.eye as unknown as CameraPose['position'] }; }
    // (while the hold goes to another place by itself, that place stands)
    else if (on.to) { if (calm && this.steadied && !this.hold.still) view = on.to; else { over = away(on.to.position, eye) > .05; on.to = undefined; } }
    const arrives = now - on.begun < ARRIVES && !glides && (now - on.begun < 1 || pace > .4 && !on.cutIn || asked.souls.length < 2 && choice.members.length > 1);
    // (nor two cuts within MIN_CUT: a better picture of the same choice waits till the one on screen has had that long)
    if (fresh) this.spaced = false; else if (cut && arrives && now - this.cutClock < MIN_CUT) this.spaced = true;
    if (!fresh && arrives && this.steadied && asked.souls.length > (this.rundownHeld()?.souls.length ?? 0)) this.spaced = true;
    // (#11329: the held picture is covered, or hides one of its Souls: the planner's next is shown, as soon as that)
    if (cut && !fresh && this.steadied && this.stage?.spoilt) this.spaced = true;
    if (fresh || along || on.run || arrives && !this.spaced && !this.steadied) this.hold.reset();
    // (whoever of the shot on screen is still in the choice; nobody: the view is lost)
    const shown = fresh || !was || was.key !== on.id ? asked : was, there = shown.souls.filter(x => frame[x] && choice.members.includes(x)),
      // (the stage films somebody who has just left the choice until its own beat is over)
      late = !asked.souls.some(x => choice.members.includes(x)), first = there[0] ?? (late ? asked.souls[0] : undefined) ?? choice.focus, e = frame[first];
    if (!e) return null;
    // (the planner's own picture, on screen, has nothing to leave: it goes on)
    if (!there.length && !late && (this.steadied || cut)) this.hold.lose();
    // (how fast they go, evened out over half a second)
    const went = on.went, v = went?.id === first && dt > 0 ? went.v + (Math.min(40, Math.hypot(e.p[0] - went.p[0], e.p[2] - went.p[2]) / dt) - went.v) * Math.min(1, dt / .5) : 0, fast = v > (went?.fast ? SLOWER : FAST); on.went = { id: first, p: [...e.p], v, fast };
    // (nobody of the shot leaves their place: the camera stands, whatever way of its own the planner is on)
    const stay = !fast && v < RESTS.soul && !there.some(x => WALKS.test(frame[x].activity ?? ''));
    const tall = e.activity === 'sit' ? 1.35 : 1.75, head: [number, number, number] = [e.p[0], e.p[1] + tall * .92, e.p[2]];
    const ready = () => { this.gather(roots, now); };
    const open = (p: readonly [number, number, number]) => this.rendered.reach([...p], head) >= Math.hypot(p[0] - head[0], p[1] - head[1], p[2] - head[2]) - .6;
    const sees = (v: HeldView, n: 0 | 1) => {
      if (!inFrame(v as unknown as CameraPose, aspect, head)) return false;
      const l = this.looks[n], p = v.position; if (l && l.of === first && now >= l.at && now - l.at < LOOKS && Math.hypot(p[0] - l.from[0], p[1] - l.from[1], p[2] - l.from[2]) < MOVED) return l.seen;
      ready(); return (this.looks[n] = { of: first, at: now, from: [...p], seen: this.rendered.evaluate(() => open(p)) }).seen; };
    // (#11216: seen through the lens on screen, which stands until the next cut; from the planner's place it must show the same Souls, not much smaller or larger)
    const lens = fresh ? null : this.lens, size = (v: HeldView, fov = v.fov) => tall / (2 * Math.max(.3, Math.hypot(v.position[0] - e.p[0], v.position[1] - e.p[1] - tall / 2, v.position[2] - e.p[2])) * Math.tan(fov * Math.PI / 360));
    const fits = () => !lens || (() => { const by = lens.fov / view.fov; return by > .8 && by < 1.35 && asked.souls.every(x => !frame[x] || inFrame({ ...view, fov: lens.fov } as CameraPose, aspect, [frame[x].p[0], frame[x].p[1] + (frame[x].activity === 'sit' ? 1.35 : 1.75), frame[x].p[2]])); })();
    const blind = !sees(view as unknown as HeldView, 1), age = this.hold.age(now), quiet = choice.phase === 'idle' && !choice.members.some(x => now - (this.speaking.get(x) ?? -Infinity) < 20);
    // (#10948: while something goes on a picture of several of them stands its time (the widest, which shows the place, half of it), and a line is not cut into. A side they were filmed from
    // already is not gone to: the picture on screen stands on, `HOLD.long` at most; and there is no going to where the camera is)
    const nearly = (a: number, b: number) => Math.cos(a - b) > SIDE, several = !quiet && !fresh && there.length > 1 && was?.ask !== 'W', round = (v: CameraPose, of: readonly string[]) => { const c = [0, 2].map(k => of.reduce((n, x) => n + frame[x].p[k], 0) / of.length); return Math.atan2(v.position[2] - c[1], v.position[0] - c[0]); };
    const back = several && asked.souls.length > 1 && (on.sides ?? []).some(a => nearly(a, round(view, there))), still = several && !!this.lensView && away(view.position, this.lensView.position) < .5, least = !several ? quiet ? ALONE.quiet : ALONE.least : still ? Infinity : back ? HOLD.long : STANDS + (there.some(x => choice.speaks?.includes(x)) ? PAUSE : 0);
    // (where the planner would stay at the very place, another is asked for when the picture has had its time: else it had no end of its own)
    if (still && age >= STANDS && now - (on.asked ?? -Infinity) >= HOLD.turns) { on.asked = now; this.stage!.screened(view.position as Vec3); }
    if (lens && this.lensView && !blind) {
      const now_ = size(this.lensView, lens.fov), next = size(view as unknown as HeldView), poor = (x: number) => x > BAD.large || x < Math.min(BAD.small, .6 * lens.fills);
      lens.badAt = poor(now_) ? lens.badAt ?? now : null;
      // (a picture far too large or small is left for a good one; and one that has had its time for one of clearly another size: both by a cut)
      if (lens.badAt !== null && now - lens.badAt >= BAD.lasts && age >= MIN_CUT && !poor(next) || age >= least && Math.max(now_ / next, next / now_) >= BAD.other) this.hold.lose();
    }
    if (this.spaced && now - this.cutClock >= MIN_CUT && !blind) this.hold.lose();
    // (#11346: the picture held shows no face, or a back in front, and the planner has one of the same Souls with more faces: it gives way)
    const faces = (v: CameraPose) => { let seen = 0, near = Infinity, back = false; for (const x of choice.members) { const s = frame[x]; if (!s || !inFrame(v, aspect, [s.p[0], s.p[1] + (s.activity === 'sit' ? 1.35 : 1.75) * .92, s.p[2]])) continue;
      const dx = v.position[0] - s.p[0], dz = v.position[2] - s.p[2], n = Math.max(.01, Math.hypot(dx, dz)), c = (dx * Math.cos(s.yaw) + dz * Math.sin(s.yaw)) / n; if (c >= FACES.seen) seen++; if (n < near) { near = n; back = c < FACES.back; } } return { seen, back }; };
    const held = this.steadied && !fresh && this.lensView && choice.members.length > 1 && !blind && !glide ? faces(this.lensView as unknown as CameraPose) : null, next = held && (held.back || !held.seen) ? faces(view) : null;
    on.faces = next && !next.back && next.seen > held!.seen ? on.faces ?? now : undefined;
    if (on.faces !== undefined && now - on.faces >= FACES.lasts && now - this.cutClock >= MIN_CUT) this.hold.lose();
    const heads = (but?: string) => this.people.flatMap(x => frame[x] && x !== but ? [[frame[x].p[0], frame[x].p[1] + (frame[x].activity === 'sit' ? 1.35 : 1.75) * .92, frame[x].p[2]]] : []);
    const out = this.hold.step({ now, dt, least, view: { position: view.position, target: planned ? view.target : liftHorizon(view.position, view.target), fov: view.fov } as HeldView, change: cut ? 'cut' : on.run || along ? null : over || asked.id !== this.holdOn[1] || stay && !arrives && glide && !on.to ? 'framing' : null,
      at: [e.p[0], e.p[1] + tall * .6, e.p[2]], walks: WALKS.test(e.activity ?? ''), fast, quiet, fits,
      sees: v => sees(lens ? { ...v, fov: lens.fov } : v, 0), blind,
      covered: v => heads(first).some(h => besides(h, v.position, head) < .25),
      // (a turned back ends a picture HOLD.away s after it is seen, and none within MIN_CUT of a cut)
      faces: now - this.cutClock < MIN_CUT - HOLD.away ? undefined : v => Math.max(...(there.length ? there : [first]).map(x => { const s = frame[x], dx = v.position[0] - s.p[0], dz = v.position[2] - s.p[2]; return (dx * Math.cos(s.yaw) + dz * Math.sin(s.yaw)) / Math.max(.01, Math.hypot(dx, dz)); })),
      // (and nothing between one place and the next, a thin wall say, and nobody's head)
      way: path => { if (stay && path.reduce((n, p, i) => i ? n + Math.hypot(p[0] - path[i - 1][0], p[1] - path[i - 1][1], p[2] - path[i - 1][2]) : 0, 0) > RESTS.way) return false; ready(); const all = heads();
        return path.every((p, i) => !i || all.every(h => besides(h, path[i - 1], p) >= .6)) && this.rendered.evaluate(() => path.every((p, i) => this.rendered.clear(p, .35) && open(p)
          && (!i || this.rendered.reach([...path[i - 1]], [...p]) >= Math.hypot(p[0] - path[i - 1][0], p[1] - path[i - 1][1], p[2] - path[i - 1][2]) - .05))); } });
    // (no jump of the aim without a cut, whoever made the picture)
    const last = this.aim, k = last?.off && !out.cut ? 1 - smooth((now - last.off.at) / AIM.fade) : 0, by = (a: readonly number[], b: readonly number[], n: number) => [0, 1, 2].map(i => a[i] + b[i] * n) as [number, number, number];
    let eye1 = out.view.position, target = k > 0 ? by(out.view.target, last!.off!.by, k) : out.view.target, off = k > 0 ? last!.off : null, turn = 0;
    if (last && !out.cut && now - last.now < .25) {
      turn = turned(last.eye, last.target, eye1, target);
      if (turn > Math.max(AIM.turn, AIM.pace * dt) && turn > 2 * last.turn) {
        if (turn <= AIM.cut) { off = { by: by(last.target, out.view.target, -1), at: now }; target = [...last.target]; }
        else if (now - this.cutClock >= MIN_CUT) { out.cut = true; target = out.view.target; off = null; }
        else { eye1 = [...last.eye]; target = [...last.target]; }
        turn = 0;
      }
    }
    this.aim = { eye: [...eye1], target: [...target], turn, off, now, v: last && !out.cut && dt > 0 && now - last.now < .25 ? by([0, 0, 0], by(eye1, last.eye, -1), 1 / dt) : [0, 0, 0] }; out.view = { ...out.view, position: eye1, target };
    this.holdOn = [on.id, along ? this.holdOn[1] : asked.id]; this.steadied = out.own; if (out.cut) this.spaced = false; if (out.own && !this.hold.still) on.to ??= copy(view);
    // (the lens on screen: a cut brings the planner's; else it stands, or goes with the planner's where that is the one on screen, coming into a room)
    if (!lens || out.cut) this.lens = { fov: out.view.fov, asked: view.fov, fills: size(out.view), badAt: null };
    else { if (!cut && !out.own && lens.fov === lens.asked && Math.abs(view.fov - lens.fov) < 1) lens.fov = view.fov; lens.asked = view.fov; }
    this.lensView = { ...out.view, fov: this.lens!.fov };
    // (the shot on screen goes on in the rundown while it is held; what is moved to is the planner's)
    this.framing = (out.own && this.hold.still || along) && was?.key === on.id ? { ...was, cut: false } : { ...asked, cut: out.cut };
    const film = this.framing.souls.filter(x => frame[x]), at = film.length > 1 ? round(out.view as unknown as CameraPose, film) : null;
    if (on.side !== undefined && on.side !== null && (at === null || !nearly(at, on.side))) (on.sides ??= []).push(on.side);
    if (at === null || on.side === undefined || on.side === null || !nearly(at, on.side)) on.side = at;
    return this.lensView as unknown as CameraPose;
  }
  /** #10945: a walker's picture that the planner leaves, or that stands, within MIN_CUT of a cut: the camera goes along with them until then. Null: nothing
   *  of the kind; false: it is over (the planner's next, by a cut), or the way is not free. */
  private goAlong(on: Steady, was: Framing | null, cut: boolean, fresh: boolean, frame: Record<string, SampledEntity>, now: number, dt: number, roots: readonly THREE.Object3D[]): CameraPose | false | null {
    const id = was?.key === on.id ? was.souls[0] : undefined, e = id === undefined ? undefined : frame[id], soon = now - this.cutClock < MIN_CUT;
    if (fresh || !e || !this.aim || !this.lensView || dt <= 0) return on.along ? (on.along = undefined, false) : null;
    if (!on.along) {
      if (!soon || !(cut && !this.steadied || this.steadied && this.hold.still) || !WALKS.test(e.activity ?? '') || on.went?.fast || this.stage?.spoilt || !on.choice.members.includes(id!)) return null;
      on.along = { id: id!, eye: [...this.aim.eye], target: [...this.aim.target], v: [...this.aim.v], p: [...e.p], fov: this.lensView.fov, looked: -Infinity };
    }
    const a = on.along, k = Math.min(1, dt / ALONG.eases), goes = [0, 1, 2].map(i => (e.p[i] - a.p[i]) / dt);
    const free = () => { if (now - a.looked < ALONG.look) return true; a.looked = now; this.gather(roots, now);
      const next = a.eye.map((x, i) => x + goes[i] * ALONG.ahead) as [number, number, number], head: [number, number, number] = [e.p[0], e.p[1] + 1.6, e.p[2]], far = Math.hypot(...next.map((x, i) => x - a.eye[i]));
      return this.rendered.evaluate(() => this.rendered.clear(next, .35) && this.rendered.reach([...a.eye], next) >= far - .05 && this.rendered.reach([...next], head) >= Math.hypot(...next.map((x, i) => x - head[i])) - .6); };
    if (a.id !== id || !soon || Math.hypot(...goes) > SLOWER + 1 || !free()) { on.along = undefined; return false; }
    a.p = [...e.p]; for (let i = 0; i < 3; i++) { a.v[i] += (goes[i] - a.v[i]) * k; a.eye[i] += a.v[i] * dt; a.target[i] += goes[i] * dt; }
    return { position: [...a.eye], target: [...a.target], fov: a.fov };
  }
  /** #6505: a held view is the framing already open (no record of its own). */
  rundownHeld(): Framing | null { return this.rundown.current; }
  /** The ride shot (see riderPose): a clear side is picked on entry and re-checked once a second against the drawn
   * scenery (hills, trees, buildings near a low basket); a blocked side cuts to the next clear one. */
  private riderShot(c: CarrierPose, rider: readonly number[], wallSeconds: number, step: number, renderRoots: readonly THREE.Object3D[]): CameraPose {
    const head = [rider[0], rider[1] + 1.6, rider[2]];
    let prepared = false, anew = false;
    const clear = (azimuth: number, near = this.ride?.near ?? 1) => { if (!prepared) { this.rendered.prepare(renderRoots); prepared = true; }
      const eye = riderPose(c, azimuth, near).position, length = Math.hypot(eye[0] - head[0], eye[1] - head[1], eye[2] - head[2]);
      const free = () => this.rendered.clear(eye, .8) && this.rendered.reach(eye, head) >= length - .6;
      // (#10946: looking for another side asks for many places in one picture: no walk of the scene for each)
      return anew ? this.rendered.drawn(free) : this.rendered.evaluate(free); };
    if (this.ride && this.choice?.kind === 'subjects' && this.choice.side && this.ride.key !== this.choice.key) this.ride = null; // (#10948: its director goes on with it: from another side, by a cut)
    if (!this.ride) { const e = rideEntry(c.yaw, this.rideSide, clear); this.rideSide = e.next; this.ride = { azimuth: e.azimuth, checked: wallSeconds, key: this.choice?.key }; }
    else {
      const staying = !!this.stay?.staying; anew = true; if (staying) this.stay!.rideAnew(this.ride, wallSeconds, s => clear(s.azimuth, s.near), (a, b) => { const p = riderPose(c, a.azimuth, a.near).position, q = riderPose(c, b.azimuth, b.near).position; return this.rendered.drawn(() => this.rendered.reach(p, q)) >= Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) - .05; });
      // (#10946: left in the middle of such a move, or nearer: automatic has its ordinary ride again, from a side that is clear)
      else { const left = !!this.ride.move || (this.ride.near ?? 1) !== 1; this.ride.cut = left; if (left) { this.ride.move = null; this.ride.near = undefined; this.ride.checked = -Infinity; } }
      anew = false;
      if (!this.ride.move) this.ride.azimuth += RIDER_DRIFT * Math.max(0, Math.min(.1, step));
      if (wallSeconds - this.ride.checked >= 1) { this.ride.checked = wallSeconds;
        const free = clear(this.ride.azimuth);
        // (#10946: stayed on, a post before the rider for a moment is no reason; for 3 s it is, and it goes to another side its own way)
        if (staying) this.stay!.rideBlocked(this.ride, wallSeconds, !free);
        else if (!free) { const to = riderAzimuths(this.ride.azimuth - Math.PI / 2).find(a => clear(a)); if (to !== undefined) { this.ride.azimuth = to; if (this.choice?.kind === 'subjects' && this.choice.stays) this.ride.cut = true; } } }
    }
    return riderPose(c, this.ride.azimuth, this.ride.near);
  }
  /** #10979, #11376: the view the page opens on (`opening`), pushed in on slowly (firstPose) from its first frame: behind the card,
   *  while a phone builds the rest (nobody is filmed: the ground they stand on isn't there), OVERVIEW_STANDS s after the card has
   *  gone, and then until somebody has their figure (FIGURE_WAIT s at most). It is on screen as it stands, so its aim is not
   *  lifted. Null: there is none, or it is over. */
  private overviewShot(now: number, tick: number, dt: number, people: readonly string[], frame: Record<string, SampledEntity>, records: Record<string, Entity>) {
    const hints = this.hints?.(), late = hints?.undrawn?.(), filling = !!hints?.first; let cut = false; const heart = this.heart, view = heart ?? (hints?.first && !this.opened ? { id: FIRST, p: hints.first.eye, target: hints.first.target } : null);
    // (a phone's first picture stands as ever for who looks at the past meanwhile: the ground they are on isn't there yet)
    const past = !!hints?.past && !filling && this.overview?.view.id !== FIRST;
    // (a recording opens on its own people; a viewer who came here in Follow and changed over later has had their first picture)
    if (past || heart && !this.overview && !filling && !this.picker.openingShown && now - this.cardAt > OVERVIEW_LATE) { if (heart) this.opening = null; if (past) this.overview = null; }
    else if (view) { if (heart) { this.opened = true; this.opening = null; } if (!this.overview) { this.overview = { view, since: null, from: now }; this.built = null; this.lastPick = -Infinity; cut = true; if (view.id === FIRST) this.owed = Infinity; } }
    const o = this.overview, first = o?.view.id === FIRST; if (!o) return null;
    // (a phone's first picture ends as soon as somebody awake has their figure, or nobody is waited for)
    if (first && !filling) { const built = this.built ?? now; if (now - built >= FIGURE_WAIT || !people.some(id => late?.has(id)) || people.some(id => !late?.has(id) && awake(frame[id]))) { this.overview = null; this.openingShown(); return null; } }
    // (another camera was on meanwhile: not a second time)
    if (!first && o.since !== null && now - this.overviewAt > OVERVIEW_STANDS) { this.overview = null; this.openingShown(); return null; }
    this.overviewAt = now;
    if (o.since === null && (filling || cardGone())) { o.since = Math.max(now - OVERVIEW_LATE, Math.min(now, this.cardAt)); o.from = now; }
    this.built = filling ? null : this.built ?? now; if (filling) this.cardAt = Math.min(this.cardAt, now); // (a phone that still fills in is filmed from its card's end on: staysOnArrival)
    if (this.seen === null && now - this.lastPick >= .25) { this.lastPick = now; this.waiting.now(people, late, true, now, filling); this.people = []; this.choice = null;
      const input = { bodies: people.map(id => directed(id, frame[id], records[id], [], hints?.water)), speaking: new Map(), now, landmarks: [] }; this.want = late?.size ? wantedOf(input, late) : [];
      // (#10946: whom a press can go to by now: those with a figure)
      if (this.stay?.wanted) this.stay.scenes({ ...input, bodies: input.bodies.filter(b => !late?.has(b.id)) }, frame, records, tick, dt, !!hints?.past); }
    const framing: Framing = this.framing = { path: 'view', id: 'push:' + FIRST, cut, key: 'view:' + FIRST, why: 'view', souls: [], move: 'push' };
    return { pose: firstPose({ eye: o.view.p, target: o.view.target }, o.since === null ? 0 : now - o.from) as CameraPose, shot: 'tour:push:' + FIRST, asShown: true as const, framing };
  }
  /** A tour pose; a new move is checked once against the drawn scenery (clear path, target in sight). */
  private tourShot(wallSeconds: number, daylight: number | null, prefer: TourView | null, renderRoots: readonly THREE.Object3D[], tour: WorldTour = this.tour) {
    let prepared = false;
    const ready = () => { if (!prepared) { this.rendered.prepare(renderRoots); prepared = true; } };
    const opening = this.opening !== null && prefer?.id === this.opening.id; this.opening = null; // (a phone's: the push of the view on screen)
    const pose = tour.pose(wallSeconds, { daylight, prefer, quick: opening || !arrivalOver(),
      clear: p => { ready(); return this.rendered.evaluate(() => this.rendered.clear(p, .8)); },
      sight: (a, b) => { ready(); const length = Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]); return this.rendered.evaluate(() => this.rendered.reach(a, b)) >= Math.min(length * .6, 25); },
      open: p => { ready(); return this.rendered.evaluate(() => this.rendered.reach(p, [p[0], p[1] + 40, p[2]])) >= 39; } });
    this.framing = { path: 'view', id: pose.id, cut: pose.cut, key: 'view:' + pose.id.slice(pose.id.indexOf(':') + 1), why: 'view', souls: [], move: pose.id.slice(0, pose.id.indexOf(':')) };
    return { pose: { position: pose.position, target: pose.target, fov: pose.fov }, shot: 'tour:' + pose.id };
  }
}

/** What a frame's shot is (`direct`): its picture, and which path made it. */
type Shot = { pose: CameraPose; shot: string; planned?: PlannedMark; held?: true; round?: true; asShown?: true } | null;
/** #11377: a page that never says its card is gone is taken to have none after so long (ms). */
const CARD_AT_MOST = 90_000;
/** How long the overview stands (s) where nobody is awake, as in first-move.ts (`OPENS.alone`), should that part not have come. */
const ALONE_STANDS = 15;
/** From this share of the picture's height on a Soul can be recognised. */
const KNOWN = .08;
/** #11377: whether the arrival's light, the first paint's or a phone's poster is still over the world; and how long that is waited for (s). */
const LIGHT_AT_MOST = 8;
const covered = () => typeof document !== 'undefined' && !!document.querySelector?.('.viewer-arrival, #boot-arrival, .early-world-poster');
/** #11377: how long (s) at least a scene in which something goes on stands after the camera has come to it. */
const STAYS = 15;
const lessMotion = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
const awake = (e: SampledEntity) => !/sleeping|swimming/.test(activityScore(e.activity).label);

/** Same one-second camera response on 30/60/120Hz displays. */
export const followWeight = (seconds: number) => 1 - Math.exp(-6 * Math.max(0, Math.min(.1, seconds)));
