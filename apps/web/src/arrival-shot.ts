// P7f/P7g, #11376: the one picture a world opens on, the same for the phone's early poster (early-render.ts), LiveWorld's
// first frames and Broadcast's opening, so nothing jumps between them. It is a view from above of the world's heart, where
// the most is built (camera/heart.ts); a world where nothing stands keeps the framing of what there is (entity-arrival.ts).
// It is a pose as it is seen: no other lift toward the horizon is added (`asShown` in WorldBroadcast).
// A phone opens as before (quality-tier.ts `opensOnHeart`), and so does a page where the overview's own part comes too late (`travels`): a world with
// Souls on its tour's first view, any other on the framing of what was built. The near ring stays round that framing then: round the view's own
// target it left a far shore bare.
import { entityArrivalPose } from './entity-arrival.ts';
import type { FirstTour } from './camera/broadcast-opening.ts';
import { liftHorizon } from './broadcast-horizon.ts';
import { opensOnHeart } from './quality-tier.ts';
import { entryWorldSouls, godTourViews } from './world-env.ts';
import type { Heart, HeartIn, HeartView, Stand, standsOf, Vec3 } from './camera/heart.ts';
import { heartPiece } from './camera/heart-load.ts';
import type { Spot } from './camera/souls-at.ts';

type Model = Parameters<typeof standsOf>[0] & { editSeq?: number; terrain?: { peek(x: number, z: number): number } };
type ArrivalLayer = { viewBounds(): readonly [number, number, number, number]; arrivalBox?(): readonly [number, number, number, number]; entityCount: number; groundAt: (x: number, z: number) => number | null; groundPeek?: (x: number, z: number) => number | null; arrivalAt(): [number, number] | null;
  /** Where the world's Souls are, by its records (camera/souls-at.ts): of two settlements it opens on one where somebody is. */ souls?: (() => readonly Spot[]) | null };
export type WorldArrival = { target: Vec3; eye: Vec3; fov: number;
  /** What Broadcast opens on (WorldBroadcast.opening): this view, or on a phone the tour's. */
  opening: HeartView | FirstTour | null };

/** What stands in a world and where its heart is: for the page's opening, which asks a few times as it is built. */
let last: { model: object; key: string; stands: Stand[]; heart: Heart | null; view?: { aspect: string; is: HeartView | null } } | null = null;
function standing(layer: ArrivalLayer): NonNullable<typeof last> | null {
  const m = (layer as unknown as { model?: (Model & object) | null }).model, piece = heartPiece(); if (!m || !piece) return null;
  const key = `${m.editSeq ?? ''}:${m.entities.size}`; if (last?.model === m && last.key === key) return last;
  const stands = piece.standsOf(m); return last = { model: m, key, stands, heart: piece.heartOf(stands, layer.arrivalAt(), livesAt(layer)) };
}
/** Asked once a page: the view does not go over to another settlement with somebody who walks there while the page is built. */
const lives = new WeakMap<object, readonly Spot[]>();
function livesAt(layer: ArrivalLayer): readonly Spot[] {
  let l = lives.get(layer); if (!l) { try { l = layer.souls?.() ?? []; } catch (e) { console.warn('who is where', e); l = []; } lives.set(layer, l); }
  return l;
}
/** What a view of this world is chosen by. */
function seenIn(layer: ArrivalLayer, stands: Stand[], m: Model, piece: NonNullable<ReturnType<typeof heartPiece>>, souls: readonly Spot[], aspect: number): HeartIn {
  // PERF-ARRIVAL (#1481): groundPeek is groundAt's height without baking a tile of terrain for each far point
  const ground = layer.groundPeek ?? layer.groundAt;
  return { stands, arrival: layer.arrivalAt(), souls, woods: piece.woodsOf(m), ranges: piece.rangesOf(m), ground, water: (x, z) => { const y = ground(x, z), bed = m.terrain?.peek(x, z); return y !== null && bed !== undefined && y > bed + .02; }, aspect };
}
function heart(layer: ArrivalLayer, aspect: number): HeartView | null {
  const w = standing(layer), m = w?.model as Model | undefined, shape = aspect.toFixed(2), piece = heartPiece(); if (!w || !m || !piece) return null;
  if (w.view?.aspect === shape) return w.view.is;
  const at = performance.now();
  let view: HeartView | null = null;
  try { view = piece.heartView(seenIn(layer, w.stands, m, piece, livesAt(layer), aspect)); } catch (e) { console.warn('the opening view', e); }
  Object.assign(probe(), { ms: performance.now() - at, view });
  w.view = { aspect: shape, is: view }; return view;
}
const probe = (): object => (globalThis as unknown as { __soulsOpening?: object }).__soulsOpening ??= {};

const asked = new WeakMap<object, boolean>();
/** #11377: whether a page opens on the heart of its world. Asked first when the world is there and nothing is built yet, and that answer stands
 *  for the page. Not where the overview's own part has not come by then (camera/heart-load.ts): the page opens as it did before there was
 *  an overview, and waits for nothing. It does not depend on who is awake or where, which a page often can't know so early: the camera
 *  travels to somebody near, and to the others it cuts (camera/first-move.ts). */
