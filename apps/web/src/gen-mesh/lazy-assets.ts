// VOCAB-MECH: lazy GLB fetch for worlds with many imported types. Measured (tools/god-skill/scripts/vocab-payload.mjs):
// one of every core point def = 187 GLBs, 87 MB; before this, a viewer downloaded all of it before the world was
// usable. Now:
//   - the snapshot plans an EAGER set: the GLBs of things nearest the arrival (the world's centre), up to ~24 MB; the
//     loading bar expects only those;
//   - after arrival, GLBs load two asset SHAs at a time through attachment: what looks largest from the camera first, what
//     is out of view later (loadRank, #10212); after a short delay, small far ones join the same queue so the complete
//     world fills in; the files that come next are downloaded meanwhile (AHEAD, #10877);
//   - `?shot` pages (god `look`, thumbnails) and `?assets=eager` load everything at once, as before.
//   - what a creator placed since the world began comes just after that snapshot: planLate plans what the first view shows
//     of it, and the card waits for it a little longer (#10759);
// Content-addressed URLs stay immutable (/assets/<sha>.glb): each GLB is fetched once per browser, whenever it is.
import * as THREE from 'three';
import type { Entity, StoredDef } from '@souls/world-compiler';
import { meshLodAsset, type LodMake } from './mesh-lod.ts';
import { browserQuality, progressiveNearM } from '../drawing/quality-tier.ts';
import { whenMarked } from '../start/arrival-marks.ts';
import { slowLine, turnRank } from '../start/slow-line.ts';

const qs = new URLSearchParams(typeof location !== 'undefined' ? location.search : '');
export const LAZY = !qs.has('shot') && qs.get('assets') !== 'eager';
// P1 phones: a phone (quality tier) holds the arrival card for at most ~0.2 MB of the nearest GLBs and 3 s; the rest fills
// in after the card. On a Slow 4G link (~180 KB/s) 24 MB / 30 s kept a phone on the card for the full 30 s. t4-phone-new:
// each 0.2 MB a phone's poster waits for is ~1 s on Slow 4G (wire4g ~200 KB/s, after the page's own scripts). With 1 MB,
// Mars College 2026 gated chiba (766 KB), which never arrived inside the gate, and every poster waited the full 3 s;
// 0.5 MB (no chiba) 5.8 s, 0.2 MB 4.95 s with the same poster as 1 MB (pinned-clock diff). ?eagerMB still wins.
const PHONE = browserQuality().tier === 'phone';
export const EAGER_BYTES = Math.max(0.1, Number(qs.get('eagerMB') ?? (PHONE ? 0.2 : 24))) * 1e6;
export const NEAR_M = 120;
const BACKGROUND_DELAY_MS = 6000, BACKGROUND_PARALLEL = 2;
const QUEUED = qs.get('loadqueue') !== '0'; // same-bundle A/B against the legacy near-camera burst

/** #10212: what loads next, the lowest first. By distance alone a pebble at 10 m came before a tower at 40 m, and whoever turned round saw
 *  large things come from nothing. So it goes by size on the screen; out of view by a quarter of it, for one turn brings it in; and
 *  what replaces a lighter version that stands there already by a tenth: something in every place comes before finer things. */
const OUT_OF_VIEW = 0.25, STANDS = 0.1;
export function loadRank(size: number, distance: number, seen: boolean, stands: boolean): number { return -size / Math.max(distance, size / 2, 1) * (seen ? 1 : OUT_OF_VIEW) * (stands ? STANDS : 1); }
/** Is any of a ball in view? `p`: its middle as the camera sees it. */
const inView = (p: THREE.Vector3, r: number, lens: readonly number[]) => r - p.z > 0 && Math.abs(p.x) * lens[0] + p.z <= r * Math.hypot(1, lens[0]) && Math.abs(p.y) * lens[5] + p.z <= r * Math.hypot(1, lens[5]);
/** This much of its distance in size, 50 of a screen's 1080 lines, and a thing doesn't wait for the background however far off it is. */
const LARGE = 50 / 1304;
/** A near thing with a lighter version stands in that one until its own is there. Not on phones: a second file on a thin line. */
export const LIGHT_FIRST = LAZY && !PHONE && qs.get('loadorder') !== 'near';
/** `?loadorder=near`: by distance, as before (comparison only). */
const BY_SIZE = qs.get('loadorder') !== 'near';

