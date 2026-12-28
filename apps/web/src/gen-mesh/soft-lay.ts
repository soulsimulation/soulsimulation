// #10526: the shape of painted ground without an outline to be seen (soft-ground.ts has its paint): its corners on the land and
// how far each is from the outline. Apart from the paint, so that a worker can lay it without the page's programs.
import { areaFrame } from '../../../../packages/generators/src/areas.ts';
import type * as THREE from 'three';
import { drapeAreaSteps, Soup } from './soup.ts';

type V2 = [number, number];
/** The corners carry two distances in these units, since a colour is what they have: to the outline (red), and to the sides
 *  where the ground only runs out, without a streak (green). */
export const EDGE_M = 256;
const BLOCK_M = 32;
/** How high it lies over the ground. Its joined squares may be 5 mm off (soup.ts `far`): it is still over the ground and under
 *  every ordinary painted ground (2 cm). Which of two soft ones is on top their `softOrder` says, not their height. */
export const SOFT_LIFT = 0.014;
/** The pieces of a ground in several: its outline goes from one to the next on a line and back on the same one, so it closes a piece wherever it comes to a point again. */
export const softPieces = (poly: V2[]): V2[][] => {
  const open: V2[] = [], at = new Map<string, number>(), out: V2[][] = [];
  for (const p of poly) {
    const k = `${p[0]},${p[1]}`, i = at.get(k);
    if (i === undefined) { at.set(k, open.length); open.push(p); continue; }
    const ring = open.splice(i + 1); for (const q of ring) at.delete(`${q[0]},${q[1]}`);
    if (ring.length > 1) out.push([p, ...ring]);
  }
  if (open.length > 2) out.push(open);
  return out.length ? out : [poly];
};
/** The squares a ground of this half length and half width is laid in, metres: a small patch or a footpath has no corner inside it in squares of 2 m, and would not be seen. */
export const softCell = (hl: number, hw: number) => (Math.min(hl, hw) < 3 ? 0.5 : 2);
const FACES: Record<string, V2> = { e: [1, 0], w: [-1, 0], s: [0, 1], n: [0, -1] };
/** The pieces of an outline that it fades to: all but those that face a side in `whole` (letters of e, w, s, n) and its
 *  ends toward a side in `out`: what lies farthest there and squarely faces it (`past`). */
export function softSides(poly: V2[], whole = '', out = ''): { fade: [V2, V2][]; past: [V2, V2][] } {
  let turn = 0; poly.forEach((a, i) => { const b = poly[(i + 1) % poly.length]; turn += a[0] * b[1] - b[0] * a[1]; });
  const far = new Map([...out].map((s) => [s, Math.max(...poly.map((p) => p[0] * FACES[s][0] + p[1] * FACES[s][1]))])), fade: [V2, V2][] = [], past: [V2, V2][] = [];
  poly.forEach((a, i) => {
    const b = poly[(i + 1) % poly.length], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, to = (s: string) => Math.sign(turn) * ((b[1] - a[1]) * FACES[s][0] - (b[0] - a[0]) * FACES[s][1]) / l;
    if ([...far].some(([s, most]) => to(s) > 0.95 && most - ((a[0] + b[0]) * FACES[s][0] + (a[1] + b[1]) * FACES[s][1]) / 2 < 15)) past.push([a, b]);
    else if (![...whole].some((s) => to(s) > 0.7)) fade.push([a, b]);
  });
  return { fade, past };
}
const reachOf = (x: number, z: number, [p, q]: [V2, V2]): number => { const vx = q[0] - p[0], vz = q[1] - p[1], n = vx * vx + vz * vz, t = n ? Math.max(0, Math.min(1, ((x - p[0]) * vx + (z - p[1]) * vz) / n)) : 0, a = x - p[0] - vx * t, b = z - p[1] - vz * t; return a * a + b * b; };
/** How far a point is from them, at most `EDGE_M`; that far from an outline that fades nowhere. Asked for thousands of
 *  points, so each block of `BLOCK_M` keeps the pieces that can be nearest to a point in it. */
