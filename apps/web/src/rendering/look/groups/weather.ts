// #11531: what rain and dust have left on the outer walls of houses: damp at the foot, thin runs under sills and eaves. Drawn by the walls' own
// shader (WorldEdenRealism.ts), which has it whether a look is on or not; this only says how much. Not on phones.
import { edenLived } from '../../../WorldEdenRealism.ts';
import type * as THREE from 'three';
import { MEAN_NOISE } from '../../../gen-mesh/mean-noise.ts';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';

export const weather = {
  /** How much of it there is; 0: walls as if built today, 1: as after some years. */
  walls: 0,
  /** How uneven library things of stone, plaster and wood are; 0: one flat colour, as the library paints them. */
  things: 0,
};
const uneven: THREE.IUniform<number> = { value: 0 }, none = () => { edenLived.value.x = uneven.value = 0; };
registerLookFrame({ id: 'weather', order: 15, start: () => none, frame({ record: { weather: v }, tier }) { edenLived.value.x = tier === 'full' ? v.walls : 0; uneven.value = tier === 'full' ? v.things : 0; } });

/** How far cloud, mottle and grain of each stuff go from its own colour, both ways, so that its mean stays the library's colour. */
const STUFF: Readonly<Record<string, readonly [number, number, number]>> = { stone: [0.34, 0.24, 0.16], rock: [0.34, 0.24, 0.16], cobble: [0.3, 0.24, 0.16], brick: [0.2, 0.2, 0.12], plaster: [0.17, 0.1, 0.06], wood: [0.16, 0.16, 0.12] };
const stuffOf = (m: THREE.Material) => STUFF[m.userData.madeOf as string];
registerLookPatch({
  id: 'uneven', order: 35, uniforms: { uUneven: uneven },
  applies: (material, _object, { weather: { things } }, tier) => tier === 'full' && things > 0 && !material.transparent && !!stuffOf(material),
  patch(shader, { material }) { // by place in the thing itself, so nothing swims on what is carried; the slanted plane has no seam on any side of a box or a drum
    shader.uniforms.uStuff = { value: stuffOf(material) };
    return insertShaderText(shader, 'vertexShader', '#include <common>', 'varying vec2 vUneven;')
      && insertShaderText(shader, 'vertexShader', '#include <begin_vertex>', 'vUneven = vec2(position.x + .7 * position.z, position.y + .3 * (position.z - position.x));')
      && insertShaderText(shader, 'fragmentShader', '#include <common>', `varying vec2 vUneven; uniform float uUneven; uniform vec3 uStuff;${MEAN_NOISE}`)
      && insertShaderText(shader, 'fragmentShader', '#include <color_fragment>', `{ float px = max(length(dFdx(vUneven)), length(dFdy(vUneven)));
  diffuseColor.rgb *= 1. + uUneven * dot(uStuff, vec3(oldNoise(vUneven, vec2(.83, .61), px), oldNoise(vUneven + 19., vec2(.17, .13), px), oldNoise(vUneven + 43., vec2(.034, .027), px)) - .5) * 2.; }`);
  },
});
