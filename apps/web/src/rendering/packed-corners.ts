import * as THREE from 'three';

/** #10663: the direction a corner faces and its colour, in 4 bytes each instead of 12: three small numbers on a grid of four
 * bytes. The attributes still have three numbers, so a shader reads what it read before and no other program is compiled
 * (with four, three.js would compile one that has an alpha). For shapes nobody writes to any more. */
const grid = (array: Int8Array | Int16Array | Uint8Array | Uint16Array, normalized = true) => new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(array, 4), 3, 0, normalized);

function packedDirections(a: THREE.BufferAttribute, fine: boolean) {
  const from = a.array, n = a.count, to = fine ? new Int16Array(n * 4) : new Int8Array(n * 4), one = fine ? 32767 : 127;
  for (let i = 0, o = 0, q = 0; i < n; i++, o += 3, q += 4) {
    const x = from[o], y = from[o + 1], z = from[o + 2], f = one / (Math.sqrt(x * x + y * y + z * z) || 1);   // a shader wants the way it points, not its length
    to[q] = Math.round(x * f); to[q + 1] = Math.round(y * f); to[q + 2] = Math.round(z * f);
  }
  return grid(to);
}

function packedColours(a: THREE.BufferAttribute) {
  const from = a.array, n = a.count, to = new Uint8Array(n * 4);
  for (let i = 0, o = 0, q = 0; i < n; i++, o += 3, q += 4) for (let k = 0; k < 3; k++) {
    const c = from[o + k]; if (!(c >= 0 && c <= 1)) return halfColours(a);
    to[q + k] = c * 255 + 0.5;
  }
  return grid(to);
}

/** Eight bytes: any brightness, and as fine in the dark as in the light. */
function halfColours(a: THREE.BufferAttribute) {
  const from = a.array, n = a.count, to = new Uint16Array(n * 4);
  for (let i = 0, o = 0, q = 0; i < n; i++, o += 3, q += 4) for (let k = 0; k < 3; k++) to[q + k] = THREE.DataUtils.toHalfFloat(from[o + k]);
  const packed = grid(to, false); (packed.data as THREE.InterleavedBuffer & { isFloat16BufferAttribute?: boolean }).isFloat16BufferAttribute = true;   // three.js asks the buffer
  return packed;
}

const full = (a: THREE.BufferAttribute | THREE.InterleavedBufferAttribute | undefined): a is THREE.BufferAttribute => !!a && !(a as THREE.InterleavedBufferAttribute).isInterleavedBufferAttribute && a.itemSize === 3 && a.array instanceof Float32Array;

/** Packs the directions and colours of a finished shape; what is packed already, or has another form, stays as it is.
 *  `fine`: the material does more with a direction than light it. Bricks are laid along the wall it stands for, and half a degree
 *  would move them by centimetres when a house is merged: there it takes 8 bytes and is exact to a thousandth of a degree or so. */
export function packCorners(g: THREE.BufferGeometry, fine = false): void {
  const T = (globalThis as any).__corners, t0 = typeof Event === 'undefined' ? 0 : new Event('t').timeStamp; if (T?.mode === 'full') return; if (T?.mode === 'byte') fine = false;   // trial only
  const { normal, color } = g.attributes;
  if (full(normal)) g.setAttribute('normal', packedDirections(normal, fine));
  if (full(color)) g.setAttribute('color', T?.mode === 'half' ? halfColours(color) : packedColours(color));
  if (T) { const ms = new Event('t').timeStamp - t0; T.ms += ms; T.longest = Math.max(T.longest, ms); T.corners += g.attributes.position.count; T.pieces++; if (fine) T.fine = (T.fine ?? 0) + g.attributes.position.count; }
}
