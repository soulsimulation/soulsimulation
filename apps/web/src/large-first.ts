/** What stands in front of a picture is drawn before what it hides. three.js draws solid things by the age of their material: the plants
 *  in a glass dome before the dome, each worked out in full and then covered. So a material whose things together fill much of the picture
 *  comes first, if the eye is outside of the box around them all: a building seen from the street, not the hall one stands in, nor a town
 *  all round. The rest keeps three's order, by material and then from near to far, so a picture has no more changes of material than
 *  before. The land comes last by its own order (ground-order.ts). Many copies drawn at once don't count: their box is mostly air. */
import type * as THREE from 'three';

type Item = { id: number; object: THREE.Object3D; geometry: THREE.BufferGeometry | null; material: THREE.Material; groupOrder: number; renderOrder: number; z: number; materialVariant?: number };
type Eye = { projectionMatrix: { elements: ArrayLike<number> }; matrixWorldInverse: { elements: ArrayLike<number> } };
/** Least x, y, z, then most, in the world. */
export type Box = [number, number, number, number, number, number];

/** Makes `box` hold a thing too. A geometry that has no box yet gives the one around its ball: nothing is worked out here. */
export function holdToo(box: Box, object: THREE.Object3D, geometry: THREE.BufferGeometry): void {
  const w = object.matrixWorld.elements, b = geometry.boundingBox, s = geometry.boundingSphere; if (!b && !s) return;
  const c = b ? [(b.min.x + b.max.x) / 2, (b.min.y + b.max.y) / 2, (b.min.z + b.max.z) / 2] : [s!.center.x, s!.center.y, s!.center.z], h = b ? [(b.max.x - b.min.x) / 2, (b.max.y - b.min.y) / 2, (b.max.z - b.min.z) / 2] : [s!.radius, s!.radius, s!.radius];
  for (let i = 0; i < 3; i++) {
    const at = w[i]! * c[0]! + w[i + 4]! * c[1]! + w[i + 8]! * c[2]! + w[i + 12]!, far = Math.abs(w[i]!) * h[0]! + Math.abs(w[i + 4]!) * h[1]! + Math.abs(w[i + 8]!) * h[2]!;
    box[i] = Math.min(box[i]!, at - far); box[i + 3] = Math.max(box[i + 3]!, at + far);
  }
}

/** The part of the picture, 0 to 1, that a box takes; 0 where the eye is in it. */
export function shareOfPicture(box: Box, eye: Eye): number {
  const v = eye.matrixWorldInverse.elements, p = eye.projectionMatrix.elements, NEAR = 0.1, own = (i: number) => -(v[i]! * v[12]! + v[i + 1]! * v[13]! + v[i + 2]! * v[14]!), at: [number, number, number][] = [];
  if ([0, 1, 2].every((i) => own(i * 4) > box[i]! && own(i * 4) < box[i + 3]!)) return 0;
  for (let i = 0; i < 8; i++) {
    const x = box[i & 1 ? 3 : 0]!, y = box[i & 2 ? 4 : 1]!, z = box[i & 4 ? 5 : 2]!;
    at.push([p[0]! * (v[0]! * x + v[4]! * y + v[8]! * z + v[12]!), p[5]! * (v[1]! * x + v[5]! * y + v[9]! * z + v[13]!), -(v[2]! * x + v[6]! * y + v[10]! * z + v[14]!)]);
  }
  let x0 = 1, x1 = -1, y0 = 1, y1 = -1; const seen = (x: number, y: number) => { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); };
  for (let i = 0; i < 8; i++) {
    const a = at[i]!; if (a[2] >= NEAR) seen(a[0] / a[2], a[1] / a[2]);
    // an edge of the box that goes past the eye is seen up to there
    for (const k of [1, 2, 4]) { const c = at[i ^ k]!; if (i & k || a[2] >= NEAR === c[2] >= NEAR) continue; const t = (NEAR - a[2]) / (c[2] - a[2]); seen((a[0] + (c[0] - a[0]) * t) / NEAR, (a[1] + (c[1] - a[1]) * t) / NEAR); }
  }
  return Math.max(0, Math.min(1, x1) - Math.max(-1, x0)) * Math.max(0, Math.min(1, y1) - Math.max(-1, y0)) / 4;
}

/** The materials that come first in a picture of these things: those that take more than `least` of it. */
export function inFront(items: readonly Item[], eye: Eye, least: number): Set<THREE.Material> {
  const boxes = new Map<THREE.Material, Box>(), first = new Set<THREE.Material>();
  for (const { object, geometry, material, renderOrder } of items) {
    const many = object as THREE.InstancedMesh & THREE.BatchedMesh & THREE.SkinnedMesh;
    if (renderOrder !== 0 || !geometry || many.isInstancedMesh || many.isBatchedMesh || many.isSkinnedMesh || (geometry as THREE.InstancedBufferGeometry).isInstancedBufferGeometry) continue;
    let box = boxes.get(material); if (!box) boxes.set(material, box = [Infinity, Infinity, Infinity, -Infinity, -Infinity, -Infinity]);
    holdToo(box, object, geometry);
  }
  for (const [material, box] of boxes) if (box[0] <= box[3] && shareOfPicture(box, eye) > least) first.add(material);
  return first;
}

/** For `renderer.setOpaqueSort`: what comes first is found once a picture, as its order is asked for. */
export function largeFirst(renderer: Pick<THREE.WebGLRenderer, 'info' | 'renderLists'>, scene: THREE.Scene, eye: Eye, least = 1 / 6): (a: Item, b: Item) => number {
  let first = new Set<THREE.Material>(), picture = -1;
  return (a, b) => {
    if (renderer.info.render.frame !== picture) { picture = renderer.info.render.frame; first = inFront(renderer.renderLists.get(scene, 0).opaque as Item[], eye, least); }
    return a.groupOrder - b.groupOrder || a.renderOrder - b.renderOrder || (first.size && a.material !== b.material ? +first.has(b.material) - +first.has(a.material) : 0)
      || a.material.id - b.material.id || (a.materialVariant ?? 0) - (b.materialVariant ?? 0) || a.z - b.z || a.id - b.id;
  };
}
