// #9942: the sand that lies against rocks near the camera. A low apron round the foot of each: higher behind it, where the wind
// drops what it carries, uneven, running out to nothing within a metre. It wears the ground's own look, so no edge shows.
import * as THREE from 'three';
import type { GroundMap } from './map.ts';
import { noise, quiet, smooth } from './stones.ts';

/** Where a body stands in its shape's own frame, and how far it reaches at the ground, `AROUND` ways from +x towards +z. */
export type Foot = { x: number; z: number; reach: number[] };
export const AROUND = 36;
/** Metres: the most sand at a rock's face. It is no wall: a body that walks by goes round it. */
const MOST = 0.16, RINGS = 6;
export type Placed = { feet: readonly Foot[]; matrix: THREE.Matrix4 };

/** One mesh for all of them, in the world's own frame; null: nowhere is the ground known. */
export function rockFeet(placed: readonly Placed[], map: Pick<GroundMap, 'height'>, wind: number): THREE.BufferGeometry | null {
  const pos: number[] = [], index: number[] = [], at = new THREE.Vector3(), mid = new THREE.Vector3(), wx = Math.cos(wind), wz = Math.sin(wind);
  for (const { feet, matrix } of placed) for (const { x, z, reach } of feet) {
    mid.set(x, 0, z).applyMatrix4(matrix); if (map.height(mid.x, mid.z) === null) continue;
    const first = pos.length / 3; let whole = true;
    for (let k = 0; k < AROUND; k++) {
      const a = k / AROUND * Math.PI * 2; at.set(x + Math.cos(a) * reach[k], 0, z + Math.sin(a) * reach[k]).applyMatrix4(matrix); const dx = at.x - mid.x, dz = at.z - mid.z, far = Math.hypot(dx, dz) || 1, lee = (dx * wx + dz * wz) / far;
      const uneven = 0.6 * noise(at.x / 0.9, at.z / 0.9, 14) + 0.4 * noise(at.x / 0.35, at.z / 0.35, 15), h = Math.min(MOST, 0.22 * far) * (0.62 + 0.38 * lee) * (0.25 + 1.3 * uneven), wide = 0.14 + h * (2.6 + 2.2 * Math.max(0, lee)) + 0.25 * uneven * Math.min(1, far);
      for (let r = 0; r <= RINGS; r++) { const t = r / RINGS, d = far * 0.86 + (far * 0.14 + wide) * t, px = mid.x + dx / far * d, pz = mid.z + dz / far * d, y = map.height(px, pz); if (y === null) { whole = false; break; } const u = smooth(0, 1, Math.max(0, (d - far) / wide)); pos.push(px, y + h * (1 - u) ** 1.5 - 0.012 * u, pz); }
      if (!whole) break;
    }
    if (!whole) { pos.length = first * 3; continue; }
    for (let k = 0; k < AROUND; k++) for (let r = 0; r < RINGS; r++) { const a = first + k * (RINGS + 1) + r, b = first + (k + 1) % AROUND * (RINGS + 1) + r; index.push(a, b, a + 1, b, b + 1, a + 1); }
  }
  return index.length ? shape(pos, index) : null;
}
function shape(pos: number[], index: number[]) { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(index); g.computeVertexNormals(); g.computeBoundingSphere(); return g; }

type Laid = { pos: Float32Array; index: number[] } | null;
export class RockFeet {
  mesh: THREE.Mesh | null = null;
  private made = ''; private ground = ''; private readonly laid = new Map<string, Laid>();
  /** Works out one more a frame, and lays them all once every one is known: when other rocks are near, or the ground is another. */
  update(group: THREE.Object3D, placed: readonly Placed[], map: GroundMap, wind: number, sand: THREE.Material | null) {
    if (!sand || !map.ready) return; const ground = `${map.version}|${wind}`; if (ground !== this.ground) { this.ground = ground; this.laid.clear(); this.made = ''; }
    const names = placed.map(({ matrix: { elements: e } }) => `${e[12].toFixed(2)},${e[14].toFixed(2)}`), key = names.join('|') || 'none'; if (key === this.made) return;
    const next = names.findIndex((n) => !this.laid.has(n)); if (next >= 0) { const g = rockFeet([placed[next]], map, wind); this.laid.set(names[next], g && { pos: g.attributes.position.array as Float32Array, index: Array.from(g.index!.array) }); if (names.some((n) => !this.laid.has(n))) return; }
    this.made = key; for (const n of this.laid.keys()) if (!names.includes(n)) this.laid.delete(n);
    const pos: number[] = [], index: number[] = []; for (const l of this.laid.values()) if (l) { const first = pos.length / 3; for (const v of l.pos) pos.push(v); for (const i of l.index) index.push(first + i); }
    this.mesh?.geometry.dispose(); if (!index.length) { this.mesh?.removeFromParent(); this.mesh = null; return; }
    const g = shape(pos, index); if (this.mesh) { this.mesh.geometry = g; return; } this.mesh = new THREE.Mesh(g, sand); quiet(this.mesh, 'look ground at rocks'); group.add(this.mesh);
  }
  dispose() { this.mesh?.removeFromParent(); this.mesh?.geometry.dispose(); this.mesh = null; this.made = this.ground = ''; this.laid.clear(); }
}
