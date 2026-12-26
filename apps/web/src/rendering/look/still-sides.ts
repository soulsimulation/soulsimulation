/** Which side of a space's walls a thing stands on (#10211). The map of the whole space (still-sun.ts) answers for what stands
 *  in its box; the shadow of everything outside stays in the page's own square near the camera, as it is without that map.
 *  Each thing throws its shadow in one of the two, never in both and never in none.
 *
 *  Copies drawn together may stand on both sides: a world's stones of one kind are one mesh. Then the map gets a mesh of the
 *  copies inside, and the page's square the copies outside, in blocks, so that not all of a world's stones are drawn for the
 *  few near by. Of several models drawn together (BatchedMesh) the copies of the other side are passed over. */
import * as THREE from 'three';
import { countOf, isMany, matricesOf, movesOf, printOf, slotsOf } from './still-things.ts';

export type Box = readonly [number, number, number, number, number, number];
/** The width of a block of copies outside, metres. */
const BLOCK = 48;
/** How far a thing of one piece may stick out, metres: the map has a rim that wide. A whole building a tenth of its size: the
 *  bounds of a turned thing are wider than it is, and the box is drawn round it. */
const OVER = 0.4, BUILDING = 20, PART = 0.1;

/** Copies on both sides. Of an InstancedMesh: a mesh of the ones inside, and those outside in blocks; of a BatchedMesh: their numbers.
 *  Copies on their way (still-things.ts) count as outside wherever they are; of an InstancedMesh they have a mesh of their own, which goes with them. */
export type Sides = { inside?: THREE.InstancedMesh; blocks: readonly THREE.InstancedMesh[]; in: readonly number[]; out: readonly number[]; loose?: { mesh: THREE.InstancedMesh; which: readonly number[] } };
/** What is known of copies beside where they stand. */
export type Copies = { loose: ReadonlySet<number>; version: number };
export type Side = 'in' | 'out' | Sides;

const at = new THREE.Matrix4(), ball = new THREE.Sphere(), bounds = new THREE.Box3();
const within = ([x0, , z0, x1, y1, z1]: Box, x: number, y: number, z: number, r: number) => x - r >= x0 && x + r <= x1 && z - r >= z0 && z + r <= z1 && y + r <= y1;
const sphereOf = (g: THREE.BufferGeometry) => { if (!g.boundingSphere) g.computeBoundingSphere(); return g.boundingSphere!; };