/** #10877: the two places are for unpacking and adding; the small files among the next ones in the same order are downloaded meanwhile, unopened. For a small
 *  file waits for nearly nothing but the server's answer: 90 models of a camp (5 kB the middle one) took 0.2 s each and 9.5 s in all, 0.18 of each that answer.
 *  A larger one waits for its place without its bytes: it would share the line with what is in view, and that stood later (a world of 60 MB: the
 *  third model after 8 to 11 s instead of 2 to 3). Nothing before the arrival card is gone: the line belongs to the opening. A phone's thin line stays
 *  with the two. `?loadahead=0`: none (comparison). */
const AHEAD = PHONE ? 0 : Math.max(0, Number(qs.get('loadahead') ?? 6)), SMALL_BYTES = 128e3;
/** Downloads a file that has to wait for its place, and says how large it is as soon as it knows. The undo lets go of it (nothing, once its load has taken
 *  it); null when there is nothing to download. */
export type FetchEarly = (sha: string, size: (bytes: number) => void) => (() => void) | null;
export const early: { fetch: FetchEarly | null } = { fetch: null };   // gltf-assets.ts says how

type LoadPriority = readonly [tier: number, rank: number];
type QueuedLoad = { start: () => unknown | Promise<unknown>; priority: () => LoadPriority | null };
/** One slot per asset SHA, held until every waiting copy has finished attaching (or failed). Priorities are read when
 * a slot becomes free, so walking/orbiting changes the next choice rather than freezing the original order. */
export class DeferredLoadQueue {
  private pending = new Map<string, Set<QueuedLoad>>();
  private active = new Map<string, object>();
  private scheduled = false;
  private parallel: number;
  /** Files downloaded before their place is free, each with its undo; and how large files are, as far as anybody has said. */
  private ahead = new Map<string, () => void>();
  private sizes = new Map<string, number>();
  private files: number; private fetch: FetchEarly;
  constructor(parallel = BACKGROUND_PARALLEL, files = 0, fetch: FetchEarly = () => null) { this.parallel = parallel; this.files = files; this.fetch = fetch; }
  add(sha: string, load: QueuedLoad): () => void {
    let copies = this.pending.get(sha); if (!copies) this.pending.set(sha, (copies = new Set()));
    copies.add(load);
    return () => { const list = this.pending.get(sha); list?.delete(load); if (!list?.size) { this.pending.delete(sha); this.drop(sha); } };
  }
  stats() { return { pending: this.pending.size, active: this.active.size }; }
  /** A viewer remount abandons its old jobs even if a terminated decode worker never settles its promise. */
  reset(sizes: Record<string, number> = {}) { this.pending.clear(); this.active.clear(); for (const sha of [...this.ahead.keys()]) this.drop(sha); for (const sha in sizes) this.sizes.set(sha, sizes[sha]); }
  /** What is downloaded, or under way, before its place is free. */
  held() { let bytes = 0; for (const sha of this.ahead.keys()) bytes += this.sizes.get(sha) ?? 0; return { files: this.ahead.size, bytes }; }
  private drop(sha: string) { const undo = this.ahead.get(sha); this.ahead.delete(sha); undo?.(); }
  /** What waits and may load now, the first first. */
  private next(): string[] {
    const list: [sha: string, rank: LoadPriority][] = [];
    for (const [sha, copies] of this.pending) {
      if (this.active.has(sha)) continue;
      let rank: LoadPriority | null = null;
      for (const load of copies) { const p = load.priority(); if (p && (!rank || p[0] < rank[0] || p[0] === rank[0] && p[1] < rank[1])) rank = p; }
      if (rank) list.push([sha, rank]);
    }
    return list.sort(([, a], [, b]) => a[0] - b[0] || a[1] - b[1]).map(([sha]) => sha);
  }
  /** Downloads what comes next. `next`: what waits after the places are given out. A file goes again only when it is far from its turn (the camera has
   *  moved on), not when two neighbours change places. */
  lookAhead(next?: string[]) {
    if (!this.files) return;
    next ??= this.next();
    const soon = new Set(next.slice(0, 2 * this.files));
    for (const sha of [...this.ahead.keys()]) if (!soon.has(sha)) this.drop(sha);
    for (const sha of next.slice(0, this.files)) {
      if (this.ahead.size >= this.files) return;
      if (this.ahead.has(sha) || (this.sizes.get(sha) ?? 0) > SMALL_BYTES) continue;
      const undo = this.fetch(sha, (bytes) => { this.sizes.set(sha, Math.max(bytes, this.sizes.get(sha) ?? 0)); if (bytes > SMALL_BYTES) this.drop(sha); });   // nobody had said how large
      if (undo) this.ahead.set(sha, undo);
    }
  }
  pump() {
    if (this.scheduled) return;
    this.scheduled = true;
    // Collect this frame's hooks before ranking: traversal order is not distance order.
    queueMicrotask(() => {
      this.scheduled = false;
      if (this.active.size >= this.parallel) return;
      const next = this.next();
      while (this.active.size < this.parallel && next.length) {
        const sha = next.shift()!, copies = this.pending.get(sha)!, token = {}; this.pending.delete(sha); this.active.set(sha, token);
        const undo = this.ahead.get(sha); this.ahead.delete(sha);   // its load takes what is downloaded
        void Promise.allSettled([...copies].map((load) => Promise.resolve().then(load.start))).then(() => {
          undo?.();   // or did not (the thing went away meanwhile)
          // An abandoned generation may finish after a new job for the same SHA has already claimed this slot.
          if (this.active.get(sha) !== token) return;
          this.active.delete(sha); this.pump();
        });
      }
      this.lookAhead(next);
    });
  }
}
const loadQueue = new DeferredLoadQueue(BACKGROUND_PARALLEL, AHEAD, (sha, size) => cardGone && early.fetch?.(sha, size) || null);
let backgroundReady = false;
const inFlight = new Set<Promise<unknown>>();

