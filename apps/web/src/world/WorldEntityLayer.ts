import type { HeldEntry } from '../people/held-entry.ts';
import { heldMeshBounds, type HeldPicture } from '../people/held-projection.ts';
import { holdOf } from '../people/held-hold.ts';
import { heldKindOf, entityId, isBox, type HeldKind } from '../v2-engine/held-kind.ts';
import { kindEntriesGeneration } from '../v2-engine/kind-entries.ts';
import type { SeatTurn } from '../v2-engine/seat-turns.ts';
import type { Made, PastThings } from '../v2-engine/history-feed.ts';
import {handActuatorFrame,knockContacts,opPoint,HAND_REACH_SECONDS,LOCK_TURN_SECONDS,type HandActuatorMotion} from '../people/social/hand-motion.ts';
import {lockPose, paletteTint, applyLook, looksNow, keptAwake} from '../gen-mesh/vocab-look.ts';
import { drawnMove, still } from '../v2-engine/drawn-frame.ts';
import { drivenThings } from '../v2-engine/driven-things.ts';
import { firstStep, handStep } from '../v2-engine/hand-step.ts';
import type { LayerLike } from '../v2-engine/world-state.ts';
import {frozenMatrixWorld} from '../rendering/FrozenMatrixWorld.ts';
import { comesNew } from '../rendering/newly-come.ts';
// The entity world's picture (spec <eden4>/28 §8): terrain baked from the
// same ground recipe the server uses, water, a horizon ring, and one mesh per
// placed entity drawn from its def. Diffs arrive over the hub as
// `{type:'edge', kind:'world-diff'}`; one thing placed on its own drops in (0.6 s).
// Inactive (and invisible) on worlds that have no entity layer.
import { noteModeration, noteSnapshotVersion } from '../account/moderation-hidden.ts';
import { godFeature, isFlagDef } from '../god-ui/features.ts';
import { loadSnapshot } from './snapshot-wire.ts';
import { snapshotModel } from './snapshot-model.ts';
import { fixTerrain, fixedTerrain, oldViews, streamScene, streamSceneAsked } from '../v2-engine/source/scene-offer.ts';
import type { StreamSnapshot } from '../v2-engine/source/stream-scene.ts';
import type { SheetGround } from '../v2-engine/source/sheet-ground.ts';
import type { SnapshotDecoder, SnapshotDelta } from './snapshot-delta.ts';
import * as THREE from 'three';
import { TILE_M, TILE_N, Terrain, groundForTile, heightAt, waterLevelAt, type Ground } from '@souls/ground';
import { WorldModel, stableStringify, CAN_OPENING, CAN_ROSE, CUP_RIM, KETTLE_OPENING, KETTLE_SPOUT, KETTLE_SPOUT_ANGLE, KETTLE_SWITCH, SPOUT_SPEED, cupSteam, spoutSpeed, isKettleDef, isTeaCupDef, kettleHeat, spoutRun, keptBehindDoor, type Def, type Entity, type StoredDef } from '@souls/world-compiler';
import { GENERATORS, expandKitProgram } from '@souls/generators';
import {buildKit} from '../gen-mesh/kit.mesh.ts';
import {isSprayShape} from '../fx/water.ts';
import { meshFor, type MeshBuilder, type MeshCtx } from '../gen-mesh/index.ts';
import { makeRoom } from '../gen-mesh/ecology.mesh.ts';
import { letGoFaces } from '../gen-mesh/kits/slide.ts';
import { keepFewSignPictures, letGoPictures } from '../gen-mesh/kits/sign.mesh.ts';
import { keepFewFacePictures } from '../gen-mesh/faces.ts';
import { builtWaiting, clearBuildingPrefetch, dropBuilt, keepFewBuildings, prefetchBuilding, releaseBuildingWorkersWhenIdle } from '../gen-mesh/building.mesh.ts';
import { buildSliceMs, nextTask } from '../start/next-task.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { roll, type Rolled } from '../gen-mesh/rolling.ts';
import { drawnWays } from '../people/way-gone.ts';
import { animate, atWater, glowKind, hasMotion, isBoat, quantizeGlow, steadyGlowAt, syncLightGlow } from '../gen-mesh/motion.ts';
import { letGo, type LetGo } from '../gen-mesh/afloat.ts';
import { hasFlames } from '../fx/flames.ts';
import {lightDiffAhead} from './light-diff-clock.ts';
import {wateringDiffAhead} from './watering-diff-clock.ts';
import {defLights,isStrand} from '../light/WorldNightLights.ts';import {lampLights} from '../v2-engine/own-lights.ts';
import {pourJets, spoutJets, waterJets} from '../fx/water-jets.ts';
import {setSteam, steam} from '../fx/steam.ts';
import {LateGivenOff} from '../fx/given-off-late.ts';
import type {GivesOffDef} from '../fx/given-off.ts';
import {EDEN_WATER_DAYLIGHT} from '../light/eden-water-readability/daylight.ts';
import {isGrowingDef, plantGroup, plantLookOf, posePlants, type PlantGroup, type PlantLook} from '../fx/plant-growth.ts';
import {itemDiffAhead} from './item-diff-clock.ts';
import {ropeSwing,swinging} from '../gen-mesh/struck-swing.ts';
import {beginOpeningMotion,stepOpeningMotion,type OpeningMotion} from '../things/opening-motion.ts';
import { EntityInstancer, instanceable } from '../drawing/EntityInstancer.ts';
import { flatsOn, landGoesOn, plainBeyond } from '../gen-mesh/beyond.ts';
import { terrainColorFor, terrainColorDeferred, groundRealismFor, horizonBaseFor } from '../gen-mesh/ground-palette.ts';
import { ownShare } from '../gen-mesh/own-ground.ts';
import { OWN_GROUND, bareOwnGround } from '../gen-mesh/own-ground-shader.ts';
import { mottleSector } from '../gen-mesh/terrain-mottle.ts';
import { edgePaint } from '../gen-mesh/areas.mesh.ts';
import { weather } from '../gen-mesh/thing-wear.ts';
import { viewPast } from '../atmosphere/sky-depth.ts';
import { applyWorldRealism } from '../ground/WorldEdenRealism.ts';
import { stepSurfaceKit } from '../ground/WorldEdenSurfaceKit.ts';
import { seaMurk, waterMaterial, waterMesh } from '../gen-mesh/water.ts';
import { assetUrl, loadAsset } from '../gen-mesh/gltf-assets.ts';
import { modelLoads, PHONE_TIGHT_LOADS } from '../gen-mesh/model-loads.ts';
import { assetBytes } from '../start/asset-bytes.ts';
import { noteUploadSizes } from '../start/cdn-assets.ts';
import { covered, dropLate, eagerShas, lateModels, planEager, planLate } from '../gen-mesh/lazy-assets.ts';
import { waitingThings } from '../rendering/look/first-names.ts';
import { browserNearBuild, progressiveNearM, type NearBuild } from '../drawing/quality-tier.ts';
import type { HeldBudget } from '../drawing/held-budget.ts';
import type { AheadLayer } from '../drawing/near-part.ts';
import { fills, hangs, HANGS, type RoomHere } from './hangs-near.ts';
import { contextStamp } from '../places/context-stamp.ts';
import { arrivalMark, arrivalOver, liveOver } from '../start/arrival-marks.ts';
import { computeVertexNormals } from '../gen-mesh/fast-geometry.ts';
import { entityArrivalPose } from '../camera/entity-arrival.ts';
import { placeBox, standing } from '../camera/places.ts';
import type { worldArrivalPose } from '../camera/arrival-shot.ts';
import { keySeen, shapeWedgeDistance, viewFirst, viewWedge, type ViewWedge } from '../camera/arrival-view.ts';
import type { PublicSite } from '../things/WorldBuildSites.ts';
import { LateBuildSites, SITE_REFINEMENT } from '../things/build-sites-late.ts';
import { GroundCover, coverSetting } from '../gen-mesh/ground-cover.ts';
import { isRideBalloonDef, rideMotionDef } from '../gen-mesh/kits/ride-balloon.ts';
import { isRideCarrierDef, carrierIdOf, hasOwnCars } from '../things/ride-carriers.ts';
import { holdRainbow, isRainbowDef } from '../atmosphere/rainbow-things.ts';
import {WorldEntityStairs,pendingStairDiff} from '../ground/WorldEntityStairs.ts';
import { ScatterPools } from '../drawing/ScatterPools.ts';
import { MotionInstancer } from '../drawing/MotionInstancer.ts';
import type { StreamRing } from '../drawing/StreamRing.ts';
import { groundTime, type Heights } from '../v2-engine/ground-time.ts';
import type { GroundHost, GroundMaker } from '../ground/ground-maker.ts';
import type { Colourer, FarGround } from '../ground/FarGround.ts';
import { COLOURS_LATE_MS, LAND_BEYOND_M, blocksOf, landIn, landOfTiles, largeGround } from '../ground/ground-size.ts';
import { landBeyond } from '../ground/land-beyond.ts';
import { loadAlone } from '../start/quietly.ts';
/** #6812: a thing's yaw axis. */
const UP = new THREE.Vector3(0, 1, 0);
/** #8444: how far (m) a seat may be from a moving part, as built, and still ride it (a see-saw's seat is 2 cm over its plank). */
const SEAT_ON_PART_M = 0.15;
/** #11201: and how far (m) it is over that part's underside at the least: what hangs above a seat (a furled sail) or lies over a sleeper (a cover) carries nobody. */
const SEAT_OVER_UNDERSIDE_M = 0.02;
/** #11612: how far (m) it is beside that part at the most, each corner of the part taken as built (an armchair's back is 0.29 m behind its seat; a car's door 0.44 m beside the driver's, and the box above, of a door that stands open, reaches over it). */
const SEAT_BESIDE_PART_M = 0.3;

export type EntitySnapshot = { contract: string; worldId: string; seq: number; counter?: number; seed?: string; constants: WorldModel['constants']; state: WorldModel['state']; ground: Ground; defs: StoredDef[]; entities: Entity[]; tiles: Record<string, string>; assetBytes?: Record<string, number>; builds?: PublicSite[]; buildsRev?: number; now?: number };
/** #8364 `handed`: the things this diff takes into a hand or sets down from one, drawn there and gone at once (no drop or
 *  rise): the hand has them the moment the layer has not, and the other way round (#8850: on the frame itself, `hands`).
 *  `glides`: what the world itself moves (on a load that is carried), which goes to its new place until the next look.
 *  `at`: when the page made it (ms, its own clock). */
type DiffMsg = { type: 'edge'; kind: 'world-diff'; seq: number; at?: number; handed?: string[]; inPlace?: string[]; glides?: string[]; diff: { upserts: Entity[]; removes: string[]; defs: StoredDef[]; tiles: string[]; world?: Partial<WorldModel['state']> }; ground?: Ground; defs?: StoredDef[] };

const SECTOR_TILES = 4;              // 4×4 tiles (256 m) per terrain mesh
const TERRAIN_STEP = 2;              // metres between terrain vertices in the picture
const WATER_SINK_M = 0.03;          // still water drawn this far below its level (no z-fighting with a rim at the level)
/** One thing placed on its own drops in from DROP_M over its place, at DROP_SCALE of its size: seen near its place from the
 *  first picture, and standing after EASE_IN_S. Whatever else an edit changes (a move, another colour, many things at
 *  once) is as the world has it in the first picture. Drawing only: a thing is in the world from the diff on. */
const EASE_IN_S = 0.6, EASE_OUT_S = 0.6, DROP_M = 3, DROP_SCALE = 0.5;
/** What the world itself moves comes to the page's looks place by place: it goes on at an even pace until the next one, a
 *  little longer than the longer of the last two times between looks (ms), so that it does not stand still when one is late. */
const GLIDE_FIRST = 250, GLIDE_MOST = 400, GLIDE_OVER = 1.15;
const easeOut = (t: number) => 1 - Math.pow(1 - Math.min(1, Math.max(0, t)), 3);
/** P1 phones: motion that only changes a light's glow (lamps: ~790 on Eden 2026); no part of the thing moves. */
const glowOnly = (def: StoredDef) => !!(def.components.light || def.components.lights) && !hasMotion({ ...def, components: { ...def.components, light: undefined, lights: undefined } } as StoredDef);
/** P1 phones: a frozen thing's subtree is skipped by scene.updateMatrixWorld (its matrices are current; see freeze). */
// Shared identity lets bounded static preparation distinguish this known no-op from arbitrary matrix hooks.
const _box = new THREE.Box3(), _projScreen = new THREE.Matrix4(), _sphere = new THREE.Sphere();

type Figure = { holder: THREE.Object3D; wrists: [THREE.Object3D, THREE.Object3D]; knuckles: [THREE.Object3D | null, THREE.Object3D | null] } | { missingAt: number };
/** PERF-EVENTLOOP: which building (if any) holds a thing and on which storey, resolved when it is first looked at and again
 *  when any ancestor it walked through (`on`) is drawn, redrawn or removed (`stale`), never per frame. */
type Interior = { host: Drawn | null; slot: string; floor: number; on: string[]; stale?: boolean; outside?: boolean };
type Drawn = { cut?: boolean; opening?: OpeningMotion; interior?: Interior; inst?: string;
  /** PERF-EVENTLOOP: its entity id and a stable phase for the frame-spread checks (set when the record is adopted, DrawnMap). */
  id?: string; k?: number;
  /** PERF-EVENTLOOP: a steady lamp whose glow was not re-synced at the last level step (hidden or off screen then): synced when seen. */
  glowStale?: boolean;
  /** PERF-PASSES: a motion thing's view sphere (offset from its position, radius; measured once it has settled) for the view test. */
  mo?: { ox: number; oy: number; oz: number; r: number }; settled?: boolean; frozen?: THREE.Object3D[]; thaw?: boolean; noFreeze?: boolean; sphere?: THREE.Sphere; offscreen?: boolean; shown?: boolean; obj: THREE.Object3D; from: { p: THREE.Vector3; s: number }; to: { p: THREE.Vector3; s: number }; t0: number; dur: number; glides?: number; removing?: boolean; defHash: string; world?: boolean; motion?: { entity: Entity; def: StoredDef; yaw: number; glowOnly: boolean } };

let farGround: typeof import('../ground/FarGround.ts') | null = null;
const EVERY = { has: () => true };
/** So long a real square waits for its neighbour where something lies on both; after that it is shown alone. */
const TOGETHER_MS = 2000;
/** Real ground so near the camera waits for nothing but a wide field on it (`SMALL_M2`): it is shown as soon as it is made, and what lies on it is laid
 *  on it in that frame as far as `AT_ONCE_MS` go, small things first; the rest follows, a share of each frame (`followMs`). A field shown on other
 *  ground than it lies on hung 0.8 m over a shore for up to 5 s on a slowed phone, so a square under one that the simple ground
 *  misses by more than `HOLD_M` is held until the field is laid too, `HOLD_MS` at most: after that the ground comes and the field follows. */
const NEAR_M = 100, AT_ONCE_MS = 30, FOLLOW_MS = 12, FOLLOW_MOST_MS = 30, FOLLOW_SHARE = 0.3, SMALL_M2 = 2500, HOLD_MS = 8000, HOLD_M = 0.1;
const squareOf = (tile: string) => tile.split(',').map((v) => Math.floor(Number(v) / SECTOR_TILES)).join(',');
/** How long the first picture waits for the full ground near its camera; what is late is drawn simply until it comes. */
const LAND_FIRST_MS = 1500;
/** #10191: the simple ground's own file, which only a large world's page loads; null where it does not come (the ground is
 *  then drawn whole, and the next change of the ground asks again). */
export async function loadFarGround() { return farGround ??= await loadAlone(() => import('../ground/FarGround.ts')).catch(() => null); }
let nearPart: typeof import('../drawing/near-part.ts') | null = null;
/** #12105: what a page needs that draws by distance (near-part.ts): a phone in a world with very many things, or `?stream`. Null where it does not come:
 *  the world is then drawn whole, as on a computer. */
export async function loadNearPart() { return nearPart ??= await loadAlone(() => import('../drawing/near-part.ts')).catch(() => null); }

