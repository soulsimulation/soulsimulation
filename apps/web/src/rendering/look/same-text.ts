// One text for surfaces that differ in next to nothing (#10877). A graphics card's driver takes 0.3 to 0.6 s for a surface's program on a
// laptop, and next to none for one whose text it has just had. The page's surfaces come with and without colours in their corners, with one
// side or two, flat or smooth, moved by the wind or not: a dozen texts, all but a line or two the same. Here those lines go to the vertex
// part, which is small, or become a question the card answers while it draws, and the text that is long is the same for all of them.
import * as THREE from 'three';
import { registerLookPatch, type LookShader } from './registry.ts';

type Swap = readonly ['vertexShader' | 'fragmentShader', string | RegExp, (found: string, ...rest: string[]) => string];
/** All of these or none: a varying that only one of the two parts knows does not link. */
function swap(shader: LookShader, swaps: readonly Swap[]): boolean {
  if (!swaps.every(([stage, from]) => typeof from === 'string' ? shader[stage].includes(from) : from.test(shader[stage]))) return false;
  for (const [stage, from, to] of swaps) shader[stage] = shader[stage].replace(from, to);
  return true;
}
const COLOURED = '#if ! ( defined( USE_COLOR ) || defined( USE_COLOR_ALPHA ) || defined( USE_INSTANCING_COLOR ) || defined( USE_BATCHING_COLOR ) )';
/** No colours in the corners: they are white. */
const colours: readonly Swap[] = [
  ['vertexShader', '#include <color_pars_vertex>', (s) => `${s}\n${COLOURED}\nvarying vec4 vColor;\n#endif`],
  ['vertexShader', '#include <color_vertex>', (s) => `vColor = vec4( 1.0 );\n${s}`],
  ['fragmentShader', '#include <color_pars_fragment>', () => 'varying vec4 vColor;'],
  ['fragmentShader', '#include <color_fragment>', () => 'diffuseColor *= vColor;'],
];
/** What the wind does to a plant's colour (atmosphere/wind.ts), if it is the first thing done to it. */
const GUST = /diffuseColor \*= vColor;\ndiffuseColor\.rgb\*=1\.0\+vEdenGust\*([\d.]+);/;
const gust = (shader: LookShader) => {
  const by = GUST.exec(shader.fragmentShader)?.[1];
  return !!by && swap(shader, [['vertexShader', '#include <project_vertex>', (s) => `vColor.rgb *= 1.0 + vEdenGust * ${by};\n${s}`], ['fragmentShader', GUST, () => 'diffuseColor *= vColor;'], ['fragmentShader', 'varying float vEdenGust;\n', () => '']]);
};
/** three's own beginning of a normal: flat, or the corners', turned over on the far side of a surface with two. */
const BEGIN = /#ifdef FLAT_SHADED\s+vec3 fdx[\s\S]+?#else\s+vec3 normal = normalize\( vNormal \);\s+#ifdef DOUBLE_SIDED\s+normal \*= faceDirection;\s+#endif\s+#endif/;
/** Whether a surface is flat the material says, not each point: a card that knows it for the whole surface skips the other half. Asked of every
 *  point (is there a normal?), it did both and lost 1 ms in 30 on a laptop. Of a surface with a single side, or turned inside out, only what
 *  counts as its front is ever drawn. */
const NORMAL = /* glsl */`vec3 normal;
if ( uFlat > 0.5 ) normal = normalize( cross( dFdx( vViewPosition ), dFdy( vViewPosition ) ) );
else normal = normalize( vNormal ) * faceDirection;`;
const FLAT = (text: string) => `\n#ifdef FLAT_SHADED\n${text}\n#endif`;
const normals: readonly Swap[] = [
  ['vertexShader', '#include <normal_pars_vertex>', (s) => s + FLAT('varying vec3 vNormal;')],
  ['vertexShader', '#include <normal_vertex>', (s) => s + FLAT('vNormal = vec3( 0.0 );')],
  ['fragmentShader', '#include <normal_pars_fragment>', (s) => `${s}${FLAT('varying vec3 vNormal;')}\nuniform float uFlat;`],
  ['fragmentShader', '#include <normal_fragment_begin>', () => THREE.ShaderChunk.normal_fragment_begin.replace(BEGIN, () => NORMAL)],
];
/** Exported for its test: the text three would be given. */
export function sameText(shader: LookShader, flat: boolean): void {
  if (swap(shader, colours)) gust(shader);
  if (BEGIN.test(THREE.ShaderChunk.normal_fragment_begin) && swap(shader, normals)) shader.uniforms.uFlat = { value: flat ? 1 : 0 };
}

registerLookPatch({
  id: 'same-text', order: 1000,   // after all that anchors on what this puts away
  applies: (m, _object, { environment }, tier) => tier === 'full' && environment.on && (m as THREE.MeshStandardMaterial).isMeshStandardMaterial === true,
  patch: (shader, { material }) => sameText(shader, (material as THREE.MeshStandardMaterial).flatShading),
});