let eager: Set<string> | null = null;            // null: no plan, everything is eager
const waiting = new Map<string, { start: () => void; at: THREE.Vector3 }[]>();
const started = new Set<string>();
/** On a slow line files wait for one another (slow-line.ts), those of the plan too, and the plan was made for where the page opened. Once the card is gone the
 *  next is what looks largest from where the camera is by then (loadRank). One whose thing isn't built yet comes after those. */
const places = new Map<string, { thing: THREE.Object3D; size: number; stands: () => boolean }[]>();
let looking: THREE.Camera | null = null;
/** Where the page draws from, every frame. */
export const lookedFrom = (from: THREE.Camera) => { looking = from; };
/** This thing waits for its file: until assetShown, or until it is taken away. */
export function waitsFor(sha: string, thing: THREE.Object3D, size: number, stands: () => boolean = () => false) {
  const all = places.get(sha) ?? [], one = { thing, size, stands }; all.push(one); places.set(sha, all);
  const gone = () => { thing.removeEventListener('removed', gone); const i = all.indexOf(one); if (i >= 0) all.splice(i, 1); if (!all.length && places.get(sha) === all) places.delete(sha); }; thing.addEventListener('removed', gone);
}
const _at = new THREE.Vector3(), _seen = new THREE.Vector3();
turnRank.of = (file) => {
  if (!cardGone || !looking) return 0;
  let rank = 0; const from = looking.position;
  for (const { thing, size, stands } of places.get(/[0-9a-f]{64}/.exec(file)?.[0] ?? '') ?? []) {
    thing.getWorldPosition(_at); rank = Math.min(rank, loadRank(size, _at.distanceTo(from), inView(_seen.copy(_at).applyMatrix4(looking.matrixWorldInverse), size / 2, looking.projectionMatrix.elements), stands()));
  }
  return rank;
};
/** Files some thing stands with: another thing's wait for one of these is over at once. */
const stands = new Set<string>();
const camera = new THREE.Vector3(0, 30, 60);
let background: ReturnType<typeof setTimeout> | null = null, running = 0;

// only the GLB the mesh half loads (make.asset): a mesh def also names its server-side `footprint` sha, which the viewer
// never fetches; counting it held the arrival card for nothing and put phantom MB on the loading bar (lane PERF)
// Z2: a def with a distant version (make.lod1) counts the one GLB the renderer will draw at that distance (mesh-lod.ts)
const shasOf = (d: StoredDef | undefined, distance = 0, scale = 1) => { const a = d && d.make.kind === 'mesh' ? meshLodAsset(d.make as LodMake, d.size.box, distance, scale) : null; return typeof a === 'string' && /^[0-9a-f]{64}$/.test(a) ? [a] : []; };

