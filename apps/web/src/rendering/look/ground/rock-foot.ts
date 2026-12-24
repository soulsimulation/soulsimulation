// #9942: the sand that lies against rocks near the camera. A low apron round the foot of each: higher behind it, where the wind
// drops what it carries, uneven, running out to nothing within a metre. It wears the ground's own look, so no edge shows.
import * as THREE from 'three';
import type { GroundMap } from './map.ts';
import { noise, quiet, smooth } from './stones.ts';

/** Where a body stands in its shape's own frame, and how far it reaches at the ground, `AROUND` ways from +x towards +z. */
export type Foot = { x: number; z: number; reach: number[] };
export const AROUND = 36;
/** Metres: the most sand at a rock's face. It is no wall: a body that walks by goes round it. */
const MOST = 0.2, RINGS = 6;
export type Placed = { feet: readonly Foot[]; matrix: THREE.Matrix4 };

/** One mesh for all of them, in the world's own frame; null: nowhere is the ground known. */
export function rockFeet(placed: readonly Placed[], map: Pick<GroundMap, 'height'>, wind: number): THREE.BufferGeometry | null {
  const pos: number[] = [], index: number[] = [], at = new THREE.Vector3(), mid = new THREE.Vector3(), wx = Math.cos(wind), wz = Math.sin(wind);
  for (const { feet, matrix } of placed) for (const { x, z, reach } of feet) {
    mid.set(x, 0, z).applyMatrix4(matrix); if (map.height(mid.x, mid.z) === null) continue;
    const first = pos.length / 3; let whole = true;
    for (let k = 0; k < AROUND; k++) {
      const a = k / AROUND * Math.PI * 2; at.set(x + Math.cos(a) * reach[k], 0, z + Math.sin(a) * reach[k]).applyMatrix4(matrix); const dx = at.x - mid.x, dz = at.z - mid.z, far = Math.hypot(dx, dz) || 1, lee = (dx * wx + dz * wz) / far;
      const uneven = 0.6 * noise(at.x / 0.9, at.z / 0.9, 14) + 0.4 * noise(at.x / 0.35, at.z / 0.35, 15), h = Math.min(MOST, 0.22 * far) * (0.68 + 0.32 * lee) * (0.35 + 1.2 * uneven), wide = 0.14 + h * (2.6 + 2.2 * Math.max(0, lee)) + 0.25 * uneven * Math.min(1, far);
      for (let r = 0; r <= RINGS; r++) { const t = r / RINGS, d = far * 0.86 + (far * 0.14 + wide) * t, px = mid.x + dx / far * d, pz = mid.z + dz / far * d, y = map.height(px, pz); if (y === null) { whole = false; break; } const u = smooth(0, 1, Math.max(0, (d - far) / wide)); pos.push(px, y + h * (1 - u) ** 1.5 - 0.012 * u, pz); }
      if (!whole) break;
    }
    if (!whole) { pos.length = first * 3; continue; }
    for (let k = 0; k < AROUND; k++) for (let r = 0; r < RINGS; r++) { const a = first + k * (RINGS + 1) + r, b = first + (k + 1) % AROUND * (RINGS + 1) + r; index.push(a, b, a + 1, b, b + 1, a + 1); }
  }
  return index.length ? shape(pos, index) : null;
}
function shape(pos: number[], index: number[]) { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(index); g.computeVertexNormals(); return g; }

type Laid = { ground: string; pos: Float32Array; normal: Float32Array; index: ArrayLike<number> };
const NONE = new Float32Array(0);
/** Between two looks of what is laid so far, while more is to come. */
const SHOW_MS = 200;
export class RockFeet {
  mesh: THREE.Mesh | null = null;
  private ground = ''; private of: readonly Placed[] | null = null; private names: string[] = []; private missing: number[] = []; private dirty = false; private shownAt = -Infinity;
  private readonly laid = new Map<string, Laid>();
  /** Lays it at the rocks of `placed`, in that order: some in a frame, until `until`, and at least one. What lies there already is
   *  seen all the while, also when the ground is another and it is laid once more. */
  update(group: THREE.Object3D, placed: readonly Placed[], map: GroundMap, wind: number, sand: THREE.Material | null, until = Infinity) {
    if (!sand || !map.ready) return; const ground = `${map.version}|${wind}`;
    if (ground !== this.ground || placed !== this.of) {
      this.ground = ground; this.of = placed; this.names = placed.map(({ matrix: { elements: e } }) => `${e[12].toFixed(2)},${e[14].toFixed(2)}`); const here = new Set(this.names);
      for (const n of this.laid.keys()) if (!here.has(n)) { this.laid.delete(n); this.dirty = true; }
      this.missing = this.names.flatMap((n, i) => this.laid.get(n)?.ground === ground ? [] : [i]).reverse();
    }
    for (let i = this.missing.pop(); i !== undefined; i = this.missing.pop()) {
      const g = rockFeet([placed[i]], map, wind); this.laid.set(this.names[i], { ground, pos: g ? g.attributes.position.array as Float32Array : NONE, normal: g ? g.attributes.normal.array as Float32Array : NONE, index: g ? g.index!.array : [] }); this.dirty = true; if (performance.now() >= until) break;
    }
    if (!this.dirty || this.missing.length && performance.now() - this.shownAt < SHOW_MS) return;
    this.dirty = false; this.shownAt = performance.now(); let points = 0, corners = 0; for (const l of this.laid.values()) { points += l.pos.length; corners += l.index.length; }
    this.mesh?.geometry.dispose(); if (!corners) { this.mesh?.removeFromParent(); this.mesh = null; return; }
    const pos = new Float32Array(points), normal = new Float32Array(points), index = new Uint32Array(corners); let p = 0, c = 0;
    for (const l of this.laid.values()) { pos.set(l.pos, p); normal.set(l.normal, p); for (let k = 0; k < l.index.length; k++) index[c + k] = l.index[k] + p / 3; p += l.pos.length; c += l.index.length; }
    const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.BufferAttribute(normal, 3)); g.setIndex(new THREE.BufferAttribute(index, 1)); g.computeBoundingSphere();
    if (this.mesh) this.mesh.geometry = g; else { this.mesh = new THREE.Mesh(g, sand); quiet(this.mesh, 'look ground at rocks'); group.add(this.mesh); }
  }
  dispose() { this.mesh?.removeFromParent(); this.mesh?.geometry.dispose(); this.mesh = null; this.ground = ''; this.of = null; this.names = []; this.missing = []; this.dirty = false; this.laid.clear(); }
}
