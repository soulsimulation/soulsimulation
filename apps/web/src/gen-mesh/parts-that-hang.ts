// #11071: which parts of a drawing touch nothing that stands. A drawing's parts are held together by touching: a seat with
// no leg under it, or a hoop above its bar, is drawn in the air. This measures the triangles the page draws, part by part.
import * as THREE from 'three';
import { KIT_OWN_PIVOT, kitWhen } from '@souls/generators';
import type { KitShape } from '@souls/generators';
import { buildKit } from './kit.mesh.ts';
import { applyLook } from './vocab-look.ts';
import type { MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';

/** Nearer than this (metres) two parts are seen as touching: the width of a finger, from a few steps away. */
export const NEAR = 0.035;

type P = [number, number, number];
type Part = { tris: P[][]; lo: P; hi: P };
export type Hanging = { parts: number[]; /** metres from the ground, and to the nearest part that stands */ above: number; gap: number };

const sub = (a: P, b: P): P => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: P, b: P): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: P, b: P): P => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const along = (a: P, d: P, t: number): P => [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t];
const far = (a: P, b: P): number => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const unit = (t: number): number => Math.min(1, Math.max(0, t));

/** The distance between two segments. */
function segments(p: P, p2: P, q: P, q2: P): number {
  const u = sub(p2, p), v = sub(q2, q), w = sub(p, q), a = dot(u, u), e = dot(v, v), f = dot(v, w), c = dot(u, w), b = dot(u, v), k = a * e - b * b;
  if (a < 1e-12 || e < 1e-12) return Math.min(far(p, along(q, v, e < 1e-12 ? 0 : unit(f / e))), far(q, along(p, u, a < 1e-12 ? 0 : unit(-c / a))));
  let s = k > 1e-12 ? unit((b * f - c * e) / k) : 0, t = (b * s + f) / e;
  if (t < 0) { t = 0; s = unit(-c / a); } else if (t > 1) { t = 1; s = unit((b - c) / a); }
  return far(along(p, u, s), along(q, v, t));
}
/** The distance from a point to a triangle's inside, or Infinity when it lies beside it (an edge is nearer then). */
function over(p: P, [a, b, c]: P[], n: P): number {
  const l = Math.hypot(...n); if (l < 1e-12) return Infinity;
  for (const [x, y] of [[a, b], [b, c], [c, a]]) if (dot(cross(sub(y, x), sub(p, x)), n) < 0) return Infinity;
  return Math.abs(dot(sub(p, a), n)) / l;
}
/** Whether the segment p-q goes through the triangle. */
function through(p: P, q: P, [a, b, c]: P[], n: P): boolean {
  const d = dot(sub(p, a), n), e = dot(sub(q, a), n); if ((d > 0) === (e > 0) || d === e) return false;
  const x = along(p, sub(q, p), d / (d - e));
  return [[a, b], [b, c], [c, a]].every(([s, t]) => dot(cross(sub(t, s), sub(x, s)), n) >= 0);
}
const edges = (t: P[]): [P, P][] => [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]];
function triangles(s: P[], t: P[], enough: number): number {
  const n = cross(sub(s[1], s[0]), sub(s[2], s[0])), m = cross(sub(t[1], t[0]), sub(t[2], t[0])); let best = Infinity;
  for (const p of s) best = Math.min(best, over(p, t, m));
  for (const p of t) best = Math.min(best, over(p, s, n));
  for (const [p, q] of edges(s)) { if (through(p, q, t, m)) return 0; for (const [x, y] of edges(t)) best = Math.min(best, segments(p, q, x, y)); if (best <= enough) return best; }
  for (const [p, q] of edges(t)) if (through(p, q, s, n)) return 0;
  return best;
}
const apart = (a: { lo: P; hi: P }, b: { lo: P; hi: P }): number => Math.hypot(...[0, 1, 2].map((i) => Math.max(0, a.lo[i] - b.hi[i], b.lo[i] - a.hi[i])));
const boxOf = (points: P[]): { lo: P; hi: P } => ({ lo: [0, 1, 2].map((i) => points.reduce((m, p) => Math.min(m, p[i]), Infinity)) as P, hi: [0, 1, 2].map((i) => points.reduce((m, p) => Math.max(m, p[i]), -Infinity)) as P });
/** The distance between two parts; `enough` ends the search, `most` leaves out what is farther. */
function between(a: Part, b: Part, enough: number, most: number): number {
  let best = most; const boxes = b.tris.map(boxOf);
  for (const s of a.tris) {
    const box = boxOf(s); if (apart(box, b) >= best) continue;
    for (const [i, t] of b.tris.entries()) if (apart(box, boxes[i]) < best) { best = Math.min(best, triangles(s, t, enough)); if (best <= enough) return best; }
  }
  return best;
}