export function softAway(sides: [V2, V2][]): (x: number, z: number) => number {
  const near = new Map<number, [V2, V2][]>();
  return (x, z) => {
    const bx = Math.floor(x / BLOCK_M), bz = Math.floor(z / BLOCK_M), key = bx * 65_536 + bz; let list = near.get(key);
    if (!list) { const d = sides.map((s) => Math.sqrt(reachOf((bx + 0.5) * BLOCK_M, (bz + 0.5) * BLOCK_M, s))), most = Math.min(EDGE_M + BLOCK_M, ...d) + BLOCK_M * 1.42; near.set(key, list = sides.filter((_, i) => d[i] <= most)); }
    let b = EDGE_M * EDGE_M; for (const s of list) b = Math.min(b, reachOf(x, z, s)); return Math.sqrt(b);
  };
}
/** All that the corners of such a ground hang on besides the land, as plain data: it crosses to building.worker.ts. */
export type SoftLay = { poly: V2[]; fade: number; whole: string; out: string; end: [V2, V2][] | null };
/** What one ground may take beside the page: squares of its outline's box, and triangles. A town's largest has 0.42 million squares. */
export const LAY_CELLS = 600_000, LAY_TRIS = 200_000;
/** How many squares the box round a ground has, all its pieces together; the work of laying it grows with them. Endless for an outline that is no outline. */
export const softCells = (poly: V2[]): number => { const much = poly.length < 3 ? NaN : softPieces(poly).reduce((sum, p) => { const { hl, hw } = areaFrame(p), c = softCell(hl, hw), x = p.map((q) => q[0]), z = p.map((q) => q[1]); return sum + ((Math.max(...x) - Math.min(...x)) / c + 1) * ((Math.max(...z) - Math.min(...z)) / c + 1); }, 0); return Number.isFinite(much) ? much : Infinity; };
/** Its corners, a row of squares a step: the same ones here and in the worker. Over `most` triangles it stops with an error (the worker's bound). */
export function* laySoft(lay: SoftLay, sample: (x: number, z: number) => number, most = Infinity): Generator<void, Soup> {
  const soup = new Soup();
  for (const piece of softPieces(lay.poly)) {
    const sides = lay.end ? { fade: lay.end, past: [] } : softSides(piece, lay.whole, lay.out), away = softAway(sides.fade), past = softAway(sides.past), { hl, hw } = areaFrame(piece);
    for (const _ of drapeAreaSteps(soup, piece, softCell(hl, hw), sample, SOFT_LIFT, (x, z) => [away(x, z) / EDGE_M, past(x, z) / EDGE_M, 0], { cells: 8, edge: 0, bend: Math.min(0.25, lay.fade / 40) / EDGE_M })) { if (soup.tris > most) throw new Error('more triangles than one ground may have'); yield; }
  }
  return soup;
}
/** The same as plain arrays, to cross from the worker. */
export type SoftCorners = { position: Float32Array<ArrayBuffer>; normal: Float32Array<ArrayBuffer>; color: Float32Array<ArrayBuffer>; index: Uint32Array<ArrayBuffer> | null };
export function cornersOf(g: THREE.BufferGeometry | null): SoftCorners | null {
  if (!g) return null; const of = (k: string) => g.attributes[k].array as Float32Array<ArrayBuffer>;
  return { position: of('position'), normal: of('normal'), color: of('color'), index: g.index ? g.index.array as Uint32Array<ArrayBuffer> : null };
}
/** The land's own heights under a ground, as squares of `LAND_M` metres with a corner every metre (packages/ground tiles.ts). */
export type LandTiles = [string, Float32Array][];
export const LAND_M = 64;
export const landKey = (tx: number, tz: number) => `${tx},${tz}`;
/** One ground, in a worker: `tiles` are those it was not sent before. A height it was not sent is an error, never a guess. */
export function laidBeside(lay: SoftLay, tiles: LandTiles, land: Map<string, Float32Array>): SoftCorners | null {
  for (const [k, t] of tiles) land.set(k, t);
  let lx = NaN, lz = NaN, t: Float32Array | undefined; const n = LAND_M + 1;
  // Terrain.sample (packages/ground/src/tiles.ts), number for number: that file brings the land's recipe and its schemas along
  const steps = laySoft(lay, (x, z) => {
    const tx = Math.floor(x / LAND_M), tz = Math.floor(z / LAND_M); if (tx !== lx || tz !== lz) { t = land.get(landKey(tx, tz)); if (!t) throw new Error('no height was sent for this place'); lx = tx; lz = tz; }
    const fx = x - tx * LAND_M, fz = z - tz * LAND_M, i = Math.min(LAND_M - 1, Math.floor(fx)), j = Math.min(LAND_M - 1, Math.floor(fz)), u = fx - i, v = fz - j, a = t![j * n + i], b = t![j * n + i + 1], c = t![(j + 1) * n + i], d = t![(j + 1) * n + i + 1];
    const top = a + (b - a) * u, bot = c + (d - c) * u; return top + (bot - top) * v;
  }, LAY_TRIS);
  for (;;) { const r = steps.next(); if (r.done) return cornersOf(r.value.made()); }
}
