// The lowest point of a piece of skin (a shoe, a trouser leg, a hand) as it is drawn now. Every posed body's feet are
// fitted to the ground by it. It is the smallest y that `mesh.getVertexPosition(i).applyMatrix4(mesh.matrixWorld)` gives
// over all the points, to the rounding of a double, without the sums that only x and z need (#10666):
//  - of each bone's matrix only the row for y is made;
//  - points that lie together with the same weights (seams) are worked out once: of a shoe's 280 points about 75 differ.
// Every different point is read: which one is lowest changes with the ankle, and most hang on several bones.
import { Vector3, Vector4, type BufferAttribute, type BufferGeometry, type InterleavedBufferAttribute, type SkinnedMesh } from 'three';

type Attribute = BufferAttribute | InterleavedBufferAttribute;
const versionOf = (a: Attribute) => 'version' in a ? a.version : a.data.version;
/** The different points of one mesh. `bones`: those they hang on. Of each influence `slots`: its place in `bones`, and
 *  `at`: the point times the weight, and the weight; `ends`: where each point's influences end. */
type Points = { position: Attribute; index: Attribute; weight: Attribute; versions: [number, number, number]; bones: number[]; ends: Uint32Array; slots: Uint16Array; at: Float64Array };
/** By the geometry and the list of points: bodies of one template share both. */
const known = new WeakMap<BufferGeometry, WeakMap<readonly number[], Points>>();

function measure(g: BufferGeometry, idx: readonly number[]): Points {
  const { position, skinIndex: index, skinWeight: weight } = g.attributes as Record<string, BufferAttribute>;
  const seen = new Set<string>(), bones: number[] = [], ends: number[] = [], slots: number[] = [], at: number[] = [], p = new Vector3(), b = new Vector4(), w = new Vector4();
  for (const i of idx) {
    p.fromBufferAttribute(position, i); b.fromBufferAttribute(index, i); w.fromBufferAttribute(weight, i);
    const key = [...p, ...b, ...w].join(); if (seen.has(key)) continue; seen.add(key);
    for (let k = 0; k < 4; k++) {
      const share = w.getComponent(k), bone = b.getComponent(k); if (share === 0) continue;
      let slot = bones.indexOf(bone); if (slot < 0) slot = bones.push(bone) - 1;
      slots.push(slot); at.push(p.x * share, p.y * share, p.z * share, share);
    }
    ends.push(slots.length);
  }
  return { position, index, weight, versions: [versionOf(position), versionOf(index), versionOf(weight)], bones, ends: Uint32Array.from(ends), slots: Uint16Array.from(slots), at: Float64Array.from(at) };
}
function pointsOf(g: BufferGeometry, idx: readonly number[]): Points {
  let of = known.get(g); if (!of) known.set(g, of = new WeakMap());
  const l = of.get(idx), a = g.attributes;
  if (l && l.position === a.position && l.index === a.skinIndex && l.weight === a.skinWeight && l.versions[0] === versionOf(l.position) && l.versions[1] === versionOf(l.index) && l.versions[2] === versionOf(l.weight)) return l;
  const made = measure(g, idx); of.set(idx, made); return made;
}

let rows = new Float64Array(64 * 4);
const row = new Float64Array(4);
/** `row` times the matrix with these elements (by columns, as three keeps them). */
function times(e: ArrayLike<number>) {
  const a = row[0], b = row[1], c = row[2], d = row[3];
  row[0] = a * e[0] + b * e[1] + c * e[2] + d * e[3]; row[1] = a * e[4] + b * e[5] + c * e[6] + d * e[7];
  row[2] = a * e[8] + b * e[9] + c * e[10] + d * e[11]; row[3] = a * e[12] + b * e[13] + c * e[14] + d * e[15];
}
/** The smallest world y over the points `idx` of a skinned mesh (no morphs); its bones' world matrices are up to date. */
export function lowestOf(m: SkinnedMesh, idx: readonly number[]): number {
  const { bones, ends, slots, at } = pointsOf(m.geometry, idx), W = m.matrixWorld.elements;
  if (rows.length < bones.length * 4) rows = new Float64Array(bones.length * 8);
  row[0] = W[1]; row[1] = W[5]; row[2] = W[9]; row[3] = W[13]; times(m.bindMatrixInverse.elements);
  const x = row[0], y = row[1], z = row[2], up = row[3]; // three weighs the bones' part only: `up` is added once
  for (let s = 0; s < bones.length; s++) {
    row[0] = x; row[1] = y; row[2] = z; row[3] = 0;
    times(m.skeleton.bones[bones[s]].matrixWorld.elements); times(m.skeleton.boneInverses[bones[s]].elements); times(m.bindMatrix.elements);
    rows.set(row, s * 4);
  }
  let low = Infinity;
  for (let i = 0, o = 0; i < ends.length; i++) {
    let h = 0;
    for (const end = ends[i]; o < end; o++) { const r = slots[o] * 4, q = o * 4; h += rows[r] * at[q] + rows[r + 1] * at[q + 1] + rows[r + 2] * at[q + 2] + rows[r + 3] * at[q + 3]; }
    if (h < low) low = h;
  }
  return low + up;
}
