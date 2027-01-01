// #12105: what a page needs that draws by distance: a phone in a world with very many things, or `?stream`. Its own file, which only such a page loads, behind
// the loading card (WorldEntityLayer.ts `loadNearPart`). The layer keeps what is drawn and queued; here are the ring, the budget and what they reckon by.
// It imports nothing that the page's other parts share (they are handed in): that would cut those into other files (vite.config.ts).
import type * as THREE from 'three';
import type { Entity, StoredDef, WorldModel } from '@souls/world-compiler';
import type { dropBuilt, releaseBuildingWorkersWhenIdle } from '../gen-mesh/building.mesh.ts';
import { nearBuildM, type NearBuild } from './quality-tier.ts';
import type { StreamRing } from './StreamRing.ts';
export { StreamRing, nearestPlaces } from './StreamRing.ts';
export { HeldBudget } from './held-budget.ts';

/** What `askAhead` reads and changes of the layer. */
export type AheadLayer = {
  readonly ring: StreamRing; readonly askedAhead: Set<string>; readonly lookedAhead: Set<string>; workersBusy: boolean; readonly filling: boolean;
  readonly streamPending: Map<string, Promise<void>>; readonly streamQueued: ReadonlySet<string>; readonly streamQueue: readonly string[];
  buildingOf(m: WorldModel, e: Entity): Parameters<typeof dropBuilt>[0] | null; prefetchBuildings(m: WorldModel, entities: readonly Entity[], pending: Map<string, Promise<void>>): void;
};
/** #8120: how many buildings a phone's workers make ahead of the one being drawn. */
export const BUILDINGS_AHEAD = 6;
/** A thing this large beside what it is on (a third of its size) is built onto it, not a thing inside. */
const BUILT_ON = 3;
/** Half the diagonal of a thing's box, as large as it stands, m. */
const sizeOf = (e: Entity, def: StoredDef): number | null => { const box = (def as { size?: { box?: unknown } }).size?.box; return Array.isArray(box) && box.length === 3 ? halfSize(e, box) : null; };
const halfSize = (e: Entity, box: readonly unknown[]) => Math.hypot(Number(box[0]) || 0, Number(box[1]) || 0, Number(box[2]) || 0) / 2 * Math.max(1, Math.abs(Number((e as { s?: unknown }).s)) || 1);
/** The bytes of a shape's arrays. */
export function shapeBytes(g: THREE.BufferGeometry): number { let n = g.index ? g.index.array.byteLength : 0; for (const a of Object.values(g.attributes)) n += (a as THREE.BufferAttribute).array?.byteLength ?? 0; return n; }
/** #12105: things with all they stand in or on, and what is built onto that: a chair with its house, the house with its roof. */
export function withAllUnder(m: WorldModel, ids: Iterable<string>): Set<string> {
  const out = new Set<string>();
  for (const id of ids) {
    let e = m.entities.get(id); for (let depth = 0; e && !out.has(e.id) && depth < 8; depth++) {
      out.add(e.id); if (e.in.parent !== 'world') { e = m.entities.get(e.in.parent); continue; }
      const def = m.resolvedDef(e.def), own = def ? sizeOf(e, def) : null; if (own === null) break;
      for (const c of m.children.get(e.id) ?? []) { const on = m.entities.get(c), cdef = on && m.resolvedDef(on.def); if (on && cdef && (sizeOf(on, cdef) ?? 0) * BUILT_ON >= own) out.add(c); }
      break;
    }
  }
  return out;
}
/** A thing's ring entry from its root's stored pose or shape (no slot bakes: a building's furniture goes with its building).
 *  Pinned (always built): Souls' bodies and what they carry, things without a pose (world-wide landforms), the horizon
 *  and the arrival spot. */
