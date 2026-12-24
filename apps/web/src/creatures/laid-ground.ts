// The ground as the page draws it. What is laid on the terrain (lawns, beds, courts, roads) is drawn a few centimetres
// above it, and `groundAt` answers for the terrain alone: a small foot set down there would be buried to the ankle.
import { areaFrame, centreLine } from '@souls/generators';
import type { Ground } from './looks.ts';

/** Metres above the terrain, as gen-mesh/areas.mesh.ts drapes them; where two lie at one place the higher is seen. */
export const LAID: Readonly<Record<string, number>> = { 'lawn/1': 0.02, 'pitch/1': 0.035, 'parking/1': 0.04, 'garden-bed/1': 0.05, 'plaza/1': 0.075 };
/** The playing court of a pitch, which lies on it. The lines on it are left out: 5 cm wide and 15 mm higher. */
export const COURT = 0.045;
/** A road's or path's own surface, and its stones or boards, as gen-mesh/roads.mesh.ts lays them. Bridges and kerbs are left out. */
export const ROAD = 0.05, STONES = 0.085;
/** What the page's world model says of a placed thing, as far as this needs it. */
export type Placed = { def: string; shape?: unknown; params?: Record<string, unknown> };
type Def = { make: { kind: string; gen?: string }; params?: Record<string, { default?: unknown }> };
type Model = { entities: { values(): Iterable<Placed> }; resolvedDef(def: string): Def | undefined };
type Point = [number, number];
/** Something laid down: how high, the box round it, whether a point lies on it, and the lines at which it ends. */
type Piece = { over: number; box: number[]; on(x: number, z: number): boolean; edges: [Point, Point][] };
const CELL = 0.25, MOST = 40_000;

const boxOf = (p: Point[]) => [Math.min(...p.map((q) => q[0])), Math.min(...p.map((q) => q[1])), Math.max(...p.map((q) => q[0])), Math.max(...p.map((q) => q[1]))];
const field = (over: number, outline: Point[]): Piece => ({ over, box: boxOf(outline), on: (x, z) => within(outline, x, z), edges: outline.map((a, i) => [a, outline[(i + 1) % outline.length]]) });
/** A strip along a line, square at both ends: one oblong for each stretch, and a round where two meet. */
function strip(over: number, way: Point[], half: number): Piece[] {
  const out: Piece[] = [];
  way.slice(1).forEach((b, i) => {
    const a = way[i], l = Math.hypot(b[0] - a[0], b[1] - a[1]); if (l < 1e-6) return; const x = -(b[1] - a[1]) / l * half, z = (b[0] - a[0]) / l * half;
    out.push(field(over, [[a[0] + x, a[1] + z], [b[0] + x, b[1] + z], [b[0] - x, b[1] - z], [a[0] - x, a[1] - z]]));
    if (i) out.push(field(over, Array.from({ length: 16 }, (_, k): Point => [a[0] + half * Math.cos(k * Math.PI / 8), a[1] + half * Math.sin(k * Math.PI / 8)])));
  });
  return out;
}
function piecesOf(e: Placed, def: Def): Piece[] {
  const gen = def.make.kind === 'gen' ? def.make.gen ?? '' : '', shape = e.shape as { area?: Point[]; path?: unknown } | undefined, param = (name: string) => e.params?.[name] ?? def.params?.[name]?.default;
  if ((gen === 'road/1' || gen === 'path/1') && shape?.path) {
    const width = param('width'), made = String(param('material') ?? (gen === 'road/1' ? 'cobble' : 'gravel'));
    return strip(['cobble', 'stone', 'wood'].includes(made) ? STONES : ROAD, centreLine(shape as Parameters<typeof centreLine>[0]) as Point[], (typeof width === 'number' ? width : gen === 'road/1' ? 6 : 1.6) / 2);
  }
  const over = LAID[gen], area = shape?.area; if (!over || !area || area.length < 3) return [];
  const out = [field(over, area)], sport = gen === 'pitch/1' ? param('sport') : null;
  if (sport === 'tennis' || sport === 'basketball') {
    const f = areaFrame(area), k = Math.max(0.1, Math.min(1, (f.hl - 1) / 11.885, (f.hw - 1) / 5.485)), [l, w] = sport === 'tennis' ? [11.885 * k, 5.485 * k] : [f.hl - 1, f.hw - 1];
    out.push(field(COURT, [[-l, -w], [l, -w], [l, w], [-l, w]].map(([a, b]): Point => [f.c[0] + f.u[0] * a + f.v[0] * b, f.c[1] + f.u[1] * a + f.v[1] * b])));
  }
  return out;
}

/** Ask for a new one when the world's things have changed. */
export function laidGround(terrain: (x: number, z: number) => number | null, model: Model): Ground {
  const pieces: Piece[] = [], known = new Map<number, number>();
  for (const e of model.entities.values()) { const def = e.shape ? model.resolvedDef(e.def) : undefined; if (def) pieces.push(...piecesOf(e, def)); }
  pieces.sort((a, b) => b.over - a.over);
  const over = (x: number, z: number) => pieces.find(({ box, on }) => x >= box[0] && z >= box[1] && x <= box[2] && z <= box[3] && on(x, z))?.over ?? 0;
  /** The height all over a cell, or NaN where something ends in it: there each point is asked for itself. */
  const cell = (i: number, j: number) => {
    const x = i * CELL, z = j * CELL, near = pieces.some(({ box, edges }) => x <= box[2] && z <= box[3] && x + CELL >= box[0] && z + CELL >= box[1] && edges.some(([a, b]) => crosses(a, b, x, z)));
    return near ? NaN : over(x + CELL / 2, z + CELL / 2);
  };
  return (x, z, y) => {
    const i = Math.floor(x / CELL), j = Math.floor(z / CELL), key = i * 1_000_003 + j; let up = known.get(key);
    if (up === undefined) { if (known.size > MOST) known.clear(); known.set(key, up = cell(i, j)); }
    return (terrain(x, z) ?? y) + (Number.isNaN(up) ? over(x, z) : up);
  };
}
/** Does the line from a to b touch the cell at x, z? */
function crosses(a: Point, b: Point, x: number, z: number) {
  if (Math.max(a[0], b[0]) < x || Math.min(a[0], b[0]) > x + CELL || Math.max(a[1], b[1]) < z || Math.min(a[1], b[1]) > z + CELL) return false;
  const dx = b[0] - a[0], dz = b[1] - a[1], mid = dx * (z + CELL / 2 - a[1]) - dz * (x + CELL / 2 - a[0]);
  return Math.abs(mid) <= (Math.abs(dx) + Math.abs(dz)) * CELL / 2 + 1e-9;
}
function within(outline: Point[], x: number, z: number) {
  let inside = false;
  for (let i = 0, j = outline.length - 1; i < outline.length; j = i++) { const [ax, az] = outline[i], [bx, bz] = outline[j]; if ((az > z) !== (bz > z) && x < (bx - ax) * (z - az) / (bz - az) + ax) inside = !inside; }
  return inside;
}
