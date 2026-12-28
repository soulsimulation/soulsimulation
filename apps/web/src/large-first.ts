/** Of the solid things that are drawn after one another, those that fill much of the picture come first: whatever is painted before a
 *  house or a dome that stands in front of it is worked out in full and then covered. The rest keeps three's own order, by material and
 *  then from near to far, so a picture has no more changes of material than before. The land comes last by its own order (ground-order.ts).
 *
 *  A thing counts by the box around it as it lies on the screen. One that the eye is inside of does not count: it is around everything
 *  else, not in front of it. Nor do many copies drawn at once, whose box is mostly air. */
import type * as THREE from 'three';

type Item = { id: number; object: THREE.Object3D; geometry: THREE.BufferGeometry | null; material: THREE.Material; groupOrder: number; renderOrder: number; z: number; materialVariant?: number };
type Eye = { projectionMatrix: { elements: ArrayLike<number> }; matrixWorldInverse: { elements: ArrayLike<number> } };

/** The part of the picture, 0 to 1, that the box around a thing takes; 0 where the eye is in the box. */
export function shareOfPicture(object: THREE.Object3D, geometry: THREE.BufferGeometry, eye: Eye, least = 0): number {
  const s = geometry.boundingSphere, w = object.matrixWorld.elements, v = eye.matrixWorldInverse.elements, p = eye.projectionMatrix.elements; if (!s) return 0;
  // the ball around it first: most things are far too small, and are done with here
  const { x, y, z } = s.center, X = w[0]! * x + w[4]! * y + w[8]! * z + w[12]!, Y = w[1]! * x + w[5]! * y + w[9]! * z + w[13]!, Z = w[2]! * x + w[6]! * y + w[10]! * z + w[14]!;
  const deep = -(v[2]! * X + v[6]! * Y + v[10]! * Z + v[14]!), r = s.radius * Math.sqrt(Math.max(w[0]! ** 2 + w[1]! ** 2 + w[2]! ** 2, w[4]! ** 2 + w[5]! ** 2 + w[6]! ** 2, w[8]! ** 2 + w[9]! ** 2 + w[10]! ** 2));
  if (deep + r <= 0 || deep > r && r * r * p[0]! * p[5]! < least * (deep - r) ** 2) return 0;
  const b = geometry.boundingBox ?? (geometry.computeBoundingBox(), geometry.boundingBox!), at: [number, number, number][] = [];
  for (let i = 0; i < 8; i++) {
    const a = i & 1 ? b.max.x : b.min.x, c = i & 2 ? b.max.y : b.min.y, d = i & 4 ? b.max.z : b.min.z;
    const gx = w[0]! * a + w[4]! * c + w[8]! * d + w[12]!, gy = w[1]! * a + w[5]! * c + w[9]! * d + w[13]!, gz = w[2]! * a + w[6]! * c + w[10]! * d + w[14]!;
    at.push([p[0]! * (v[0]! * gx + v[4]! * gy + v[8]! * gz + v[12]!), p[5]! * (v[1]! * gx + v[5]! * gy + v[9]! * gz + v[13]!), -(v[2]! * gx + v[6]! * gy + v[10]! * gz + v[14]!)]);
  }
  const NEAR = 0.1; let x0 = 1, x1 = -1, y0 = 1, y1 = -1; const seen = (sx: number, sy: number) => { x0 = Math.min(x0, sx); x1 = Math.max(x1, sx); y0 = Math.min(y0, sy); y1 = Math.max(y1, sy); };
  for (let i = 0; i < 8; i++) {
    const a = at[i]!; if (a[2] >= NEAR) seen(a[0] / a[2], a[1] / a[2]);
    // where an edge of the box goes past the eye, it is seen up to there
    for (const k of [1, 2, 4]) { const c = at[i ^ k]!; if (i & k || a[2] >= NEAR === c[2] >= NEAR) continue; const t = (NEAR - a[2]) / (c[2] - a[2]); seen((a[0] + (c[0] - a[0]) * t) / NEAR, (a[1] + (c[1] - a[1]) * t) / NEAR); }
  }
  const share = Math.max(0, Math.min(1, x1) - Math.max(-1, x0)) * Math.max(0, Math.min(1, y1) - Math.max(-1, y0)) / 4; if (share <= least) return 0;
  // is the eye in the box? Asked in the thing's own measure: the box has no turn there
  const ex = -(v[0]! * v[12]! + v[1]! * v[13]! + v[2]! * v[14]!) - w[12]!, ey = -(v[4]! * v[12]! + v[5]! * v[13]! + v[6]! * v[14]!) - w[13]!, ez = -(v[8]! * v[12]! + v[9]! * v[13]! + v[10]! * v[14]!) - w[14]!;
  const own = (i: number) => (w[i]! * ex + w[i + 1]! * ey + w[i + 2]! * ez) / (w[i]! ** 2 + w[i + 1]! ** 2 + w[i + 2]! ** 2 || 1), ox = own(0), oy = own(4), oz = own(8);
  return ox > b.min.x && ox < b.max.x && oy > b.min.y && oy < b.max.y && oz > b.min.z && oz < b.max.z ? 0 : share;
}

/** For `renderer.setOpaqueSort`. The things that fill more than `least` of the picture are found once a picture, as its order is asked for. */
export function largeFirst(renderer: Pick<THREE.WebGLRenderer, 'info' | 'renderLists'>, scene: THREE.Scene, eye: Eye, least = 1 / 6): (a: Item, b: Item) => number {
  const large = new Set<THREE.Object3D>(); let picture = -1;
  const find = () => {
    large.clear();
    for (const { object: o, geometry: g, renderOrder } of renderer.renderLists.get(scene, 0).opaque as Item[]) {
      const many = o as THREE.InstancedMesh & THREE.BatchedMesh & THREE.SkinnedMesh;
      if (renderOrder === 0 && g && !many.isInstancedMesh && !many.isBatchedMesh && !many.isSkinnedMesh && !(g as THREE.InstancedBufferGeometry).isInstancedBufferGeometry && shareOfPicture(o, g, eye, least) > least) large.add(o);
    }
  };
  return (a, b) => {
    if (renderer.info.render.frame !== picture) { picture = renderer.info.render.frame; find(); }
    return a.groupOrder - b.groupOrder || a.renderOrder - b.renderOrder || (large.size ? +large.has(b.object) - +large.has(a.object) : 0)
      || a.material.id - b.material.id || (a.materialVariant ?? 0) - (b.materialVariant ?? 0) || a.z - b.z || a.id - b.id;
  };
}