const NONE: ReadonlySet<string> = new Set();
/** How large a thing in a hand is, times its kind's own size. */
const timesOf=(e:HeldEntry)=>(e.scale||1_000_000)/1_000_000;
export class WorldEntityLayer {
  readonly group = new THREE.Group();
  active = false;
  /** The view the page opens on: the address's own, else worked out when things placed since the world began come (#10759). */
  private opening: { eye: readonly number[]; target: readonly number[] } | null = null;
  /** How the page frames the world it opens on (arrival-shot.ts). LiveWorld hands it over before it hands on the first change: the page's first part
   *  does not carry that file. A layer nobody gives it to plans nothing for the view. */
  opensOn: typeof worldArrivalPose | null = null;
  /** Where the world's Souls are, by its records (LiveWorld hands it over: camera/souls-at.ts). */
  souls: (() => readonly (readonly [number, number])[]) | null = null;
  /** Asked once the world is here and nothing is built yet: does the page open on the heart of its world (arrival-shot.ts `travels`)? LiveWorld's; with none, no. */
  travels: (() => boolean) | null = null;
  /** The address names only a point to look at (place-link.ts): the page opens there, and nothing is planned for the view above. */
  private elsewhere = false;
  /** The first build is under way (start): nothing to draw or diff yet. */
  building = false;
  /** P1 phones: the first build drew what is near the arrival and start() returned; the rest is drawn now, nearest first,
   *  in small slices between frames. Of the edge diffs, those that bring something new wait for it (applyEdge). */
  filling = false;
  private model: WorldModel | null = null;
  /** Experimental distance streaming (StreamRing.ts): with
   *  a ring, start() draws only the things within `inner` m of the arrival camera, and every frame (streamFrom + update)
   *  streams in what the camera approaches and unloads what it left beyond `outer` (removed from its batch, pool or
   *  instance slot at once; built again when it comes back). The ground is then drawn as a large world's is (`far`). Opt in with `?stream=<m>`; off by default at every world size.
   *  Distance alone is not a visibility bound: far geometry, shadows and offset children can still be visible. */
  streaming: { inner: number; outer: number; step?: number; /** #8120: not asked for in the address: a phone in a world with very many things. The ground stays as it is. */ phone?: NearBuild } | null = null;
  private ring: StreamRing | null = null;
  private readonly streamEye = new THREE.Vector3(); private streamEyeSet = false;
  private streamQueue: string[] = []; private readonly streamQueued = new Set<string>();
  private unloadQueue: string[] = [];
  private readonly streamPending = new Map<string, Promise<void>>();
  /** Probes and tests: what streaming did. */
  readonly streamStats = { held: 0, reach: 1, built: 0, unloaded: 0, queued: 0, sectors: 0, sectorsDropped: 0, stepMs: 0, maxStepMs: 0, updates: 0 };
  /** The camera this frame (LiveWorld, before update): what the ring is evaluated around. */
  streamFrom(eye: THREE.Vector3, souls?: () => readonly (readonly number[])[], theirs?: () => Iterable<string>) {
    this.streamEye.copy(eye); this.streamEyeSet = true;
    if (!souls || !this.ring || !this.streaming?.phone || performance.now() - this.soulsAt < SOULS_EVERY_MS) return;
    this.soulsAt = performance.now(); const n = this.streaming.phone; this.ring.keepAround(nearPart!.nearestPlaces(souls(), eye, n.souls), n.soulM);   // #8120
    if (theirs) this.ring.hold(nearPart!.withAllUnder(this.model!, theirs()));
  }
  private soulsAt = -Infinity;
  /** What the ring decided for a thing (tests, probes): wanted, queued, drawn. */
  streamState(id: string) { return this.ring ? { wanted: this.ring.isWanted(id), queued: this.streamQueued.has(id), drawn: this.drawn.has(id), ringed: this.ring.has(id) } : null; }
  private streamOption(things = 0): WorldEntityLayer['streaming'] {
    const q = typeof location === 'undefined' ? null : new URLSearchParams(location.search).get('stream');
    if (q === '0' || q === 'off') return null;
    const inner = q !== null && Number.isFinite(Number(q)) && Number(q) > 0 ? Number(q) : 0;
    if (inner > 0) return { inner, outer: inner * STREAM_OUTER_RATIO };
    const phone = browserNearBuild();
    return phone && things >= phone.things ? { inner: phone.maxM, outer: phone.maxM * STREAM_OUTER_RATIO, step: PHONE_RING_STEP_M, phone } : null;
  }
  private ringSet(e: Entity, def: StoredDef) { nearPart!.ringSet(this.model!, this.ring!, this.streaming?.phone, this.wholes, e, def); }
  /** #12105: half the size of what is built onto a thing in the world, where that is larger than itself: a roof wider than its walls is seen from as far as it shows. */
  private readonly wholes = new Map<string, number>();
  /** Take a drawn thing out of the picture now (it left the ring): its instance slot, pool instances, batch membership and
   *  scene object; its geometry when nothing else drawn shares it. Built again by draw() when it comes back. */
  private unload(id: string) {
    const d = this.drawn.get(id); if (!d) return;
    this.forget(id);
    if (d.inst) this.instancer.remove(d.inst, id);
    else this.takeDown(d);
    this.drawn.delete(id); this.left(id); this.staticRevision++; this.streamStats.unloaded++; if (this.streaming?.phone) { letGoFaces(id); letGoPictures(d.obj); }
  }
  /** Distinct picture/pool owners of geometry, including children attached after a lazy asset arrives. Pool prototypes
   * remain owners even when their last instance unloads. A replacement is retained before the previous owner leaves. */
  private readonly geoRefs = new Map<THREE.BufferGeometry, number>();
  private readonly geometryOwners = new Map<THREE.Object3D, { geometries: Set<THREE.BufferGeometry>; nodes: Set<THREE.Object3D>; added: () => void }>();
  private retainGeometry(o: THREE.Object3D, laid = false) {
    if (!this.ring && !laid && !this.geometryOwners.has(o)) return;
    const owner = this.geometryOwners.get(o) ?? { geometries: new Set<THREE.BufferGeometry>(), nodes: new Set<THREE.Object3D>(), added: () => this.retainGeometry(o) };
    this.geometryOwners.set(o, owner);
    o.traverse(c => {
      if (!owner.nodes.has(c)) { owner.nodes.add(c); c.addEventListener('childadded', owner.added); }
      const geometry = (c as THREE.Mesh).geometry;
      if (!geometry || owner.geometries.has(geometry)) return;
      owner.geometries.add(geometry); const refs = this.geoRefs.get(geometry) ?? 0; this.geoRefs.set(geometry, refs + 1);
      if (!refs && this.budget) { const n = nearPart!.shapeBytes(geometry); this.shapeSizes.set(geometry, n); this.heldShapes += n; }
    });
  }
  private releaseGeometry(o: THREE.Object3D) {
    const owner = this.geometryOwners.get(o); if (!owner) return;
    this.geometryOwners.delete(o);
    for (const node of owner.nodes) node.removeEventListener('childadded', owner.added);
    for (const geometry of owner.geometries) {
      const remaining = this.geoRefs.get(geometry)! - 1;
      if (remaining > 0) this.geoRefs.set(geometry, remaining);
      else { this.geoRefs.delete(geometry); this.heldShapes -= this.shapeSizes.get(geometry) ?? 0; this.shapeSizes.delete(geometry); geometry.dispose(); }
    }
  }
  /** Pools add/grow their own meshes, including engine fixtures tracked outside draw(). Watch the group from its first
   * mesh onward; a grow can remove the old mesh before adding its replacement without releasing the prototype. */
  private readonly onPoolGeometryAdded = (event: { target: THREE.Object3D }) => {
    if (!this.geometryOwners.has(event.target)) this.retainGeometry(event.target);
  };
  /** #12105: on a phone in a world with very many things: how far it draws, by the bytes of all shapes held (each once, however many share it). */
  private budget: HeldBudget | null = null;
  private heldShapes = 0; private readonly shapeSizes = new Map<THREE.BufferGeometry, number>();
  private keepToBudget() {
    const b = this.budget, phone = this.streaming?.phone; if (!b || !phone || !this.ring) return;
    const held = this.heldShapes + builtWaiting();   // what the workers have made and nobody has drawn yet is held too
    this.ring.reachTo(b.step(held, !this.unloadQueue.length && (held > b.bytes || !this.streamQueue.length && !this.filling), this.streamEye.x, this.streamEye.z, performance.now()), phone.minM);
  }
  /** #12105: the buildings asked of the workers and not drawn yet, and those of the queue looked at for it. */
  private readonly askedAhead = new Set<string>(); private readonly lookedAhead = new Set<string>(); private workersBusy = false;
  /** Per frame under streaming: re-evaluate the ring when the camera moved, unload what left and draw what entered (nearest
   *  first), within STREAM_SLICE_MS so no frame grows a long task. */
  private streamStep() {
    const ring = this.ring, m = this.model; if (!ring || !m || !this.streamEyeSet) return;
    const t0 = performance.now(), until = t0 + STREAM_SLICE_MS, x = this.streamEye.x, z = this.streamEye.z;
    this.keepToBudget();
    const { enter, leave } = ring.update(x, z);
    if (enter.length || leave.length) {
      this.streamStats.updates++;
      for (const id of leave) this.unloadQueue.push(id);
      const fresh: Entity[] = [];
      for (const id of enter) if (!this.streamQueued.has(id)) { this.streamQueued.add(id); this.lookedAhead.delete(id); this.streamQueue.push(id); const e = m.entities.get(id); if (e) fresh.push(e); }
      if (!this.budget) this.prefetchBuildings(m, fresh, this.streamPending);   // their geometry starts in the building workers now
    }
    if (this.budget) nearPart!.askAhead(this as unknown as AheadLayer, m, dropBuilt, releaseBuildingWorkersWhenIdle);
    // unloads first (they free what the builds need), then builds to their own budget
    let k = 0;
    while (k < this.unloadQueue.length && performance.now() < until) { const id = this.unloadQueue[k++]; if (!ring.isWanted(id)) this.unload(id); }
    if (k) this.unloadQueue.splice(0, k);
    if (this.streamQueue.length) {
      const until = performance.now() + STREAM_SLICE_MS;
      let i = 0, deferred = 0; const n = this.streamQueue.length, first: string[] = [];
      m.readPass(() => {
        while (i < n && performance.now() < until) {
          const id = this.streamQueue[i++];
          if (!ring.isWanted(id)) { this.streamQueued.delete(id); continue; }
          const e = m.entities.get(id); if (!e) { this.streamQueued.delete(id); continue; }
          if (this.streamPending.has(id) || this.budget && !this.lookedAhead.has(id) && this.buildingOf(m, e)) { (this.budget ? first : this.streamQueue).push(id); if (++deferred >= n) break; continue; }   // its workers are not done: later
          if (!this.groundReady(e, until) || !this.partsReady(e, until, 'streamParts')) { i--; break; }   // goes on with it in the next frame
          this.streamQueued.delete(id); this.draw(e, false); this.dropParts('streamParts'); this.streamStats.built++;
        }
      });
      if (i) this.streamQueue.splice(0, i, ...first);   // on a phone it keeps its place: the largest in the picture first
    }
    this.streamStats.queued = this.streamQueue.length; if (this.budget) { this.streamStats.held = this.heldShapes; this.streamStats.reach = this.budget.reach; }
    const ms = performance.now() - t0; this.streamStats.stepMs = ms; if (ms > this.streamStats.maxStepMs) this.streamStats.maxStepMs = ms;
  }
  /** #10191: the simple ground of a large world (FarGround.ts); its real ground is drawn near the camera only. Null where the
   *  ground is drawn whole: nothing here runs then. */
  private far: FarGround | null = null;
  /** #10191: where the page holds only the near ground's tiles, what it holds (sheet-ground.ts); and the tiles whose drawn
   *  ground is to be laid anew, once nothing else is being built. */
  private land: SheetGround | null = null;
  private landChanged = new Set<string>();
  /** How far the camera must see (m): in a large world from one corner over the land drawn past the other; 0 where the usual
   *  view is enough (`seeTo`). */
  viewEnd = 0;
  private groundWork: { key: string; steps: Generator<void, THREE.Mesh>; mesh: THREE.Mesh | null; ready: boolean; made?: number; lay?: Generator<void>; laid?: boolean; wide?: boolean; heldFrom?: number } | null = null;
  /** Points of the screen that a metre fills at a metre's distance, from the last picture. */
  private perM = 1300;
  /** Whether this world's ground is drawn by distance: a large one, or any under `?stream=<m>`; `?stream=0` never. */
  private farGroundOn(): boolean {
    const q = typeof location === 'undefined' ? null : new URLSearchParams(location.search).get('stream');
    // a ground that comes in sheets has no other full tiles than those near the camera, whatever its size
    return !!this.land || !this.immutable && q !== '0' && q !== 'off' && (!!this.ring && !this.streaming?.phone || largeGround(this.model!.ground().extent));
  }
  /** Until `until`: gives back the real ground of squares the camera left, then goes on with the nearest one missing. */
  private groundStep(until: number) {
    const far = this.far; if (!far || !this.streamEyeSet) return;
    if (this.landChanged.size) { const tiles = this.landChanged; this.landChanged = new Set(); this.groundChanges.count++; if (!this.groundLeft?.land) { this.layGround({ land: true, tiles }); return; } this.tilesCome(tiles); }
    // the tiles are asked for before the square is drawn from them, and kept as long as it can be drawn
    if (this.land) this.land.want(far.wanted(this.streamEye, this.perM, EVERY));
    const made = this.groundMade, wanted = far.wanted(this.streamEye, this.perM, made.size ? { has: (k) => this.sectors.has(k) || made.has(k) } : this.sectors), want = new Set(wanted);
    for (const key of [...this.sectors.keys()]) if (!want.has(key)) { this.dropSector(key); this.streamStats.sectorsDropped++; }
    for (const key of [...made.keys()]) if (!want.has(key)) this.dropMade(key);
    const more = this.followMs(until);
    // however long the next one takes; near the camera only for one that is near too: what is further off hangs where nobody is close to it
    if (made.size) { const t0 = performance.now(), near = [...made.keys()].some((k) => this.underEye(k)), due = near ? this.alsoUnder(wanted) : undefined; if (near ? !due || !this.underEye(due) || t0 - this.heldSince > HOLD_MS : t0 - this.madeSince > TOGETHER_MS) { this.showMade(); return; } }
    const here = wanted.find((k) => !this.sectors.has(k) && !made.has(k) && (!this.land || this.land.held(k)) && this.underEye(k)); let w = this.groundWork;
    if (w && (!want.has(w.key) || here && !this.underEye(w.key))) { this.dropWork(); w = null; }
    // the fields follow once every square near the camera is made: that one comes first, with all its time; then what is far
    if (this.following && !(here && !w?.mesh)) { const t = performance.now(); this.follow(t + more); if (!here) return; until += performance.now() - t; }
    if (!w) {
      const next = here ?? (made.size ? this.alsoUnder(wanted) : undefined); if (made.size && !next) { this.showMade(); return; }
      const key = next ?? wanted.find((k) => !this.sectors.has(k) && (!this.land || this.land.held(k))); if (!key) { if (this.ahead.size) this.dropAhead(); far.sharpen(this.streamEye, this.farColours()); return; } // all there: a square's finer colours
      const [sx, sz] = key.split(',').map(Number), work: NonNullable<typeof this.groundWork> = { key, mesh: null, ready: false, steps: this.sectorMeshSteps(sx, sz, this.tileRange(), true, TERRAIN_STEP, false, () => { work.ready = true; }) };
      w = this.groundWork = work;
    }
    while (!w.mesh && performance.now() < until) { const r = w.steps.next(); if (r.done) w.mesh = r.value; }
    // what lies on the square is laid on its real ground beside what is seen, a few ms a frame; both change in one frame
    const lies = !!w.mesh && !!this.land?.rough(w.key), eye = this.underEye(w.key), held = eye && lies && this.holds(w), near = eye && !held; if (held) until = Math.max(until, performance.now() + more);
    if (lies && !w.laid && !(near && w.ready)) { w.lay ??= this.layAhead(w.key); while (!w.laid && performance.now() < until) w.laid = !!w.lay.next().done; if (!w.laid && !near) return; }
    // a worker finishes its colours: it takes the simple form's place once it looks as it will stay
    if (w.mesh && !w.ready && performance.now() - (w.made ??= performance.now()) > COLOURS_LATE_MS) (w.mesh.userData.finish as () => void)();   // no answer: the colours it has; the finer ones may still come
    if (!w.mesh || !w.ready) return;
    if (near) { w.lay?.return(undefined); this.groundWork = null; this.placeSector(w.key, w.mesh); this.streamStats.sectors++; if (lies) { this.following = this.layNext(w.key, this.following); this.follow(performance.now() + AT_ONCE_MS); } return; }
    if (lies) { const lay = this.layAhead(w.key); if (!lay.next().done) { w.lay = lay; w.laid = false; return; } }   // other tiles under them came meanwhile
    made.set(w.key, w.mesh); this.groundWork = null; if (made.size === 1) this.madeSince = performance.now();
    // a road over two squares lies on the real ground of both: they are shown together, or it would hang over the second one
    if (!lies || !this.alsoUnder(wanted)) this.showMade();
  }
  /** Real squares that wait for the one beside them (`alsoUnder`). */
  private readonly groundMade = new Map<string, THREE.Mesh>(); private madeSince = 0;
  /** Since when ground near the camera has been held for a field, 0: none is; and when the last step was. */
  private heldSince = 0; private steppedAt = 0;
  /** Whether this near square waits for a wide field that is drawn on it and lies on other ground. */
  private holds(w: NonNullable<typeof this.groundWork>): boolean {
    if (!(w.wide ??= this.far!.missOf(w.key) > HOLD_M && [...this.offOn(w.key)].some(([, , , size]) => size > SMALL_M2))) return false;
    const now = performance.now(); this.heldSince = w.heldFrom ??= this.groundMade.size && this.heldSince || now; return now - w.heldFrom <= HOLD_MS;
  }
  /** So much of this frame goes into what is laid near the camera: a slow device gets as big a part of its longer frames, or it would wait four times as long (`until` moves on by a frame each frame). */
  private followMs(until: number): number { const dt = until - this.steppedAt; this.steppedAt = until; return Math.min(FOLLOW_MOST_MS, Math.max(FOLLOW_MS, dt * FOLLOW_SHARE)); }
  private showMade() {
    this.heldSince = 0;
    const now = new Set(this.groundMade.keys()); for (const [key, mesh] of this.groundMade) { this.placeSector(key, mesh); this.streamStats.sectors++; } this.groundMade.clear();
    // what lies only on a square still under way waits for that one
    const later = [...this.ahead].filter(([, p]) => !this.squaresUnder(p.e, p.builder)?.some((k) => now.has(k))); for (const [id] of later) this.ahead.delete(id);
    for (const [id, p] of [...this.ahead]) if (this.drawn.get(id)?.world && this.model!.entities.get(id) === p.e) this.draw(p.e, false, true);
    this.dropAhead(); for (const [id, p] of later) this.ahead.set(id, p);
  }
  private underEye(key: string): boolean { const { blocks: b } = this.far!, [x, z] = key.split(',').map(Number), e = this.streamEye; return this.far!.distance((z - b.z) * b.nx + x - b.x, e.x, e.y, e.z) <= NEAR_M; }
  /** What lies on near squares that were shown, but not on their real ground yet: laid on it one after another (`NEAR_M`). */
  private following: Generator<void> | null = null;
  private follow(until: number) { const f = this.following; while (f && this.following === f && performance.now() < until) if (f.next().done) this.following = null; }
  /** A new square's small things first (`SMALL_M2`, whatever builds them); then what was under way goes on, a half-built field too; then its wide fields. */
  private *layNext(square: string, before: Generator<void> | null): Generator<void> { yield* this.layBehind(square, true); if (before) yield* before; yield* this.layBehind(square); }
  /** What is drawn on this square and lies on other ground than its real one, with its size on the ground (m²; no shape: without end). */
  private *offOn(square: string): Generator<[Entity, StoredDef, MeshBuilder, number]> {
    const m = this.model!, tiles = new Set(this.sectorTiles(square).map(([x, z]) => `${x},${z}`));
    for (const e of m.entities.values()) {
      if (e.in.parent !== 'world' || !this.drawn.get(e.id)?.world || !this.reaches(e, tiles)) continue; const def = m.resolvedDef(e.def), builder = def && this.builderFor(e, def); if (!def || !builder) continue;
      const b = shapeBounds(e); if (!this.rightHere(this.drawn.get(e.id)!.obj.userData.laidOn, e, builder, square)) yield [e, def, builder, b ? (b[2] - b[0]) * (b[3] - b[1]) : Infinity];
    }
  }
  private *layBehind(square: string, small = false): Generator<void> {
    const m = this.model!, off = [...this.offOn(square)].filter((q) => !(small && q[3] > SMALL_M2)), right = (e: Entity, builder: MeshBuilder) => this.rightHere(this.drawn.get(e.id)?.obj.userData.laidOn, e, builder);
    for (const [e, def, builder] of off.sort((a, b) => a[3] < b[3] ? -1 : +(a[3] > b[3]))) {
      const there = () => m.entities.get(e.id) === e && !!this.drawn.get(e.id)?.world && !right(e, builder);
      while (there()) { // begun again when other tiles came under it meanwhile
        const had = this.ahead.get(e.id); if (had?.e !== e || !this.rightHere(had.laidOn, e, builder)) { yield* this.layOne(e, def, builder); const p = this.ahead.get(e.id); if (p && p.laidOn !== undefined && !this.rightHere(p.laidOn, e, builder)) continue; }
        if (there()) this.draw(e, false, true); break;
      }
      yield;
    }
  }
  /** Lays one thing on the ground that is here now, in steps where its builder has some, for `build` to take. */
  private *layOne(e: Entity, def: StoredDef, builder: MeshBuilder): Generator<void> {
    const p = this.partOf(e, def, builder), had = this.ahead.get(e.id); if (had) { dropPart(had); this.ahead.delete(e.id); } if (!p) return;
    try { p.obj = p.steps ? yield* p.steps : builder.build(p.ctx); } catch (error) { p.error = error ?? Error('build failed'); }
    p.done = true; this.ahead.set(e.id, p);
  }
  private dropMade(key: string) { const mesh = this.groundMade.get(key); if (mesh) { disposeSector(mesh); this.groundMade.delete(key); } }
  /** The nearest square whose tiles are here, not made yet, on which something lies that was laid for the squares made. */
  private alsoUnder(wanted: string[]): string | undefined {
    const land = this.land; if (!land || !this.ahead.size) return undefined;
    const under = new Set<string>(); for (const p of this.ahead.values()) for (const k of this.squaresUnder(p.e, p.builder) ?? []) under.add(k);
    return wanted.find((k) => under.has(k) && !this.sectors.has(k) && !this.groundMade.has(k) && land.held(k) && land.rough(k));
  }
  /** Pictures laid on the ground of the square that is being made, until it is shown (`layAhead`). */
  private readonly ahead = new Map<string, Part>();
  private *layAhead(square: string): Generator<void> {
    const m = this.model!, tiles = new Set([square, ...this.groundMade.keys()].flatMap((k) => this.sectorTiles(k).map(([x, z]) => `${x},${z}`)));
    for (const e of [...m.entities.values()]) {
      if (e.in.parent !== 'world' || !this.drawn.get(e.id)?.world || m.entities.get(e.id) !== e || !this.reaches(e, tiles)) continue;
      const def = m.resolvedDef(e.def), builder = def && this.builderFor(e, def); if (!def || !builder) continue;
      const had = this.ahead.get(e.id); if (this.rightHere(this.drawn.get(e.id)!.obj.userData.laidOn, e, builder, square) || had?.e === e && this.rightHere(had.laidOn, e, builder, square)) continue;   // it lies on this ground already
      yield* this.layOne(e, def, builder); yield;
    }
  }
  private dropAhead() { for (const p of this.ahead.values()) dropPart(p); this.ahead.clear(); }
  /** How often each square's tiles, or its simple form, came. */
  private readonly landCame = new Map<string, number>();
  /** Which ground object it is: after a new connection another one counts from nothing. */
  private lands = 0;
  /** The ground a picture is laid on, where it comes in sheets: which squares under it are real, and which of their tiles. As
   *  long as this is the same, the picture would be the same: one that spans many squares is not built again for each. */
  private laidOn(e: Entity, builder: MeshBuilder): string | undefined {
    const land = this.land, m = this.model!; if (!land || !builder.world) return undefined;
    const squares = this.squaresUnder(e, builder); if (!squares) return landOf(m.ground());
    let on = `${this.lands} ${landOf(m.ground())}`;
    for (const k of squares) { const what = land.held(k) ? 'square' : 'sheet'; on += ` ${what[1]}${this.landCame.get(`${what} ${k}`) ?? 0}`; }
    return on;
  }
  /** Whether a picture laid on `was` lies right wherever real ground is seen or about to be: on the squares shown, made and `making`. */
  private rightHere(was: string | undefined, e: Entity, builder: MeshBuilder, making?: string): boolean {
    const on = this.laidOn(e, builder); if (was === undefined || on === undefined) return false; if (was === on) return true;
    const squares = this.squaresUnder(e, builder); if (!squares) return false;
    const a = was.split(' '), b = on.split(' '), head = b.length - squares.length; if (a.length !== b.length) return false;
    return b.every((v, i) => a[i] === v || i >= head && squares[i - head] !== making && !this.sectors.has(squares[i - head]) && !this.groundMade.has(squares[i - head]));
  }
  /** The squares whose ground a thing's picture is laid on; null: it reads none. */
  private squaresUnder(e: Entity, builder: MeshBuilder): string[] | null {
    const b = shapeBounds(e), side = SECTOR_TILES * TILE_M, [x0, z0, x1, z1] = this.model!.ground().extent, end = (v: number) => Math.ceil(v / side) - 1, out: string[] = [];
    if (!b && builder.ground === 'none') return null;
    const X0 = Math.floor(Math.max(x0, b?.[0] ?? x0) / side), X1 = Math.min(end(x1), b ? Math.floor(b[2] / side) : Infinity), Z0 = Math.floor(Math.max(z0, b?.[1] ?? z0) / side), Z1 = Math.min(end(z1), b ? Math.floor(b[3] / side) : Infinity);
    for (let z = Z0; z <= Z1; z++) for (let x = X0; x <= X1; x++) if (b || builder.ground !== 'edge' || x === X0 || x === X1 || z === Z0 || z === Z1) out.push(`${x},${z}`);
    return out;
  }
  /** Draws from what the page holds of a large world's ground, and hears of what comes. */
  private landFrom(land: SheetGround | null) {
    if (this.land) this.land.on = null; this.land = land; this.landChanged.clear(); this.landCame.clear(); this.lands++; if (!land) return;
    // a square that is not drawn from its tiles yet is made by groundStep; one it is making is begun again, not finished from two grounds
    land.on = (tiles, what) => {
      for (const square of new Set([...tiles].map(squareOf))) { const k = `${what} ${square}`; this.landCame.set(k, (this.landCame.get(k) ?? 0) + 1); if (this.groundWork?.key === square) this.dropWork(); this.dropMade(square); }
      for (const k of tiles) if (what === 'sheet' || this.sectors.has(squareOf(k))) this.landChanged.add(k);
    };
  }
  private tileRange([x0, z0, x1, z1]: readonly number[] = this.model!.ground().extent): [number, number, number, number] { return [Math.floor(x0 / TILE_M), Math.floor(z0 / TILE_M), Math.ceil(x1 / TILE_M) - 1, Math.ceil(z1 / TILE_M) - 1]; }
  private sectorTiles(key: string): [number, number][] {
    const [bx0, bz0, bx1, bz1] = this.tileRange(), [sx, sz] = key.split(',').map(Number);
    const tx0 = Math.max(bx0, sx * SECTOR_TILES), tz0 = Math.max(bz0, sz * SECTOR_TILES), tx1 = Math.min(bx1, sx * SECTOR_TILES + SECTOR_TILES - 1), tz1 = Math.min(bz1, sz * SECTOR_TILES + SECTOR_TILES - 1);
    const out: [number, number][] = []; for (let tz = tz0; tz <= tz1; tz++) for (let tx = tx0; tx <= tx1; tx++) out.push([tx, tz]);
    return out;
  }
  private readonly stairContacts=new WorldEntityStairs();
  clearSupplementalStairs(){this.stairContacts.clearObservation();}
  supplementalStairs(messages:readonly {kind?:string;seq?:unknown}[]=[],nativeTick:number|null=null){
    if(!this.model||this.resyncing||pendingStairDiff(this.seq,messages,m=>this.stairContacts.affectsDiff(m))){this.clearSupplementalStairs();return [];}
    return this.stairContacts.contacts(this.model,this.drawn,this.groundAt,nativeTick);
  }
  stairDiagnostics(){return this.stairContacts.diagnostics();}
  private immutable=false;
  /** W2: the world was drawn from its v2 stream (no captured snapshot to resync from). */
  private fromStream=false;
  contextObjects(id:string):THREE.Object3D[]{const object=this.drawn.get(id)?.obj;return object?[object]:[];}
  /** Stable immutable render IDs derive from entity identity and mesh hierarchy, never Three UUIDs. */
  contextMeshes(): { id: string; entity: string; mesh: THREE.Mesh }[] {
    if (!this.immutable) throw new Error('context meshes require an immutable layer');
    const result: { id: string; entity: string; mesh: THREE.Mesh }[] = [];
    for (const [entity, drawn] of this.drawn) {
      const walk = (object: THREE.Object3D, path: string, visible: boolean) => {
        visible &&= object.visible;
        if (visible && object instanceof THREE.Mesh) result.push({ id: `${entity}:${path}`, entity, mesh: object });
        object.children.forEach((child, index) => walk(child, `${path}.${index}`, visible));
      };
      walk(drawn.obj, '0', true);
    }
    return result;
  }
  private seq = -1;
  private readonly terrainGroup = new THREE.Group();
  private readonly waterGroup = new THREE.Group();
  private readonly thingsGroup = new THREE.Group();
  private sectors = new Map<string, THREE.Mesh>();
  /** PERF-EVENTLOOP: every record set here is adopted (its `settled` and `thaw` writes wake it, it joins `live` for one pass) and
   *  released when replaced or deleted (out of every per-frame set; the things whose host it was look for it again). */
  private readonly drawn: DrawnMap = new DrawnMap(this);
  /** PERF-EVENTLOOP: update() visits only these each frame (the rest cost nothing): things in flight (eased in, moving to a new pose,
   *  easing out), with motion (not a glow-only lamp on the freeze tiers), ridden by a native twin, held or carried, pouring or at a
   *  figure's lips, and every record once when it is drawn, thawed or woken (`settled = false`); a settled still thing leaves after
   *  its still pass (freeze, interior visibility, lamp classification). */
  private readonly live = new Set<string>();
  /** PERF-EVENTLOOP: settled things whose interior visibility must be read again this frame: their host's cut or far state moved
   *  (hostPass), an ancestor was (re)drawn or removed, the container they are kept in, or a steady lamp seen with a stale glow. */
  private readonly visDirty = new Set<string>();
  /** PERF-EVENTLOOP: things whose hand-operated part is still turning (opening-motion.ts), stepped each frame. */
  private readonly openings = new Set<string>();
  /** PERF-EVENTLOOP: ancestor entity id → the drawn things whose interior resolution walked through it (resolveInterior). */
  private readonly dependents = new Map<string, Set<string>>();
  /** PERF-EVENTLOOP: drawn things with an interior (buildings), for decideCuts. */
  private readonly interiors = new Set<Drawn>();
  /** PERF-EVENTLOOP: settled glow-only lamps by how their glow moves: with the shared steady level (synced only when its quantized
   *  value steps, and only those seen; the rest sync when seen), or by their own pattern (a blink, twinkle or flicker: every 4th
   *  frame, 16th off screen, as before). Switched-off lamps are in neither: nothing of them moves. */
  private readonly glowSteady = new Set<string>();
  private readonly glowAnim = new Set<string>();
  private glowLevel = -1;
  private serial = 0;
  /** PERF-EVENTLOOP: a record enters the per-frame sets (DrawnMap.set). Its `settled` and `thaw` become accessors so that any
   *  write that takes it out of rest (draw, undraw, a hand, a native twin, a child added to a frozen subtree, a test) wakes it. */
  adopt(id: string, d: Drawn) {
    let settled = d.settled, thaw = d.thaw;
    Object.defineProperty(d, 'settled', { get: () => settled, set: (v: boolean | undefined) => { settled = v; if (!v) this.live.add(id); }, enumerable: true, configurable: true });
    Object.defineProperty(d, 'thaw', { get: () => thaw, set: (v: boolean | undefined) => { thaw = v; if (v) this.live.add(id); }, enumerable: true, configurable: true });
    d.id = id; d.k = ++this.serial;
    if (d.obj.userData.interior) this.interiors.add(d);
    if (d.opening) this.openings.add(id);
    this.live.add(id);
    this.touchDependents(id);
  }
  /** PERF-EVENTLOOP: a record leaves (replaced or deleted): out of every set; what it hosted or was an ancestor of resolves again. */
  release(id: string, d: Drawn) {
    this.live.delete(id); this.visDirty.delete(id); this.openings.delete(id); this.glowSteady.delete(id); this.glowAnim.delete(id);
    this.interiors.delete(d); this.hostState.delete(d);
    if (d.interior) { for (const a of d.interior.on) { const set = this.dependents.get(a); if (set) { set.delete(id); if (!set.size) this.dependents.delete(a); } } }
    this.touchDependents(id);
  }
  /** The things whose interior resolution walked through entity `id`: they look again (it was drawn, redrawn or removed). */
  private touchDependents(id: string) {
    const deps = this.dependents.get(id); if (!deps) return;
    for (const dep of deps) { const x = this.drawn.get(dep); if (x?.interior) x.interior.stale = true; this.visDirty.add(dep); }
  }
  /** PERF-EVENTLOOP, for tests and probes: how many things update() visits per frame, and the dirty sets' sizes. */
  get loopStats() { return { live: this.live.size, visDirty: this.visDirty.size, openings: this.openings.size, hosts: this.hostState.size, glowSteady: this.glowSteady.size, glowAnim: this.glowAnim.size, drawn: this.drawn.size }; }
  private materials = new Map<string, THREE.Material>();
  readonly lib = new MaterialLib();
  readonly instancer = new EntityInstancer();
  /** PERF-BATCH round 2: frozen scatters' instances draw from one pool per species shared by every scatter (192 m cells on phones; ScatterPools.ts). */
  readonly scatterPools = new ScatterPools();
  scatterPooling = true;
  /** PERF-BATCH round 2: moving things (not lamps that only glow, not fires) draw as instances of their meshes (MotionInstancer.ts). */
  readonly motionInstancer = new MotionInstancer();
  motionInstancing = true;
  /** #6855: the build sites, whose code loads with the first site (build-sites-late.ts). */
  readonly sites: LateBuildSites;
  /** W4: old Eden's tall grass, tufts and wildflowers, drawn around the camera from the ground recipe. */
  readonly cover = new GroundCover(() => (this.active ? this.model : null), coverSetting(), () => this.seq);
  /** Recorded contact drives the leaf on the same depicted tick as the body,
   * including reach, swing and release. No wall-clock tween during native operation. */
  private tugged=new Set<THREE.Object3D>();
  drawHandActuators(entities:Record<string,{state:Record<string,unknown>}>,tick:number,dt:number){
    // M01: no per-frame array; leaf parts found once per drawn object; an unchanged angle (the release and
    // idle hand-off) leaves the leaf and its matrices alone. The angle is still the depicted tick's.
    const peeled=new Set<THREE.Object3D>();
    this.movingBoxes.clear();this.movingAt=this.now;
    for(const rope of this.tugged)rope.rotation.x=0;this.tugged.clear();
    for(const id in entities){
      const m=entities[id].state.handActuator as HandActuatorMotion|undefined;
      // Soul Actions entry 38: a poster being taken down is drawn in the hands (humans.ts) from the moment the peel starts;
      // the wall's own copy of it is hidden until the wall redraws without it at the depicted commit
      if(m?.stroke?.kind==='unposter'&&m.abortedAt===undefined&&(tick-m.startTick)*dt>=HAND_REACH_SECONDS){const d=this.drawn.get(m.target);if(d){let best:THREE.Object3D|null=null,bd=.12;d.obj.traverse(o=>{if(!o.name.startsWith('poster-slot-'))return;const p=o.getWorldPosition(new THREE.Vector3()),dd=Math.hypot(p.x-m.at[0],p.y-m.at[1],p.z-m.at[2]);if(dd<bd){bd=dd;best=o;}});if(best){(best as THREE.Object3D).visible=false;peeled.add(best);this.thawOwner(best);}}continue;}
      // Entry 10: a bell pull's rope swings with the hand's tug, on the depicted tick
      if(m?.tug){const rope=this.drawn.get(m.target)?.obj.getObjectByName('role:rope');if(rope){rope.rotation.x=-handActuatorFrame(m,(tick-m.startTick)*dt).tug*m.tug.angle;this.tugged.add(rope);}continue;}
      if(!m?.opening&&!m?.slide)continue;
      this.movingBoxes.add(m.target);
      const d=this.drawn.get(m.target);if(!d)continue;
      const sec=(tick-m.startTick)*dt,f=handActuatorFrame(m,sec);
      // entry 42: what is kept in a drawer rides with it (its places are where the drawer is pulled out to), and it is
      // seen while the drawer or door moves; at rest a shut container hides it (interiorVisible).
      // Before M01's early `continue`s (a drawer's slide, an unchanged leaf angle), so every moving container is covered.
      for(const [id,box] of this.keptIn){
        if(box!==m.target)continue;const k=this.drawn.get(id);if(!k||k.removing)continue;
        if(k.frozen)this.thaw(k);
        if(m.slide){const off=f.pos-m.slide.travel;k.obj.position.set(k.to.p.x+m.slide.dir[0]*off,k.to.p.y,k.to.p.z+m.slide.dir[1]*off);k.settled=false;}
        this.showKept(id,k,true);
      }
      if(m.slide){
        // a drawer (entry 24) slides by the recorded travel, in its own units
        const target=this.model?.entities.get(m.target),scale=target?this.model!.worldPose(target).s||1:1;
        if(d.frozen)this.thaw(d);d.opening=undefined;
        d.obj.traverse(o=>{if(o.userData.role==='drawer'&&typeof o.userData.restZ==='number')o.position.z=o.userData.restZ+f.pos/scale;});d.obj.updateMatrixWorld(true);
        continue;
      }
      const angle=f.angle;
      // Soul Actions entry 32: the lock under the hand (bolt, thumb-turn, key) and its sounds, on the same depicted tick
      if(m.op||m.passage?.relock){this.drawLock(d,m,f);this.contactSounds(id,m,sec,f.commitAt);}
      let leaf=this.leaves.get(d.obj);
      if(leaf&&leaf.angle===angle&&!d.opening&&!d.motion)continue;
      if(!leaf){leaf={parts:[],angle};d.obj.traverse(o=>{if(o.userData.role==='door')leaf!.parts.push(o);});this.leaves.set(d.obj,leaf);}
      if(d.frozen)this.thaw(d);d.opening=undefined;leaf.angle=angle;
      for(const o of leaf.parts)o.rotation.y=angle;d.obj.updateMatrixWorld(true);
      this.stats.leafWrites++;
    }
    this.swingRopes(tick*dt*1e6);
    // entry 42: this runs after update(), which saw last frame's moving containers: a drawer whose hand just let go shows
    // what is in it where it is now (shut: hidden; open: at its place), never one frame back at the open place
    for(const [id,box] of this.keptIn){
      // a recorded item (take track) is drawn where its native twin is: a hand is taking it out or has just put it in
      if(this.movingBoxes.has(box)||this.overrides.has(id))continue;const k=this.drawn.get(id);if(!k||k.removing)continue;
      const open=this.model?.entities.get(box)?.state?.open===true;
      if(!open){if(k.inst?k.shown!==false:k.obj.visible)this.showKept(id,k,false);}
      else if(k.obj.position.distanceToSquared(k.to.p)>1e-8&&k.settled){k.obj.position.copy(k.to.p);this.showKept(id,k,true);}
    }
    for(const o of this.peeled)if(!peeled.has(o)){o.visible=true;this.thawOwner(o);}
    this.peeled=peeled;
  }
  private peeled=new Set<THREE.Object3D>();
  /** #11231: a rung thing's rope swings from the stroke that is heard, at the world time shown (gen-mesh/struck-swing.ts). While it
   *  swings the thing is not at rest, so it is not frozen; the next call puts the rope back as it hung (`tugged`). Looking back, a
   *  thing whose state was another then is drawn by a picture of then (`past`), today's own hidden: the one that is shown swings. */
  private swingRopes(now:number){
    const swung=new Set<THREE.Object3D>(),rope=(o:THREE.Object3D)=>o.getObjectByName('role:rope'); // rung again while it swings, it swings by both
    for(const s of swinging(now)){
      let near:Drawn|null=null,best=1,hangs:THREE.Object3D|undefined;const far=(p:THREE.Vector3)=>Math.hypot(p.x-s.place[0],p.y-s.place[1],p.z-s.place[2]);
      for(const{made}of this.past.values()){const o=made?.object,m=o?.visible?far(o.position):1,r=m<best&&rope(o!);if(r){best=m;hangs=r;}}
      if(hangs)best-=.01; // today's own hangs hidden at the same place
      for(const d of this.drawn.values()){const m=far(d.to.p);if(m>=best||d.removing)continue;const r=rope(d.obj);if(r){best=m;near=d;hangs=r;}}
      if(!hangs)continue;
      if(near){if(near.frozen)this.thaw(near);near.settled=false;if(near.id!==undefined)this.live.add(near.id);}
      hangs.rotation.x=(swung.has(hangs)?hangs.rotation.x:0)+ropeSwing((now-s.at)/1e6);swung.add(hangs);this.tugged.add(hangs);
    }
  }
  private readonly leaves=new WeakMap<THREE.Object3D,{parts:THREE.Object3D[];angle:number}>();
  private readonly lockParts=new WeakMap<THREE.Object3D,{o:THREE.Object3D;role:string}[]>();
  /** Entry 32: a lock turning under a hand. Until the turn's end the world still has the old state, so the drawn lock
   *  turns from it; at the end the state lands (the diff waits for the depicted tick) and the rebuilt door agrees. */
  private drawLock(d:Drawn,m:HandActuatorMotion,f:ReturnType<typeof handActuatorFrame>){
    let parts=this.lockParts.get(d.obj);
    if(!parts){const found:{o:THREE.Object3D;role:string}[]=[];d.obj.traverse(o=>{const r=o.userData.role;if(r==='bolt'||r==='thumb'||r==='key')found.push({o,role:r});});parts=found;this.lockParts.set(d.obj,parts);}
    if(!parts.length)return;
    const locked=this.model?.entities.get(m.target)?.state?.locked===true;let k:number|null=null,key=false;
    if(m.op==='lock'||m.op==='unlock'){
      // nothing to turn when the world already has it so (a walk's thumb-turn on a door somebody else unlocked)
      if(!f.contact&&(m.op==='unlock')!==locked)return;
      k=m.op==='lock'?f.turn:1-f.turn;key=m.opening?.side===1&&f.weight>.5;
    }else if(m.passage?.relock&&m.passage.mode==='close'&&f.contact)k=1;
    if(k===null)return;
    if(d.frozen)this.thaw(d);
    for(const p of parts)lockPose(p.o,p.role,k,key);
    d.obj.updateMatrixWorld(true);
  }
  private readonly soundClock=new Map<string,number>();
  /** Entry 32: the knock of each rap, the click of a lock and the latch, when the depicted time crosses that contact. */
  private contactSounds(id:string,m:HandActuatorMotion,sec:number,commitAt:number){
    const o=m.opening;if(!o||m.abortedAt!==undefined)return;
    const at=(op:'lock'|'unlock'|'knock')=>opPoint(o,op,0) as [number,number,number];
    const due:[ 'knock'|'click'|'latch',number,[number,number,number]][]=m.op==='knock'?knockContacts().map(t=>['knock',t,at('knock')]):m.op?[['click',HAND_REACH_SECONDS+LOCK_TURN_SECONDS*.85,at(m.op)]]:m.passage?.relock&&m.passage.mode==='close'?[['latch',commitAt,at('lock')]]:[];
    if(!due.length)return;
    const key=id+':'+(m.actionId??m.startTick),prev=this.soundClock.get(key);this.soundClock.set(key,sec);if(this.soundClock.size>64)this.soundClock.delete(this.soundClock.keys().next().value!);
    if(prev===undefined||sec<=prev)return;   // first sight of a motion never plays a backlog
    const sound=(window as unknown as {__edenSound?:{contact?:(k:string,a:[number,number,number])=>void}}).__edenSound;
    for(const [kind,t,p] of due)if(prev<t&&sec>=t&&sec-t<.3)sound?.contact?.(kind,p);
  }
  /** Entry 38: redraw every drawn thing whose def has this tag (posters age by the world day shown). */
  redrawTagged(tag:string){const m=this.model;if(!m)return;for(const id of [...this.drawn.keys()]){   // a copy: draw() deletes and re-adds the key (a live Map iterator would visit it again, forever)
    const e=m.entities.get(id),def=e&&m.resolvedDef(e.def);if(e&&def?.tags.includes(tag))this.draw(e,false,true);}}
  /** Does this placed thing publish a lamp pool or a lighthouse beam (world-env's scan)? */
  private lit(id:string){const e=this.model?.entities.get(id);return !!e&&(this.budget?this.lampOf(e):this.shines(e));}
  private lampOf(e:Entity){return this.shines(e)||isStrand(e.def,this.model?.resolvedDef(e.def)?.tags);}
  private shines(e:Entity,def=this.model?.resolvedDef(e.def)){return !!def&&(defLights(def.components).length>0||!!lampLights(def)||!!def.tags?.includes('lighthouse'));}
  /** M01: bumped only by a diff, or a moment of the past (`pastThings`), that can change a lamp pool (world-env's immediate repaint); other diffs keep its 2 Hz gate. */
  lightSeq = 0;
  /** Entry 42: show or hide a stored thing where its drawn object is now (instanced or not). */
  private showKept(id:string,k:Drawn,shown:boolean){
    if(k.inst){this.instancer.set(k.inst,id,k.obj.position,k.obj.rotation.y,shown?k.obj.scale.x:0,[k.obj.rotation.x,k.obj.rotation.z]);k.shown=shown;}
    else{k.obj.visible=shown;k.obj.updateMatrixWorld(true);}
  }
  /** Entry 42: things kept inside a container (item id → container id), and the containers whose drawer or door a hand
   *  is moving this frame. Only stored things, never a scan of the world. */
  private keptIn=new Map<string,string>();
  private movingBoxes=new Set<string>();
  private movingAt=-Infinity;
  /** Entry 42, for proofs: whether a stored thing is drawn now and where. */
  keptView(id:string){const d=this.drawn.get(id);return d?{box:this.keptIn.get(id)??null,visible:d.inst?(d.shown??true):d.obj.visible,inst:!!d.inst,p:d.obj.position.toArray()}:null;}
  get entityCount() { return this.model?.entities.size ?? 0; }
  /** The placed entities once this layer's picture has reached edit `seq` (else null): GodPanel's flags read them here
   *  instead of downloading the public snapshot again on every edit (lane L3h). */
  entitiesAt(seq: number): Iterable<Entity> | null { return this.model && this.seq >= seq ? this.model.entities.values() : null; }
  private horizon: THREE.Mesh | null = null;
  /** MARSLAND-FAR: entities whose def is tagged `horizon` (core/far-land@1, core/panorama@1) replace the green ring. */
  private horizonBy = new Set<string>();
  private hiddenBase = new WeakSet<THREE.Object3D>();
  /** Viewer B7: things a body carries (entity parent = a body entity) by body id; they ride that figure's animated hand. */
  private held = new Map<string, string>();
  /** Entry 34: taps whose stream is drawn (a can held under one catches it short); growing planters, the look each was
   *  last drawn with and the eases in progress; the rose shower of each can being poured. */
  private tapJets = new Map<string, THREE.Points>();
  private growing = new Set<string>();
  private plantShown = new Map<string, PlantLook>();
  private plantTweens = new Map<string, { from: PlantLook; to: PlantLook; t0: number; dur: number }>();
  private pours = new Map<string, THREE.Points>();
  /** Entry 43: steam over kettles and cups of tea (world space, placed each frame); the depicted tick their heat is read at. */
  private givenOff?: LateGivenOff; private picturesThen = 0;
  private givesOff() { return this.givenOff ??= new LateGivenOff(this.thingsGroup, { clock: looksNow, day: () => EDEN_WATER_DAYLIGHT.value, phone: () => this.freezeSettled, still: () => this.reducedMotion(), things: this.thingsNear, stirred: () => this.stirred, floor: (x, z) => this.groundPeek(x, z) }); }
  private steamers = new Map<string, { pts: THREE.Points; kind: 'kettle' | 'cup' | 'part'; lamp?: THREE.Mesh; part?: THREE.Object3D }>();
  private depictedTick = Infinity;
  private figures = new Map<string, Figure>();
  private now = 0;
  /** #6519: the viewer asked for reduced motion (prefers-reduced-motion, live): things appear and go without the drop. */
  reducedMotion: () => boolean = (() => { const q = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null; return () => q?.matches ?? false; })();
  /** The thing that drops in while a diff is drawn, with what is in or on it; nearly always none (`placedAlone`). */
  private dropping: ReadonlySet<string> = NONE;
  /** What glides to its place while a diff is drawn (DiffMsg `glides`), with what is in or on it. */
  private gliding: ReadonlySet<string> = NONE;
  /** What this diff sets down from a hand, with all that is on it: it was seen there until now. */
  private fromHand: ReadonlySet<string> = NONE;
  private readonly api: (p: string) => string;
  constructor(api: (p: string) => string) {
    for (const pool of [this.instancer, this.scatterPools, this.motionInstancer]) pool.group.addEventListener('childadded', this.onPoolGeometryAdded);
    this.api = api;
    this.sites = new LateBuildSites({ model: () => this.model, groundAt: this.groundAt, fetchBuilds: async () => {
      const r = await fetch(this.api('/v1/world/builds'), { signal: this.signal ?? undefined, cache: 'no-store' });
      if (!r.ok) throw Error(`Build snapshot: ${r.status}`);
      return r.json();
    } });
    this.group.name = 'entity-world';
    this.group.add(this.terrainGroup, this.waterGroup, this.thingsGroup, this.instancer.group, this.scatterPools.group, this.motionInstancer.group, this.sites.group, this.cover.group);
  }

  private signal: AbortSignal | null = null;
  private lastSeqCheck = 0;
  private bufferedSeq = -1; // received stream head, including native effects awaiting depiction
  private resyncing = false;
  /** Lane PERF-SNAPSHOT: the snapshot worker (snapshot-delta.ts); its baseline is the first load's bytes. `?snapshotWorker=0`
   *  parses on the main thread instead (A/B). Ids a socket diff changed since the last snapshot the worker saw, and whether
   *  one changed the ground: the next delta reports them whatever the worker's baseline says. */
  private decoder: SnapshotDecoder | null = null;
  private decoderDisposed = false;
  /** Snapshot transport is asynchronous already. Load its parser/worker client only for a network snapshot; frozen
   *  views and the frame loop do not need this code. Concurrent requests share one decoder and its baseline. */
  private async snapshotDecoder(): Promise<SnapshotDecoder> {
    const { SnapshotDecoder } = await import('./snapshot-delta.ts');
    if (this.decoderDisposed) throw new DOMException('Snapshot decoder disposed', 'AbortError');
    return this.decoder ??= new SnapshotDecoder(typeof Worker === 'undefined' || (typeof location !== 'undefined' && new URLSearchParams(location.search).get('snapshotWorker') === '0') ? null : () => new Worker(new URL('./snapshot-delta.worker.ts', import.meta.url), { type: 'module' }));
  }
  private readonly touched = new Set<string>();
  private groundTouched = false;
  /** Resync: the snapshot again, as a delta against the last one the worker saw (snapshot-delta.ts), applied over short
   *  tasks (applyDelta): only what changed is replaced, re-posed or removed; an unchanged thing is never drawn again, so
   *  on the phone tier it stays frozen and nothing flashes. Used after a missed diff, a seq ahead of ours on the heartbeat,
   *  or a moderation change (G8: the server-filtered picture removes what was hidden). No easing for things already drawn. */
  async resync() {
    if (this.immutable || this.fromStream || this.resyncing || !this.signal) return;
    this.clearSupplementalStairs();
    this.resyncing = true;
    try {
      const asked = [...this.touched], wantGround = this.groundTouched;
      const decoder = await this.snapshotDecoder();
      const got = await loadSnapshot(this.api('/v1/world/snapshot'), this.signal, false, (pieces) => decoder.delta(pieces, asked, wantGround)); if (!got) return;
      const r = got.response; noteSnapshotVersion(r.headers.get('x-moderation-version'));
      const delta = got.snap; if (this.signal.aborted || delta.contract !== 'world/1' || !this.model) return;
      ageNow(delta, r);
      await this.applyDelta(delta, new Set(asked), this.signal);
      for (const id of asked) this.touched.delete(id);
      if (wantGround) this.groundTouched = false;
    } catch (e) { this.stats.lastError = `resync: ${String(e)}`; /* next check retries */ } finally { this.resyncing = false; }
  }
  /** The last resync's shape, for probes: how much of the snapshot was unchanged and how much was drawn. */
  lastResync: { seq: number; total: number; unchanged: number; upserts: number; removes: number; drawn: number; full: boolean; stale: boolean } | null = null;
  /** The resync's apply. The model first (cheap: a few records), then the draws in slices of RESYNC_SLICE_MS with the main
   *  thread free between them (nextTask), each from the model's record at draw time (a diff applied meanwhile wins). A
   *  record identical to ours (a diff already applied) is left alone. A snapshot behind what the socket gave us (a diff
   *  applied while it downloaded) only removes what it lacks and we did not touch (a moderation veto), never steps back. */
  private async applyDelta(delta: SnapshotDelta, asked: Set<string>, signal: AbortSignal): Promise<void> {
    const m = this.model!;
    const stale = delta.seq < this.seq;
    const last = this.lastResync = { seq: delta.seq, total: delta.total, unchanged: delta.unchanged, upserts: 0, removes: 0, drawn: 0, full: delta.full, stale };
    const next = delta.full ? new Set(delta.upserts.map((e) => e.id)) : null;
    const removes = next ? [...m.entities.keys()].filter((id) => !next.has(id)) : delta.removes;
    let lit = false, changed = false;
    for (const id of removes) {
      if ((stale && asked.has(id)) || (!m.entities.has(id) && !this.drawn.has(id))) continue;
      if (this.lit(id)) lit = true;
      m.delete(id); this.undraw(id); last.removes++; changed = true;
    }
    if (stale) { if (lit) this.lightSeq++; if (changed) this.onContextChanged?.(); return; }
    noteUploadSizes(delta.assetBytes);   // CDN4: god uploads may come from cdn.soul.game (cdn-assets.ts)
    // defs: new revisions by hash, then every ref to the content the snapshot names (a ref moved back to an older revision too)
    // (a def we already hold keeps its object: content is named by hash, and a full delta repeats every def)
    for (const d of delta.defs) if (!m.defs.has('sha:' + d.hash)) m.defs.set('sha:' + d.hash, d as unknown as StoredDef);
    const retargeted = new Set<string>();
    for (const [ref, hash] of new Map(delta.refs)) { const d = m.defs.get('sha:' + hash); if (!d || m.defs.get(ref)?.hash === hash) continue; retargeted.add(ref); m.defs.set(ref, d); if (ref.startsWith('core-')) { retargeted.add('core/' + ref.slice(5)); m.defs.set('core/' + ref.slice(5), d); } }
    // the ground, the world state (its palette draws the terrain) and the constants
    const ground = delta.ground as Ground | null, groundChanged = !!ground && JSON.stringify(ground) !== JSON.stringify(m.ground());
    const palette = (x: unknown) => JSON.stringify((x as { ground?: unknown } | undefined)?.ground ?? null);
    const paletteChanged = palette(delta.state) !== palette(m.state), stateChanged = JSON.stringify(delta.state) !== JSON.stringify(m.state), constantsChanged = JSON.stringify(delta.constants) !== JSON.stringify(m.constants);
    if (stateChanged) m.state = delta.state as WorldModel['state'];
    if (constantsChanged) m.constants = delta.constants as WorldModel['constants'];
    if (groundChanged) m.terrain = new Terrain(ground!);
    if (typeof delta.counter === 'number') m.seq = delta.counter;
    this.seq = delta.seq;
    this.sites.reset((delta.builds ?? []) as PublicSite[], delta.buildsRev ?? 0, delta.now);
    // entities: a record that differs from ours is replaced and drawn again (a building site's own easing only when it is new to the picture)
    const existingParents = new Set(delta.upserts.map(e => e.in.parent).filter(id => m.entities.has(id)));
    const queue: { id: string; ease: boolean }[] = [], upserted = new Set<string>();
    for (const e of delta.upserts as unknown as Entity[]) {
      const cur = m.entities.get(e.id);
      if (cur && stableStringify(cur) === stableStringify(e)) continue;
      if (cur) m.delete(e.id);
      m.insert(e); upserted.add(e.id); last.upserts++; changed = true;
      if (m.hasIndex) { const def = m.resolvedDef(e.def); if (def?.layer === 'solid') { try { m.index(e.id, m.footprint(e, def)); } catch { /* best effort */ } } }
      if (this.lit(e.id)) lit = true;
      queue.push({ id: e.id, ease: !this.drawn.has(e.id) });
    }
    // children ride with a moved or replaced parent: the same records, other world poses (no easing, as applyDiff)
    for (const id of upserted) for (const cid of m.subtree(id).slice(1)) if (!upserted.has(cid)) queue.push({ id: cid, ease: false });
    // things whose def ref now names other content are drawn from it
    if (retargeted.size) for (const e of m.entities.values()) if (!upserted.has(e.id) && retargeted.has(e.def)) queue.push({ id: e.id, ease: false });
    if (lit) this.lightSeq++;
    if (delta.defs.some((d) => m.defs.get('sha:' + d.hash) === (d as unknown)) || retargeted.size || groundChanged || stateChanged || constantsChanged) changed = true;
    if (groundChanged) { this.layGround({ land: true, water: true, horizon: true }); this.sites.refreshAll(true); } else if (paletteChanged) this.layGround({ land: true, horizon: true });
    const seen = new Set<string>();
    for (let i = 0; i < queue.length;) {
      const until = performance.now() + RESYNC_SLICE_MS;
      m.readPass(() => { while (i < queue.length) { const { id, ease } = queue[i++]; if (seen.has(id)) continue; seen.add(id); const e = m.entities.get(id); if (e) { this.draw(e, ease, false, existingParents.has(e.in.parent)); last.drawn++; } if (performance.now() >= until) break; } });
      if (i < queue.length) { await nextTask('user-visible'); if (signal.aborted || this.model !== m) return; }
    }
    this.stats.resyncs++;
    if (changed) this.onContextChanged?.();
  }

