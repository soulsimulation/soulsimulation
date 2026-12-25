import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { canSend, sendInParts } from '../src/rendering/sent-in-parts.ts';
import { StaticBatchOwner } from '../src/rendering/StaticBatchOwner.ts';

/** A card that keeps what it is sent, and tells the largest call. */
function card() {
  const rooms = new Map<object, Uint8Array>(); let bound: object | null = null, largest = 0, calls = 0;
  const gl = { COPY_WRITE_BUFFER: 1, FLOAT: 5126, UNSIGNED_INT: 5125, UNSIGNED_SHORT: 5123, UNSIGNED_BYTE: 5121, createBuffer: () => ({}), deleteBuffer: (b: object) => { rooms.delete(b); }, bindBuffer: (_: number, b: object | null) => { bound = b; }, bufferData: (_: number, size: number) => { assert.equal(typeof size, 'number', 'empty room, no numbers'); rooms.set(bound!, new Uint8Array(size)); },
    bufferSubData: (_: number, at: number, from: Float32Array, start: number, n: number) => { const part = new Uint8Array(from.buffer, from.byteOffset + start * from.BYTES_PER_ELEMENT, n * from.BYTES_PER_ELEMENT); rooms.get(bound!)!.set(part, at); largest = Math.max(largest, part.length); calls++; } };
  return { gl: gl as unknown as WebGL2RenderingContext, rooms, get bound() { return bound; }, get largest() { return largest; }, get calls() { return calls; } };
}
const bytes = (a: { array: ArrayLike<number> & ArrayBufferView }) => new Uint8Array(a.array.buffer.slice(a.array.byteOffset, a.array.byteOffset + a.array.byteLength));

void test('a large shape goes to the card in parts over several pictures, and arrives whole', async () => {
  const shape = new THREE.PlaneGeometry(9, 9, 700, 700); shape.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(shape.attributes.position.count * 4).map((_, i) => i * 7), 4, true)); const was = shape.clone(), { rooms, ...c } = card(); let waits = 0; const seen = card();
  await sendInParts(seen.gl, shape, () => {}, async () => { waits++; return 16; });
  const total = [...Object.values(was.attributes), was.index!].reduce((n, a) => n + a.array.byteLength, 0); assert.ok(waits >= Math.floor(total / (4 << 20)) - 1, `${waits}`); assert.ok(seen.largest <= 1 << 20); assert.equal(seen.bound, null); assert.equal(rooms.size + c.calls, 0);
  for (const [name, a] of [...Object.entries(was.attributes), ['index', was.index!] as const]) { const now = (name === 'index' ? shape.index : shape.attributes[name]) as unknown as THREE.GLBufferAttribute; assert.ok(now.isGLBufferAttribute); assert.deepEqual([now.count, now.itemSize, now.elementSize, now.normalized, now.type], [a.count, a.itemSize, a.array.BYTES_PER_ELEMENT, a.normalized, a.array instanceof Float32Array ? 5126 : a.array instanceof Uint32Array ? 5125 : 5121]); assert.ok(Buffer.from(seen.rooms.get(now.buffer as object)!).equals(Buffer.from(bytes(a as never))), name); }
  shape.dispose(); assert.equal(seen.rooms.size, 0, 'and its room is given back');
});
void test('nobody wants it any more: it stops, and what was sent is given back', async () => {
  const shape = new THREE.PlaneGeometry(9, 9, 700, 700), c = card(); let asked = 0;
  await assert.rejects(sendInParts(c.gl, shape, () => { if (++asked === 2) throw Error('enough'); }, async () => 16), /enough/); assert.ok(c.rooms.size); assert.ok((shape.attributes.position as THREE.BufferAttribute).array.length, 'still its own'); shape.dispose(); assert.equal(c.rooms.size, 0);
  const packed = new THREE.BufferGeometry(); packed.setAttribute('position', new THREE.BufferAttribute(new Uint8ClampedArray(9), 3, true)); assert.equal(canSend(packed), false);
});
void test('a piece that is sent in parts is put up whole, stays put up, and is made anew when a source changes', async () => {
  const scene = new THREE.Scene(), roots = [0, 1, 2].map((i) => { const m = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ color: i * 99 })); m.position.x = i; scene.add(m); return m; }); scene.updateMatrixWorld(true);
  const owner = new StaticBatchOwner(scene), c = card(), make = (generation: number) => owner.prepare(roots, { generation, sharePlainMaterials: true, incremental: true, sliceMs: 24, gl: c.gl });
  const drawn = () => { let n = 0; owner.withRender(() => { n = roots.filter((m) => m.visible).length; }); return n; };
  const first = make(1); assert.equal(drawn(), 3, 'until then each is drawn by itself'); await first; assert.equal(drawn(), 0); assert.equal(c.rooms.size, 4); assert.equal(owner.inspection().releasedBytes, owner.inspection().mergedBytes);
  await make(2); assert.equal(owner.inspection().reusedBatches, 1); assert.equal(c.rooms.size, 4);
  roots[1].position.x = 5; scene.updateMatrixWorld(true); assert.equal(drawn(), 3); await make(3); assert.equal(drawn(), 0); assert.equal(c.rooms.size, 4, 'the old piece is gone'); owner.dispose(); assert.equal(c.rooms.size, 0);
});
