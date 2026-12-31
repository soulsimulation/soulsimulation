// What is under a spot that drips (fx/given-off.ts): a drop stops on the first thing below it, a roof, a tree, a table, as rain
// does. The triangles of what stands there are gone through once, from above, some in each picture for as long as the picture
// can spare, and each cell under the spot keeps the highest that is below it: what is over the spot, its own cloud or roof, is
// not met. The page's rays (WorldVisibilityInstances.ts) are not asked: they lay out the cells of a large packed model in one go,
// 10 to 100 ms the first time one is met.
import * as THREE from 'three';
import { answersNothing } from '../drawing/WorldVisibilityInstances.ts';

/** Spots in all; deeper than `DEEP` m is not looked. */
export const TILES = 64, DEEP = 64;
/** Spots side by side in the picture they share, and the cells across one of them; as wide as `CELL` m if so many suffice. */
const SIDE = 8, PX = 16, CELL = 0.12, FEWEST = 4, SLICE = 256;
/** It is looked from this far under the spot, m, so the edge it drips from isn't in the way. */
export const FROM = 0.02;
/** What one picture gives to looking, ms; a few hundred triangles or a small part of the search are the least that is done in one. */
export const SPARE_MS = 0.4;
/** The card's side: metres down from the spot to the first thing under (x, z), or -1. `t`: tile + 1, half its width, its middle. */
export const BELOW = /* glsl */`
uniform highp sampler2D uBelow;
float below(vec4 t, vec2 xz){
  vec2 at = (xz - t.zw) / (2. * t.y) + .5; if (t.x < .5 || any(lessThan(at, vec2(0.))) || any(greaterThanEqual(at, vec2(1.)))) return -1.;
  float n = t.x - 1.; return texture2D(uBelow, (vec2(mod(n, ${SIDE}.), floor(n / ${SIDE}.)) + at) / ${SIDE}.).r;
}`;
/** Where drops come off: round a point, along a line or over an area, `a` and `b` its halves (x, z), each thrown and blown
 *  up to `aside` m; `half`: the square that holds them all. */
export type Spot = { tile: number; x: number; y: number; z: number; half: number; a: readonly [number, number]; b: readonly [number, number]; aside: number };
/** What stands within `r` m of (x, z), as roots to look through. */
export type Near = (x: number, z: number, r: number) => readonly THREE.Object3D[];

const sphere = new THREE.Sphere(), m = new THREE.Matrix4();
/** What stops no drop: people and animals (they move on), particles, lines, see-through effects, the open ground (the page knows it),
 *  and what the page lets no ray meet either, as a tree's far picture; a model's detail levels are drawn in its place, though, and count. */
function passes(o: THREE.Object3D): boolean {
  const any = o as THREE.Mesh & { isSkinnedMesh?: boolean; isPoints?: boolean; isLine?: boolean; isSprite?: boolean; isBatchedMesh?: boolean };
  if (any.isSkinnedMesh || any.isPoints || any.isLine || any.isSprite || any.isBatchedMesh || o.userData.noRainCover) return true;
  if (!any.isMesh) return false; if (answersNothing(o.raycast) && !(o.userData.keepDetail && !o.userData.cameraTransparent)) return true;
  const mat = (Array.isArray(any.material) ? any.material[0] : any.material) as THREE.Material | undefined, r = any.geometry?.boundingSphere?.radius ?? 0;
  return !mat || !mat.visible || mat.side === THREE.BackSide || (mat.transparent && !mat.depthWrite) || r * Math.max(Math.abs(o.scale.x), Math.abs(o.scale.y), Math.abs(o.scale.z)) > 120;
}
/** How far (x, z) is from where the drops of `s` come off, m. */
function off(s: Spot, x: number, z: number): number {
  const [ax, az] = s.a, [bx, bz] = s.b, aa = ax * ax + az * az, bb = bx * bx + bz * bz, ab = ax * bx + az * bz, pa = x * ax + z * az, pb = x * bx + z * bz, one = (v: number) => Math.min(1, Math.max(-1, v)), det = aa * bb - ab * ab;
  let u = aa > 0 ? one(det > 1e-9 ? (pa * bb - pb * ab) / det : pa / aa) : 0; const w = bb > 0 ? one((pb - u * ab) / bb) : 0; if (aa > 0) u = one((pa - w * ab) / aa);
  return Math.hypot(x - u * ax - w * bx, z - u * az - w * bz);
}
type Thing = { mesh: THREE.Mesh; at: THREE.Matrix4 };