  /** `onSnapshot`: P7b, called once the snapshot (and its parts) are in, or the attempt failed (early-layer.ts lets the
   *  page's second loading phase start then). */
  async start(signal: AbortSignal, onSnapshot?: () => void, frozen?:EntitySnapshot) {
    this.clearSupplementalStairs();
    this.signal = signal;
    let snap: EntitySnapshot;
    // lane L3h: the first start takes the snapshot GET index.html sent at page entry (snapshot-prefetch.ts), one request
    // lane W1/O2: the page's edge-cacheable snapshot URL when the server named one (its `now` is then as old as the copy)
    // lane W3: in its wire form (snapshot-wire.ts: defs and ground as cached content-addressed parts)
    try { if(frozen){this.immutable=true;snap=structuredClone(frozen);onSnapshot?.();}else{ const decoder = await this.snapshotDecoder(); const got = streamSceneAsked() || !oldViews() ? null : await loadSnapshot(this.api('/v1/world/snapshot'), signal, true, async (pieces) => { arrivalMark('snapshot-received'); const snapshot = await decoder.initial(pieces, signal); arrivalMark('snapshot-decoded'); return snapshot; });
      // W2 (0.135): a world with no captured snapshot (made on the new engine) is drawn from its stream (stream-scene.ts)
      const fromStream = got ? null : await streamScene(signal); this.fromStream = !!fromStream; onSnapshot?.(); if (fromStream) snap = fromStream as unknown as EntitySnapshot; else {
      if (!got || signal.aborted) return; const r = got.response; noteSnapshotVersion(r.headers.get('x-moderation-version')); snap = got.snap as unknown as EntitySnapshot;
      ageNow(snap, r); }}} catch { onSnapshot?.(); return; }
    if (signal.aborted || snap.contract !== 'world/1') return;
    noteUploadSizes(snap.assetBytes);   // CDN4
    if (snap.ground && largeGround(snap.ground.extent)) void loadFarGround();
    const streaming = this.immutable ? null : this.streamOption(snap.entities.length), nearComes = streaming && loadNearPart(); let near: typeof nearPart = null;   // it comes while the model is made, behind the loading card
    // Keep the old model visible until all new records exist; aborting a sliced load cannot publish half a world.
    try { const model = await snapshotModel({ constants: snap.constants, state: snap.state, seed: snap.seed ?? 'viewer', seq: snap.counter ?? 0, editSeq: snap.seq, defs: snap.defs, entities: snap.entities, ground: snap.ground }, signal, nextTask); near = await nearComes; if (signal.aborted) return; this.model = model; } catch (error) { if (signal.aborted) return; throw error; }
    // the ground: all of it at once, followed by ground-maker.ts; or a large world's, which says itself what changed (landFrom)
    if (this.fromStream) { const { heights } = snap as unknown as StreamSnapshot, land = 'want' in heights ? heights : null; fixTerrain(this.model.terrain, heights); this.groundShown = land ? null : heights as Heights; this.landFrom(land); this.boxTaken = null; this.formNext = null; }
    arrivalMark('snapshot-model-ready');
    { const m = this.model; this.instancer.coming = () => [...new Set([...m.entities.values()].map((e) => e.def))].map((ref) => m.resolvedDef(ref)); }
    // PERF-STREAM: by distance from here on (a frozen context capture is never streamed: it draws the whole world once)
    this.streaming = near ? streaming : null; { const few = !!this.streaming?.phone; keepFewBuildings(few); keepFewSignPictures(few); keepFewFacePictures(few); } if (this.streaming?.phone) modelLoads.tighten(PHONE_TIGHT_LOADS);   // #8120
    this.ring = near ? new near.StreamRing(streaming!) : null;
    this.budget = near && streaming!.phone ? new near.HeldBudget(streaming!.phone.shapes) : null; this.wholes.clear(); if (this.streaming?.phone) this.ring!.reachTo(1, this.streaming.phone.minM);   // #12105
    if (this.farGroundOn()) { await loadFarGround(); if (signal.aborted) return; }   // #10191: under way since the snapshot came
    // lane PERF-SNAPSHOT: the snapshot's arrival used to be one main-thread task of ~0.4 s on Eden 2026 (parse, model, the
    // eager plan, the building prefetch and the whole terrain bake); it is now a few, with the main thread free between
    // them like the build slices below, and the terrain bake takes the same slices. `building` from here (LiveWorld draws
    // nothing while it is set; edge diffs wait).
    this.building = true;
    try {
    await nextTask(); if (signal.aborted) return;
    // the loading bar's total: VOCAB-MECH lazy GLBs (gen-mesh/lazy-assets.ts) — only the eager set, nearest the arrival
    // lane PERF: nearest the arrival target (entity-arrival.ts frames the centre of what was built; ?at= for shots), not the origin
    const m0 = this.model, q = new URLSearchParams(location.search), at = q.get('at')?.split(',').map(Number), eyeQ = q.get('eye')?.split(',').map(Number);
    // #12113: what creators placed is in the model before anything is chosen: a camp made of nothing else is where its world opens, whichever came first
    const scene = snap, placed = this.takePlaced(scene); snap = { ...scene, entities: placed.entities };
    // #11376: a page that opens on the heart of its world builds and asks for what stands in that picture first; any other, for the framing of all of it
    const own = at?.length === 3 && eyeQ?.length === 3 && [...at, ...eyeQ].every(Number.isFinite) ? { target: at, eye: eyeQ } : null, first = !own && this.travels?.() ? this.opensOn?.(this, innerWidth / Math.max(1, innerHeight)) : null, heart = first?.opening && !('tour' in first.opening) ? first : null;
    const pose = own ?? heart ?? entityArrivalPose(this.arrivalBox(), this.entityCount, this.groundAt, 45, innerWidth / Math.max(1, innerHeight), 1, this.arrivalAt());
    this.opening = pose.target === at ? pose : null; this.elsewhere = !this.opening && q.has('at');
    // t4-phone-new: on a phone, what the arrival camera sees (arrival-view.ts): the poster waits only for the GLBs in view
    const view = progressiveNearM() === null ? null : arrivalViewWedge(pose, !!heart), byId0 = view ? new Map(snap.entities.flatMap((e) => e.name ? [[e.name, e], [e.id, e]] as [string, Entity][] : [[e.id, e]] as [string, Entity][])) : null;
    // the poster waits for the models whose bodies it shows; the first build also draws what casts a shadow into view
    const keyOf0 = byId0 && nearKeyOf(byId0), seen = view && keyOf0 && byId0 ? arrivalSeen(m0, view, keyOf0, byId0, false) : undefined;
    const eagerSizes = m0.readPass(() => planEager(scene, (r) => m0.resolvedDef(r), (e) => { try { const p = m0.worldPose(e); return [p.x, p.z]; } catch { return null; } }, [pose.target[0], pose.target[2]], [pose.eye[0], pose.eye[2]], seen));   // t4-phone: slots remembered per parent
    if (placed.upserts.length && !this.elsewhere) this.planLater(placed.upserts, pose);
    const wait = waitingThings(), waits = new Set(wait.length ? snap.entities.flatMap((e) => { const d = m0.resolvedDef(e.def); return d?.make.kind === 'mesh' && wait.includes(d.name) ? [d.make.asset] : []; }) : []);   // #10653: mesh.mesh.ts asks for these, if need be; the loading bar does not count on them
    assetBytes.expect(Object.fromEntries(Object.entries(eagerSizes).filter(([sha]) => !waits.has(sha)).map(([sha, n]) => [assetUrl(sha), n])));
    // Phone arrival (lane d3): start the eager GLBs now, nearest first, so they download while the terrain and every
    // thing's holder are built (~2 s of main thread on a 4x phone) instead of after; each thing's own loadAsset(sha)
    // then joins the same cached promise. The arrival card still waits for them to be drawn.
    for (const sha of eagerShas()) if (!waits.has(sha)) void loadAsset(sha).catch(() => {});
    await nextTask(); if (signal.aborted || this.model !== m0) return;
    this.sites.reset(snap.builds ?? [], snap.buildsRev ?? 0, snap.now);
    // lane W1: the first build runs in slices of ~50 ms with the main thread free in between, so the socket's join set,
    // the first takes and the initial downloads proceed while it builds (the arrival card covers it; LiveWorld draws
    // nothing while `building`). Same draws in the same order; edge diffs wait until it is done (applyEdge).
    {
      const m = this.model;
      // lane W1: every building's geometry starts in the building workers now; the slices below wait for one only when
      // they reach it before it is done (building.mesh.ts prefetchBuilding)
      // P7b (phones): not before the card. The worker's own script (~128 KB br, fetched once per worker) would cross the
      // phone's link before the card; the near ring's buildings are built in place instead, and the fill hands the rest
      // to the workers (fillRest)
      const pending = new Map<string, Promise<void>>();
      const workersLater = progressiveNearM() !== null && new URLSearchParams(location.search).get('nearWorkers') !== '1';
      if (!workersLater && !this.ring) { this.prefetchBuildings(m, snap.entities, pending); await nextTask(); if (signal.aborted || this.model !== m) return; }
      // P7 (phone): only the sectors near the arrival are baked at full detail before the card; the rest are drawn from a
      // coarse direct sample (no tile bakes, ~1/16 of the height samples) and refined during the fill
      // lane L3: the first build's playa mottling runs in a worker (terrain-mottle.ts); PERF-SNAPSHOT: a sector per step, in slices
      if (this.land) { await this.land.first([[pose.target[0], pose.target[2]], [pose.eye[0], pose.eye[2]]], farGround?.REAL_WITHIN_M ?? 0, LAND_FIRST_MS); if (signal.aborted || this.model !== m) return; }   // #10191
      let until = performance.now() + buildSliceMs(0);
      for (const _ of this.terrainSteps(undefined, true, progressiveNearM() === null ? undefined : { at: [[pose.target[0], pose.target[2]], [pose.eye[0], pose.eye[2]]], r: COARSE_BEYOND_M, view }, [pose.eye, pose.target])) {
        if (performance.now() < until) continue;
        const waited = await nextTask(); if (signal.aborted || this.model !== m) return; until = performance.now() + buildSliceMs(waited);
      }
      await nextTask(); if (signal.aborted || this.model !== m) return;
      this.rebuildWater();
      this.buildHorizon();
      // P1 phones: nearest the arrival first; start() returns once everything within `near` metres of its eye or target is
      // drawn (the card then goes), and the rest follows between frames (fill). Elsewhere: everything, in snapshot order.
      const near = progressiveNearM();
      const byId = near === null ? null : byId0 ?? new Map(snap.entities.flatMap((e) => e.name ? [[e.name, e], [e.id, e]] as [string, Entity][] : [[e.id, e]] as [string, Entity][])), keyOf = byId && (keyOf0 ?? nearKeyOf(byId));
      let sorted: readonly Entity[] & { dist?: number[] } = !keyOf ? snap.entities : byDistance(snap.entities, keyOf, [pose.target[0], pose.target[2]], [pose.eye[0], pose.eye[2]]);  // P7: shapes by their nearest point; furniture with its building
      let far = near === null ? -1 : sorted.dist!.findIndex((d) => d > near);
      if (this.ring) {
        // PERF-STREAM: every thing into the ring (slices: 50,000 records), then only the arrival camera's ring is built now
        let until = performance.now() + buildSliceMs(0), n = 0;
        if (this.streaming?.phone) for (const e of snap.entities) { const def = m.resolvedDef(e.def); if (def) nearPart!.wholeOf(m, this.wholes, e, def); }
        for (const e of snap.entities) { const def = m.resolvedDef(e.def); if (def) this.ringSet(e, def); if ((++n & 1023) === 0 && performance.now() >= until) { const waited = await nextTask(); if (signal.aborted || this.model !== m) return; until = performance.now() + buildSliceMs(waited); } }
        this.streamEye.set(pose.eye[0], pose.eye[1], pose.eye[2]); this.streamEyeSet = true;
        const { enter } = this.ring.update(pose.eye[0], pose.eye[2], true);
        if (near === null || !this.streaming?.phone) { sorted = enter.flatMap((id) => { const e = m.entities.get(id); return e ? [e] : []; }); far = -1; }
        else { const dist: number[] = [], kept = sorted.filter((e, i) => this.ring!.isWanted(e.id) && dist.push(sorted.dist![i]!)); sorted = Object.assign(kept, { dist }); far = dist.findIndex((d) => d > near); if (far >= 0) { const at = this.streamEye, rest = kept.splice(far).map((e) => [this.ring!.rank(e.id, at.x, at.z), e] as const).sort((a, b) => a[0] - b[0]); kept.push(...rest.map(([, e]) => e)); } }   // #8120: the nearest before the card, as ever; then what is largest in the picture
        if (!workersLater) { this.prefetchBuildings(m, sorted, pending); await nextTask(); if (signal.aborted || this.model !== m) return; }
        (window as unknown as { __soulsStream?: unknown }).__soulsStream = { inner: this.ring.inner, outer: this.ring.outer, things: this.ring.size, ring: sorted.length, stats: this.streamStats };   // probes
      }
      // t4-phone-new: of the near things, those the arrival camera can see (or whose shadow can reach its view) are drawn
      // before the poster; the fill then draws the next things in view, then the near ones behind or beside it (arrival-view.ts)
      const { list: all, first: nearCount, inView = nearCount } = view && keyOf && byId ? viewFirst(sorted, far < 0 ? sorted.length : far, arrivalSeen(m, view, keyOf, byId, true), FILL_AHEAD) : { list: sorted, first: far < 0 ? sorted.length : far, inView: undefined };
      (window as unknown as { __soulsViewFirst?: unknown }).__soulsViewFirst = { near: far < 0 ? sorted.length : far, seen: nearCount, wedge: view, eager: eagerShas().length, eagerKB: Math.round(Object.values(eagerSizes).reduce((a, b) => a + b, 0) / 1e3) };   // probes
      let waited = 0;   // #8116: a step runs as long as it waited for its turn
      for (let i = 0; i < all.length;) {
        if (i >= nearCount && !this.filling) { this.active = true; this.building = false; this.filling = true; this.fill = this.fillRest(m, all, i, pending, signal, workersLater, inView); return; }
        const until = performance.now() + buildSliceMs(waited); waited = 0;
        // #7047: the ground a thing drapes on is baked a tile per step (groundReady), and a builder with steps builds it in
        // parts (partsReady), before it is drawn
        m.readPass(() => { while (i < all.length && !pending.has(all[i].id)) { if (!this.groundReady(all[i], until) || !this.partsReady(all[i], until)) break; this.draw(all[i++], false); this.dropParts(); if (performance.now() >= until) break; } });
        const wait = i < all.length ? pending.get(all[i].id) : undefined;
        if (wait) await Promise.race([wait, new Promise((r) => setTimeout(r, 3000))]).then(() => pending.delete(all[i].id));
        else if (i < all.length) waited = await nextTask();
        if (signal.aborted || this.model !== m) return;
      }
      this.active = true;
      if (this.coarse.size && !this.filling && (!this.ring || this.streaming?.phone)) { this.filling = true; this.fill = this.fillRest(m, all, all.length, pending, signal, false); }   // P7: refine the coarse terrain
    }
    } finally { this.building = false; if (!this.filling) clearBuildingPrefetch(); }
  }
  /** What a building is made from; null for anything else. */
  private buildingOf(m: WorldModel, e: Entity) { const def = m.resolvedDef(e.def); return !def || def.make.kind !== 'gen' || meshFor(def)?.gen !== 'building/1' ? null : { def, entity: e, params: paramsOf(e, def), args: (def.make.args ?? {}) as Record<string, unknown> }; }
  /** What creators placed, as the page's stream has it (hand-step.ts `firstStep`), taken into the model as a diff is, but
   *  drawn with the rest by the first build: all things to build then, as the model has them by now (#12270: a change that came
   *  before may have taken some away), and those that came. */
  private takePlaced(scene: EntitySnapshot): { entities: Entity[]; upserts: readonly Entity[] } {
    this.seq = scene.seq; const m = this.model!; let d: DiffMsg | null = null;
    if (!this.immutable) try { d = firstStep(this as unknown as LayerLike) as DiffMsg | null; } catch (e) { console.warn('what creators placed', e); }   // (it comes as a diff then)
    const upserts = d?.diff.upserts ?? [];
    if (d) { this.seq = d.seq; this.takeDefs(d.diff.defs); for (const id of d.diff.removes) m.delete(id); }
    for (const e of upserts) { if (m.entities.has(e.id)) m.delete(e.id); m.insert(e); }
    if (m.hasIndex) for (const e of upserts) { const def = m.resolvedDef(e.def); if (def?.layer === 'solid') { try { m.index(e.id, m.footprint(e, def)); } catch { /* best effort */ } } }
    // (what was there keeps its turn)
    return { entities: [...new Set([...scene.entities, ...upserts].map((e) => e.id))].flatMap((id) => m.entities.get(id) ?? []), upserts };
  }
  private takeDefs(defs: Iterable<StoredDef>) { for (const def of defs) { this.model!.defs.set('sha:' + def.hash, def); this.model!.defs.set(def.ref, def); if (def.ref.startsWith('core-')) this.model!.defs.set('core/' + def.ref.slice(5), def); } }
  /** The models among these things that the first view shows: the card waits for them a little (lazy-assets.ts). */
  private planLater(things: readonly Entity[], from: { eye: readonly number[]; target: readonly number[] }) {
    planLate(things.flatMap((e) => { const def = this.model!.resolvedDef(e.def); if (def?.make.kind !== 'mesh') return []; try { const p = this.model!.worldPose(e); return [{ def, at: [p.x, p.y, p.z] as const, scale: p.s }]; } catch { return []; } }), from.eye, from.target, innerWidth / Math.max(1, innerHeight));
  }
  private prefetchBuildings(m: WorldModel, entities: readonly Entity[], pending: Map<string, Promise<void>>) {
    for (const e of entities) {
      const c = this.buildingOf(m, e); if (!c) continue;
      try { const p = prefetchBuilding(c); if (p) { pending.set(e.id, p); void p.then(() => pending.delete(e.id)); } } catch { /* built in place */ }
    }
  }
  /** The fill after a progressive first build (resolves when it is done or given up). */
  fill: Promise<void> = Promise.resolve();
  /** The things whose turn in the fill is still to come: a diff changes their record, and the fill draws them from that. */
  private toFill = new Set<string>();
  /** What a change has taken out since the fill began (into a hand, away): when it comes back it is nothing new. */
  private readonly wentInFill = new Set<string>();
  /** #7047: `inView` = the things up to it are in the arrival camera's view (viewFirst's shown and next): the fill draws
   *  them first, before it refines coarse ground, in longer slices (VIEW_FILL_SLICE_MS), so what the visitor looks at
   *  is not held back by the parts the big things are now built in. */
  private async fillRest(m: WorldModel, all: readonly Entity[], from: number, pending: Map<string, Promise<void>>, signal: AbortSignal, workersNow: boolean, inView = from) {
    const left = this.toFill = new Set(all.slice(from).map((e) => e.id)); this.wentInFill.clear();
    try {
      // the arrival's own last steps (first frame, shaders, the card, the Live pill's preparation) go first: the fill starts
      // at the first live frame, not when the card goes (it took the 4x phone's main thread from Live's preparation)
      while (!liveOver()) { await new Promise((r) => setTimeout(r, 100)); if (signal.aborted || this.model !== m) return; }
      if (workersNow && !this.streaming?.phone) this.prefetchBuildings(m, all.slice(from), pending);   // P7b: phones start the building workers now
      // #8120: in a world with very many things a few buildings ahead of the one drawn, not the whole world's: what a
      // worker has made waits in memory for its turn, 80 MB of it at once in a big world, which ended the page on an iPhone 12
      const ahead: number[] = []; let ask = from;
      const askAhead = (i: number) => {
        if (!workersNow || !this.streaming?.phone) return;
        while (ahead.length && ahead[0]! < i) ahead.shift();
        for (ask = Math.max(ask, i); ask < all.length && ahead.length < nearPart!.BUILDINGS_AHEAD; ask++) { if (this.budget && !this.ring!.isWanted(all[ask]!.id)) continue; this.prefetchBuildings(m, [all[ask]!], pending); if (pending.has(all[ask]!.id)) ahead.push(ask); }
      };
      const arrival = this.coarse.size ? this.arrivalAt() : null;
      for (let i = from; i < all.length || this.coarse.size;) {
        await nextTask('user-visible'); if (signal.aborted || this.model !== m) return;  // background tasks starve between busy phone frames
        askAhead(i);
        // P7: one coarse terrain sector at full detail, then a slice of things
        const viewing = i < inView;
        if (!viewing && this.refineCoarseSector(arrival, performance.now() + FILL_SLICE_MS)) { await nextTask('user-visible'); if (signal.aborted || this.model !== m) return; }
        if (i >= all.length) continue;
        const until = performance.now() + (viewing ? VIEW_FILL_SLICE_MS : FILL_SLICE_MS);
        m.readPass(() => { while (i < all.length && !pending.has(all[i].id)) {
          const { id } = all[i], e = left.has(id) && (!this.budget || this.ring!.isWanted(id)) ? m.entities.get(id) : undefined;   // as the world has it by now: gone, or drawn already, or past the budget
          if (e) { if (!this.groundReady(e, until) || !this.partsReady(e, until)) break; this.tryDraw(e, false); this.dropParts(); }
          else if (this.budget) { const c = this.buildingOf(m, all[i]); if (c) dropBuilt(c); }
          left.delete(id); i++; if (performance.now() >= until) break;
        } });
        const wait = i < all.length ? pending.get(all[i].id) : undefined;
        if (wait) await Promise.race([wait, new Promise((r) => setTimeout(r, 3000))]).then(() => pending.delete(all[i].id));
      }
    } finally { this.filling = false; left.clear(); clearBuildingPrefetch(); if (this.streaming?.phone) releaseBuildingWorkersWhenIdle(); try { performance.mark('sim:entity-filled'); } catch { /* no User Timing */ } }
  }

  /** Consume hub messages (the viewer keeps the last 300 edge messages; we only act on newer diffs). */
  readonly stats = { edgeSeen: 0, applied: 0, resyncs: 0, leafWrites: 0, lastError: null as string | null };
  applyEdge(msgs: readonly { type: string; kind?: string; seq?: unknown; rev?: unknown }[], depictedTick=Infinity) {
    this.depictedTick = depictedTick;
    if (this.immutable || !this.model || this.building) return;
    for(const m of msgs)if(m.kind==='world-diff'&&typeof m.seq==='number')this.bufferedSeq=Math.max(this.bufferedSeq,m.seq);
    this.hands(depictedTick);
    for (const m of msgs) {
      // CE8: attention hints keep the current rev; the sites layer parses each message once.
      if (m.kind === 'world-build') { if ((m as { event?: unknown }).event === 'attention' || (typeof m.rev === 'number' && m.rev > this.sites.maxRev)) this.sites.apply(m); continue; }
      if (m.kind !== 'world-diff' || typeof m.seq !== 'number' || m.seq <= this.seq) continue;
      // #11064: looking back, the moment shown never reaches today's time: a change waits for the work on the past alone, which draws what was another then
      const reached = this.pastUpTo === Infinity ? depictedTick : Infinity;
      if (lightDiffAhead(this.model,m,reached)||wateringDiffAhead(this.model,m,reached)||itemDiffAhead(this.model,m,reached)||((m as DiffMsg).at??-Infinity)>=this.pastUpTo) return;
      if (this.filling && (m.seq > this.seq + 1 || this.afterFill(m as unknown as DiffMsg))) return;
      this.stats.edgeSeen++;
      if (m.seq > this.seq + 1) { void this.resync(); return; }  // a gap: something was missed; take the whole picture again
      try { this.applyDiff(m as unknown as DiffMsg); this.stats.applied++; this.hands(depictedTick, true); } catch (e) { this.stats.lastError = String(e); this.seq = m.seq; }
    }
    if (this.pastUpTo === Infinity) this.lookedBack = false;
  }
  /** Whether a diff waits, with all behind it, until the fill is done: one that brings a thing the layer does not have, or
   *  another ground. What it says of things the layer has is right at once, or the page would show them as they were saved. */
  private afterFill(d: DiffMsg): boolean { return !!d.ground || 'ground' in (d.diff.world ?? {}) || d.diff.upserts.some((e) => !this.model!.entities.has(e.id) && !this.wentInFill.has(e.id)); }
  /** #8364, #8850: a thing into or out of a hand changes on the tick the hand does: what the stream has for the frame about to
   *  be drawn, outside the log of diffs, so it waits for none (picture-hands.ts). */
  private hands(tick: number, again = false) {
    for (const d of handStep(this as unknown as LayerLike, tick, again)) try { this.applyDiff({ ...d, seq: this.seq } as unknown as DiffMsg); } catch (e) { this.stats.lastError = String(e); }
  }
  onContextChanged?:()=>void;
  /** What drops in of a diff's things: the one new thing it places in the world, with all that came in or on it. None when it
   *  places more than one, or none; `stand`: those that come out of a hand, or in the place of a thing already there. */
  private placedAlone(upserts: readonly Entity[], stand: (id: string) => boolean): ReadonlySet<string> {
    const fresh = new Set(upserts.filter((e) => !this.model!.entities.has(e.id) && !stand(e.id)).map((e) => e.id));
    let own = 0;
    for (const e of upserts) if (fresh.has(e.id) && !fresh.has(e.in.parent) && ++own > 1) return NONE;
    return own ? fresh : NONE;
  }
  private applyDiff(d: DiffMsg) {
    if (!this.model) return;
    // Edits may arrive while no native frame/people renderer is available.
    // Invalidate the observed fixture/old ancestry even for equal reinsertion.
    this.stairContacts.invalidateDiff(d);
    {
      const contextChanged=!!d.ground||!!d.diff.world||d.diff.defs.length>0||d.diff.removes.some(id=>contextStamp(this.model!.entities.get(id)))||d.diff.upserts.some(e=>contextStamp(e)!==contextStamp(this.model!.entities.get(e.id)));
      let lit=!!d.ground||!!d.diff.world||d.diff.defs.length>0||!!d.defs?.length||d.diff.removes.some(id=>this.lit(id))||d.diff.upserts.some(e=>this.lit(e.id));
      this.seq = d.seq;
      const held = this.sites.heldRemovals(d, this.model);
      this.sites.apply(d);
      if(contextChanged&&(d as DiffMsg&{by?:string}).by!=='engine')this.onContextChanged?.();
      this.takeDefs([...(d.defs ?? []), ...d.diff.defs]);
      const planning = !this.elsewhere && !!(this.opening ?? this.opensOn) && lateModels() && d.diff.upserts.some((e) => this.model!.resolvedDef(e.def)?.make.kind === 'mesh');
      if (planning) this.opening ??= this.opensOn!(this, innerWidth / Math.max(1, innerHeight));   // before they count in what was built, as LiveWorld framed it
      const handed = new Set(d.handed ?? []), inPlace = new Set(d.inPlace ?? []); // #8653: `inPlace` things appear where they are, with no drop
      const met = this.shapesThatChange(d.diff);   // before the model forgets what was there
      const laid = this.laidElsewhere(d.diff.upserts, (id) => handed.has(id) || !!d.glides?.includes(id));
      for (const id of d.diff.removes) { this.touched.add(id); if (this.filling) this.wentInFill.add(id); this.model.delete(id); this.undraw(id, held.has(id) ? SITE_REFINEMENT.removalDelaySeconds : 0, handed.has(id)); }
      const alone = covered() || this.lookedBack ? NONE : this.placedAlone(d.diff.upserts, (id) => handed.has(id) || inPlace.has(id));   // #10759: nobody sees a thing fall into place behind the cover, but they would see it hang there when the cover goes
      const existingParents = new Set(d.diff.upserts.map(e => e.in.parent).filter(id => this.model!.entities.has(id)));
      for (const e of d.diff.upserts) this.touched.add(e.id);
      if (d.ground || d.diff.world) this.groundTouched = true;
      if (this.fromStream) this.touched.clear();   // for `resync`, which a page on the stream never asks for: there it would only grow
      for (const e of d.diff.upserts) { if (this.model.entities.has(e.id)) this.model.delete(e.id); this.model.insert(e); }
      for (const e of d.diff.upserts) { const def = this.model.resolvedDef(e.def); if (def?.layer === 'solid') { try { this.model.index(e.id, this.model.footprint(e, def)); } catch { /* best effort */ } } }
      // a moved parent carries its lamps (their pools move with it)
      if (!lit) lit = d.diff.upserts.some(e => this.model!.subtree(e.id).some(id => this.lit(id)));
      if (lit) this.lightSeq++;
      if ((d.diff as { constants?: WorldModel['constants'] }).constants) this.model.constants = (d.diff as { constants?: WorldModel['constants'] }).constants!;   // GOD-ENV: the world grew
      if (d.ground) { const grew = JSON.stringify(d.ground.extent) !== JSON.stringify(this.model.ground().extent); this.model.terrain = sameBase(this.model.ground(), d.ground) ? this.model.terrain.retile(d.ground, d.diff.tiles) : new Terrain(d.ground); this.layGround({ land: true, tiles: new Set(d.diff.tiles), water: true, horizon: grew }); }
      if (d.diff.world) { const before = JSON.stringify((this.model.state as { ground?: unknown }).ground ?? null); this.model.state = { ...this.model.state, ...d.diff.world } as WorldModel['state']; if (JSON.stringify((this.model.state as { ground?: unknown }).ground ?? null) !== before) { this.layGround({ land: true, horizon: true }); this.repaintLaid(); } }   // #8148: a creator's palette, live
      if (d.ground) this.sites.refreshAll(true); else this.sites.refitDiff(d);
      if (d.diff.removes.length) dropLate(() => [...this.model!.entities.values()].map((e) => this.model!.resolvedDef(e.def)));   // first: their places are for what comes in this diff
      if (planning) this.planLater(d.diff.upserts, this.opening!);   // #10759: before they are drawn
      this.dropping = alone; if (handed.size) this.fromHand = new Set([...handed].flatMap((id) => (this.model!.entities.has(id) ? this.model!.subtree(id) : [])));
      if (d.glides?.length) this.gliding = new Set(d.glides.flatMap((id) => (this.model!.entities.has(id) ? this.model!.subtree(id) : [])));
      const upserted = new Set(d.diff.upserts.map(e => e.id));
      for (const id of handed) this.toFill.delete(id);   // out of a hand: drawn now
      const drawNow = (e: Entity) => !this.toFill.has(e.id) || this.drawn.has(e.id);   // the others on their turn, from this record
      try {
        try { for (const e of d.diff.upserts) if (drawNow(e)) this.tryDraw(e, !handed.has(e.id) && !inPlace.has(e.id), false, existingParents.has(e.in.parent)); } finally { this.dropping = NONE; }
        // children ride with a moved parent: refresh their targets without easing
        for (const e of d.diff.upserts) for (const cid of this.model.subtree(e.id).slice(1)) { const c = this.model.entities.get(cid); if (c && !upserted.has(cid) && drawNow(c)) this.tryDraw(c, this.gliding.has(cid)); }
      } finally { this.gliding = this.fromHand = NONE; }
      for (const e of makeRoom(this.model, laid)) { this.dropLaidAhead(e.id); if (drawNow(e)) this.joins.add(e.id); }   // #11851
      for (const [joined, things] of met) for (const e of joined(this.model, things)) if (!things.some((t) => t.id === e.id)) { this.dropLaidAhead(e.id); if (drawNow(e)) this.joins.add(e.id); }
      // a deck's rail opens where another thing's stair lands on it (gen-mesh deck/1): redraw decks when such a thing came or went
      const links = (e: Entity) => { const def = this.model!.resolvedDef(e.def); try { return !!def && !!this.model!.bake(def, e.params ?? {}, e.seed ?? 0, e.shape).links?.length; } catch { return false; } };
      if (d.diff.removes.length || d.diff.upserts.some(links)) for (const e of this.model.entities.values()) { const def = this.model.resolvedDef(e.def); if (!upserted.has(e.id) && drawNow(e) && def?.make.kind === 'gen' && def.make.gen === 'deck/1') this.tryDraw(e, false, true); }
    }
  }
  /** What a diff changes of the things whose pictures show where they meet others (MeshBuilder `joined`), as they were and as
   *  they will be, by who can say what meets them. */
  private shapesThatChange(diff: DiffMsg['diff']) {
    const out = new Map<NonNullable<MeshBuilder['joined']>, Entity[]>(), m = this.model!;
    const add = (e: Entity | undefined) => { const def = e && m.resolvedDef(e.def), joined = def && meshFor(def)?.joined; if (joined) { const l = out.get(joined); if (l) l.push(e); else out.set(joined, [e]); } };
    for (const id of diff.removes) add(m.entities.get(id));
    for (const e of diff.upserts) { const was = m.entities.get(e.id); if (was && was.def === e.def && JSON.stringify([was.params, was.shape]) === JSON.stringify([e.params, e.shape])) continue; add(was); add(e); }
    return out;
  }
  /** #11851: what a diff lays somewhere else, or anew: woods make room for it. Not what comes out of a hand or glides along. */
  private laidElsewhere(upserts: readonly Entity[], moving: (id: string) => boolean): Entity[] {
    const lies = (e: Entity) => JSON.stringify([e.def, e.in, e.params, e.shape, (e as { p?: unknown }).p, (e as { r?: unknown }).r]);
    return upserts.filter((e) => { if (e.in.parent !== 'world' || moving(e.id)) return false; const was = this.model!.entities.get(e.id); return !was || lies(was) !== lies(e); });
  }
  /** Things that meet one that changed: each is drawn again, one a picture, as a long one takes a while. One without a
   *  picture is among them: it may have lain wholly under the one that moved. */
  private readonly joins = new Set<string>();
  private drawJoin() { for (const id of this.joins) { this.joins.delete(id); const e = this.model?.entities.get(id); if (e) { this.tryDraw(e, false, true); return; } } }
  /** A picture made ahead of its turn is out of date: another thing changed what it shows. */
  private dropLaidAhead(id: string) { const p = this.ahead.get(id); if (p) { dropPart(p); this.ahead.delete(id); } }
  /** #11023: the things of a diff whose drawing failed, by how often, and when each is tried again. */
  private readonly undrawn = new Map<string, { n: number; at: number }>();
  /** One thing of a diff: if it cannot be drawn the others still are, and it is tried again a few times. */
  private tryDraw(e: Entity, ease: boolean, force = false, existingParent = false) {
    try { this.draw(e, ease, force, existingParent); this.undrawn.delete(e.id); } catch (error) {
      this.stats.lastError = `${e.id}: ${String(error)}`; const n = (this.undrawn.get(e.id)?.n ?? 0) + 1;
      this.undrawn.set(e.id, { n, at: n < 5 ? this.now + 500 * 2 ** (n - 1) : Infinity });
    }
  }
  private drawAgain() { for (const [id, u] of this.undrawn) { const e = this.model?.entities.get(id); if (!e) this.undrawn.delete(id); else if (this.now >= u.at) this.tryDraw(e, false, true); } }

