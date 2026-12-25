import * as THREE from 'three';

/** One thing of a piece: its shape, where it stands, and its material's colour, with the shape's own colours if the material wears them. */
export type PlainPart = { geometry: THREE.BufferGeometry; matrix: THREE.Matrix4; color: THREE.Color; painted: boolean };
/** Corners worked on between two pauses: a few milliseconds. */
const STRETCH = 32768;

/** Many plain things as one shape with position, normal and colour (#9942). It writes straight into the one shape, a stretch at a time,
 *  so whoever runs it can let the page breathe between two stretches however large a single thing is, and no copy of each is made first.
 *  Corners keep their order, things too. Bounds are set. A piece in which nothing has an index has none. */
export function* plainMerge(parts: readonly PlainPart[]): Generator<void, THREE.BufferGeometry> {
  const indexed = parts.some((p) => p.geometry.index), corners = parts.reduce((n, p) => n + p.geometry.attributes.position.count, 0), used = indexed ? parts.reduce((n, p) => n + (p.geometry.index ?? p.geometry.attributes.position).count, 0) : 0;
  const position = new Float32Array(corners * 3), normal = new Float32Array(corners * 3), color = new Float32Array(corners * 3), index = indexed ? new (corners > 65535 ? Uint32Array : Uint16Array)(used) : null;
  const v = new THREE.Vector3(), box = new THREE.Box3(), turned = new THREE.Matrix3(); let first = 0, at = 0;
  for (const { geometry: g, matrix, color: c, painted } of parts) {
    const n = g.attributes.position.count, from = g.attributes.position.array, own = painted && g.attributes.color?.itemSize >= 3 ? g.attributes.color : null;
    let faces = g.attributes.normal?.array; if (!faces) { const bare = new THREE.BufferGeometry(); bare.setAttribute('position', g.attributes.position); bare.computeVertexNormals(); faces = bare.attributes.normal.array; }
    turned.getNormalMatrix(matrix);
    for (let start = 0; start < n; start += STRETCH) {
      for (let i = start, end = Math.min(n, start + STRETCH); i < end; i++) {
        const o = i * 3, to = (first + i) * 3; v.set(from[o], from[o + 1], from[o + 2]).applyMatrix4(matrix).toArray(position, to); box.expandByPoint(v.fromArray(position, to));
        v.set(faces[o], faces[o + 1], faces[o + 2]).applyNormalMatrix(turned).toArray(normal, to);
        color[to] = own ? c.r * own.getX(i) : c.r; color[to + 1] = own ? c.g * own.getY(i) : c.g; color[to + 2] = own ? c.b * own.getZ(i) : c.b;
      }
      yield;
    }
    if (index) for (let start = 0, count = (g.index ?? g.attributes.position).count, has = g.index?.array; start < count; start += 4 * STRETCH) { const end = Math.min(count, start + 4 * STRETCH); if (has) for (let i = start; i < end; i++) index[at + i] = has[i] + first; else for (let i = start; i < end; i++) index[at + i] = i + first; yield; }
    at += (g.index ?? g.attributes.position).count; first += n;
  }
  const middle = box.getCenter(new THREE.Vector3()); let far = 0;
  for (let start = 0; start < corners; start += 4 * STRETCH) { for (let i = start, end = Math.min(corners, start + 4 * STRETCH); i < end; i++) far = Math.max(far, middle.distanceToSquared(v.fromArray(position, i * 3))); yield; }
  const out = new THREE.BufferGeometry(); for (const [name, array] of [['position', position], ['normal', normal], ['color', color]] as const) out.setAttribute(name, new THREE.BufferAttribute(array, 3)); if (index) out.setIndex(new THREE.BufferAttribute(index, 1));
  out.boundingBox = box; out.boundingSphere = new THREE.Sphere(middle, Math.sqrt(far)); return out;
}