/** Choose the eager GLBs for a snapshot: nearest-first to `centre` until EAGER_BYTES. Returns the loading bar's sizes. */
export function planEager(snap: { entities: Entity[]; assetBytes?: Record<string, number> }, defOf: (ref: string) => StoredDef | undefined, posOf: (e: Entity) => [number, number] | null, centre: [number, number] = [0, 0], eye?: [number, number], seen?: (e: Entity) => boolean): Record<string, number> {
  // Called once by a new entity layer, before its holders are built. Old loader/worker promises do not own its slots.
  loadQueue.reset(snap.assetBytes); waiting.clear(); places.clear(); inFlight.clear(); started.clear(); stands.clear(); backgroundReady = false; lateLeft.clear(); latePlaces.clear(); lateUntil = Infinity; plannedBytes = 0;
  if (background) { clearTimeout(background); background = null; }
  // lane PERF: with the arrival eye known, rank by how big a thing looks from it: distance from the eye over the thing's
  // size, for things in front (a 60° half-cone towards the centre); things behind the camera come last. Measured on
  // littlemartians-two at 60 Mbit/s: nearest-the-centre left the foreground bare, nearest-the-eye the plaza's towers.
  const fx = centre[0] - (eye?.[0] ?? 0), fz = centre[1] - (eye?.[1] ?? 0), fl = Math.hypot(fx, fz) || 1;
  const score = (x: number, z: number) => {
    if (!eye) return Math.hypot(x - centre[0], z - centre[1]);
    const dx = x - eye[0], dz = z - eye[1], d = Math.hypot(dx, dz);
    return d < 15 || (dx * fx + dz * fz) / (d * fl) > 0.5 ? d : d + 1000;
  };
  const sizes = snap.assetBytes ?? {};
  // the alternate GLB of a two-model def is in the bar only when it is the one drawn from here
  const lodOnly = new Set(snap.entities.flatMap((e) => { const m = defOf(e.def)?.make as LodMake & { kind?: string } | undefined; return m?.kind === 'mesh' && m.lod1 ? [m.asset, m.lod1] : []; }));
  // t4-phone: only mesh defs carry GLBs, so nothing else is posed (a world pose walks the parent chain and slots; on Eden
  // 2026 posing all ~4,900 things twice was ~0.3 s of a 4x phone's arrival)
  const from = eye ?? centre, shaFor = (e: Entity, p: [number, number] | null | undefined = undefined) => { const d = defOf(e.def); if (!d || d.make.kind !== 'mesh') return []; if (p === undefined) p = posOf(e); return shasOf(d, p ? Math.hypot(p[0] - from[0], p[1] - from[1]) : Infinity, e.s ?? 1); };
  if (!LAZY) { eager = null; const used = new Set(snap.entities.flatMap((e) => shaFor(e))); return Object.fromEntries(Object.entries(sizes).filter(([sha]) => used.has(sha) || !lodOnly.has(sha))); }
  // P1 phones: the first build draws only what is within `near` of the eye or centre before the card (WorldEntityLayer),
  // so the eager set (whose things the card waits to see drawn) stays inside that radius too
  const near = progressiveNearM(), ndist = new Map<string, number>();
  const dist = new Map<string, number>(), rank = new Map<string, number>();
  for (const e of snap.entities) {
    const def = defOf(e.def); if (!def || def.make.kind !== 'mesh') continue;
    if (seen && !seen(e)) continue;   // t4-phone-new: out of the arrival camera's view (WorldEntityLayer, arrival-view.ts)
    const p = posOf(e), shas = shaFor(e, p); if (!shas.length) continue;
    const d = p ? score(p[0], p[1]) : 1e9, size = Math.max(1, ...((def?.size?.box as number[] | undefined) ?? [1]).map((v) => v * (e.s ?? 1)));
    const nd = p ? Math.min(Math.hypot(p[0] - centre[0], p[1] - centre[1]), eye ? Math.hypot(p[0] - eye[0], p[1] - eye[1]) : Infinity) : 0;
    for (const sha of shas) { ndist.set(sha, Math.min(ndist.get(sha) ?? Infinity, nd)); dist.set(sha, Math.min(dist.get(sha) ?? Infinity, d)); rank.set(sha, Math.min(rank.get(sha) ?? Infinity, eye ? d / size : d)); }
  }
  const order = [...rank.keys()].sort((a, b) => rank.get(a)! - rank.get(b)!);
  // a desktop always takes its first model; on a phone a model bigger than the budget left never holds the gate (t4-phone-new)
  const pick = new Set<string>(); let bytes = 0;
  for (const sha of order) { const n = sizes[sha] ?? 0; if (near !== null && ndist.get(sha)! > near) continue; if ((pick.size || PHONE) && (bytes + n > EAGER_BYTES || dist.get(sha)! > NEAR_M * 2)) continue; pick.add(sha); bytes += n; }
  eager = pick; plannedBytes = bytes; plannedEye = eye ?? centre;
  // lane PERF: the arrival card waits for these (or GATE_MS), so a new world opens with what is in front of you drawn
  eagerLeft.clear(); for (const sha of pick) eagerLeft.add(sha);
  gateUntil = performance.now() + GATE_MS; setTimeout(notifyGate, GATE_MS + 50); notifyGate();
  scheduleBackground();
  return Object.fromEntries(Object.entries(sizes).filter(([sha]) => pick.has(sha)));
}
/** The arrival gate (lane PERF): true while the eager GLBs (nearest the arrival) are not yet drawn, for at most GATE_MS.
 *  ViewerFrame keeps the arrival card (and its byte bar) up meanwhile. Old worlds never plan, so it is always false. */
