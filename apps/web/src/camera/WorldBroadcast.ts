import * as THREE from 'three';
import {WorldRenderedVisibility} from './WorldRenderedVisibility.ts';
import { arrivalOver, cardGone, whenMarked } from '../start/arrival-marks.ts';
import type { SampledEntity } from '../replay/take/replay.ts';
import type { Entity } from '../things/catalog/types.ts';
import { floaterBody } from '../people/bodies/body.ts';
import type { SpatialScene } from '../../../../packages/protocol/src/spatial.ts';
import type { CameraPose } from '../../../../packages/camera/src/shots.ts';
import type { RideSide } from './scene-hold.ts';
import type { SceneStay } from './scene-stay.ts';
import { scenesPiece } from './scenes-load.ts';
import { WorldDirector, MIN_CUT, MAX_HOLD, activityScore, candidates, placeOf, landmarkPose, type DirectorBody, type DirectorChoice, type Landmark } from './WorldDirector.ts';
import { WORLD_PLACE_VIEWS, REGION_PLACE_VIEWS } from '../places/WorldPlaces.ts';
import { WorldTour, openingMove, type TourView } from './WorldTour.ts';
import { popupMs, speakingNow, speaksNow } from '../speech/dialogue-speaking.ts';
import { BALLOON } from '../things/WorldBalloonRide.ts';
import { liftHorizon } from './broadcast-horizon.ts';
import { sequencesOn, storiesFirst } from './stream-tap.ts';
import type { BroadcastStage, StageRound, StageShot } from './broadcast-page.ts';
import type { FacePose } from './floor-face.ts';
import { Tracker } from './broadcast-tracking.ts';
import type { Sequences } from './broadcast-sequences.ts';
import { FIGURE_WAIT, FIRST, firstPose, OVERVIEW_LATE, OVERVIEW_STANDS, Waiting, wantedOf, type FirstPicture, type FirstTour, type Overview } from './broadcast-opening.ts';
import type { Drawn, Opener } from './first-move.ts';
import { errorText, retryImport } from '../start/retry-import.ts';
import { loadAlone } from '../start/quietly.ts';
import { futureOf, type ChunkLike } from './future.ts';
import { drawnSize, looksNow, movedOn, NEAR, nearBy, nearShot, rideNear, unplaced, wayOf, type NearRide } from './ride-near.ts';
import type { Vec3 } from './planner/subject.ts';
import type { Backdrop, FoundView } from './broadcast-views.ts';
import { COVER_AREA, COVER_GRID, EMPTY_GRID, EMPTY, emptyWhy, EmptyWatch, FramePace, BadPictures, acrossShare, bodyPoints, coverShare, type EmptyWhy } from './broadcast-empty.ts';
/** #6511: the found views' module (its own chunk). */
type ViewsModule = typeof import('./broadcast-views.ts');
type MapTile = Parameters<ViewsModule['builtFromMap']>[0] extends Iterable<infer T> ? T : never;
type Views = { tour: WorldTour; views: readonly TourView[]; landmarks: readonly Landmark[] };
type Hints = NonNullable<ReturnType<NonNullable<WorldBroadcast['hints']>>>;
/** #10665: how long a frame may look for places worth showing. */
const LOOK_MS = 3;

/** C21 (#5361): which kinds of choice the planner films. Souls and scenes are the planner's (#5366: Broadcast has no
 *  other path for them); rides and town views stay on their own shots (the owner likes them). */
const ROUTE = { soul: 'new', scene: 'new', ride: 'old', view: 'old' } as const;
/** The lens the planner composes Broadcast's shots for (the page's own, LiveWorld's logicalFov). */
const PLANNER_FOV = 45;
/** #6511: how far (m) a found view (an aerial over Souls who walk on) moves before its kept tour is remade. */
const VIEW_MOVED = 15;
/** Whether what a view looks at has moved on from `was`: by VIEW_MOVED m, or less for a view from low down (#12060: 15 m are out of its picture). */
export const viewLeft = (was: readonly number[], v: { p: readonly number[]; target: readonly number[] }) => Math.hypot(was[0] - v.target[0], was[2] - v.target[2]) > Math.min(VIEW_MOVED, Math.max(1, .75 * (v.p[1] - v.target[1])));
/** What the camera log is told of a planner shot (camera/log.ts `mark`). */
export type PlannedMark = { shot: string; reason: string; high: boolean; cut: boolean };

export type WorldCameraMode = 'broadcast' | 'manual' | 'follow';
export type CarrierPose = { p: readonly number[]; yaw: number; id?: string };
/** A body rides the carrier it sits in (`inside`: the take's `seatIn`), wherever its place is there (#12194). One in no seat that is a carrier's own (a
 *  balloon, a wheel's cabin) rides the one it stands in, within a basket's footprint at its floor; of two so near, the one it is nearest to. */
