// P7f/P7g, #11376: the one picture a world opens on, the same for the phone's early poster (early-render.ts), LiveWorld's
// first frames and Broadcast's opening, so nothing jumps between them. It is a view from above of the world's heart, where
// the most is built (camera/heart.ts); a world where nothing stands keeps the framing of what there is (entity-arrival.ts).
// It is a pose as it is seen: no other lift toward the horizon is added (`asShown` in WorldBroadcast).
import { entityArrivalPose } from './entity-arrival.ts';
import { HEART, heartView, rangesOf, standsOf, woodsOf, type HeartView, type Vec3 } from './camera/heart.ts';

type Model = Parameters<typeof standsOf>[0] & { editSeq?: number; terrain?: { peek(x: number, z: number): number } };
type ArrivalLayer = { viewBounds(): readonly [number, number, number, number]; arrivalBox?(): readonly [number, number, number, number]; entityCount: number; groundAt: (x: number, z: number) => number | null; groundPeek?: (x: number, z: number) => number | null; arrivalAt(): [number, number] | null };
export type WorldArrival = { target: Vec3; eye: Vec3; fov: number;
  /** The view Broadcast opens on (WorldBroadcast.opening): this one. */
  opening: HeartView | null };

/** (LiveWorld asks a few times for the same world as it is built) */
let last: { model: object; key: string; view: HeartView | null } | null = null;
function heart(layer: ArrivalLayer, aspect: number): HeartView | null {
  const m = (layer as unknown as { model?: (Model & object) | null }).model; if (!m) return null;
  const key = `${m.editSeq ?? ''}:${m.entities.size}:${aspect.toFixed(2)}`;
  if (last?.model === m && last.key === key) return last.view;
  // PERF-ARRIVAL (#1481): groundPeek is groundAt's height without baking a tile of terrain for each far point
  const ground = layer.groundPeek ?? layer.groundAt, at = performance.now();
  let view: HeartView | null = null;
  try { view = heartView({ stands: standsOf(m), arrival: layer.arrivalAt(), woods: woodsOf(m), ranges: rangesOf(m), ground, water: (x, z) => { const y = ground(x, z), bed = m.terrain?.peek(x, z); return y !== null && bed !== undefined && y > bed + .02; }, aspect }); } catch (e) { console.warn('the opening view', e); }
  (globalThis as unknown as { __soulsOpening?: unknown }).__soulsOpening = { ms: performance.now() - at, view }; // probes
  last = { model: m, key, view }; return view;
}

/** Whether an address leads to a Soul, a moment or a place: such a page opens as it always did, on the framing of all there
 *  is, until the camera is where the link leads. */
export const leadsElsewhere = (search: string, hash: string): boolean => { const q = new URLSearchParams(search); return /^#soul\/|[#&]t=/.test(hash) || q.has('at') || q.has('place') || q.has('follow'); };

/** The camera a new world's arrival starts at, for an aspect (width / height) at a 45° vertical field of view. */
export function worldArrivalPose(layer: ArrivalLayer, aspect: number): WorldArrival {
  // (an owner's own choice of this view would come first here)
  const linked = typeof location !== 'undefined' && leadsElsewhere(location.search ?? '', location.hash ?? ''), view = linked ? null : heart(layer, aspect);
  if (view) return { target: [...view.target], eye: [...view.p], fov: 45, opening: view };
  const a = entityArrivalPose(layer.arrivalBox?.() ?? layer.viewBounds(), layer.entityCount, layer.groundAt, 45, aspect, 1, layer.arrivalAt());
  return { target: a.target, eye: a.eye, fov: 45, opening: linked ? null : { id: HEART, label: 'The world', p: a.eye, target: a.target } };
}
