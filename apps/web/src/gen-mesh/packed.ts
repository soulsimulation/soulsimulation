// A generated shape's normals and colours in the graphics card's own small number formats: a normal in 4 bytes (three
// signed bytes and one unused) or 8 (16-bit numbers), a colour in 8 (three 16-bit numbers and one unused). As floats they
// took 12 each. The card turns them back into -1..1 and 0..1 itself (`normalized`), so no shader knows. Every corner starts
// at a multiple of four bytes, which cards ask for. A byte is a third of a degree off at most: enough to light a face, not
// where a pattern is laid along the normal (`fine`: on a dome its tiles moved visibly). Nor is it enough for a colour:
// vertex colours are linear, and in the darks a byte's step is several steps of the screen; 16 bits are a hundredth of one off.
import * as THREE from 'three';

export type Packed = { n: Int8Array | Int16Array; c: Uint16Array };

/** Three floats a corner to the card's formats; null where a colour is brighter than 1 (or no number), which they cannot hold. */
export function pack(n: Float32Array, c: Float32Array, fine: boolean): Packed | null {
  const count = c.length / 3, top = fine ? 32767 : 127, normal = fine ? new Int16Array(count * 4) : new Int8Array(count * 4), colour = new Uint16Array(count * 4);
  for (let i = 0, a = 0, b = 0; i < count; i++, a += 3, b += 4) {
    const x = c[a], y = c[a + 1], z = c[a + 2];
    if (!(x >= 0 && x <= 1 && y >= 0 && y <= 1 && z >= 0 && z <= 1)) return null;
    colour[b] = Math.round(x * 65535); colour[b + 1] = Math.round(y * 65535); colour[b + 2] = Math.round(z * 65535);
    normal[b] = Math.round(n[a] * top); normal[b + 1] = Math.round(n[a + 1] * top); normal[b + 2] = Math.round(n[a + 2] * top);
  }
  return { n: normal, c: colour };
}
/** Back to three floats a corner. */
export function unpack(p: Packed): { n: Float32Array; c: Float32Array } {
  const count = p.c.length / 4, top = p.n instanceof Int16Array ? 32767 : 127, n = new Float32Array(count * 3), c = new Float32Array(count * 3);
  for (let i = 0; i < count; i++) for (let k = 0; k < 3; k++) { n[i * 3 + k] = p.n[i * 4 + k] / top; c[i * 3 + k] = p.c[i * 4 + k] / 65535; }
  return { n, c };
}

export const packedNormal = (n: Packed['n']): THREE.BufferAttribute => new THREE.BufferAttribute(n, 4, true);
/** Three numbers of every four: a colour of four would be one with see-through, and another program on the card. */
export const packedColour = (c: Uint16Array): THREE.InterleavedBufferAttribute => new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(c, 4), 3, 0, true);

type Attribute = THREE.BufferAttribute | THREE.InterleavedBufferAttribute;
export const isPackedNormal = (a: Attribute): boolean => (a.array instanceof Int8Array || a.array instanceof Int16Array) && a.normalized && a.itemSize === 4;
export const isPackedColour = (a: Attribute): a is THREE.InterleavedBufferAttribute => (a as THREE.InterleavedBufferAttribute).isInterleavedBufferAttribute === true
  && a.array instanceof Uint16Array && a.normalized && a.itemSize === 3 && (a as THREE.InterleavedBufferAttribute).offset === 0 && (a as THREE.InterleavedBufferAttribute).data.stride === 4;