const GATE_MS = PHONE ? 3_000 : 30_000;
/** On a slow line, from when everything else is ready: the largest in view stand by then, and the rest come in the same order without the card. */
const SLOW_GATE_MS = 8_000;
const eagerLeft = new Set<string>(); let gateUntil = 0;
/** #10759: the same for what was placed since the world began, at most LATE_MS after everything else is ready (`ready`; under 2 s with
 *  the frame that takes the card away). How large their files are nobody has said: each counts as UNKNOWN_BYTES of the plan. */
const LATE_MS = 1_900, UNKNOWN_BYTES = 1e6, LATE_PX = 50 / 1080;
const lateLeft = new Set<string>(), latePlaces = new Set<string>(); let lateUntil = Infinity, plannedBytes = 0, cardGone = false;
void whenMarked('card-done').then(() => { cardGone = true; loadQueue.lookAhead(); });
const gateListeners = new Set<() => void>();
function notifyGate() { for (const f of gateListeners) f(); }
export const arrivalGate = {
  pending: (): boolean => LAZY && eagerLeft.size > 0 && performance.now() < gateUntil || arrivalGate.late(),
  /** Whether it waits for what was placed since the world began (planLate). */
  late: (): boolean => LAZY && lateLeft.size > 0 && performance.now() < Math.min(gateUntil, lateUntil),
  /** But for these files the card would go now (ViewerFrame). */
  ready() { if (lateUntil !== Infinity) return; if (slowLine()) { gateUntil = Math.min(gateUntil, performance.now() + SLOW_GATE_MS); setTimeout(notifyGate, SLOW_GATE_MS + 50); } lateUntil = performance.now() + LATE_MS; setTimeout(notifyGate, LATE_MS + 50); },
  subscribe(fn: () => void) { gateListeners.add(fn); return () => { gateListeners.delete(fn); }; },
  left: () => [...eagerLeft, ...lateLeft],
};
if (typeof window !== 'undefined') (window as unknown as { __arrivalGate?: unknown }).__arrivalGate = arrivalGate;   // probes
/** A model is in the scene (or its placeholder, when it failed), or its thing went before it came (`there` false): it no longer holds the arrival card. */
export function assetShown(sha: string, there = true) { places.delete(sha); if (there) stands.add(sha); const planned = eagerLeft.delete(sha), late = lateLeft.delete(sha); if (planned && !eagerLeft.size || late && !lateLeft.size) notifyGate(); }   // each for itself: the time of the later ones may be up
/** Whether the card still covers the world (never longer than it may wait at all, for a page that has none). */
export const covered = () => LAZY && !cardGone && performance.now() < gateUntil;
/** Whether it may wait for more (planLate). */
export const lateModels = () => covered() && !PHONE && !!eager && performance.now() < lateUntil;
/** #10759: things a creator placed since the world began are not in the snapshot planEager plans from; they come with the
 *  stream just after it. So a camp made of nothing else opened as bare ground. Called with them before they are drawn: the
 *  models the first view shows (over 50 of 1080 lines tall, the largest first) join the eager set, as far as its bytes go,
 *  and the card waits for them too, LATE_MS at most. After the card, and on a phone (its poster is drawn before they come),
 *  nothing changes. `things`: where each stands, metres. */
