// #10584: the download worker shrinks a model's pictures as it decodes them, and equal ones are one picture on the page.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { SRC, type WorkerPicture } from './asset-fetch.ts';
import { isShrunk, keepBytes, leavePicture, takePicture, wear } from './model-pictures.ts';

type Fake = { width: number; height: number; closed: boolean; close(): void };
const fake = (width: number, height: number): Fake => ({ width, height, closed: false, close() { this.closed = true; } });
/** A model file with only pictures: each one's bytes are its size in points, and `use` says what the material takes it for. */
function file(pictures: { size: [number, number]; use: string; webp?: boolean }[]): Uint8Array {
  const bin = new Uint8Array(new Uint16Array(pictures.flatMap((p) => p.size)).buffer);
  const json = { asset: { version: '2.0' }, images: pictures.map((_, i) => ({ bufferView: i, mimeType: 'image/webp' })), bufferViews: pictures.map((_, i) => ({ buffer: 0, byteOffset: i * 4, byteLength: 4 })),
    textures: pictures.map((p, i) => (p.webp ? { extensions: { EXT_texture_webp: { source: i } } } : { source: i })),
    materials: pictures.map((p, i) => (p.use === 'baseColorTexture' || p.use === 'metallicRoughnessTexture' ? { pbrMetallicRoughness: { [p.use]: { index: i } } } : p.use ? { [p.use]: { index: i } } : {})) };
  const text = new TextEncoder().encode(JSON.stringify(json)), j = new Uint8Array(Math.ceil(text.length / 4) * 4).fill(32); j.set(text);
  const out = new Uint8Array(28 + j.length + bin.length), dv = new DataView(out.buffer);
  dv.setUint32(0, 0x46546c67, true); dv.setUint32(4, 2, true); dv.setUint32(8, out.length, true); dv.setUint32(12, j.length, true); dv.setUint32(16, 0x4e4f534a, true); out.set(j, 20);
  dv.setUint32(20 + j.length, bin.length, true); dv.setUint32(24 + j.length, 0x004e4942, true); out.set(bin, 28 + j.length); return out;
}
function worker(noShrink = false) {
  const made: Fake[] = []; let decoded = 0, reply: (m: { images?: WorkerPicture[]; error?: string }) => void = () => {};
  const self = { onmessage: null as unknown as (ev: { data: unknown }) => void, postMessage: (m: { buffer?: ArrayBuffer; error?: string }) => { if (m.buffer || m.error) reply(m); } };
  const createImageBitmap = async (from: Blob | Fake, to: { resizeWidth?: number; resizeHeight?: number }) => {
    if (from instanceof Blob) { decoded++; const [w, h] = new Uint16Array(await from.arrayBuffer()); made.push(fake(w, h)); } else { if (noShrink) throw new Error('no'); made.push(fake(to.resizeWidth!, to.resizeHeight!)); }
    return made.at(-1)!;
  };
  let body = new Uint8Array();
  new Function('self', 'fetch', 'createImageBitmap', SRC)(self, async () => new Response(body.slice(), { headers: { 'content-length': String(body.length) } }), createImageBitmap);
  return { made, get decoded() { return decoded; }, async load(id: number, bytes: Uint8Array) {
    body = bytes as Uint8Array<ArrayBuffer>; const m = await new Promise<{ images?: WorkerPicture[]; error?: string }>((done) => { reply = done; self.onmessage({ data: { id, url: 'https://fixture.invalid/m.glb', images: true } }); });
    assert.equal(m.error, undefined); return (m.images ?? []).sort((a, b) => a[0] - b[0]);
  } };
}
const sizes = (l: WorkerPicture[]) => l.map(([, b]) => b && [b.width, b.height]);

test('each picture is shrunk to what the page keeps for its use, and no more', async () => {
  const w = worker(), got = await w.load(1, file([{ size: [4096, 2048], use: 'baseColorTexture', webp: true }, { size: [2048, 2048], use: 'normalTexture' }, { size: [300, 200], use: 'emissiveTexture' }, { size: [2048, 2048], use: '' }]));
  assert.deepEqual(sizes(got), [[1024, 512], [512, 512], [300, 200], [2048, 2048]]); assert.deepEqual(got.map((x) => x[3]), [1024, 512, undefined, undefined]);
  assert.equal(w.made.filter((b) => b.closed).length, 2, 'the full-size ones are closed');
});

test('the same bytes at the same size come once; for another size they come again', async () => {
  const w = worker(), [first] = await w.load(1, file([{ size: [2048, 2048], use: 'baseColorTexture' }]));
  const [again] = await w.load(2, file([{ size: [2048, 2048], use: 'baseColorTexture' }])); assert.equal(again[1], null); assert.equal(again[2], first[2]); assert.equal(w.decoded, 1);
  const [smaller] = await w.load(3, file([{ size: [2048, 2048], use: 'normalTexture' }])); assert.deepEqual(sizes([smaller]), [[512, 512]]); assert.notEqual(smaller[2], first[2]);
  const [small] = await w.load(4, file([{ size: [64, 64], use: 'baseColorTexture' }])), [other] = await w.load(5, file([{ size: [64, 64], use: 'normalTexture' }])); assert.equal(other[1], null); assert.equal(other[2], small[2]);
});

test('one that could not be shrunk goes to the page whole and has no key', async () => {
  const [p] = await worker(true).load(1, file([{ size: [2048, 2048], use: 'baseColorTexture' }])); assert.deepEqual([sizes([p])[0], p[2]], [[2048, 2048], undefined]);
});

test('two files with the same picture wear one source, each with a texture of its own', () => {
  const a = fake(8, 8), b = fake(8, 8), first = takePicture(a as unknown as ImageBitmap, 'k')!, t = wear(first); keepBytes(t, () => new Blob(), async () => a as unknown as ImageBitmap, 512); leavePicture(first);
  const second = takePicture(b as unknown as ImageBitmap, 'k')!, u = wear(second); u.colorSpace = THREE.SRGBColorSpace; leavePicture(second);
  assert.equal(u.source, t.source); assert.notEqual(u, t); assert.equal(t.colorSpace, THREE.NoColorSpace); assert.deepEqual([a.closed, b.closed], [false, true]); assert.ok(isShrunk(u) && t.source.version === 1 && u.version === 1);
  const third = takePicture(null, 'k')!; assert.equal(third.source, t.source); leavePicture(third); assert.equal(a.closed, false, 'still worn');
});

test('one that no texture took is closed, and forgotten', () => {
  const a = fake(8, 8); leavePicture(takePicture(a as unknown as ImageBitmap, 'unused')!); assert.equal(a.closed, true); assert.equal(takePicture(null, 'unused'), null);
});
