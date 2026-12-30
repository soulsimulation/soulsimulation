import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SRC } from './asset-fetch.ts';

/** A GLB whose only content is `sizes` embedded pictures; a picture's bytes are its side in pixels. */
function glb(sizes: readonly number[]): ArrayBuffer {
  const bin = new Uint8Array(sizes.length * 4); sizes.forEach((n, i) => new DataView(bin.buffer).setUint32(i * 4, n, true));
  let json = JSON.stringify({ buffers: [{ byteLength: bin.length }], bufferViews: sizes.map((_, i) => ({ buffer: 0, byteOffset: i * 4, byteLength: 4 })), images: sizes.map((_, i) => ({ bufferView: i, mimeType: 'image/png' })) });
  while (json.length % 4) json += ' ';
  const out = new Uint8Array(28 + json.length + bin.length), dv = new DataView(out.buffer);
  dv.setUint32(0, 0x46546C67, true); dv.setUint32(4, 2, true); dv.setUint32(8, out.length, true); dv.setUint32(12, json.length, true); dv.setUint32(16, 0x4E4F534A, true);
  out.set(new TextEncoder().encode(json), 20); dv.setUint32(20 + json.length, bin.length, true); dv.setUint32(24 + json.length, 0x004E4942, true); out.set(bin, 28 + json.length);
  return out.buffer;
}
type Bitmap = { width: number; height: number; close(): void };
/** The worker's own code with `files` behind its addresses: what it posts, and the most picture bytes alive in it at once. */
async function unpack(files: Record<string, ArrayBuffer>, cap?: number) {
  let alive = 0, most = 0, busy = 0, mostBusy = 0;
  const bitmap = (side: number): Bitmap => { let on = true; alive += side * side * 4; most = Math.max(most, alive); return { width: side, height: side, close() { if (on) alive -= side * side * 4; on = false; } }; };
  const make = async (from: Blob | Bitmap, opts: { resizeWidth?: number }) => {
    mostBusy = Math.max(mostBusy, ++busy); await new Promise((r) => setTimeout(r, 1)); busy--;
    return bitmap(opts.resizeWidth ?? new DataView(await (from as Blob).arrayBuffer()).getUint32(0, true));
  };
  const posted: { id: number; images?: [number, Bitmap][] }[] = [];
  const self = { onmessage: null as unknown as (e: unknown) => Promise<void>, postMessage: (m: { id: number }) => { posted.push(m); } };
  const fetch = async (url: string) => new Response(files[url]!.slice(0));
  new Function('self', 'fetch', 'createImageBitmap', SRC)(self, fetch, make);
  await Promise.all(Object.keys(files).map((url, id) => self.onmessage({ data: { id, url, images: true, ...(cap ? { cap } : {}) } })));
  const pictures = posted.filter((m) => m.images).sort((a, b) => a.id - b.id).map((m) => m.images!.map(([i, b]) => [i, b.width]));
  return { pictures, most: most / 1e6, mostBusy };
}
const files = () => ({ 'https://x.invalid/a': glb([2048, 512]), 'https://x.invalid/b': glb([2048, 2048]) });

test('#8120: with a cap the worker unpacks one picture at a time over all files, and lets the large one go before the next', async () => {
  const got = await unpack(files(), 1024);
  assert.deepEqual(got.pictures, [[[0, 1024], [1, 512]], [[0, 1024], [1, 1024]]]);
  assert.equal(got.mostBusy, 1);
  assert.ok(got.most < 32, `${got.most} MB at once: one of 2048 beside the small ones`);
});
test('#8120: without one, all at once and as they are in the file', async () => {
  const got = await unpack(files());
  assert.deepEqual(got.pictures, [[[0, 2048], [1, 512]], [[0, 2048], [1, 2048]]]);
  assert.equal(got.mostBusy, 4); assert.ok(got.most > 50);
});
