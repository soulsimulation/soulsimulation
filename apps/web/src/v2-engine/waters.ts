// The world's open waters, from its records, by the engine's own rule (v2/crates/sim, ground/scene.rs `of_child`): what lies
// a place directly on the open ground with a level and an outline (a pond, a lake) or a line (a river), both in the world's
// millimetres. Whoever made it, and whenever. An imported pond or river is a thing as well, with the same outline in its own
// record: only its place (`<thing>.water`) is the water, so it is drawn once and an edit of it is seen. A level further down
// (a room's pool) is its building's to draw.
import type { Water } from '@souls/ground';
import { entityId } from './entity-id.ts';
import { OLD_ENTITY } from './layer-draws.ts';

export type WaterNode = { id: string; kind: string; parent: string | null; origin?: string; outline?: number[][]; line?: number[][]; lineWidth?: number; waterLevel?: number };
const points = (mm: number[][]) => mm.map(([x, z]) => [x / 1000, z / 1000] as [number, number]);
const isA = (kind: string, name: string) => kind.split('@')[0].endsWith(name);

/** One record's water; its id is that of the thing it is the water of, as an imported river draws its own. */
function waterOf(n: WaterNode): Water | null {
  if (n.waterLevel === undefined || !isA(n.kind, ':place')) return null;
  const thing = n.origin?.replace(/\.water$/, ''), id = thing && OLD_ENTITY.test(thing) ? thing : entityId(n.id), level = n.waterLevel / 1000;
  if (n.outline && n.outline.length >= 3) return { id, area: points(n.outline), level };
  return n.line && n.line.length >= 2 ? { id, path: points(n.line), w: (n.lineWidth ?? 4000) / 1000, level } : null;
}

/** The waters as the stream's records come. */
export class Waters {
  private grounds = new Set<string>();
  private readonly of = new Map<string, Water>();
  /** Takes a part (or, `whole`, all there is); whether a water is another than before. */
  take(nodes: readonly WaterNode[], removed: readonly string[] = [], whole = false): boolean {
    let changed = false;
    for (const id of removed) { this.grounds.delete(id); if (this.of.delete(id)) changed = true; }
    if (whole) { const here = new Set(nodes.map((n) => n.id)); for (const id of [...this.of.keys()]) if (!here.has(id)) { this.of.delete(id); changed = true; } }
    for (const n of nodes) if (isA(n.kind, ':ground')) this.grounds.add(n.id);
    for (const n of nodes) {
      const was = this.of.get(n.id), w = n.parent !== null && this.grounds.has(n.parent) ? waterOf(n) : null;
      if (!was && !w) continue;
      if (was && w && JSON.stringify(was) === JSON.stringify(w)) continue;
      if (w) this.of.set(n.id, w); else this.of.delete(n.id);
      changed = true;
    }
    return changed;
  }
  /** Each once, in the order they came: the last one in a place is the one there. */
  get list(): Water[] { return [...this.of.values()]; }
}