export function planLate(things: readonly { def: StoredDef; at: readonly [number, number, number]; scale: number }[], eye: readonly number[], target: readonly number[], aspect: number) {
  const plan = eager; if (!plan || !lateModels()) return;
  const cam = new THREE.PerspectiveCamera(45, aspect, 0.1, 1e4), ball = new THREE.Sphere(); cam.position.set(eye[0], eye[1], eye[2]); cam.lookAt(target[0], target[1], target[2]); cam.updateMatrixWorld();
  const view = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse)), looks = new Map<string, number>();
  for (const { def, at, scale } of things) {
    const [w, h, d] = def.size.box.map((v) => v * scale), far = Math.max(1, Math.hypot(at[0] - eye[0], at[1] + h / 2 - eye[1], at[2] - eye[2])), tall = Math.max(w, h, d) / (2 * far * Math.tan(Math.PI / 8));
    ball.center.set(at[0], at[1] + h / 2, at[2]); ball.radius = Math.hypot(w, h, d) / 2;
    if (tall < LATE_PX || !view.intersectsSphere(ball)) continue;
    for (const sha of shasOf(def, Math.hypot(at[0] - eye[0], at[2] - eye[2]), scale)) looks.set(sha, Math.max(looks.get(sha) ?? 0, tall));
  }
  for (const [sha] of [...looks].sort((a, b) => b[1] - a[1])) {
    if (plannedBytes + UNKNOWN_BYTES > EAGER_BYTES) break;
    const held = [...waiting.get(sha) ?? []];
    if (plan.has(sha) || stands.has(sha) && !held.length) continue;
    plan.add(sha); lateLeft.add(sha); latePlaces.add(sha); plannedBytes += UNKNOWN_BYTES;
    // a thing drawn before this has put its load off until the card is gone, and the card would wait for it: now, then
    for (const w of held) void w.start();
  }
  notifyGate();
}
/** Things were taken away behind the card (a page that opens begins with an older state of the world, then takes in what has changed since).
 *  Of planLate's models, those that nothing in the world needs any more give their places back, and the card does not wait for them. */
export function dropLate(defs: () => Iterable<StoredDef | undefined>) {
  if (!latePlaces.size || !covered()) return;
  const needed = new Set<string | undefined>(); for (const d of defs()) if (d?.make.kind === 'mesh') { needed.add(d.make.asset); needed.add((d.make as LodMake).lod1); }
  for (const sha of [...latePlaces]) if (!needed.has(sha)) { latePlaces.delete(sha); lateLeft.delete(sha); eager?.delete(sha); stands.delete(sha); plannedBytes -= UNKNOWN_BYTES; }
  notifyGate();
}
export const isEager = (sha: string) => !LAZY || !eager || eager.has(sha) || started.has(sha);
let plannedEye: [number, number] | null = null;
/** t4-phone-new: where the eager plan measured distances from (the arrival eye), or null without a plan. A two-model def
 *  (make.lod1) starts the model the plan chose from there at once (mesh.mesh.ts): it used to wait for the first drawn frame,
 *  which a phone's early poster only draws after the gate, so its eager GLB held the poster for the whole GATE_MS. */
export const plannedArrivalEye = (): [number, number] | null => (LAZY && eager ? plannedEye : null);
/** The planned eager GLBs, nearest the arrival first (empty without a plan: then every load starts as its thing draws). */
export const eagerShas = (): string[] => (LAZY && eager ? [...eager] : []);

/** Defer one thing's GLB load: returns an invisible hook to add to the thing's group. `start` runs once when the queue
 * reaches it (loadRank), and its promise holds the slot through attachment. `owner` cancels on removal. `size`: the thing's largest
 * side, metres; `stands`: another version of it stands there, or is to come first. */
