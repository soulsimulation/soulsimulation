import * as THREE from 'three';

const TYPES: Record<string, 'FLOAT' | 'UNSIGNED_INT' | 'UNSIGNED_SHORT' | 'SHORT' | 'UNSIGNED_BYTE' | 'BYTE'> = { Float32Array: 'FLOAT', Uint32Array: 'UNSIGNED_INT', Uint16Array: 'UNSIGNED_SHORT', Int16Array: 'SHORT', Uint8Array: 'UNSIGNED_BYTE', Int8Array: 'BYTE' };
/** Bytes in one call, and in one picture that comes on time; a picture that came late may take more, up to a limit. */
const CALL = 1 << 20, PICTURE = 4 << 20, ON_TIME_MS = 16, MOST = 4;
/** The next picture; soon anyway where none is drawn (a page in the background). Tells how long that took. */
const nextPicture = () => new Promise<number>((done) => { const from = performance.now(); let hand = 0; const come = () => { clearTimeout(late); cancelAnimationFrame(hand); done(performance.now() - from); }, late = setTimeout(come, 200); hand = requestAnimationFrame(come); });

/** Sends a shape to the card in parts over several pictures (#9942), where the first draw would send all of it at once: first empty
 *  room, then a stretch at a time. When it is through, the shape reads from there and its arrays are free. `stop`: asked after each
 *  wait, throws when nobody wants the shape any more. What is on the card goes with the shape's `dispose`, half sent or whole.
 *  The room is bound where three.js binds nothing, so its own bindings stay as they are. */
export async function sendInParts(gl: WebGL2RenderingContext, shape: THREE.BufferGeometry, stop: () => void, wait = nextPicture): Promise<void> {
  const rooms: WebGLBuffer[] = [], to = gl.COPY_WRITE_BUFFER; let left = PICTURE;
  shape.addEventListener('dispose', () => { for (const room of rooms.splice(0)) gl.deleteBuffer(room); });
  const sent = async (a: THREE.BufferAttribute): Promise<THREE.GLBufferAttribute> => {
    const { array } = a, wide = array.BYTES_PER_ELEMENT, type = gl[TYPES[array.constructor.name]], room = gl.createBuffer(); rooms.push(room);
    gl.bindBuffer(to, room); gl.bufferData(to, array.byteLength, a.usage); gl.bindBuffer(to, null);
    for (let at = 0; at < array.length; at += CALL / wide) {
      if (left <= 0) { left = PICTURE * Math.min(MOST, Math.max(1, await wait() / ON_TIME_MS)); stop(); }
      const n = Math.min(array.length - at, CALL / wide); gl.bindBuffer(to, room); gl.bufferSubData(to, at * wide, array, at, n); gl.bindBuffer(to, null); left -= n * wide;
    }
    return new THREE.GLBufferAttribute(room, type as THREE.GLBufferAttribute['type'], a.itemSize, wide as THREE.GLBufferAttribute['elementSize'], a.count, a.normalized);
  };
  const attributes = Object.entries(shape.attributes) as [string, THREE.BufferAttribute][], { index } = shape, there: [string, THREE.GLBufferAttribute][] = [];
  for (const [name, a] of attributes) there.push([name, await sent(a)]);
  const order = index && await sent(index);
  for (const [name, a] of there) shape.setAttribute(name, a as unknown as THREE.BufferAttribute); if (order) shape.index = order as unknown as THREE.BufferAttribute;
}
/** Only what `sendInParts` knows how to send: plain numbers, one after another. */
export const canSend = (shape: THREE.BufferGeometry) => [...Object.values(shape.attributes), ...(shape.index ? [shape.index] : [])].every((a) => { const b = a as THREE.BufferAttribute; return b.isBufferAttribute && b.array.constructor.name in TYPES && b.gpuType === THREE.FloatType && !(b as THREE.Float16BufferAttribute & { isFloat16BufferAttribute?: boolean }).isFloat16BufferAttribute; });