export function travels(layer: ArrivalLayer): boolean {
  if (!opensOnHeart()) return false;
  const had = asked.get(layer); if (had !== undefined) return had;
  if (!(layer as { model?: unknown }).model) return false;
  const is = !!heartPiece(); Object.assign(probe(), { travels: is }); // probes
  asked.set(layer, is); return is;
}
/** The framing of all that is built (entity-arrival.ts). */
const framed = (layer: ArrivalLayer, aspect: number) => entityArrivalPose(layer.arrivalBox?.() ?? layer.viewBounds(), layer.entityCount, layer.groundAt, 45, aspect, 1, layer.arrivalAt());

/** Whether an address leads to a Soul, a moment or a place: such a page opens as it always did, on the framing of all there
 *  is, until the camera is where the link leads. */
export const leadsElsewhere = (search: string, hash: string): boolean => { const q = new URLSearchParams(search); return /^#soul\/|[#&]t=/.test(hash) || q.has('at') || q.has('place') || q.has('follow'); };

/** The camera a new world's arrival starts at, for an aspect (width / height) at a 45° vertical field of view. */
export function worldArrivalPose(layer: ArrivalLayer, aspect: number): WorldArrival {
  if (!travels(layer)) {
    // (groundPeek: groundAt's height without baking a tile of terrain for each landmark; lifted as WorldBroadcast.sample lifts its poses)
    const view = (entryWorldSouls() ?? 0) > 0 ? godTourViews(layer, layer.groundPeek ?? layer.groundAt)[0] : undefined;
    if (view) return { target: liftHorizon(view.p, view.target), eye: [...view.p], fov: 45, opening: { id: view.id, tour: true } };
    const a = framed(layer, aspect);
    return { target: a.target, eye: a.eye, fov: 45, opening: null };
  }
  // (an owner's own choice of this view would come first here)
  const linked = typeof location !== 'undefined' && leadsElsewhere(location.search ?? '', location.hash ?? ''), view = linked ? null : heart(layer, aspect);
  if (view) return { target: [...view.target], eye: [...view.p], fov: 45, opening: view };
  const a = framed(layer, aspect);
  return { target: a.target, eye: a.eye, fov: 45, opening: linked ? null : { id: heartPiece()!.HEART, label: 'The world', p: a.eye, target: a.target } };
}

type Named = ReturnType<typeof godTourViews>;
type Looked = ArrivalLayer & { active?: boolean };
type Piece = NonNullable<ReturnType<typeof heartPiece>>;
/** Views looked for a step at a time, one every STEP_MS: none until all are there; a world that changed (`key`) is looked at anew after `anew` ms at the soonest, and keeps its views meanwhile. */
class Finder {
  private had: { model: object; key: string; at: number; steps: Generator<void, HeartView[] | null> | null; views: readonly HeartView[] } | null = null;
  constructor(private readonly anew: number, private readonly begin: (i: HeartIn, piece: Piece, lights: readonly (readonly unknown[])[]) => Generator<void, HeartView[] | null>) {}
  of(layer: Looked, lights: readonly (readonly unknown[])[], now: number): readonly HeartView[] {
    const m = (layer as unknown as { model?: (Model & object) | null }).model, piece = heartPiece(); if (!m || !piece || layer.active === false) return [];
    const key = `${m.editSeq ?? ''}:${m.entities.size}:${lights.length}`, first = this.had?.model !== m; let h = this.had;
    try {
      if (!h || first || !h.steps && h.key !== key && now - h.at >= this.anew) {
        h = this.had = { model: m, key, at: now, steps: null, views: first ? [] : h!.views };
        h.steps = this.begin(seenIn(layer, first && last?.model === m ? last.stands : piece.standsOf(m), m, piece, first ? livesAt(layer) : layer.souls?.() ?? [], 16 / 9), piece, lights);
      } else if (h.steps && now - h.at >= STEP_MS) { h.at = now; const step = h.steps.next(); if (step.done) { h.steps = null; h.views = step.value ?? []; } }
    } catch (e) { console.warn('views of a world', e); if (h) h.steps = null; }
    return h?.views ?? [];
  }
}
const STEP_MS = 100, HOME_ANEW_MS = 300_000, LIT_ANEW_MS = 60_000, SIGHTS_LEAST = 3, NIGHT = .2, DARK: readonly (readonly unknown[])[] = [];
const home = new Finder(HOME_ANEW_MS, (i, piece) => piece.homeViews(i)), lit = new Finder(LIT_ANEW_MS, (i, piece, lights) => piece.litViews(i, lights));
let joined: { a: readonly HeartView[] | Named; b: readonly HeartView[]; views: Named } | null = null;
/** #12120, #12119: the views Broadcast has of a world by itself, asked on each frame. The named ones (`named`); where nothing is named, and Souls live in one part of it and not in
 *  another, those of the part they live in (heart.ts `homeViews`), or Broadcast makes views of every settlement alike. At night the places with light come with them (`litViews`; `lights` as
 *  world-env.ts lists them): in a world with no other view only where there are some, or Broadcast's own overview would go for a single lamp. */
export function viewsAtHome(layer: Looked, named: Named, daylight: number | null = null, lights: readonly (readonly unknown[])[] = DARK, now = performance.now()): Named {
  const found = named.length ? named : home.of(layer, DARK, now), a = found.length ? found : named, b = daylight !== null && daylight < NIGHT && lights.length ? lit.of(layer, lights, now) : [];
  if (!b.length || !a.length && b.length < SIGHTS_LEAST) return a as Named;
  if (joined?.a !== a || joined.b !== b) joined = { a, b, views: [...a, ...b] };
  return joined.views;
}
