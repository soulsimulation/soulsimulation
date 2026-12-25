import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { installNightLighting } from '../../WorldNightLights.ts';
import './index.ts';
import { lookPatches, type LookPatchContext, type LookShader } from './registry.ts';
import { resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';

/** What the page itself reads on such ground, as a browser lists it for a drawn page: baked light, mirrored light, clouds,
 *  cover, soft shade, the light table, two shadow maps, and the grain of the land far off. */
const PAGE = 9;
/** A graphics card gives one material at least so many; WebGL promises no more, and with one more nothing is drawn. */
const LIMIT = 16;

void test('ground reads no more pictures than every graphics card allows, with all of the look on it', () => {
  installNightLighting();
  for (const [world, own] of Object.entries(WORLD_LOOKS)) {
    if (!(own as { ground?: unknown }).ground) continue;
    const record = resolveLook('full', own), material = new THREE.MeshStandardMaterial(), object = new THREE.Mesh(new THREE.PlaneGeometry(), material), lib = THREE.ShaderLib.standard, shader = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: {} } as unknown as LookShader; material.name = 'look ground'; object.name = 'entity-terrain ground'; // as the world names it: what is for all but the ground stays out
    const count = () => new Set([...shader.fragmentShader.matchAll(/^\s*uniform[^;]*sampler\w+ ([^;]+);/gm)].flatMap((m) => m[1].split(',').map((n) => n.trim()))), used: string[] = [], before = count();
    for (const p of lookPatches().slice().sort((a, b) => (a.order ?? 0) - (b.order ?? 0))) {
      if (!p.patch || p.id !== 'ground' && p.id !== 'far-air' && !p.applies(material, object, record, 'full')) continue;
      if (p.patch(shader, { record, tier: 'full', material, object } as unknown as LookPatchContext) !== false) used.push(p.id);
    }
    const mine = new Set([...count()].filter((n) => !before.has(n))); assert.ok(used.includes('ground') && mine.has('uGroundLand') && mine.has('uGroundBend'), `${used}`);
    assert.ok(mine.size + PAGE <= LIMIT, `${world}: ${mine.size} of the look and ${PAGE} of the page: ${[...mine].join(', ')}`);
  }
});
