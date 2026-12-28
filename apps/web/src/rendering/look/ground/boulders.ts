// #9942: rocks that the world has placed singly, that people walk round. Each lies where it lay, no wider and no higher than it was;
// its shape, its skin and the sand at its foot are others. Fields of loose stones are strewn.ts.
import * as THREE from 'three';
import { cellsFor, finish, lumpWork } from './lump.ts';
import { AROUND, CUTS, RockFeet, type Foot, type Placed } from './rock-foot.ts';
import type { GroundMap } from './map.ts';
import { boulderMaterial } from './rock-skin.ts';
import { hash } from './stones.ts';
import { bodiesOf } from './strewn.ts';

/** `reach`: how far it reaches each way from its box's middle, level, `WAYS` round. */
type Part = { box: THREE.Box3; turn: number; middle: THREE.Vector2; reach: Float32Array };
const WAYS = 32;
/** Clay the sun has bleached: of the lightness 1, linear. */
const PALE = new THREE.Color().setRGB(1.34, 0.95, 0.57);
function reachOf(count: number, at: (i: number) => readonly [number, number]): Float32Array {
  const far = new Float32Array(WAYS); for (let i = 0; i < count; i++) { const [a, b] = at(i); for (let k = 0; k < WAYS; k++) far[k] = Math.max(far[k], a * Math.cos(k / WAYS * Math.PI * 2) + b * Math.sin(k / WAYS * Math.PI * 2)); } return far;
}
/** From the middle to the outline that such reaches enclose. */
const outline = (reach: Float32Array, way: number) => { let far = Infinity; for (let k = 0; k < WAYS; k++) { const c = Math.cos(way - k / WAYS * Math.PI * 2); if (c > 0.1) far = Math.min(far, reach[k] / c); } return Math.max(1e-6, far); };
/** The separate bodies in one shape, each with its outline. */
function outlined(geometry: THREE.BufferGeometry): Part[] {
  const p = geometry.attributes.position;
  return bodiesOf(geometry).map(({ box, turn, middle, of }) => {
    const c = Math.cos(turn), s = Math.sin(turn), mx = (box.min.x + box.max.x) / 2, mz = (box.min.z + box.max.z) / 2;
    return { box, turn, middle, reach: reachOf(of!.length, (k) => { const a = p.getX(of![k]) - middle.x, b = p.getZ(of![k]) - middle.y; return [a * c + b * s - mx, b * c - a * s - mz]; }) };
  });
}
/** A rock that stands alone: a round body inside each outline, at most two thirds as high as long, never higher than it was, and what has come off it, at its
 *  foot: one or two stones of its own, half in the sand, and crumbs. The stones lie at its outline, crumbs a step beside it: all of it low enough to walk over. */
