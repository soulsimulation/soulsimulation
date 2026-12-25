// #9942: rocks the world has strewn about, as real stone. The page lays them (a field of rocks is one thing to the world; it
// keeps no list of its stones, and nobody bumps into one), so each stays where it was, as large as it was, and turned as it
// was: only its shape and its material are others.
import * as THREE from 'three';
import { cellsFor, finish, rockWork } from './rock.ts';
import { bedsOf, layeredWork } from './layered.ts';
import { AROUND, CUTS, RockFeet, type Foot, type Placed } from './rock-foot.ts';
import type { GroundMap } from './map.ts';
import { hash, quiet, stoneMaterial } from './stones.ts';

/** `rock`: pieces of one outcrop share a number, and are of one stone. `lean`: tipped by so much, going down towards `over`. */
export type Part = { box: THREE.Box3; turn: number; middle: THREE.Vector2; rock?: number; lean?: number; over?: number; /** How far it reaches each way from its box's middle, level, `WAYS` round. */ reach?: Float32Array; };
const WAYS = 32;
function reachOf(count: number, at: (i: number) => readonly [number, number]): Float32Array {
  const far = new Float32Array(WAYS); for (let i = 0; i < count; i++) { const [a, b] = at(i); for (let k = 0; k < WAYS; k++) far[k] = Math.max(far[k], a * Math.cos(k / WAYS * Math.PI * 2) + b * Math.sin(k / WAYS * Math.PI * 2)); } return far;
}
/** From the middle to the outline that such reaches enclose. */
const outline = (reach: Float32Array, way: number) => { let far = Infinity; for (let k = 0; k < WAYS; k++) { const c = Math.cos(way - k / WAYS * Math.PI * 2); if (c > 0.1) far = Math.min(far, reach[k] / c); } return Math.max(1e-6, far); };
/** The separate bodies in one shape, each with the way it lies and its box in that frame. */
export function bodiesOf(geometry: THREE.BufferGeometry): Part[] {
  const p = geometry.attributes.position, index = geometry.index, at = new Map<string, number>(), up: number[] = [], id = new Int32Array(p.count), root = (a: number): number => { while (up[a] !== a) a = up[a] = up[up[a]]; return a; };
  for (let i = 0; i < p.count; i++) { const k = `${Math.round(p.getX(i) * 2000)},${Math.round(p.getY(i) * 2000)},${Math.round(p.getZ(i) * 2000)}`; let v = at.get(k); if (v === undefined) { v = up.length; up.push(v); at.set(k, v); } id[i] = v; }
  const corner = (k: number) => id[index ? index.getX(k) : k];
  for (let k = 0, n = index ? index.count : p.count; k + 2 < n; k += 3) { const a = root(corner(k)); up[root(corner(k + 1))] = a; up[root(corner(k + 2))] = a; }
  const parts = new Map<number, number[]>(); for (let i = 0; i < p.count; i++) { const r = root(id[i]); let l = parts.get(r); if (!l) parts.set(r, l = []); l.push(i); }
  const v = new THREE.Vector3();
  return [...parts.values()].filter((l) => l.length > 3).map((l) => {
    let x = 0, z = 0; for (const i of l) { x += p.getX(i); z += p.getZ(i); } x /= l.length; z /= l.length;
    let xx = 0, zz = 0, xz = 0; for (const i of l) { const a = p.getX(i) - x, b = p.getZ(i) - z; xx += a * a; zz += b * b; xz += a * b; }
    const turn = 0.5 * Math.atan2(2 * xz, xx - zz), c = Math.cos(turn), s = Math.sin(turn), box = new THREE.Box3();
    for (const i of l) { const a = p.getX(i) - x, b = p.getZ(i) - z; box.expandByPoint(v.set(a * c + b * s, p.getY(i), b * c - a * s)); }
    const mx = (box.min.x + box.max.x) / 2, mz = (box.min.z + box.max.z) / 2, reach = reachOf(l.length, (k) => { const a = p.getX(l[k]) - x, b = p.getZ(l[k]) - z; return [a * c + b * s - mx, b * c - a * s - mz]; });
    return { box, turn, middle: new THREE.Vector2(x, z), reach };
  });
}
/** An outcrop: what stands here as a slab is a bed of rock that has come apart. Its plates are of different size and
 *  thickness, none lies quite level or square over another, all of them reach into the ground; pieces that broke off lie at its foot. */
