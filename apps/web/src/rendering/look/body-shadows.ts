/** Bodies that float over the ground stand in the sun like everything else and throw a shadow. Which: `subjects.bodies`.
 *
 *  The page draws a floating body without asking for a shadow (engine-view/floaters.ts), so its shadow maps never held one.
 *  Here it is asked for while the look is on. A scanned body has far more triangles than a shadow shows, so a coarse copy of
 *  it casts, which is drawn into the shadow maps only (gen-mesh/shadow-proxy.ts). What casts by itself is left alone.
 *
 *  The ground straight below gets no shade of its own: a body of 56 cm at 1.2 m hides about 6% of the sky, and in pictures
 *  with and without it nobody could tell them apart. */
import * as THREE from 'three';
import { ShadowProxyMesh, trackShadowProxies } from '../../gen-mesh/shadow-proxy.ts';
import { lookMatches } from './groups/subjects.ts';
import type { LookPatch, LookShader } from './registry.ts';

/** More triangles than this in one mesh: a coarse copy casts. */
const HEAVY = 4000;
/** Steps of the coarse copy's grid along the longest side: 1.75 cm for a body of 56 cm. */
const GRID = 32;

/** The same shape, coarser: the corners in each cell of a grid become one, at their middle. Positions only. */
export function coarseCopy(from: THREE.BufferGeometry, grid = GRID): THREE.BufferGeometry {
  const at = from.attributes.position, index = from.index, count = index?.count ?? at.count, x = new Float32Array(at.count), y = new Float32Array(at.count), z = new Float32Array(at.count);
  // the box holds the numbers as they are kept here, 32 bits each: one read as 64 could leave a corner just outside it
  const p = new THREE.Vector3(), min = new THREE.Vector3(Infinity, Infinity, Infinity), max = min.clone().negate(); for (let i = 0; i < at.count; i++) { p.fromBufferAttribute(at, i); x[i] = p.x; y[i] = p.y; z[i] = p.z; min.min(p.set(x[i], y[i], z[i])); max.max(p); }
  const cell = Math.max(max.x - min.x, max.y - min.y, max.z - min.z) / grid || 1, side = grid + 1;
  const own = new Uint32Array(at.count), cells = new Int32Array(side ** 3).fill(-1), sum: number[] = [], many: number[] = [];
  for (let i = 0; i < at.count; i++) {
    const key = Math.floor((x[i] - min.x) / cell) + side * (Math.floor((y[i] - min.y) / cell) + side * Math.floor((z[i] - min.z) / cell));
    let k = cells[key]; if (k < 0) { cells[key] = k = many.length; sum.push(0, 0, 0); many.push(0); }
    own[i] = k; sum[3 * k] += x[i]; sum[3 * k + 1] += y[i]; sum[3 * k + 2] += z[i]; many[k]++;
  }
  const corners: number[] = [], seen = new Set<number>(), n = many.length, corner = (i: number) => own[index ? index.getX(i) : i];
  for (let i = 0; i + 2 < count; i += 3) {
    const a = corner(i), b = corner(i + 1), c = corner(i + 2); if (a === b || b === c || c === a) continue;
    const key = a < b && a < c ? (a * n + b) * n + c : b < c ? (b * n + c) * n + a : (c * n + a) * n + b; if (seen.has(key)) continue;
    seen.add(key); corners.push(a, b, c);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(sum.map((v, i) => v / many[Math.floor(i / 3)]), 3)); g.setIndex(corners);
  g.computeBoundingSphere(); return g;
}

type Cast = { model: string; undo: (() => void)[]; /** Its meshes that do not cast yet. */ wait: THREE.Mesh[] };
/** What the page says a holder draws (engine-view/floaters.ts), as `subjects.bodies` names it. */
const nameOf = (holder: THREE.Object3D) => `body:${String(holder.userData.bodyModel)}`;
const named = (of: readonly string[], name: string) => lookMatches(of, null, { name, userData: {}, parent: null } as unknown as THREE.Object3D);

const meshesOf = (holder: THREE.Object3D) => { const all: THREE.Mesh[] = []; holder.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && !m.castShadow && !m.userData.shadowProxy) all.push(m); }); return all; };
/** It may cast itself: few triangles, or a shape that bends. */
const light = (m: THREE.Mesh) => (m.geometry.index?.count ?? m.geometry.attributes.position.count) / 3 <= HEAVY || (m as THREE.SkinnedMesh).isSkinnedMesh;

