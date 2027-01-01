// The Little Martians' floating heads: where one is drawn at a tick, and that the model table is the shipped files' own.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { floaterBody, FLOATER_HOVER } from './bodies/body.ts';
import { FLOATER_MODELS } from './bodies/models.ts';
import { BOB, floaterPose } from './bodies/pose.ts';
import type { Body } from '../things/catalog/types.ts';

const FLOAT: Body = { family: 'floater', model: 'verdelis' };

test('a floater body without a height floats at the usual one', () => {
  assert.deepEqual(floaterBody({ family: 'floater', model: 'kweku', radius: 0.3 }), { family: 'floater', model: 'kweku', radius: 0.3, hoverHeight: FLOATER_HOVER });
});

test('pose: bob, tilt and yaw are pure functions of the sampled tick (no wall clock, no state)', () => {
  const body = floaterBody(FLOAT);
  const ground = { p: [1, 0, 2] as [number, number, number], yaw: 0.3 };
  const a = floaterPose('lm-verdelis', ground, body, 1234.5, 0.05, 0.8);
  for (let i = 0; i < 50; i++) floaterPose(`other-${i}`, ground, body, i * 7, 0.05);
  assert.deepEqual(floaterPose('lm-verdelis', ground, body, 1234.5, 0.05, 0.8), a);
  // it bobs around the hover height within its amplitude, and differs between heads at one tick
  let lo = Infinity, hi = -Infinity;
  for (let t = 0; t < 2000; t += 3) {
    const y = floaterPose('lm-verdelis', ground, body, t, 0.05).p[1] - body.hoverHeight;
    lo = Math.min(lo, y);
    hi = Math.max(hi, y);
  }
  assert.ok(hi <= BOB.amp + 1e-12 && lo >= -BOB.amp - 1e-12 && hi - lo > BOB.amp, `bob range ${lo}..${hi}`);
  assert.notEqual(floaterPose('lm-ada', ground, body, 100, 0.05).p[1], floaterPose('lm-kweku', ground, body, 100, 0.05).p[1]);
  // leaning into travel grows with speed and is capped
  const still = floaterPose('x', ground, body, 10, 0.05, 0), fast = floaterPose('x', ground, body, 10, 0.05, 1.2), faster = floaterPose('x', ground, body, 10, 0.05, 9);
  assert.ok(fast.pitch > still.pitch && faster.pitch - still.pitch <= BOB.leanMax + 1e-12);
});

const HERE = path.dirname(fileURLToPath(import.meta.url));
function charactersDir(): string {
  for (let d = HERE; d !== path.dirname(d); d = path.dirname(d)) {
    const c = path.join(d, 'worlds', 'littlemartians', 'characters');
    if (fs.existsSync(path.join(c, 'manifest.json'))) return c;
  }
  throw new Error('worlds/littlemartians/characters/manifest.json not found above engine/test');
}

/** The JSON chunk of a GLB, after checking the container (magic, version 2, declared length, chunk types). */
function glbJson(buf: Buffer): Record<string, unknown> {
  assert.equal(buf.readUInt32LE(0), 0x46546c67, 'magic glTF');
  assert.equal(buf.readUInt32LE(4), 2, 'version 2');
  assert.equal(buf.readUInt32LE(8), buf.length, 'declared length');
  const jsonLen = buf.readUInt32LE(12);
  assert.equal(buf.readUInt32LE(16), 0x4e4f534a, 'JSON chunk');
  const binAt = 20 + jsonLen;
  assert.equal(buf.readUInt32LE(binAt + 4), 0x004e4942, 'BIN chunk');
  assert.equal(binAt + 8 + buf.readUInt32LE(binAt), buf.length, 'BIN chunk fills the file');
  return JSON.parse(buf.subarray(20, binAt).toString('utf8'));
}

test('models: every shipped GLB is a valid static glTF (no skins, morph targets or animations) matching its manifest', () => {
  const dir = charactersDir();
  const manifest = JSON.parse(fs.readFileSync(path.join(dir, 'manifest.json'), 'utf8')) as { models: { id: string; group: string; file: string; bytes: number; sha256: string; facing: { yaw: number }; license: { owner: string }; lore: object; source: { archiveId: string } }[] };
  assert.deepEqual(manifest.models.map((m) => [m.id, m.group, m.file]), FLOATER_MODELS.map((m) => [m.id, m.group, m.file]), 'engine/bodies/models.ts matches the manifest');
  assert.deepEqual(manifest.models.filter((m) => m.group === 'floater').map((m) => m.id), ['verdelis', 'kalama', 'kweku', 'mycos', 'ada', 'shuijing', 'nyx']);
  for (const m of manifest.models) {
    const buf = fs.readFileSync(path.join(dir, m.file));
    assert.equal(buf.length, m.bytes, m.id);
    assert.equal(createHash('sha256').update(buf).digest('hex'), m.sha256, m.id);
    assert.equal(FLOATER_MODELS.find((x) => x.id === m.id)?.facingYaw, m.facing.yaw, `${m.id} facing`);
    assert.ok(m.license.owner && Object.keys(m.lore).length && !/rigged/.test(m.source.archiveId), m.id);
    const j = glbJson(buf) as { skins?: unknown[]; animations?: unknown[]; meshes?: { primitives: { targets?: unknown[] }[]; weights?: unknown[] }[]; nodes?: { skin?: number; weights?: unknown[] }[]; extensionsRequired?: string[] };
    assert.equal(j.skins?.length ?? 0, 0, `${m.id} skins`);
    assert.equal(j.animations?.length ?? 0, 0, `${m.id} animations`);
    for (const mesh of j.meshes ?? []) {
      assert.equal(mesh.weights?.length ?? 0, 0, `${m.id} mesh weights`);
      for (const prim of mesh.primitives) assert.equal(prim.targets?.length ?? 0, 0, `${m.id} morph targets`);
    }
    for (const n of j.nodes ?? []) assert.ok(n.skin === undefined && !n.weights?.length, `${m.id} node skin/weights`);
    for (const ext of j.extensionsRequired ?? []) assert.ok(['KHR_draco_mesh_compression', 'EXT_texture_webp'].includes(ext), `${m.id} requires ${ext}`);
  }
});
