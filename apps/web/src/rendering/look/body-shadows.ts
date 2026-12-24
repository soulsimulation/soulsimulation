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

/** More triangles than this in one mesh: a coarse copy casts. */
const HEAVY = 4000;
/** Steps of the coarse copy's grid along the longest side: 1.75 cm for a body of 56 cm. */
const GRID = 32;

/** The same shape, coarser: the corners in each cell of a grid become one, at their middle. Positions only. */
export function coarseCopy(from: THREE.BufferGeometry, grid = GRID): THREE.BufferGeometry {
  const at = from.attributes.position, index = from.index, count = index?.count ?? at.count, p = new THREE.Vector3();
  const { min, max } = new THREE.Box3().setFromBufferAttribute(at as THREE.BufferAttribute), cell = Math.max(max.x - min.x, max.y - min.y, max.z - min.z) / grid || 1;
  const own = new Uint32Array(at.count), cells = new Map<number, number>(), sum: number[] = [], many: number[] = [];
  for (let i = 0; i < at.count; i++) {
    p.fromBufferAttribute(at, i); const key = Math.floor((p.x - min.x) / cell) + 1024 * (Math.floor((p.y - min.y) / cell) + 1024 * Math.floor((p.z - min.z) / cell));
    let k = cells.get(key); if (k === undefined) { cells.set(key, k = many.length); sum.push(0, 0, 0); many.push(0); }
    own[i] = k; sum[3 * k] += p.x; sum[3 * k + 1] += p.y; sum[3 * k + 2] += p.z; many[k]++;
  }
  const corners: number[] = [], seen = new Set<number>(), n = many.length;
  for (let i = 0; i + 2 < count; i += 3) {
    const [a, b, c] = [i, i + 1, i + 2].map((k) => own[index ? index.getX(k) : k]); if (a === b || b === c || c === a) continue;
    const [x, y, z] = a < b && a < c ? [a, b, c] : b < c ? [b, c, a] : [c, a, b], key = (x * n + y) * n + z; if (seen.has(key)) continue;
    seen.add(key); corners.push(x, y, z);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(sum.map((v, i) => v / many[Math.floor(i / 3)]), 3)); g.setIndex(corners);
  g.computeBoundingSphere(); return g;
}

type Cast = { model: string; undo: (() => void)[] };
/** What the page says a holder draws (engine-view/floaters.ts), as `subjects.bodies` names it. */
const nameOf = (holder: THREE.Object3D) => `body:${String(holder.userData.bodyModel)}`;
const named = (of: readonly string[], name: string) => lookMatches(of, null, { name, userData: {}, parent: null } as unknown as THREE.Object3D);

export class BodyShadows {
  private readonly scene: THREE.Scene;
  private readonly all = new Map<THREE.Object3D, Cast>();
  private readonly coarse = new Map<THREE.BufferGeometry, THREE.BufferGeometry>();
  private readonly unseen = new THREE.MeshBasicMaterial({ name: 'shadow-proxy', colorWrite: false, depthWrite: false, side: THREE.DoubleSide });
  constructor(scene: THREE.Scene) { this.scene = scene; }
  get count() { return this.all.size; }

  /** Once a frame: bodies come, go, and change from a stand-in to their model when that has loaded. */
  update(of: readonly string[]): void {
    const here = new Set<THREE.Object3D>();
    if (of.length) for (const o of this.scene.children) if (o.name === 'floaters') for (const holder of o.children) here.add(holder);
    for (const [holder, { model, undo }] of this.all) if (!here.has(holder) || model !== nameOf(holder) || !named(of, model)) { for (const u of undo) u(); this.all.delete(holder); }
    for (const holder of here) { const model = nameOf(holder); if (!this.all.has(holder) && named(of, model)) this.all.set(holder, { model, undo: this.take(holder) }); }
  }
  private take(holder: THREE.Object3D): (() => void)[] {
    const casters: THREE.Mesh[] = [];
    holder.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && !m.castShadow && !m.userData.shadowProxy) casters.push(m); });
    return casters.map((m) => this.cast(m));
  }
  private cast(m: THREE.Mesh): () => void {
    const triangles = (m.geometry.index?.count ?? m.geometry.attributes.position.count) / 3;
    if (triangles <= HEAVY || (m as THREE.SkinnedMesh).isSkinnedMesh) { m.castShadow = true; return () => { m.castShadow = false; }; }
    let g = this.coarse.get(m.geometry); if (!g) this.coarse.set(m.geometry, g = coarseCopy(m.geometry));
    const stand = new ShadowProxyMesh(g, this.unseen); stand.name = 'shadow-proxy'; stand.userData.shadowProxy = true; stand.castShadow = true;
    m.add(stand); trackShadowProxies(stand, this.scene);
    return () => { stand.removeFromParent(); };
  }
  dispose() { this.update([]); for (const g of this.coarse.values()) g.dispose(); this.coarse.clear(); this.unseen.dispose(); }
}