export class BodyShadows {
  private readonly scene: THREE.Scene;
  private readonly all = new Map<THREE.Object3D, Cast>();
  private readonly coarse = new Map<THREE.BufferGeometry, THREE.BufferGeometry>();
  private readonly unseen = new THREE.MeshBasicMaterial({ name: 'shadow-proxy', colorWrite: false, depthWrite: false, side: THREE.DoubleSide });
  constructor(scene: THREE.Scene) { this.scene = scene; }
  get count() { return this.all.size; }

  /** Once a frame: bodies come, go, and change from a stand-in to their model when that has loaded. A coarse copy takes 10 to
   *  30 ms to make, so one is made a frame, or all at once (`now`) while nobody sees the world yet; a body whose copy is
   *  still to come throws no shadow until then. */
  update(of: readonly string[], now = false): void {
    const here = new Set<THREE.Object3D>();
    if (of.length) for (const o of this.scene.children) if (o.name === 'floaters') for (const holder of o.children) here.add(holder);
    for (const [holder, { model, undo }] of this.all) if (!here.has(holder) || model !== nameOf(holder) || !named(of, model)) { for (const u of undo) u(); this.all.delete(holder); }
    let left = now ? Infinity : 1;
    for (const holder of here) {
      let b = this.all.get(holder); if (!b) { const model = nameOf(holder); if (!named(of, model)) continue; this.all.set(holder, b = { model, undo: [], wait: meshesOf(holder) }); }
      if (b.wait.length) b.wait = b.wait.filter((m) => {
        if (light(m)) { m.castShadow = true; b.undo.push(() => { m.castShadow = false; }); return false; }
        let g = this.coarse.get(m.geometry); if (!g) { if (left < 1) return true; left--; this.coarse.set(m.geometry, g = coarseCopy(m.geometry)); }
        b.undo.push(this.stand(m, g)); return false;
      });
    }
  }
  private stand(m: THREE.Mesh, g: THREE.BufferGeometry): () => void {
    const stand = new ShadowProxyMesh(g, this.unseen); stand.name = 'shadow-proxy'; stand.userData.shadowProxy = true; stand.castShadow = true;
    m.add(stand); trackShadowProxies(stand, this.scene);
    return () => { stand.removeFromParent(); };
  }
  dispose() { this.update([]); for (const g of this.coarse.values()) g.dispose(); this.coarse.clear(); this.unseen.dispose(); }
}

/** What a named body's surface wears: it stands in the shade of what stands still (#10272).
 *
 *  The page draws these bodies with `receiveShadow` off, which in three is a switch inside the shader: both of the sun's maps
 *  are there and nobody asks them. This asks the second one, which keeps the still things (WorldLook.bakedSunShadowChunk) and
 *  never a body, so none can shade itself with the coarse copy above. Each point asks for itself, through the same soft
 *  filter as the ground: a shadow's edge runs from the floor over the body. It takes no texture more. */
export const stillShade: LookPatch = {
  id: 'body-still-shade', order: 40,
  applies: (material, object, { subjects: { bodies } }, tier) => {
    if (tier !== 'full' || !bodies.length || !(material as THREE.MeshStandardMaterial).isMeshStandardMaterial) return false;
    for (let o = object; o; o = o.parent) if (typeof o.userData.bodyModel === 'string') return named(bodies, nameOf(o));
    return false;
  },
  patch: (shader) => askStillMap(shader),
};
const LIGHTS = '#include <lights_fragment_begin>';
/** Both maps where a surface receives shadows, else the still one alone. False where the page has no such map. With the map of
 *  a whole space (sun-shade.ts) the same choice stands there a second time, under names of its own. */
export function askStillMap(shader: LookShader, lights: string = THREE.ShaderChunk.lights_fragment_begin): boolean {
  const both = /\? min\( (getShadow\( directionalShadowMap\[ i \][^;]*\)), (getShadow\( directionalShadowMap\[ 1 \][^;]*\)) \) : 1\.0;/, whole = '? LOOK_SUN_SHADE : 1.0;';
  if (!shader.fragmentShader.includes(LIGHTS) || !both.test(lights) || (lights.includes('LOOK_SUN_SHADE') && !lights.includes(whole))) return false;
  const text = lights.replace(whole, '? LOOK_SUN_SHADE : LOOK_SUN_STILL;').replace(both, (_, own: string, still: string) => `? min( ${own}, ${still} ) : ${still};`);
  shader.fragmentShader = shader.fragmentShader.replace(LIGHTS, () => text);
  return true;
}