  /** Ground that could not be drawn when it changed: which of it, the land's tiles (`whole`: all of it, and what lies on these), how often it was tried, and when it
   *  is tried again (Infinity: not until the ground changes). The model has the new ground by then, so nothing else asks for it. */
  private groundLeft: { land: boolean; whole: boolean; water: boolean; horizon: boolean; tiles: Set<string>; n: number; at: number } | null = null;
  /** The model's ground has changed: draws what is named of it, each by itself, with what was left before. What cannot be drawn
   *  keeps nothing else of the change waiting; it is tried again a few times, longer and longer after. */
  private layGround(what: { land?: boolean; water?: boolean; horizon?: boolean; tiles?: Set<string> }, tried = 0) {
    const was = this.groundLeft, tiles = new Set([...was?.tiles ?? [], ...what.tiles ?? []]), whole = !!was?.whole || !!what.land && !what.tiles;
    const due = { land: !!(was?.land || what.land), water: !!(was?.water || what.water), horizon: !!(was?.horizon || what.horizon) };
    const draws = { land: () => { this.rebuildTerrain(whole ? undefined : tiles); if (whole && tiles.size) this.settle(tiles); }, water: () => { this.rebuildWater(); }, horizon: () => this.buildHorizon() };
    this.groundLeft = null;
    for (const part of ['land', 'water', 'horizon'] as const) if (due[part]) try { draws[part](); due[part] = false; } catch (error) { this.stats.lastError = `ground, ${part}: ${String(error)}`; }
    if (!due.land && !due.water && !due.horizon) return;
    const n = tried + 1; this.groundLeft = { ...due, whole: due.land && whole, tiles: due.land ? tiles : new Set(), n, at: n < 5 ? this.now + 500 * 2 ** (n - 1) : Infinity };
    if (n >= 5) console.warn(`the ground could not be drawn, not tried again until it changes: ${this.stats.lastError}`);
  }
  /** More tiles of a large world while land is left: they wait with it, and make its next try no sooner. Once it is not tried any more, only they are drawn. */
  private tilesCome(tiles: Set<string>) {
    const left = this.groundLeft!; if (left.at === Infinity) try { this.rebuildTerrain(tiles); return; } catch (error) { this.stats.lastError = `ground, land: ${String(error)}`; }
    for (const k of tiles) left.tiles.add(k);
  }
  /** What was left, on the ground as it is by now. It is the present's: looking back, or on the way from there, it waits. */
  private groundAgain() { const left = this.groundLeft!; if (this.now >= left.at && this.pastUpTo === Infinity && !this.back && !this.groundComes && !this.building && !this.filling) this.layGround({}, left.n); }

  /** E-life B7: god things that follow a native engine entity of the same name (a god balloon flying as its native ride,
   *  server god/rides.ts): world position from the recording, or none (back at its own pose). */
  private overrides = new Map<string, THREE.Vector3>();
  /** BALLOON-BODY: the native twin's yaw (Core convention: rotation.y = -yaw), so the drawn cabin's door is Core's door. */
  private overrideYaw = new Map<string, number>();
  /** #10758, a listed stand-in (docs/architecture/people.md#stand-ins): how far a thing had drifted from its place, on the page alone, when the
   *  world began to move it, and since when it glides onto the world's course. */
  private setOff = new Map<string, { x: number; z: number; yaw: number; t: number }>();
  /** #4932: how far each thing that rolls has gone (gen-mesh/rolling.ts); kept by id, so a thing drawn anew goes on from there. */
  private readonly rolled = new Map<string, Rolled>();
  /** PC13 (#692): a loose part a crew raises turns about its own z; the recording owns that too, while their hands are on it. */
  private overrideRoll = new Map<string, number>();
  private nativeEuler=new THREE.Euler(0,0,0,'YXZ');
  private nativeTransports=new Map<string,{p:readonly number[];q:readonly number[]}>();
  /** #11169: a thing that sets off from where its whole pose was given is turned by its yaw alone from then on: what is left of
   *  that pose's turn is read as one, or a car that faced the other way drives off backwards. */
  private level(d:{obj:THREE.Object3D}){d.obj.rotation.set(0,this.nativeEuler.setFromQuaternion(d.obj.quaternion,'YXZ').y,0);}
  /** Complete native world poses, sampled on the same clock as bodies; no world-edit easing. */
  nativeTransportPoses(poses:Record<string,{p:readonly number[];q:readonly number[]}>){
    for(const id of this.nativeTransports.keys())if(!poses[id]){this.live.add(id);const d=this.drawn.get(id);if(d){d.settled=false;if(drivenThings().has(id))this.level(d);}}
    this.nativeTransports=new Map(Object.entries(poses));for(const id of this.nativeTransports.keys())this.live.add(id);
  }
  /** #9849: looking back, what is in a hand at some time in the window shown (history-feed.ts thingsHeld), where it was then.
   *  What the layer draws today is moved there; what it does not (in a hand today, or gone since) is made from its record. */
  /** In a world with no ring nothing counts who has a geometry: those of pictures let go of, until it is seen what is still drawn. */
  private readonly loose=new Set<THREE.BufferGeometry>();
  private letGo(){const g=this.loose;this.group.traverse(o=>{const x=(o as THREE.Mesh).geometry;if(x)g.delete(x);});for(const x of g)x.dispose();g.clear();}
  private lampMoves=false;private lampMovedAt=-Infinity;
  private past=new Map<string,{pose:PastThings[string]['pose'];made?:Made|null;lent?:boolean;e?:Entity}>();
  /** A picture made here goes; one that is lent (things-then.ts keeps it) only leaves the scene. */
  private noPast(p:{made?:Made|null;lent?:boolean}){if(p.lent){p.made!.object.removeFromParent();this.staticRevision++;}else p.made?.dispose();p.made=undefined;p.lent=false;}
  /** `upTo`: looking back, today's changes that `things` was worked out with (when they were made, Date.now): a later one waits
   *  for the next working out, or it would be seen as it is now. None of them drops in, also when one is back in the present. */
  private pastUpTo=Infinity;private lookedBack=false;
  pastThings(things:PastThings={},upTo=Infinity){
    this.pastUpTo=upTo;if(upTo!==Infinity)this.lookedBack=true;
    // the lamps of the past light the ground where they stood (world-env.ts scans anew): at once when one comes or goes, twice a
    // second while one is moving
    let lamps=false;const lamp=(id:string,e?:Entity)=>(e?this.shines(e):this.lit(id));
    for(const[id,was]of this.past)if(!things[id]){lamps||=lamp(id,was.e);this.noPast(was);this.past.delete(id);
      // back in the present it lies as it does now, turned as it is
      const d=this.drawn.get(id),e=this.model?.entities.get(id);if(d&&e){d.obj.rotation.set(0,this.model!.worldPose(e).yaw,0);applyTilt(d.obj,e);d.settled=false;this.live.add(id);}}
    const decks:Entity[]=[];
    for(const[id,{entry,pose,made,e,inPlaceOf}]of Object.entries(things)){if(pose&&made&&e?.params?.planks)decks.push(e);
      let p=this.past.get(id);const at=p?.pose;if(!p||p.e!==e||!at!==!pose)lamps||=lamp(id,p?.e)||lamp(id,e);
      else if(at&&pose&&at!==pose&&Math.hypot(at.p[0]-pose.p[0],at.p[1]-pose.p[1],at.p[2]-pose.p[2])>.01&&lamp(id,e))this.lampMoves=true;
      if(p)p.pose=pose;else this.past.set(id,p={pose});p.e=e;
      const d=this.drawn.get(id);
      if(d){this.noPast(p);this.nativeTransports.set(id,pose??this.nativeTransports.get(id)??{p:d.to.p.toArray(),q:[1,0,0,0]});this.live.add(id);continue;}
      if(made){if(p.made!==made){this.noPast(p);p.made=made;p.lent=true;this.thingsGroup.add(made.object);this.staticRevision++;}}
      else if(entry&&this.model&&p.made===undefined&&pose&&this.heldKind(entry)&&(p.made=this.heldPicture(entry)))this.thingsGroup.add(p.made.object); // (one asked for before there is a world is no refusal)
      if(p.made){const o=p.made.object,there=inPlaceOf===undefined?undefined:this.drawn.get(inPlaceOf);o.visible=!!pose&&(!there||this.storeySeen(inPlaceOf!,there));if(pose){o.position.fromArray(pose.p);o.quaternion.set(pose.q[1],pose.q[2],pose.q[3],pose.q[0]);p.made.step?.(this.now/1000);}}
    }
    this.cover.underDecks(decks);if(this.loose.size)this.letGo();
    if(lamps||(this.lampMoves&&this.now-this.lampMovedAt>=500)){this.lampMoves=false;this.lampMovedAt=this.now;this.lightSeq++;}
  }
  /** For things-then.ts: what it asks of the page's picture, and one picture of a thing as it was, made as today's are. */
  worldNow(){return this.model;}
  draws(id:string){return this.drawn.has(id);}
  near(x:number,z:number){const c=this.ring?.centre;return !c||Math.hypot(x-c.x,z-c.z)<=this.ring!.inner;}
  /** It comes on a stand of its own, and only the stand enters and leaves the scene: what a builder lets go of when its picture
   *  is `removed` (a loaded model, a fire, a tube) stays until the picture itself is let go of, shown before or not. */
  pictureThen({e,defs,before}:{e:Entity;defs:StoredDef[];before?:{state:Record<string,unknown>;since:number}}):Made|null{
    const m=this.model;if(!m)return null;
    for(const d of defs)if(!m.defs.has(d.ref)){m.defs.set('sha:'+d.hash,d);m.defs.set(d.ref,d);}
    const def=m.resolvedDef(e.def),then=before&&{prev:before.state,since:before.since,place:[] as((us:number)=>void)[]},object=def&&this.build(e,def,{preview:true,...(then?{then}:{})});if(!object)return null;
    if(e.s!==undefined)object.scale.setScalar(e.s);
    // what `draw` adds by a thing's state: running water, plants, and each frame its glow, its flame and what turns while it runs
    {const jets=waterJets(def as never,e.state,e.params??{});if(jets)object.add(jets);}
    if(isGrowingDef(def as never)||object.userData.lookGrowth!==undefined){const look=this.plantsNow(object,e,def);object.add(plantGroup(seedOf(e.id),look));setPatch(object,look.m);}
    const c=def.components,runs=hasMotion(def)&&(hasFlames(def)||!hasMotion({...def,components:{...c,light:undefined,lights:undefined,spin:undefined}} as StoredDef));
    // of one that moves otherwise (a car) its lamps alone: lit as they were then (#11079)
    const step=runs?(t:number)=>animate(object,e,def,t,{y:0,yaw:0}):c.light||c.lights?(t:number)=>syncLightGlow(object,e,def,m,t):undefined;step?.(this.now/1000);
    // #12178: a ring whose seats the world moves goes round with them; of one that moves otherwise too (`runs` is false) its ring alone
    const ring=c.spin&&((t:SeatTurn|null)=>{object.userData.seatTurn=t??undefined;if(t&&!runs&&!object.userData.tick)animate(object,e,{...def,components:{spin:c.spin}} as StoredDef,0,{y:0,yaw:0});});
    weather(object,e,e.s??1);
    this.retainGeometry(object);
    // what it gave off then, in puffs of its own time; only while the picture stands in the scene
    const gave=(def as GivesOffDef).gives_off?`then ${this.picturesThen++}`:null;if(gave)this.givesOff().put(gave,def as GivesOffDef,e.state,()=>{for(let o:THREE.Object3D|null=object;o;o=o.parent)if(o===this.thingsGroup)return object;return null;},object,e.id);
    const stand=new THREE.Group();stand.name=object.name;stand.userData.laid=!!meshFor(def)?.world;stand.add(object);
    return{object:stand,...(step?{step}:{}),...(ring?{ring}:{}),...(then?{at:(us:number)=>{for(const f of then.place)f(us);}}:{}),dispose:()=>{stand.removeFromParent();if(gave)this.givenOff?.drop(gave);disposeObject(object);
      if(!this.ring)object.traverse(o=>{const g=(o as THREE.Mesh).geometry;if(g)this.loose.add(g);});
      stand.remove(object);this.releaseGeometry(object);}};
  }
  private recordedItems = new Set<string>();
  private missingItemAt = new Map<string,number>();
  private lightMoves = new Set<string>();
  /** Only active/settling portable emitters, never a per-frame search of the world. */
  *movingLights() {
    for (const id of this.lightMoves) {
      const d=this.drawn.get(id);
      if(!d) { this.lightMoves.delete(id); continue; }
      if(d.settled&&!this.held.has(id)&&!this.recordedItems.has(id))this.lightMoves.delete(id);
      yield id; // one last final-position update when settling finishes
    }
    yield* this.lamps.keys();
  }
  lightObject(id:string) { return this.drawn.get(id)?.obj??this.lamps.get(id)?.obj; }
  /** #12091: the lamps drawn in hands, by the id they are held by: their light goes along (world-env.ts). A picture made for a
   *  past moment stands among the things and is told by `lightCandidates`. */
  private readonly lamps = new Map<string,{e:Entity;def:StoredDef;obj:THREE.Object3D}>();
  heldLamps() { return [...this.lamps.values()].filter((l) => l.obj.parent !== this.thingsGroup); }
  /** Authoritative small-item poses share the figure's take clock, including
   * approach/grasp/release. Live world diffs may arrive ahead of that clock. */
  itemPoses(entities:Record<string,{p:readonly number[];yaw:number}>) {
    const seen=new Set<string>();
    for(const [id,pose]of Object.entries(entities)) {
      const e=this.model?.entities.get(id);
      if(!e||!this.model?.resolvedDef(e.def)?.tags.includes('recorded-item'))continue;
      seen.add(id);this.recordedItems.add(id);
      this.missingItemAt.delete(id);
      const p=this.overrides.get(id)??new THREE.Vector3();p.set(pose.p[0],pose.p[1],pose.p[2]);this.overrides.set(id,p);this.overrideYaw.set(id,pose.yaw);this.live.add(id);
      if(this.model.resolvedDef(e.def)?.components.light||this.model.resolvedDef(e.def)?.components.lights)this.lightMoves.add(id);
    }
    for(const id of this.recordedItems)if(!seen.has(id)) {
      const d=this.drawn.get(id),last=this.overrides.get(id);
      if(d&&last&&d.to.p.distanceToSquared(last)>.0001){
        const since=this.missingItemAt.get(id)??this.now;this.missingItemAt.set(id,since);
        if(this.now-since<1000)continue; // short write-back grace; a later owner move must never freeze the old pose forever
      }
      this.recordedItems.delete(id);this.missingItemAt.delete(id);this.overrides.delete(id);this.overrideYaw.delete(id);if(d)d.settled=false;
    }
  }
  /** Names of world-level god things with a native ride twin: the god's balloons (def carrier + tag balloon). One with no
   *  name (a new-engine world's balloon, recorded under its thing's id) goes by its id. #4932: and the things driven over
   *  the ground, by their ids: a name may be another thing's too. */
  rideNames(): string[] {
    if (!this.model) return [];
    const out: string[] = [];
    for (const e of this.model.entities.values()) { if (e.in.parent !== 'world') continue; const def = this.model.resolvedDef(e.def) as (StoredDef & { components: Record<string, unknown> }) | undefined; if (def && isRideBalloonDef(def)) out.push(e.name || e.id); }
    for (const id of drivenThings()) if (this.model.entities.get(id)?.in.parent === 'world') out.push(id);   // #4932
    return out;
  }
  /** D1: native carrier ids of world-level god rides that are not balloons (a ferris wheel, a carousel): the thing stays
   *  where the god put it; World draws a car at its twin (WorldRideCars). */
  rideCars(): string[] {
    if (!this.model) return [];
    const out: string[] = [], m = this.model;
    for (const e of m.entities.values()) { if (e.in.parent !== 'world') continue; const def = m.resolvedDef(e.def) as (StoredDef & { components: Record<string, unknown> }) | undefined; if (def && isRideCarrierDef(def) && !isRideBalloonDef(def) && !hasOwnCars(def)) out.push(carrierIdOf(e, id => m.entities.has(id))); }
    return out;
  }
  /** #1976: of rideCars, the ferris wheels (their car is fixed to the rim): native carrier id → the wheel's world x, z. */
  rideCarWheels(): Map<string, [number, number]> {
    const out = new Map<string, [number, number]>(), m = this.model; if (!m) return out;
    for (const e of m.entities.values()) { if (e.in.parent !== 'world') continue; const def = m.resolvedDef(e.def) as (StoredDef & { components: Record<string, unknown> }) | undefined; if (def && isRideCarrierDef(def) && !isRideBalloonDef(def) && !hasOwnCars(def) && (def.tags ?? []).includes('ferris-wheel')) { const wp = m.worldPose(e); out.set(carrierIdOf(e, id => m.entities.has(id)), [wp.x, wp.z]); } }
    return out;
  }
  /** #2198: world-level god rides ridden in their own cars (a big wheel's gondolas): native carrier id → the thing's id. */
  rideWheels(): Map<string, string> {
    const out = new Map<string, string>(), m = this.model; if (!m) return out;
    for (const e of m.entities.values()) { if (e.in.parent !== 'world') continue; const def = m.resolvedDef(e.def) as (StoredDef & { components: Record<string, unknown> }) | undefined; if (def && isRideCarrierDef(def) && hasOwnCars(def)) out.set(carrierIdOf(e, id => m.entities.has(id)), e.id); }
    return out;
  }
  /** #2198: where the ride on this wheel is now (its floor point, world metres) and whether it is going round; null when
   *  nobody rides. The wheel turns its gondola to it (gen-mesh/motion.ts rideTurn). */
  wheelRide(id: string, ride: { p: readonly number[]; aloft: boolean } | null) { const d = this.drawn.get(id); if (d) d.obj.userData.wheelRide = ride ?? undefined; }
  /** #6812: the turn the world's seats give this thing's ring now (v2-engine/seat-turns.ts); its spin draws that angle,
   *  not its own clock (gen-mesh/motion.ts animate). Null: its spin is the page's own again. */
  seatTurn(id: string, turn: { axis: 'x' | 'y' | 'z'; angle: number } | null) { const d = this.drawn.get(id); if (d) d.obj.userData.seatTurn = turn ?? undefined; }
  /** #6812: the things bodies are in now (the take's `seatIn`), each with the move its drawing made from where it rests
   *  at its last frame (null: drawn where it rests). A thing someone is in keeps that move each frame. */
  private readonly carriers = new Map<string, THREE.Matrix4 | null>();
  private readonly restMatrix = new THREE.Matrix4();
  private readonly restTurn = new THREE.Quaternion();
  private readonly givenTurn = new THREE.Quaternion();
  /** #11074: how far each boat whose exact place is given is let go to the water. */
  private readonly afloat = new Map<string, LetGo>();
  /** #6812: the things bodies are in; a thing nobody is in any more is forgotten. */
  carrying(ids: ReadonlySet<string>) { for (const id of this.carriers.keys()) if (!ids.has(id)) this.carriers.delete(id); for (const id of ids) if (!this.carriers.has(id)) this.carriers.set(id, null); }
  /** #6812: the move thing `id`'s drawing makes from where it rests (world frame), as of its last frame; null when it is
   *  drawn where it rests or is not one `carrying` named. */
  drawnMoveOf(id: string): THREE.Matrix4 | null { return this.carriers.get(id) ?? null; }
  /** #8444: the move for a body seated at `seat` (world metres) in thing `id`: the thing's own drawn move, then that of
   *  the part its looks table moves (gen-mesh/vocab-look.ts: a see-saw's plank) when the seat lies on that part as it
   *  was built, so a rider goes up and down with the end it sits on. No kind is named: any part a looks row moves
   *  carries what sits on it. Null when neither moves. #11206: looking back, that is the picture of the thing as it was then
   *  (`pastThings`), where one stands in its place: today's is hidden, and its parts are where they are now.
   *  A thing that shares its picture with others in its state has no parts of its own: those of the picture, put where it stands. */
  drawnMoveAt(id: string, seat: readonly number[]): THREE.Matrix4 | null {
    const then = this.past.get(`${id}@then`), whole = this.carriers.get(id) ?? null, now = this.drawn.get(id), shared = now?.inst ? this.sharedPictures.get(now.inst) : undefined;
    if (shared) { shared.position.copy(now!.obj.position); shared.quaternion.copy(now!.obj.quaternion); shared.scale.copy(now!.obj.scale); shared.updateMatrixWorld(true); }
    const obj = then?.pose && then.made ? then.made.object : shared ?? now?.obj;
    if (!obj) return whole;
    const p = this.seatPoint.set(seat[0], seat[1], seat[2]);
    if (whole) p.applyMatrix4(whole);   // where the seat is on the thing as it is drawn now, like its parts below
    p.applyMatrix4(this.thingInv.copy(obj.matrixWorld).invert());   // #11201: in the thing's own frame, where a part's box is the same however the thing is turned or rolls on the water
    let part: THREE.Object3D | null = null;
    obj.traverse((o) => {
      if (part || !o.userData.looksRest || !o.parent) return;
      o.updateWorldMatrix(true, true);   // the frame has moved the thing, not yet its parts
      const r = o.userData.looksRest as { rot: number[]; pos: number[]; scale: number[] };
      this.partRest.compose(this.restPos.fromArray(r.pos), this.restQuat.setFromEuler(this.restEuler.set(r.rot[0], r.rot[1], r.rot[2], o.rotation.order)), this.restScale.fromArray(r.scale)).premultiply(o.parent.matrixWorld);
      const known = obj === shared ? this.partBoxes.get(o) : undefined;   // the parts of a picture kept only to look at never move
      if (known) this.partBox.copy(known.on);
      else {
        this.partBox.makeEmpty();   // drawn now; brought back to how it was built below
        o.traverse((m) => { const at = (m as THREE.Mesh).geometry?.getAttribute('position'); if (!at) return; this.partMove.multiplyMatrices(this.thingInv, m.matrixWorld); for (let i = 0; i < at.count; i++) this.partBox.expandByPoint(this.restPos.fromBufferAttribute(at, i).applyMatrix4(this.partMove)); });
        if (this.partBox.isEmpty()) return;
        this.partBox.applyMatrix4(this.invMove.multiplyMatrices(this.thingInv, o.matrixWorld).invert()).applyMatrix4(this.partMove.multiplyMatrices(this.thingInv, this.partRest)).expandByScalar(SEAT_ON_PART_M); this.partBox.min.y += SEAT_ON_PART_M + SEAT_OVER_UNDERSIDE_M;
      }
      if (obj === shared && !known) this.partBoxes.set(o, { on: this.partBox.clone(), at: null });
      if (!this.partBox.containsPoint(p)) return;
      if (known?.at) this.partBox.copy(known.at);
      else {
        this.partBox.makeEmpty(); this.invMove.copy(o.matrixWorld).invert().premultiply(this.partRest).premultiply(this.thingInv);
        o.traverse((m) => { const at = (m as THREE.Mesh).geometry?.getAttribute('position'); if (!at) return; this.partMove.multiplyMatrices(this.invMove, m.matrixWorld); for (let i = 0; i < at.count; i++) this.partBox.expandByPoint(this.restPos.fromBufferAttribute(at, i).applyMatrix4(this.partMove)); });
        const its = obj === shared && this.partBoxes.get(o); if (its) its.at = this.partBox.clone();
      }
      const { min, max } = this.partBox;
      if (Math.max(min.x - p.x, p.x - max.x, min.z - p.z, p.z - max.z) <= SEAT_BESIDE_PART_M) part = o;
    });
    if (!part) return whole;
    const move = drawnMove(this.partRest, (part as THREE.Object3D).matrixWorld, this.partMove);
    if (still(move)) return whole;
    return whole ? move.multiply(whole) : move;
  }
  /** By the key of its copies, a picture with parts that a looks table moves: only looked at (`drawnMoveAt`), never drawn. */
  private readonly sharedPictures = new Map<string, THREE.Object3D>();
  /** Of its parts, in the thing's frame: the box a seat on the part lies in, and the part's own as it was built. */
  private readonly partBoxes = new WeakMap<THREE.Object3D, { on: THREE.Box3; at: THREE.Box3 | null }>();
  private readonly thingInv = new THREE.Matrix4(); private readonly seatPoint = new THREE.Vector3(); private readonly invMove = new THREE.Matrix4(); private readonly partRest = new THREE.Matrix4();
  private readonly partMove = new THREE.Matrix4(); private readonly partBox = new THREE.Box3(); private readonly restPos = new THREE.Vector3();
  private readonly restQuat = new THREE.Quaternion(); private readonly restEuler = new THREE.Euler(); private readonly restScale = new THREE.Vector3();
  /** PERF-STREAM: top-level things by name, rebuilt when the world's records change (poseOverride ran a find over every
   *  record for every ride on every frame: 4 s of a 50,000-thing world's first half minute). */
  private names: { key: object; size: number; map: Map<string, Entity> } | null = null;
  private entityNamed(name: string): Entity | undefined {
    const m = this.model; if (!m) return undefined;
    const key = typeof m.safetyCacheKey === 'function' ? m.safetyCacheKey() : {};   // a plain fixture model (tests): scanned every time
    if (!this.names || this.names.key !== key || this.names.size !== m.entities.size) {
      const map = new Map<string, Entity>();
      for (const e of m.entities.values()) if (e.name && e.in.parent === 'world' && !map.has(e.name)) map.set(e.name, e);
      this.names = { key, size: m.entities.size, map };
    }
    const top = m.entities.get(name);   // a ride with no name goes by its id, and a driven thing (rideNames)
    return this.names.map.get(name) ?? (top?.in.parent === 'world' ? top : undefined);
  }
  /** K4 (0.135): the id of the top-level thing named `name` (a new-engine world records a ride under its thing's id). */
  idNamed(name: string): string | undefined { return this.entityNamed(name)?.id; }
  /** #12105: every lamp of the world, drawn or not: on a phone a town far off keeps its light where its lamp posts are left out. Listed anew when a lamp changes. */
  private allLamps(): Entity[] {
    const m = this.model!, l = this.lampList; if (l && l.model === m && l.seq === this.lightSeq) return l.ids.flatMap((id) => m.entities.get(id) ?? []);
    const all = [...m.entities.values()].filter((e) => this.lampOf(e)); this.lampList = { model: m, seq: this.lightSeq, ids: all.map((e) => e.id) }; return all;
  }
  private lampList: { model: WorldModel; seq: number; ids: string[] } | null = null;
  /** PERF-STREAM: the records a scan of the world's lights should visit: under streaming only the drawn things (a lamp beyond
   *  the ring lights nothing anyone sees); else null (every record, as before). world-env.ts. #10372: looking back, what is not as it
   *  is today is read as it was then: in its state, where it stood, or not at all. */
  lightCandidates(): Iterable<Entity> | null {
    if (this.budget && !this.past.size) return this.allLamps();
    const m = this.model; if (!m || (!this.ring && !this.past.size)) return null;
    const out: Entity[] = [], then = (e: Entity, { p, q: [w, x, y, z] }: NonNullable<PastThings[string]['pose']>): Entity => e.shape ? e
      : { ...e, in: { parent: 'world' }, p: [...p], r: Math.atan2(2 * (w * y + x * z), 1 - 2 * (x * x + y * y)), s: e.in.parent === 'world' ? e.s : m.worldPose(e).s } as Entity;
    for (const id of (this.ring && !this.budget ? this.drawn : m.entities).keys()) {
      const e = m.entities.get(id), past = this.past.get(id);
      if (e && past?.pose !== null) out.push(past ? then(e, past.pose) : e);
    }
    for (const [id, { made, e, pose }] of this.past) if (made && e && pose) out.push({ ...then(e, pose), id });
    return out;
  }
  /** Draw the god thing named `name` where its native twin is (`p`: the recorded engine position), or at its own pose (null).
   *  A thing moored aloft keeps its own height above the ground (drawn y = recorded y + its lift); one standing on the ground
   *  (lift < 0.5 m) draws at the recorded y, so the cabin floor is where Core stands the riders. A driven thing always does:
   *  what is under a boat is the bed of its water (#10758). */
  poseOverride(name: string, p: readonly [number, number, number] | null, yaw?: number) {
    const e = this.entityNamed(name);
    if (!e) return;
    if (!p) { this.setOff.delete(e.id); this.overrideYaw.delete(e.id); if (this.overrides.delete(e.id)) { const d = this.drawn.get(e.id); if (d) d.settled = false; } return; }
    const d = this.drawn.get(e.id); if (!d) return;
    if (this.nativeTransports.has(e.id)) this.level(d);
    const g = this.groundAt(d.to.p.x, d.to.p.z) ?? 0;
    // Only a drift: where it sets off from its place, drawn beside it (it drifts 6 m at most). A page that opens in the middle of its way, or
    // jumps to its setting off from a time when it lay on another shore, draws it there at once; so does one it is not seen in yet.
    if (d.motion && d.obj.visible && !this.overrides.has(e.id) && Math.hypot(p[0] - d.to.p.x, p[2] - d.to.p.z) < 3) {
      const x = d.obj.position.x - d.to.p.x, z = d.obj.position.z - d.to.p.z, turned = d.obj.rotation.y - d.motion.yaw;
      if (Math.hypot(x, z) < 7) this.setOff.set(e.id, { x, z, yaw: Math.atan2(Math.sin(turned), Math.cos(turned)), t: 0 }); // turned back the short way round
    }
    const v = this.overrides.get(e.id) ?? new THREE.Vector3(); const lift = d.to.p.y - g; v.set(p[0], (lift < 0.5 || drivenThings().has(e.id) ? 0 : lift) + p[1], p[2]); this.overrides.set(e.id, v); this.live.add(e.id);  // BALLOON-BODY: a basket standing on the ground draws its floor at the twin's floor (its riders' feet)
    if (yaw === undefined) this.overrideYaw.delete(e.id); else this.overrideYaw.set(e.id, yaw);
  }

  private transported = new Set<string>();
  /** The recorded native load owns its airborne pose, not the slower world-edit
   * stream. Only active human grips and their settling loads are visited. */
  transportPoses(entities: Record<string, {p: readonly number[]; yaw: number; roll?: number; state: Record<string, unknown>}>, bodies: readonly string[]) {
    const held = new Set<string>();
    for (const body of bodies) {
      const grip = entities[body]?.state.grip as {entity?: string} | undefined;
      const contact = entities[body]?.state.carryContactV1 as {item?: string} | undefined;
      const id = grip?.entity ?? contact?.item, e = id && this.model?.entities.get(id);
      // PC03 (#682): a loose material carried by the native crew carry follows its recorded pose the same way
      const tags = e && this.model?.resolvedDef(e.def)?.tags;
      if (e && (tags?.includes('upright-carry') || tags?.includes('loose-material'))) { held.add(e.id); this.transported.add(e.id); }
    }
    for (const id of this.transported) {
      const e = entities[id], d = this.drawn.get(id);
      if (!e || !d) { this.transported.delete(id); this.overrides.delete(id); this.overrideYaw.delete(id); this.overrideRoll.delete(id); continue; }
      const p = e.p;
      if (!held.has(id) && d.to.p.distanceToSquared(new THREE.Vector3(p[0], p[1], p[2])) < .0001) {
        this.transported.delete(id); this.overrides.delete(id); this.overrideYaw.delete(id); if (this.overrideRoll.delete(id)) { const r = this.model?.entities.get(id)?.r; d.obj.rotation.z = Array.isArray(r) ? r[2] : 0; } d.settled = false; continue;
      }
      const pose = this.overrides.get(id) ?? new THREE.Vector3();
      pose.set(p[0], p[1], p[2]); this.overrides.set(id, pose); this.overrideYaw.set(id, e.yaw); if (e.roll || this.overrideRoll.has(id)) this.overrideRoll.set(id, e.roll ?? 0); this.live.add(id);
    }
  }

