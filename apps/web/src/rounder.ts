// A rounder copy of a low-poly shape (#9595): every triangle becomes a curved patch that leaves its corners along their
// normals (PN triangles, Vlachos 2001), cut into detail² triangles. A coarse sphere comes out round, a flat face stays
// flat, and neighbours with shared normals still meet. It knows nothing of the shape it is given.
import * as THREE from 'three';

export function rounder(geometry: THREE.BufferGeometry, detail: number): THREE.BufferGeometry {
  const names = Object.keys(geometry.attributes), { position, normal } = geometry.attributes, index = geometry.index;
  const n = Math.max(1, Math.floor(detail)), out = new THREE.BufferGeometry();
  if (!position || !normal || n === 1) return geometry.clone();
  const triangles = Math.floor((index ? index.count : position.count) / 3), total = triangles * n * n * 3;
  const made = names.map((name) => { const from = geometry.attributes[name]; return { name, from, size: from.itemSize, to: new Float32Array(total * from.itemSize) }; });
  const P = [0, 1, 2].map(() => new THREE.Vector3()), N = [0, 1, 2].map(() => new THREE.Vector3()), v = new THREE.Vector3(), edge = new THREE.Vector3();
  /** The two inner points of each edge: [from][to]. */
  const E = P.map(() => P.map(() => new THREE.Vector3())), centre = new THREE.Vector3(), mean = new THREE.Vector3();
  let at = 0;
  const corner = (ids: readonly number[], a: number, b: number) => {
    const w = [1 - a - b, a, b];
    for (const { name, from, size, to } of made) {
      if (name === 'position') {
        v.set(0, 0, 0);
        for (let i = 0; i < 3; i++) { v.addScaledVector(P[i], w[i] ** 3); for (let j = 0; j < 3; j++) if (i !== j) v.addScaledVector(E[i][j], 3 * w[i] * w[i] * w[j]); }
        v.addScaledVector(centre, 6 * w[0] * w[1] * w[2]).toArray(to, at * 3);
      } else if (name === 'normal') { v.set(0, 0, 0); for (let i = 0; i < 3; i++) v.addScaledVector(N[i], w[i]); v.normalize().toArray(to, at * 3); }
      else for (let k = 0; k < size; k++) to[at * size + k] = w[0] * from.getComponent(ids[0], k) + w[1] * from.getComponent(ids[1], k) + w[2] * from.getComponent(ids[2], k);
    }
    at++;
  };
  for (let t = 0; t < triangles; t++) {
    const ids = [0, 1, 2].map((k) => index ? index.getX(t * 3 + k) : t * 3 + k);
    ids.forEach((id, i) => { P[i].fromBufferAttribute(position, id); N[i].fromBufferAttribute(normal, id); });
    centre.set(0, 0, 0); mean.set(0, 0, 0);
    for (let i = 0; i < 3; i++) { mean.addScaledVector(P[i], 1 / 3); for (let j = 0; j < 3; j++) if (i !== j) {
      edge.subVectors(P[j], P[i]);
      E[i][j].copy(P[i]).multiplyScalar(2).add(P[j]).addScaledVector(N[i], -edge.dot(N[i])).divideScalar(3); centre.addScaledVector(E[i][j], 1 / 6);
    } }
    centre.multiplyScalar(1.5).addScaledVector(mean, -0.5);
    for (let i = 0; i < n; i++) for (let j = 0; j < n - i; j++) {
      corner(ids, i / n, j / n); corner(ids, (i + 1) / n, j / n); corner(ids, i / n, (j + 1) / n);
      if (i + j < n - 1) { corner(ids, (i + 1) / n, j / n); corner(ids, (i + 1) / n, (j + 1) / n); corner(ids, i / n, (j + 1) / n); }
    }
  }
  for (const { name, size, to } of made) out.setAttribute(name, new THREE.BufferAttribute(to, size));
  out.computeBoundingSphere(); out.computeBoundingBox();
  return out;
}
