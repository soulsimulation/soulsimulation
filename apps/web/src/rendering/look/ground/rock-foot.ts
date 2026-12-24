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
  if (!index.length) return null;
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(index); g.computeVertexNormals(); g.computeBoundingSphere(); return g;
}

export class RockFeet {
  mesh: THREE.Mesh | null = null;
  private made = '';
  /** Makes it again when other rocks are near, or the ground is another. */
  update(group: THREE.Object3D, placed: readonly Placed[], map: GroundMap, wind: number, sand: THREE.Material | null) {
    if (!sand || !map.ready) return; const key = `${map.version}|${wind}|${placed.map(({ matrix: { elements: e } }) => `${e[12].toFixed(1)},${e[14].toFixed(1)}`)}`; if (key === this.made) return; this.made = key;
    const g = rockFeet(placed, map, wind); this.mesh?.geometry.dispose(); if (!g) { this.mesh?.removeFromParent(); this.mesh = null; return; }
    if (this.mesh) { this.mesh.geometry = g; return; } this.mesh = new THREE.Mesh(g, sand); quiet(this.mesh, 'look ground at rocks'); group.add(this.mesh);
  }
  dispose() { this.mesh?.removeFromParent(); this.mesh?.geometry.dispose(); this.mesh = null; this.made = ''; }
}