export function ringSet(m: WorldModel, ring: StreamRing, phone: NearBuild | undefined, wholes: ReadonlyMap<string, number>, e: Entity, def: StoredDef) {
  let r = e, rdef = def;
  for (let depth = 0; r.in.parent !== 'world' && depth < 8; depth++) { const up = m.entities.get(r.in.parent); if (!up) break; r = up; rdef = m.resolvedDef(r.def) ?? rdef; }
  const pinned = !!def.components.body || !!rdef.components.body || r.name === 'arrival' || def.tags.includes('horizon');
  const shape = (r as { shape?: { path?: unknown; area?: unknown } }).shape, pts = shape && (Array.isArray(shape.path) ? shape.path : Array.isArray(shape.area) ? shape.area : null) as number[][] | null;
  if (pts && pts.length) {
    let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
    for (const p of pts) { if (p[0] < x0) x0 = p[0]; if (p[0] > x1) x1 = p[0]; if (p[1] < z0) z0 = p[1]; if (p[1] > z1) z1 = p[1]; }
    const half = Math.hypot(x1 - x0, z1 - z0) / 2; ring.set(e.id, (x0 + x1) / 2, (z0 + z1) / 2, half + 8, pinned, phone && nearBuildM(phone, half, false)); return;
  }
  const p = (r as { p?: unknown }).p;
  if (!Array.isArray(p) || p.length < 3 || !Number.isFinite(p[0]) || !Number.isFinite(p[2])) { ring.set(e.id, 0, 0, 0, true); return; }
  const box = (rdef as { size?: { box?: unknown } }).size?.box, sc = Math.max(1, Math.abs(Number((r as { s?: unknown }).s)) || 1);
  const reach = Array.isArray(box) && box.length === 3 ? Math.hypot(Number(box[0]) || 0, Number(box[2]) || 0) / 2 * sc + 4 : 8;
  const own = phone ? sizeOf(e, def) : null, root = own === null ? 0 : sizeOf(r, rdef) ?? 0;   // #8120: by its size in the picture; what is built onto another (a hall's roof) comes and goes with it
  ring.set(e.id, p[0] as number, p[2] as number, reach, pinned, phone && own !== null ? r === e || own * BUILT_ON >= root ? nearBuildM(phone, Math.max(root, wholes.get(r.id) ?? 0), false) : nearBuildM(phone, own, true) : undefined);
}
/** #12105: `wholes`: half the size of what is built onto a thing in the world, where that is larger than itself: a roof wider than its walls is seen from as far as it shows. */
export function wholeOf(m: WorldModel, wholes: Map<string, number>, e: Entity, def: StoredDef) {
  const up = e.in.parent === 'world' ? undefined : m.entities.get(e.in.parent), udef = up?.in.parent === 'world' ? m.resolvedDef(up.def) : undefined, own = sizeOf(e, def); if (!up || !udef || own === null) return;
  const under = sizeOf(up, udef) ?? 0; if (own > under && own > (wholes.get(up.id) ?? 0)) wholes.set(up.id, own);
}
/** On a phone a few buildings ahead of the one drawn, never all that came into reach: what is made waits in memory for its turn. What was
 *  made for one no longer wanted goes, and once nothing is left to draw the workers go too. */
export function askAhead(l: AheadLayer, m: WorldModel, drop: typeof dropBuilt, release: typeof releaseBuildingWorkersWhenIdle) {
  for (const id of l.askedAhead) if (!l.streamPending.has(id) && !(l.streamQueued.has(id) && l.ring.isWanted(id))) { l.askedAhead.delete(id); const e = m.entities.get(id), c = e && l.buildingOf(m, e); if (c) drop(c); }
  for (const id of l.streamQueue) {
    if (l.askedAhead.size >= BUILDINGS_AHEAD) break;
    if (l.lookedAhead.has(id) || !l.ring.isWanted(id)) continue;
    l.lookedAhead.add(id); const e = m.entities.get(id); if (!e) continue;
    l.prefetchBuildings(m, [e], l.streamPending); if (l.streamPending.has(id)) { l.askedAhead.add(id); l.workersBusy = true; }
  }
  if (l.workersBusy && !l.streamQueue.length && !l.askedAhead.size && !l.filling) { l.workersBusy = false; l.lookedAhead.clear(); release(); }
}
