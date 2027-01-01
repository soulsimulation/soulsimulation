// C06 (#5346): the space map's worker. It takes the stream's snapshot and parts (the same `{t: 'snapshot', s}` and
// `{t: 'part', p}` messages the stream worker sends the page) or an old world's scene (`{t: 'scene', scene}`), keeps
// the nodes, and answers each with the tiles it redrew (`{t: 'tiles', u: TileUpdate, ms}`), transferring their arrays.
// An edit redraws only the tiles its nodes (and their children) touched before and after.

import { SpaceBuilder } from './build.ts';
import { itemsOf, itemsOfScene, terrainOf, worldOf, type MapNode } from './inputs.ts';
import type { SpatialScene } from '../../../../../packages/protocol/src/spatial.ts';
import type { TileUpdate } from './space-map.ts';
import { same } from '../../v2-engine/source/same-record.ts';

export type SpaceIn =
  | { t: 'snapshot'; s: { nodes: MapNode[]; removed: string[] } }
  | { t: 'part'; p: { nodes: MapNode[]; removed: string[] } }
  | { t: 'scene'; scene: Pick<SpatialScene, 'obstacles'> };
export type SpaceOut = { t: 'tiles'; u: TileUpdate; ms: number };

/** What the things on a node read of it (`worldPose`). The rest of its record is its own: the world's holds its clock, and
 *  the whole world stands on it (#10639). */
const frame = (n: MapNode) => [n.kind, n.soul, n.parent, n.slot, n.slots, n.pos, n.rot];

/** The map's state in a worker (or anywhere): feed it messages, get updates. */
export class SpaceWorkerState {
  readonly nodes = new Map<string, MapNode>();
  private readonly children = new Map<string, Set<string>>();
  readonly builder = new SpaceBuilder();

  receive(msg: SpaceIn): TileUpdate | null {
    const dirty = new Set<number>();
    if (msg.t === 'scene') { this.builder.set('scene', itemsOfScene(msg.scene), dirty); return this.builder.draw(dirty); }
    const c = msg.t === 'snapshot' ? msg.s : msg.p;
    if (!c) return null;
    const touched = new Set<string>();
    for (const id of c.removed) { this.unlink(id); this.nodes.delete(id); this.builder.set(id, [], dirty); this.subtree(id, touched); }
    let terrain = false;
    for (const n of c.nodes) {
      // the stream names a record again with nothing other in it (the world's own frame, with half the pieces of a busy
      // town): redrawing what stands on it would redraw the whole world
      const was = this.nodes.get(n.id);
      if (same(was, n)) continue;
      this.unlink(n.id); this.nodes.set(n.id, n);
      if (n.parent) { let s = this.children.get(n.parent); if (!s) this.children.set(n.parent, (s = new Set())); s.add(n.id); }
      if (n.tiles?.length && n.tileSize) terrain = true;
      if (was && same(frame(was), frame(n))) touched.add(n.id); else this.subtree(n.id, touched);
    }
    const land = c.nodes.find((n) => n.farBox || (n.tiles?.length && n.tileSize));
    if (land) this.builder.setWorld(worldOf(land), dirty);   // before the things that come with it
    if (terrain) {
      const ground = c.nodes.find((n) => n.tiles?.length && n.tileSize);
      this.builder.terrain = terrainOf(ground);
      for (const k of this.builder.allTiles()) dirty.add(k);
    }
    for (const id of touched) { const n = this.nodes.get(id); if (n) this.builder.set(id, itemsOf(this.nodes, n), dirty); }
    const u = this.builder.draw(dirty);
    if (terrain) u.terrain = this.builder.terrain;
    return u;
  }

  private unlink(id: string): void {
    const was = this.nodes.get(id);
    if (was?.parent) this.children.get(was.parent)?.delete(id);
  }

  /** A node and everything below it (an edit to a building moves its floors and rooms). */
  private subtree(id: string, out: Set<string>): void {
    if (out.has(id)) return;
    out.add(id);
    for (const c of this.children.get(id) ?? []) this.subtree(c, out);
  }
}

/** What the page is told of an update: all of it but the terrain's heights, which the page has (SpaceMap.said). */
export const answer = (u: TileUpdate): TileUpdate => (u.terrain ? { ...u, terrain: { ...u.terrain, tiles: null } } : u);

/** The arrays an update can hand over without copying. */
export function transferables(u: TileUpdate): ArrayBuffer[] {
  const out: ArrayBuffer[] = [];
  for (const t of u.tiles) for (const a of [t.ground, t.bottom, t.top, t.flags, t.room, t.c2, t.c8, t.rooms]) if (typeof a !== 'number') out.push(a.buffer as ArrayBuffer);
  return out;
}

const scope = globalThis as unknown as { onmessage: ((e: MessageEvent<SpaceIn>) => void) | null; postMessage(m: SpaceOut, t: ArrayBuffer[]): void; document?: unknown; WorkerGlobalScope?: unknown };
if (typeof scope.WorkerGlobalScope !== 'undefined' && typeof scope.document === 'undefined') {
  const state = new SpaceWorkerState();
  scope.onmessage = (e) => {
    const t0 = performance.now(), u = state.receive(e.data);
    if (u) scope.postMessage({ t: 'tiles', u: answer(u), ms: performance.now() - t0 }, transferables(u));
  };
}