const materials = new MaterialLib();
/** A drawing to measure: a kit's `args` (metres) and, for one whose table turns or slides its parts by state, the def it is of. */
type Drawing = { shapes: KitShape[] };
type Def = MeshCtx['def'];
/** The parts of a kit's `args` as drawn in `state`, turned and slid as the page does, each by its place in `args.shapes`. */
export function partsOf(args: Drawing, state: Record<string, unknown>, def?: Def): Map<number, Part> {
  const parts = new Map<number, Part>(), whole = def && buildKit(args, { materials, state, tint: (_k, c) => c });
  const params = Object.fromEntries(Object.entries(def?.params ?? {}).map(([k, f]) => [k, (f as { default?: unknown }).default]));
  for (const [i, sh] of args.shapes.entries()) {
    if (sh.when && !kitWhen(sh.when, {}, state)) continue;
    const { when: _when, ...always } = sh, turns = sh.role && !KIT_OWN_PIVOT.has(sh.role) ? whole?.children.find((o) => o.userData.role === sh.role) : undefined;
    if (turns) always.pivot = turns.position.toArray(); // a part turns about the point all parts of its role share
    const root = buildKit({ ...args, shapes: [always] }, { materials, state, tint: (_k, c) => c }), tris: P[][] = [];
    if (def) applyLook(root, { entity: { id: 'hanging', def: def.name, state }, def: { ...def, components: def.components ?? {} }, args, baked: def.size, params, state, materials, preview: true } as unknown as MeshCtx);
    root.updateMatrixWorld(true);
    root.traverseVisible((o) => {
      const g = (o as THREE.Mesh).isMesh ? (o as THREE.Mesh).geometry : null; if (!g) return;
      const at = g.getAttribute('position'), v = new THREE.Vector3(), p = (k: number): P => { v.fromBufferAttribute(at, g.index ? g.index.getX(k) : k).applyMatrix4(o.matrixWorld); return [v.x, v.y, v.z]; };
      for (let k = 0; k + 2 < (g.index?.count ?? at.count); k += 3) tris.push([p(k), p(k + 1), p(k + 2)]);
    });
    const box = tris.length ? boxOf(tris.flat()) : null;
    if (box && far(box.lo, box.hi) > 0.005) parts.set(i, { tris, ...box }); // a part drawn at nothing (an empty bowl's food) is not seen
  }
  return parts;
}

/** The groups of parts of a drawing that touch neither the ground (`y` 0, as near as `near` metres) nor what stands on it.
 *  Of a drawing with no part on the ground (a lamp on a wall) the largest group is taken to be the one that is held. */
export function hanging(args: Drawing, state: Record<string, unknown> = {}, def?: Def, near = NEAR): Hanging[] {
  const parts = partsOf(args, state, def), ids = [...parts.keys()], group = new Map(ids.map((i) => [i, i]));
  const root = (i: number): number => { while (group.get(i) !== i) i = group.get(i)!; return i; };
  for (const [k, i] of ids.entries()) for (const j of ids.slice(k + 1)) {
    const a = parts.get(i)!, b = parts.get(j)!;
    if (root(i) !== root(j) && apart(a, b) <= near && between(a, b, near, near * 2) <= near) group.set(root(i), root(j));
  }
  const groups = new Map<number, number[]>(); for (const i of ids) groups.set(root(i), [...(groups.get(root(i)) ?? []), i]);
  const low = (g: number[]): number => Math.min(...g.map((i) => parts.get(i)!.lo[1])), all = [...groups.values()], size = (g: number[]): number => g.reduce((s, i) => { const p = parts.get(i)!; return s + Math.hypot(...sub(p.hi, p.lo)); }, 0);
  const on = all.filter((g) => low(g) <= near), stands = on.length ? on : all.sort((a, b) => size(b) - size(a)).slice(0, 1);
  return all.filter((g) => !stands.includes(g)).map((g) => ({ parts: g, above: low(g), gap: Math.min(...g.flatMap((i) => stands.flat().map((j) => between(parts.get(i)!, parts.get(j)!, near, 100)))) }));
}
