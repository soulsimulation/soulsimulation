import * as THREE from 'three';

/** One thing of a piece: its shape, where it stands, and its material's colour, with the shape's own colours if the material wears them.
 *  Things of one and the same material have no `color` here: they keep everything their shapes have, and all shapes have the same. */
export type PlainPart = { geometry: THREE.BufferGeometry; matrix: THREE.Matrix4; color?: THREE.Color; painted?: boolean };
/** Can things with a shape like this one be put together here, without `color`? Where they stand has to be plain numbers. */
export const inStretches = (g: THREE.BufferGeometry) => !!g.attributes.position && Object.entries(g.attributes).every(([name, a]) => (a as THREE.BufferAttribute).isBufferAttribute && !(a as THREE.InstancedBufferAttribute).isInstancedBufferAttribute && (!/^(position|normal|tangent)$/.test(name) || (a as THREE.BufferAttribute).array instanceof Float32Array)) && !Object.keys(g.morphAttributes).length;
/** Corners worked on between two pauses: a few milliseconds. */
const STRETCH = 32768;

/** Many things as one shape, plain ones with position, normal and colour (#9942). It writes straight into the one shape, a stretch at a time,
 *  so whoever runs it can let the page breathe between two stretches however large a single thing is, and no copy of each is made first.
 *  Corners keep their order, things too. Bounds are set. A piece in which nothing has an index has none. */
export function* plainMerge(parts: readonly PlainPart[]): Generator<void, THREE.BufferGeometry> {
  const indexed = parts.some((p) => p.geometry.index), corners = parts.reduce((n, p) => n + p.geometry.attributes.position.count, 0), used = indexed ? parts.reduce((n, p) => n + (p.geometry.index ?? p.geometry.attributes.position).count, 0) : 0;
  const kept = parts[0].color ? null : parts[0].geometry.attributes as Record<string, THREE.BufferAttribute>, floats = (n: number) => new Float32Array(corners * n), position = floats(3), normal = !kept || kept.normal ? floats(3) : null, color = kept ? null : floats(3), tangent = kept?.tangent ? floats(4) : null;
  const rest = Object.entries(kept ?? {}).filter(([name]) => !/^(position|normal|tangent)$/.test(name)).map(([name, a]) => ({ name, a, to: new (a.array.constructor as new (n: number) => Float32Array)(corners * a.itemSize) })), index = indexed ? new (corners > 65535 ? Uint32Array : Uint16Array)(used) : null;
  const v = new THREE.Vector3(), box = new THREE.Box3(), turned = new THREE.Matrix3(); let first = 0, at = 0;
  for (const { geometry: g, matrix, color: c, painted } of parts) {
    const n = g.attributes.position.count, from = g.attributes.position.array, own = painted && color && g.attributes.color?.itemSize >= 3 ? g.attributes.color : null;
    const along = tangent && g.attributes.tangent.array; let faces = g.attributes.normal?.array; if (!faces && normal) { const bare = new THREE.BufferGeometry(); bare.setAttribute('position', g.attributes.position); bare.computeVertexNormals(); faces = bare.attributes.normal.array; }
    turned.getNormalMatrix(matrix);
    for (let start = 0; start < n; start += STRETCH) {
      for (let i = start, end = Math.min(n, start + STRETCH); i < end; i++) {
        const o = i * 3, to = (first + i) * 3; v.set(from[o], from[o + 1], from[o + 2]).applyMatrix4(matrix).toArray(position, to); box.expandByPoint(v.fromArray(position, to));
        if (normal) v.set(faces[o], faces[o + 1], faces[o + 2]).applyNormalMatrix(turned).toArray(normal, to);
        if (tangent) { v.set(along![i * 4], along![i * 4 + 1], along![i * 4 + 2]).transformDirection(matrix).toArray(tangent, (first + i) * 4); tangent[(first + i) * 4 + 3] = along![i * 4 + 3]; }
        if (color && c) { color[to] = own ? c.r * own.getX(i) : c.r; color[to + 1] = own ? c.g * own.getY(i) : c.g; color[to + 2] = own ? c.b * own.getZ(i) : c.b; }
      }
      for (const { name, a: { itemSize: wide }, to } of rest) to.set(g.attributes[name].array.subarray(start * wide, Math.min(n, start + STRETCH) * wide) as Float32Array, (first + start) * wide);
      yield;
    }
    if (index) for (let start = 0, count = (g.index ?? g.attributes.position).count, has = g.index?.array; start < count; start += 4 * STRETCH) { const end = Math.min(count, start + 4 * STRETCH); if (has) for (let i = start; i < end; i++) index[at + i] = has[i] + first; else for (let i = start; i < end; i++) index[at + i] = i + first; yield; }
    at += (g.index ?? g.attributes.position).count; first += n;
  }
  const middle = box.getCenter(new THREE.Vector3()); let far = 0;
  for (let start = 0; start < corners; start += 4 * STRETCH) { for (let i = start, end = Math.min(corners, start + 4 * STRETCH); i < end; i++) far = Math.max(far, middle.distanceToSquared(v.fromArray(position, i * 3))); yield; }
  const out = new THREE.BufferGeometry(), made: Record<string, THREE.BufferAttribute> = {}, plain = (array: Float32Array | null, wide: number, name: string) => { if (array) made[name] = new THREE.BufferAttribute(array, wide); };
  plain(position, 3, 'position'); plain(normal, 3, 'normal'); plain(color, 3, 'color'); plain(tangent, 4, 'tangent'); for (const { name, a, to } of rest) { made[name] = new THREE.BufferAttribute(to, a.itemSize, a.normalized); made[name].gpuType = a.gpuType; }
  for (const name of kept ? Object.keys(kept) : Object.keys(made)) out.setAttribute(name, made[name]); if (index) out.setIndex(new THREE.BufferAttribute(index, 1));
  out.boundingBox = box; out.boundingSphere = new THREE.Sphere(middle, Math.sqrt(far)); return out;
}