export function ridingCarrier(p: readonly number[], carriers: readonly CarrierPose[], inside?: unknown): CarrierPose | null {
  const own = inside ? carriers.find((c) => c.id === inside) : undefined; if (own) return own;
  const { length, width, height } = BALLOON.basket, reach = Math.hypot(length, width) / 2 + .15;
  let best: CarrierPose | null = null, near = reach;
  for (const c of carriers) { const d = Math.hypot(p[0] - c.p[0], p[2] - c.p[2]); if (d <= near && p[1] > c.p[1] - .4 && p[1] < c.p[1] + height && (!best || d < near)) { best = c; near = d; } }
  return best;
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
export function directed(id: string, e: SampledEntity, record: Entity | undefined, carriers: readonly CarrierPose[], water: WaterAt | undefined, holding?: ReadonlySet<string> | null): DirectorBody {
  const floats = record?.body?.family === 'floater';
  // (one who sits in a boat and reads, eats or waves has that activity: the seat is its base. A swimmer has none under it)
  const seated = e.state?.baseActivity === 'sit' && !/swim|tread/.test(e.activity ?? '');
  const ride = floats ? null : ridingCarrier(e.p, carriers, e.state?.seatIn);
  return { id, p: e.p, activity: e.activity, riding: !!ride, ...(ride?.id ? { ride: ride.id } : {}), ...(ride && ridingCarrier(e.p, carriers) ? { basket: true } : {}), inWater: !floats && !seated && inDeepWater(e.p, e.activity, water), ...(holding?.has(id) ? { carries: true } : {}), ...(e.state?.acts ? { acts: true } : {}) };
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
/** #12300: in the scene Broadcast follows a ride is shown from another side after so long (s): looked at once a second, and again 3 s later where none was free. */
const RIDE_TURN = 23;
/** #6977: the side a ride shot opens on. Each time the ride is shown again it starts from the next side of
 *  `riderAzimuths` after the one it last opened on (`from`), so coming back to a ride is not the same shot again; the
 *  first clear side from there. `next` is where the following entry starts. */
export function rideEntry(yaw: number, from: number, clear: (azimuth: number) => boolean, ago?: (azimuth: number) => number, soon?: (azimuth: number) => boolean): { azimuth: number; next: number; good?: boolean } {
  const sides = riderAzimuths(yaw), n = sides.length, order = sides.map((_, k) => (from + k) % n);
  // (#12140: with the memory of places, whichever was not filmed from for the longest time comes first)
  if (ago) { const left = sides.map(ago); order.sort((a, b) => left[a] === left[b] ? 0 : left[b] - left[a]); }
  // (`soon`: free where the ride has carried the camera a second later, too; with none such, one that is free now)
  if (soon) for (const i of order) if (clear(sides[i]) && soon(sides[i])) return { azimuth: sides[i], next: (i + 1) % n, good: true };
  for (const i of order) if (clear(sides[i])) return { azimuth: sides[i], next: (i + 1) % n };
  return { azimuth: sides[from % n], next: (from + 1) % n };
}
/** The ride shot drifts slowly round the basket (radians per second) so a long ride is not a still. */
const RIDER_DRIFT = .03;
/** #12140: how long a first place that stays free is waited for, and how long a ride's picture stands at the least before another ride's (s). */
const RIDE_LOOKS = 1.5, RIDE_LEAST = 2;
/** #5366: a choice nothing has filmed for this long (the planner's part not loaded, or it answers null) is rejected. */
export const STAGE_WAIT = 3;
/** #10945: a rider no picture shows is not looked for again for this long (s), the first time only shortly (a house in between); a page that does not keep
 *  time looks at its picture this often (s). */
export const SHUT = 60, SHUT_ONCE = 10, SLOW_LOOK = 2, /** #12300: and in the scene Broadcast follows; while its Soul goes up or down. */ SLOW_SCENE = 1, SLOW_CLIMB = .5;
/** #6577: how long a move round a story may be planned (the view on screen held meanwhile) before it is refused (s). */
export const ROUND_WAIT = 1;
/** #5366: how long the planner's part waits before its one more try to load. */
const STAGE_RETRY_MS = 5000;
/** The planner's part (camera/broadcast-page.ts, its own lazy chunk); a test hands its own. */
export type StageLoader = { views?: () => Promise<ViewsModule>; first?: () => Promise<{ Opener: new () => Opener }>; load?: () => Promise<{ BroadcastStage: new (seed: number, sequences?: Sequences) => BroadcastStage;
  /** #6509: the sequences only (not `?shots=timetable`). */
  sequences?: (seed: number) => Promise<Sequences> }>; retryMs?: number;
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
 *  numbers a shot) for the camera reel's yardstick (tools/film/camera-reel/score.mjs `scoreRundown`). Times are wall seconds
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
    this.firstModule = loader.first ?? (() => loadAlone(() => import('./first-move.ts')));
    const load = loader.load ?? (() => loadAlone(() => import('./broadcast-page.ts')));
    void retryImport('Broadcast camera', () => load().then(async m => new m.BroadcastStage(seed, sequencesOn() && m.sequences ? await m.sequences(seed) : undefined)), loader.retryMs ?? STAGE_RETRY_MS)
      .then(s => { this.stage = s; })
      .catch((e: unknown) => { broadcastLog('stage-failed', errorText(e)); console.warn(`Broadcast: the camera planner did not load (${errorText(e)}); showing views and rides only`); });
    // #6511: the found views (areas where Souls are, the world itself) are their own chunk; until it loads, the named views
    void (loader.views ?? (() => loadAlone(() => import('./broadcast-views.ts'))))().then(m => { this.viewsModule = m; }).catch((e: unknown) => broadcastLog('views-failed', errorText(e)));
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
      scene: filmed && this.choice?.kind === 'subjects' && frame[this.choice.focus] ? { key: this.choice.key, pose: shot.pose } : null, alone: !this.stirs, none: !this.travels.size, rays: (anew, run) => { if (anew) this.rendered.prepare(roots);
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
        if (this.stage) this.stage.stays = this.stays + .5; /* (#12300: until the next choice has come, four a second) */ return shot;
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
  /** Whether anybody there was awake at the last choice, a swimmer too (watchEmpty). */
  private up = true;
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
  private drawn: { bodies: { p: readonly number[]; tall?: number }[]; scene: SpatialScene; roots: readonly THREE.Object3D[]; now: number } | null = null;
  private found: { at: number; base: string; merged: Views | null } | null = null;
  private foundTour: WorldTour | null = null;
  private readonly lookMs: number;
  /** No picture was drawn for a while (the page was hidden): the views found before are of another scene, and the next search goes in one go. */
  private back = false;
  /** #10665: the found views being looked for: when it began and last went on, what it began from, the views to check (null: not listed yet), how
   *  many of them are done with, which passed, and whether the scene was listed for the checks. */
  private search: { at: number; last: number; base: string; bodies: { p: readonly number[]; tall?: number }[]; changes: number; all: readonly FoundView[] | null; done: number; step: number; ok: FoundView[]; ready?: boolean } | null = null;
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
  picker: WorldDirector;
  private tour: WorldTour;
  choice: DirectorChoice | null = null;
  lastPick = -Infinity;
  /** #11099: the page's list of Souls by their bodies and whether each sleeps (`sleep`), read four times a second. One stays on it
   *  LISTED s longer: the picture runs behind the list when a Soul leaves, or puts on another body. */
  private souls: Souls = null; private soulsAt = -Infinity; private listed = new Map<string, number>();
  ride: { azimuth: number; checked: number; /** When this side was taken; whether it will be blocked before the next look. */ from?: number; /** When another side was last looked for in vain, less RIDE_TURN. */ turned?: number; edge?: boolean; /** Where its rider sits, from the ride's own place. */ sits?: readonly number[];
    /** #10946: while the viewer stays on it: how near, since when this side, which side it is, and a slow move to the next. */
    near?: number; since?: number; badAt?: number; n?: number; cut?: boolean; move?: { from: RideSide; to: RideSide; began: number; lasts: number } | null;
    /** A ride that is small as drawn: its own shot (camera/ride-near.ts). */
    small?: NearRide; at?: readonly number[]; /** Which ride it is. */ of?: string } | null = null;
  /** #6977: where the next ride shot starts in `riderAzimuths` (rideEntry). */
  private rideSide = 0; private rideListed = -Infinity; /** When its shot began; when its size was last asked for in vain (null: it is known). */ private rideFrom = -Infinity; private unsized: number | null = null;
  /** C21: the planner's beat last frame, for the cut log. */
  lastBeat: { kind: string; lead: string; wide: boolean } | null = null;
  /** C21 fix round: the one cut clock, the wall second of the last cut on screen whatever made it (the planner's own,
   *  a switch between the planner and a ride or a view); the director, the programme and the planner's limiter all
   *  keep their spacing from it. And whether the last frame was the planner's (null before any), and the choice it
   *  showed. */
  cutClock = -Infinity;
  /** #10939: the shot on screen has been begun again (the director's `anew`). */
  private begunAnew = false; private turnsSeen = 0;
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
  private readonly empty = new EmptyWatch(); private readonly bad = new BadPictures();
  /** Whether the viewer stays on a scene (Broadcast's own scene is none of his choice). */
  private get stayed(): boolean { const s = this.stay?.staying; return !!s && !s.auto; }
  emptyPrepared = -Infinity; private emptyRoots = 0; private lookedAt = -Infinity; private lookedWhy: { key: string; id: string; /** Where the lens was at the last measure. */ eye: readonly number[]; from: readonly number[]; why: EmptyWhy | null } | null = null;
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
    /** #10945: the bodies with their hands on a load, by the world's record of the holds at the moment drawn. */
    holding?: () => ReadonlySet<string>;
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
    if (this.search?.base !== base || d.now < this.search.at) this.search = { at: d.now, last: d.now, base, bodies: d.bodies.map(b => ({ ...b, p: [...b.p] })), changes: this.space?.stats?.changes ?? 0, all: null, done: 0, step: 0, ok: [] };
    // (nothing to show yet, no named view and none found: at once, or the camera would wait at its arrival picture)
    if (this.lookMs === Infinity || this.back || !named && !this.found) { this.back = false; this.look(hints, named, Infinity); }
    return this.found?.base === base ? this.found.merged : named;
  }
  /** The planner's map of open space, once it has one. */
  private get space() { return (this.stage?.follow as { world?: { space?: { map?: { tiles?: Map<number, MapTile>; roomAt?(x: number, y: number, z: number): number }; stats?: { changes: number } } } } | undefined)?.world?.space; }
  /** #12020: how high a floating body is, m (a person's height is taken for everybody else). */
  private readonly small = new Map<string, number>();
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
      // (where things are built: the drawn scene's obstacles, else the space map's; only a world with nothing or little named asks)
      if ((!named || named.views.length <= m.NAMED_FEW || m.astray(s.bodies)) && !built.things.length && client?.map?.tiles) { const things = m.builtFromMap(client.map.tiles.values(), until); if (!things) return; built.things = things; }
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
    const landmarks: Landmark[] = [...(named?.landmarks ?? []).map(l => ({ ...l, rank: rank.get(l.id) ?? 1 })), ...s.ok.map(v => ({ id: v.id, label: v.label, p: v.p, target: v.target, rank: v.rank, ...(v.dull && { dull: v.dull }) }))];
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
    this.stage?.leave(); this.staged = null;
    this.picker.reset(); this.tour.reset(); this.godViews?.tour.reset(); this.foundTour?.reset(); this.viewTours.clear(); this.viewOn = null; this.found = null; this.search = null; this.choice = null; this.lastPick = -Infinity; this.ride = this.halt = null; this.rideSide = 0; this.shown = this.onScreen = null; this.blank = null; this.refused = null;
    this.waiting.reset(); this.wait = new Set(); if (this.overview?.since !== null || this.overview?.view.id === FIRST) this.overview = null; this.owed = -Infinity; this.want = []; this.tracker.reset(); this.empty.reset(); this.emptyPrepared = -Infinity; this.round = null; this.trackPrepared = -Infinity;
    // (#10946: whether the line is shown now or not: in Follow it is not, and what was stayed on is over all the same)
    this.stay?.reset();
  }

  /** The shot for this frame, its aim lifted toward the horizon (C1, broadcast-horizon.ts). */
  sample(frame: Record<string, SampledEntity>, records: Record<string, Entity>, scene: SpatialScene | null,
    tick: number, dt: number, aspect: number, wallSeconds: number, movementDt: number,renderRoots:readonly THREE.Object3D[]=[] ) {
    const started = performance.now();
    this.staged = null; this.framing = null; this.pictures++;
    if (this.leaving) { this.picker.arrived(wallSeconds); this.cutClock = wallSeconds; }
    // (who gets off a ride and on again rides anew, whoever is shown meanwhile)
    if (this.halt) this.gotOff(frame[this.halt.who], this.hints?.().carriers ?? []);
    let shot = this.setOff(this.direct(frame, records, scene, tick, dt, aspect, wallSeconds, movementDt, renderRoots), frame, wallSeconds, renderRoots), steady = false;
    // (`direct` sets the framing; read it back through its declared type, not the null it was cleared to above)
    const framing = this.framing as Framing | null;
    if (framing && this.mine.size && this.choice?.kind === 'subjects' && this.choice.members.some(id => this.mine.has(id))) this.framing = { ...framing, mine: true };
    const held = !!shot && 'held' in shot;
    // (#12140: a picture that stands is still the one before it)
    if (held ? this.rode === this.pictures - 1 : !!shot?.pose && framing?.path === 'ride') this.rode = this.pictures;
    // (#6577: a move round a story is the stage's beat, filmed by the tracker)
    if (!shot || !('planned' in shot) && !held && !('round' in shot)) this.stage?.leave();
    if (this.stage && shot?.pose && !held) {
      // C21 fix round: one cut clock for every path (a hold is no cut; #7069: a view's own cut to its next move is one)
      const planned = 'planned' in shot, key = this.choice?.key ?? null;
      const cut = 'planned' in shot ? !!shot.planned?.cut : key !== this.shownKey || !!framing?.cut;
      if (this.wasPlanned !== null && (cut || planned !== this.wasPlanned)) { this.cutClock = wallSeconds; this.picker.noteCut(wallSeconds); }
      this.wasPlanned = planned; this.shownKey = key;
    }
    if (!held) this.shown = this.behind ?? shot?.pose ?? null;
    // (#10946: while the viewer stays on a scene its shots last longer and change calmly; a ride's shot is one long one already)
    const calm = this.stay?.picture(shot?.pose && !held ? shot.pose : null, held, !!shot && 'planned' in shot, shot && 'planned' in shot ? !!shot.planned?.cut : !!framing?.cut, frame, aspect, wallSeconds, movementDt);
    if (calm) { shot = { ...shot, pose: calm } as typeof shot; steady = true; }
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
      const t = performance.now(); this.watchEmpty(out.pose, this.framing, frame, aspect, wallSeconds, paced || wallSeconds - this.lookedAt >= (this.climbs?.fast ? SLOW_CLIMB : this.stay?.staying?.auto ? SLOW_SCENE : SLOW_LOOK) ? renderRoots : [], paced);
      // (#7924: the check's own cost per frame it works on, ms, last 600)
      const c = ((globalThis as unknown as { __soulsBroadcastEmptyCost?: number[] }).__soulsBroadcastEmptyCost ??= []); c.push(performance.now() - t); if (c.length > 600) c.shift();
    }
    if (!paced) this.stay?.slowly(renderRoots, wallSeconds);
    return out;
  }
  /** #7924: the shot on screen measured on the drawn scene (broadcast-empty.ts); one with nothing to see for EMPTY.hold
   *  s is left at once: the director rejects its choice and draws the next, with no MIN_CUT hold on a blank frame. */
  private watchEmpty(pose: CameraPose, framing: Framing, frame: Record<string, SampledEntity>, aspect: number, now: number, roots: readonly THREE.Object3D[], paced = true) {
    // (#7964: with nobody in the world a view is all there is)
    if (!this.people.length) return;
    // (cost, #7924: the drawn meshes are gathered again at most once a second, on a frame of their own; a measure is
    // then one query (one bounds pass, its dear part) for its 15 rays and the lines to the lead's body and the Souls in
    // view, on the matrices of the frame last drawn, not a fresh walk of the whole scene. A shot of Souls asks only what
    // is near the lens: its rays end at EMPTY.near; a view's reach for a facade. With no roots (a page that does not keep
    // time) only where the Souls fall on the frame is measured.)
    const rays = roots.length > 0;
    if (rays && (now - this.emptyPrepared >= (paced ? 1 : SLOW_LOOK) || now < this.emptyPrepared || roots.length !== this.emptyRoots)) { this.rendered.prepare(roots); this.emptyPrepared = now; this.emptyRoots = roots.length; return; }
    const { looked, all, cover, id, gone } = this.lookAt(pose, framing.souls, frame, aspect, rays);
    // (#12300: nobody of the picture to be seen, or not in a moment: one who goes down a stair. Who a viewer stays with is looked for otherwise, and a ride has its own rule)
    const e = id ? frame[id] : undefined, had0 = this.climbs, up = e && had0?.id === id && now > had0.at && now - had0.at < 1 ? (e.p[1] - had0.y) / (now - had0.at) : 0;
    const way: [number, number, number] | null = e && had0?.id === id && now > had0.at && Math.abs(up) >= EMPTY.climb ? [(e.p[0] - had0.x) / (now - had0.at), up, (e.p[2] - had0.z) / (now - had0.at)] : null;
    this.climbs = e ? { id: id!, x: e.p[0], y: e.p[1], z: e.p[2], at: now, fast: !!way } : null;
    const ours = rays && !!framing.souls.length && framing.path !== 'ride' && !framing.key.startsWith('ride:') && !this.stayed;
    // (who goes up or down a stair in the scene that is followed has one picture for the whole of it, where there is one)
    if (ours && way && now - this.cutClock >= EMPTY.stands && this.stay?.stair(id!, way, frame, now)) { broadcastLog('stair', framing.key); this.empty.reset(); return; }
    const soon = ours && !gone && Math.abs(up) >= EMPTY.climb && now - this.cutClock >= 2 && this.lookAt(pose, framing.souls, { ...frame, [id!]: { ...e!, p: [e!.p[0], e!.p[1] + up * EMPTY.gone, e!.p[2]] } }, aspect, true).gone;
    // (#11868: with nobody awake a view without anybody is what there is to show)
    let why: EmptyWhy | null = ours && (gone || soon) ? 'gone' : looked === 'none' && !this.up ? null : looked;
    // (#10945: a page that does not keep time looks now and then, and goes by that until the next look, while the picture is from the same side)
    const from = pose.position.map((v, k) => v - pose.target[k]), had = this.lookedWhy;
    if (rays) { this.lookedAt = now; this.lookedWhy = { key: framing.key, id: framing.id, eye: pose.position, from, why }; }
    // (#12300: in the scene that is followed what was seen holds until the next look or cut, however the camera turns meanwhile: it goes along with who is not to be seen)
    else if (!why && had?.key === framing.key && (!!this.stay?.staying?.auto && had.id === framing.id && Math.hypot(...had.eye.map((v, k) => v - pose.position[k])) < 1 || Math.hypot(from[0] - had.from[0], from[1] - had.from[1], from[2] - had.from[2]) < 1)) why = had.why;
    if (this.lookedWhy && Math.hypot(...this.lookedWhy.eye.map((v, k) => v - pose.position[k])) < 1) this.lookedWhy.eye = [...pose.position]; else if (this.stay?.staying?.auto) this.lookedWhy = null;
    // #7980: a shot of the planner's covered near the lens: the planner is asked for another place for the same subject
    // at once (the shot is left below if it is still covered EMPTY.hold s on)
    // (#12300: in the scene that is followed a picture that has just come stands for a moment all the same: another at once is a flash)
    const fresh = !!this.stay?.staying?.auto && now - this.cutClock < EMPTY.stands;
    if (why === 'cover' && !fresh && framing.path === 'planner' && emptyMode() !== 'keep') this.stage?.screened?.([pose.position[0], pose.position[1], pose.position[2]]);
    // #11329: covered, or another Soul of the shot than its first hidden: the planner cuts away from it as from any bad
    // picture, where it finds a better one
    if (this.stage) this.stage.spoilt = !fresh && framing.path === 'planner' && emptyMode() !== 'keep' && (why === 'cover' || !all);
    const log = ((globalThis as unknown as { __soulsBroadcastEmpty?: { t: number; key: string; why: string; cover: number }[] }).__soulsBroadcastEmpty ??= []);
    log.push({ t: Date.now() / 1000, key: framing.key, why: why ?? '', cover: Math.round(cover * 100) / 100 }); if (log.length > 4000) log.shift();
    // (#12300: no good picture of the scene that is followed from anywhere, or still the one before it: the scene is given up)
    const own = this.stay?.staying?.auto ? this.stay.staying : null;
    if (own && this.choice?.kind === 'subjects' && emptyMode() !== 'keep') { const of = this.choice.members;
      if (this.bad.update(now, own.id, !!why || !framing.souls.some(x => of.includes(x)))) { broadcastLog('given-up', `${own.id} ${why ?? 'none'}`); this.stay!.giveUp(now); this.empty.reset(); return; } }
    if (!this.empty.update(now, framing.key, why, !!own) && !soon || emptyMode() === 'keep' || own && now - this.cutClock < (why === 'gone' && this.quick.filter(t => t <= now && now - t < EMPTY.within).length < EMPTY.often ? EMPTY.blank : EMPTY.stands)) return;
    if (own && now - this.cutClock < EMPTY.stands) this.quick = [...this.quick.slice(-3), now];
    const key = this.choice?.key;
    if (!key) return;
    // (#12140: nothing to see in the picture that goes on while a ride is waited for: the wait is over, the ride is not refused for it)
    if (this.awaits && now - this.awaits.last < 1 && framing.key !== key) { this.awaits.since = -Infinity; this.empty.reset(); return; }
    // (#7964: a frame with no Soul in view was left: the next shots go to Souls, not to another view)
    // (#7991: a leave for the camera's place gives that place up for the subject for a while: chosen again, it is filmed
    // from elsewhere)
    if (why !== 'none' && framing.path === 'planner' && id) this.stage?.screen?.(id, [pose.position[0], pose.position[1], pose.position[2]], now + EMPTY.rest);
    if (why === 'hidden' && key.startsWith('ride:') && id) this.lost(id, now);
    if (this.stay?.staying && (key === this.stay.staying.id || this.stay.staying.auto)) { broadcastLog('empty', `${key} ${why}`); this.stay.unseen(now); this.empty.reset(); return; }
    broadcastLog('empty', `${key} ${why}`);
    // (#10945: something in the way of one who is busy: another place first, the same Soul)
    if (why !== 'none' && this.choice && this.picker.goesOn(this.choice, now)) { broadcastLog('goes-on', key); this.lastPick = -Infinity; this.stage?.leave(); this.empty.reset(); return; }
    this.picker.reject(key, now, true); if (why === 'none') this.picker.restViews(now); this.lastPick = -Infinity; this.refused = key; this.stage?.leave(); this.empty.reset();
  }
  /** Riders no picture showed, and until when they are not looked for again: SHUT_ONCE, SHUT when it was so a short while ago too. */
  /** When a picture of the scene followed was left before its `stands` s. */
  private quick: number[] = [];
  private climbs: { id: string; x: number; y: number; z: number; at: number; fast: boolean } | null = null;
  private shut = new Map<string, number>(); private unseenAt = new Map<string, number>();
  private lost(id: string, now: number): void { this.shut.set(id, now + (now - (this.unseenAt.get(id) ?? -Infinity) < 2 * SHUT ? SHUT : SHUT_ONCE)); this.unseenAt.set(id, now); }
  /** Whether something stands right before the lens in a picture not shown yet, or (`rides`) its rider is not to be seen in it. */
  private blocked(q: { eye: Vec3; look: Vec3; fov: number }, of: readonly string[], frame: Record<string, SampledEntity>, aspect: number, now: number, roots: readonly THREE.Object3D[], rides = false): EmptyWhy | null {
    if (!roots.length || emptyMode() !== 'on') return null;
    if (roots.length !== this.emptyRoots || now - this.emptyPrepared > 2) { if (!rides) return null; this.rendered.prepare(roots); this.emptyPrepared = now; this.emptyRoots = roots.length; }
    const { looked } = this.lookAt({ position: [...q.eye], target: [...q.look], fov: q.fov } as CameraPose, of, frame, aspect, true);
    return looked === 'cover' || looked === 'near' || (rides && looked === 'hidden') ? looked : null;
  }
  /** What a picture from `pose` of `of` shows of the scene as last drawn (with no `rays` only where the Souls fall on it). */
  private lookAt(pose: CameraPose, of: readonly string[], frame: Record<string, SampledEntity>, aspect: number, rays: boolean) {
    const tall = (b: SampledEntity) => b.activity === 'sit' ? 1.35 : 1.75;
    const body = (x: string, b: SampledEntity, short = 0) => ({ [x]: { p: [b.p[0], b.p[1], b.p[2]] as [number, number, number], yaw: 0, points: bodyPoints(b.p, tall(b), pose.position, short) } });
    const sighted = (x: string, b: SampledEntity, short = 0) => this.rendered.seen(pose, [x], body(x, b, short)) >= EMPTY.clear;
    const trace = (x: string, b: SampledEntity) => [.92, .5].some(k => inFrame(pose, aspect, [b.p[0], b.p[1] + tall(b) * k, b.p[2]])) && this.rendered.seen(pose, [x], body(x, b)) >= EMPTY.trace;
    // (#12020: in a view a floating body counts for as big as it is)
    // (#7964: the Souls a viewer can make out on the frame, the largest first; the first few are looked for on the scene)
    const framed = this.people.flatMap(x => { const b = frame[x], s = b ? spanInFrame(pose, aspect, b.p, tall(b)) * (of.length ? 1 : Math.min(1, (this.small.get(x) ?? tall(b)) / tall(b))) : 0; return b && s >= EMPTY.least ? [{ x, b, s }] : []; }).sort((a, b) => b.s - a.s);
    const id = of[0] ?? null, e = id ? frame[id] : undefined;
    const head = e ? [e.p[0], e.p[1] + tall(e) * .92, e.p[2]] as [number, number, number] : null;
    // (#7980: what stands between the lens and the subject is measured against the subject's own distance; a shot of
    // Souls casts its rays that far, no further than EMPTY.near short of it)
    const subject = e ? Math.hypot(e.p[0] - pose.position[0], e.p[1] + tall(e) * .6 - pose.position[1], e.p[2] - pose.position[2]) : Math.hypot(pose.target[0] - pose.position[0], pose.target[1] - pose.position[1], pose.target[2] - pose.position[2]);
    const far = of.length ? Math.max(EMPTY.near, EMPTY.short * subject) + .05 : EMPTY.wall + 1;
    // (#7991: the share of the frame's area covered, on the finer COVER_GRID, only once the depth grid meets a near, facing
    // solid in a shot of Souls: most frames meet none and cast no more rays)
    // (#11329: nor is what lies on the ground they stand on in the way)
    const filmed = of.filter(x => frame[x]), ground = filmed.length ? Math.min(...filmed.map(x => frame[x].p[1])) + EMPTY.foot : -Infinity;
    const planes: number[] = [];
    const [depths, lead, souls, cover, across, all, gone] = !rays ? [[], null, framed.length > 0, 0, 0, true, false] as const : this.rendered.drawn(() => {
      this.stay?.look();
      const d = this.rendered.depths(pose, aspect, EMPTY_GRID, far, ground), c = of.length && acrossShare(d, subject) > 0 ? this.rendered.depths(pose, aspect, COVER_GRID, far, ground, planes) : [];
      return [d, !id ? null : !!e && !!head && inFrame(pose, aspect, head) && sighted(id, e), framed.slice(0, EMPTY.look).some(f => sighted(f.x, f.b)),
        coverShare(d, subject) > 0 ? coverShare(c, subject, COVER_AREA) : 0, acrossShare(c, subject, planes), filmed.every(x => x === id || sighted(x, frame[x], EMPTY.about)), filmed.length > 0 && !filmed.some(x => trace(x, frame[x]))] as const;
    });
    const look = Math.hypot(pose.target[0] - pose.position[0], pose.target[1] - pose.position[1], pose.target[2] - pose.position[2]);
    return { looked: emptyWhy(depths, look, lead, souls, subject, cover, across), all, cover, id, gone };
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
    const asked = !!scenes?.viewers; if (asked) this.interrupted(wallSeconds);
    // (#11377: while it stands, the first scene is filmed behind it: `setOff`. Not while a phone still builds the world, nor under the card,
    //  where a second picture's programs would hold the first one up)
    const first = this.over = asked ? null : this.overviewShot(wallSeconds, tick, dt, people, frame, records); if (first && (this.overview?.view.id === FIRST || this.uncovered(wallSeconds) === null)) return first;
    if (first) this.shown ??= first.pose;
    this.small.clear(); for (const id of people) { const b = records[id]?.body; if (b?.family === 'floater') this.small.set(id, 2 * floaterBody(b).radius); }
    this.drawn = { bodies: people.map(id => ({ p: frame[id].p, ...(this.small.has(id) && { tall: this.small.get(id) }) })), scene, roots: renderRoots, now: wallSeconds };
    if (this.search) { const hints = this.hints?.(); if (hints) this.look(hints, this.namedOf(hints)); }
    if (!people.length) { this.want = []; this.stirs = false; // nobody here at all: the town tour (Eden), else nothing to direct
      const hints = this.hints?.(), v = this.viewsOf(hints);this.lastTick = tick;
      return v ? this.tourShot(wallSeconds, hints?.daylight ?? null, v.views.find(x => x.id === this.opening?.id) ?? null, renderRoots, v.tour) : null;
    }
    // VF1: WorldDirector decides what is worth watching and for how long (4x a second; cheap, no rays).
    if (wallSeconds - this.lastPick >= .25 || !this.choice || scenes?.turned) {
      this.lastPick = wallSeconds;
      // DIRECTOR2: speakingNow.since is on the performance.now() clock; the director's `now` is wall seconds.
      const hints = this.hints?.(), speaking = new Map<string, { thread: string; at: number; until: number }>(), perfNow = performance.now();
      if (hints) for (const [soulId, sp] of speakingNow) { const id = hints.soulEntity(soulId); if (id && frame[id]) { const at = wallSeconds - (perfNow - sp.since) / 1000; speaking.set(id, { thread: sp.thread, at, until: at + popupMs(sp.text ?? '') / 1000 }); } }
      const before = this.choice?.key;
      const carriers = hints?.carriers ?? [];
      // (#7010: the stage is told who speaks now, a line whose pop-up is still up; the last line of each Soul is kept for
      // good, so a close "held to the end of the line" was held its full 30 s on anyone who had ever spoken)
      if (this.stage) { const said = new Map<string, number>();
        if (hints) for (const [soulId, sp] of speakingNow) { const id = hints.soulEntity(soulId); if (id && frame[id] && speaksNow(sp, perfNow)) said.set(id, wallSeconds - (perfNow - sp.since) / 1000); }
        this.speaking = said; }
      // #10979: a Soul without its figure waits, while there is another or a place to film
      const landmarks = this.viewsOf(hints)?.landmarks ?? [], late = hints?.undrawn?.(), wait = this.waiting.now(people, late, landmarks.length > 0, wallSeconds), here = wait.size ? people.filter(id => !wait.has(id)) : people;
      const holding = hints?.holding?.();
      const bodies = people.map(id => directed(id, frame[id], records[id], carriers, hints?.water, holding));
      // #11377: behind the overview a scene is looked for that the camera can travel to
      const asleep = this.souls ? new Set(people.filter(id => this.souls!.get(id))) : undefined; // (#11099)
      this.up = bodies.some(b => !asleep?.has(b.id) && activityScore(b.activity).label !== 'sleeping'); if (this.overview && !this.leaving) { this.stirs = bodies.some(b => !asleep?.has(b.id) && awake(frame[b.id])); const fit = bodies.filter(b => !this.unfit(b, asleep)), stay = fit.filter(b => !this.walks(b, wallSeconds)); this.travels = new Set((stay.length ? stay : fit).map(b => b.id)); }
      const to = this.overview ? this.travels : null;
      this.want = late?.size ? wantedOf({ bodies, speaking, now: wallSeconds, landmarks }, late) : [];
      this.wait = wait; this.people = here; for (const id of wait) speaking.delete(id);
      // #6506: what Souls are doing together, from the world's published facts (none until the stage has loaded)
      const told = this.storiesFirst ? this.stage?.stories(withSouls(frame, records, this.souls), tick, dt, speaking, wallSeconds, !!hints?.past).filter(x => !x.members.some(id => wait.has(id))) ?? [] : [], stories = to ? told.filter(x => x.members.every(id => to.has(id))) : told;
      this.mine = new Set((hints?.mine?.() ?? []).filter(id => frame[id] && isSoul(records[id], id, this.souls) && !wait.has(id)));
      // #10979: whoever waited through the page's first picture waits for its Souls: the first of them who is awake and drawn is filmed at once, not after the view's hold
      // (#10946: the channels too are of those who can be filmed; of all of them, whomever the first move can go to)
      const film = wait.size ? bodies.filter(b => !wait.has(b.id)) : bodies;
      // (by itself Broadcast follows one scene, once the world's opening is over; `?director=stories` chooses in its own way)
      const alone = !this.storiesFirst && !to && wallSeconds >= this.stays, own = scenes?.wanted || alone ? scenes?.scenes({ bodies: film, speaking, saying: this.speaking, asleep, now: wallSeconds, landmarks: [], stories: told }, frame, records, tick, dt, !!hints?.past, alone) : null;
      // #10938: what one has the floor of, by the world's facts (not behind an overview, nor with a viewer's own channel)
      const floors = to || own && !own.followed ? null : this.stage?.floors?.(withSouls(frame, records, this.souls), speaking, wallSeconds, !!hints?.past, asleep).filter(x => !x.members.some(id => wait.has(id)));
      // (who has the floor of what they do together is filmed as such, within the scene)
      const floor = own?.followed && !own.opens && floors?.find(f => own.members.includes(f.focus) && f.members.filter(id => own.members.includes(id)).length > 1);
      // (somebody beside them speaks: that one, for a turn)
      const who = floor ? scenes!.beside(floor.members, own!.members, wallSeconds) : null;
      const stay = who ? { ...own!, focus: who, members: [who, ...own!.members.filter(id => id !== who)] } : floor ? { ...own!, key: 'floor:' + floor.id, label: 'floor', focus: floor.focus, members: [...floor.members].filter(id => frame[id]).slice(0, 6), phase: 'presenting', twoShot: false } : own;
      const go = wallSeconds < this.owed && here.some(id => awake(frame[id]));
      for (const [id, until] of this.shut) if (until <= wallSeconds) this.shut.delete(id);
      const pick = (landmarks: readonly TourView[]) => this.picker.choose({ ...(floors?.length ? { floors } : {}), mine: this.mine, shut: new Set(this.shut.keys()), waited: this.waiting.waited, asleep, awakeUnseen: [...wait].some(id => !asleep?.has(id)), bodies: to ? film.filter(b => to.has(b.id)) : film, speaking, saying: this.speaking, now: wallSeconds, landmarks, ...(to ? { behind: true } : {}), daylight: hints?.daylight ?? null, stories, ...(stay ? { stay } : {}),
        ...(this.stage && this.choice?.kind === 'subjects' && this.stage.closedOn?.(this.choice.key) ? { closed: true } : {}) });
      if (to) for (const id of speaking.keys()) if (!to.has(id)) speaking.delete(id);
      // (it is chosen once more when the overview has stood a second and the world is known better, and then kept)
      const once = !!this.overview?.since && !this.chosen && wallSeconds - this.overview.since >= 1; if (once) { this.chosen = true; this.picker.reset(); }
      if (!stay && wallSeconds < this.stays && this.choice?.kind === 'subjects' && frame[this.choice.focus] && this.refused !== this.choice.key) { /* it stays */ } else if (to && !once && this.choice?.kind === 'subjects' && (this.leaving || to.has(this.choice.focus))) this.picker.arrived(wallSeconds); else this.choice = pick(to ? [] : landmarks);
      if (go) { this.owed = -Infinity; if (this.choice?.kind === 'landmark') { this.picker.reject(this.choice.key, wallSeconds, true); this.choice = pick([]) ?? pick(landmarks); } }
      if (this.choice?.key !== this.refused || this.choice && this.picker.free(this.choice, wallSeconds)) this.refused = null; // (#10945: or its refusal is over, as they have begun something)
      if (this.choice?.key !== before) { const cuts = ((globalThis as unknown as { __soulsBroadcastCuts?: { t: number; key: string; label: string }[] }).__soulsBroadcastCuts ??= []); cuts.push({ t: Date.now() / 1000, key: this.choice?.key ?? '', label: this.choice?.label ?? '' }); if (cuts.length > 400) cuts.shift(); }
    }
    const choice = this.choice;
    if (!choice) return null;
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
      // (#12020: a view on screen is filmed to its end, also when its Souls have moved and it is offered no more: the tour would go somewhere else)
      const prefer = v.views.find(x => x.id === choice.landmark.id) ?? (this.viewOn === choice.since ? choice.landmark : null);
      // #6511: a bridge, and with the director's stories on any view, films the director's view (the tour's moves of it),
      // not one the tour draws instead: the director keeps the views' rhythm and that none repeats in the quiet world. #10945: so does a
      // view while somebody does something: the tour would draw an empty place
      if ((choice.bridge || choice.near || this.storiesFirst) && prefer) {
        const kept = this.viewTours.get(prefer.id), on = this.viewOn === choice.since;
        const moved = !kept || viewLeft(kept.at, prefer);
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
    const ridden = frame[focus] && records[focus]?.body?.family !== 'floater' ? ridingCarrier(frame[focus].p, this.hints?.().carriers ?? [], frame[focus].state?.seatIn) : null;
    // (C21 fix round: while the planner films, a Soul getting on a ride is a switch to the ride shot, a cut: it waits
    // MIN_CUT after the last cut on screen, and the planner films the rider meanwhile)
    // (a small ride that has stood for a while is no ride until it goes on: the planner films who sits on it)
    if (ridden && !this.halted(ridden, focus, wallSeconds, this.stayed) && !(this.stage?.filming && !this.stayed && wallSeconds - this.cutClock < MIN_CUT)) { this.lastTick = tick; this.opening = null; this.blank = null;
      this.framing = { path: 'ride', id: choice.key, cut: false, key: choice.key, why: 'ride', tier: choice.tier ?? null, souls: [focus], move: 'drift' };
      // (#12140: another ride is a new shot, though the last was one too: its place is looked for anew)
      const goes = this.goesOn(ridden), entered = !goes && !this.stayed;
      let pose = this.riderShot(ridden, frame[focus].p, wallSeconds, movementDt, renderRoots, tick * dt, () => futureOf(this.hints?.().chunks ?? [], focus, tick, dt));
      // (its first place is still looked for: the picture on screen stands for these few)
      // (#12140: a picture of another ride goes on with that ride meanwhile)
      if (!pose) { this.framing = this.rundownHeld(); const r = this.ride as typeof this.ride, last = this.goingOn(ridden);
        return { pose: last ? riderPose(last, r!.azimuth, r!.near) : this.onScreen!, shot: `${choice.label}:ride-side`, held: true as const }; }
      // (#10945: from a side the rider is seen from; from none, shut in, the picture on screen stands and somebody else is chosen)
      const ride = this.ride as typeof this.ride;
      if (entered && ride && !ride.small && this.onScreen) {
        const hides = (p: CameraPose) => this.indoors(frame[focus].p, p.target, p.position) < Infinity || this.blocked({ eye: p.position as Vec3, look: p.target as Vec3, fov: p.fov }, [focus], frame, aspect, wallSeconds, renderRoots, true) === 'hidden';
        if (hides(pose)) { const to = riderAzimuths(ride.azimuth).find(a => !hides(riderPose(ridden, a)));
          if (to === undefined) { broadcastLog('shut', choice.key); this.lost(focus, wallSeconds); this.stay?.giveUp(wallSeconds); this.picker.reject(choice.key, wallSeconds); this.lastPick = -Infinity; this.ride = null; this.framing = this.rundownHeld(); return { pose: this.onScreen, shot: `${choice.label}:shut`, held: true as const }; }
          ride.azimuth = to; pose = riderPose(ridden, to); }
      }
      if (this.stayed && this.ride) this.framing = { ...this.framing, id: `${choice.key}|ride|${this.ride.n ?? 0}`, cut: !!this.ride.cut };
      else if (this.ride?.cut) this.framing = { ...this.framing, cut: true };
      if (!ride?.small) this.stage?.rode?.(pose.position as Vec3, pose.target as Vec3, frame[focus].p, wallSeconds, goes && !this.ride?.cut);
      return { pose, shot: `${choice.label}:ride-side` }; }
    this.ride = null;
    // (#10946: a plain view gives way to the planner's own shot in its first moments; after that it is a whole shot)
    const plainly = () => { if (!scenes || wallSeconds >= (on()?.plain ?? -Infinity)) return null; const plain = scenes.plainShot(choice, frame, wallSeconds, renderRoots, aspect, dt); if (plain) this.lastTick = tick; return plain; };
    { const stair = scenes?.stairShot(choice, wallSeconds); if (stair) { this.lastTick = tick; return stair; } }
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
      // (#12300: nor does one picture of the scene Broadcast follows stand for ever)
      if (scenes?.angleDue(wallSeconds)) { this.begunAnew = false; const was = this.rundownHeld(), p = view?.position; if (p && was?.path === 'planner') for (const id of new Set([choice.focus, ...was.souls])) this.stage.screen(id, [p[0], p[1], p[2]], wallSeconds + EMPTY.rest / 2); }
      // (#10945: another side is another place, for everybody in the picture)
      if (this.picker.turns !== this.turnsSeen) { this.turnsSeen = this.picker.turns; this.begunAnew = false; const p = view?.position; if (p && this.framing?.path === 'planner') for (const id of new Set([choice.focus, ...this.framing.souls ?? []])) this.stage.screen(id, [p[0], p[1], p[2]], wallSeconds + EMPTY.rest / 2); }
      const anew = on() ? on()!.anew > -Infinity : this.picker.anew, told = anew ? { ...choice, returning: true as const } : choice;
      if (anew && !this.begunAnew) this.stage.leave(); this.begunAnew = anew;
      if (this.over && !this.stage.arriving) this.stage.arriving = 'choosing'; // (#11377: from its first picture on, or that one sets a lens of its own)
      const film = () => this.stage!.shot(told, { id: focus, entities: on() ? only(frame, choice.members) : withSouls(frame, records, this.souls), nearby: frame, chunks: this.hints?.().chunks ?? [], past: !!this.hints?.().past, tick, dt, step: movementDt, fov: PLANNER_FOV, shown: view?.fov, aspect, roots: renderRoots }, eye, look, wallSeconds, this.cutClock, kind => ROUTE[kind] === 'new', this.speaking, this.rundown.list.slice(-2), this.mine, choice.story?.key);
      let out = film();
      if (this.overview && out && out !== 'reject' && 'round' in out) { this.stage.refuse(); out = film(); }
      if (out && out !== 'reject' && 'round' in out) {
        // #6577: a move round the story; none clear: refused, and the stage gives its wide this frame
        const moving = this.roundShot(choice, out, frame, tick, wallSeconds, renderRoots);
        if (moving) return moving;
        this.stage.refuse(); this.round = null; this.tracker.reset();
        out = film();
      }
      // #10938: from near who has the floor; with no place for it the page films them as anybody else
      while (out && out !== 'reject' && 'near' in out && out.near) {
        const near = this.nearShot(choice, { ...out, near: out.near }, frame, tick, wallSeconds, aspect, renderRoots);
        if (near) return near;
        out = this.stage.unread(wallSeconds) ? film() : 'reject';
      }
      // (#10945: a cut to a picture with something right before the lens isn't shown: from another place at once, twice at most)
      const rides = choice.key.startsWith('ride:');
      for (let n = 0, was: Vec3 | null = null; n < 2 && out && out !== 'reject' && 'pose' in out && out.pose.cut; n++) {
        const q = out.pose; if (!rides && was && Math.hypot(q.eye[0] - was[0], q.eye[1] - was[1], q.eye[2] - was[2]) < 1) break;
        const why = this.blocked(q, out.souls.length ? out.souls : [out.lead], frame, aspect, wallSeconds, renderRoots, rides); if (!why) break;
        // (nor one of a rider nobody sees: from no other place either, and the ride isn't shown for a while)
        if (why === 'hidden' && n) { broadcastLog('shut', choice.key); this.lost(focus, wallSeconds); out = 'reject'; break; }
        broadcastLog('blocked', choice.key); was = [q.eye[0], q.eye[1], q.eye[2]]; this.stage.screen(choice.focus, was, wallSeconds + EMPTY.rest); this.stage.leave(); out = film();
      }
      // (#12300: refused right after a cut: the picture that has just come stands first)
      if (out === 'reject' && on()?.auto && this.onScreen && this.rundownHeld()?.key === choice.key && wallSeconds - this.cutClock < EMPTY.stands) { this.lastTick = tick; this.framing = this.rundownHeld(); return { pose: this.onScreen, shot: `${choice.label}:refused`, held: true as const }; }
      if (out === 'reject' && on()) { broadcastLog('reject', choice.key); scenes!.elsewhere(wallSeconds); }
      // (#10945: still busy: from another side, as `picker.turns` says in the next frame)
      // (and from this place none of those in the picture for a while, whoever of them comes next)
      else if (out === 'reject') { const p = this.onScreen?.position, goes = !(rides && this.shut.has(choice.focus)) && this.picker.goesOn(choice, wallSeconds); if (p && view) for (const id of new Set([choice.focus, ...this.framing?.souls ?? []])) this.stage.screen(id, [p[0], p[1], p[2]], wallSeconds + EMPTY.rest / 2);
        if (goes) { broadcastLog('goes-on', choice.key); this.lastPick = -Infinity; } else { broadcastLog('reject', choice.key); this.picker.reject(choice.key, wallSeconds); this.lastPick = -Infinity; this.refused = choice.key; } }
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
        return { pose: { position: [q.eye[0], q.eye[1], q.eye[2]], target: [q.look[0], q.look[1], q.look[2]], fov: q.fov } as CameraPose, shot: `${choice.label}:${b.kind}:${q.shot}${out.move ? '+' + out.move : ''}`, planned: { shot: q.shot, reason: q.reason, high: q.high, cut: q.cut } as PlannedMark };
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
  /** #10938: who has the floor, or the few round them, from the first near place they can be seen from: nothing of the drawn scene and no body before
   *  them, and a picture `watchEmpty` lets stand. One place for the whole shot. */
  private nearOn: { beat: unknown; pose: FacePose } | null = null;
  private nearShot(choice: DirectorChoice & { kind: 'subjects' }, s: StageShot & { near: NonNullable<StageShot['near']> }, frame: Record<string, SampledEntity>, tick: number, now: number, aspect: number, roots: readonly THREE.Object3D[]) {
    const cut = this.nearOn?.beat !== s.beat;
    if (cut) {
      this.rendered.prepare(roots);
      const pose = this.rendered.evaluate(() => this.stage!.facePose(s.near, aspect, (q, as) => this.rendered.clear(q, .4) && !this.lookAt({ position: as.eye, target: as.look, fov: as.fov }, s.souls, frame, aspect, true).looked, (q, p) => this.rendered.reach(q, p)));
      broadcastLog(pose ? 'near' : 'near-none', choice.key);
      if (!pose) return null;
      this.nearOn = { beat: s.beat, pose };
    }
    const { eye, look, fov } = this.nearOn!.pose;
    this.round = null; this.lastTick = tick; this.opening = null; this.blank = null; this.staged = s.lead; this.lastBeat = null;
    this.framing = { path: 'planner', id: `${choice.key}|near|${s.beat.why}`, cut, key: choice.key, why: choice.why ?? s.beat.why, tier: choice.tier ?? null, ask: s.beat.wide ? 'W' : 'C', beat: s.beat.why, souls: s.souls, move: 'still' };
    return { pose: { position: [...eye], target: [...look], fov } as CameraPose, shot: `${choice.label}:near`, planned: { shot: 'near', reason: 'near', high: false, cut } };
  }
  /** #6505: a held view is the framing already open (no record of its own). */
  rundownHeld(): Framing | null { return this.rundown.current; }
  /** The ride shot (see riderPose): a clear side is picked on entry and re-checked once a second against the drawn
   * scenery (hills, trees, buildings near a low basket); a blocked side cuts to the next clear one. */
  private riderShot(c: CarrierPose, rider: readonly number[], wallSeconds: number, step: number, renderRoots: readonly THREE.Object3D[], clock: number, future: () => readonly number[]): CameraPose | null {
    // (#12194: straight from one ride to another, from a small one too: the new shot's first picture is a cut)
    const same = this.goesOn(c), from = this.rode === this.pictures - 1 && !!c.id && !!this.ride?.of && this.ride.of !== c.id, small = this.smallRide(c, rider, wallSeconds, clock, renderRoots, future); if (small) return small === 'soon' ? null : small;
    const head = [rider[0], rider[1] + 1.6, rider[2]];
    let prepared = false, anew = false;
    const clear = (azimuth: number, near = this.ride?.near ?? 1) => { if (!prepared) { this.rendered.prepare(renderRoots); prepared = true; }
      const eye = riderPose(c, azimuth, near).position, free = () => sees(eye, head, rider);
      // (#10946: looking for another side asks for many places in one picture: no walk of the scene for each)
      return anew ? this.rendered.drawn(free) : this.rendered.evaluate(free); };
    const stands = (eye: readonly number[], head: readonly number[], rider: readonly number[]) => this.rendered.clear(eye, .8) && this.indoors(rider, head, eye) === Infinity;
    const sees = (eye: readonly number[], head: readonly number[], rider: readonly number[]) => stands(eye, head, rider) && this.rendered.reach(eye, head) >= Math.hypot(eye[0] - head[0], eye[1] - head[1], eye[2] - head[2]) - .6;
    // (#12140: the camera goes along with the ride: whether it would stand in something, or in a house, by the next look at its place; live the world has told about .6 s of its way, the rest is straight on)
    let f: readonly number[] | null = null;
    const soon = (azimuth: number, by = 1.1) => { const told = f ??= future(); let k = told.length - 4; while (k > 0 && told[k] > by + .05) k -= 4;
      const go = (p: readonly number[]) => k < 0 ? p : p.map((v, i) => v + (told[k + 1 + i] - rider[i]) * by / told[k]), eye = go(riderPose(c, azimuth, this.ride?.near ?? 1).position);
      const free = () => stands(eye, go(head), rider); return anew ? this.rendered.drawn(free) : this.rendered.evaluate(free); };
    const ago = (azimuth: number) => this.stage?.ago?.(riderPose(c, azimuth).position as Vec3, wallSeconds) ?? Infinity;
    if (!this.ride || !same) { const r = this.rode === this.pictures - 1 ? this.ride : null, hold = this.onScreen && !this.stayed, w = this.awaits && this.awaits.of === c.id && wallSeconds - this.awaits.last < 1 ? this.awaits : null;
      // (the ride of the picture on screen, which goes on with it meanwhile; and how fast it goes)
      const other = this.goingOn(c), by = other && r!.at && step > 0 ? other.p.map((v, i) => (v - r!.at![i]) / step) : [0, 0, 0]; if (other) r!.at = other.p;
      // (a side that is free and stays so is waited for, RIDE_LOOKS s at most; and a ride's picture stands RIDE_LEAST s before another ride's comes: neither once its own place is not free, or will not be in .3 s)
      if (hold && w && wallSeconds - w.look < .1) { w.last = wallSeconds; return null; }
      const since = w?.since ?? wallSeconds, wait = () => { this.awaits = { of: c.id, since, last: wallSeconds, look: wallSeconds, from: from || w?.from }; return null; };
      const least = !!other && wallSeconds - (r!.from ?? -Infinity) < RIDE_LEAST, more = hold && since > -Infinity && (least || wallSeconds - since < RIDE_LOOKS) && (!other || (() => {
        const sat = other.p.map((v, i) => v + (r!.sits?.[i] ?? 0)), eye = riderPose(other, r!.azimuth, r!.near).position, on = (p: readonly number[], up = 0) => p.map((v, i) => v + by[i] * .3 + (i === 1 ? up : 0));
        this.rendered.prepare(renderRoots); prepared = true; return this.rendered.drawn(() => sees(eye, [sat[0], sat[1] + 1.6, sat[2]], sat) && stands(on(eye), on(sat, 1.6), sat)); })());
      if (more && least) return wait();
      anew = prepared || !!w; const e = rideEntry(c.yaw, this.rideSide, clear, ago, soon); anew = false; if (more && !e.good) return wait();
      this.awaits = null; this.rideSide = e.next; this.ride = { azimuth: e.azimuth, checked: wallSeconds, from: wallSeconds, at: c.p, of: c.id, ...(r || from || w?.from ? { cut: true } : {}) }; }
    else {
      const staying = this.stayed; anew = true; if (staying) this.stay!.rideAnew(this.ride, wallSeconds, s => clear(s.azimuth, s.near), (a, b) => { const p = riderPose(c, a.azimuth, a.near).position, q = riderPose(c, b.azimuth, b.near).position; return this.rendered.drawn(() => this.rendered.reach(p, q)) >= Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) - .05; });
      // (#10946: left in the middle of such a move, or nearer: automatic has its ordinary ride again, from a side that is clear)
      else { const left = !!this.ride.move || (this.ride.near ?? 1) !== 1; this.ride.cut = left; if (left) { this.ride.move = null; this.ride.near = undefined; this.ride.checked = -Infinity; this.ride.from = wallSeconds; } }
      anew = false;
      if (!this.ride.move) this.ride.azimuth += RIDER_DRIFT * Math.max(0, Math.min(.1, step));
      // (looked at once a second; where it will not be free for so long, five times, and it is left just before that)
      if (wallSeconds - this.ride.checked >= (this.ride.edge ? .2 : 1)) { const stood = wallSeconds - this.ride.checked; this.ride.checked = wallSeconds;
        // (while the page stood still nobody saw this side)
        if (stood > 3 && stood < Infinity) this.ride.turned = Math.max(this.ride.from ?? -Infinity, this.ride.turned ?? -Infinity) + stood;
        const free = clear(this.ride.azimuth); this.ride.edge = free && !staying && !soon(this.ride.azimuth);
        const on = free && (!this.ride.edge || soon(this.ride.azimuth, .3));
        // (#10946: stayed on, a post before the rider for a moment is no reason; for 3 s it is, and it goes to another side its own way)
        if (staying) this.stay!.rideBlocked(this.ride, wallSeconds, !free);
        // (#11457: the picture jumps to the other side: a cut)
        else if (!on) { const sides = riderAzimuths(this.ride.azimuth - Math.PI / 2), good = sides.filter(a => clear(a) && soon(a)), to = good.find(a => soon(a, 2.2)) ?? good[0] ?? (free ? undefined : sides.find(a => clear(a))); if (to !== undefined) { this.ride.azimuth = to; this.ride.cut = true; this.ride.from = wallSeconds; this.ride.edge = false; } }
        // (#12300: nor does one picture of a ride in the scene that is followed stand for ever: the other side, a cut, where it is free and stays so; else asked again in 3 s)
        else if (this.stay?.staying?.auto && wallSeconds - Math.max(this.ride.from ?? -Infinity, this.ride.turned ?? -Infinity) >= RIDE_TURN) { const at = this.ride.azimuth, to = riderAzimuths(at - Math.PI / 2).find(a => Math.cos(a - at) < .5 && clear(a) && soon(a) && soon(a, 2.2));
          if (to === undefined) this.ride.turned = wallSeconds - RIDE_TURN + 3; else { this.ride.azimuth = to; this.ride.cut = true; this.ride.from = wallSeconds; this.ride.edge = false; } } }
    }
    this.ride.sits = c.p.map((v, i) => rider[i] - v);
    return riderPose(c, this.ride.azimuth, this.ride.near);
  }
  /** #12140: the ride the picture on screen is of, while the first place of another (`c`) is waited for; none after a view. */
  private goingOn(c: CarrierPose): CarrierPose | null {
    const r = this.ride; return r && this.rode === this.pictures - 1 && !r.small && r.of && r.of !== c.id ? this.hints?.().carriers?.find(x => x.id === r.of) ?? null : null;
  }
  /** Whether a small ride has stood still for NEAR.halt s, and for as long in the shot of it that is on: it is no ride then until it
   *  goes on. A viewer who stays with that shot keeps it; one who stays with the planner's keeps that. */
  private halted(c: CarrierPose, who: string, now: number, staying: boolean): boolean {
    const h = this.halt, moved = !!h && Math.hypot(c.p[0] - h.p[0], c.p[1] - h.p[1], c.p[2] - h.p[2]) > NEAR.stir;
    if (!h || h.of !== c.id || h.who !== who || moved || now < h.since) this.halt = { of: c.id, who, p: [...c.p], since: now, small: h?.of === c.id && h?.small || false };
    const on = this.ride?.of === c.id ? this.ride : null; this.halt!.small ||= !!on?.small;
    return !(staying && on) && this.halt!.small && now - Math.max(this.halt!.since, on ? this.rideFrom : -Infinity) >= NEAR.halt;
  }
  /** (a picture without its rider or without the ride says nothing) */
  private gotOff(e: SampledEntity | undefined, carriers: readonly CarrierPose[]) { const h = this.halt; if (h && e && carriers.some((c) => c.id === h.of) && ridingCarrier(e.p, carriers, e.state?.seatIn)?.id !== h.of) this.halt = null; }
  /** Whether the ride on screen is this one: by its name, else by where it was a picture ago. */
  private sameRide(c: CarrierPose): boolean {
    const r = this.ride; if (!r) return false;
    return c.id && r.of ? r.of === c.id : !(r.at && Math.hypot(c.p[0] - r.at[0], c.p[1] - r.at[1], c.p[2] - r.at[2]) > 3);
  }
  /** Whether the shot of this ride goes on: the picture before this one was of it (counted in pictures: a page that stood still for seconds cuts nothing). */
  private goesOn(c: CarrierPose): boolean { return this.sameRide(c) && (!!this.ride!.small || this.rode === this.pictures - 1); }
  /** The ride a good first place is waited for, since when, and when it was asked and looked for last. */
  private awaits: { of?: string; since: number; last: number; look: number; from?: boolean } | null = null;
  /** How many pictures were asked for, and which was the last with a ride in it. */
  private pictures = 0; private rode = -1;
  private halt: { of?: string; who: string; p: readonly number[]; since: number; small: boolean } | null = null;
  /** Whether a place at `eye` is under a roof as whoever is filmed is, or in the open as they are: through a window nobody is well seen. */
  sameSide(who: readonly number[], eye: readonly number[]): boolean { const m = this.space?.map; return !m?.roomAt || !!m.roomAt(who[0], who[1] + 1, who[2]) === !!m.roomAt(eye[0], eye[1], eye[2]); }
  /** How far from `a` towards `b` (m) a room begins that whoever is filmed is not in, by the map of open space; Infinity: none. */
  private indoors(who: readonly number[], a: readonly number[], b: readonly number[]) {
    const m = this.space?.map; if (!m?.roomAt) return Infinity; const own = m.roomAt(who[0], who[1] + 1, who[2]);
    const d = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]), n = Math.ceil(d / .3);
    for (let k = 0; k <= n; k++) { const u = n ? k / n : 0; const at = m.roomAt(a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u); if (at && at !== own) return Math.max(0, d * u - .3); }
    return Infinity;
  }
  /** A ride that is small as drawn is filmed from near, on the open street (camera/ride-near.ts); 'soon': its first place is still looked for; null: it is big, or nobody knows. */
  private smallRide(c: CarrierPose, rider: readonly number[], now: number, clock: number, roots: readonly THREE.Object3D[], future: () => readonly number[]): CameraPose | 'soon' | null {
    const r = this.ride, jumped = !!r?.at && Math.hypot(c.p[0] - r.at[0], c.p[1] - r.at[1], c.p[2] - r.at[2]) > 3, same = this.sameRide(c), known = same ? r!.small : undefined;
    const stays = () => { if (r && same) { r.at = c.p; r.of = c.id; } return null; }; if (!same) this.rideFrom = now;
    // (a size once known stays, whatever pictures the page misses; one nobody could say is asked for again now and then)
    if (same && !known && !(this.unsized !== null && now - this.unsized >= NEAR.ask)) return stays();
    const size = known ? known.size : drawnSize(roots, c.p); if (!known) this.unsized = size ? null : now;
    if (!size || nearBy(size) === null) { if (r?.small) { this.ride = null; return null; } return stays(); }
    // (known only now: the shot from far off has a shot's time first)
    if (same && !known && now - this.rideFrom < NEAR.cut) { this.unsized = now; return stays(); }
    const was = known ? jumped ? movedOn(known) : known : same || c.id && r?.of ? unplaced(size, now, (r!.n ?? 0) + 1) : null, dr = this.rendered, whole = !this.onScreen, point = (b: readonly number[]) => ({ x: { p: b, points: [b] } });
    const next = () => rideNear(was, size, wayOf(c.p, rider, future()), c.yaw, now, clock, this.stayed || (this.stay?.staying?.auto ? RIDE_TURN : false), this.rideSide,
      { clear: (p, m) => dr.clear(p, m), reach: (a, b) => dr.reach(a, b), sees: (a, b) => dr.seen({ position: a } as unknown as CameraPose, ['x'], point(b) as never) === 1, indoors: (a, b) => this.indoors(rider, a, b) }, whole);
    // (what is drawn is listed anew once a second, on a picture of its own; the ride waits for that one before its first place is looked for)
    const looks = looksNow(was, now), lists = looks && (!r || jumped || now - this.rideListed >= 1 || now < this.rideListed);
    if (lists) { dr.prepare(roots); this.rideListed = now; if (!whole) { const small = was ?? unplaced(size, now); small.cut = false; this.ride = { azimuth: small.place?.azimuth ?? 0, checked: now, n: small.n, cut: false, small, at: c.p, of: c.id }; return small.place && !jumped ? nearShot(small, c.p) : 'soon'; } }
    const small = looks ? dr.drawn(next) : next();
    if (small.place && !was?.place) this.rideSide = (this.rideSide + 1) % 8;
    this.ride = { azimuth: small.place?.azimuth ?? 0, checked: now, n: small.n, cut: small.cut, small, at: c.p, of: c.id };
    return small.place ? nearShot(small, c.p) : 'soon';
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