export function beds(parts: readonly Part[]): Part[] {
  return parts.flatMap((part, k) => {
    const b = part.box, h = b.max.y - b.min.y, w = b.max.x - b.min.x, d = b.max.z - b.min.z, r = (i: number, s: number) => hash(k * 31 + parts.length, i, s); if (h >= 0.55 * Math.min(w, d)) return [part];
    const thick = h / Math.min(w, d), n = thick < 0.12 ? 1 : thick < 0.25 ? 2 : 3, out: Part[] = [], first = r(0, 20) * Math.PI * 2;
    for (let i = 0; i < n; i++) { // the first is the widest and lies lowest; the others lean on it from different sides
      const share = i === 0 ? 0.86 + 0.12 * r(i, 21) : 0.40 + 0.28 * r(i, 21), long = i === 0 ? 0.80 + 0.18 * r(i, 22) : 0.46 + 0.34 * r(i, 22), side = first + i * (1.7 + r(i, 23)), off = i === 0 ? 0 : 0.9;
      const x = (b.min.x + b.max.x) / 2 + Math.cos(side) * w * (1 - share) / 2 * off, z = (b.min.z + b.max.z) / 2 + Math.sin(side) * d * (1 - long) / 2 * off;
      const top = b.min.y + h * (n === 1 ? 1 : i === 0 ? 0.42 + 0.16 * r(i, 24) : i === n - 1 ? 1 : 0.66 + 0.16 * r(i, 24)), deep = top - b.min.y; // down to the ground: a bed that ended in the air would hang there
      const lean = (0.02 + 0.08 * r(i, 26)) * Math.min(1, 0.35 + thick * 2.2);
      out.push({ box: new THREE.Box3(new THREE.Vector3(x - w * share / 2, top - deep, z - d * long / 2), new THREE.Vector3(x + w * share / 2, top, z + d * long / 2)), turn: part.turn + (r(i, 27) - 0.5) * 0.9, middle: part.middle, rock: k, lean, over: side + Math.PI });
    }
    const pieces = 3 + Math.floor(4 * r(1, 28));
    for (let i = 0; i < pieces; i++) { // more on the side it broke towards
      const a = first + (r(i, 29) - 0.5) * 4.2, size = Math.min(w, d) * (0.05 + 0.12 * r(i, 30) ** 2), far = 0.42 + 0.14 * r(i, 31), x = (b.min.x + b.max.x) / 2 + Math.cos(a) * w * far, z = (b.min.z + b.max.z) / 2 + Math.sin(a) * d * far, y = b.min.y + h * 0.31;
      out.push({ box: new THREE.Box3(new THREE.Vector3(x - size, y - size * 0.7, z - size * (0.6 + 0.4 * r(i, 32))), new THREE.Vector3(x + size, y + size * (0.35 + 0.5 * r(i, 33)), z + size * (0.6 + 0.4 * r(i, 32)))), turn: part.turn, middle: part.middle, rock: k, lean: 0.5 * r(i, 34), over: 6.28 * r(i, 35) });
    }
    return out;
  });
}
/** The same bodies, broken from rock. `most`: triangles to spend; the larger a body, the finer. `alone`: a number of its own for a
 *  rock that the world has placed singly: people walk round it, so it reaches as far each way as it did, and breaks as no other.
 *  `inset`: metres it is drawn smaller all round, for a coarse shape that casts the shadow of a finer one and must not shade it. */
export const restone = (geometry: THREE.BufferGeometry, palette: readonly THREE.Color[], most: number, alone?: number, inset = 0): THREE.BufferGeometry => finish(restoneWork(geometry, palette, most, alone, inset));
/** Seen from a frame turned by `by`: how far it reaches each way. */
const turned = (reach: Float32Array, by: number) => Float32Array.from(reach, (_, k) => { const at = ((k + by / (Math.PI * 2) * WAYS) % WAYS + WAYS) % WAYS, i = Math.floor(at); return reach[i % WAYS] + (reach[(i + 1) % WAYS] - reach[i % WAYS]) * (at - i); });
/** The middle of a body's box, from above. */
const centre = (p: Part) => { const x = (p.box.min.x + p.box.max.x) / 2, z = (p.box.min.z + p.box.max.z) / 2, c = Math.cos(p.turn), s = Math.sin(p.turn); return [p.middle.x + x * c - z * s, p.middle.y + x * s + z * c]; };
/** How long they are together, the longest way. */
const lengthOf = (parts: readonly Part[]) => {
  const far = new Float32Array(WAYS).fill(-Infinity); for (const p of parts) { const [x, z] = centre(p), its = p.reach && turned(p.reach, -p.turn); if (its) for (let k = 0; k < WAYS; k++) far[k] = Math.max(far[k], x * Math.cos(k / WAYS * Math.PI * 2) + z * Math.sin(k / WAYS * Math.PI * 2) + its[k]); }
  let long = 0; for (let k = 0; k < WAYS / 2; k++) long = Math.max(long, far[k] + far[k + WAYS / 2]); return long;
};
/** Metres between two blocks that are one rock. */
const NEAR_BY = 0.5;
/** Blocks that touch, or stand with a narrow gap, are one rock: it reaches as far each way as they did together, and is as high as the
 *  highest. Drawn as two they would stand there like gateposts, and with a cleft between them like cut stone. */
export function together(parts: readonly Part[]): Part[] {
  const wide = (p: Part) => (p.box.max.x - p.box.min.x) * (p.box.max.z - p.box.min.z), out: Part[] = [];
  for (const p of [...parts].sort((a, b) => wide(b) - wide(a))) {
    const [bx, bz] = centre(p), its = p.reach && turned(p.reach, -p.turn), a = its && out.find((o) => { if (!o.reach) return false; const [ax, az] = centre(o), k = Math.round((Math.atan2(bz - az, bx - ax) / (Math.PI * 2) + 1) * WAYS); return Math.hypot(bx - ax, bz - az) - turned(o.reach, -o.turn)[k % WAYS] - its[(k + WAYS / 2) % WAYS] < NEAR_BY; });
    if (!a || !its) { out.push(p); continue; }
    // what a string round both would hold, seen from the middle of that
    const [ax, az] = centre(a), dx = bx - ax, dz = bz - az, whole = turned(a.reach!, -a.turn).map((v, k) => { const t = k / WAYS * Math.PI * 2; return Math.max(v, dx * Math.cos(t) + dz * Math.sin(t) + its[k]); });
    const x0 = -whole[WAYS / 2], x1 = whole[0], z0 = -whole[WAYS * 3 / 4], z1 = whole[WAYS / 4], X = (x0 + x1) / 2, Z = (z0 + z1) / 2;
    a.turn = 0; a.middle.set(ax, az); a.box.min.set(x0, Math.min(a.box.min.y, p.box.min.y), z0); a.box.max.set(x1, Math.max(a.box.max.y, p.box.max.y), z1); a.reach = whole.map((v, k) => { const t = k / WAYS * Math.PI * 2; return v - X * Math.cos(t) - Z * Math.sin(t); });
  }
  return out;
}
/** How far a body's own face stands out `AROUND` ways from (x, z), where it is cut level at `y`: its dents too, or the sand would keep
 *  away from them. Null: there is nothing to lay sand against. */
