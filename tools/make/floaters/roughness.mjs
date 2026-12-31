#!/usr/bin/env node
/**
 * roughness.mjs — takes the camera noise out of a scan's roughness map (#9609), so that light glides over the glaze
 * instead of breaking into speckle once the map is drawn at its full size.
 *
 * Only the roughness (green) channel is low-passed, with a Gaussian; metalness and occlusion, where a material reads them
 * from the same picture, keep theirs. Only texels that some triangle shows are averaged,
 * so the atlas's empty background does not bleed into the edges of the surface. Every other picture and the geometry
 * stay byte for byte as they are in the file. `asset.extras.roughnessBlur` marks a file that has been through here; a
 * second pass at the same width changes nothing.
 *
 * On one file, no archive needed: node roughness.mjs <in.glb> <out.glb> [--width <texels>]
 */
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import draco3d from 'draco3dgltf';
import sharp from 'sharp';

/** Standard deviation of the Gaussian, in texels of a 2048 px map (a smaller map takes a proportionally smaller one).
 *  8 was kept over 3 by the pictures in #9609: at 3 a glazed forehead still shines in blobs. */
export const ROUGHNESS_BLUR = 8;

const JSON_CHUNK = 0x4e4f534a, BIN_CHUNK = 0x004e4942;
function readGlb(glb) {
  if (glb.readUInt32LE(0) !== 0x46546c67) throw new Error('not a GLB');
  const n = glb.readUInt32LE(12), at = 20 + n;
  if (glb.readUInt32LE(16) !== JSON_CHUNK || glb.readUInt32LE(at + 4) !== BIN_CHUNK) throw new Error('GLB without a JSON and a BIN chunk');
  return { json: JSON.parse(glb.subarray(20, at).toString('utf8')), bin: glb.subarray(at + 8, at + 8 + glb.readUInt32LE(at)) };
}
/** The same file with some buffer views' bytes replaced. */
function writeGlb(json, bin, replaced) {
  const parts = []; let at = 0;
  const views = json.bufferViews.map((view, i) => {
    const bytes = replaced.get(i) ?? bin.subarray(view.byteOffset ?? 0, (view.byteOffset ?? 0) + view.byteLength), pad = Buffer.alloc((4 - bytes.length % 4) % 4);
    parts.push(bytes, pad); const out = { ...view, byteOffset: at, byteLength: bytes.length }; at += bytes.length + pad.length; return out;
  });
  const text = Buffer.from(JSON.stringify({ ...json, buffers: [{ ...json.buffers[0], byteLength: at }], bufferViews: views })), body = Buffer.concat([text, Buffer.alloc((4 - text.length % 4) % 4, 0x20)]);
  const head = Buffer.alloc(20), mid = Buffer.alloc(8);
  [0x46546c67, 2, 28 + body.length + at, body.length, JSON_CHUNK].forEach((v, i) => head.writeUInt32LE(v, i * 4)); mid.writeUInt32LE(at, 0); mid.writeUInt32LE(BIN_CHUNK, 4);
  return Buffer.concat([head, body, mid, ...parts]);
}

/** 1 for each texel a triangle shows (touches, so thin triangles leave no holes). */
function drawTriangles(mask, w, h, uv, index) {
  for (let t = 0; t + 2 < index.length; t += 3) {
    const x = [0, 1, 2].map((k) => uv[index[t + k] * 2] * w), y = [0, 1, 2].map((k) => uv[index[t + k] * 2 + 1] * h);
    const area = (x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0]), s = area < 0 ? -1 : 1;
    const y0 = Math.max(0, Math.floor(Math.min(...y))), y1 = Math.min(h - 1, Math.floor(Math.max(...y))), x0 = Math.max(0, Math.floor(Math.min(...x))), x1 = Math.min(w - 1, Math.floor(Math.max(...x)));
    for (let py = y0; py <= y1; py++) for (let px = x0; px <= x1; px++) {
      let inside = true;
      for (let k = 0; k < 3 && inside; k++) { const j = (k + 1) % 3, ex = (x[j] - x[k]) * s, ey = (y[j] - y[k]) * s; inside = ex * (py + 0.5 - y[k]) - ey * (px + 0.5 - x[k]) >= -0.5 * (Math.abs(ex) + Math.abs(ey)); }
      if (inside) mask[py * w + px] = 1;
    }
  }
}
function gaussian(src, w, h, sigma) {
  const r = Math.ceil(sigma * 3), k = Float32Array.from({ length: 2 * r + 1 }, (_, i) => Math.exp(-((i - r) ** 2) / (2 * sigma * sigma)));
  const pass = (from, along, across, step, next) => { const to = new Float32Array(from.length);
    for (let j = 0; j < across; j++) for (let i = 0; i < along; i++) { let sum = 0; const lo = Math.max(-r, -i), hi = Math.min(r, along - 1 - i), at = j * next + i * step; for (let d = lo; d <= hi; d++) sum += k[d + r] * from[at + d * step]; to[at] = sum; }
    return to; };
  return pass(pass(src, w, h, 1, w), h, w, w, 1);
}
/** Low-passes channel 1 of interleaved pixels, averaging only the texels in `mask`; one with none near keeps its value.
 *  `alone`: nothing reads channels 0 and 2, so they take the same value (the encoder mixes channels: their noise would
 *  come back into this one, and cost bytes). */