  update(dt: number, nowMs: number, baseGround?: THREE.Object3D) {
    this.now = nowMs;
    if (!this.active) return;
    this.sites.update(nowMs);
    if (this.undrawn.size) this.drawAgain();
    if (this.groundLeft) this.groundAgain();
    if (this.joins.size) this.drawJoin();
    if (this.far && !this.building) this.groundStep(performance.now() + STREAM_SECTOR_MS);   // #10191
    if (this.ring && !this.building) this.streamStep();   // PERF-STREAM
    const moving = !this.immutable && arrivalOver();
    // W2b: fill old Eden's generated surface patterns (brick, ashlar, clapboard, tile, slate, turf blades) a few rows a
    // frame; until now only old Eden's own layer did, so entity worlds drew the flat placeholders. No-op once complete.
    stepSurfaceKit(2);
    if (this.horizon) this.horizon.visible = this.horizonBy.size === 0;
    if (!this.immutable && nowMs - this.lastSeqCheck > 20_000 && this.signal) {  // cheap heartbeat: did we miss anything while the socket was down?
      this.lastSeqCheck = nowMs;
      // G8: a changed moderation veto also takes the whole (server-filtered) picture again
      void fetch(this.api('/v1/world/seq'), { signal: this.signal }).then((r) => (r.ok ? r.json() : null)).then((j: { seq: number; builds?: number; moderation?: { version?: unknown; hidden?: unknown } } | null) => { if (!this.signal?.aborted && j) { if (noteModeration(j.moderation) || j.seq > Math.max(this.seq,this.bufferedSeq)) void this.resync(); else this.sites.checkRevision(j.builds); } }).catch(() => {});
    }
    const frame = ++this.frame;
    // the entity terrain is the only ground: hide the native backdrop and the native floor planes (a flat
    // plane at y ≈ 0 would cover every pond, river and cut below it)
    // PERF-PASSES: the walk over the native group (~1 ms a frame on Eden 2026, a no-op after the first) runs when the group
    // or its children change and every 30th frame (a plane added deeper is hidden within half a second)
    if (baseGround && (baseGround !== this.baseGround || baseGround.children.length !== this.baseChildren || frame % 30 === 0)) {
      this.baseGround = baseGround; this.baseChildren = baseGround.children.length;
      baseGround.traverse((o) => { if ((o.name === 'outside-ground' || o.name === 'commons-ground' || (o.parent === baseGround && (o as THREE.Mesh).isMesh && (o as THREE.Mesh).geometry?.type === 'PlaneGeometry')) && !this.hiddenBase.has(o)) { o.visible = false; this.hiddenBase.add(o); } });
    }
    const view = this.viewer;
    // P1 phones: frozen things skip the matrix walk on the promise that what they hang from does not move; if it ever does, thaw all
    if (this.freezeSettled && !this.thingsGroup.matrixWorld.equals(this.frozenUnder)) { this.frozenUnder.copy(this.thingsGroup.matrixWorld); for (const [id, d] of this.drawn) if (d.frozen) { this.thaw(d); this.live.add(id); } }
    // Entry 34: taps run to their basin unless a held can catches the stream this frame (below); growth and wilt ease
    for (const jets of this.tapJets.values()) (jets.material as THREE.ShaderMaterial).uniforms.uDrop.value = jets.userData.dropDefault;
    this.stepSteam(); this.givenOff?.step();
    for (const [id, tw] of this.plantTweens) {
      const d = this.drawn.get(id), grp = d?.obj.getObjectByName('plant growth') as PlantGroup | undefined;
      if (!d || !grp) { this.plantTweens.delete(id); continue; }
      if (d.frozen) { this.thaw(d); this.live.add(id); }
      const k = easeInOut((nowMs - tw.t0) / tw.dur), look = { g: tw.from.g + (tw.to.g - tw.from.g) * k, w: tw.from.w + (tw.to.w - tw.from.w) * k, m: tw.from.m + (tw.to.m - tw.from.m) * k };
      posePlants(grp, look); setPatch(d.obj, look.m); d.obj.updateMatrixWorld(true); this.plantShown.set(id, look);
      if (k >= 1) this.plantTweens.delete(id);
    }
    // PERF-EVENTLOOP: no pass over the drawn things. Settled still things (Eden 2026: ~4,600 of 4,877; a 50,000-thing world: nearly
    // all) cost nothing per frame: what can change about them arrives as an event (a diff redraws, a host's cut moves, a lamp
    // level steps, a hand or a twin wakes) and lands in a small set. The passes below each walk one such set.
    for (const id of this.openings) { const d = this.drawn.get(id); if (!d?.opening) this.openings.delete(id); else if (!stepOpeningMotion(d.opening, nowMs)) { d.opening = undefined; this.openings.delete(id); } }
    this.hostPass();
    for (const id of this.keptIn.keys()) this.visDirty.add(id);   // entry 42: a kept thing follows its box's lid and the hand on it (a 200 ms window: read every frame; a handful)
    if (this.visDirty.size) { for (const id of this.visDirty) { const d = this.drawn.get(id); if (d && !this.live.has(id)) this.refreshVisibility(id, d, nowMs); } this.visDirty.clear(); }
    this.glowPass(nowMs, frame);
    for (const id of this.live) {
      const d = this.drawn.get(id); if (!d) { this.live.delete(id); continue; }
      if (d.thaw) this.thaw(d);
      // PERF-PASSES: a settled instanced thing (3,263 of Eden 2026's 4,877) keeps its slot, pose and scale; only its interior
      // visibility (its building's cut, far furniture on a phone) can change.
      // P1: a settled, still thing (eased in, no motion, not ridden or held) keeps its pose: only its interior visibility can
      // change. On the freeze tiers a lamp whose only motion is its glow counts as still too (glowPass keeps its level).
      // PERF-EVENTLOOP: either leaves `live` after this still pass and is not visited again until an event wakes it.
      const stillInst = !!d.inst && !!d.settled && !d.motion && !d.removing && d.obj.userData.cupShown === undefined && !this.overrides.has(id) && !this.nativeTransports.has(id) && !this.held.has(id) && !this.pours.has(id);
      if (stillInst || (d.settled && !d.inst && (!d.motion || (this.freezeSettled && d.motion.glowOnly)) && !d.removing && !this.overrides.has(id) && !this.nativeTransports.has(id) && !this.held.has(id))) { this.stillPass(id, d, nowMs); this.lies(id, d); this.live.delete(id); continue; }
      if (this.lain.has(id) && (this.held.has(id) || this.overrides.has(id) || this.nativeTransports.has(id))) this.left(id);
      if (d.frozen) this.thaw(d);
      const past = (nowMs - d.t0) / 1000 / d.dur, t = d.glides ? Math.min(1, Math.max(0, past)) : easeOut(past);
      const drawnAt = d.motion ? this.drawnAt.copy(d.obj.position) : null;
      d.obj.position.lerpVectors(d.from.p, d.to.p, t);
      // entry 44: a mug being drunk from or rinsed follows the drawn hand (its figure's cup pose), not the recorded item pose:
      // the engine's mug is the same timeline resolved on a 1.75 m body, the drawn one on this rig's own lips
      const cupHand = !d.removing && this.held.has(id) && !d.obj.userData.handleGrip && this.cupHeld(id, d);
      const ride = cupHand ? undefined : this.overrides.get(id); if (ride) { d.obj.position.copy(ride); const yaw = this.overrideYaw.get(id); if (yaw !== undefined) d.obj.rotation.y = -yaw; const roll = this.overrideRoll.get(id); if (roll !== undefined) d.obj.rotation.z = roll; }
      const native=this.nativeTransports.get(id);if(native){d.obj.position.fromArray(native.p);d.obj.quaternion.set(native.q[1],native.q[2],native.q[3],native.q[0]);}
      const s = d.from.s + (d.to.s - d.from.s) * t;
      d.obj.scale.setScalar(s);
      // #6519: a drop-in later in its edit's queue is not shown before it starts
      const shown = this.interiorVisible(id, d) && !this.juggled?.has(id) && (d.removing || nowMs >= d.t0);
      const inHand = !native && (cupHand || (!ride && !d.removing && this.held.has(id) && (d.obj.userData.handleGrip ? this.handleHeld(id, d) : this.handPoint(this.held.get(id)!, d.obj.position))));
      if (!inHand || !d.obj.userData.cupShown) this.cupWater(id, null);
      if (!inHand && this.pours.has(id)) this.pours.get(id)!.visible = false;
      if (d.inst) {
        if (d.removing && t >= 1) { this.instancer.remove(d.inst, id); this.drawn.delete(id); this.left(id); continue; }
        if (native || inHand || ride || !d.settled || shown !== (d.shown ?? true) || d.obj.userData.cupShown !== undefined) { if (d.obj.userData.cupShown === false) d.obj.userData.cupShown = undefined; const r=this.nativeTransports.has(id)?this.nativeEuler.setFromQuaternion(d.obj.quaternion,'YXZ'):d.obj.rotation; this.instancer.set(d.inst, id, d.obj.position, r.y, shown ? d.obj.scale.x : 0, [r.x, r.z]); d.shown = shown; if (t >= 1) d.settled = true; }
        continue;
      }
      d.obj.visible = shown;
      if (d.removing && t >= 1) { this.motionInstancer.untrack(d.obj); this.thingsGroup.remove(d.obj); disposeObject(d.obj); this.releaseGeometry(d.obj); this.drawn.delete(id); this.left(id); continue; }
      if (t >= 1 && (!d.motion || (this.freezeSettled && d.motion.glowOnly)) && !d.removing && !ride && !inHand && !d.opening) d.settled = true;   // #11023: a door still swinging is not at rest: frozen now, it was drawn as good as shut from then on
      else if (t >= 1 && !d.removing && !ride && !inHand && this.lain.get(id)?.t0 !== d.t0) this.lies(id, d);   // it keeps moving about its place: told once, when it has come there
      // P1: a hidden thing (a storey its building hides, or far furniture on a phone) is not animated: nobody sees it
      // P7b: things stay at their stored pose under the arrival card (the creatures' first route search was ~0.09 s of a 4x
      // phone's card); nobody sees motion before the card is gone
      // PERF-PASSES: a motion thing wholly outside the view (a conservative sphere measured once it settled) is animated every
      // 2nd frame when it moves about (a route, a creature's rig), every 4th otherwise: motion is a function of world time,
      // so it is exactly where it would be when it comes into view. In view, held or ridden: every frame, as before.
      // #6812: a thing someone is in keeps the move its drawing makes from where it rests (v2-engine/drawn-frame.ts)
      // #11074: a boat the world has at rest, level, lies in the water there as any other (one that is carried is held as it is)
      // it goes to the water, and out of it, softly (gen-mesh/afloat.ts letGo)
      const boat = native && d.motion && isBoat(d.motion.def) && !d.removing ? letGo(this.afloat, id, Math.abs(native.q[1]) + Math.abs(native.q[3]) < 1e-3 && atWater(d.obj, native.p, nowMs / 1000), native.p[1], dt) : null, afloat = !!boat?.k;
      if (!boat && this.afloat.size) this.afloat.delete(id);
      const restYaw = afloat ? 2 * Math.atan2(native!.q[2], native!.q[0]) : d.motion ? (ride && this.overrideYaw.has(id) ? -this.overrideYaw.get(id)! : d.motion.yaw) : d.obj.rotation.y;
      // #11469: out of view it skips frames, and stays where its motion had it last. Drawn at its resting place in those, it
      // flashed there, before whoever looked at that place. Asked before a carrier's matrix is set to where it rests.
      const moves = (!native || afloat) && !!d.motion && t >= 1 && !inHand && shown && moving, skips = moves && !!view && !ride && !afloat && !this.motionInView(d, view, d.k! + frame);
      const carrying = this.carriers.has(id) && (!native || afloat); if (boat && !afloat && this.carriers.get(id)) this.carriers.set(id, null);
      // where it rests: its place before its animation, turned by its yaw alone (the animation keeps none of its own)
      if (carrying) { d.obj.updateWorldMatrix(true, false); this.restMatrix.compose(d.obj.position, afloat ? this.restTurn.copy(d.obj.quaternion) : this.restTurn.setFromAxisAngle(UP, restYaw), d.obj.scale); if (d.obj.parent) this.restMatrix.premultiply(d.obj.parent.matrixWorld); }
      if (skips) d.obj.position.copy(drawnAt!);
      else if (moves) animate(d.obj, d.motion!.entity, d.motion!.def, nowMs / 1000, { y: boat ? boat.y : ride ? ride.y : d.to.p.y, yaw: restYaw });
      if (afloat && boat && (boat.k < 1 || boat.y !== native!.p[1])) { const drawn = this.givenTurn.copy(d.obj.quaternion), k = boat.k, p = d.obj.position, [x, y, z] = native!.p, q = native!.q; p.set(x + (p.x - x) * k, y + (p.y - boat.y) * k, z + (p.z - z) * k); d.obj.quaternion.set(q[1], q[2], q[3], q[0]).slerp(drawn, k); }
      if (ride&&!native) { d.obj.position.x = ride.x; d.obj.position.z = ride.z;
        const o = this.setOff.get(id); if (o) { o.t ||= nowMs; const u = (nowMs - o.t) / Math.max(2000, 1000 * Math.hypot(o.x, o.z)), k = 1 - u * u * (3 - 2 * u); if (u >= 1) this.setOff.delete(id); else { d.obj.position.x += o.x * k; d.obj.position.z += o.z * k; d.obj.rotation.y = restYaw + o.yaw * k + (d.obj.rotation.y - restYaw) * (1 - k); /* its animation's own swing comes in as the glide goes out */ } } }
      if ((ride || native || inHand) && !d.motion?.def.components.spin) { const r = roll(d.obj, this.rolled.get(id) ?? null); if (r) { this.rolled.set(id, r); drawnWays.set(id, r); } }   // #4932: its wheels turn by the way it goes
      if (carrying) { d.obj.updateWorldMatrix(true, false); const m = drawnMove(this.restMatrix, d.obj.matrixWorld, this.carriers.get(id) ?? new THREE.Matrix4()); this.carriers.set(id, still(m) ? null : m); }
    }
    // #7084: the pools' culling spheres are measured after this frame's instances are placed, not before: a thing redrawn
    // this frame (a raised part, its tilt changed) took a slot after the sphere was measured and was culled for that frame
    this.instancer.updateBounds(); this.scatterPools.updateBounds();
    void dt;
  }

