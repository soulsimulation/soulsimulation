// #8120: the simple form of a large thing seen from afar on a phone: its own shape at a coarse grid, in one small mesh, whatever kind it is.
// Its panes light up after dark by the same rule as the whole one's (gen-mesh/building-windows.ts, home-windows.ts), so no window changes as one comes near.
// The whole picture of a house weighs half a megabyte and thousands of triangles; from 50 m off a phone shows its trims in less than a pixel.
import * as THREE from 'three';

/** Points of one grid step fall together, m. */
export const FAR_CELL_M = 0.4;
/** A thing with at least this radius never leaves the picture: beyond the near part it stands in its simple form, m. */
export const FAR_HALF_M = 1.5;

const fract = (x: number) => x - Math.floor(x);
/** The shaders' hash of a pane's place (`edenRh`, `homeHash`). */
function hash(x: number, y: number, z: number): number { let a = fract(x * .1031), b = fract(y * .1030), d = fract(z * .0973); const k = a * (b + 33.33) + b * (a + 33.33) + d * (d + 33.33); a += k; b += k; d += k; return fract((a + b) * d); }
const w = new THREE.Vector3(), N = new THREE.Vector3(), turn = new THREE.Matrix3();
/** When the pane corner `i` of `g` is a window's: [its threshold, its second number, 255 for a home's]; `world`: from the shape's frame to the world. */
function paneOf(g: THREE.BufferGeometry, i: number, world: THREE.Matrix4): [number, number, number] | null {
  const pane = g.attributes.edenPane, n = g.attributes.normal, home = g.attributes.edenHome; if (!pane || !n || Math.abs(pane.getZ(i)) <= .01) return null;
  N.fromBufferAttribute(n, i).applyMatrix3(turn.setFromMatrix4(world)); const size = Math.max(N.length(), 1e-4); N.divideScalar(size);
  const l = Math.hypot(N.z, N.x) || 1, tx = N.z / l, tz = -N.x / l, wide = home ? pane.getZ(i) : Math.abs(pane.getZ(i)), off = (pane.getX(i) - wide * .5) * (home ? size : 1);
  w.fromBufferAttribute(g.attributes.position!, i).applyMatrix4(world); w.x -= tx * off; w.z -= tz * off;
  if (!home) return [hash(Math.floor(w.x * 2 + .5) + 17, Math.floor((w.y - pane.getY(i)) * 2 + .5) + 3, Math.floor(w.z * 2 + .5) + 5), 0, 0];
  const hx = home.getX(i), hy = home.getY(i), sx = Math.floor(w.x - (tx * hx + N.x * hy) * size + .4963), sz = Math.floor(w.z - (tz * hx + N.z * hy) * size + .4963);
  return [hash(sx, sz, 7), hash(sx + Math.floor(hx * 8 + .5) * 3, sz + Math.floor(hy * 8 + .5) * 5, 19), 1];
}

const v = new THREE.Vector3(), c = new THREE.Color(), inv = new THREE.Matrix4(), at = new THREE.Matrix4(), world = new THREE.Matrix4(), one = new THREE.Matrix4();

/** `root`'s simple form in its own frame, or null when it draws nothing yet (a model still on its way). */
export function farGeometry(root: THREE.Object3D, stands: THREE.Matrix4 = one, cell = FAR_CELL_M): THREE.BufferGeometry | null {
  const points = new Map<string, number>(), pos: number[] = [], tris = new Map<string, { i: [number, number, number]; part: 0 | 1 | 2; rgb: [number, number, number]; pane: [number, number, number] | null }>();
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
      at.multiplyMatrices(inv, mesh.matrixWorld); if (many) { const its = new THREE.Matrix4(); many.getMatrixAt(k, its); at.multiply(its); }
      world.multiplyMatrices(stands, at);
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
          const pane = paneOf(g, idx ? idx.getX(t) : t, world), kind = pane ? 2 : clear ? 1 : 0;
          const rgb: [number, number, number] = [r / 3, gr / 3, b / 3], put = (x: number, y: number, z: number) => {   // each side of a wall is its own: only the one that faces the camera is drawn
            const lead = Math.min(x, y, z), way: [number, number, number] = lead === x ? [x, y, z] : lead === y ? [y, z, x] : [z, x, y], key = way.join(); if (!tris.has(key)) tris.set(key, { i: way, part: kind, rgb, pane });
          };
          if (!flip || both) put(...i); if (flip || both) put(i[0], i[2], i[1]);
        }
      }
    }
  });
  if (!tris.size) return null;
  // a corner takes one colour: the same point is given again for each colour that meets there
  const seen = new Map<string, number>(), P: number[] = [], C: number[] = [], W: number[] = [], I: number[] = [], g = new THREE.BufferGeometry();
  for (const part of [0, 1, 2] as const) {
    const from = I.length;
    for (const t of tris.values()) {
      if (t.part !== part) continue;
      const q = [...t.rgb.map((x) => Math.round(Math.min(1, x) * 31) * 8.2), ...(t.pane ? [t.pane[0] * 255, t.pane[1] * 255, t.pane[2] * 255, 255] : [0, 0, 0, 0])].map(Math.round), tone = q.join();
      for (const n of t.i) { const key = n + ' ' + tone; let k = seen.get(key); if (k === undefined) { k = P.length / 3; seen.set(key, k); P.push(pos[n * 3]!, pos[n * 3 + 1]!, pos[n * 3 + 2]!); C.push(q[0]!, q[1]!, q[2]!); W.push(q[3]!, q[4]!, q[5]!, q[6]!); } I.push(k); }
    }
    if (I.length > from) g.addGroup(from, I.length - from, part);
  }
  g.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); g.setAttribute('color', new THREE.Uint8BufferAttribute(C, 3, true)); g.setAttribute('pane', new THREE.Uint8BufferAttribute(W, 4, true)); g.setIndex(I); g.computeBoundingSphere();
  return g;
}