export function faceOf(pos: ArrayLike<number>, index: ArrayLike<number>, first: number, x: number, y: number, z: number): number[] | null {
  const out: number[] = Array(AROUND).fill(0);
  for (let t = 0; t < index.length; t += 3) {
    let ax = 0, az = 0, met = 0;
    for (let k = 0; k < 3; k++) {
      const a = (first + index[t + k]) * 3, b = (first + index[t + (k + 1) % 3]) * 3, p = pos[a + 1] - y, q = pos[b + 1] - y; if (p < 0 === q < 0) continue;
      const s = p / (p - q), bx = pos[a] + (pos[b] - pos[a]) * s - x, bz = pos[a + 2] + (pos[b + 2] - pos[a + 2]) * s - z; if (!met++) { ax = bx; az = bz; continue; }
      const turn = AROUND / (Math.PI * 2), from = Math.atan2(az, ax) * turn; let to = Math.atan2(bz, bx) * turn; if (to - from > AROUND / 2) to -= AROUND; else if (from - to > AROUND / 2) to += AROUND;
      for (let w = Math.ceil(Math.min(from, to)); w <= Math.max(from, to); w++) { const c = Math.cos(w / turn), e = Math.sin(w / turn), way = (w + 2 * AROUND) % AROUND, all = (bx - ax) * e - (bz - az) * c, far = Math.abs(all) < 1e-9 ? Math.hypot(ax, az) : (az * bx - ax * bz) / all; out[way] = Math.max(out[way], far); }
    }
  }
  if (out.filter((v) => v > 0.05).length < AROUND / 2) return null;
  for (let k = 0; k < AROUND; k++) if (out[k] <= 0.05) { let a = 1, b = 1; while (out[(k + AROUND - a) % AROUND] <= 0.05) a++; while (out[(k + b) % AROUND] <= 0.05) b++; const p = out[(k + AROUND - a) % AROUND]; out[k] = p + (out[(k + b) % AROUND] - p) * a / (a + b); }
  return out.map((r, k) => Math.min(r, 1.3 * Math.max(out[(k + 1) % AROUND], out[(k + AROUND - 1) % AROUND]))); // no single splinter
}
/** The same a row at a time, for a frame that has little time. */
function* restoneWork(geometry: THREE.BufferGeometry, palette: readonly THREE.Color[], most: number, alone: number | undefined, inset: number): Generator<void, THREE.BufferGeometry> {
  // as wide at the ground as anywhere, and deeper than it was, so that it lies in the sand and not on it. The thin plates that lie on
  // some are left out: broken anew they would be blades that hang there. Of a thin one on the ground nobody walks round a single rock's
  const bodies = bodiesOf(geometry), floor = Math.min(...bodies.map((b) => b.box.min.y)), high = Math.max(...bodies.map((b) => b.box.max.y)) - floor;
  let stand = bodies.filter(({ box: b }) => { const h = b.max.y - b.min.y, thin = h < 0.4 * Math.min(b.max.x - b.min.x, b.max.z - b.min.z); if (alone !== undefined && b.min.y - floor > 0.3 * high) return false; return !thin || (h > 0.25 && alone !== undefined) || (alone === undefined && b.min.y - floor < Math.min(0.12, 0.2 * high)); });
  // rock that broke long ago lies: a block of a group is no taller than about half its length, and a single one no taller than half the
  // whole rock's, a third of which is in the ground. It is drawn lower than what the world has there, never wider: nobody meets what isn't seen
  // but above it, where nobody stands
  let whole = 0; if (alone !== undefined && stand.length) {
    stand = together(stand);
    const tallest = (0.29 + 0.08 * hash(alone, 5, 91)) * lengthOf(stand), top = Math.max(...stand.map((p) => p.box.max.y)) - floor; if (top > tallest) for (const { box: b } of stand) b.max.y = floor + (b.max.y - floor) * tallest / top;
    whole = Math.max(...stand.map((p) => p.box.max.y)) - floor;
  }
  const stone = 100 + (alone ?? 0) * 17; if (alone !== undefined && whole) for (const { box: b } of stand) { const ends = bedsOf(stone, whole); b.max.y = floor + Math.max(ends[0], ...ends.filter((v) => v <= 1.12 * (b.max.y - floor))); } // a piece ends where a bed does
  const deep = (stand.length ? stand : bodies).map((p, k) => { const b = p.box, w = b.max.x - b.min.x, d = b.max.z - b.min.z; if (alone !== undefined) b.min.y = floor; else if (b.max.y - b.min.y > 0.45 * Math.min(w, d)) b.max.y = Math.min(b.max.y, b.min.y + Math.max(0.45 * Math.min(w, d), (0.42 + 0.18 * hash(k, 5, 91)) * Math.max(w, d))); p.box.min.y -= 0.45 * (p.box.max.y - p.box.min.y); return p; }), parts = alone === undefined ? beds(deep) : deep, size = new THREE.Vector3();
  // the larger a body, the more of the triangles are its own
  const share = parts.map((p) => { p.box.getSize(size); return Math.max(size.x, size.y, size.z) ** 1.6; }), all = share.reduce((a, b) => a + b, 0), cells = share.map((v) => Math.min(64, cellsFor(most * v / all, inset ? 4 : 6)));
  const pos: number[] = [], normal: number[] = [], own: number[] = [], kind: number[] = [], colour: number[] = [], index: number[] = [], feet: Foot[] = [], pieces: [number, number, number][] = [], mid = new THREE.Vector3(), scale = new THREE.Vector3(), n = new THREE.Vector3(), c = new THREE.Color(), from = new THREE.Vector3(), step = new THREE.Vector3(), tip = new THREE.Quaternion(), hinge = new THREE.Vector3();
  for (const [k, part] of parts.entries()) {
    part.box.getSize(size); part.box.getCenter(mid); const flat = size.y < 0.5 * Math.min(size.x, size.z), laid = alone !== undefined && !!part.reach && whole > 0, g = laid ? yield* layeredWork(stone, { reach: part.reach!, top: part.box.max.y - mid.y, ground: floor - mid.y, deep: size.y / 2, whole }, most * share[k] / all) : yield* rockWork(100 + k * 7 + parts.length + (alone ?? 0) * 17, size, cells[k], flat, alone === undefined ? 2.5 : 0.3, alone === undefined), before = pos.length / 3; for (const i of g.index!.array) index.push(before + i);
    g.boundingBox!.getCenter(from); g.boundingBox!.getSize(scale); scale.set(size.x / scale.x, size.y / scale.y, size.z / scale.z); if (laid) { from.set(0, 0, 0); scale.set(1, 1, 1); }
    const co = Math.cos(part.turn), si = Math.sin(part.turn), p = g.attributes.position, q = g.attributes.normal, back = g.attributes.hollow, rock = (part.rock === undefined ? k + 50 : 9 + parts.length) + (alone ?? 0) * 5, // one outcrop, one stone
      r = hash(rock, 3, 5), t = 0.8 * hash(rock, 3, 6) + 0.2 * hash(k, 3, 7), even = Math.min(0.16, Math.cbrt(size.x * size.y * size.z)); // its skin is as fine on a boulder as on a stone
    if (palette.length) c.copy(palette[Math.min(palette.length - 1, Math.floor(r ** 1.4 * palette.length))]).multiplyScalar(0.85 + 0.45 * t); else c.setRGB(0.2, 0.16, 0.13);
    // one that people stand before is never coal: darker than sand, no darker than a bed's soil, and a warm grey
    if (alone !== undefined) { c.multiplyScalar(1 / Math.max(0.02, 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b)); c.setRGB(0.4 * c.r + 0.66, 0.4 * c.g + 0.591, 0.4 * c.b + 0.522).multiplyScalar(0.225 + 0.03 * t); }
    tip.setFromAxisAngle(hinge.set(Math.sin(part.over ?? 0), 0, -Math.cos(part.over ?? 0)), part.lean ?? 0);
    // its outline from above laid on the one it had, by what stands out of the sand
    const now = laid || alone === undefined || !part.reach ? null : reachOf(p.count, (i) => (p.getY(i) - from.y) * scale.y < -0.19 * size.y ? [0, 0] : [(p.getX(i) - from.x) * scale.x, (p.getZ(i) - from.z) * scale.z]);
    // a little inside it, because the outline is known only `WAYS` round and a corner may stand between two; evenly from side to side: what one splinter reaches farther must not draw a rib down the whole rock
    const to = now && now.map((_, i) => { const way = i / now.length * Math.PI * 2; return outline(part.reach!, way) / Math.max(0.05, outline(now, way)); });
    let by = to; for (let t = 0; by && t < 2; t++) by = by.map((v, i, all) => 0.5 * v + 0.25 * (all[(i + 1) % all.length] + all[(i + all.length - 1) % all.length])); if (by) { const over = Math.max(1, ...by.map((v, i) => v / to![i])); by = by.map((v) => 0.95 * v / over); }
    const fit = (a: number, b: number) => { if (!by) return 1; const at = (Math.atan2(b, a) / (Math.PI * 2) + 1) % 1 * by.length, i = Math.floor(at) % by.length; return by[i] + (by[(i + 1) % by.length] - by[i]) * (at - Math.floor(at)); };
    for (let i = 0; i < p.count; i++) {
      step.fromBufferAttribute(p, i).sub(from).multiply(scale); const as = fit(step.x, step.z); step.x *= as; step.z *= as; own.push(step.x / even, step.y / even, step.z / even); step.applyQuaternion(tip); n.fromBufferAttribute(q, i).divide(scale).normalize().applyQuaternion(tip);
      pos.push(part.middle.x + (step.x + mid.x) * co - (step.z + mid.z) * si, step.y + mid.y, part.middle.y + (step.x + mid.x) * si + (step.z + mid.z) * co);
      const nx = n.x * co - n.z * si, nz = n.x * si + n.z * co; normal.push(nx, n.y, nz); if (inset) { const o = pos.length - 3; pos[o] -= nx * inset; pos[o + 1] -= n.y * inset; pos[o + 2] -= nz * inset; } kind.push(r, t, step.y + mid.y - floor, back.getX(i)); colour.push(c.r, c.g, c.b);
    }
    pieces.push([before, pos.length / 3, floor]);
    // where sand lies against it: what stands on the ground and is no plate
    if (Math.max(size.x, size.z) > 0.45 && size.y > 0.3 && !part.lean) {
      const x = part.middle.x + mid.x * co - mid.z * si, z = part.middle.y + mid.x * si + mid.z * co, rings = CUTS.flatMap((y) => { const reach = faceOf(pos, g.index!.array, before, x, y, z); return reach ? [{ y, reach }] : []; });
      if (rings.length) feet.push({ x, z, reach: rings.reduce((a, b) => Math.abs(b.y) < Math.abs(a.y) ? b : a).reach, rings, open: alone === undefined });
    }
    g.dispose(); yield;
  }
  const out = new THREE.BufferGeometry(), set = (name: string, of: number[], by: number) => out.setAttribute(name, new THREE.Float32BufferAttribute(of, by));
  set('position', pos, 3); set('normal', normal, 3); set('stoneOwn', own, 3); set('stoneKind', kind, 4); set('color', colour, 3); out.setIndex(index);
  out.userData.feet = feet; out.userData.pieces = pieces; out.computeBoundingBox(); out.computeBoundingSphere(); return out;
}

