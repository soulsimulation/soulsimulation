// P7f/P7g, #11376: the one picture a world opens on, the same for the phone's early poster (early-render.ts), LiveWorld's
// first frames and Broadcast's opening, so nothing jumps between them. It is a view from above of the world's heart, where
// the most is built (camera/heart.ts); a world where nothing stands keeps the framing of what there is (entity-arrival.ts).
// It is a pose as it is seen: no other lift toward the horizon is added (`asShown` in WorldBroadcast).
// A phone opens as before (quality-tier.ts `opensOnHeart`), and so does every page whose first scene the camera could not travel to from there
// (`travels`): a world with Souls on its tour's first view, any other on the framing of what was built. The near ring stays round that framing
// then: round the view's own target it left a far shore bare.
import { entityArrivalPose } from './entity-arrival.ts';
import type { FirstTour } from './camera/broadcast-opening.ts';
import { liftHorizon } from './broadcast-horizon.ts';
import { opensOnHeart } from './quality-tier.ts';
import { entryWorldSouls, godTourViews } from './world-env.ts';
import type { Heart, HeartView, Stand, standsOf, Vec3 } from './camera/heart.ts';
import { heartPiece } from './camera/heart-load.ts';
import type { Spot } from './camera/first-souls.ts';

type Model = Parameters<typeof standsOf>[0] & { editSeq?: number; terrain?: { peek(x: number, z: number): number } };
type ArrivalLayer = { viewBounds(): readonly [number, number, number, number]; arrivalBox?(): readonly [number, number, number, number]; entityCount: number; groundAt: (x: number, z: number) => number | null; groundPeek?: (x: number, z: number) => number | null; arrivalAt(): [number, number] | null;
  /** Where whoever could be the first scene is, as the world's records have it now (camera/first-souls.ts); null: not known. */ awake?: (() => readonly Spot[] | null) | null };
export type WorldArrival = { target: Vec3; eye: Vec3; fov: number;
  /** What Broadcast opens on (WorldBroadcast.opening): this view, or on a phone the tour's. */
  opening: HeartView | FirstTour | null };

/** What stands in a world and where its heart is: for the page's opening, which asks a few times as it is built. */
let last: { model: object; key: string; stands: Stand[]; heart: Heart | null; view?: { aspect: string; is: HeartView | null } } | null = null;
function standing(layer: ArrivalLayer): NonNullable<typeof last> | null {
  const m = (layer as unknown as { model?: (Model & object) | null }).model, piece = heartPiece(); if (!m || !piece) return null;
  const key = `${m.editSeq ?? ''}:${m.entities.size}`; if (last?.model === m && last.key === key) return last;
  const stands = piece.standsOf(m); return last = { model: m, key, stands, heart: piece.heartOf(stands, layer.arrivalAt()) };
}
function heart(layer: ArrivalLayer, aspect: number): HeartView | null {
  const w = standing(layer), m = w?.model as Model | undefined, shape = aspect.toFixed(2), piece = heartPiece(); if (!w || !m || !piece) return null;
  if (w.view?.aspect === shape) return w.view.is;
  // PERF-ARRIVAL (#1481): groundPeek is groundAt's height without baking a tile of terrain for each far point
  const ground = layer.groundPeek ?? layer.groundAt, at = performance.now();
  let view: HeartView | null = null;
  try { view = piece.heartView({ stands: w.stands, arrival: layer.arrivalAt(), woods: piece.woodsOf(m), ranges: piece.rangesOf(m), ground, water: (x, z) => { const y = ground(x, z), bed = m.terrain?.peek(x, z); return y !== null && bed !== undefined && y > bed + .02; }, aspect }); } catch (e) { console.warn('the opening view', e); }
  Object.assign(probe(), { ms: performance.now() - at, view });
  w.view = { aspect: shape, is: view }; return view;
}
const probe = (): object => (globalThis as unknown as { __soulsOpening?: object }).__soulsOpening ??= {};

/** #11377: so near (m) to what the overview looks at must everybody be whom the first scene could be of. It is asked as the world's records come;
 *  until the camera sets off they may walk on, and past 200 m (camera/first-move.ts `farthest`) it does not travel. */
export const IN_REACH = 170;
const asked = new WeakMap<object, boolean>();
/** Whether a page opens on the heart of its world, to travel from there to the first scene. Asked first when the world's records are there and nothing is
 *  built yet, and that answer stands for the page. Not where somebody who could be that scene is too far off, nor where the page doesn't know
 *  by then (or the overview's own part has not come, camera/heart-load.ts): it opens as it did before there was an overview, and waits for nothing. With nobody awake it is whoever comes in that is gone to: that
 *  can be anywhere in the world, so all that is built must be near. */
export function travels(layer: ArrivalLayer, aspect: number): boolean {
  if (!opensOnHeart()) return false;
  const had = asked.get(layer); if (had !== undefined) return had;
  if (!(layer as { model?: unknown }).model) return false;
  const at = performance.now(); let is = false, souls: readonly Spot[] | null = null;
  try { souls = layer.awake?.() ?? null; } catch (e) { console.warn('who is where', e); } // (not known)
  // (Souls far from each other are not all near any one place: nothing is worked out for them)
  if (souls && heartPiece() && wide(souls) <= 2 * IN_REACH) try {
    const h = standing(layer)!.heart, c: Spot = h ? [h.x, h.z] : (({ target }) => [target[0], target[2]] as const)(framed(layer, aspect)), [x0, z0, x1, z1] = layer.arrivalBox?.() ?? layer.viewBounds();
    is = (souls.length ? souls : [[x0, z0], [x0, z1], [x1, z0], [x1, z1]] as const).every((p) => Math.hypot(p[0] - c[0], p[1] - c[1]) <= IN_REACH);
  } catch (e) { console.warn('the opening', e); }
  Object.assign(probe(), { travels: is, part: !!heartPiece(), souls: souls?.length ?? null, askedMs: performance.now() - at }); // probes
  asked.set(layer, is); return is;
}
const wide = (l: readonly Spot[]): number => l.length ? Math.max(...[0, 1].map((k) => Math.max(...l.map((p) => p[k])) - Math.min(...l.map((p) => p[k])))) : 0;
/** The framing of all that is built (entity-arrival.ts). */
const framed = (layer: ArrivalLayer, aspect: number) => entityArrivalPose(layer.arrivalBox?.() ?? layer.viewBounds(), layer.entityCount, layer.groundAt, 45, aspect, 1, layer.arrivalAt());

/** Whether an address leads to a Soul, a moment or a place: such a page opens as it always did, on the framing of all there
 *  is, until the camera is where the link leads. */
export const leadsElsewhere = (search: string, hash: string): boolean => { const q = new URLSearchParams(search); return /^#soul\/|[#&]t=/.test(hash) || q.has('at') || q.has('place') || q.has('follow'); };

/** The camera a new world's arrival starts at, for an aspect (width / height) at a 45° vertical field of view. */
export function worldArrivalPose(layer: ArrivalLayer, aspect: number): WorldArrival {
  if (!travels(layer, aspect)) {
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