export class GivenOffBelow {
  readonly texture = new THREE.DataTexture(new Float32Array((SIDE * PX) ** 2).fill(-1), SIDE * PX, SIDE * PX, THREE.RedFormat, THREE.FloatType);
  /** What the last look came to, for proofs: pictures it took, triangles gone through, things under it. */
  last = { pictures: 0, triangles: 0, things: 0 };
  private going: Generator<undefined, void> | null = null;
  constructor() { this.texture.needsUpdate = true; }
  /** Begins to look under `s`; what was going is let go. Until `run` says it is done, the card reads what was found before. */
  begin(s: Spot, near: readonly THREE.Object3D[]) { this.going = this.look(s, near); this.last = { pictures: 0, triangles: 0, things: 0 }; }
  /** Goes on for a picture's share; true: done, and the card has it. */
  run(ms = SPARE_MS): boolean {
    if (!this.going) return false; const until = performance.now() + ms; this.last.pictures++;
    do if (this.going.next().done) { this.going = null; return true; } while (performance.now() < until);
    return false;
  }
  stop() { this.going = null; }
  /** The meshes that reach into the column under `s`, each copy of one drawn in many by itself. */
  private *under(s: Spot, near: readonly THREE.Object3D[]): Generator<undefined, Thing[]> {
    const out: Thing[] = [], left = [...near].reverse(); let n = 0;
    const meets = () => sphere.center.y - sphere.radius < s.y && Math.abs(sphere.center.x - s.x) <= s.half + sphere.radius && Math.abs(sphere.center.z - s.z) <= s.half + sphere.radius;
        while (left.length) {
      if (++n % 32 === 0) yield; const o = left.pop()!; if (!o.visible || passes(o)) continue;
      for (let i = o.children.length; i--;) left.push(o.children[i]);
      const mesh = o as THREE.Mesh, many = o as THREE.InstancedMesh; if (!mesh.isMesh || !mesh.geometry?.attributes.position) continue;
      const g = mesh.geometry; if (!g.boundingSphere) g.computeBoundingSphere();
      if (!many.isInstancedMesh) { sphere.copy(g.boundingSphere!).applyMatrix4(o.matrixWorld); if (meets()) out.push({ mesh, at: o.matrixWorld.clone() }); continue; }
      if (many.boundingSphere) { sphere.copy(many.boundingSphere).applyMatrix4(o.matrixWorld); if (!meets()) continue; }
      for (let i = 0; i < many.count; i++) {
        if (i % 64 === 63) yield; many.getMatrixAt(i, m); m.premultiply(o.matrixWorld); sphere.copy(g.boundingSphere!).applyMatrix4(m); if (meets()) out.push({ mesh, at: m.clone() });
      }
    }
    return out;
  }
  private *look(s: Spot, near: readonly THREE.Object3D[]): Generator<undefined, void> {
    const things = yield* this.under(s, near), n = Math.min(PX, Math.max(FEWEST, Math.ceil(2 * s.half / CELL))), cell = 2 * s.half / n, found = new Float32Array(n * n).fill(-1), top = new Float32Array(n * n).fill(-DEEP); this.last.things = things.length;
    // no drop comes over the cells far off the line or the area they fall from
    for (let k = 0; k < n * n; k++) if (off(s, ((k % n) + 0.5) * cell - s.half, (Math.floor(k / n) + 0.5) * cell - s.half) > s.aside + cell) top[k] = Infinity;
    const p = new Float64Array(9);
    for (const { mesh, at: { elements: e } } of things) {
      const g = mesh.geometry, pos = g.attributes.position as THREE.BufferAttribute, index = g.index, from = Math.max(0, g.drawRange.start), end = Math.min(index ? index.count : pos.count, from + g.drawRange.count);
      const both = (Array.isArray(mesh.material) ? mesh.material : [mesh.material]).some((x) => x.side === THREE.DoubleSide), turned = e[0] * (e[5] * e[10] - e[6] * e[9]) - e[4] * (e[1] * e[10] - e[2] * e[9]) + e[8] * (e[1] * e[6] - e[2] * e[5]) < 0 ? -1 : 1;
      for (let t = from, k = 0; t + 2 < end; t += 3) {
        if (++k % SLICE === 0) { this.last.triangles += SLICE; yield; }
        for (let c = 0; c < 3; c++) {
          const v = index ? index.getX(t + c) : t + c, x = pos.getX(v), y = pos.getY(v), z = pos.getZ(v);
          p[c * 3] = e[0] * x + e[4] * y + e[8] * z + e[12] - s.x; p[c * 3 + 1] = e[1] * x + e[5] * y + e[9] * z + e[13] - s.y + FROM; p[c * 3 + 2] = e[2] * x + e[6] * y + e[10] * z + e[14] - s.z;
        }
        const [ax, ay, az, bx, by, bz, cx, cy, cz] = p, area = (bx - ax) * (cz - az) - (cx - ax) * (bz - az); if (!area || (!both && area * turned > 0) || Math.min(ay, by, cy) > 0) continue;
        const x0 = Math.max(0, Math.ceil((Math.min(ax, bx, cx) + s.half) / cell - 0.5)), x1 = Math.min(n - 1, Math.floor((Math.max(ax, bx, cx) + s.half) / cell - 0.5)), z0 = Math.max(0, Math.ceil((Math.min(az, bz, cz) + s.half) / cell - 0.5)), z1 = Math.min(n - 1, Math.floor((Math.max(az, bz, cz) + s.half) / cell - 0.5));
        for (let zi = z0; zi <= z1; zi++) for (let xi = x0; xi <= x1; xi++) {
          const x = (xi + 0.5) * cell - s.half - ax, z = (zi + 0.5) * cell - s.half - az, u = (x * (cz - az) - (cx - ax) * z) / area, w = ((bx - ax) * z - x * (bz - az)) / area; if (u < -1e-6 || w < -1e-6 || u + w > 1 + 1e-6) continue;
          const y = ay + u * (by - ay) + w * (cy - ay), i = zi * n + xi; if (y <= 0 && y > top[i]) { top[i] = y; found[i] = FROM - y; }
        }
      }
      yield;
    }
    const all = this.texture.image.data as Float32Array, x0 = (s.tile % SIDE) * PX, z0 = Math.floor(s.tile / SIDE) * PX;
    for (let z = 0; z < PX; z++) for (let x = 0; x < PX; x++) all[(z0 + z) * SIDE * PX + x0 + x] = found[Math.floor(z * n / PX) * n + Math.floor(x * n / PX)];
    this.texture.needsUpdate = true;
  }
  dispose() { this.stop(); this.texture.dispose(); }
}