/** A number for a rock that is a thing of its own in the world, from where it stands; none for a field of them. Its place is worked out
 *  here: a mesh that has not been drawn yet does not have it, and would be another shape on another visit. */
const single = (mesh: THREE.Mesh) => { if ((mesh as THREE.InstancedMesh).isInstancedMesh || mesh.userData.scatter) return undefined; mesh.updateWorldMatrix(true, false); const { elements: e } = mesh.matrixWorld; return 1 + Math.floor(997 * hash(Math.round(e[12] * 4), Math.round(e[14] * 4), 77)); };
const one = new THREE.Matrix4(), where = new THREE.Vector3();
type Swapped = { mesh: THREE.Mesh; geometry: THREE.BufferGeometry; material: THREE.Material | THREE.Material[]; /** Where it lay when that was last looked at. */ lay?: number[] };
/** Has the world moved it, or one of its copies, since the last time this was asked? */
function moved(s: Swapped): boolean {
  const { elements: e } = s.mesh.matrixWorld, pool = s.mesh as THREE.InstancedMesh, lay = pool.isInstancedMesh ? [pool.instanceMatrix.version, pool.count, e[12], e[13], e[14]] : [e[0], e[5], e[12], e[13], e[14]], was = s.lay;
  s.lay = lay; return !!was && lay.some((v, i) => v !== was[i]);
}
/** The same stones for far away: of each that counts a block of five sides, as wide, as high and as light as `geometry` has it there. */
export function coarse(geometry: THREE.BufferGeometry): THREE.BufferGeometry {
  const from = geometry.attributes, p = from.position, q = from.normal, index = geometry.index!, pieces = geometry.userData.pieces as readonly [number, number, number][], names = ['position', 'normal', 'stoneOwn', 'stoneKind', 'color'], out = names.map(() => [] as number[]), faces: number[] = [];
  const size = pieces.map(([a, b, floor]) => { let high = 0, x0 = Infinity, x1 = -Infinity, z0 = Infinity, z1 = -Infinity; for (let i = a; i < b; i++) { high = Math.max(high, p.getY(i) - floor); if (p.getY(i) < floor) continue; x0 = Math.min(x0, p.getX(i)); x1 = Math.max(x1, p.getX(i)); z0 = Math.min(z0, p.getZ(i)); z1 = Math.max(z1, p.getZ(i)); } return { high, wide: Math.max(x1 - x0, z1 - z0) }; }), most = Math.max(...size.map((s) => s.high * s.wide));
  const A = new THREE.Vector3(), B = new THREE.Vector3(), C = new THREE.Vector3(), n = new THREE.Vector3();
  pieces.forEach(([a, b, floor], k) => {
    const { high } = size[k]; if (!(high * size[k].wide > COUNTS * most)) return; let x = 0, z = 0; for (let i = a; i < b; i++) { x += p.getX(i) / (b - a); z += p.getZ(i) / (b - a); }
    // the light on each side, and on top, is what all of the finer shape's faces there have together
    const light = Array.from({ length: FAR_SIDES + 1 }, () => new THREE.Vector3()), side = (vx: number, vz: number) => (Math.round(Math.atan2(vz, vx) / (Math.PI * 2) * FAR_SIDES - 0.5) + FAR_SIDES) % FAR_SIDES;
    for (let t = 0; t < index.count; t += 3) { const i = index.getX(t); if (i < a || i >= b) continue; const j = index.getX(t + 1), l = index.getX(t + 2); A.fromBufferAttribute(p, i); B.fromBufferAttribute(p, j); C.fromBufferAttribute(p, l); if (Math.max(A.y, B.y, C.y) < floor) continue; const area = n.subVectors(B, A).cross(C.clone().sub(A)).length(); n.fromBufferAttribute(q, i).add(A.fromBufferAttribute(q, j)).add(A.fromBufferAttribute(q, l)).normalize(); light[n.y > 0.7 ? FAR_SIDES : side(n.x, n.z)].addScaledVector(n, area); }
    // its corners: cuts through it near the foot and near the top, each made a five-sided one of the same area
    const cut = (at: number) => {
      const line: number[][] = []; for (let t = 0; t < index.count; t += 3) { const c = [0, 1, 2].map((e) => index.getX(t + e)); if (c[0] < a || c[0] >= b) continue; for (let e = 0; e < 3; e++) { const u = c[e], v = c[(e + 1) % 3], h = p.getY(u) - floor - at * high, g = p.getY(v) - floor - at * high; if (h < 0 === g < 0) continue; const w = h / (h - g); line.push([p.getX(u) + w * (p.getX(v) - p.getX(u)), p.getZ(u) + w * (p.getZ(v) - p.getZ(u))]); } }
      const round = Array.from({ length: 6 * FAR_SIDES }, (_, w) => { const c = Math.cos(w / 3 / FAR_SIDES * Math.PI), s = Math.sin(w / 3 / FAR_SIDES * Math.PI); return line.reduce((far, q) => q[0] * c + q[1] * s > far[0] * c + far[1] * s ? q : far, line[0] ?? [x, z]); }), five = round.filter((_, w) => w % 6 === 0);
      const area = (r: number[][]) => r.reduce((sum, q, w) => { const n = r[(w + 1) % r.length]; return sum + q[0] * n[1] - n[0] * q[1]; }, 0) / 2, mid = [0, 1].map((e) => round.reduce((sum, q) => sum + q[e], 0) / round.length), whole = area(round), size = Math.sqrt(whole / Math.PI);
      // half way to a regular one: else two corners often fall on the same point
      const own = five.map((q, w) => { const way = w / FAR_SIDES * Math.PI * 2, on = [mid[0] + Math.cos(way) * size, mid[1] + Math.sin(way) * size]; return [0, 1].map((e) => (q[e] + on[e]) / 2); }), wider = Math.sqrt(whole / Math.max(1e-9, area(own)));
      return own.map((q) => [0, 1].map((e) => mid[e] + (q[e] - mid[e]) * wider));
    };
    const foot = cut(0.2), top = cut(0.75), nearest = (q: number[], h: number) => { let best = a, far = Infinity; for (let i = a; i < b; i++) { const d = (p.getX(i) - q[0]) ** 2 + (p.getZ(i) - q[1]) ** 2 + (p.getY(i) - h) ** 2; if (d < far) { far = d; best = i; } } return best; };
    const put = (w: number, down: boolean, l: THREE.Vector3) => { const q = (down ? foot : top)[w], h = floor + (down ? -0.45 : 0.94) * high, i = nearest(q, floor + (down ? 0.2 : 0.8) * high); names.forEach((name, c) => { const v = from[name]; for (let e = 0; e < v.itemSize; e++) out[c].push(v.getComponent(i, e)); }); const at = out[0].length - 3; out[0].splice(at, 3, q[0], h, q[1]); out[1].splice(at, 3, l.x, l.y, l.z); out[3][out[3].length - 1] = 0; return at / 3; };
    light[FAR_SIDES].y += 1e-6; light.forEach((l, w) => { if (l.lengthSq() < 1e-10) l.set(Math.cos((w + 0.5) / FAR_SIDES * Math.PI * 2), 0.3, Math.sin((w + 0.5) / FAR_SIDES * Math.PI * 2)); l.normalize(); });
    for (let w = 0; w < FAR_SIDES; w++) { const v = (w + 1) % FAR_SIDES, l = light[w], f = put(w, true, l), g = put(v, true, l), t = put(w, false, l), u = put(v, false, l); faces.push(f, t, g, g, t, u); }
    const lid = top.map((_, w) => put(w, false, light[FAR_SIDES])); for (let w = 1; w + 1 < FAR_SIDES; w++) faces.push(lid[0], lid[w + 1], lid[w]);
  });
  const g = new THREE.BufferGeometry(); names.forEach((name, c) => g.setAttribute(name, new THREE.Float32BufferAttribute(out[c], from[name].itemSize))); g.setIndex(faces); g.computeBoundingBox(); g.computeBoundingSphere(); return g;
}
/** Sides of such a block; and what is smaller than this share of the largest, by height times width, isn't seen from there. */
const FAR_SIDES = 5, COUNTS = 0.2;
/** A copy goes over into its coarse shape where it stands about this high in the picture: points of 1080 at a lens of 45 degrees. */
const FAR_POINTS = 4, LENS = 540 / Math.tan(Math.PI / 8);
/** Each copy has a distance of its own to change its shape at, this much nearer or farther: else a ring would walk with the viewer. */
const SPREAD = 0.2;
/** Copies nearer than this are drawn in a finer shape; triangles for one. */
const NEAR = 26, FINE = 9000, INSET = 0.025;
/** Triangles for a rock that the world has placed singly; and metres within which sand is laid against rocks. */
const SINGLE = 4000, SANDY = 30;
/** Triangles for a copy that is not near, of `count` whose largest body is `large` metres long. The sun's map draws each once more. */
export const farTriangles = (count: number, large: number) => Math.min(2000, Math.max(40000 / Math.max(1, count), 130 * large ** 1.5));
/** A pool of the world's as the picture has it: its copies near, not so near and far, each in one of three meshes. `of`: which. `known`: of what state of the pool. */
type Shown = { pool: THREE.InstancedMesh; meshes: (THREE.InstancedMesh | null)[]; of: Int8Array; known: string };
/** The pool itself only throws the shadows, all of them in one shape. For any other material than its stone it is as ever. */
const none = new WeakMap<THREE.Object3D, number>();
const hide: THREE.Object3D['onBeforeRender'] = function (this: THREE.Object3D, _r, _s, _c, _g, material) { if (material.name !== STREWN) return; const pool = this as THREE.InstancedMesh; none.set(pool, pool.count); pool.count = 0; };
const show: THREE.Object3D['onAfterRender'] = function (this: THREE.Object3D) { const n = none.get(this); if (n === undefined) return; none.delete(this); (this as THREE.InstancedMesh).count = n; };
const unhook = (pool: THREE.Object3D) => { if (pool.onBeforeRender === hide) delete (pool as Partial<THREE.Object3D>).onBeforeRender; if (pool.onAfterRender === show) delete (pool as Partial<THREE.Object3D>).onAfterRender; };
const STREWN = 'look ground strewn';
const inView = (o: THREE.Object3D | null): boolean => !o || o.visible && inView(o.parent);
/** Gives strewn rocks their stone, and takes it back. Works on what a mesh wears, so pools and single fields are alike. */
export class Strewn {
  private swapped: Swapped[] = [];
  private shapes = new Map<THREE.BufferGeometry, THREE.BufferGeometry>();
  private readonly eye = new THREE.Vector3(1e9, 0, 0); private lens = 0; private anew = true;
  private readonly stone = stoneMaterial(0);
  private shown: Shown[] = [];
  /** Of a pool's shape: the finer one and the coarse. */
  private readonly others = new Map<THREE.BufferGeometry, readonly [THREE.BufferGeometry, THREE.BufferGeometry]>();
  private readonly feet = new RockFeet(); private placed: Placed[] = [];
  readonly group = new THREE.Group();
  private readonly unseen = new THREE.MeshBasicMaterial({ visible: false });
  private made = '';
  /** Goes up when a thing the page may have merged into a copy was exchanged, or given back. */
  exchanged = 0;
  constructor() { this.cast(true); this.stone.vertexColors = true; this.stone.name = STREWN; this.group.name = STREWN; this.group.userData.lookGround = true; this.group.userData.cameraTransparent = true; this.unseen.name = 'look ground left out'; }
  /** A closed body throws its shadow with the side the sun sees: with the far one, light shone in under its foot, and its shaded side was dotted. */
  cast(sunSide: boolean) { this.stone.shadowSide = sunSide ? THREE.FrontSide : null; }
  private wear(mesh: THREE.Mesh, geometry: THREE.BufferGeometry, material: THREE.Material) { if (!(mesh as THREE.InstancedMesh).isInstancedMesh) this.exchanged++; this.swapped.push({ mesh, geometry: mesh.geometry, material: mesh.material }); mesh.geometry = geometry; mesh.material = material; }
  /** `key`: another one starts afresh. `rocks`: to be stone; `leave`: drawings of what the ground now makes by itself. */
  /** One new shape is broken at a time, until `until`; true while some are left. */
  dress(rocks: readonly THREE.Mesh[], leave: readonly THREE.Mesh[], colours: readonly string[], key = '', until = Infinity): boolean {
    if (this.made !== `${key}|${colours}`) { this.undress(); this.made = `${key}|${colours}`; }
    this.swapped = this.swapped.filter((s) => s.mesh.parent && (s.mesh.material === this.stone || s.mesh.material === this.unseen));
    const palette = colours.map((c) => new THREE.Color(c)); let left = 0;
    for (const mesh of rocks) {
      if (mesh.material === this.stone) continue;
      const g = mesh.geometry, pool = (mesh as THREE.InstancedMesh).isInstancedMesh; let now = this.shapes.get(g);
      if (!now) {
        if (left++ || this.work && this.work.of !== g && rocks.some((r) => r.geometry === this.work!.of)) { left++; continue; }
        if (this.work?.of !== g) this.work = { of: g, rows: this.broken(g, palette, pool ? (mesh as THREE.InstancedMesh).count : 0, single(mesh)) };
        let s = this.work.rows.next(); while (!s.done && performance.now() < until) s = this.work.rows.next(); if (!s.done) continue;
        this.work = null; left--; this.shapes.set(g, now = s.value[0]); if (s.value[1]) this.others.set(now, [s.value[1], coarse(now)]);
      }
      this.wear(mesh, now, this.stone); this.anew = true;
    }
    for (const mesh of leave) if (mesh.material !== this.unseen) this.wear(mesh, mesh.geometry, this.unseen);
    return left > 0;
  }
  private work: { of: THREE.BufferGeometry; rows: Generator<void, [THREE.BufferGeometry, THREE.BufferGeometry | null]> } | null = null;
  /** The shape for `count` copies, and the finer one for those near the camera; 0: a rock by itself has one. */
  private *broken(g: THREE.BufferGeometry, palette: readonly THREE.Color[], count: number, alone: number | undefined): Generator<void, [THREE.BufferGeometry, THREE.BufferGeometry | null]> {
    const was = (g.index ? g.index.count : g.attributes.position.count) / 3; if (!count) return [yield* restoneWork(g, palette, Math.max(was, SINGLE), alone, 0), null];
    const large = Math.max(...bodiesOf(g).map(({ box }) => Math.max(box.max.x - box.min.x, box.max.z - box.min.z))); // what is large is seen from far
    return [yield* restoneWork(g, palette, farTriangles(count, large), undefined, INSET), yield* restoneWork(g, palette, Math.max(was, FINE), undefined, 0)];
  }
  /** Which copy is drawn in which shape, seen from `eye`. `lens`: points of 1080 that a metre has at a distance of one. It is asked again
   *  after a few metres, when `again`, and in the same frame in which the world moves one: else a stone that is carried off would still lie there. */
  nearest(eye: THREE.Vector3, again: boolean, lens = LENS) {
    for (const s of this.swapped) if (moved(s)) again = true;
    for (const s of this.shown) { const on = s.pool.parent !== null && s.pool.material === this.stone && inView(s.pool); for (const m of s.meshes) if (m) m.visible = on && m.count > 0; }
    if (!again && !this.anew && this.eye.distanceTo(eye) < 3 && Math.abs(lens / this.lens - 1) < 0.1) return;
    this.anew = false; this.eye.copy(eye); this.lens = lens; this.placed = []; this.shown = this.shown.filter((s) => { if (s.pool.parent && s.pool.material === this.stone) return true; this.drop(s); return false; });
    for (const { mesh } of this.swapped) {
      if (mesh.material !== this.stone) continue;
      if (!(mesh as THREE.InstancedMesh).isInstancedMesh) { const own = mesh.geometry.userData.feet as Foot[] | undefined; if (own?.length && where.setFromMatrixPosition(mesh.matrixWorld).distanceTo(eye) < SANDY) this.placed.push({ feet: own, matrix: mesh.matrixWorld.clone() }); continue; }
      const pool = mesh as THREE.InstancedMesh, others = this.others.get(pool.geometry); if (!others) continue;
      let s = this.shown.find((x) => x.pool === pool); if (!s) this.shown.push(s = { pool, meshes: [null, null, null], of: new Int8Array(0), known: '' });
      const lie = pool.instanceMatrix.array, n = pool.count, high = (pool.geometry.boundingBox!.max.y) * this.lens / FAR_POINTS, of = new Int8Array(n).fill(-1), state = `${pool.instanceMatrix.version} ${pool.matrixWorld.elements}`; let same = s.known === state && s.of.length === n; const were = s.of;
      for (let i = 0; i < n; i++) {
        const k = i * 16, tall = Math.hypot(lie[k + 4], lie[k + 5], lie[k + 6]); if (tall > 0) { const own = 1 - SPREAD + 2 * SPREAD * hash(Math.round(lie[k + 12] * 8), Math.round(lie[k + 14] * 8), 83), far = where.fromArray(lie, k + 12).applyMatrix4(pool.matrixWorld).distanceTo(eye) / own; of[i] = far < NEAR ? 0 : far < high * tall ? 1 : 2; }
        if (of[i] === 0) this.placed.push({ feet: others[0].userData.feet, matrix: new THREE.Matrix4().multiplyMatrices(pool.matrixWorld, one.fromArray(lie, k)) }); if (same && of[i] !== were[i]) same = false;
      }
      if (same) continue; s.known = state; s.of = of; for (let k = 0; k < 3; k++) this.fill(s, k, k === 1 ? pool.geometry : others[k / 2]);
      if (pool.onBeforeRender !== hide) { pool.onBeforeRender = hide; pool.onAfterRender = show; }
    }
    const off = (p: Placed) => Math.hypot(p.matrix.elements[12] - eye.x, p.matrix.elements[14] - eye.z); this.placed.sort((p, q) => off(p) - off(q)); // sand is laid at the nearest first
  }
  /** The mesh of all copies that are drawn in shape `k`. */
  private fill(s: Shown, k: number, shape: THREE.BufferGeometry) {
    const lie = s.pool.instanceMatrix.array; let m = s.meshes[k], n = 0; for (const o of s.of) if (o === k) n++;
    if (m && m.instanceMatrix.count < n) { m.removeFromParent(); m.dispose(); m = s.meshes[k] = null; }
    if (!m) { if (!n) return; m = s.meshes[k] = new THREE.InstancedMesh(shape, this.stone, Math.min(s.of.length, Math.max(8, n * 2))); quiet(m, `${STREWN} ${['near', 'middle', 'far'][k]}`); m.frustumCulled = true; m.matrixAutoUpdate = false; this.group.add(m); }
    const to = m.instanceMatrix.array; let at = 0; for (let i = 0; i < s.of.length; i++) if (s.of[i] === k) { for (let e = 0; e < 16; e++) to[at + e] = lie[i * 16 + e]; at += 16; }
    m.matrix.copy(s.pool.matrixWorld); m.count = n; m.visible = n > 0 && inView(s.pool); m.instanceMatrix.clearUpdateRanges(); m.instanceMatrix.addUpdateRange(0, n * 16); m.instanceMatrix.needsUpdate = true; m.boundingSphere = null;
  }
  private drop(s: Shown) { unhook(s.pool); for (const m of s.meshes) if (m) { m.removeFromParent(); m.dispose(); } }
  /** Sand at the feet of those that are near; `sand`: what the ground wears. */
  sandAt(map: GroundMap, wind: number, sand: THREE.Material | null, until = Infinity) { this.feet.update(this.group, this.placed, map, wind, sand, until); }
  /** A pool made meanwhile from a dressed field wears the stone too: `scene` finds those. */
  undress(scene?: THREE.Object3D) {
    const back = new Map(this.swapped.map((s) => [`${s.mesh.geometry.uuid}`, s]));
    for (const { mesh, geometry, material } of this.swapped) if (mesh.material === this.stone || mesh.material === this.unseen) { mesh.geometry = geometry; mesh.material = material; if (!(mesh as THREE.InstancedMesh).isInstancedMesh) this.exchanged++; }
    scene?.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && (m.material === this.stone || m.material === this.unseen)) { const s = back.get(m.geometry.uuid); if (s) { m.geometry = s.geometry; m.material = s.material; } } });
    for (const s of this.shown) this.drop(s); this.shown = []; this.placed = []; this.feet.dispose(); this.anew = true;
    this.swapped = []; this.work = null; for (const g of [...this.shapes.values(), ...[...this.others.values()].flat()]) g.dispose(); this.shapes.clear(); this.others.clear();
  }
  dispose(scene?: THREE.Object3D) { this.undress(scene); this.group.removeFromParent(); this.stone.dispose(); this.unseen.dispose(); }
}
