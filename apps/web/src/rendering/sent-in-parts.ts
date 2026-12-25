import * as THREE from 'three';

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
    const { array } = a, wide = array.BYTES_PER_ELEMENT, type = array instanceof Float32Array ? gl.FLOAT : array instanceof Uint32Array ? gl.UNSIGNED_INT : gl.UNSIGNED_SHORT, room = gl.createBuffer(); rooms.push(room);
    gl.bindBuffer(to, room); gl.bufferData(to, array.byteLength, a.usage); gl.bindBuffer(to, null);
    for (let at = 0; at < array.length; at += CALL / wide) {
      if (left <= 0) { left = PICTURE * Math.min(MOST, Math.max(1, await wait() / ON_TIME_MS)); stop(); }
      const n = Math.min(array.length - at, CALL / wide); gl.bindBuffer(to, room); gl.bufferSubData(to, at * wide, array, at, n); gl.bindBuffer(to, null); left -= n * wide;
    }
    return new THREE.GLBufferAttribute(room, type as THREE.GLBufferAttribute['type'], a.itemSize, wide as THREE.GLBufferAttribute['elementSize'], a.count);
  };
  const attributes = Object.entries(shape.attributes) as [string, THREE.BufferAttribute][], { index } = shape, there: [string, THREE.GLBufferAttribute][] = [];
  for (const [name, a] of attributes) there.push([name, await sent(a)]);
  const order = index && await sent(index);
  for (const [name, a] of there) shape.setAttribute(name, a as unknown as THREE.BufferAttribute); if (order) shape.index = order as unknown as THREE.BufferAttribute;
}
/** Only what `sendInParts` knows how to send: plain numbers, one after another. */
export const canSend = (shape: THREE.BufferGeometry) => [...Object.values(shape.attributes), ...(shape.index ? [shape.index] : [])].every((a) => { const { array, normalized } = a as THREE.BufferAttribute; return !(a as THREE.InterleavedBufferAttribute).isInterleavedBufferAttribute && !normalized && (array instanceof Float32Array || array instanceof Uint32Array || array.constructor === Uint16Array); });
