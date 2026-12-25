// Offline: node --test apps/web/src/roof-night-light.test.ts
// The night map is painted from above, so it can't tell a floor from the roof over it: a roof takes no light from the
// lamps under it, and nothing that lay lit before goes dark (ground on a hill, stairs, a floor under a high lamp).
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GodWorldLiving } from './world-env.ts';
import { installNightLighting, poolBase, UNDER_ROOF_GLSL } from './WorldNightLights.ts';

const [, args, body] = /float edenUnderRoof\(([^)]*)\)\s*\{([\s\S]*?)\n\}/.exec(UNDER_ROOF_GLSL)!;
const fn = new Function('smoothstep', ...args.split(',').map((a) => a.trim().split(' ')[1]), body) as (s: (a: number, b: number, x: number) => number, rise: number, up: number) => number;
const kept = (rise: number, up: number) => fn((a, b, x) => THREE.MathUtils.smoothstep(x, a, b), rise, up);

test('a roof over a lamp keeps none of its light; floors, tables, walls and ceilings keep all of it', () => {
  assert.equal(kept(3.7, 1), 0, 'flat roof'); assert.ok(kept(2.4, 1) < 0.11, 'low eave'); assert.equal(kept(3, Math.cos(Math.PI / 6)), 0, 'pitched roof');
  assert.equal(kept(0, 1), 1, 'floor'); assert.equal(kept(0.8, 1), 1, 'table'); assert.equal(kept(3, 0), 1, 'wall'); assert.equal(kept(3, -1), 1, 'ceiling');
  let most = 0; for (let y = 0; y < 4; y += 0.01) most = Math.max(most, kept(y, 1) - kept(y + 0.01, 1));
  assert.ok(most < 0.035, `no line across a stair or a slope: ${most} in a centimetre`);
});
test('the shader asks it of every storey, with the way the surface faces in the world', () => {
  installNightLighting();
  assert.equal(THREE.ShaderChunk.lights_fragment_end.match(/\*edenUnderRoof\(/g)?.length, 2);
  assert.match(THREE.ShaderChunk.lights_fragment_end, /edenUp=dot\(geometryNormal,viewMatrix\[1\]\.xyz\)/);
  assert.match(THREE.ShaderChunk.lights_pars_begin, /float edenUnderRoof\(/);
  assert.match(THREE.ShaderChunk.lights_fragment_begin, /vec3 geometryNormal = /);
});
test('ground stays lit on a hill however steep; on ground that climbs little a pool keeps its height', () => {
  assert.equal(poolBase(() => 0, 0, 0, 0, 3.2), 0); assert.equal(poolBase((x) => x * 0.2, 0, 0, 0, 3.2), 0, 'a gentle slope as before');
  for (const steep of [0.5, 1, 2]) for (const turn of [0, 0.2, 0.39]) {
    const hill = (x: number, z: number) => steep * (x * Math.cos(turn) + z * Math.sin(turn)), base = poolBase(hill, 0, 0, 0, 3.2);
    for (let r = 0; r <= 4.4; r += 0.2) assert.equal(kept(hill(r * Math.cos(turn), r * Math.sin(turn)) - base, 1), 1, `slope ${steep}, ${r.toFixed(1)} m up it`);
  }
  assert.equal(kept(3.2 - poolBase(() => 0, 0, 0, 0, 3.2, 5.5), 1), 1, 'a bridge or balcony under a lamp 5.5 m high');
});
/** The pools a world with one thing paints. */
const pools = (def: object, pose: object, groundAt: (x: number, z: number) => number, id = 'lamp') => {
  const model = { entities: new Map([['a', { id: 'a', def: id }]]), state: {}, constants: { extent: 100 }, ground: () => ({ extent: [-100, -100, 100, 100] }), resolvedDef: () => def, worldPose: () => ({ x: 0, y: 0, z: 0, yaw: 0, s: 1, ...pose }) };
  const living = new GodWorldLiving({ active: true, group: new THREE.Group(), model, groundAt } as never); living.update(1000, 0);
  const got = (living as unknown as { sourcePools: { base: number }[] }).sourcePools; living.dispose(); return got;
};
test('the world\'s lamps and strings of bulbs are painted from those heights', () => {
  const lamp = { components: { light: { range: 8 } } }, strand = { size: { box: [7, 0.4, 0.2] } };
  assert.equal(pools(lamp, {}, () => 0)[0].base, 0);
  assert.ok(pools(lamp, {}, (x) => x)[0].base > 2, 'a lamp at the foot of a slope');
  const flat = pools(strand, { y: 2.3 }, () => 0, 'festoon'); assert.equal(flat.length, 8); assert.ok(flat.every((p) => p.base === 0));
  assert.ok(pools(strand, { y: 5.4 }, () => 0, 'festoon').every((p) => 3 - p.base < 2), 'bulbs over a balcony 3 m up light its floor');
});
