// #10808: dry dirt at walking distance on ground that is a stretched picture or a plain colour (../ground/dirt.ts). It keeps the ground's
// own large tone, needs no map of the place and adds no thing and no pass. Nothing of it is on phones. Ground that `ground` draws wants none of it.
import * as THREE from 'three';
import { DIRT_LIT, DIRT_MAIN, DIRT_PARS, DirtTiles, dirtUniforms, TRACK_MAIN, TRACK_PARS, TRACK_VERTEX } from '../ground/dirt.ts';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { lookMatches } from './subjects.ts';

export const dirt = {
  /** Which things are such ground (patterns as in `subjects`); none: nothing here is drawn. */
  of: [] as string[],
  /** Marks of wheels on it: they press the ground they lie on a little paler instead of wearing a colour of their own. */
  tracks: [] as string[],
  /** Height of dents, plates, grit and pebbles; 1: as in nature. */
  relief: 1,
  /** How much of a stretched picture's own blur goes, 0 to 1; its large tone stays. */
  calm: 0.8,
  /** How far light and dark soil stand apart; 1: as on a dry lake bed. */
  contrast: 1,
  /** Grains that flash against the sun. */
  sparkle: 0,
};
registerLookPatch({
  id: 'dirt', order: 61, named: true, uniforms: dirtUniforms,
  applies: (material, object, { dirt: { of } }, tier) => tier === 'full' && of.length > 0 && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && lookMatches(of, material, object),
  patch: (shader) => THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', DIRT_PARS)
    && insertShaderText(shader, 'fragmentShader', '#include <normal_fragment_maps>', DIRT_MAIN)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', DIRT_LIT, 'before'),
});
registerLookPatch({
  id: 'dirt-tracks', order: 0, named: true, uniforms: dirtUniforms,
  applies: (material, object, { dirt: { tracks } }, tier) => tier === 'full' && tracks.length > 0 && !!(object as THREE.Mesh | null)?.geometry?.attributes.track && lookMatches(tracks, material, object),
  patch(shader) {
    const end = shader.fragmentShader.lastIndexOf('}'); if (end < 0) return false;
    shader.fragmentShader = `${shader.fragmentShader.slice(0, end)}${TRACK_MAIN}\n}`;
    return insertShaderText(shader, 'vertexShader', '#include <common>', TRACK_VERTEX) && insertShaderText(shader, 'vertexShader', '#include <begin_vertex>', 'vTrack = track;') && insertShaderText(shader, 'fragmentShader', '#include <common>', TRACK_PARS);
  },
  enter(m) { // what is there, times twice what the shader gives: it can make the ground paler too
    const { transparent, depthWrite, blending, blendSrc, blendDst, blendSrcAlpha, blendDstAlpha } = m;
    Object.assign(m, { transparent: true, depthWrite: false, blending: THREE.CustomBlending, blendSrc: THREE.DstColorFactor, blendDst: THREE.SrcColorFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor });
    return () => { Object.assign(m, { transparent, depthWrite, blending, blendSrc, blendDst, blendSrcAlpha, blendDstAlpha }); };
  },
});
const COMES_MS = 1200;
let tiles: DirtTiles | null = null, since = 0;
const forget = () => { tiles?.dispose(); tiles = null; since = 0; dirtUniforms.uDirt.value = null; dirtUniforms.uDirtHow.value.x = 0; };
const make = (renderer: THREE.WebGLRenderer) => tiles ??= new DirtTiles(Math.min(8, renderer.capabilities.getMaxAnisotropy()));
registerLookFrame({
  id: 'dirt', order: 14,
  beforeLink({ renderer, record: { dirt: v }, tier, whole }) { if (tier !== 'full' || !v.of.length) return; make(renderer).draw(renderer, whole); return forget; },
  start: () => forget,
  frame({ renderer, record: { dirt: v }, tier, light, shot, whole, early }) {
    if (tier !== 'full' || !v.of.length) { if (tiles) forget(); return; }
    if (!make(renderer).draw(renderer, whole)) return;
    const u = dirtUniforms, now = performance.now(); since ||= shot || early ? -Infinity : now;
    u.uDirt.value = tiles!.target.texture; u.uDirtHow.value.set(THREE.MathUtils.smoothstep(now - since, 0, COMES_MS), v.relief, v.calm, v.contrast); u.uDirtSpark.value = v.sparkle;
    u.uDirtSun.value.copy(light.sun.position).sub(light.sun.target.position).normalize();
  },
});