  /** #9705: where things came to rest, were taken up or went: circles [x, z, radius], the last 1,024 of `n`. For who keeps
   *  an answer about a place (the floors under the lights standing high, world-env.ts) and asks again only there. */
  readonly stirred = { n: 0, at: [] as [number, number, number][] };
  /** Where each thing lay last, and since which move. A moved one eases over, so its old circle is told when it rests. */
  private lain = new Map<string, { at: [number, number, number]; t0: number }>();
  private stir(at: [number, number, number]) { this.stirred.at[this.stirred.n++ % 1024] = at; }
  private left(id: string) { const was = this.lain.get(id); if (was) { this.lain.delete(id); this.stir(was.at); } }
  private lies(id: string, d: Drawn) {
    const p = d.to.p, s = d.sphere, was = this.lain.get(id)?.at;
    // with no sphere (not frozen: an eyes view, a rig, a thing that keeps moving) nothing is measured: its kind's box and a metre, else a reach most stay within
    const box = d.motion?.def.size?.box, reach = box ? Math.hypot(box[0], box[2]) / 2 * d.to.s + 1 : 20;
    const at: [number, number, number] = d.inst ? [p.x, p.z, this.instancer.radius(d.inst) * d.obj.scale.x] : s ? [s.center.x, s.center.z, s.radius] : [p.x, p.z, reach];
    if (was && (was[0] !== at[0] || was[1] !== at[1] || was[2] !== at[2])) this.stir(was);
    this.lain.set(id, { at, t0: d.t0 }); this.stir(at);
  }
  /** PERF-EVENTLOOP: a settled thing's one still pass: its interior visibility, a glow-only lamp's classification (glowPass), and on
   *  the freeze tiers its freeze. It then leaves `live` until an event wakes it. */
  private stillPass(id: string, d: Drawn, nowMs: number) {
    this.refreshVisibility(id, d, nowMs);
    if (d.inst) return;
    if (d.motion?.glowOnly) {
      const kind = glowKind(d.obj, d.motion.entity, d.motion.def);
      this.glowSteady.delete(id); this.glowAnim.delete(id);
      if (kind === 'steady') { this.glowSteady.add(id); if (d.obj.visible && !d.offscreen) this.syncGlow(d, nowMs); else d.glowStale = true; }
      else if (kind === 'patterned') this.glowAnim.add(id);
    }
    if (this.freezeSettled && !d.frozen && !d.noFreeze) this.freeze(d);
  }
  /** PERF-EVENTLOOP: a settled thing reads its interior visibility again (visDirty): an instanced thing rewrites its slot only when
   *  that changed; a drawn one shows or hides (its batch re-prepares); a steady lamp seen with a stale glow syncs. */
  private refreshVisibility(id: string, d: Drawn, nowMs: number) {
    const shown = this.interiorVisible(id, d);
    if (d.inst) { if (shown !== (d.shown ?? true)) { const r=this.nativeTransports.has(id)?this.nativeEuler.setFromQuaternion(d.obj.quaternion,'YXZ'):d.obj.rotation; this.instancer.set(d.inst, id, d.obj.position, r.y, shown ? d.obj.scale.x : 0, [r.x, r.z]); d.shown = shown; } return; }
    if (shown !== d.obj.visible) { d.obj.visible = shown; if (d.frozen) this.staticRevision++; }
    if (shown && d.glowStale && this.glowSteady.has(id) && !this.immutable) this.syncGlow(d, nowMs);
  }
  /** PERF-EVENTLOOP: each interior host's cut and far state, once per host per frame (Eden 2026: 239 buildings hold 3,400 things);
   *  the things of a host whose state moved are read again this frame (visDirty), the rest are not touched. */
  private hostPass() {
    for (const [host, hs] of this.hostState) {
      const o = host.obj; if (!o.parent) continue;   // gone: its things re-resolve (release marked them)
      const it = o.userData.interior as { cut(): number } | undefined;
      const far = !!it && !!this.interiorFrom && o.parent === this.thingsGroup && o.position.distanceToSquared(this.interiorFrom) > this.interiorRange * this.interiorRange, cut = it ? it.cut() : Infinity;
      if (hs ? (!!it && hs.far === far && hs.cut === cut) : !it) continue;
      this.hostState.set(host, it ? { far, cut } : null);
      const deps = this.dependents.get(host.id!); if (deps) for (const id of deps) this.visDirty.add(id);
    }
  }
  /** PERF-EVENTLOOP: glow-only lamps (Eden 2026: ~790). Steady ones share one level (motion.ts steadyGlowAt): when its quantized
   *  value steps, every seen one is synced and the hidden or off-screen ones are marked stale (synced when seen: refreshVisibility,
   *  cull). Patterned ones animate every 4th frame, 16th off screen, as before. Nothing is visited on the other frames. */
  private glowPass(nowMs: number, frame: number) {
    if (!this.freezeSettled) { if (this.glowSteady.size || this.glowAnim.size) { for (const id of this.glowSteady) this.live.add(id); for (const id of this.glowAnim) this.live.add(id); this.glowSteady.clear(); this.glowAnim.clear(); } return; }   // the lamps are motion things again (as before)
    if (this.immutable) return;
    if (this.glowSteady.size) {
      const q = quantizeGlow(steadyGlowAt(nowMs / 1000));
      if (q !== this.glowLevel) { this.glowLevel = q; for (const id of this.glowSteady) { const d = this.drawn.get(id)!; if (d.obj.visible && !d.offscreen) this.syncGlow(d, nowMs); else d.glowStale = true; } }
    }
    for (const id of this.glowAnim) { const d = this.drawn.get(id)!; if (d.obj.visible && ((d.k! + frame) & (d.offscreen ? 15 : 3)) === 0) this.syncGlow(d, nowMs); }
  }
  private syncGlow(d: Drawn, nowMs: number) { animate(d.obj, d.motion!.entity, d.motion!.def, nowMs / 1000, { y: d.to.p.y, yaw: d.motion!.yaw }); d.glowStale = false; }
  /** #441: held sets drawn as flying balls this frame (WorldGames): each is drawn whole or as balls, never both. */
  private juggled?: ReadonlySet<string>;
  setJuggled(sets: ReadonlySet<string>) { this.juggled = sets; }
  /** Viewer B7: where a body's figure holds a carried thing — the palm of its raised hand (the carrying arm is posed to
   *  the engine's hand point; the free one hangs lower), or between both palms when they are level (two-handed / seated).
   *  The figure is the native people view's rig, found in the scene by its name (= the body's engine id). False when the
   *  body has no figure here (no takes yet, or a stand-in): then the thing stays at the body entity's carry slot. */
  private handPoint(body: string, out: THREE.Vector3): boolean {
    const f = this.figureOf(body); if (!f) return false;
    f.holder.updateWorldMatrix(true, true);
    const palm = (k: 0 | 1, v: THREE.Vector3) => { f.wrists[k].getWorldPosition(v); const kn = f.knuckles[k]; if (kn) v.lerp(kn.getWorldPosition(_v3), 0.5); return v; };
    palm(0, _pl); palm(1, _pr);
    if (Math.abs(_pl.y - _pr.y) < 0.06) out.copy(_pl).lerp(_pr, 0.5); else out.copy(_pl.y > _pr.y ? _pl : _pr);
    return true;  // its base at the palm centre (a seated figure's palms rest on the thighs: lower would sink into them)
  }
  /** Entry 44: a mug being drunk from or rinsed is drawn where its holder's figure says (humans.ts `cupPose`: the cup
   *  timeline's pose moved with the drawn palm), tilted; the tap's stream ends in it, rinse water shows in it and runs out
   *  of its rim into the basin. What is drawn is published on the mug (`cupDebug`) for proofs. */
  private cupHeld(id: string, d: Drawn): boolean {
    const f = this.figureOf(this.held.get(id)!), cp = f?.holder.userData.cupPose as { item: string; base: THREE.Vector3; q: THREE.Quaternion; water: number; outflow: number; tilt: number; atLips: boolean; lips: number[]; rimNear: number[]; palm: number[]; target: number[]; grip: number } | undefined;
    if (!f || !cp || cp.item !== id) { if (d.obj.userData.cupShown) { d.obj.userData.cupShown = false; d.obj.quaternion.setFromAxisAngle(_yAxis, d.obj.rotation.y); } return false; }
    d.obj.userData.cupShown = true;
    d.obj.position.copy(cp.base); d.obj.quaternion.copy(cp.q);
    const s = d.obj.scale.x, up = _vs.set(0, 1, 0).applyQuaternion(cp.q);
    // the water's surface in the mug (horizontal, at its level up the axis), and the opening a tap's stream falls into
    const level = CUP_RIM.floor + (CUP_RIM.full - CUP_RIM.floor) * cp.water, surface = _v3.copy(cp.base).addScaledVector(up, level * s);
    for (const jets of this.tapJets.values()) {
      const n = jets.getWorldPosition(_vn);
      if (Math.hypot(surface.x - n.x, surface.z - n.z) < 0.08 && surface.y < n.y - 0.01) (jets.material as THREE.ShaderMaterial).uniforms.uDrop.value = (n.y - surface.y) / Math.max(0.01, jets.parent?.getWorldScale(_vr).y ?? 1);
    }
    this.cupWater(id, cp.water > 0.02 && cp.tilt > -0.6 ? { at: surface, r: (CUP_RIM.r - 0.002) * s * Math.max(0.5, up.y) } : null);
    // the rinse water leaving the lowest point of the rim, falling into the basin under it
    let pour = this.pours.get(id), rim: number[] | null = null, drop = 0;
    if (cp.outflow > 0.003) {
      let low = Infinity; const p = new THREE.Vector3();
      for (let i = 0; i < 16; i++) { const a = (i / 16) * Math.PI * 2; p.set(Math.cos(a) * CUP_RIM.r * s, CUP_RIM.h * s, Math.sin(a) * CUP_RIM.r * s).applyQuaternion(cp.q).add(cp.base); if (p.y < low) { low = p.y; rim = p.toArray(); } }
      let floor = rim![1] - 0.3; for (const jets of this.tapJets.values()) { const n = jets.getWorldPosition(_vn); if (Math.hypot(rim![0] - n.x, rim![2] - n.z) < 0.4) floor = n.y - Number(jets.userData.dropDefault ?? 0.3) * (jets.parent?.getWorldScale(_vr).y ?? 1); }
      drop = Math.max(0.03, rim![1] - floor);
      const dir = _vo.set(up.x, 0, up.z); if (dir.lengthSq() < 1e-6) dir.set(1, 0, 0); dir.normalize();
      if (!pour) { pour = spoutJets(SPOUT_SPEED); this.thingsGroup.add(pour); this.pours.set(id, pour); }
      const u = (pour.material as THREE.ShaderMaterial).uniforms;
      pour.position.set(rim![0], rim![1], rim![2]); pour.rotation.set(0, Math.atan2(-dir.z, dir.x), 0); pour.visible = true;
      u.uFlow.value = cp.outflow; u.uDir.value = -0.9; u.uDrop.value = drop;
    } else if (pour) pour.visible = false;
    d.obj.userData.cupDebug = { base: cp.base.toArray().map((v) => +v.toFixed(4)), up: up.toArray().map((v) => +v.toFixed(4)), tilt: +cp.tilt.toFixed(4), atLips: cp.atLips, lips: cp.lips.map((v) => +v.toFixed(4)), rimNear: cp.rimNear.map((v) => +v.toFixed(4)), palm: cp.palm.map((v) => +v.toFixed(4)), target: cp.target.map((v) => +v.toFixed(4)), grip: +cp.grip.toFixed(3), water: +cp.water.toFixed(3), surface: surface.toArray().map((v) => +v.toFixed(4)), outflow: +cp.outflow.toFixed(3), rim: rim?.map((v) => +v.toFixed(4)) ?? null, drop: +drop.toFixed(3) };
    return true;
  }
  private cupWaters = new Map<string, THREE.Mesh>();
  private cupWater(id: string, w: { at: THREE.Vector3; r: number } | null) {
    let m = this.cupWaters.get(id);
    if (!w) { if (m) m.visible = false; return; }
    if (!m) { m = new THREE.Mesh(new THREE.CircleGeometry(1, 20).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: '#bfe3f2', transparent: true, opacity: 0.75, roughness: 0.15, metalness: 0 })); m.name = 'rinse water'; m.renderOrder = 2; this.thingsGroup.add(m); this.cupWaters.set(id, m); }
    m.position.copy(w.at); m.scale.setScalar(w.r); m.visible = true;
  }
  /** Entry 34: a thing held by its handle (a watering can) hangs from the right palm by its grip, turned with the body and
   *  tipped by the recorded pour (the figure's `wateringTilt`); its rose showers while the figure says the water flows. */
  private handleHeld(id: string, d: Drawn): boolean {
    const f = this.figureOf(this.held.get(id)!); if (!f) return false;
    f.holder.updateWorldMatrix(true, true);
    const s = d.obj.scale.x, grip = d.obj.userData.handleGrip as number[], tilt = Number(f.holder.userData.wateringTilt ?? 0), flow = Number(f.holder.userData.wateringFlow ?? 0);
    f.wrists[1].getWorldPosition(_pr); const kn = f.knuckles[1]; if (kn) _pr.lerp(kn.getWorldPosition(_v3), 0.5);
    // entry 43: a kettle also turns about the grip toward the cup it pours into (engine yaw: + is to the body's right)
    const turn = Number(f.holder.userData.wateringYaw ?? 0), vessel = d.obj.userData.vessel as { opening: number[]; outlet: number[]; angle: number; pour: 'spout' } | undefined;
    f.holder.getWorldQuaternion(_qh); if (turn) _qh.multiply(_qy.setFromAxisAngle(_yAxis, -turn)); _qh.multiply(_qt.setFromAxisAngle(_zAxis, -tilt));
    d.obj.quaternion.copy(_qh);
    d.obj.position.copy(_pr).sub(_v3.set(grip[0], grip[1], grip[2]).multiplyScalar(s).applyQuaternion(_qh));
    // a tap's stream ends in the can's filler opening when the opening is under the nozzle
    const op = vessel?.opening ?? CAN_OPENING, opening = _vo.set(op[0], op[1] + 0.008, op[2]).multiplyScalar(s).applyQuaternion(_qh).add(d.obj.position);
    for (const jets of this.tapJets.values()) {
      const n = jets.getWorldPosition(_vn);
      if (Math.hypot(opening.x - n.x, opening.z - n.z) < 0.16 && opening.y < n.y - 0.02) (jets.material as THREE.ShaderMaterial).uniforms.uDrop.value = (n.y - opening.y) / Math.max(0.01, jets.parent?.getWorldScale(_v3).y ?? 1);
    }
    let pour = this.pours.get(id);
    if (vessel) { this.spoutPour(id, d, vessel, flow, tilt, s); return true; }
    if (flow > 0.003) {
      if (!pour) { pour = pourJets(); this.thingsGroup.add(pour); this.pours.set(id, pour); }
      const rose = _vr.set(CAN_ROSE[0], CAN_ROSE[1], CAN_ROSE[2]).multiplyScalar(s).applyQuaternion(_qh).add(d.obj.position);
      const u = (pour.material as THREE.ShaderMaterial).uniforms, yaw = _eu.setFromQuaternion(f.holder.getWorldQuaternion(_qy), 'YXZ').y;
      // the spout leaves the can 43° above its base line; tipped by `tilt`; the shower falls to the soil under the rose
      pour.position.copy(this.thingsGroup.worldToLocal(rose.clone())); pour.rotation.set(0, yaw, 0); pour.visible = true;
      u.uFlow.value = flow; u.uDir.value = 0.75 - tilt; u.uDrop.value = Math.max(0.05, rose.y - this.soilUnder(rose));
    } else if (pour) pour.visible = false;
    return true;
  }
  /** Entry 43: a kettle's pour. The stream leaves the drawn spout tip along the spout (tipped by the recorded tilt) at
   *  SPOUT_SPEED and falls to the tea's surface in the cup under it (rising as the cup fills); what the stream does is
   *  published on the kettle (`pourDebug`) for proofs: tip, landing, the cup and its rim distance. */
  private spoutPour(id: string, d: Drawn, vessel: { outlet: number[]; angle: number }, flow: number, tilt: number, s: number) {
    const q = d.obj.quaternion, o = vessel.outlet, tip = _vr.set(o[0], o[1], o[2]).multiplyScalar(s).applyQuaternion(q).add(d.obj.position);
    const fwd = _vn.set(1, 0, 0).applyQuaternion(q); fwd.y = 0; if (fwd.lengthSq() < 1e-9) fwd.set(1, 0, 0); fwd.normalize();
    const el = vessel.angle - tilt;
    // the cup under the stream: the nearest drawn cup of tea within 0.15 m of where a 7 cm fall would land
    const guess = spoutRun(el, 0.07);
    let cup: string | null = null, best = 0.15, surface = tip.y - 0.5;
    for (const [cid, st] of this.steamers) { if (st.kind !== 'cup') continue; const c = this.drawn.get(cid); if (!c) continue; const p = c.obj.position, r = Math.hypot(p.x - (tip.x + fwd.x * guess), p.z - (tip.z + fwd.z * guess)); if (r < best && p.y < tip.y) { best = r; cup = cid; const tea = Number(this.model?.entities.get(cid)?.state?.tea ?? 0); surface = p.y + (0.014 + (CUP_RIM.full - 0.014) * Math.max(0, Math.min(1, tea))) * c.obj.scale.x; } }
    const drop = Math.max(0.02, tip.y - surface), run = spoutRun(el, drop, spoutSpeed(flow)), land = [tip.x + fwd.x * run, surface, tip.z + fwd.z * run];
    const c = cup ? this.drawn.get(cup)!.obj.position : null;
    d.obj.userData.pourDebug = { flow: +flow.toFixed(3), tilt: +tilt.toFixed(4), tip: tip.toArray().map((v) => +v.toFixed(4)), land: land.map((v) => +v.toFixed(4)), cup, rim: c ? +Math.hypot(land[0] - c.x, land[2] - c.z).toFixed(4) : null, drop: +drop.toFixed(3) };
    let pour = this.pours.get(id);
    if (flow > 0.003) {
      if (!pour) { pour = spoutJets(SPOUT_SPEED); this.thingsGroup.add(pour); this.pours.set(id, pour); }
      const u = (pour.material as THREE.ShaderMaterial).uniforms;
      pour.position.copy(tip); pour.rotation.set(0, Math.atan2(-fwd.z, fwd.x), 0); pour.visible = true;
      u.uFlow.value = flow; u.uDir.value = el; u.uDrop.value = drop;
    } else if (pour) pour.visible = false;
  }
  /** Entry 43: each kettle's and cup's steam from its state at the depicted tick (one uniform each); hidden when cold. */
  private stepSteam() {
    if (!this.steamers.size || !this.model) return;
    for (const [id, st] of this.steamers) {
      const d = this.drawn.get(id), e = this.model.entities.get(id);
      if (!d || !e || d.removing || !d.obj.visible) { setSteam(st.pts, 0); if (st.lamp) st.lamp.visible = false; continue; }
      const s = d.obj.scale.x, q = d.obj.quaternion;
      if (st.kind === 'part') {   // SA-D2: a looks-table steam row: the plume leaves the named part, as strong as the row says
        const v = (st.part?.userData.lookSteam as number | undefined) ?? 0;
        st.pts.position.copy(st.part?.getWorldPosition(_vs) ?? d.obj.position); setSteam(st.pts, v / 1000, _vs.set(0, 0.02, 0));
      } else if (st.kind === 'kettle') {
        const k = kettleHeat(e.state, this.depictedTick), o = KETTLE_SPOUT;
        st.pts.position.set(o[0], o[1], o[2]).multiplyScalar(s).applyQuaternion(q).add(d.obj.position);
        const jet = _vs.set(Math.cos(KETTLE_SPOUT_ANGLE), Math.sin(KETTLE_SPOUT_ANGLE), 0).applyQuaternion(q).multiplyScalar(0.3 + 0.5 * k.steam);
        setSteam(st.pts, k.steam, jet);
        if (st.lamp) { st.lamp.visible = k.on; if (k.on) st.lamp.position.set(KETTLE_SWITCH[0] - 0.01, KETTLE_SWITCH[1] + 0.008, KETTLE_SWITCH[2]).multiplyScalar(s).applyQuaternion(q).add(d.obj.position); }
        d.obj.userData.kettleHeat = { phase: k.phase, steam: +k.steam.toFixed(3), tick: this.depictedTick };
      } else {
        const v = cupSteam(e.state, this.depictedTick);
        st.pts.position.set(0, CUP_RIM.h * s, 0).add(d.obj.position);
        setSteam(st.pts, v, _vs.set(0, 0.02, 0));
      }
    }
  }
  /** The top of the soil under a point: a growing planter's within reach, else the ground under the drawn body. */
  private soilUnder(p: THREE.Vector3): number {
    let best = Infinity, y = p.y - 0.6;
    for (const id of this.growing) { const d = this.drawn.get(id); if (!d) continue; const q = d.obj.position, r = Math.hypot(q.x - p.x, q.z - p.z); if (r < 0.75 && r < best) { best = r; y = q.y + 0.372 * d.obj.scale.x; } }
    return y;
  }
  private figureOf(body: string): { holder: THREE.Object3D; wrists: [THREE.Object3D, THREE.Object3D]; knuckles: (THREE.Object3D | null)[] } | null {
    let f = this.figures.get(body);
    if (f && 'holder' in f && !attached(f.holder)) f = undefined;
    if (!f || ('missingAt' in f && this.now - f.missingAt > 1000)) {
      let root: THREE.Object3D = this.group; while (root.parent) root = root.parent;
      let found: Figure = { missingAt: this.now };
      root.traverse((o) => {
        if ('holder' in found || o.name !== body) return;
        const bone = (n: string) => { let b: THREE.Object3D | null = null; o.traverse((c) => { if (!b && (c as THREE.Bone).isBone && c.name === n) b = c; }); return b as THREE.Object3D | null; };
        const wl = bone('WristL'), wr = bone('WristR');
        if (wl && wr) found = { holder: o, wrists: [wl, wr], knuckles: [bone('Middle2L'), bone('Middle2R')] };
      });
      this.figures.set(body, found); f = found;
    }
    return 'holder' in f ? f as never : null;
  }

  private frame = 0;
  private frozenUnder = new THREE.Matrix4();
  /** P1 phones: a settled still thing's matrices are brought up to date once and its subtree leaves scene.updateMatrixWorld
   *  altogether (Eden 2026: ~8,500 of the scene's ~8,900 objects were walked, recomposed and re-multiplied every frame,
   *  ~10% of a phone frame). Anything that moves it first takes it out of `settled` (then `thaw`); a child added anywhere in
   *  it (a lazy GLB arriving, a clip hook) thaws it for one frame. Things with skinned or clip-animated parts never freeze. */
  private freeze(d: Drawn) {
    let live = false;
    d.obj.traverse((o) => { if ((o as THREE.SkinnedMesh).isSkinnedMesh || o.userData.animates) live = true; });
    if (live) { d.noFreeze = true; keptAwake.set(d.obj, d); return; }
    const list: THREE.Object3D[] = [];
    d.obj.traverse((o) => { if (o.matrixAutoUpdate) { o.updateMatrix(); o.matrixAutoUpdate = false; list.push(o); } o.addEventListener('childadded', this.onFrozenChild); });
    d.obj.updateMatrixWorld(true);
    d.obj.userData.frozenDrawn = d;
    d.obj.updateMatrixWorld = frozenMatrixWorld;
    _box.setFromObject(d.obj);
    // Z2: no extent yet (only frame hooks, whose geometry is one point: a mesh with a distant version picks and loads its
    // model from its hook, mesh-lod.ts) = nothing to cull by. A zero-radius sphere was always "under cullPx", so the hook
    // never ran and the thing never appeared on phones.
    // #1265: a mesh with frustumCulled off is placed by its shader (the panorama follows the camera; its buffer holds
    // directions and heights, not positions), so no box of its buffer bounds what it draws: nothing to cull by either.
    // Culling it by that box hid it on every frame without a shadow pass and kept it on the others (a strobe).
    let unbounded = false; d.obj.traverse((o) => { if ((o as THREE.Mesh).isMesh && !o.frustumCulled) unbounded = true; });
    d.sphere = unbounded || _box.isEmpty() || _box.min.equals(_box.max) ? undefined : _box.getBoundingSphere(new THREE.Sphere());
    d.frozen = list;
    if (this.scatterPooling && d.world) this.scatterPools.add(d.obj.uuid, d.obj);   // PERF-BATCH round 2: its instances draw from the shared pools
    if (!d.cut) delete d.obj.userData.renderDynamic; this.staticRevision++;
  }
  private thaw(d: Drawn) {
    if (d.id !== undefined) this.live.add(d.id);   // a hand or a child changed it outside update(): freeze it again after its next still pass
    if (d.frozen) {
      for (const o of d.frozen) o.matrixAutoUpdate = true;
      d.obj.traverse((o) => o.removeEventListener('childadded', this.onFrozenChild));
      delete (d.obj as { updateMatrixWorld?: unknown }).updateMatrixWorld;  // the prototype's again
      delete d.obj.userData.frozenDrawn;
      // PERF-BATCH: a thawed thing's batch falls back to its originals until it is frozen (and batched) again
      d.obj.userData.renderDynamic = true; this.staticRevision++;
      this.scatterPools.remove(d.obj.uuid);
    }
    d.frozen = undefined; d.thaw = false; d.sphere = undefined;
  }
  private readonly onFrozenChild = (ev: { target: THREE.Object3D }) => {
    for (let o: THREE.Object3D | null = ev.target; o; o = o.parent) { const d = o.userData.frozenDrawn as Drawn | undefined; if (d) { d.thaw = true; return; } }
  };
  /** P1 phones: render time only (like WorldDistanceDetail): a frozen thing wholly outside the view, or smaller than `cullPx`
   *  pixels of radius, is not drawn, so three.js neither walks nor projects its subtree. Frames that redraw the shadow map keep
   *  off-screen things (they may cast shadows into view). Call `uncull` right after rendering. */
  cull(camera: THREE.PerspectiveCamera, viewHeight: number, shadowPass: boolean, shadowCamera: THREE.Camera | null = null) {
    this.perM = viewHeight / (2 * Math.tan(camera.fov * Math.PI / 360)) * (camera.zoom || 1);
    if (!this.freezeSettled || !this.active) return;
    camera.updateMatrixWorld();
    const frustum = this.frustum.setFromProjectionMatrix(_projScreen.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    // PERF-EDEN: on a frame that redraws the shadow map, an off-screen thing is kept only when the sun's shadow box (the
    // follow box around what the camera looks at, ~100 m) can see it: a thing outside that box casts nothing into view.
    // The shadow camera's matrices are those of the last shadow pass (the sun and its box move slowly).
    const sunFrustum = shadowPass && shadowCamera ? this.sunFrustum.setFromProjectionMatrix(_projScreen.multiplyMatrices(shadowCamera.projectionMatrix, shadowCamera.matrixWorldInverse)) : null;
    const cam = camera.position, ppu = viewHeight / (2 * Math.tan(camera.fov * Math.PI / 360)) * (camera.zoom || 1);
    for (const d of this.drawn.values()) {
      const o = d.obj;
      if (!d.sphere || !o.visible || !d.frozen) { d.offscreen = false; continue; }
      const s = d.sphere, dist = s.center.distanceTo(cam) - s.radius;
      const off = !frustum.intersectsSphere(s);
      d.offscreen = off;
      if ((dist > 0 && s.radius * ppu / dist < this.cullPx) || (off && (!shadowPass || (sunFrustum !== null && !sunFrustum.intersectsSphere(s))))) { o.visible = false; this.culled.push(o); }
      else if (d.glowStale && !off) this.visDirty.add(d.id!);   // PERF-EVENTLOOP: a steady lamp drawn with a stale glow syncs at the next update
    }
    this.cullStats.culled = this.culled.length;
  }
  uncull() { for (const o of this.culled) o.visible = true; this.culled.length = 0; }
  cullPx = 1.25;
  private readonly sunFrustum = new THREE.Frustum();
  readonly cullStats = { culled: 0 };
  /** PERF-PASSES: the viewer's eye and view frustum (LiveWorld sets it from the camera before `update`; null for a Soul's
   *  eyes and shots). Motion things wholly outside it are animated less often (see update). */
  viewer: { eye: THREE.Vector3; frustum: THREE.Frustum } | null = null;
  /** Last update(): motion things animated this frame / skipped as out of view (diagnostics, tests). */
  readonly motionStats = { animated: 0, skipped: 0 };
  private motionInView(d: Drawn, view: { frustum: THREE.Frustum }, phase: number): boolean {
    let mo = d.mo;
    if (!mo) {
      _box.setFromObject(d.obj);
      const e = d.obj.matrixWorld.elements;
      if (_box.isEmpty()) mo = { ox: 0, oy: 0, oz: 0, r: 2 };
      else { const s = _box.getBoundingSphere(_sphere); mo = { ox: s.center.x - e[12], oy: s.center.y - e[13], oz: s.center.z - e[14], r: Math.max(1.5, s.radius * 1.5 + 1) }; }
      d.mo = mo;
    }
    const e = d.obj.matrixWorld.elements;
    _sphere.center.set(e[12] + mo.ox, e[13] + mo.oy, e[14] + mo.oz); _sphere.radius = mo.r;
    if (view.frustum.intersectsSphere(_sphere)) { this.motionStats.animated++; return true; }
    const c = d.motion!.def.components, due = (phase & (c.route || d.obj.userData.rig ? 1 : 3)) === 0;
    if (due) this.motionStats.animated++; else this.motionStats.skipped++;
    return due;
  }
  /** PERF-PASSES: for an upward ray at (x, z) (the atmosphere's and the sound's cover probe, world-env.ts): the layer's
   *  groups except the things, and the top-level things that can be above the point: frozen things whose bounding circle
   *  covers it, and every thing without a sphere (not frozen). The probe raycast the whole layer (~9,000 objects) on every
   *  frame the camera had moved. */
  readonly coverCandidates = (x: number, z: number): THREE.Object3D[] => {
    const out: THREE.Object3D[] = [];
    for (const g of this.group.children) if (g !== this.thingsGroup) out.push(g);
    for (const d of this.drawn.values()) {
      const o = d.obj; if (o.parent !== this.thingsGroup) continue;
      const s = d.frozen ? d.sphere : undefined;
      if (s) { const dx = s.center.x - x, dz = s.center.z - z; if (dx * dx + dz * dz > s.radius * s.radius) continue; }
      out.push(o);
    }
    return out;
  };
  /** What stands within `r` m of (x, z), but for the ground and the water: for what drips (fx/given-off-below.ts). */
  private readonly thingsNear = (x: number, z: number, r: number): THREE.Object3D[] => {
    const out = this.group.children.filter((g) => g !== this.thingsGroup && g !== this.terrainGroup && g !== this.waterGroup);
    for (const d of this.drawn.values()) { const s = d.frozen ? d.sphere : undefined; if (d.obj.parent === this.thingsGroup && (!s || Math.hypot(s.center.x - x, s.center.z - z) <= s.radius + r)) out.push(d.obj); }
    return out;
  };
  private baseGround: THREE.Object3D | null = null; private baseChildren = -1;
  /** Each interior host's cut and far state (null: no interior data), kept across frames and refreshed once per host per frame
   *  (hostPass), never once per thing in it. A host enters when a thing resolves to it and leaves when its record is released. */
  private hostState = new Map<Drawn, { far: boolean; cut: number } | null>();
  private culled: THREE.Object3D[] = [];
  private frustum = new THREE.Frustum();
  private readonly drawnAt = new THREE.Vector3();
  /** P1 phones: when set (the phone tier), things in the rooms of a building further than `interiorRange` metres from this
   *  point are not drawn; what is on its roof or its front is (a phone shows a building's furniture through its windows as a few pixels; ~1,300 meshes on Eden 2026). */
  interiorFrom: THREE.Vector3 | null = null;
  /** P1 phones: a settled still thing's subtree leaves scene.updateMatrixWorld (Eden 2026: ~8,700 objects re-multiplied
   *  every frame, ~13% of a phone frame). Anything that moves it first takes it out of `settled`. */
  private freezeStill = false;
  get freezeSettled() { return this.freezeStill; }
  set freezeSettled(value: boolean) {
    if (value === this.freezeStill) return;
    this.freezeStill = value;
    // The desktop early renderer settles before LiveWorld enables freezing; those things need their still pass again.
    for (const id of this.drawn.keys()) this.live.add(id);
  }
  /** PERF-BATCH: changes whenever a thing freezes, thaws, is shown or hidden, replaced or removed: what the static batcher
   *  (rendering/StaticBatchOwner.ts) trusts between validations, and what tells LiveWorld to re-prepare its batches. */
  staticRevision = 0;
  /** PERF-BATCH: the frozen, still, non-instanced things the static batcher may merge: whole objects under `thingsGroup`
   *  that nothing animates (a glowing lamp's emissive changes; a thing kept in a container shows and hides with its lid). */
  staticBatchRootScan = { records: 0, truncated: false };
  staticBatchRoots(maxRecords = Infinity): THREE.Object3D[] {
    if (maxRecords !== Infinity && (!Number.isSafeInteger(maxRecords) || maxRecords < 0)) throw Error('static-batches.invalid-record-limit');
    const roots: THREE.Object3D[] = [];
    let records = 0;
    const iterator = this.drawn.entries();
    while (records < maxRecords) {
      const next = iterator.next();
      if (next.done) break;
      const [id, d] = next.value;
      records++;
      if (d.frozen && !d.inst && (!d.motion || d.motion.glowOnly) && !d.removing && !d.cut && d.obj.visible && d.obj.parent === this.thingsGroup && !this.keptIn.has(id) && !this.held.has(id)) roots.push(d.obj);
    }
    this.staticBatchRootScan = { records, truncated: records < this.drawn.size };
    return roots;
  }
  /** PERF-BAKED-SHADOWS: what casts into the sun's cached shadow (rendering/SunShadowCache.ts): every frozen thing, the
   *  entity instance pools and the scatter pools. Moving things, bodies, sites and ground cover stay in the per-frame map.
   *  `shadowRevision` changes whenever any of them appears, goes, moves, shows or hides. */
  shadowStatics(out: THREE.Object3D[]): THREE.Object3D[] {
    if (!this.active) return out;
    out.push(this.instancer.group, this.scatterPools.group);
    for (const d of this.drawn.values()) if (d.frozen && !d.inst && d.obj.parent === this.thingsGroup) out.push(d.obj);
    return out;
  }
  get shadowRevision() { return this.staticRevision + this.instancer.revision; }
  /** PERF-BATCH: before each draw, every frozen building decides its storey cut for this camera (building.mesh.ts does it
   *  in the meshes' render hooks, which a merged batch never runs). A building that hides a storey leaves the batches
   *  (renderDynamic: its batch falls back this frame; the next preparation merges without it) until it is whole again. */
  decideCuts(camera: THREE.Camera) {
    camera.updateMatrixWorld();
    for (const d of this.interiors) {   // PERF-EVENTLOOP: the buildings, not every drawn thing
      const interior = d.obj.userData.interior as { decide?: (camera: THREE.Camera) => boolean } | undefined;
      if (!interior?.decide || !d.frozen) continue;
      const cut = interior.decide(camera);
      if (cut === !!d.cut) continue;
      d.cut = cut; this.staticRevision++;
      if (cut) d.obj.userData.renderDynamic = true; else delete d.obj.userData.renderDynamic;
    }
  }
  /** The frozen thing an object belongs to (if any) thaws at the next update: something under it was shown or hidden. */
  private thawOwner(o: THREE.Object3D) { for (let p: THREE.Object3D | null = o; p; p = p.parent) { const d = p.userData.frozenDrawn as Drawn | undefined; if (d) { d.thaw = true; return; } } }
  interiorRange = 30;
  /** Interior view (building/1's mesh sets `userData.interior`): a thing on a storey its building hides is hidden too. */
  private interiorVisible(id: string, d: Drawn): boolean {
    if (!this.model) return true;
    const past = this.past.get(id); if (past?.pose === null) return false;   // #9849: looking back, in a hand then
    // entry 42: a thing kept in a shut drawer or locker is not seen, unless a hand is opening or closing it right now
    const box = this.keptIn.get(id); if (box && !past && !(this.movingBoxes.has(box) && this.now - this.movingAt < 200) && this.model.entities.get(box)?.state?.open !== true) return false;
    return !this.gaveWay.has(id) && this.storeySeen(id, d);
  }
  /** What hangs from a ceiling right beside the page's own camera at `eye` gives way, as the roof over it does (hangs-near.ts); null: the viewer's camera, for which
   *  all of it is there. Before each draw: what a cut brings near is not in the cut's first picture. */
  giveWay(eye: THREE.Vector3 | null, nowMs: number) {
    if (eye && this.hungFrom && --this.hungFor > 0 && this.hungFrom.distanceToSquared(eye) < 1e-4) return;
    if (!eye && !this.hungFrom) return;
    this.hungFrom = eye && (this.hungFrom ?? new THREE.Vector3()).copy(eye); this.hungFor = 30;
    const near = new Map<string, THREE.Box3>();
    if (eye) for (const host of this.interiors) {
      const room = (host.obj.userData.interior as { roomAt?(p: THREE.Vector3): RoomHere | null }).roomAt?.(eye); if (!room) continue;
      // (by where a thing is, not by what holds it: on a world of the new engine everything stands in the world itself)
      for (const [id, d] of this.drawn) {
        const was = this.gaveWay.get(id), p = d.obj.position; if (d === host || d.removing || Math.abs(p.x - eye.x) > HANGS.reach || Math.abs(p.z - eye.z) > HANGS.reach) continue;
        const box = was ?? this.boxOfThing(id, d); if (box && hangs(box, room, this.hungAt) && fills(box, eye, !!was)) near.set(id, box);
      }
      break;
    }
    const was = this.gaveWay; this.gaveWay = near;
    for (const id of new Set([...was.keys(), ...near.keys()])) { const d = this.drawn.get(id); if (d && was.has(id) !== near.has(id)) this.refreshVisibility(id, d, nowMs); }
  }
  private gaveWay: ReadonlyMap<string, THREE.Box3> = new Map(); private hungFrom: THREE.Vector3 | null = null; private hungFor = 0; private readonly hungAt = new THREE.Vector3();
  /** The box round what is drawn solid of a thing (no glow round a lamp), or null. */
  private boxOfThing(id: string, d: Drawn): THREE.Box3 | null {
    if (d.inst) return d.shown === false ? null : this.instancer.boxOf(id);
    const box = new THREE.Box3(), part = new THREE.Box3(); if (!d.obj.visible) return null;
    d.obj.traverseVisible((o) => { const m = o as THREE.Mesh; if (!m.isMesh || m.userData.cameraTransparent) return; if (!m.geometry.boundingBox) m.geometry.computeBoundingBox(); box.union(part.copy(m.geometry.boundingBox!).applyMatrix4(m.matrixWorld)); });
    return box.isEmpty() ? null : box;
  }
  /** Whether the storey a thing is on is drawn now. */
  private storeySeen(id: string, d: Drawn): boolean {
    // PERF-EVENTLOOP: which building (if any) holds a thing, and on which slot, is resolved once and again only when an ancestor
    // it walked through is drawn, redrawn or removed (touchDependents), or its host's object left the scene (redrawn since)
    let c = d.interior;
    if (!c || c.stale || (c.host && !c.host.obj.parent)) c = this.resolveInterior(id, d);
    if (c.host === null) return true;
    // the host's cut and far state: kept per host (hostPass refreshes it once per frame), read here only when first asked
    let hs = this.hostState.get(c.host);
    if (hs === undefined) {
      const hostObj = c.host.obj, host = hostObj.userData.interior as { cut(): number; floorOf: Record<string, number> } | undefined;
      hs = host ? { far: !!this.interiorFrom && hostObj.parent === this.thingsGroup && hostObj.position.distanceToSquared(this.interiorFrom) > this.interiorRange * this.interiorRange, cut: host.cut() } : null;
      this.hostState.set(c.host, hs);
    }
    if (hs === null) return true;
    return (!hs.far || !!c.outside) && c.floor <= hs.cut;
  }
  /** PERF-EVENTLOOP: walk a thing's parent chain (up to 6) to the nearest drawn ancestor with an interior; every ancestor id walked
   *  through is remembered (dependents), so the walk repeats only when one of them changes. */
  private resolveInterior(id: string, d: Drawn): Interior {
    const prev = d.interior; if (prev) for (const a of prev.on) { const set = this.dependents.get(a); if (set) { set.delete(id); if (!set.size) this.dependents.delete(a); } }
    const c: Interior = { host: null, slot: '', floor: 0, on: [] };
    let e = this.model!.entities.get(id), slot = e?.in.slot;
    for (let depth = 0; e && e.in.parent !== 'world' && depth < 6; depth++) {
      const pid = e.in.parent; c.on.push(pid);
      let set = this.dependents.get(pid); if (!set) { set = new Set(); this.dependents.set(pid, set); } set.add(id);
      const h = this.drawn.get(pid);
      if (h?.obj.userData.interior) { c.host = h; c.slot = slot ?? ''; const it = h.obj.userData.interior as { floorOf: Record<string, number>; outside?: (slot: string) => boolean }; c.floor = it.floorOf[c.slot] ?? 0; c.outside = it.outside?.(c.slot); break; }
      e = this.model!.entities.get(pid); slot = e?.in.slot;
    }
    d.interior = c;
    return c;
  }

  /** A box worth looking at first: the placed things if any (each at least 10 m round its origin, and all of its
   *  footprint: a 20 m box round RnA Studio's origin put the arrival eye against its wall), else the middle of the world. */
  /** The world's width and depth, m (centred on the origin), or null before it is read (place-link.ts: off the map). */
  worldExtent(): number | null { return this.model?.constants.extent ?? null; }

  viewBounds(): [number, number, number, number] {
    if (!this.model) return [-60, -60, 60, 60];
    let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
    for (const e of this.model.entities.values()) {
      if (e.in.parent !== 'world') continue;
      const d = this.model.resolvedDef(e.def); if (!d || d.components.landform || d.make.kind === 'gen' && (d.make.gen === 'landform/1' || d.make.gen === 'lake/1')) continue;
      if (e.shape && 'area' in e.shape) { for (const [x, z] of e.shape.area) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); } continue; }
      const wp = this.model.worldPose(e); x0 = Math.min(x0, wp.x - 10); z0 = Math.min(z0, wp.z - 10); x1 = Math.max(x1, wp.x + 10); z1 = Math.max(z1, wp.z + 10);
      try { for (const b of this.model.footprint(e, d)) { const r = Math.hypot(b.half[0], b.half[1]); x0 = Math.min(x0, b.c[0] - r); z0 = Math.min(z0, b.c[1] - r); x1 = Math.max(x1, b.c[0] + r); z1 = Math.max(z1, b.c[1] + r); } } catch { /* no colliders: its origin box stands */ }
    }
    if (!Number.isFinite(x0)) { const h = Math.min(120, this.model.constants.extent / 4); return [-h, -h, h, h]; }
    return [x0, z0, x1, z1];
  }

  /** #10979: what a page without a view of its own opens on: `viewBounds`, or one settlement of several. The whole still on a page
   *  that fills in after its first picture: over a town, the first real ground (`settle`) builds all that is missing in one go. */
  arrivalBox(): [number, number, number, number] { return progressiveNearM() !== null ? this.viewBounds() : placeBox(this.viewBounds(), this.model ? standing(this.model) : []); }

  /** The world's own arrival spot: a top-level thing named `arrival` (Little Martians' flag at the Ceramic Commons), or null. */
  arrivalAt(): [number, number] | null {
    if (!this.model) return null;
    for (const e of this.model.entities.values()) if (e.name === 'arrival' && e.in.parent === 'world') { const wp = this.model.worldPose(e); return [wp.x, wp.z]; }
    return null;
  }

  /** Terrain meshes, for picking a ground point with a ray (flags). */
  terrainMeshes(): THREE.Object3D[] { return this.far ? [...this.sectors.values(), this.far.mesh] : [...this.sectors.values()]; }

  /** C1: the world's ground rectangle [x0, z0, x1, z1] (camera zoom limit and bounds), or null before the model. */
  groundExtent(): readonly [number, number, number, number] | null { return this.model ? this.model.ground().extent : null; }

  /** Raw immutable height field for architectural cameras; water is not solid ground. */
  contextGroundAt = (x: number, z: number): number | null => {
    if (!this.immutable || !this.model) return null;
    const [x0, z0, x1, z1] = this.model.ground().extent;
    return x < x0 || x > x1 || z < z0 || z > z1 ? null : this.model.terrain.sample(x, z);
  };

  /** Height for the camera clamp and anything else that asks; null outside the extent. */
  groundAt = (x: number, z: number): number | null => {
    if (!this.model) return null;
    const [bx0, bz0, bx1, bz1] = this.model.ground().extent;   // GOD-ENV: the world's bounds
    if (x < bx0 || x > bx1 || z < bz0 || z > bz1) return null;
    const y = this.model.terrain.sample(x, z);
    const w = waterLevel(this.model.ground(), x, z);
    return w !== null && w > y ? w : y;
  };
  /** What `read` makes of that ground and of the world's things on it (creatures/laid-ground.ts); null before the first world. */
  readGround = <T>(read: (terrain: (x: number, z: number) => number | null, model: WorldModel) => T): T | null => this.model && read(this.groundAt, this.model);
  /** groundAt's exact height without baking a terrain tile that is not baked yet (Terrain.peek): for scans of far points
   *  (world-env's lamp pools), which otherwise bake the whole world's terrain in one frame before a phone's card. */
  groundPeek = (x: number, z: number): number | null => {
    if (!this.model) return null;
    const [bx0, bz0, bx1, bz1] = this.model.ground().extent;
    if (x < bx0 || x > bx1 || z < bz0 || z > bz1) return null;
    const y = this.model.terrain.peek(x, z);
    const w = waterLevel(this.model.ground(), x, z);
    return w !== null && w > y ? w : y;
  };

  dispose() {
    this.dropParts(); this.dropParts('streamParts'); for (const id of this.rolled.keys()) drawnWays.delete(id);
    this.decoderDisposed = true; this.decoder?.dispose();
    this.sites.dispose(); this.givenOff?.dispose();
    for (const pool of [this.instancer, this.scatterPools, this.motionInstancer]) pool.group.removeEventListener('childadded', this.onPoolGeometryAdded);
    this.instancer.dispose(); this.scatterPools.dispose(); this.motionInstancer.dispose();
    this.cover.dispose();
    for (const m of this.sectors.values()) disposeSector(m);
    this.sectors.clear();
    for (const id of [...this.stays.keys()]) this.goes(id);
    for (const d of this.drawn.values()) disposeObject(d.obj);
    for (const owner of this.geometryOwners.keys()) this.releaseGeometry(owner);
    for(const p of this.past.values())this.noPast(p);this.past.clear();
    this.drawn.clear();this.lain.clear();this.tugged.clear();this.live.clear();this.visDirty.clear();this.openings.clear();this.dependents.clear();this.interiors.clear();this.hostState.clear();this.glowSteady.clear();this.glowAnim.clear();
    this.ring?.clear(); this.ring = null; this.streaming = null; this.streamQueue = []; this.streamQueued.clear(); this.unloadQueue = []; this.streamPending.clear(); this.askedAhead.clear(); this.lookedAhead.clear(); this.dropFar(); this.landFrom(null);
    this.recordedItems.clear();this.missingItemAt.clear();this.lightMoves.clear();this.keptIn.clear();this.movingBoxes.clear();
    for (const m of this.materials.values()) m.dispose();
    this.materials.clear();
    for (const o of this.waterGroup.children) (o as THREE.Mesh).geometry.dispose(); this.watersShown = null;
    this.waterGroup.clear(); this.terrainGroup.clear(); this.thingsGroup.clear();
    if (this.horizon) { this.horizon.traverse((o) => { (o as THREE.Mesh).geometry.dispose(); ((o as THREE.Mesh).material as THREE.Material).dispose(); }); this.horizon = null; }
    this.active = false; this.model = null; this.groundLeft = null;
  }

  // ---------- terrain ----------

  /** P7: sectors drawn coarse at the arrival, still to be refined (keys `sx,sz`). */
  private coarse = new Set<string>();
  private rebuildTerrain(onlyTiles?: Set<string>, deferMottle = false, fineNear?: { at: [number, number][]; r: number; view?: ViewWedge | null }) {
    this.groundMaker?.arrive();   // the new squares are made of the heights there are: ground that still comes up is where it goes first
    this.dropParts(); this.dropParts('streamParts');   // #7047: a thing part-built on the old ground is built again on the new
    for (const _ of this.terrainSteps(onlyTiles, deferMottle, fineNear)) { /* every sector now */ }
  }
  /** The terrain rebuild one sector per step (lane PERF-SNAPSHOT: the first build takes them in slices, start()); the
   *  steps after the last sector (dropping sectors outside the extent, re-settling things on re-baked tiles) run when the
   *  generator finishes, so always run it to the end. */
  private *terrainSteps(onlyTiles?: Set<string>, deferMottle = false, fineNear?: { at: [number, number][]; r: number; view?: ViewWedge | null }, from: readonly (readonly number[])[] = [this.streamEye.toArray()]): Generator<void> {
    // #10191: a large world's simple ground first, whole; then the real ground of the squares that need it, seen from `from`
    const real = yield* this.farSteps(onlyTiles, from); if (real) fineNear = undefined;
    const m = this.model!; const [bx0, bz0, bx1, bz1] = m.ground().extent;   // GOD-ENV: bounds, a rectangle once extended
    const tx0 = Math.floor(bx0 / TILE_M), tx1 = Math.ceil(bx1 / TILE_M) - 1, tz0 = Math.floor(bz0 / TILE_M), tz1 = Math.ceil(bz1 / TILE_M) - 1;
    const sx0 = Math.floor(tx0 / SECTOR_TILES), sx1 = Math.floor(tx1 / SECTOR_TILES), sz0 = Math.floor(tz0 / SECTOR_TILES), sz1 = Math.floor(tz1 / SECTOR_TILES);
    const wanted = new Set<string>();
    for (let sz = sz0; sz <= sz1; sz++) for (let sx = sx0; sx <= sx1; sx++) {
      const key = `${sx},${sz}`; if (real && !real.has(key)) continue; wanted.add(key);
      if (real && onlyTiles && !this.sectors.has(key)) continue;   // groundStep makes it
      if (onlyTiles && this.sectors.has(key)) {
        let touched = false;
        for (const tk of onlyTiles) { const [tx, tz] = tk.split(',').map(Number); if (Math.floor(tx / SECTOR_TILES) === sx && Math.floor(tz / SECTOR_TILES) === sz) { touched = true; break; } }
        if (!touched) continue;
      }
      const coarse = !!fineNear && !fineNear.at.some(([x, z]) => rectDistance(x, z, sx * SECTOR_TILES * TILE_M, sz * SECTOR_TILES * TILE_M, (sx + 1) * SECTOR_TILES * TILE_M, (sz + 1) * SECTOR_TILES * TILE_M) <= fineNear.r);
      // t4-phone: the near sectors too from the recipe directly, at full step: the same heights at every vertex (a tile holds
      // the same recipe's heights on its 1 m grid) for a quarter of the samples and no tile bakes (Eden 2026: ~0.3 s of 4x
      // CPU before the poster); their slope colour by 2 m differences until the fill refines them from the tiles
      // t4-phone-new: a sector the arrival camera cannot see is not drawn before the poster at all; the fill draws it with
      // the coarse ones (refineCoarseSector), nearest first (Eden 2026: most of a portrait phone's ground lies behind it)
      const X0 = sx * SECTOR_TILES * TILE_M, Z0 = sz * SECTOR_TILES * TILE_M, X1 = X0 + SECTOR_TILES * TILE_M, Z1 = Z0 + SECTOR_TILES * TILE_M;
      if (fineNear?.view && !onlyTiles && shapeWedgeDistance(fineNear.view, [[X0, Z0], [X1, Z0], [X1, Z1], [X0, Z1]], true) > 0) { const old = this.sectors.get(key); if (old) { this.terrainGroup.remove(old); old.geometry.dispose(); this.sectors.delete(key); } this.coarse.add(key); continue; }
      // #7047: a sector drawn from its tiles bakes them a step each first (16 at once held a desktop ~0.7 s)
      if (!fineNear) yield* this.tileSteps(this.sectorTiles(key));
      this.placeSector(key, this.sectorMesh(sx, sz, [tx0, tz0, tx1, tz1], deferMottle, coarse ? COARSE_STEP : TERRAIN_STEP, !!fineNear));
      if (coarse || fineNear) this.coarse.add(key); else this.coarse.delete(key);
      yield;
    }
    for (const key of [...this.sectors.keys()]) if (!wanted.has(key)) this.dropSector(key);
    // things settle on the new ground: refresh poses of root entities (no easing)
    // lane PERF2: world builders (roads, areas, scatters that drape on the ground) are rebuilt only when their shape reaches a
    // re-baked tile; a hill raised in one corner no longer rebuilds every forest and road in the world
    if (onlyTiles) this.settle(onlyTiles);
  }
  /** `tiles` null: on the square whose pictures were made beforehand (`layAhead`). What waits for its turn to be drawn (`streamStep`) comes on the new ground by itself. */
  /** What lies on these tiles is laid on them again. What is not drawn yet comes later, a few ms a frame, on the ground as it is then: from
   *  the queue (`streamStep`), or, while the page fills in, from the fill, which draws all that its list has before it ends. */
  private settle(tiles: Set<string>) { for (const e of this.model!.entities.values()) if (e.in.parent === 'world') { const world = this.drawn.get(e.id)?.world; if (world === undefined && (this.filling || this.streamQueued.has(e.id))) continue; this.tryDraw(e, false, this.undrawn.has(e.id) || !!world && this.reaches(e, tiles)); } }
  /** The simple ground's colours: the real ground's own rule. */
  private farColours(): Colourer { const { base } = this.model!.constants; return (at, done) => { const palette = this.palette(); groundColours(palette, base, at, (rgb) => { if (this.model && this.palette() === palette) done(rgb); }); }; }   // a worker's late answer in colours the ground has no longer: all of it was laid anew since
  /** What the ground is coloured by now. */
  private palette(): string | undefined { return (this.model!.state as { ground?: { palette?: string } }).ground?.palette; }
  /** #10191: makes or mends the simple ground and says which squares need their real one; null where the ground is drawn whole. */
  private *farSteps(onlyTiles: Set<string> | undefined, from: readonly (readonly number[])[]): Generator<void, Set<string> | null> {
    if (!this.farGroundOn()) { this.dropFar(); return null; }
    if (!farGround) { // a world that grew large while it was open: whole until the file is here
      const m = this.model; void loadFarGround().then((got) => { if (got && m && this.model === m && !this.far && !this.building) this.layGround({ land: true }); });
      return null;
    }
    if (!onlyTiles) this.dropGroundWork(); else for (const k of new Set([...onlyTiles].map(squareOf))) { if (this.groundWork?.key === k) this.dropWork(); this.dropMade(k); } // begun on the old ground
    const m = this.model!, now = blocksOf(m.ground().extent), had = this.far?.blocks;
    // the same tiles too: land that a creator adds within the outermost squares is not in what was made without it
    const same = !!had && had.x === now.x && had.z === now.z && had.nx === now.nx && had.nz === now.nz && String(this.far!.tiles) === String(this.tileRange());
    if (!same) {
      this.dropFar();
      this.far = new farGround.FarGround({ extent: m.ground().extent, tile: (tx, tz) => (this.groundNext ?? this.model!.terrain).tile(tx, tz), ...(this.land && { form: this.land.form, point: this.land.point }) }, this.material('terrain-far', () => new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.95, metalness: 0, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 2 })) as THREE.MeshStandardMaterial);
      for (const key of this.sectors.keys()) this.far.hide(key, true);
      const [x0, z0, x1, z1] = m.ground().extent; if (largeGround(m.ground().extent)) this.viewEnd = Math.ceil(viewPast(Math.hypot(x1 - x0, z1 - z0) + LAND_BEYOND_M));
      this.terrainGroup.add(this.far.mesh);
    }
    const far = this.far!, palette = (m.state as { ground?: { palette?: string } }).ground?.palette;
    try { yield* far.lay(this.farColours(), same ? onlyTiles : undefined); } catch (error) { if (!same) this.dropFar(); throw error; }   // a new one half laid is none: the next try makes it whole
    if (groundRealismFor(palette)) applyWorldRealism(far.mesh, { classify: () => 'ground' });
    return new Set(from.flatMap(([x, y, z]) => far.wanted({ x, y, z }, this.perM, this.sectors)).filter((k) => !this.land || this.land.held(k)));
  }
  private dropGroundWork() { this.dropWork(); this.dropAhead(); for (const k of [...this.groundMade.keys()]) this.dropMade(k); }
  private dropWork() { this.groundWork?.lay?.return(undefined); if (this.groundWork?.mesh) disposeSector(this.groundWork.mesh); this.groundWork = null; }
  private dropFar() { this.dropGroundWork(); this.following = null; if (!this.far) return; this.terrainGroup.remove(this.far.mesh); this.far.dispose(); this.far = null; this.viewEnd = 0; }
  private dropSector(key: string) { const mesh = this.sectors.get(key); if (!mesh) return; this.far?.hide(key, false); this.terrainGroup.remove(mesh); disposeSector(mesh); this.sectors.delete(key); this.coarse.delete(key); }
  /** A sector inside the ground's extent (t4-phone-new: the fill draws the ones the arrival skipped). */
  private wantedSector(sx: number, sz: number): boolean {
    const [bx0, bz0, bx1, bz1] = this.model!.ground().extent, s = SECTOR_TILES;
    return sx >= Math.floor(Math.floor(bx0 / TILE_M) / s) && sx <= Math.floor((Math.ceil(bx1 / TILE_M) - 1) / s) && sz >= Math.floor(Math.floor(bz0 / TILE_M) / s) && sz <= Math.floor((Math.ceil(bz1 / TILE_M) - 1) / s);
  }
  private placeSector(key: string, mesh: THREE.Mesh) {
    const old = this.sectors.get(key); if (old) { this.terrainGroup.remove(old); disposeSector(old); }
    this.sectors.set(key, mesh); this.terrainGroup.add(mesh); this.far?.hide(key, true);
  }
  /** P7: refine one coarse sector (the nearest to `at` first) at full detail; false when none is left. #7047: its tiles are
   *  baked first, until `until`; a call that runs out of time leaves the sector coarse and the next call goes on with it. */
  refineCoarseSector(at: [number, number] | null, until = Infinity): boolean {
    const m = this.model; if (!m || !this.coarse.size) return false;
    let best = '', bd = Infinity;
    for (const key of this.coarse) { const [sx, sz] = key.split(',').map(Number), d = at ? rectDistance(at[0], at[1], sx * SECTOR_TILES * TILE_M, sz * SECTOR_TILES * TILE_M, (sx + 1) * SECTOR_TILES * TILE_M, (sz + 1) * SECTOR_TILES * TILE_M) : 0; if (d < bd) { bd = d; best = key; } }
    const [bx0, bz0, bx1, bz1] = m.ground().extent, [sx, sz] = best.split(',').map(Number);
    const drawn = this.sectors.has(best) || this.wantedSector(sx, sz);   // t4-phone-new: or one not drawn yet
    if (drawn) for (const _ of this.tileSteps(this.sectorTiles(best))) if (performance.now() >= until) return true;
    this.coarse.delete(best);
    const t: [number, number, number, number] = [Math.floor(bx0 / TILE_M), Math.floor(bz0 / TILE_M), Math.ceil(bx1 / TILE_M) - 1, Math.ceil(bz1 / TILE_M) - 1];
    if (drawn) this.placeSector(best, this.sectorMesh(sx, sz, t, true));
    return true;
  }
  /** #7047: the ground tiles in `tiles` not baked yet, one bake per step, so a builder can hand the main thread back between
   *  them. A tile is baked by the same recipe as Terrain.sample's lazy bake, so what is drawn from it is the same. */
  private *tileSteps(tiles: Iterable<readonly [number, number]>): Generator<void> {
    const t = this.model!.terrain; if (fixedTerrain(t)) return;
    const baked = t.baked();
    for (const [tx, tz] of tiles) if (!baked.has(`${tx},${tz}`)) { t.tile(tx, tz); yield; }
  }
  /** #7047: the ground tiles a thing's picture reads: a world builder's (roads, areas, scatters drape on the ground) within
   *  its shape's reach (reachesTiles' pad), inside the extent. None for anything else, or a world builder with no shape. */
  private groundTilesOf(e: Entity): [number, number][] {
    const m = this.model!, def = m.resolvedDef(e.def); if (!def || !meshFor(def)?.world) return [];
    const b = shapeBounds(e); if (!b) return [];
    const [bx0, bz0, bx1, bz1] = m.ground().extent;
    const tx0 = Math.max(Math.floor(bx0 / TILE_M), Math.floor(b[0] / TILE_M)), tz0 = Math.max(Math.floor(bz0 / TILE_M), Math.floor(b[1] / TILE_M));
    const tx1 = Math.min(Math.ceil(bx1 / TILE_M) - 1, Math.floor(b[2] / TILE_M)), tz1 = Math.min(Math.ceil(bz1 / TILE_M) - 1, Math.floor(b[3] / TILE_M));
    const out: [number, number][] = []; for (let tz = tz0; tz <= tz1; tz++) for (let tx = tx0; tx <= tx1; tx++) out.push([tx, tz]);
    return out;
  }
  /** #7047: bakes the ground `e` drapes on, a tile per step, until `until`; true once it is all baked (then it is drawn).
   *  A thing over a large ground (a long road, a wide wood) was one task of seconds on a slowed phone, all of it tile bakes. */
  private groundReady(e: Entity, until: number): boolean {
    for (const _ of this.tileSteps(this.groundTilesOf(e))) if (performance.now() >= until) return false;
    return true;
  }
  private sectorMesh(sx: number, sz: number, t: [number, number, number, number], deferMottle = false, step = TERRAIN_STEP, direct = false): THREE.Mesh {
    const steps = this.sectorMeshSteps(sx, sz, t, deferMottle, step, direct); for (;;) { const r = steps.next(); if (r.done) return r.value; }
  }
  /** For ground-maker.ts: a square on another terrain, beside the one drawn; whether a thing's picture lies on tiles; gives a square back. */
  private squareSteps(key: string, terrain: Terrain, coloured: () => void) { const [sx, sz] = key.split(',').map(Number); return this.sectorMeshSteps(sx, sz, this.tileRange(terrain.ground.extent), true, TERRAIN_STEP, false, coloured, terrain); }
  private reaches(e: Entity, tiles: Set<string>): boolean {
    const m = this.model!, def = m.resolvedDef(e.def), reads = def && !shapeBounds(e) ? meshFor(def)?.ground : undefined;
    // #10191: the horizon, 28 ms of work: only for the ground it reads, while the land is the one it was built for
    if (!reads || this.drawn.get(e.id)?.obj.userData.builtOn !== landOf(m.ground())) return reachesTiles(e, tiles);
    const [x0, z0, x1, z1] = this.tileRange(); return reads === 'edge' && [...tiles].some((k) => { const [x, z] = k.split(',').map(Number); return x <= x0 || x >= x1 || z <= z0 || z >= z1; });
  }
  private giveBack(mesh: THREE.Mesh) { disposeSector(mesh); }
  /** For ground-maker.ts too: whether a square not shown yet was made in other colours than the ground has now; and gives it these, some rows
   *  a step. Its shape stays as it was made on `terrain`. */
  private otherColours(mesh: THREE.Mesh): boolean { return mesh.userData.palette !== this.palette(); }
  private *recolour(mesh: THREE.Mesh, terrain: Terrain): Generator<void> {
    const m = this.model!, palette = this.palette(), { position, color } = mesh.geometry.attributes, own = groundRealismFor(palette) ? ownShare(palette) : null, colours = terrainColorFor(palette, !!own), c = new THREE.Color(), n = position.count, x1 = position.getX(n - 1), z1 = position.getZ(n - 1);
    const [ex0, ez0, ex1, ez1] = m.ground().extent, painted = position.getX(0) < ex0 || position.getZ(0) < ez0 || x1 > ex1 || z1 > ez1 ? edgePaint(m) : null, out = new Float32Array(n * 3), ownAt = own && new Float32Array(n);
    for (let i = 0; i < n; i++) {
      if (i % 2048 === 2047) yield;
      const x = position.getX(i), z = position.getZ(i), on = painted && (x < ex0 || z < ez0 || x > ex1 || z > ez1) ? painted(x, z) : null;
      if (on) c.setRGB(...on); else colours(c, position.getY(i), terrain.slope(Math.min(x, x1 - 1e-3), Math.min(z, z1 - 1e-3)), m.constants.base, x, z);
      out[i * 3] = c.r; out[i * 3 + 1] = c.g; out[i * 3 + 2] = c.b; if (ownAt) ownAt[i] = own!(x, z);
    }
    if (ownAt) mesh.geometry.setAttribute(OWN_GROUND, new THREE.BufferAttribute(ownAt, 1)); else mesh.geometry.deleteAttribute(OWN_GROUND);
    (color.array as Float32Array).set(out); color.needsUpdate = true; this.wearGround(mesh, palette);
    for (const wall of [...mesh.children] as THREE.Mesh[]) { wall.removeFromParent(); wall.geometry.dispose(); }
    (mesh.userData.finish as () => void)();   // its edge again, in these colours
  }
  /** The material for ground of a palette. Eden's meadow turf also takes the Eden realism ground shader (its own material, so a palette change never leaves it patched). */
  private wearGround(mesh: THREE.Mesh, palette: string | undefined) {
    const realism = groundRealismFor(palette), own = !!realism && !!ownShare(palette); mesh.userData.palette = palette;
    mesh.material = this.material(realism ? (own ? 'terrain-meadow-own' : 'terrain-meadow') : 'terrain', () => new THREE.MeshStandardMaterial({ vertexColors: true, roughness: realism ? 1 : 0.95, metalness: 0 }));
    if (realism) applyWorldRealism(mesh, { classify: () => 'ground' }); if (own) bareOwnGround(mesh.material as THREE.Material);
  }
  /** One sector, some rows of it a step (#10191: made while the camera moves, no frame may hold all of it); `coloured`: called
   *  when its colours are final. */
  private *sectorMeshSteps(sx: number, sz: number, t: [number, number, number, number], deferMottle: boolean, step: number, direct: boolean, coloured?: () => void, terrain = this.model!.terrain): Generator<void, THREE.Mesh> {
    const m = this.model!;
    const tx0 = Math.max(t[0], sx * SECTOR_TILES), tz0 = Math.max(t[1], sz * SECTOR_TILES);
    const tx1 = Math.min(t[2], sx * SECTOR_TILES + SECTOR_TILES - 1), tz1 = Math.min(t[3], sz * SECTOR_TILES + SECTOR_TILES - 1);
    const x0 = tx0 * TILE_M, z0 = tz0 * TILE_M, w = (tx1 - tx0 + 1) * TILE_M, d = (tz1 - tz0 + 1) * TILE_M;
    const nx = w / step, nz = d / step;
    // P7 coarse (phone arrival, far sectors): heights straight from the ground recipe at `step` m, no tile bakes
    const coarse = (step !== TERRAIN_STEP || direct) && !fixedTerrain(terrain) ? coarseHeights(terrain.ground, x0, z0, nx, nz, step) : null;
    const pos = new Float32Array((nx + 1) * (nz + 1) * 3), col = new Float32Array((nx + 1) * (nz + 1) * 3);
    const c = new THREE.Color();
    const palette = this.palette();
    const own = groundRealismFor(palette) ? ownShare(palette) : null, ownAt = own && new Float32Array((nx + 1) * (nz + 1));   // #11569: where the turf's shader gives way to a place's own colours
    const terrainColor = terrainColorFor(palette, !!own), deferred = deferMottle ? terrainColorDeferred(palette) : null;
    const [ex0, ez0, ex1, ez1] = m.ground().extent, painted = x0 < ex0 || z0 < ez0 || x0 + w > ex1 || z0 + d > ez1 ? edgePaint(m) : null;   // the last metres, past the world's edge, wear the paint that reaches it
    const nv = (nx + 1) * (nz + 1), rgb = deferred ? new Float64Array(nv * 3) : null, xz = deferred ? new Float64Array(nv * 2) : null, mottled: number[] = [];
    for (let j = 0; j <= nz; j++) { if (j % 16 === 15) yield; for (let i = 0; i <= nx; i++) {
      const x = x0 + i * step, z = z0 + j * step;
      const y = coarse ? coarse.h[j * (nx + 1) + i] : terrain.sample(Math.min(x, x0 + w - 1e-3), Math.min(z, z0 + d - 1e-3));
      const k = (j * (nx + 1) + i) * 3;
      pos[k] = x; pos[k + 1] = y; pos[k + 2] = z;
      const slope = coarse ? coarse.slope(i, j) : terrain.slope(Math.min(x, x0 + w - 1e-3), Math.min(z, z0 + d - 1e-3));
      const on = painted && (x < ex0 || z < ez0 || x > ex1 || z > ez1) ? painted(x, z) : null;
      if (deferred) {   // the colour before the mottling now; the mottling (playa-mottle.ts) after, in a worker
        if (on) c.setRGB(...on); else if (deferred(c, y, slope, m.constants.base)) mottled.push(k / 3);
        rgb![k] = c.r; rgb![k + 1] = c.g; rgb![k + 2] = c.b; xz![k / 3 * 2] = x; xz![k / 3 * 2 + 1] = z;
      } else if (on) c.setRGB(...on); else terrainColor(c, y, slope, m.constants.base, x, z);
      col[k] = c.r; col[k + 1] = c.g; col[k + 2] = c.b; if (ownAt) ownAt[k / 3] = own!(x, z);
    } }
    yield;
    const idx: number[] = [];
    for (let j = 0; j < nz; j++) for (let i = 0; i < nx; i++) { const a = j * (nx + 1) + i, b = a + 1, cc = a + nx + 1, dd = cc + 1; idx.push(a, cc, b, b, cc, dd); }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(pos, 3)); g.setAttribute('color', new THREE.BufferAttribute(col, 3)); if (ownAt) g.setAttribute(OWN_GROUND, new THREE.BufferAttribute(ownAt, 1)); g.setIndex(idx); if (!computeVertexNormals(g)) g.computeVertexNormals();   // fast-geometry: same normals
    const mesh = new THREE.Mesh(g); mesh.name = `entity-terrain ${sx},${sz}`; mesh.receiveShadow = true; this.wearGround(mesh, palette);
    const done = mesh.userData.finish = () => { if (this.far) skirt(mesh, this.far.missOf(`${sx},${sz}`), nx, nz); coloured?.(); };
    if (deferred && mottled.length) {
      const key = `${sx},${sz}`, colour = g.attributes.color as THREE.BufferAttribute;
      mottleSector(rgb!, xz!, Uint32Array.from(mottled), col, (out) => {
        if (!coloured && this.sectors.get(key) !== mesh && this.sectors.has(key)) return;   // replaced meanwhile: the new sector has its own
        if (mesh.userData.palette !== palette) return;   // `recolour` gave it others meanwhile
        if (out !== colour.array) (colour.array as Float32Array).set(out);
        colour.needsUpdate = true; done();
      }, palette);
    } else done();
    return mesh;
  }
  /** The heights drawn now, of a world drawn from its stream; `groundNext`: those being made (ground-maker.ts). */
  private groundShown: Heights | null = null;
  private groundNext: Terrain | null = null;
  private groundMaker: GroundMaker | null = null;
  private groundAsked = false;
  /** #11471: things that only go up or down while other ground is on its way, and how high they come to stand: the ground takes them along (ground-maker.ts). */
  readonly rising = new Map<string, number>();
  private get groundComes(): boolean { return !this.back && !!this.groundShown && (!!groundTime.named || this.groundShown !== groundTime.now || !!this.groundMaker?.busy); }
  /** `count` goes up when the ground shown has other heights than before, by an edit or by looking back in time. */
  readonly groundChanges = { count: 0 };
  /** The rectangle `[x0, z0, x1, z1]` (m) in which the ground shown has changed since `count` was `since`; all of the ground
   *  when that is not known any more; null only when nothing has changed. */
  groundChangedSince(since: number): [number, number, number, number] | null {
    return since === this.groundChanges.count || !this.model ? null : this.groundMaker?.changedSince(since) ?? [...this.model.ground().extent] as [number, number, number, number];
  }
  /** Draws the ground as it was at a moment of the past (µs), or as it is (null); called in each frame. */
  followGround(us: number | null) {
    if (!this.model || !this.active || this.building) return;
    this.followWaters(); this.followForm(us !== null);
    if (!this.groundShown) return;
    if (this.groundMaker) this.groundMaker.step(us);
    else if ((us !== null || groundTime.named) && !this.groundAsked) { this.groundAsked = true; loadAlone(() => import('../ground/ground-maker.ts')).then((m) => { this.groundMaker = new m.GroundMaker(this as unknown as GroundHost); }, () => setTimeout(() => { this.groundAsked = false; }, 5000)); }
  }
  /** The bounds taken last, the ground that is waited for, and whether the page looks back (`followForm`). */
  private boxTaken: number[] | null = null;
  private formNext: SheetGround | null = null;
  private back = false;
  /** The ground as the stream gives it from some moment on: by sheets once the world has grown large, by tiles again if it is made small
   *  after that; and a large world's other bounds (a smaller one's: ground-maker.ts). While the page looks back (`back`) the ground
   *  of then stays, and the other form is taken over on the way to the present. */
  private followForm(back: boolean) {
    const { sheets, box } = groundTime, m = this.model!; this.back = back; if (!this.fromStream) return;
    if (sheets === undefined || sheets === this.land) {
      if (!this.land || !box || box === this.boxTaken) return;
      this.boxTaken = box; const extent = landIn(box, groundTime.bounds); if (String(extent) !== String(m.ground().extent)) this.groundOver(this.land, extent); return;
    }
    if (back) return;
    if (!sheets) { const now = groundTime.now!; this.formNext = null; this.groundOver(now, landOfTiles(now.keys(), groundTime.bounds) ?? m.ground().extent); return; }
    if (this.formNext === sheets) return;
    // the squares round the camera first: nothing near changes its looks when the ground is taken over
    this.formNext = sheets; const e = this.streamEye;
    void loadFarGround().then((got) => sheets.first([[e.x, e.z]], got?.REAL_WITHIN_M ?? 0, LAND_FIRST_MS)).then(() => {
      if (this.formNext !== sheets) return; this.formNext = null; if (groundTime.sheets !== sheets || this.model !== m || !this.active || this.back) return;
      this.boxTaken = groundTime.box; const box = groundTime.box ?? sheets.covered(); this.groundOver(sheets, box ? landIn(box, groundTime.bounds) : m.ground().extent);
    });
  }
  /** Draws the world on this ground, with these bounds, from the next picture on. */
  private groundOver(to: Heights | SheetGround, extent: readonly number[]) {
    const m = this.model!, had = this.tileRange(), land = 'want' in to ? to : null;
    if (land !== this.land) { this.groundMaker?.drop(); this.landFrom(land); this.groundShown = land ? null : to as Heights; this.dropFar(); }
    const next = new Terrain({ ...m.ground(), extent: [...extent] as Ground['extent'] }); fixTerrain(next, to); m.terrain = next;
    (m.constants as { extent: number }).extent = Math.max(extent[2] - extent[0], extent[3] - extent[1]);
    this.layGround({ land: true, water: true, horizon: true }); this.groundChanges.count++;
    // what was laid where there was no ground yet lies on it now
    const [x0, z0, x1, z1] = this.tileRange(), fresh = new Set<string>(); for (let z = z0; z <= z1; z++) for (let x = x0; x <= x1; x++) if (x < had[0] || x > had[2] || z < had[1] || z > had[3]) fresh.add(`${x},${z}`);
    if (fresh.size) this.settle(fresh); this.sites.refreshAll(true);
  }
  private watersShown: Ground['waters'] | null = null;
  /** The waters of the present (v2-engine/waters.ts), as the stream has them, or of the past that is shown: each that is another than drawn is drawn again. */
  private followWaters() {
    const waters = groundTime.watersThen ?? groundTime.waters; if (!waters || waters === this.watersShown || !this.fromStream) return;
    this.watersShown = waters; this.model!.ground().waters = waters; if (this.rebuildWater()) this.cover.dealAgain();
  }
  /** The sea drawn past the world's edge, where the far land gives it a colour: water at its level inside the world is the same
   *  sea and looks the same. */
  private farSea(): { level: number; c: string; murk: number } | null {
    const m = this.model!;
    for (const e of m.entities.values()) {
      const d = m.resolvedDef(e.def); if (d?.make.kind !== 'gen' || d.make.gen !== 'far-land/1') continue;
      const s = e.params?.sea as { level?: unknown; c?: unknown; murk?: unknown } | null | undefined;
      return typeof s?.c === 'string' ? { level: m.constants.base + (typeof s.level === 'number' ? s.level : -1), c: s.c, murk: seaMurk(s) } : null;
    }
    return null;
  }
  private rebuildWater(): boolean {
    const g = this.model!.ground(), sea = this.farSea(), had = new Map(this.waterGroup.children.map((o) => [o.userData.water as string, o as THREE.Mesh])), want = new Map<string, () => THREE.Mesh>();
    for (const w of g.waters) {
      // a river that is a thing of its own draws its water itself (per-point levels, flow, trimmed at lakes)
      if (w.path && this.model!.entities.has(w.id)) continue;
      // a hair below the level: where the ground around a pond is exactly at its level (a carve's rim) the water plane
      // was coplanar with the terrain and z-fought into a jagged edge near the camera; now the ground wins there
      const of = sea && w.area && Math.abs(w.level - sea.level) < 0.05 ? { color: sea.c, opacity: sea.murk } : undefined;
      want.set(JSON.stringify([w, of]), () => waterMesh((w.area ? flatWater(w.area) : ribbon(w.path!, w.w!)).translate(0, w.level - WATER_SINK_M, 0), waterMaterial(of), 'entity-water'));
    }
    if (g.seaLevel !== undefined) {
      const [bx0, bz0, bx1, bz1] = g.extent, half = Math.max(bx1 - bx0, bz1 - bz0) / 2, level = g.seaLevel;
      want.set(JSON.stringify(['sea', g.extent, level]), () => waterMesh(new THREE.PlaneGeometry(half * 8, half * 8).rotateX(-Math.PI / 2).translate((bx0 + bx1) / 2, level - WATER_SINK_M, (bz0 + bz1) / 2), waterMaterial(), 'entity-sea'));
    }
    let changed = false;
    for (const [key, mesh] of had) if (!want.has(key)) { mesh.removeFromParent(); mesh.geometry.dispose(); changed = true; }
    for (const [key, make] of want) if (!had.has(key)) { const mesh = make(); mesh.userData.water = key; this.waterGroup.add(mesh); changed = true; }
    return changed;
  }
  /** A ring of low hills beyond the extent so the edge of the world is a horizon, not a cliff. */
  private buildHorizon() {
    if (this.horizon) { this.group.remove(this.horizon); this.horizon.traverse((o) => { (o as THREE.Mesh).geometry.dispose(); if (o !== this.horizon) ((o as THREE.Mesh).material as THREE.Material).dispose(); }); }
    const m = this.model!, c = new THREE.Color();
    // its near colour is the world's ground (a desert world's horizon is desert), fading into the sky's haze
    const near = new THREE.Color(horizonBaseFor((m.state as { ground?: { palette?: string } }).ground?.palette)), haze = new THREE.Color(0x9fb3c8);
    // t4-phone: the heights along the edge from the ground recipe at each point (no bake of every tile along the world's edge:
    // ~0.1 s of 4x CPU before a phone's poster); the same heights as the tiles' within their 1 m interpolation
    const heights = (x: number, z: number) => fixedTerrain(m.terrain) ? m.terrain.sample(x, z) : heightAt(groundForTile(m.terrain.ground, Math.floor(x / TILE_M), Math.floor(z / TILE_M)), x, z);
    const [tx0, tz0, tx1, tz1] = this.tileRange(), land = [tx0 * TILE_M, tz0 * TILE_M, (tx1 + 1) * TILE_M, (tz1 + 1) * TILE_M] as const; // the land is drawn to its last tile's edge
    // on a phone the hills are the world's end, a coarse ring gone in the haze; else land goes on behind them (#10677)
    const goesOn = landGoesOn(), { position, index, far, lump, outer } = landBeyond(land, heights, { base: m.constants.base, seed: hashSeed(m.seed), under: this.land ? 3 : 0.5, goesOn });
    const col = far.flatMap((f, i) => { c.set(near).lerp(haze, f * (goesOn ? 0.12 : 0.9)).multiplyScalar(1 + 0.07 * lump[i] * Math.min(1, f * 4)); return [c.r, c.g, c.b]; });
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(position, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3)); g.setIndex(index); g.computeVertexNormals();
    this.horizon = new THREE.Mesh(g, this.material('horizon', () => new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1, fog: true })));
    const cx = (land[0] + land[2]) / 2, cz = (land[1] + land[3]) / 2;
    if (goesOn) flatsOn(this.horizon.material as THREE.MeshStandardMaterial, [cx, cz, land[2] - cx, land[3] - cz], near.g > near.r);
    this.horizon.name = 'entity-horizon'; this.horizon.userData.cameraTransparent = true;
    // #10677: past the hills the land goes on as far as an eye up in the air sees it
    if (goesOn) this.horizon.add(plainBeyond(this.horizon.material as THREE.MeshStandardMaterial, cx, cz, m.constants.base + 8, c.set(near).lerp(haze, 0.12), (a) => outer(a) * 0.98));
    this.group.add(this.horizon);
  }

  // ---------- things ----------

  /** #11569: the lawns and bare grounds laid over an outline, made anew when the ground's colours change: their rims run out into it. */
  private repaintLaid() { for (const e of [...this.model!.entities.values()]) { const make = this.drawn.has(e.id) && this.model!.resolvedDef(e.def)?.make; if (make && make.kind === 'gen' && make.gen === 'lawn/1') this.tryDraw(e, false, true); } }
  private draw(e: Entity, ease: boolean, force = false, existingParent = false) {
    const m = this.model!; const def = m.resolvedDef(e.def);
    if (!def) return;
    // PERF-STREAM: a thing beyond the ring is not built (its record is kept; it is drawn when the camera comes); one that
    // is drawn and now beyond it is unloaded. A new thing near the camera (a diff) is built at once (probe).
    if (this.ring) { if (this.streaming?.phone) nearPart!.wholeOf(this.model!, this.wholes, e, def); this.ringSet(e, def); if (!this.ring.isWanted(e.id) && !this.ring.probe(e.id)) { if (this.drawn.has(e.id)) this.unload(e.id); return; } }
    if(def.components.carryable&&(def.components.light||def.components.lights))this.lightMoves.add(e.id);
    if (def.tags.includes('horizon')) this.horizonBy.add(e.id); else this.horizonBy.delete(e.id);
    const parent = e.in.parent !== 'world' ? m.entities.get(e.in.parent) : undefined;
    if (parent && m.resolvedDef(parent.def)?.components.body) this.held.set(e.id, parent.id); else this.held.delete(e.id);
    // #435: a doorless container (a swap shelf) hides nothing and has no lid to follow, so its contents are ordinary things
    const pdef = parent && m.resolvedDef(parent.def);
    if (pdef && keptBehindDoor(pdef, e.in.slot)) this.keptIn.set(e.id, parent!.id); else this.keptIn.delete(e.id);
    const existing = this.drawn.get(e.id);
    const defHash = def.hash + ':' + JSON.stringify(e.params ?? {}) + ':' + JSON.stringify(e.state ?? {}) + ':' + JSON.stringify(e.shape ?? null) + ':' + JSON.stringify(e.r ?? 0) + (e.state?.weathered ? ':' + m.worldPose(e).s : '');   // what wears is dressed at its real size
    const builder = meshFor(def);
    const isWorld = !!builder?.world;
    const wp = m.worldPose(e);
    const target = isWorld ? new THREE.Vector3(0, 0, 0) : new THREE.Vector3(wp.x, wp.y, wp.z);
    // Soul Actions entry 33: a fire or neon sign lit by hand in place is redrawn at once (no edit ease, during which
    // nothing animates), so its catch or strike plays from the contact
    const inPlace = !!existing && !existing.removing && existing.to.p.distanceTo(target) < 1e-6 && existing.to.s === wp.s && def.tags.includes('hand-operated') && (def.tags.includes('neon') || hasFlames(def));
    if (inPlace) ease = false;
    const refinement = ease && !isWorld ? this.sites.refinement(e, m) : null;
    const glides = !refinement && !!existing && !existing.removing && this.gliding.has(e.id);
    if (!refinement && !this.dropping.has(e.id) && !glides) ease = false;   // moved, changed, or one of many: as the world has it, at once
    // #1664: a newly admitted surface child is already supported, not an airborne God creation.
    // Preserve construction refinement and all births without a parent that existed before this update.
    if (!existing && existingParent && !refinement && parent && pdef?.slots.some(slot => slot.id === e.in.slot && slot.kind === 'surface')) ease = false;
    // Completed native work already committed this ordinary ground output at full size. God edits retain their creation ease.
    if (!existing && !isWorld && !refinement && e.by === 'engine' && e.in.parent === 'world' && wp.y === 0 && !def.components.body) ease = false;
    // #6519: with reduced motion asked for, a new thing appears in place (no drop)
    if (!existing && ease && !refinement && this.reducedMotion()) ease = false;
    if (existing && existing.defHash === defHash && !existing.removing && !force) {
      if (isWorld) return;
      // The parent or slot can change without changing the world pose. Resolve its host again even when no easing is needed.
      if (existing.interior) existing.interior.stale = true;
      this.live.add(e.id); this.touchDependents(e.id);
      const was = existing.to.p;
      if (!ease && existing.to.s === wp.s && was.x === target.x && was.z === target.z && (was.y !== target.y || this.rising.has(e.id)) && this.groundComes) { this.rising.set(e.id, target.y); target.y = was.y; } else this.rising.delete(e.id);
      // lane PERF-SNAPSHOT: a settled thing asked to stay where it is (a resync, a parent's children re-posed) is left
      // alone: its pose is not re-eased, so it stays settled (frozen on the phone tier) and nothing flashes
      if (!ease && existing.settled && existing.to.p.equals(target) && existing.to.s === wp.s && existing.obj.rotation.y === wp.yaw && (!Array.isArray(e.r) || (existing.obj.rotation.x === e.r[1] && existing.obj.rotation.z === e.r[2]))) return;
      existing.obj.rotation.set(0, wp.yaw, 0); applyTilt(existing.obj, e);
      existing.from = refinement ? { p: target.clone(), s: wp.s * refinement.scale } : { p: ease ? existing.obj.position.clone() : target.clone(), s: ease ? existing.obj.scale.x : wp.s };
      const since = this.now - existing.t0, gap = existing.glides && since <= GLIDE_MOST ? since : GLIDE_FIRST;
      existing.to = { p: target, s: wp.s }; existing.dur = !ease ? 0.001 : glides ? Math.max(gap, existing.glides ?? 0) / 1000 * GLIDE_OVER : refinement?.seconds ?? EASE_IN_S; existing.t0 = this.now; existing.glides = glides ? gap : 0; existing.settled = false;
      return;
    }
    let built = this.build(e, def);
    if (!built) { if (existing) this.undraw(e.id); return; }
    // Soul Actions: moving water (sprinkler fan, tap stream, shower) while the thing is on; GPU points, never instanced
    { const jets = waterJets(def as never, e.state, e.params ?? {}); if (jets) { built.add(jets); delete built.userData.instanceKey; }
      if (jets?.userData.waterJet === 'stream') this.tapJets.set(e.id, jets as THREE.Points); else this.tapJets.delete(e.id); }
    // Entry 34: a growing planter's plants, eased from how they were last drawn to what the state now asks for; a can
    // carried by its handle (a `carry` slot) is posed from the hand every frame, so never instanced
    if (isGrowingDef(def as never) || built.userData.lookGrowth !== undefined) {   // SA-D2: or a looks-table grow row
      // a table plant (SA-D2) wilts only by its wilt row and keeps its soil part whole
      const look = this.plantsNow(built, e, def), shown = this.plantShown.get(e.id) ?? look;
      built.add(plantGroup(seedOf(e.id), shown)); delete built.userData.instanceKey; setPatch(built, shown.m); this.growing.add(e.id);
      if (!sameLook(shown, look)) this.plantTweens.set(e.id, { from: shown, to: look, t0: this.now, dur: lookSeconds(shown, look) * 1000 }); else this.plantTweens.delete(e.id);
      this.plantShown.set(e.id, shown);
    }
    { const grip = (def as unknown as { slots?: { kind: string; p: number[] }[] }).slots?.find((x) => x.kind === 'carry'); if (grip) { built.userData.handleGrip = [...grip.p]; delete built.userData.instanceKey; } }
    // what its kind says it gives off (fx/given-off.ts), from where it stands as it is drawn, in one draw with all others
    if ((def as GivesOffDef).gives_off) this.givesOff().put(e.id, def as GivesOffDef, e.state, () => { const d = this.drawn.get(e.id); return d && !d.removing && d.shown !== false ? d.obj : null; }, built); else this.givenOff?.drop(e.id);
    // SA-D2: a thing whose looks table has a steam row steams from that part (by the table, not by what the thing is called)
    { const sp = built.userData.lookSteamPart as THREE.Object3D | undefined, old = this.steamers.get(e.id);
      if (sp) { delete built.userData.instanceKey; if (old) old.part = sp; else { const pts = steam('cup'); this.thingsGroup.add(pts); this.steamers.set(e.id, { pts, kind: 'part', part: sp }); } }
      else if (old?.kind === 'part') { old.pts.removeFromParent(); (old.pts.material as THREE.Material).dispose(); this.steamers.delete(e.id); } }
    // Entry 43: a kettle is filled through its lid and pours from its spout (a can: its filler and its rose); kettles and
    // cups of tea steam (a plume placed each frame from their state and the depicted tick)
    if (isKettleDef(def as never)) built.userData.vessel = { opening: KETTLE_OPENING, outlet: KETTLE_SPOUT, angle: KETTLE_SPOUT_ANGLE, pour: 'spout' };
    if (isKettleDef(def as never) || isTeaCupDef(def as never)) {
      delete built.userData.instanceKey;
      if (!this.steamers.has(e.id)) { const kind = isKettleDef(def as never) ? 'kettle' : 'cup', pts = steam(kind); this.thingsGroup.add(pts);
        let lamp: THREE.Mesh | undefined; if (kind === 'kettle') { lamp = new THREE.Mesh(new THREE.SphereGeometry(0.0055, 8, 6), new THREE.MeshBasicMaterial({ color: 0xff7a2a })); lamp.name = 'kettle switch lamp'; lamp.visible = false; this.thingsGroup.add(lamp); }
        this.steamers.set(e.id, { pts, kind, lamp }); }
    }
    // State is visible on this frame, including during the generic edit easing.
    // Waiting for animate()'s settled transform left an OFF bulb glowing for 2.5 s.
    if (def.components.light || def.components.lights) syncLightGlow(built,e,def,m,this.now/1000);
    const opening=existing&&def.tags.includes('hand-operated')?beginOpeningMotion(built,existing.obj,this.now):undefined;
    // before it goes into a pool: new, unless one stood here or it was seen in a hand, or in a picture of the past
    const seen = !!existing || this.fromHand.has(e.id) || !!this.past.get(e.id)?.made; if (!seen) comesNew(built);
    // Shared builders can hand back the very geometry the old object owns. Register the new owner first, so replacing
    // the sole drawn copy cannot dispose a buffer the replacement or its pool is about to use.
    // static things with an instance key share one InstancedMesh per part (a few draws for hundreds of props)
    const rainbow = isRainbowDef(def), pools = !this.immutable && !isWorld && !rainbow && !hasMotion(def) && typeof built.userData.instanceKey === 'string' && instanceable(built);
    if (e.state?.weathered && !isWorld) weather(built, e, wp.s, pools ? this.instancer : null);   // #11553; what comes from a file is dressed as it comes in (mesh.mesh.ts)
    this.retainGeometry(built, isWorld);   // #10275: also in a small world for what is laid on the ground, which each edit of the ground draws again
    if (builder?.ground) built.userData.builtOn = landOf(m.ground());
    if (isWorld) built.userData.laidOn = this.builtLaidOn;
    // a field whose plants come from a worker is empty until they are here: the one that stood there stays until then (#10191)
    const fills = built.userData.fills as Promise<void> | undefined;
    if (existing) { if (existing.inst) this.instancer.remove(existing.inst, e.id); else if (fills && !existing.obj.userData.fills) this.stays.set(e.id, existing); else this.takeDown(existing); this.drawn.delete(e.id); }
    if (fills) void fills.then(() => { if (this.drawn.get(e.id)?.obj === built) this.goes(e.id); }); else this.goes(e.id);
    // a rainbow thing is weather: hidden until the atmosphere shows it after rain (its own meshes, never instanced)
    if (rainbow) holdRainbow(built);
    const instKey = pools ? built.userData.instanceKey as string : undefined;
    if (instKey && !this.sharedPictures.has(instKey)) { let moves = false; built.traverse((o) => { moves ||= !!o.userData.looksRest; }); if (moves) this.sharedPictures.set(instKey, built); }
    if (instKey) { this.instancer.ensure(instKey, built, def); if (built.userData.ofCopy) this.instancer.own(instKey, e.id, built.userData.ofCopy as number[]); if (seen) this.instancer.takesPlace(instKey); this.releaseGeometry(built); built = new THREE.Object3D(); }
    if (!isWorld) { built.rotation.set(0, wp.yaw, 0); applyTilt(built, e); }
    const fresh = !existing;
    const from = refinement ? { p: target.clone(), s: wp.s * refinement.scale } : fresh && ease ? { p: target.clone().add(new THREE.Vector3(0, DROP_M, 0)), s: this.dropping.size > 1 ? wp.s : wp.s * DROP_SCALE } : { p: target.clone(), s: wp.s };
    built.position.copy(from.p); built.scale.setScalar(from.s);
    if (!instKey) this.thingsGroup.add(built);
    const to = { p: target, s: isWorld ? 1 : wp.s };
    if (isWorld) { from.s = fresh && ease ? 1 : 1; }
    const mdef = rideMotionDef(def);  // BALLOON-BODY: a ride balloon does not hover; Core's vehicle owns its motion
    this.drawn.set(e.id, { ...(opening ? {opening} : {}), ...(instKey ? { inst: instKey, settled: false } : {}), obj: built, from, to, t0: this.now, dur: ease ? refinement?.seconds ?? EASE_IN_S : 0.001, defHash, world: isWorld, ...(hasMotion(mdef) ? { motion: { entity: e, def: mdef, yaw: wp.yaw, glowOnly: glowOnly(mdef) } } : {}) });
    if (this.motionInstancing && !instKey && hasMotion(mdef) && !glowOnly(mdef) && !hasFlames(mdef) && !rainbow) this.motionInstancer.track(built);   // PERF-BATCH round 2
    // entry 42: a thing kept in a shut container is hidden from its first frame (a resync can draw before the next update)
    if (this.keptIn.has(e.id)) { const k = this.drawn.get(e.id)!, v = this.interiorVisible(e.id, k); if (k.inst) k.shown = v; else k.obj.visible = v; }
  }
  private undraw(id: string, delaySeconds = 0, atOnce = false) {
    this.forget(id);
    if (this.ring && !this.model?.entities.has(id)) this.ring.delete(id);   // PERF-STREAM: gone from the world
    const d = this.drawn.get(id); if (!d || d.removing) return;
    d.removing = true; d.settled = false; d.glides = 0; d.from = { p: d.obj.position.clone(), s: d.obj.scale.x }; d.to = { p: d.obj.position.clone().add(new THREE.Vector3(0, 2, 0)), s: 0.01 }; d.t0 = this.now + delaySeconds * 1000; d.dur = atOnce || this.reducedMotion() ? 0.001 : EASE_OUT_S;
  }
  /** How a planter's plants stand, by its state, or by its looks table's growth and wilt rows. */
  private plantsNow({ userData }: THREE.Object3D, e: Entity, def: StoredDef): PlantLook {
    const look = plantLookOf(e.state, def as never);
    if (userData.lookGrowth !== undefined) { look.g = Math.min(4, (userData.lookGrowth as number) / 1000); look.w = Math.min(1, ((userData.lookWilt as number | undefined) ?? 0) / 1000); look.m = 1; }
    return look;
  }
  /** Pictures that stand until the one that replaces them is filled, by thing. */
  private readonly stays = new Map<string, Drawn>();
  private goes(id: string) { const d = this.stays.get(id); if (d) { this.stays.delete(id); this.takeDown(d); this.staticRevision++; } }
  private takeDown(d: Drawn) { if (d.frozen) this.thaw(d); this.motionInstancer.untrack(d.obj); this.thingsGroup.remove(d.obj); disposeObject(d.obj); this.releaseGeometry(d.obj); }
  /** What a thing's picture had around it (jets, steam, growth, where it is kept or held). */
  private forget(id: string) {
    this.goes(id);
    this.held.delete(id); this.horizonBy.delete(id); this.givenOff?.drop(id);
    this.tapJets.delete(id); this.growing.delete(id); this.plantShown.delete(id); this.plantTweens.delete(id);
    { const pour = this.pours.get(id); if (pour) { pour.removeFromParent(); (pour.material as THREE.Material).dispose(); this.pours.delete(id); } }
    { const st = this.steamers.get(id); if (st) { st.pts.removeFromParent(); (st.pts.material as THREE.Material).dispose(); st.lamp?.removeFromParent(); this.steamers.delete(id); } } this.keptIn.delete(id);
  }
  /** The same canonical mesh factory as scenery, detached from world entities while native-held. */
  heldPicture(entry: HeldEntry, mode?:'probe'): HeldPicture | null {
    if (!this.model) return null;
    const resolved = this.heldKind(entry); if (!resolved) return null;
    if(mode==='probe'){try{return this.probeHeld(entry,resolved);}catch{return null;}}
    // The stream world layer removes hand children; never draw a second copy during that handoff.
    if ([entityId(entry.id), entry.origin].some((id) => id && this.drawn.has(id) && this.past.get(id)?.pose !== null)) return null;
    const entity = { id: entry.id, def: resolved.def.ref, in: { parent: 'world' }, state: resolved.state,
      ...(entry.params ? { params: entry.params } : {}) } as Entity;
    const object = this.build(entity, resolved.def); if (!object) return null;
    weather(object, { ...entity, id: entry.origin ?? entityId(entry.id) }, timesOf(entry));   // #11553: worn in the hand as where it stood, with the same stains: by the id it is drawn by there
    this.retainGeometry(object);
    const box = modelBox(resolved.def) ?? heldMeshBounds(object);
    if (box.isEmpty()) { disposeObject(object); this.releaseGeometry(object); return null; }
    let disposed = false; const size={min:box.min.toArray(),max:box.max.toArray()};
    if(this.heldSizes.size>=200)this.heldSizes.clear();this.heldSizes.set(this.heldLook(entry,resolved),size);
    // one drawn as its box, or before the page knows its kinds' grips, is asked for again: its look can come while it is held
    const points=Object.keys(resolved.points).length,rough=isBox(resolved.def)||!kindEntriesGeneration();
    const current=()=>{const now=this.heldKind(entry);return !!now&&now.def.ref===resolved.def.ref&&Object.keys(now.points).length===points;};
    object.scale.multiplyScalar(timesOf(entry));
    if (this.shines(entity, resolved.def)) { this.lamps.set(entry.id, { e: entity, def: resolved.def, obj: object }); this.lightSeq++; }
    return { object, ...this.holdOf(resolved,size,entry), ...(rough?{current}:{}), dispose: () => {
      if (disposed) return; disposed = true; if (this.lamps.get(entry.id)?.obj === object) { this.lamps.delete(entry.id); this.lightSeq++; } object.removeFromParent(); disposeObject(object); this.releaseGeometry(object);
    } };
  }

  private heldKind(entry:HeldEntry){return heldKindOf(entry,ref=>this.model?.resolvedDef(ref));}
  /** Where hands hold it, where it is touched and its measures: `own` is its kind's own, a larger or smaller one's go with it (#11544). */
  private holdOf(kind:HeldKind,own:NonNullable<HeldPicture['bounds']>,entry:HeldEntry){const k=timesOf(entry),at=([x,y,z]:readonly [number,number,number])=>[x*k,y*k,z*k] as const,size={min:at(own.min),max:at(own.max)};
    const contacts=Object.entries(kind.points).filter(([,p])=>p.role==='contact').map(([name,p])=>[name,at(p.at)] as const);return {bounds:size,...holdOf(Object.values(kind.points).filter(p=>p.role==='grip').map(p=>at(p.at)),size,k),...(contacts.length?{contacts:Object.fromEntries(contacts)}:{})};}
  /** The sizes of the things drawn in hands, by what they were drawn as: a probe of one that is not a kit's recipe needs no more. */
  private readonly heldSizes=new Map<string,NonNullable<HeldPicture['bounds']>>();
  private heldLook(entry:HeldEntry,kind:HeldKind){return JSON.stringify([kind.def.hash,kind.state,entry.params??null]);}

  /** Same canonical kit recipe, isolated from live prototype/effect/material and geometry-owner caches. */
  private probeHeld(entry:HeldEntry,resolved:HeldKind):HeldPicture|null {
    const model=modelBox(resolved.def),known=model?{min:model.min.toArray(),max:model.max.toArray()}:this.heldSizes.get(this.heldLook(entry,resolved));
    if(known){const object=new THREE.Group();return {object,...this.holdOf(resolved,known,entry),dispose(){object.removeFromParent();}};}
    const def=resolved.def;if(def.make.kind!=='gen'||def.make.gen!=='kit/2')return null;
    const entity={id:entry.id,def:def.ref,in:{parent:'world'},state:resolved.state,...(entry.params?{params:entry.params}:{})} as Entity;
    const params=paramsOf(entity,def),args=def.make.args??{};
    // These paths use shared textures/effects; no speculative probe may touch their lifetime or caches.
    const expanded=expandKitProgram(args,params);
    if(params.condition==='construction'||expanded.shapes.some(s=>s.faces||s.material==='water'||isSprayShape(s)))return null;
    const materials=new MaterialLib(),geometries=new Set<THREE.BufferGeometry>(),initialMaterials=new Set<THREE.Material>();
    let object:THREE.Object3D|null=null;
    const collect=(o:THREE.Object3D)=>o.traverse(c=>{const m=c as THREE.Mesh;if(!m.isMesh)return;geometries.add(m.geometry);for(const mat of Array.isArray(m.material)?m.material:[m.material])initialMaterials.add(mat);});
    try {
      const model=new WorldModel({constants:this.model!.constants,seed:'held-history-probe'});
      const ctx:MeshCtx={canonicalContext:true,def,entity,params,args,baked:model.bake(def,entity.params??{},0),model,materials,tint:paletteTint(def,params,entity.state)};
      object=buildKit(args,{materials,tint:ctx.tint,params,state:resolved.state,smokeFx:false});collect(object);
      object=applyLook(object,ctx);if(!object)return null;
      const box=heldMeshBounds(object);if(box.isEmpty())return null;
      const metadata=new THREE.Group(),size={min:box.min.toArray(),max:box.max.toArray()};
      return {object:metadata,...this.holdOf(resolved,size,entry),dispose(){metadata.removeFromParent();}};
    } finally {
      if(object)object.traverse(c=>{const m=c as THREE.Mesh;if(!m.isMesh)return;geometries.add(m.geometry);for(const mat of Array.isArray(m.material)?m.material:[m.material])if(!initialMaterials.has(mat))mat.dispose();});
      for(const geometry of geometries)geometry.dispose();materials.dispose();object?.removeFromParent();
    }
  }

  /** One Object3D for an entity, from its def's mesh half (gen-mesh registry). Null when it has no picture (landforms, prefab roots, bodies). */
  private build(e: Entity, def: StoredDef, past?: Pick<MeshCtx, 'preview' | 'then'>): THREE.Object3D | null {
    const builder = this.builderFor(e, def);
    if (!builder) return null;
    // #7047: a picture built in parts between tasks (partsReady) is taken as it was finished
    const fits = (q: Part | null | undefined): q is Part => !!q?.done && q.m === this.model && q.e === e, ahead = this.ahead.get(e.id), p = fits(ahead) && (ahead.laidOn === this.laidOn(e, builder) || this.rightHere(ahead.laidOn, e, builder)) ? ahead : fits(this.parts) ? this.parts : this.streamParts;
    let made: { obj: THREE.Object3D | null; error?: unknown } | null = null, ctx: MeshCtx;
    this.builtLaidOn = this.laidOn(e, builder);
    if (fits(p)) { if (p === ahead) this.ahead.delete(e.id); else if (p === this.parts) this.parts = null; else this.streamParts = null; made = p; ctx = p.ctx; this.builtLaidOn = p.laidOn; } else ctx = { ...this.ctxFor(e, def), ...past };
    try { if (made?.error !== undefined) throw made.error; const obj = made ? made.obj : builder.build(ctx); if (obj) { obj.name ||= `entity ${e.name ?? e.id}`; obj.userData.entity ??= e.id; /* K4: a click on it names its entity (the camera follows one the takes carry) */ const k = builder.instanceKey?.(ctx); if (k) obj.userData.instanceKey = `${def.make.kind === 'gen' ? def.make.gen : def.make.kind}|${k}`; } return obj; } catch (err) { this.stats.lastError = `${def.ref}: ${String(err)}`; return null; }
  }
  /** The builder that draws a thing, or none (landforms, prefab roots, bodies; flags while they are switched off). */
  private builderFor(e: Entity, def: StoredDef): MeshBuilder | null {
    if (def.make.kind === 'none' || def.make.kind === 'parts') return null;
    if (!godFeature('flags') && isFlagDef((def as { ref?: string }).ref ?? e.def)) return null;   // G5: flags are switched off; their poles are not drawn
    return meshFor(def) ?? null;
  }
  private ctxFor(e: Entity, def: StoredDef): MeshCtx {
    const m = this.model!, params = paramsOf(e, def);
    return {
      canonicalContext: this.immutable, def, entity: e, params, args: def.make.kind === 'gen' ? ((def.make.args ?? {}) as Record<string, unknown>) : {},
      baked: m.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: m, materials: this.lib,
      // R4: a creator's recolour of one of the def's palette keys (`souls-god recolor --part <key>`) is that part's colour
      tint: paletteTint(def, params, e.state),
    };
  }
  /** #7047: the thing being built in parts (a builder with steps), kept across the first build's or the fill's tasks for
   *  that entity record in that model; build() takes it once done. */
  private parts: Part | null = null;
  /** The same for what comes into the drawn ring (`streamStep`), which goes on while the fill builds. */
  private streamParts: Part | null = null;
  /** What the picture built last lies on (`laidOn`), as it was when its building began. */
  private builtLaidOn: string | undefined;
  private partOf(e: Entity, def: StoredDef, builder: MeshBuilder): Part | null {
    let ctx: MeshCtx; try { ctx = this.ctxFor(e, def); } catch { return null; }   // build() meets the same error
    return { m: this.model!, e, builder, ctx, laidOn: this.laidOn(e, builder), steps: builder.buildSteps?.(ctx) ?? null, done: false, obj: null };
  }
  /** #7047: builds `e` in parts until `until` when its builder gives steps (a wide draped area was one task of seconds on a
   *  slowed phone); true once it is built (draw() then takes it) or when it has no steps (draw() builds it at once). */
  private partsReady(e: Entity, until: number, at: 'parts' | 'streamParts' = 'parts'): boolean {
    const m = this.model!, def = m.resolvedDef(e.def), builder = def && this.builderFor(e, def);
    if (!def || !builder?.buildSteps) return true;
    let p = this[at];
    if (!p || p.m !== m || p.e !== e || p.laidOn !== this.laidOn(e, builder) && !this.rightHere(p.laidOn, e, builder)) { this.dropParts(at); p = this[at] = this.partOf(e, def, builder); if (!p) return true; }
    if (p.done) return true;
    try { for (;;) { const step = p.steps!.next(); if (step.done) { p.done = true; p.obj = step.value; return true; } if (performance.now() >= until) return false; } }
    catch (error) { p.done = true; p.error = error ?? Error('build failed'); return true; }
  }
  /** #7047: a part-built picture nobody took (the thing was not drawn after all, or the build moved on): its geometry goes. */
  private dropParts(at: 'parts' | 'streamParts' = 'parts') { const p = this[at]; this[at] = null; if (p) dropPart(p); }

  private material(key: string, make: () => THREE.Material) { let m = this.materials.get(key); if (!m) { m = make(); this.materials.set(key, m); } return m; }
}

