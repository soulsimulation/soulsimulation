// Runs the tools of this folder once, with no network, archive or browser (CI's `floaters` job, #8771): the model build
// on a tiny made-up archive, which takes every library the real one takes (glTF-Transform, meshopt, Draco, sharp), and
// the preview page's bundle. Needs `npm ci` here first.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Document, NodeIO } from '@gltf-transform/core';
import { EXTTextureWebP } from '@gltf-transform/extensions';
import sharp from 'sharp';
import { blurGreen, ROUGHNESS_BLUR, smoothRoughness } from './roughness.mjs';
import { CHARACTERS, KIN } from './sources.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const run = (...args) => execFileSync(process.execPath, args, { cwd: HERE, encoding: 'utf8', timeout: 120_000 });

/** A small textured ball inside the crop box, one triangle far outside it (the table), a morph target and an animation. */
async function scan(roughness) {
  const doc = new Document(), buffer = doc.createBuffer(), N = 24;
  const pos = [], uv = [], idx = [];
  for (let i = 0; i <= N; i++) for (let j = 0; j <= N; j++) {
    const a = Math.PI * i / N, b = 2 * Math.PI * j / N;
    pos.push(0.005 + 0.02 * Math.sin(a) * Math.cos(b), 0.02 + 0.02 * Math.cos(a), -0.02 + 0.02 * Math.sin(a) * Math.sin(b));
    uv.push(j / N, i / N);
    if (i < N && j < N) { const k = i * (N + 1) + j; idx.push(k, k + 1, k + N + 1, k + 1, k + N + 2, k + N + 1); }
  }
  const far = pos.length / 3;
  pos.push(1, 0, 1, 2, 0, 1, 1, 0, 2); uv.push(0, 0, 1, 0, 0, 1); idx.push(far, far + 1, far + 2);
  const accessor = (type, array) => doc.createAccessor().setType(type).setArray(array).setBuffer(buffer);
  const png = await sharp({ create: { width: 16, height: 16, channels: 3, background: '#357' } }).png().toBuffer();
  const material = doc.createMaterial().setBaseColorTexture(doc.createTexture().setImage(png).setMimeType('image/png'));
  if (roughness) doc.createExtension(EXTTextureWebP).setRequired(true), material.setMetallicFactor(0).setMetallicRoughnessTexture(doc.createTexture().setImage(roughness).setMimeType('image/webp'));
  const prim = doc.createPrimitive().setMaterial(material).setIndices(accessor('SCALAR', new Uint16Array(idx)))
    .setAttribute('POSITION', accessor('VEC3', new Float32Array(pos))).setAttribute('TEXCOORD_0', accessor('VEC2', new Float32Array(uv)))
    .addTarget(doc.createPrimitiveTarget().setAttribute('POSITION', accessor('VEC3', new Float32Array(pos.length).fill(0.001))));
  const node = doc.createNode('head').setMesh(doc.createMesh().addPrimitive(prim));
  doc.createScene().addChild(node);
  const sampler = doc.createAnimationSampler().setInput(accessor('SCALAR', new Float32Array([0, 1]))).setOutput(accessor('VEC3', new Float32Array(6)));
  doc.createAnimation().addSampler(sampler).addChannel(doc.createAnimationChannel().setTargetNode(node).setTargetPath('translation').setSampler(sampler));
  return new NodeIO().registerExtensions([EXTTextureWebP]).writeBinary(doc);
}

test('build-assets.mjs rebuilds, crops and copies every model of sources.mjs', async () => {
  const tmp = mkdtempSync(join(tmpdir(), 'floaters-'));
  try {
    const archive = join(tmp, 'archive'), out = join(tmp, 'out'), glb = await scan(await noise(16, 120)), all = [...CHARACTERS, ...KIN];
    mkdirSync(join(archive, 'web'), { recursive: true });
    writeFileSync(join(archive, 'scan.glb'), glb);
    for (const s of all) writeFileSync(join(archive, 'web', `${s.archiveId}.glb`), glb);
    writeFileSync(join(archive, 'manifest.json'), JSON.stringify({ models: all.map(s => ({ id: s.archiveId, path: 'scan.glb', title: s.id })) }));
    run('build-assets.mjs', '--archive', archive, '--out', out);

    const { models } = JSON.parse(readFileSync(join(out, 'manifest.json'), 'utf8'));
    assert.deepEqual(models.map(m => m.id), all.map(s => s.id));
    for (const m of models) assert.equal(statSync(join(out, m.file)).size, m.bytes, m.id);
    const ball = 24 * 24 * 2, of = kind => models.filter(m => m.source.process.kind === kind);
    const [rebuilt] = of('rebuilt'), [cropped] = of('cropped-copy');
    assert.deepEqual([rebuilt.model.morphTargets, rebuilt.model.animations], [0, 0], 'the talking-face rig is stripped');
    assert.match(rebuilt.model.textures.join(), /^image\/webp 16x16,image\/webp 16x16$/);
    assert.ok(rebuilt.model.extensions.includes('KHR_draco_mesh_compression'), rebuilt.model.extensions.join());
    assert.ok(rebuilt.model.triangles > 0 && rebuilt.model.triangles < ball, `simplified: ${rebuilt.model.triangles} of ${ball}`);
    assert.ok(cropped.model.bounds.max[0] < 0.1, 'the table is cropped away');
    assert.equal(of('copy').length, all.length - 2);
    for (const m of models) assert.equal(m.source.roughness.width, ROUGHNESS_BLUR, `${m.id}: its roughness is low-passed`);
  } finally { rmSync(tmp, { recursive: true, force: true }); }
});

