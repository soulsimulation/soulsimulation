// #9942: the sand that lies against rocks near the camera. A low apron round the foot of each: a wedge before it, where the wind
// blows sand against it, a longer tail behind it; uneven, running out to nothing within a metre. It wears the ground's own look, so no edge shows.
import * as THREE from 'three';
import type { GroundMap } from './map.ts';
import { noise, quiet, smooth } from './stones.ts';

/** Where a body stands in its shape's own frame, and how far its face stands out at the ground, `AROUND` ways from +x towards +z;
 *  `rings`: the same at each of `CUTS` that meets it, for no side is upright and the sand has to meet it at its own height.
 *  `open`: it lies in the open, tipped over its sand: no crevice is drawn, for of that only single corners would show. */
export type Foot = { x: number; z: number; reach: number[]; rings?: { y: number; reach: number[] }[]; open?: boolean };
export const AROUND = 36;
/** Heights in a rock's own frame, whose ground is about 0: on a slope, and where it is sunk, the sand meets it lower or higher. */
export const CUTS = [-0.2, -0.1, 0, 0.08, 0.16, 0.25, 0.35];
/** Its reach `k` ways round at the height `y`, over what it is at the ground. */
function leans({ reach, rings = [] }: Foot, k: number, y: number): number {
  const n = rings.findIndex((r) => r.y >= y), b = rings[n < 0 ? rings.length - 1 : n], a = rings[n - 1]; if (!b) return 1;
  return (n < 1 ? b.reach[k] : a.reach[k] + (b.reach[k] - a.reach[k]) * (y - a.y) / (b.y - a.y)) / reach[k];
}
/** Metres: the most sand at a rock's face. It is no wall: a body that walks by goes round it. */
const MOST = 0.19, RINGS = 6;
/** What more is heaped into the angle where two bodies of a rock meet, and how far from the other's face that begins. */
const ANGLE = 0.13, NEAR = 0.28;
/** How near a point of the shape's own frame is to the face of another of its bodies: 1 at it or in it, 0 from `NEAR` metres. */
function between(feet: readonly Foot[], own: Foot, x: number, z: number, metres: number): number {
  let out = 0;
  for (const f of feet) if (f !== own) { const way = Math.round(Math.atan2(z - f.z, x - f.x) / (Math.PI * 2) * AROUND + AROUND) % AROUND; out = Math.max(out, 1 - smooth(0.03, NEAR, (Math.hypot(x - f.x, z - f.z) - f.reach[way]) * metres)); }
  return out;
}
/** Of its rings from inside the rock outwards: how far out, and how much of the shade in the crevice each has. */
const OUT = [0, 0, 0, 0.10, 0.30, 0.62, 1], TOUCH = [1, 1, 0.75, 0.32, 0, 0, 0], SHADE = 0.55;
export type Placed = { feet: readonly Foot[]; matrix: THREE.Matrix4 };

/** One mesh for all of them, in the world's own frame; null: nowhere is the ground known. */
export function rockFeet(placed: readonly Placed[], map: Pick<GroundMap, 'height'>, wind: number): THREE.BufferGeometry | null {
  const pos: number[] = [], index: number[] = [], shade: number[] = [], at = new THREE.Vector3(), mid = new THREE.Vector3(), wx = Math.cos(wind), wz = Math.sin(wind);
  for (const { feet, matrix } of placed) for (const foot of feet) {
    const { x, z, reach } = foot;
    mid.set(x, 0, z).applyMatrix4(matrix); const base = map.height(mid.x, mid.z); if (base === null) continue;
    const first = pos.length / 3, tall = Math.hypot(...matrix.elements.slice(4, 7)); let whole = true;
    for (let k = 0; k < AROUND; k++) {
      const a = k / AROUND * Math.PI * 2; at.set(x + Math.cos(a) * reach[k], 0, z + Math.sin(a) * reach[k]).applyMatrix4(matrix); const dx = at.x - mid.x, dz = at.z - mid.z, low = Math.hypot(dx, dz) || 1, lee = (dx * wx + dz * wz) / low;
      const uneven = 0.6 * noise(at.x / 0.9, at.z / 0.9, 14) + 0.4 * noise(at.x / 0.35, at.z / 0.35, 15), lies = MOST * Math.min(1, low / 0.8) * (0.75 + 0.35 * Math.max(0, -lee) + 0.15 * Math.max(0, lee)) * (0.12 + 0.88 * smooth(0.28, 0.68, uneven)), angle = between(feet, foot, x + Math.cos(a) * reach[k], z + Math.sin(a) * reach[k], tall), heap = ANGLE * Math.min(1, low / 0.8) * angle, h = lies + heap, far = low * leans(foot, k, ((map.height(at.x, at.z) ?? base) + h - matrix.elements[13]) / tall), wide = 0.14 + 0.5 * heap + lies * (2.6 + 2.2 * Math.max(0, lee)) + 0.25 * uneven * Math.min(1, far), jump = Math.max(...[1, AROUND - 1].map((d) => Math.abs(reach[(k + d) % AROUND] / reach[k] - 1))), dark = foot.open ? 0 : SHADE * (0.45 + 0.9 * noise(at.x / 0.28, at.z / 0.28, 16)) * (1 - smooth(0.12, 0.35, jump)) * (1 - angle); // none where its outline leaps, nor under the heap between two bodies
      for (let r = 0; r <= RINGS; r++) { const d = r === 0 ? far * 0.6 : r === 1 ? Math.max(far * 0.7, far - 0.10) : far + (r === 2 ? Math.min(0.025, 0.035 * wide) : wide * OUT[r]), px = mid.x + dx / low * d, pz = mid.z + dz / low * d, y = map.height(px, pz); if (y === null) { whole = false; break; } const u = smooth(0, 1, Math.max(0, (d - far) / wide)); pos.push(px, y + h * (1 - u) ** 1.5 - 0.012 * u, pz); shade.push(dark * TOUCH[r]); }
      if (!whole) break;
    }
    if (!whole) { pos.length = first * 3; shade.length = first; continue; }
    for (let k = 0; k < AROUND; k++) for (let r = 0; r < RINGS; r++) { const a = first + k * (RINGS + 1) + r, b = first + (k + 1) % AROUND * (RINGS + 1) + r; index.push(a, b, a + 1, b, b + 1, a + 1); }
  }
  if (!index.length) return null; const g = shape(pos, index); g.setAttribute('shade', new THREE.Float32BufferAttribute(shade.flatMap((v) => [0, 0, 0, v]), 4)); return g;
}
function shape(pos: number[], index: number[]) { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(index); g.computeVertexNormals(); return g; }

