// #11471: Build's "Ground": press on the ground for the middle, drag for the size, let go and it is so. The ring that shows
// the size lies on the ground as it is drawn, and is interface only; what is asked of the world is `ground-edit.ts`'s.
import * as THREE from 'three';
import { placeKind, type BuildNode } from '../v2-engine/creator-build.ts';
import { buildingAt, groundOps, RADIUS, shapeSaid, tilesOf, type Asking, type Shape } from '../v2-engine/ground-edit.ts';
import { kindSize, thingSize } from './edit-preview.ts';

export { buildingAt, shapeSaid };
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

const AROUND = 96, WIDE = 0.18, OVER = 0.08;
/** The ring on the ground. */
export class GroundRing {
  private readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  private readonly at = new Float32Array((AROUND + 1) * 2 * 3);
  constructor(scene: THREE.Object3D | undefined) {
    const g = new THREE.BufferGeometry(), index: number[] = [];
    for (let i = 0; i < AROUND; i++) index.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2);
    g.setAttribute('position', new THREE.BufferAttribute(this.at, 3)); g.setIndex(index);
    this.mesh = new THREE.Mesh(g, new THREE.MeshBasicMaterial({ color: '#ffb02e', depthTest: false, transparent: true, opacity: 0.95, side: THREE.DoubleSide }));
    this.mesh.renderOrder = 998; this.mesh.visible = false; this.mesh.frustumCulled = false; this.mesh.name = 'ground-ring'; scene?.add(this.mesh);
  }
  get shown(): boolean { return this.mesh.visible; }
  /** Lays the ring round `c` on the ground `height` tells, a little wider where it is seen from far (`far`, m to the camera). */
  show([cx, cz]: Point, r: number, height: (x: number, z: number) => number, far = 20): void {
    const w = WIDE * Math.max(1, far / 25);
    for (let i = 0; i <= AROUND; i++) for (const [k, q] of [r - w, r].entries()) {
      const a = (i / AROUND) * 2 * Math.PI, x = cx + Math.max(0, q) * Math.cos(a), z = cz + Math.max(0, q) * Math.sin(a), o = (i * 2 + k) * 3;
      this.at[o] = x; this.at[o + 1] = height(x, z) + OVER; this.at[o + 2] = z;
    }
    this.mesh.geometry.attributes.position!.needsUpdate = true; this.mesh.visible = true;
  }
  hide(): void { this.mesh.visible = false; }
  dispose(): void { this.mesh.removeFromParent(); this.mesh.geometry.dispose(); this.mesh.material.dispose(); }
}
