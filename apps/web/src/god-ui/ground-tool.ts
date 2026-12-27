// #11471: Build's "Ground": press on the ground for the middle, drag for the size, let go and it is so. The ring that shows
// the size lies on the ground as it is drawn, and is interface only; what is asked of the world is `ground-edit.ts`'s.
import * as THREE from 'three';
import { placedAt, placeKind, type BuildNode } from '../v2-engine/creator-build.ts';
import { groundOps, inTheWay, RADIUS, shapeSaid, tilesOf, toBe, type Asking, type Shape } from '../v2-engine/ground-edit.ts';
import { kindSize, thingSize } from './edit-preview.ts';

export { inTheWay, shapeSaid };
export type { Shape };
type Point = [number, number];
/** What the tool reads of the entity layer: the ground as it is drawn, and what is held of a large world's. */
export type GroundLayer = { model?: { terrain: { sample(x: number, z: number): number } } | null; land?: { tileAt(tx: number, tz: number): Float32Array | undefined } | null };

/** What was done, in words: a verb, the size, and what went along. */
export function done(shape: Shape, r: number, moved: number): string {
  const what = { raise: 'Raised the ground', lower: 'Lowered the ground', flat: 'Made the ground flat', water: 'Dug a pond' }[shape];
  const along = moved ? ` ${moved === 1 ? 'One thing' : `${moved} things`} went along.` : '';
  return `${what}: ${shapeSaid(shape, r)}.${along}`;
}

/** The radius of a drag from `c` to `to`, m, by whole half metres, so that what is said is what is made. */
export const radiusOf = (c: Point, to: Point): number => Math.min(RADIUS[1], Math.max(RADIUS[0], Math.round(Math.hypot(to[0] - c[0], to[1] - c[1]) * 2) / 2));

/** The edit for a shape on the world as the page has it now; or why not. */
export async function ask(nodes: ReadonlyMap<string, BuildNode>, layer: GroundLayer | undefined, shape: Shape, c: Point, r: number, pinned: readonly string[], entries: readonly unknown[] | null): Promise<Asking> {
  const ground = tilesOf(nodes, layer?.land);
  if (!ground) return { why: 'The ground of this world can\'t be shaped here.' };
  return groundOps(nodes, ground, shape, c, r, placeKind(nodes, pinned), (n) => thingSize(n, (k) => kindSize(k, entries)));
}

/** The circle that goes round thing `id` as it stands: what a shape can't go under is shown by it. Null: it has no size here (a Soul). */
export function roundThing(nodes: ReadonlyMap<string, BuildNode>, id: string, entries: readonly unknown[] | null): { c: Point; r: number } | null {
  const n = nodes.get(id), at = n && placedAt(nodes, id), size = n && thingSize(n, (k) => kindSize(k, entries));
  return at && size ? { c: [at[0], at[2]], r: Math.hypot(size[0], size[2]) / 2 + 0.3 } : null;
}

const AROUND = 96, WIDE = 0.18, OVER = 0.08;
/** The shape inside the ring: so many circles, so many points on each; a line on every fourth of both. */
const CIRCLES = 16, POINTS = 48, LINE = 4;
/** The ring on the ground, and in it the ground as it would be. */
export class GroundRing {
  private readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  private readonly at = new Float32Array((AROUND + 1) * 2 * 3);
  private readonly form: THREE.Group;
  private readonly to = new Float32Array((CIRCLES + 1) * POINTS * 3);
  constructor(scene: THREE.Object3D | undefined) {
    const g = new THREE.BufferGeometry(), index: number[] = [];
    for (let i = 0; i < AROUND; i++) index.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2);
    g.setAttribute('position', new THREE.BufferAttribute(this.at, 3)); g.setIndex(index);
    this.mesh = new THREE.Mesh(g, new THREE.MeshBasicMaterial({ color: '#ffb02e', depthTest: false, transparent: true, opacity: 0.95, side: THREE.DoubleSide }));
    this.mesh.renderOrder = 998; this.mesh.visible = false; this.mesh.frustumCulled = false; this.mesh.name = 'ground-ring'; scene?.add(this.mesh);
    const face: number[] = [], line: number[] = [], k = (i: number, j: number) => i * POINTS + (j % POINTS);
    for (let i = 0; i < CIRCLES; i++) for (let j = 0; j < POINTS; j++) {
      face.push(k(i, j), k(i + 1, j), k(i, j + 1), k(i + 1, j), k(i + 1, j + 1), k(i, j + 1));
      if (i && i % LINE === 0) line.push(k(i, j), k(i, j + 1));
      if (j % LINE === 0) line.push(k(i, j), k(i + 1, j));
    }
    const to = new THREE.BufferAttribute(this.to, 3), of = (index: number[]) => new THREE.BufferGeometry().setAttribute('position', to).setIndex(index), see = { depthTest: false, transparent: true };
    this.form = new THREE.Group(); this.form.visible = false; this.form.name = 'ground-to-be';
    this.form.add(new THREE.Mesh(of(face), new THREE.MeshBasicMaterial({ ...see, opacity: 0.16, side: THREE.DoubleSide })), new THREE.LineSegments(of(line), new THREE.LineBasicMaterial({ ...see, opacity: 0.6 })));
    for (const o of this.form.children) { o.renderOrder = 997; o.frustumCulled = false; }
    scene?.add(this.form);
  }
  get shown(): boolean { return this.mesh.visible; }
  /** Lays the ring round `c` on the ground `height` tells, a little wider where it is seen from far (`far`, m to the camera);
   *  with a `shape`, the ground in it as that would leave it. */
  show([cx, cz]: Point, r: number, height: (x: number, z: number) => number, far = 20, shape?: Shape): void {
    const w = WIDE * Math.max(1, far / 25);
    for (let i = 0; i <= AROUND; i++) for (const [k, q] of [r - w, r].entries()) {
      const a = (i / AROUND) * 2 * Math.PI, x = cx + Math.max(0, q) * Math.cos(a), z = cz + Math.max(0, q) * Math.sin(a), o = (i * 2 + k) * 3;
      this.at[o] = x; this.at[o + 1] = height(x, z) + OVER; this.at[o + 2] = z;
    }
    this.mesh.geometry.attributes.position!.needsUpdate = true; this.mesh.visible = true;
    const to = shape ? toBe(shape, [cx, cz], r, height) : null; this.form.visible = !!to; if (!to) return;
    for (let i = 0; i <= CIRCLES; i++) for (let j = 0; j < POINTS; j++) {
      const a = (j / POINTS) * 2 * Math.PI, x = cx + (r * i / CIRCLES) * Math.cos(a), z = cz + (r * i / CIRCLES) * Math.sin(a), o = (i * POINTS + j) * 3;
      this.to[o] = x; this.to[o + 1] = to(x, z) + OVER; this.to[o + 2] = z;
    }
    for (const o of this.form.children as (THREE.Mesh | THREE.LineSegments)[]) { o.geometry.attributes.position!.needsUpdate = true; (o.material as THREE.MeshBasicMaterial).color.set(shape === 'water' ? '#4a9fe0' : '#ffb02e'); }
  }
  hide(): void { this.mesh.visible = false; this.form.visible = false; }
  dispose(): void { for (const o of [this.mesh, ...this.form.children as THREE.Mesh[]]) { o.geometry.dispose(); (o.material as THREE.Material).dispose(); } this.mesh.removeFromParent(); this.form.removeFromParent(); }
}