type BatchInside = { _instanceInfo: { active: boolean }[] };
/** Of the copies there are, the numbers of those inside and outside. */
function sort(m: THREE.InstancedMesh | THREE.BatchedMesh, box: Box, loose?: ReadonlySet<number>) {
  const inside: number[] = [], outside: number[] = [], going: number[] = [], batch = (m as THREE.BatchedMesh).isBatchedMesh ? m as THREE.BatchedMesh : null, info = batch && (batch as unknown as BatchInside)._instanceInfo, places = matricesOf(m);
  for (let i = 0, n = slotsOf(m); i < n; i++) {
    const k = i * 16; if (info ? !info[i].active : !(places[k] || places[k + 5] || places[k + 10])) continue;   // taken out
    if (loose?.has(i)) { going.push(i); continue; }
    if (batch) { batch.getMatrixAt(i, at); if (!batch.getBoundingSphereAt(batch.getGeometryIdAt(i), ball)) continue; } else { (m as unknown as THREE.InstancedMesh).getMatrixAt(i, at); ball.copy(sphereOf(m.geometry)); }
    const { center, radius } = ball.applyMatrix4(at.premultiply(m.matrixWorld)); (within(box, center.x, center.y, center.z, radius) ? inside : outside).push(i);
  }
  return { inside, outside, going };
}
function some(m: THREE.InstancedMesh, which: readonly number[]): THREE.InstancedMesh {
  const o = new THREE.InstancedMesh(m.geometry, m.material, which.length); o.name = m.name; o.castShadow = true; o.matrixAutoUpdate = o.matrixWorldAutoUpdate = false; o.matrixWorld.copy(m.matrixWorld);
  which.forEach((i, n) => { m.getMatrixAt(i, at); o.setMatrixAt(n, at); }); o.computeBoundingSphere();
  return o;
}
function sideOf(m: THREE.Mesh, box: Box, loose?: ReadonlySet<number>): Side {
  if (isMany(m)) {
    const { inside, outside, going } = sort(m, box, loose); if (!outside.length && !going.length) return 'in';
    if ((m as THREE.BatchedMesh).isBatchedMesh) return inside.length ? { blocks: [], in: inside, out: [...outside, ...going] } : 'out';
    const many = m as unknown as THREE.InstancedMesh, cells = new Map<string, number[]>();
    for (const i of outside) { many.getMatrixAt(i, at); at.premultiply(m.matrixWorld); const key = `${Math.floor(at.elements[12] / BLOCK)},${Math.floor(at.elements[14] / BLOCK)}`, of = cells.get(key); if (of) of.push(i); else cells.set(key, [i]); }
    return { inside: inside.length ? some(many, inside) : undefined, blocks: [...cells.values()].map((of) => some(many, of)), in: inside, out: outside, loose: going.length ? { mesh: some(many, going), which: going } : undefined };
  }
  if (!m.geometry.boundingBox) m.geometry.computeBoundingBox();
  const { min, max } = bounds.copy(m.geometry.boundingBox!).applyMatrix4(m.matrixWorld); if (!(max.x >= min.x)) return 'in';   // no corners, or none that say where
  const size = Math.max(max.x - min.x, max.z - min.z), over = size > BUILDING ? PART * size : OVER;
  return min.x >= box[0] - over && max.x <= box[3] + over && min.z >= box[2] - over && max.z <= box[5] + over && max.y <= box[4] + over ? 'in' : 'out';
}

/** The sides of everything that casts, kept until it stands otherwise. */
export class StillSides {
  private readonly known = new Map<THREE.Mesh, { print: string; side: Side }>();
  of(m: THREE.Mesh, box: Box, copies?: Copies): Side {
    const print = `${box.join()} ${printOf(m.matrixWorld)} ${m.geometry.uuid}${copies ? ` ${copies.version} ${[...copies.loose].join()}` : isMany(m) ? ` ${movesOf(m)} ${countOf(m)}` : ''}`, was = this.known.get(m); if (was?.print === print) return was.side;
    if (was) free(was.side);
    const side = sideOf(m, box, copies?.loose); this.known.set(m, { print, side }); return side;
  }
  /** Forgets whatever casts no longer. */
  keep(now: { has(m: THREE.Mesh): boolean }) { for (const [m, { side }] of this.known) if (!now.has(m)) { free(side); this.known.delete(m); } }
  dispose() { this.keep(new Map()); }
}
const free = (side: Side) => { if (typeof side === 'object') for (const o of [side.inside, ...side.blocks, side.loose?.mesh]) o?.dispose(); };

/** The copies of `m` on their way, where they are now. */
export function follow({ mesh, which }: NonNullable<Sides['loose']>, m: THREE.Mesh): THREE.InstancedMesh {
  which.forEach((i, n) => { (m as THREE.InstancedMesh).getMatrixAt(i, at); mesh.setMatrixAt(n, at); }); mesh.instanceMatrix.needsUpdate = true; mesh.computeBoundingSphere();
  return dress(mesh, m);
}
/** `copy` stands for some copies of `m`: it looks as that does now. */
export function dress(copy: THREE.InstancedMesh, m: THREE.Mesh): THREE.InstancedMesh {
  copy.material = m.material; copy.customDepthMaterial = m.customDepthMaterial; copy.layers.mask = m.layers.mask; copy.frustumCulled = true;
  return copy;
}
/** These copies of a batch are not drawn until the function that comes back is called. */
export function passOver(m: THREE.BatchedMesh, which: readonly number[]): () => void {
  const info = (m as unknown as BatchInside)._instanceInfo, hidden = which.filter((i) => info[i]?.active && m.getVisibleAt(i)); for (const i of hidden) m.setVisibleAt(i, false);
  return () => { for (const i of hidden) if (info[i]?.active) m.setVisibleAt(i, true); };
}