/** #7047: a thing's picture that is built in parts. `laidOn`: the ground it was begun on (`WorldEntityLayer.laidOn`). */
type Part = { m: WorldModel; e: Entity; builder: MeshBuilder; ctx: MeshCtx; laidOn: string | undefined; steps: Generator<void, THREE.Object3D | null> | null; done: boolean; obj: THREE.Object3D | null; error?: unknown };
function dropPart(p: Part) {
  if (!p.done) { p.steps?.return(null); return; }
  p.obj?.traverse((o) => { (o as THREE.Mesh).geometry?.dispose(); });
}
/** #10191: a sector's mesh with what hangs from it. */
function disposeSector(mesh: THREE.Mesh) { mesh.geometry.dispose(); for (const c of mesh.children) (c as THREE.Mesh).geometry?.dispose(); }
/** #10191: a wall down from a real square's edge, as deep as the simple form beside it can lie lower between the points where
 *  both are exact (its `miss`): no gap to see through. The edge's own colours and normals, so that it is not seen itself. */
function skirt(mesh: THREE.Mesh, miss: number, nx: number, nz: number) {
  if (miss < 0.005 || mesh.children.length) return;
  const w = nx + 1, rim: number[] = [];
  for (let i = 0; i < nx; i++) rim.push(i); for (let j = 0; j < nz; j++) rim.push(j * w + nx); for (let i = nx; i > 0; i--) rim.push(nz * w + i); for (let j = nz; j > 0; j--) rim.push(j * w);
  const g = new THREE.BufferGeometry(), n = rim.length, idx: number[] = [];
  for (const name of ['position', 'normal', 'color', OWN_GROUND]) {
    const at = mesh.geometry.attributes[name]; if (!at) continue;
    const from = at.array, s = at.itemSize, to = new Float32Array(n * 2 * s);
    rim.forEach((v, i) => { for (let e = 0; e < s; e++) to[i * s + e] = to[(n + i) * s + e] = from[v * s + e]; if (name === 'position') to[(n + i) * 3 + 1] -= miss + 0.05; });
    g.setAttribute(name, new THREE.BufferAttribute(to, s));
  }
  for (let i = 0; i < n; i++) { const b = (i + 1) % n; idx.push(i, b, n + i, b, n + b, n + i); }
  g.setIndex(idx); const wall = new THREE.Mesh(g, mesh.material); wall.name = `${mesh.name} edge`; wall.receiveShadow = true; mesh.add(wall);
}
/** #10191: the ground's own colours at places (x, height, z, slope of each): at once, and again when a worker has mottled them. */
function groundColours(palette: string | undefined, base: number, at: Float64Array, done: (rgb: Float32Array) => void) {
  const n = at.length / 4, c = new THREE.Color(), paint = terrainColorFor(palette), deferred = terrainColorDeferred(palette), out = new Float32Array(n * 3), rgb = deferred && new Float64Array(n * 3), xz = deferred && new Float64Array(n * 2), mottled: number[] = [];
  for (let i = 0; i < n; i++) {
    const x = at[i * 4], y = at[i * 4 + 1], z = at[i * 4 + 2], slope = at[i * 4 + 3];
    if (deferred) { if (deferred(c, y, slope, base)) mottled.push(i); rgb![i * 3] = c.r; rgb![i * 3 + 1] = c.g; rgb![i * 3 + 2] = c.b; xz![i * 2] = x; xz![i * 2 + 1] = z; } else paint(c, y, slope, base, x, z);
    out[i * 3] = c.r; out[i * 3 + 1] = c.g; out[i * 3 + 2] = c.b;
  }
  done(out); if (mottled.length) mottleSector(rgb as Float64Array, xz as Float64Array, Uint32Array.from(mottled), out, done, palette);
}
/** Experimental `?stream=<m>` ring hysteresis and per-frame time slices. */
/** How far (m) the camera goes before a phone looks again at what to draw: its distances go by each thing's size, not by the ring's. */
const PHONE_RING_STEP_M = 4;
/** #8120: how often a phone looks where the Souls are, to keep what is round them built. */
const SOULS_EVERY_MS = 1000;
const STREAM_OUTER_RATIO = 1.3, STREAM_SLICE_MS = 6, STREAM_SECTOR_MS = 4;
/** A resync's draws run during play: short slices, the main thread free between them (applyDelta). */
const RESYNC_SLICE_MS = 6;
/** P7: a phone's arrival bakes the terrain sectors within this distance of its eye or target; the rest start coarse. */
const COARSE_BEYOND_M = 96;
const COARSE_STEP = 4;
/** Distance from (x, z) to the rectangle [x0, x1] x [z0, z1] (0 inside). */
function rectDistance(x: number, z: number, x0: number, z0: number, x1: number, z1: number): number {
  return Math.hypot(Math.max(x0 - x, 0, x - x1), Math.max(z0 - z, 0, z - z1));
}
/** P7: a coarse grid of heights from the ground recipe itself (each tile's own landforms), with its slope by differences. */
function coarseHeights(g: Ground, x0: number, z0: number, nx: number, nz: number, step: number): { h: Float32Array; slope: (i: number, j: number) => number } {
  const h = new Float32Array((nx + 1) * (nz + 1)); const locals = new Map<string, Ground>();
  for (let j = 0; j <= nz; j++) for (let i = 0; i <= nx; i++) {
    const x = x0 + i * step, z = z0 + j * step, tx = Math.floor(Math.min(x, x0 + nx * step - 1e-3) / TILE_M), tz = Math.floor(Math.min(z, z0 + nz * step - 1e-3) / TILE_M), k = tx + ',' + tz;
    let local = locals.get(k); if (!local) { local = groundForTile(g, tx, tz); locals.set(k, local); }
    h[j * (nx + 1) + i] = heightAt(local, x, z);
  }
  const at = (i: number, j: number) => h[Math.min(nz, Math.max(0, j)) * (nx + 1) + Math.min(nx, Math.max(0, i))];
  return { h, slope: (i, j) => Math.hypot((at(i + 1, j) - at(i - 1, j)) / (2 * step), (at(i, j + 1) - at(i, j - 1)) / (2 * step)) };
}
/** P1 phones: the fill's slices run between frames, so they are short. */
const FILL_SLICE_MS = 25;
/** #7047: the fill's slices for the things in the arrival's view: longer, so they are drawn about as soon as when a big
 *  thing was built in one task, without that task's freeze. */
