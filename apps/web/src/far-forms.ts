// #8120: the simple form of a large thing seen from afar on a phone: its own shape at a coarse grid, in one small mesh, whatever kind it is.
// The whole picture of a house weighs half a megabyte and thousands of triangles; from 50 m off a phone shows its trims in less than a pixel.
import * as THREE from 'three';

/** Points of one grid step fall together, m. */
export const FAR_CELL_M = 0.4;
/** A thing with at least this radius never leaves the picture: beyond the near part it stands in its simple form, m. */
export const FAR_HALF_M = 1.5;

const v = new THREE.Vector3(), c = new THREE.Color(), inv = new THREE.Matrix4(), at = new THREE.Matrix4();

/** `root`'s simple form in its own frame, or null when it draws nothing yet (a model still on its way). */
export function farGeometry(root: THREE.Object3D, cell = FAR_CELL_M): THREE.BufferGeometry | null {
  const points = new Map<string, number>(), pos: number[] = [], tris = new Map<string, { i: [number, number, number]; clear: boolean; rgb: [number, number, number] }>();
  root.updateWorldMatrix(true, true); inv.copy(root.matrixWorld).invert();
  const near = (x: number, y: number, z: number): number => {
    const key = `${Math.round(x / cell)},${Math.round(y / cell)},${Math.round(z / cell)}`; let n = points.get(key);
    if (n === undefined) { n = pos.length / 3; points.set(key, n); pos.push(x, y, z); }
    return n;
  };
  root.traverseVisible((o) => {
    const mesh = o as THREE.Mesh, g = mesh.geometry; if (!mesh.isMesh || !g?.attributes.position || (mesh as THREE.SkinnedMesh).isSkinnedMesh) return;
    const p = g.attributes.position!, col = g.attributes.color, idx = g.index, mats = Array.isArray(mesh.material) ? mesh.material : null, many = (mesh as THREE.InstancedMesh).isInstancedMesh ? mesh as THREE.InstancedMesh : null;
    const parts = mats && g.groups.length ? g.groups : [{ start: 0, count: idx ? idx.count : p.count, materialIndex: 0 }];
    for (let k = 0; k < (many ? many.count : 1); k++) {
      at.multiplyMatrices(inv, mesh.matrixWorld); if (many) { const one = new THREE.Matrix4(); many.getMatrixAt(k, one); at.multiply(one); }
      for (const part of parts) {
        const mat = (mats ? mats[part.materialIndex ?? 0] : mesh.material) as (THREE.Material & { color?: THREE.Color }) | undefined; if (!mat || !mat.visible) continue;
        const clear = mat.transparent && mat.opacity < 0.7, flip = at.determinant() < 0 !== (mat.side === THREE.BackSide), both = mat.side === THREE.DoubleSide;
        const end = Math.min(part.start + part.count, idx ? idx.count : p.count);
        for (let t = part.start; t + 2 < end; t += 3) {
          const i = [0, 0, 0] as [number, number, number]; let r = 0, gr = 0, b = 0;
          for (let q = 0; q < 3; q++) {
            const n = idx ? idx.getX(t + q) : t + q; v.fromBufferAttribute(p, n).applyMatrix4(at); i[q] = near(v.x, v.y, v.z);
            c.setRGB(1, 1, 1); if (mat.color) c.copy(mat.color); r += c.r * (col ? col.getX(n) : 1); gr += c.g * (col ? col.getY(n) : 1); b += c.b * (col ? col.getZ(n) : 1);
          }
          if (i[0] === i[1] || i[1] === i[2] || i[0] === i[2]) continue;
          const rgb: [number, number, number] = [r / 3, gr / 3, b / 3], put = (x: number, y: number, z: number) => {   // each side of a wall is its own: only the one that faces the camera is drawn
            const lead = Math.min(x, y, z), way: [number, number, number] = lead === x ? [x, y, z] : lead === y ? [y, z, x] : [z, x, y], key = way.join(); if (!tris.has(key)) tris.set(key, { i: way, clear, rgb });
          };
          if (!flip || both) put(...i); if (flip || both) put(i[0], i[2], i[1]);
        }
      }
    }
  });
  if (!tris.size) return null;
  // a corner takes one colour: the same point is given again for each colour that meets there
  const seen = new Map<string, number>(), P: number[] = [], C: number[] = [], I: number[] = [], all = [...tris.values()], solid = all.filter((t) => !t.clear);
  for (const { i, rgb } of [...solid, ...all.filter((t) => t.clear)]) { const q = rgb.map((x) => Math.round(Math.min(1, x) * 31) * 8.2) as [number, number, number], tone = q.join(); for (const n of i) { const key = n + ' ' + tone; let k = seen.get(key); if (k === undefined) { k = P.length / 3; seen.set(key, k); P.push(pos[n * 3]!, pos[n * 3 + 1]!, pos[n * 3 + 2]!); C.push(...q); } I.push(k); } }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('color', new THREE.Uint8BufferAttribute(C, 3, true)); g.setIndex(I); g.computeBoundingSphere();
  g.addGroup(0, solid.length * 3, 0); if (all.length > solid.length) g.addGroup(solid.length * 3, (all.length - solid.length) * 3, 1);
  return g;
}

let materials: THREE.MeshLambertMaterial[] | null = null;
/** One look for all of them: flat faces in the thing's own colours, and one for what is seen through. */
export const farMaterials = (): THREE.MeshLambertMaterial[] => materials ??= [{}, { transparent: true, opacity: 0.4, depthWrite: false }].map((o) => new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true, ...o }));
