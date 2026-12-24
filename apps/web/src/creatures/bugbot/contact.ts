// The dark a foot makes where it stands: six soft spots on the ground, one mesh for a body. A lifted foot's spot widens
// and goes. It is drawn over the ground without writing depth, so it never hides a foot.
import * as THREE from 'three';
import { smooth, type V } from './math.ts';

const FEET = 6, WIDE = 0.030, DARK = 0.62, ABOVE = 0.0015, GONE = 0.022;
let blot: THREE.DataTexture | null = null, dark: THREE.MeshBasicMaterial | null = null, users = 0;
function paint() {
  const n = 32, data = new Uint8Array(n * n * 4);
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) { const r = Math.hypot(i + 0.5 - n / 2, j + 0.5 - n / 2) / (n / 2 - 1), k = 1 - smooth(0.12, 1, r); data[(j * n + i) * 4 + 3] = Math.round(255 * k * k * (1.6 - 0.6 * k)); }
  blot = new THREE.DataTexture(data, n, n, THREE.RGBAFormat); blot.magFilter = blot.minFilter = THREE.LinearFilter; blot.needsUpdate = true;
  dark = new THREE.MeshBasicMaterial({ name: 'bugbot-contact', color: 0x120703, map: blot, vertexColors: true, transparent: true, depthWrite: false, fog: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -4 });
}

export class Contact {
  readonly meshes: THREE.Mesh[];
  private readonly shape = new THREE.BufferGeometry();
  private readonly at = new THREE.BufferAttribute(new Float32Array(FEET * 12), 3).setUsage(THREE.DynamicDrawUsage);
  private readonly tint = new THREE.BufferAttribute(new Float32Array(FEET * 16).fill(1), 4).setUsage(THREE.DynamicDrawUsage);
  /** `count` meshes that show the same: one for each level that has them. */
  constructor(count: number) {
    if (!users++) paint();
    const uv = new Float32Array(FEET * 8), index: number[] = [];
    for (let f = 0; f < FEET; f++) { uv.set([0, 0, 1, 0, 1, 1, 0, 1], f * 8); const o = f * 4; index.push(o, o + 2, o + 1, o, o + 3, o + 2); }
    this.shape.setAttribute('position', this.at); this.shape.setAttribute('color', this.tint); this.shape.setAttribute('uv', new THREE.BufferAttribute(uv, 2)); this.shape.setIndex(index);
    this.shape.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 0.4);
    this.meshes = Array.from({ length: count }, () => { const m = new THREE.Mesh(this.shape, dark!); m.name = 'bugbot-contact'; m.renderOrder = 1; m.userData.contact = true; return m; });
  }
  /** Feet in the body's own metres; the ground under it rises by `ax` along x and `az` along z. */
  step(feet: V[], up: boolean[], ax: number, az: number) {
    feet.forEach((p, f) => {
      const plane = p[0] * ax + p[2] * az, high = up[f] ? Math.max(0, p[1] - plane) : 0, k = high / GONE, r = WIDE * (1 + 0.6 * k), y = (up[f] ? plane : p[1]) + ABOVE, a = DARK * (1 - smooth(0, 1, k));
      [[-1, -1], [1, -1], [1, 1], [-1, 1]].forEach(([x, z], c) => { this.at.setXYZ(f * 4 + c, p[0] + x * r, y + (x * ax + z * az) * r, p[2] + z * r); this.tint.setW(f * 4 + c, a); });
    });
    this.at.needsUpdate = this.tint.needsUpdate = true;
  }
  dispose() { this.shape.dispose(); if (!--users) { blot?.dispose(); dark?.dispose(); blot = dark = null; } }
}
