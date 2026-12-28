// Offline: node --test apps/web/src/upstairs-light.test.ts
// The night map is painted from above and one layer lights a whole storey, so the outside of a house glowed with the lamps
// in it (#11630). A surface takes an upstairs lamp's light only when it doesn't look away from it.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { FACES_LIGHT_GLSL, installNightLighting } from './WorldNightLights.ts';

const [, args, body] = /float edenFacesLight\(([^)]*)\)\s*\{([\s\S]*?)\n\}/.exec(FACES_LIGHT_GLSL)!;
const fn = new Function('smoothstep', 'max', ...args.split(',').map((a) => a.trim().split(' ')[1]), body) as (s: (a: number, b: number, x: number) => number, m: typeof Math.max, before: number, behind: number) => number;
type Lamp = [x: number, z: number, radius?: number];
/** A lamp's pool as the map paints it: radius .3 and halo .4 of a floor lamp's 8 m. */
const light = (lamps: Lamp[], x: number, z: number) => lamps.reduce((sum, [lx, lz, r = 2.4]) => { const d = (x - lx) ** 2 + (z - lz) ** 2; return sum + 0.8 * (Math.exp(-d / r ** 2) + 0.18 * Math.exp(-d / (r * 4 / 3) ** 2)); }, 0);
/** How much a surface at x, z that looks along nx, nz (level part of its normal) keeps. */
const kept = (lamps: Lamp[], x: number, z: number, nx: number, nz: number) => fn((a, b, v) => THREE.MathUtils.smoothstep(v, a, b), Math.max, light(lamps, x + nx / 2, z + nz / 2), light(lamps, x - nx / 2, z - nz / 2));
const SIDES = [[1, 0], [-1, 0], [0, 1], [0, -1]], HALF = 2.5, THICK = 0.11, along = Array.from({ length: 25 }, (_, i) => (i / 12 - 1) * HALF);
const spots: Lamp[] = [[0, 0], [0.8, -0.8], [2.1, 2.1], [-2.2, 0.4]];

test('round a room 5 m wide the outer walls keep none of its lamp, the inner walls and the floor all of it', () => {
  for (const lamp of spots) for (const [nx, nz] of SIDES) for (const t of along) {
    const at = (r: number): [number, number] => [nx * r + nz * t, nz * r + nx * t];
    assert.ok(kept([lamp], ...at(HALF + THICK), nx, nz) < 0.02, `outer wall ${nx},${nz} at ${t}, lamp ${lamp}`);
    assert.equal(kept([lamp], ...at(HALF), -nx, -nz), 1, `inner wall ${nx},${nz} at ${t}, lamp ${lamp}`);
    assert.equal(kept([lamp], ...at(1), 0, 0), 1, 'floor and ceiling');
  }
});
test('outside too a wall that looks at a lamp keeps its light: a lamp on a balcony, the rail on its far side dark', () => {
  assert.equal(kept([[0, 1]], 0, 0, 0, 1), 1, 'the wall behind the balcony'); assert.equal(kept([[0, 1]], 0, 2, 0, 1), 0, 'the rail from outside'); assert.equal(kept([[0, 1]], 0, 1.9, 0, -1), 1, 'the rail from inside');
});
test('a round thing in the light goes dark without a line, and a floor that slopes a little keeps nearly all', () => {
  let last = 1, most = 0; for (let a = 0; a <= 180; a++) { const k = kept([[0, 0]], 1.5, 0, -Math.cos(a * Math.PI / 180), Math.sin(a * Math.PI / 180)); most = Math.max(most, last - k); last = k; }
  assert.ok(most < 0.12, `${most} in a degree`); assert.ok(kept([[0, 0]], 1.5, 0, 0.02, 0) > 0.9);
});
test('the shader asks it once for each upper layer, with the surface as it is without its bumps', () => {
  installNightLighting(); const end = THREE.ShaderChunk.lights_fragment_end;
  assert.equal(end.match(/edenFacesLight\(/g)?.length, 1); assert.ok(end.indexOf('edenFacesLight(') > end.indexOf('for(int edenI=1;'), 'the ground\'s own layer is left as it was');
  assert.match(THREE.ShaderChunk.project_vertex, /#ifdef USE_SKINNING\nvEdenAllRound=1\.0;/); assert.match(end, /max\(vEdenAllRound,edenFacesLight\(/, 'a body keeps it all');
  assert.match(THREE.ShaderChunk.lights_pars_begin, /float edenFacesLight\(/); assert.match(THREE.ShaderChunk.normal_fragment_begin, /vec3 nonPerturbedNormal = normal;/);
});
