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
const GUST = /diffuseColor \*= vColor;\ndiffuseColor\.rgb\*=1\.0\+vEdenGust\*([\d.]+|uEdenGust);/, HOW_MUCH = 'uniform float uEdenGust;\n';
const gust = (shader: LookShader) => {
  const by = GUST.exec(shader.fragmentShader)?.[1], given = by === 'uEdenGust';
  return !!by && swap(shader, [['vertexShader', '#include <project_vertex>', (s) => `vColor.rgb *= 1.0 + vEdenGust * ${by};\n${s}`], ['fragmentShader', GUST, () => 'diffuseColor *= vColor;'], ['fragmentShader', 'varying float vEdenGust;\n', () => ''],
    ...(given ? [['fragmentShader', HOW_MUCH, () => ''], ['vertexShader', /^/, () => HOW_MUCH]] as Swap[] : [])]);
};
/** three's own beginning of a normal: flat, or the corners', turned over on the far side of a surface with two. */
const BEGIN = /#ifdef FLAT_SHADED\s+vec3 fdx[\s\S]+?#else\s+vec3 normal = normalize\( vNormal \);\s+#ifdef DOUBLE_SIDED\s+normal \*= faceDirection;\s+#endif\s+#endif/;
/** A flat surface's corners have no normal: that is how the card knows it. And of a surface with a single side, or turned inside out, only
 *  what counts as its front is ever drawn. */
const NORMAL = /* glsl */`vec3 flatX = dFdx( vViewPosition ), flatY = dFdy( vViewPosition );
vec3 normal = dot( vNormal, vNormal ) > 0.0 ? normalize( vNormal ) * faceDirection : normalize( cross( flatX, flatY ) );`;
const FLAT = (text: string) => `\n#ifdef FLAT_SHADED\n${text}\n#endif`;
const normals: readonly Swap[] = [
  ['vertexShader', '#include <normal_pars_vertex>', (s) => s + FLAT('varying vec3 vNormal;')],
  ['vertexShader', '#include <normal_vertex>', (s) => s + FLAT('vNormal = vec3( 0.0 );')],
  ['fragmentShader', '#include <normal_pars_fragment>', (s) => s + FLAT('varying vec3 vNormal;')],
  ['fragmentShader', '#include <normal_fragment_begin>', () => THREE.ShaderChunk.normal_fragment_begin.replace(BEGIN, () => NORMAL).replace(SIDE, 'float faceDirection = gl_FrontFacing || uSameText.y > 0.0 ? 1.0 : - 1.0;')],
];
/** Two things that differ from surface to surface become numbers it is given (#10723). x: its glow takes the colour in its corners (the kits' lit
 *  parts); y: its far side takes the light as its near one does (single leaves, gen-mesh/small-scatter.ts). */
const GIVEN = 'uniform vec2 uSameText;\n', SIDE = /float faceDirection = [^;]*;/, LEAF = 'float faceDirection = 1.0;';
const GLOW = '\n#ifdef USE_COLOR\n totalEmissiveRadiance *= vColor.rgb;\n#endif', GLOWS = '#include <emissivemap_fragment>', BEGINS = '#include <normal_fragment_begin>';
function given(shader: LookShader, coloured: boolean): void {
  const own = THREE.ShaderChunk.normal_fragment_begin, lit = own.replace(SIDE, LEAF), leaf = lit !== own && shader.fragmentShader.includes(lit), glows = shader.fragmentShader.includes(GLOWS + GLOW), was = shader.fragmentShader;
  if (leaf) shader.fragmentShader = was.replace(lit, () => BEGINS);
  const flat = BEGIN.test(own) && SIDE.test(own) && swap(shader, normals); if (!flat) shader.fragmentShader = was;
  const glow = coloured && swap(shader, [['fragmentShader', glows ? GLOWS + GLOW : GLOWS, () => `${GLOWS}\ntotalEmissiveRadiance *= mix( vec3( 1.0 ), vColor.rgb, uSameText.x );`]]);
  if (flat || glow) { shader.uniforms.uSameText = { value: new THREE.Vector2(glow && glows ? 1 : 0, flat && leaf ? 1 : 0) }; shader.fragmentShader = GIVEN + shader.fragmentShader; }
}
/** Exported for its test: the text three would be given. */
export function sameText(shader: LookShader): void { const coloured = swap(shader, colours); if (coloured) gust(shader); given(shader, coloured); }

registerLookPatch({
  id: 'same-text', order: 1000,   // after all that anchors on what this puts away
  applies: (m, _object, { environment }, tier) => tier === 'full' && environment.on && (m as THREE.MeshStandardMaterial).isMeshStandardMaterial === true,
  patch: sameText,
});