export function blurGreen(data, w, h, channels, mask, sigma, alone = false) {
  const value = new Float32Array(w * h), weight = new Float32Array(w * h);
  for (let i = 0; i < w * h; i++) if (mask[i]) { weight[i] = 1; value[i] = data[i * channels + 1]; }
  const sum = gaussian(value, w, h, sigma), of = gaussian(weight, w, h, sigma), out = Buffer.from(data);
  for (let i = 0; i < w * h; i++) if (of[i] > 1e-3) out[i * channels + 1] = Math.round(sum[i] / of[i]);
  if (alone) for (let i = 0; i < out.length; i += channels) out[i] = out[i + 2] = out[i + 1];
  return out;
}

const pictureOf = (json, ref) => { const t = ref && json.textures[ref.index]; return t ? t.extensions?.EXT_texture_webp?.source ?? t.source : undefined; };
let io;
async function reader() {
  return (io ??= new NodeIO().registerExtensions(ALL_EXTENSIONS).registerDependencies({ 'draco3d.decoder': await draco3d.createDecoderModule() }));
}

/** The file with its roughness maps low-passed, the bytes each of those maps took before and takes now (none when nothing
 *  was done), and the width its maps are low-passed at (undefined: it has none, or they are as scanned). */
export async function smoothRoughness(glb, width = ROUGHNESS_BLUR) {
  const { json, bin } = readGlb(glb), done = json.asset.extras?.roughnessBlur;
  if (done !== undefined && done !== width) throw new Error(`roughness is already low-passed at ${done}: start from the unfiltered file`);
  if (done === width || !width) return { glb, maps: [], width: done };
  const materials = json.materials ?? [], images = new Set(materials.map((m) => pictureOf(json, m.pbrMetallicRoughness?.metallicRoughnessTexture)).filter((i) => i !== undefined));
  if (!images.size) return { glb, maps: [] };
  const meshes = (await (await reader()).readBinary(glb)).getRoot().listMeshes(), replaced = new Map(), maps = [];
  for (const image of images) {
    const shownElsewhere = materials.some((m) => [m.pbrMetallicRoughness?.baseColorTexture, m.normalTexture, m.emissiveTexture].some((ref) => pictureOf(json, ref) === image));
    if (shownElsewhere) throw new Error(`image ${image} is a roughness map and a colour or normal map at once`);
    const { bufferView, mimeType } = json.images[image], view = json.bufferViews[bufferView], was = bin.subarray(view.byteOffset ?? 0, (view.byteOffset ?? 0) + view.byteLength);
    const { data, info: { width: w, height: h, channels } } = await sharp(was).raw().toBuffer({ resolveWithObject: true });
    if (channels < 3) throw new Error(`image ${image} has ${channels} channels: a roughness map has three or four`);
    const mask = new Uint8Array(w * h);
    json.meshes.forEach((mesh, i) => mesh.primitives.forEach((p, j) => {
      const ref = materials[p.material]?.pbrMetallicRoughness?.metallicRoughnessTexture; if (pictureOf(json, ref) !== image) return;
      const prim = meshes[i].listPrimitives()[j], uv = prim.getAttribute(`TEXCOORD_${ref.texCoord ?? 0}`), accessor = prim.getIndices();
      if (ref.extensions?.KHR_texture_transform || uv.getNormalized() || (p.mode ?? 4) !== 4) { mask.fill(1); return; }   // where it shows is not worked out for these: every texel counts
      drawTriangles(mask, w, h, uv.getArray(), accessor ? accessor.getArray() : Uint32Array.from({ length: uv.getCount() }, (_, k) => k));
    }));
    const alone = !materials.some((m) => pictureOf(json, m.occlusionTexture) === image || (pictureOf(json, m.pbrMetallicRoughness?.metallicRoughnessTexture) === image && (m.pbrMetallicRoughness.metallicFactor ?? 1) > 0));
    const raw = sharp(blurGreen(data, w, h, channels, mask, width * Math.max(w, h) / 2048, alone), { raw: { width: w, height: h, channels } });
    const now = await (mimeType === 'image/webp' ? raw.webp({ quality: 80 }) : mimeType === 'image/jpeg' ? raw.jpeg({ quality: 90 }) : raw.png()).toBuffer();
    replaced.set(bufferView, now); maps.push({ image, size: [w, h], before: was.length, after: now.length });
  }
  json.asset.extras = { ...json.asset.extras, roughnessBlur: width };
  return { glb: writeGlb(json, bin, replaced), maps, width };
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const argv = process.argv.slice(2), at = argv.indexOf('--width'), width = at < 0 ? ROUGHNESS_BLUR : Number(argv.splice(at, 2)[1]), [from, to] = argv;
  if (!from || !to || !(width > 0)) { console.error('node roughness.mjs <in.glb> <out.glb> [--width <texels>]'); process.exit(1); }
  const was = fs.readFileSync(from), { glb, maps } = await smoothRoughness(was, width);
  fs.writeFileSync(to, glb);
  console.log(`${was.length} → ${glb.length} bytes; roughness ${maps.map((m) => `${m.size.join('x')}: ${m.before} → ${m.after}`).join(', ') || 'left as it is'}`);
}