const VIEW_FILL_SLICE_MS = 300;
/** Entities sorted by distance (xz) from the nearer of two points; things without a pose (world-wide: terrain kits, ...) first.
 *  `at` gives a point, or (P7) a shape's points: a path (polyline) or an area (polygon, distance 0 inside), measured to its
 *  nearest point, so a long footpath or a woodland that crosses the arrival is near even when its pose is far away.
 *  The result carries the sorted distances in `dist`. */
export type NearKey = [number, number] | { path: readonly (readonly number[])[] } | { area: readonly (readonly number[])[] } | null;
export function byDistance<T>(list: readonly T[], at: (e: T) => NearKey, a: readonly [number, number], b: readonly [number, number]): T[] & { dist?: number[] } {
  const d = list.map((e, k) => { const p = at(e); return [p === null ? 0 : Array.isArray(p) ? Math.min(Math.hypot(p[0] - a[0], p[1] - a[1]), Math.hypot(p[0] - b[0], p[1] - b[1])) : Math.min(shapeDistance(p, a), shapeDistance(p, b)), k] as [number, number]; });
  d.sort((x, y) => x[0] - y[0] || x[1] - y[1]);
  const out = d.map(([, k]) => list[k]) as T[] & { dist?: number[] }; out.dist = d.map(([x]) => x); return out;
}
function shapeDistance(s: { path: readonly (readonly number[])[] } | { area: readonly (readonly number[])[] }, q: readonly [number, number]): number {
  const pts = 'path' in s ? s.path : s.area, closed = !('path' in s);
  if (!pts.length) return Infinity;
  let best = Infinity, inside = false;
  for (let i = 0; i < pts.length; i++) {
    const p = pts[i], n = pts[i + 1] ?? (closed ? pts[0] : null);
    if (!n) { best = Math.min(best, Math.hypot(q[0] - p[0], q[1] - p[1])); continue; }
    const dx = n[0] - p[0], dz = n[1] - p[1], L = dx * dx + dz * dz, t = L > 0 ? Math.max(0, Math.min(1, ((q[0] - p[0]) * dx + (q[1] - p[1]) * dz) / L)) : 0;
    best = Math.min(best, Math.hypot(q[0] - p[0] - t * dx, q[1] - p[1] - t * dz));
    if (closed && (p[1] > q[1]) !== (n[1] > q[1]) && q[0] < p[0] + ((q[1] - p[1]) / (n[1] - p[1])) * dx) inside = !inside;
  }
  return inside ? 0 : best;
}
/** P7: the near-first sort key of a snapshot's things: a shaped thing's own shape, else its root ancestor's stored pose
 *  (no slot bakes: a building's furniture sorts with its building); things with neither come first. */
const rootOf = (byId: ReadonlyMap<string, Entity>, e: Entity): Entity => { let r = e; for (let depth = 0; r.in.parent !== 'world' && depth < 8; depth++) { const up = byId.get(r.in.parent); if (!up) break; r = up; } return r; };
export function nearKeyOf(byId: ReadonlyMap<string, Entity>): (e: Entity) => NearKey {
  return (e) => {
    const r = rootOf(byId, e), shape = (r as { shape?: { path?: unknown; area?: unknown } }).shape;
    if (shape && Array.isArray(shape.path) && shape.path.length) return { path: shape.path as number[][] };
    if (shape && Array.isArray(shape.area) && shape.area.length) return { area: shape.area as number[][] };
    const p = (r as { p?: unknown }).p;
    return Array.isArray(p) && p.length >= 3 && Number.isFinite(p[0]) && Number.isFinite(p[2]) ? [p[0] as number, p[2] as number] : null;
  };
}
/** t4-phone-new: the arrival camera's ground wedge (arrival-view.ts), when the poster frames this pose: a world with Souls opens on its tour's
 *  first view instead (arrival-shot.ts worldArrivalPose), so there every near thing still counts, but where the page opens on the world's `heart`. */
function arrivalViewWedge(pose: { target: readonly number[]; eye: readonly number[] }, heart: boolean): ViewWedge | null {
  const souls = (window as unknown as { __simWorldSouls?: unknown }).__simWorldSouls;
  if (!heart && typeof souls === 'number' && souls > 0) return null;
  return viewWedge(pose.eye, pose.target, 45, innerWidth / Math.max(1, innerHeight));
}
/** t4-phone-new: does the arrival camera see a thing (by its root: a building's furniture goes with it)? Its body: its
 *  footprint rectangle, turned with it (its declared size, a building's plan), and up to 4 m of a building's porch, steps
 *  and awnings; a shaped thing (a road, a wood) is its shape plus 4 m. With `shadow`, also the shadow it may cast into
 *  view: ARRIVAL_SHADOW_PER_M of its height every way (the sun's direction is not known before the poster's lights are
 *  set; the sun code stays out of a phone's first scripts). Unknown sizes: 40 m around it, a 20 m high shadow. */
function arrivalSeen(m: WorldModel, view: ViewWedge, keyOf: (e: Entity) => NearKey, byId: ReadonlyMap<string, Entity>, shadow: boolean): (e: Entity) => boolean {
  const memo = new Map<string, boolean>();
  return (e) => {
    const r = rootOf(byId, e); let v = memo.get(r.id);
    if (v === undefined) {
      const { reach, height, half } = viewSize(m, r);
      let key = keyOf(r);
      if (half && Array.isArray(key)) { let yaw = 0; try { yaw = m.worldPose(r).yaw; } catch { /* unturned */ } const [x, z] = key, c = Math.cos(yaw), sn = Math.sin(yaw), [a, b] = half;
        key = { area: [[-a, -b], [a, -b], [a, b], [-a, b]].map(([u, w]) => [x + u * c + w * sn, z - u * sn + w * c]) }; }
      v = keySeen(view, key, reach + (shadow ? Math.min(ARRIVAL_SHADOW_MAX_M, ARRIVAL_SHADOW_PER_M * height) : 0)); memo.set(r.id, v);
    }
    return v;
  };
}
/** The shadow reach per metre of height: a sun at 27 degrees or higher (mid-morning to mid-afternoon; a lower sun's long
 *  shadow is faint at its tip), at most 40 m. */
const ARRIVAL_SHADOW_PER_M = 2, ARRIVAL_SHADOW_MAX_M = 40;
/** How many things past the near ones the fill orders view-first too (the poster may come while the fill runs). */
const FILL_AHEAD = 400;
function viewSize(m: WorldModel, r: Entity): { reach: number; height: number; half: [number, number] | null } {
  const d = m.resolvedDef(r.def), box = (d as { size?: { box?: unknown } } | undefined)?.size?.box, shaped = !!(r as { shape?: unknown }).shape;
  if (!Array.isArray(box) || box.length !== 3 || !box.every((v) => typeof v === 'number' && Number.isFinite(v))) return { reach: shaped ? 4 : 40, height: 20, half: null };
  const pr = (r.params ?? {}) as Record<string, unknown>, n = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? Math.abs(v) : 0);
  const s = Math.max(1, n((r as { s?: unknown }).s));
  let w = box[0] as number, dd = box[2] as number, h = box[1] as number;
  if (shaped) return { reach: 4 * s, height: h * s, half: null };
  const building = !!d && d.make.kind === 'gen' && d.make.gen === 'building/1';
  if (building) {
    w = Math.max(w, n(pr.w)); dd = Math.max(dd, n(pr.d)); h = Math.max(h, n(pr.h));
    const plan = pr.plan as { floors?: { rooms?: { rect?: unknown }[] }[] } | undefined;
    if (plan?.floors?.length) h = Math.max(h, 3.5 * plan.floors.length + 4);
    for (const f of plan?.floors ?? []) for (const room of f?.rooms ?? []) { const rc = room?.rect; if (Array.isArray(rc) && rc.length === 4) { w = Math.max(w, 2 * n(rc[0]), 2 * n(rc[2])); dd = Math.max(dd, 2 * n(rc[1]), 2 * n(rc[3])); } }
  }
  // the rectangle of its declared size; a building's porch, steps and awnings, and a generated thing's parts, up to 4 m
  // beyond it (a model is drawn inside its box: 1 m)
  return { reach: d && d.make.kind === 'mesh' ? 1 : 4 * s, height: h * s * Math.max(1, n(pr.sy)), half: [0.5 * w * s * Math.max(1, n(pr.sx)), 0.5 * dd * s * Math.max(1, n(pr.sz))] as [number, number] };
}
/** An entity's mesh params: its generator's and def's defaults under its own params. */
function paramsOf(e: Entity, def: StoredDef): MeshCtx['params'] {
  const gen = def.make.kind === 'gen' ? GENERATORS[def.make.gen] : undefined;
  const defaults: Record<string, unknown> = {};
  for (const [k, f] of Object.entries({ ...(gen?.params ?? {}), ...def.params })) if ((f as { default?: unknown }).default !== undefined) defaults[k] = (f as { default?: unknown }).default;
  return { ...defaults, ...(e.params ?? {}) } as MeshCtx['params'];
}
/** A cached snapshot (the server's snapshot cache or an edge copy, lanes W1/O2) says how old it is: its `now` is moved on by that. */
function ageNow(snap: { now?: number }, r: Response) { const age = Number(r.headers.get('age')) || 0; if (age > 0 && typeof snap.now === 'number') snap.now += age * 1000; }
const _pl = new THREE.Vector3(), _pr = new THREE.Vector3(), _v3 = new THREE.Vector3();
// Entry 34 scratch: held-by-handle pose, tap catch, rose shower
const _qh = new THREE.Quaternion(), _qt = new THREE.Quaternion(), _qy = new THREE.Quaternion(), _zAxis = new THREE.Vector3(0, 0, 1), _yAxis = new THREE.Vector3(0, 1, 0), _vs = new THREE.Vector3(), _vo = new THREE.Vector3(), _vn = new THREE.Vector3(), _vr = new THREE.Vector3(), _eu = new THREE.Euler();
const easeInOut = (k: number) => { const x = Math.max(0, Math.min(1, k)); return x * x * (3 - 2 * x); };
/** A planter's seed for its plants' layout (stable per entity). */
const seedOf = (id: string) => { let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619); return h; };
const sameLook = (a: PlantLook, b: PlantLook) => Math.abs(a.g - b.g) < 1e-3 && Math.abs(a.w - b.w) < 1e-3 && Math.abs(a.m - b.m) < 1e-3;
/** A stage or a wilt change eases over 2.4 s; the soil darkening while water is poured over 0.9 s. */
const lookSeconds = (a: PlantLook, b: PlantLook) => (Math.abs(a.g - b.g) > 1e-3 || Math.abs(a.w - b.w) > 1e-3 ? 2.4 : 0.9);
/** The damp patch (role fill) of a planter spread for moisture `m`. */
function setPatch(root: THREE.Object3D, m: number) {
  root.traverse((o) => { if (o.userData.role === 'fill') { const k = Math.max(0.001, Math.min(1, m)); o.scale.set(k, 1, k); o.visible = m > 0.02; } });
}
/** Still in a scene graph (a re-created figure leaves its old holder detached). */
function attached(o: THREE.Object3D): boolean { let p: THREE.Object3D | null = o; for (let i = 0; p && i < 64; i++) { if (p.type === 'Scene') return true; p = p.parent; } return false; }
/** Lane PERF2: two grounds differ only in landforms, waters or extent (what a world diff's tile list covers), so baked
 *  tiles outside that list stay valid. A change to anything else (base, noise) re-bakes everything. */
function reachesTiles(e: Entity, tiles: Set<string>): boolean {
  const b = shapeBounds(e); if (!b) return true;
  for (const k of tiles) { const [tx, tz] = k.split(',').map(Number); if (tx * TILE_M <= b[2] && (tx + 1) * TILE_M >= b[0] && tz * TILE_M <= b[3] && (tz + 1) * TILE_M >= b[1]) return true; }
  return false;
}
/** The ground a shaped thing (a path or an area) reaches: its points' bounds and the reach past them; null without a shape. */
function shapeBounds(e: Entity): [number, number, number, number] | null {
  const sh = e.shape as { path?: [number, number][]; area?: [number, number][] } | undefined;
  const pts = sh?.area ?? sh?.path; if (!pts?.length) return null;
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
  for (const [x, z] of pts) { if (x < x0) x0 = x; if (z < z0) z0 = z; if (x > x1) x1 = x; if (z > z1) z1 = z; }
  const pad = 16;   // road and river widths, verges and scatter jitter reach past the centre line
  return [x0 - pad, z0 - pad, x1 + pad, z1 + pad];
}
function sameBase(a: Ground, b: Ground): boolean {
  const rest = (g: Ground) => landOf({ ...g, extent: undefined } as unknown as Ground);
  return rest(a) === rest(b);
}
/** A ground without what lies on its tiles: its base, its noise and its extent. */
function landOf(g: Ground): string { return JSON.stringify({ ...g, landforms: undefined, waters: undefined, _ordered: undefined }); }
function applyTilt(obj: THREE.Object3D, e: Entity) { if (Array.isArray(e.r)) { obj.rotation.x = e.r[1]; obj.rotation.z = e.r[2]; } }
/** The size of a thing that is a loaded model, by its def: the model is empty till its file is in, also one the page has (mesh.mesh.ts), and fills in while it is held. */
const modelBox = ({ make, size: { box: [w, h, d] } }: StoredDef) => (make.kind === 'mesh' ? new THREE.Box3(new THREE.Vector3(-w / 2, 0, -d / 2), new THREE.Vector3(w / 2, h, d / 2)) : null);
function disposeObject(o: THREE.Object3D) { o.traverse((c) => { const m = c as THREE.Mesh; if ((m as unknown as THREE.InstancedMesh).isInstancedMesh) (m as unknown as THREE.InstancedMesh).dispose(); }); }
const num = (v: unknown, d: number) => (typeof v === 'number' ? v : d);
const frac = (n: number) => { const x = Math.sin(n) * 43758.5453; return x - Math.floor(x); };
function hashSeed(s: string) { let h = 0; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return (h >>> 0) % 100000; }
/** Still water in an outline, and along a line `w` wide (m), at level 0. */
function flatWater(area: readonly [number, number][]): THREE.BufferGeometry { return new THREE.ShapeGeometry(new THREE.Shape(area.map(([x, z]) => new THREE.Vector2(x, z)))).rotateX(Math.PI / 2); }
function ribbon(line: readonly [number, number][], w: number): THREE.BufferGeometry {
  const pos: number[] = [], idx: number[] = [];
  line.forEach(([x, z], i) => {
    const [ax, az] = line[Math.max(0, i - 1)], [bx, bz] = line[Math.min(line.length - 1, i + 1)], l = Math.hypot(bx - ax, bz - az) || 1, nx = (az - bz) / l * w / 2, nz = (bx - ax) / l * w / 2, k = i * 2;
    pos.push(x + nx, 0, z + nz, x - nx, 0, z - nz); if (i) idx.push(k - 2, k, k - 1, k - 1, k, k + 1);
  });
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(idx); g.computeVertexNormals(); return g;
}
function waterLevel(g: Ground, x: number, z: number): number | null {
  let level: number | null = null;
  let globalLevel: number | null = null, globalRead = false;
  // Every path branch asks the same whole-ground question. Keep its ordered overwrite (including the sea
  // fallback), but answer only once per call; a null answer is cached too. Ground edits are seen on the next call.
  for (const w of g.waters) if (w.area && pointInPoly(x, z, w.area)) level = w.level; else if (w.path && w.w) {
    if (!globalRead) { globalLevel = waterLevelAt(g, x, z); globalRead = true; }
    if (globalLevel !== null) level = globalLevel;
  }
  return level ?? g.seaLevel ?? null;
}
// indexed reads, not array destructuring: the same arithmetic as @souls/ground's pointInPoly (L3e)
function pointInPoly(px: number, pz: number, poly: [number, number][]) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const a = poly[i], b = poly[j], zi = a[1], zj = b[1];
    if ((zi > pz) !== (zj > pz)) { const xi = a[0]; if (px < ((b[0] - xi) * (pz - zi)) / (zj - zi) + xi) inside = !inside; }
  }
  return inside;
}
/** PERF-EVENTLOOP: the drawn records, adopted on set and released on replace, delete or clear (WorldEntityLayer.adopt/release). */
class DrawnMap extends Map<string, Drawn> {
  private readonly layer: { adopt(id: string, d: Drawn): void; release(id: string, d: Drawn): void };
  constructor(layer: { adopt(id: string, d: Drawn): void; release(id: string, d: Drawn): void }) { super(); this.layer = layer; }
  override set(id: string, d: Drawn): this { const prev = super.get(id); if (prev === d) return this; if (prev) this.layer.release(id, prev); super.set(id, d); this.layer.adopt(id, d); return this; }
  override delete(id: string): boolean { const prev = super.get(id); if (prev) this.layer.release(id, prev); return super.delete(id); }
  override clear(): void { for (const [id, d] of this) this.layer.release(id, d); super.clear(); }
}
export type { Def };
export { TILE_N, waterLevel };