type Laid = { ground: string; pos: Float32Array; normal: Float32Array; shade: Float32Array; index: ArrayLike<number> };
const NONE = new Float32Array(0);
/** Little of the sky reaches into it. */
const DARK = new THREE.MeshBasicMaterial({ name: 'look ground crevice', vertexColors: true, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 });
/** Metres round a rock's place that its sand may reach. */
const ROUND = 4;
/** Between two looks of what is laid so far, while more is to come. */
const SHOW_MS = 200;
export class RockFeet {
  mesh: THREE.Mesh | null = null;
  /** The dark crevice between a rock and its sand, on the same points. */
  private crevice: THREE.Mesh | null = null;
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
    const wait: number[] = []; // where the ground is not known yet: asked again in the next frame
    for (let i = this.missing.pop(); i !== undefined; i = this.missing.pop()) {
      const { elements: e } = placed[i].matrix; if (!map.knows(e[12], e[14], ROUND)) { wait.push(i); continue; }
      const g = rockFeet([placed[i]], map, wind); this.laid.set(this.names[i], { ground, pos: g ? g.attributes.position.array as Float32Array : NONE, normal: g ? g.attributes.normal.array as Float32Array : NONE, shade: g ? g.attributes.shade.array as Float32Array : NONE, index: g ? g.index!.array : [] }); this.dirty = true; if (performance.now() >= until) break;
    }
    this.missing.push(...wait.reverse());
    if (!this.dirty || this.missing.length && performance.now() - this.shownAt < SHOW_MS) return;
    this.dirty = false; this.shownAt = performance.now(); let points = 0, corners = 0; for (const l of this.laid.values()) { points += l.pos.length; corners += l.index.length; }
    this.mesh?.geometry.dispose(); this.crevice?.geometry.dispose(); if (!corners) { this.bare(); return; }
    const pos = new Float32Array(points), normal = new Float32Array(points), shade = new Float32Array(points / 3 * 4), index = new Uint32Array(corners); let p = 0, c = 0;
    for (const l of this.laid.values()) { pos.set(l.pos, p); normal.set(l.normal, p); shade.set(l.shade, p / 3 * 4); for (let k = 0; k < l.index.length; k++) index[c + k] = l.index[k] + p / 3; p += l.pos.length; c += l.index.length; }
    const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.BufferAttribute(normal, 3)); g.setIndex(new THREE.BufferAttribute(index, 1)); g.computeBoundingSphere();
    if (this.mesh) this.mesh.geometry = g; else { this.mesh = new THREE.Mesh(g, sand); quiet(this.mesh, 'look ground at rocks'); group.add(this.mesh); }
    const s = new THREE.BufferGeometry(); s.setAttribute('position', g.attributes.position); s.setAttribute('color', new THREE.BufferAttribute(shade, 4)); s.setIndex(g.index); s.boundingSphere = g.boundingSphere;
    if (this.crevice) this.crevice.geometry = s; else { this.crevice = new THREE.Mesh(s, DARK); quiet(this.crevice, 'look ground crevice'); this.crevice.receiveShadow = false; group.add(this.crevice); }
  }
  private bare() { for (const m of [this.mesh, this.crevice]) { m?.removeFromParent(); m?.geometry.dispose(); } this.mesh = this.crevice = null; }
  dispose() { this.bare(); this.ground = ''; this.of = null; this.names = []; this.missing = []; this.dirty = false; this.laid.clear(); }
}