function crumbled(stand: Part[], floor: number, alone: number): Part[] {
  const r = (k: number, s: number) => hash(k, alone, s), long = (p: Part) => Math.max(p.box.max.x - p.box.min.x, p.box.max.z - p.box.min.z), out = [...stand].sort((a, b) => long(b) - long(a));
  for (const [k, p] of out.entries()) p.box.max.y = Math.min(p.box.max.y, floor + (0.62 + 0.10 * r(k, 91)) * long(p));
  const main = out[0], [x, z] = [(main.box.min.x + main.box.max.x) / 2, (main.box.min.z + main.box.max.z) / 2], half = long(main) / 2, c = Math.cos(main.turn), s = Math.sin(main.turn), first = r(1, 92) * 6.2832; if (half < 0.3) return out;
  const own = main.reach, stones = 2 + Math.floor(2 * r(2, 92)) - Math.min(2, out.length - 1), crumbs = 7 + Math.floor(5 * r(3, 92));
  for (let k = 0; k < stones + crumbs; k++) { // most on the side where the first of them fell
    const stone = k < stones, way = first + (stone ? 2.1 * k : 0) + (r(k, 93) - 0.5) * (stone ? 0.9 : 4.4), size = stone ? half * (0.15 + 0.12 * r(k, 94)) : 0.025 + 0.055 * r(k, 94) ** 2, away = outline(own, way) + (stone ? -0.75 * size : 0.02 + 0.30 * r(k, 95) ** 1.5), a = x + Math.cos(way) * away, b = z + Math.sin(way) * away;
    out.push({ box: new THREE.Box3(new THREE.Vector3(-size, floor, -size), new THREE.Vector3(size, floor + size * (stone ? 1.25 : 1.1), size)), turn: r(k, 96) * 6.2832, middle: new THREE.Vector2(main.middle.x + a * c - b * s, main.middle.y + a * s + b * c), reach: Float32Array.from({ length: WAYS }, (_, w) => size * (0.86 + 0.14 * Math.cos(2 * w / WAYS * Math.PI * 2))) });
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
/** The same bodies as worn clay. `most`: triangles to spend; the larger a body, the more. `alone`: the rock's own number. */
export const boulder = (geometry: THREE.BufferGeometry, palette: readonly THREE.Color[], most: number, alone: number): THREE.BufferGeometry => finish(boulderWork(geometry, palette, most, alone));
/** The same a row at a time, for a frame that has little time. */
function* boulderWork(geometry: THREE.BufferGeometry, palette: readonly THREE.Color[], most: number, alone: number): Generator<void, THREE.BufferGeometry> {
  // the thin plates that lie on some, or at their foot, are left out: broken anew they would be blades that hang there. It is drawn
  // lower than what the world has there, never wider: nobody meets what isn't seen
  const bodies = outlined(geometry), floor = Math.min(...bodies.map((b) => b.box.min.y)), high = Math.max(...bodies.map((b) => b.box.max.y)) - floor;
  const stand = bodies.filter(({ box: b }) => { const h = b.max.y - b.min.y; return b.min.y - floor <= 0.3 * high && (h >= 0.4 * Math.min(b.max.x - b.min.x, b.max.z - b.min.z) || h > 0.25); });
  const parts = stand.length ? crumbled(stand, floor, alone) : bodies, size = new THREE.Vector3(); for (const { box } of parts) box.min.y = floor - 0.45 * (box.max.y - floor); // deep in the sand, not on it
  // the larger a body, the more of the triangles are its own
  const share = parts.map((p) => { p.box.getSize(size); return Math.max(size.x, size.y, size.z) ** 1.6; }), all = share.reduce((a, b) => a + b, 0), cells = share.map((v) => Math.min(64, cellsFor(most * v / all)));
  const pos: number[] = [], normal: number[] = [], own: number[] = [], kind: number[] = [], colour: number[] = [], index: number[] = [], feet: Foot[] = [], mid = new THREE.Vector3(), c = new THREE.Color();
  for (const [k, part] of parts.entries()) {
    part.box.getSize(size); part.box.getCenter(mid); const g = yield* lumpWork(100 + k * 7 + alone * 17, { far: (way) => outline(part.reach, way), top: part.box.max.y - mid.y, ground: floor - mid.y, deep: size.y / 2 }, cells[k]), before = pos.length / 3; for (const i of g.index!.array) index.push(before + i);
    const co = Math.cos(part.turn), si = Math.sin(part.turn), p = g.attributes.position, q = g.attributes.normal, back = g.attributes.hollow, rock = k + 50 + alone * 5,
      r = hash(rock, 3, 5), t = 0.8 * hash(rock, 3, 6) + 0.2 * hash(k, 3, 7), even = Math.min(0.16, Math.cbrt(size.x * size.y * size.z)); // its skin is as fine on a boulder as on a stone
    if (palette.length) c.copy(palette[Math.min(palette.length - 1, Math.floor(r ** 1.4 * palette.length))]).multiplyScalar(0.85 + 0.45 * t); else c.setRGB(0.2, 0.16, 0.13);
    // one that people stand before is never coal: lighter than the sand, as clay the sun has bleached, nearly bone, with something of this world's stones; the rust is the skin's (rock-skin.ts)
    c.multiplyScalar(1 / Math.max(0.02, 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b)); c.lerp(PALE, 0.8).multiplyScalar(0.40 + 0.06 * t);
    for (let i = 0; i < p.count; i++) {
      const x = p.getX(i), y = p.getY(i), z = p.getZ(i), nx = q.getX(i), nz = q.getZ(i); own.push(x / even, y / even, z / even);
      pos.push(part.middle.x + (x + mid.x) * co - (z + mid.z) * si, y + mid.y, part.middle.y + (x + mid.x) * si + (z + mid.z) * co);
      normal.push(nx * co - nz * si, q.getY(i), nx * si + nz * co); kind.push(r, t, y + mid.y - floor, back.getX(i)); colour.push(c.r, c.g, c.b);
    }
    // where sand lies against it
    if (Math.max(size.x, size.z) > 0.45 && size.y > 0.3) {
      const x = part.middle.x + mid.x * co - mid.z * si, z = part.middle.y + mid.x * si + mid.z * co, rings = CUTS.flatMap((y) => { const reach = faceOf(pos, g.index!.array, before, x, y, z); return reach ? [{ y, reach }] : []; });
      if (rings.length) feet.push({ x, z, reach: rings.reduce((a, b) => Math.abs(b.y) < Math.abs(a.y) ? b : a).reach, rings });
    }
    g.dispose(); yield;
  }
  const out = new THREE.BufferGeometry(), set = (name: string, of: number[], by: number) => out.setAttribute(name, new THREE.Float32BufferAttribute(of, by));
  set('position', pos, 3); set('normal', normal, 3); set('stoneOwn', own, 3); set('stoneKind', kind, 4); set('color', colour, 3); out.setIndex(index);
  out.userData.feet = feet; out.computeBoundingBox(); out.computeBoundingSphere(); return out;
}

/** A rock's own number, from what the world has drawn there, its points. Not from its place, nor from the others like it: those of one
 *  drawing share a shape, and one that is moved, taken away or comes later would give all of them another on the next visit. */
const numberOf = (g: THREE.BufferGeometry) => { const p = g.attributes.position; let n = p.count; for (let i = 0; i < p.count; i++) n = Math.floor(2 ** 31 * hash(Math.round(p.getX(i) * 500) + 7 * Math.round(p.getZ(i) * 500), Math.round(p.getY(i) * 500), n)); return 1 + n % 997; };
/** Triangles for one; and metres within which sand is laid at it. */
const MOST = 4000, SANDY = 30;
type Swapped = { mesh: THREE.Mesh; geometry: THREE.BufferGeometry; material: THREE.Material | THREE.Material[]; /** Where it lay when that was last looked at. */ lay?: number[] };
/** Has the world moved it since the last time this was asked? */
function moved(s: Swapped): boolean { const { elements: e } = s.mesh.matrixWorld, lay = [e[0], e[5], e[12], e[13], e[14]], was = s.lay; s.lay = lay; return !!was && lay.some((v, i) => v !== was[i]); }
/** Gives such rocks their clay, and takes it back. */
export class Boulders {
  private swapped: Swapped[] = [];
  private shapes = new Map<THREE.BufferGeometry, THREE.BufferGeometry>();
  private readonly clay = boulderMaterial();
  private readonly feet = new RockFeet(); private placed: Placed[] = [];
  private work: { of: THREE.BufferGeometry; rows: Generator<void, THREE.BufferGeometry> } | null = null;
  private readonly from = new THREE.Vector3(Infinity, 0, 0); private made = '';
  readonly group = new THREE.Group();
  /** Goes up when a thing the page may have merged into a copy was exchanged, or given back. */
  exchanged = 0;
  /** A closed body throws its shadow with the side the sun sees: with the far one, light shone in under its foot, and its shaded side was dotted. */
  constructor() { this.clay.shadowSide = THREE.FrontSide; this.clay.vertexColors = true; this.group.name = 'look ground boulders'; this.group.userData.lookGround = true; this.group.userData.cameraTransparent = true; }
  private back(s: Swapped) { s.mesh.geometry = s.geometry; s.mesh.material = s.material; this.exchanged++; }
  /** Other `colours` start afresh. One new shape is made at a time, until `until`, the one already begun first; true while some are left. */
  dress(rocks: readonly THREE.Mesh[], colours: readonly string[], until = Infinity): boolean {
    if (this.made !== `${colours}`) { this.undress(); this.made = `${colours}`; }
    // what the page took away, itself or a group round it, or what is no longer asked for, has its own shape back, and no sand is laid for it
    const here = new Set<THREE.Object3D>(rocks); this.swapped = this.swapped.filter((s) => { if (s.mesh.material !== this.clay) return false; if (here.has(s.mesh)) return true; this.back(s); return false; });
    const palette = colours.map((c) => new THREE.Color(c)); let left = 0, busy = false, begun = this.work && rocks.some((r) => r.geometry === this.work!.of) ? this.work.of : null;
    for (const mesh of rocks) {
      if (mesh.material === this.clay) continue;
      const g = mesh.geometry; let now = this.shapes.get(g);
      if (!now) {
        left++; if (busy || begun && begun !== g) continue;
        if (this.work?.of !== g) this.work = { of: g, rows: boulderWork(g, palette, Math.max((g.index ? g.index.count : g.attributes.position.count) / 3, MOST), numberOf(g)) };
        let s = this.work.rows.next(); while (!s.done && performance.now() < until) s = this.work.rows.next(); if (!s.done) { busy = true; continue; }
        this.work = begun = null; left--; this.shapes.set(g, now = s.value);
      }
      this.exchanged++; this.swapped.push({ mesh, geometry: g, material: mesh.material }); mesh.geometry = now; mesh.material = this.clay;
    }
    return left > 0;
  }
  /** Which are near `eye`, for the sand at their feet. Asked again after a few metres, when `again`, and in the same frame in which the
   *  world moves one: else sand would still lie where one was carried off. */
  nearest(eye: THREE.Vector3, again: boolean) {
    for (const s of this.swapped) if (moved(s)) again = true; if (!again && eye.distanceTo(this.from) < 3) return;
    this.from.copy(eye); const where = new THREE.Vector3(), off = (p: Placed) => Math.hypot(p.matrix.elements[12] - eye.x, p.matrix.elements[14] - eye.z);
    this.placed = this.swapped.flatMap(({ mesh }) => { const own = mesh.geometry.userData.feet as Foot[] | undefined; return own?.length && mesh.material === this.clay && where.setFromMatrixPosition(mesh.matrixWorld).distanceTo(eye) < SANDY ? [{ feet: own, matrix: mesh.matrixWorld.clone() }] : []; }).sort((p, q) => off(p) - off(q)); // sand is laid at the nearest first
  }
  /** Sand at the feet of those that are near; `sand`: what the ground wears. */
  sandAt(map: GroundMap, wind: number, sand: THREE.Material | null, until = Infinity) { this.feet.update(this.group, this.placed, map, wind, sand, until); }
  /** What the page made meanwhile of a dressed one wears the clay too: `scene` finds that. */
  undress(scene?: THREE.Object3D) {
    const was = new Map(this.swapped.map((s) => [s.mesh.geometry, s])); for (const s of this.swapped) if (s.mesh.material === this.clay) this.back(s);
    scene?.traverse((o) => { const m = o as THREE.Mesh, s = m.isMesh && m.material === this.clay && was.get(m.geometry); if (s) { m.geometry = s.geometry; m.material = s.material; } });
    this.swapped = []; this.placed = []; this.feet.dispose(); this.from.set(Infinity, 0, 0); this.work = null; for (const g of this.shapes.values()) g.dispose(); this.shapes.clear();
  }
  dispose(scene?: THREE.Object3D) { this.undress(scene); this.group.removeFromParent(); this.clay.dispose(); }
}