export function deferLoad(sha: string, start: () => unknown | Promise<unknown>, makeHook: (fn: (cam: THREE.Camera) => void) => THREE.Object3D, owner?: THREE.Object3D, size = 1, stands?: () => boolean): THREE.Object3D {
  let done = false;
  const at = new THREE.Vector3(), projected = new THREE.Vector3();
  let sampled = false, near = false, visible = false, distance = Infinity;
  // once started the hook has done its job: leave the scene (lane PERF: one no-op draw fewer per thing, every frame)
  const go = () => {
    if (done) return;
    done = true; started.add(sha);
    const work = Promise.resolve().then(start); inFlight.add(work);
    void work.then(() => inFlight.delete(work), () => inFlight.delete(work));
    queueMicrotask(() => hook.removeFromParent());
    return work;
  };
  const entry = { start: go, at };
  const list = waiting.get(sha) ?? []; list.push(entry); waiting.set(sha, list);
  const cancel = QUEUED ? loadQueue.add(sha, { start: go, priority: () => {
    if (done || arrivalGate.pending()) return null;
    if (!sampled) {
      // Hidden interiors never draw their hooks. They still join the background corpus, using their current anchor.
      if (!backgroundReady) return null;
      if (owner) owner.getWorldPosition(at);
      return [2, owner ? at.distanceTo(camera) : Infinity];
    }
    if (BY_SIZE) { // an empty place in the picture comes before anything behind one's back, however large that is
      if (!near && !backgroundReady) return null;
      const there = !!stands?.(); return [visible && !there && size > LARGE * distance ? 0 : 1, loadRank(size, distance, visible, there)];
    }
    return near ? [visible ? 0 : 1, distance] : backgroundReady ? [2, distance] : null;
  } }) : null;
  const hook = makeHook((cam) => {
    if (done) return;
    hook.getWorldPosition(at); camera.copy(cam.position);
    // while the arrival card waits on the eager set, the rest waits too: the eager GLBs get the whole link (lane PERF)
    if (QUEUED) {
      sampled = true; distance = at.distanceTo(cam.position); near = distance < NEAR_M || BY_SIZE && size > LARGE * distance;
      if (BY_SIZE) visible = inView(projected.copy(at).applyMatrix4(cam.matrixWorldInverse), size / 2, cam.projectionMatrix.elements);
      else { projected.copy(at).project(cam); visible = projected.z >= -1 && projected.z <= 1 && Math.abs(projected.x) <= 1 && Math.abs(projected.y) <= 1; }
      loadQueue.pump();
    } else if (started.has(sha) || (at.distanceTo(cam.position) < NEAR_M && !arrivalGate.pending())) void go();
  });
  const remove = () => {
    done = true; cancel?.();
    const l = waiting.get(sha); if (l) { const i = l.indexOf(entry); if (i >= 0) l.splice(i, 1); if (!l.length) waiting.delete(sha); }
    hook.removeEventListener('removed', remove); owner?.removeEventListener('removed', remove);
  };
  hook.addEventListener('removed', remove); owner?.addEventListener('removed', remove);
  return hook;
}

/** After the eager set, fetch the rest a few at a time, nearest to the camera first. */
function scheduleBackground() {
  if (QUEUED && backgroundReady) { loadQueue.pump(); return; }
  if (background) clearTimeout(background);
  background = setTimeout(function tick() {
    background = null;
    if (arrivalGate.pending()) { background = setTimeout(tick, 500); return; }
    if (QUEUED) { backgroundReady = true; loadQueue.pump(); return; }
    while (running < BACKGROUND_PARALLEL && waiting.size) {
      let best: string | null = null, bd = Infinity;
      for (const [sha, list] of waiting) for (const w of list) { const d = w.at.lengthSq() ? w.at.distanceTo(camera) : 1e9; if (d < bd) { bd = d; best = sha; } }
      if (!best) break;
      const list = waiting.get(best)!; waiting.delete(best); running++;
      for (const w of list) w.start();
      setTimeout(() => { running--; }, 1500);   // the loadAsset promise is per sha; pace by time, not by completion
    }
    if (waiting.size) background = setTimeout(tick, 1500);
  }, BACKGROUND_DELAY_MS);
}
/** New things after arrival (a god's edit) follow the same rule; a deferred thing re-arms the background loader. */
export function noteDeferred() { if (LAZY && !background) scheduleBackground(); }

/** Probe settling must include the complete deferred corpus, not a temporary plateau in triangle count. */
if (typeof window !== 'undefined') (window as unknown as { __soulsLoadQueueStats?: unknown }).__soulsLoadQueueStats = () => ({ enabled: QUEUED, pending: waiting.size, activeCopies: inFlight.size, active: loadQueue.stats().active, ahead: loadQueue.held() });
