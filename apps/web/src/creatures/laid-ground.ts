// The ground as the page draws it. What is laid on the terrain (lawns, paths, beds) is drawn a few centimetres above it,
// and `groundAt` answers for the terrain alone: a small foot set down there would be buried to the ankle.
import type { Ground } from './looks.ts';

/** Metres above the terrain, as gen-mesh/areas.mesh.ts drapes them; where two lie at one place the higher is seen. */
export const LAID: Readonly<Record<string, number>> = { 'lawn/1': 0.02, 'pitch/1': 0.035, 'parking/1': 0.04, 'garden-bed/1': 0.05, 'plaza/1': 0.075 };
/** What the page's world model says of a placed thing, as far as this needs it. */
export type Placed = { def: string; shape?: unknown };
type Model = { entities: { values(): Iterable<Placed> }; resolvedDef(def: string): { make: { kind: string; gen?: string } } | undefined };
const CELL = 0.25, MOST = 40_000;

/** Ask for a new one when the world's things have changed. */
export function laidGround(terrain: (x: number, z: number) => number | null, model: Model): Ground {
  const areas: { over: number; outline: [number, number][]; box: number[] }[] = [], known = new Map<number, number>();
  for (const e of model.entities.values()) {
    const outline = (e.shape as { area?: [number, number][] } | undefined)?.area; if (!outline || outline.length < 3) continue;
    const make = model.resolvedDef(e.def)?.make, over = make?.kind === 'gen' ? LAID[make.gen ?? ''] : undefined; if (!over) continue;
    const x = outline.map((p) => p[0]), z = outline.map((p) => p[1]); areas.push({ over, outline, box: [Math.min(...x), Math.min(...z), Math.max(...x), Math.max(...z)] });
  }
  areas.sort((a, b) => b.over - a.over);
  const over = (x: number, z: number) => areas.find(({ box, outline }) => x >= box[0] && z >= box[1] && x <= box[2] && z <= box[3] && within(outline, x, z))?.over ?? 0;
  return (x, z, y) => {
    const i = Math.floor(x / CELL), j = Math.floor(z / CELL), key = i * 1_000_003 + j; let up = known.get(key);
    if (up === undefined) { if (known.size > MOST) known.clear(); known.set(key, up = over((i + 0.5) * CELL, (j + 0.5) * CELL)); }
    return (terrain(x, z) ?? y) + up;
  };
}
function within(outline: [number, number][], x: number, z: number) {
  let inside = false;
  for (let i = 0, j = outline.length - 1; i < outline.length; j = i++) { const [ax, az] = outline[i], [bx, bz] = outline[j]; if ((az > z) !== (bz > z) && x < (bx - ax) * (z - az) / (bz - az) + ax) inside = !inside; }
  return inside;
}