/** A grey picture whose texels are camera noise around `mean`. */
async function noise(size, mean) {
  const data = Buffer.alloc(size * size * 3); let seed = 1;
  for (let i = 0; i < data.length; i += 3) { seed = (seed * 16807) % 2147483647; data.fill(mean + (seed % 101) - 50, i, i + 3); }
  return sharp(data, { raw: { width: size, height: size, channels: 3 } }).webp({ quality: 95 }).toBuffer();
}
const parts = (glb) => { const n = glb.readUInt32LE(12), json = JSON.parse(glb.subarray(20, 20 + n)), bin = glb.subarray(28 + n); return { json, view: (i) => { const v = json.bufferViews[i]; return bin.subarray(v.byteOffset ?? 0, (v.byteOffset ?? 0) + v.byteLength); } }; };
const spread = async (glb) => { const { json, view } = parts(glb), i = json.textures[json.materials[0].pbrMetallicRoughness.metallicRoughnessTexture.index].extensions.EXT_texture_webp.source, g = (await sharp(view(json.images[i].bufferView)).stats()).channels[1]; return { mean: g.mean, stdev: g.stdev, view: json.images[i].bufferView }; };

test('roughness.mjs takes the noise out of the roughness map and leaves every other byte', async () => {
  const from = Buffer.from(await scan(await noise(256, 120))), was = await spread(from), { glb, maps, width } = await smoothRoughness(from, 32), now = await spread(glb);   // 32 of a 2048 px map is 4 of this one
  assert.equal(width, 32); assert.deepEqual(maps.map(m => m.size), [[256, 256]]); assert.ok(maps[0].after < maps[0].before / 2, `${maps[0].before} to ${maps[0].after} bytes`);
  assert.ok(was.stdev > 20 && now.stdev < was.stdev / 4, `${was.stdev} to ${now.stdev}`); assert.ok(Math.abs(now.mean - was.mean) < 2, `${was.mean} to ${now.mean}`);
  const a = parts(from), b = parts(glb); assert.equal(glb.readUInt32LE(8), glb.length);
  assert.equal(a.json.bufferViews.length, b.json.bufferViews.length);
  for (const i of a.json.bufferViews.keys()) if (i !== was.view) assert.deepEqual(b.view(i), a.view(i), `buffer view ${i}`);
  assert.equal((await smoothRoughness(glb, 32)).glb, glb, 'once is enough');
  await assert.rejects(smoothRoughness(glb, 8), /already low-passed at 32/);
  const bare = Buffer.from(await scan()); assert.equal((await smoothRoughness(bare)).glb, bare, 'no roughness map, no change');
  assert.ok(ROUGHNESS_BLUR > 0);
});
test('the background of the atlas does not bleed into the surface, and channels something reads keep their values', () => {
  const w = 32, data = Buffer.alloc(w * w * 3), mask = new Uint8Array(w * w);
  for (let i = 0; i < w * w; i++) { const seen = i % w < 16; mask[i] = seen ? 1 : 0; data.set([10, seen ? 200 : 0, 30], i * 3); }
  const out = blurGreen(data, w, w, 3, mask, 3), at = (x) => [...out.subarray((8 * w + x) * 3, (8 * w + x) * 3 + 3)];
  assert.deepEqual(at(15), [10, 200, 30]); assert.deepEqual(at(18), [10, 200, 30], 'beyond the edge it goes on, for the smaller sizes'); assert.deepEqual(at(31), [10, 0, 30]);
  assert.deepEqual([...blurGreen(data, w, w, 3, mask, 3, true).subarray(0, 3)], [200, 200, 200], 'nothing reads the others');
});

test('preview.mjs bundles the preview page, the renderer it draws with included', () => {
  const page = join(HERE, '.out', 'preview.js');
  rmSync(page, { force: true });
  run('preview.mjs', '--bundle');
  assert.match(readFileSync(page, 'utf8'), /FloaterView/);
});