let materials: THREE.MeshLambertMaterial[] | null = null;
/** One look for all of them: flat faces in the thing's own colours, one for what is seen through, and one for panes. */
export function farMaterials(): THREE.MeshLambertMaterial[] {
  if (materials) return materials;
  materials = [{}, { transparent: true, opacity: 0.4, depthWrite: false }, {}].map((o) => new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true, ...o }));
  const panes = materials[2]!; panes.customProgramCacheKey = () => 'far-panes/1';
  panes.onBeforeCompile = (sh) => {
    if (!sh.uniforms.uEdenNight || !sh.uniforms.uEdenWindows) return;   // without the page's night lighting they stay as by day
    sh.vertexShader = sh.vertexShader.replace('void main() {', 'attribute vec4 pane;\nvarying vec4 vPane;\nvoid main() {\nvPane = pane;');
    sh.fragmentShader = sh.fragmentShader.replace('void main() {', 'uniform vec4 uEdenWindows;\nvarying vec4 vPane;\nvoid main() {').replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>
if (uEdenNight.x > .001) {
 float lit = uEdenWindows.x - vPane.x, k = uEdenNight.x * step(0.0, lit);
 if (vPane.z > .5) k = smoothstep(0.0, .012, lit) * step(vPane.y, clamp(.3 + 1.2 * lit, .3, .8)) * smoothstep(0.0, .05, uEdenNight.x - .04 - .4 * fract(vPane.x * 9.7));
 totalEmissiveRadiance = mix(totalEmissiveRadiance, vec3(.86, .62, .36) * .7, k); diffuseColor.rgb *= 1.0 - k;
}`);
  };
  return materials;
}

export type Stands = { id: string; x: number; z: number; /** Half its width and depth as it stands, along the world's axes. */ hx: number; hz: number };
/** Large things that touch, as the wings and storeys of one house do, come near together: each such thing's group, its middle and reach.
 *  A group reaches no farther than `most`, so that a street of joined houses is several. */
export function together(things: readonly Stands[], most = 25): Map<string, { x: number; z: number; r: number }> {
  type Group = { x0: number; x1: number; z0: number; z1: number; ids: string[] };
  const of = new Map<string, Group>(), cells = new Map<string, Stands[]>(), size = 16;
  for (const t of things) {
    let mine: Group = { x0: t.x - t.hx, x1: t.x + t.hx, z0: t.z - t.hz, z1: t.z + t.hz, ids: [t.id] }; of.set(t.id, mine);
    for (let cx = Math.floor((t.x - t.hx) / size); cx <= Math.floor((t.x + t.hx) / size); cx++) for (let cz = Math.floor((t.z - t.hz) / size); cz <= Math.floor((t.z + t.hz) / size); cz++) {
      const key = cx + ',' + cz, cell = cells.get(key) ?? []; cells.set(key, cell);
      for (const o of cell) {
        const g = of.get(o.id)!; if (g === mine || Math.abs(o.x - t.x) > o.hx + t.hx + 0.1 || Math.abs(o.z - t.z) > o.hz + t.hz + 0.1) continue;
        const both: Group = { x0: Math.min(g.x0, mine.x0), x1: Math.max(g.x1, mine.x1), z0: Math.min(g.z0, mine.z0), z1: Math.max(g.z1, mine.z1), ids: [] };
        if (Math.hypot(both.x1 - both.x0, both.z1 - both.z0) / 2 > most) continue;
        both.ids = [...g.ids, ...mine.ids]; for (const id of both.ids) of.set(id, both); mine = both;
      }
      cell.push(t);
    }
  }
  const out = new Map<string, { x: number; z: number; r: number }>();
  for (const [id, g] of of) if (g.ids.length > 1) out.set(id, { x: (g.x0 + g.x1) / 2, z: (g.z0 + g.z1) / 2, r: Math.hypot(g.x1 - g.x0, g.z1 - g.z0) / 2 });
  return out;
}

/** Corners of a picture's shapes: what is light already gains nothing from a simple form, and may carry writing. */
export function corners(root: THREE.Object3D): number { let n = 0; root.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh) n += (m.geometry?.attributes.position?.count ?? 0) * ((m as THREE.InstancedMesh).isInstancedMesh ? (m as THREE.InstancedMesh).count : 1); }); return n; }
export const LIGHT_CORNERS = 400;
/** Bytes of the pictures on it that are not in `seen` yet (and are now): what stays whole from afar brings them along. */
export function pictureBytes(root: THREE.Object3D, seen: Set<THREE.Texture>): number {
  let n = 0; root.traverse((o) => { const m = (o as THREE.Mesh).material; for (const one of m ? Array.isArray(m) ? m : [m] : []) { const t = (one as THREE.MeshStandardMaterial).map, i = t?.image as { width?: number; height?: number } | undefined; if (!t || seen.has(t)) continue; seen.add(t); n += (i?.width ?? 512) * (i?.height ?? 512) * 8; } });
  return n;
}
/** The nearest few keep their writing. */
export const FAR_PICTURE_BYTES = 8 * 2 ** 20;
