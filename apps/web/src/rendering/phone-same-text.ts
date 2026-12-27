// On a phone, one text for surfaces that differ in next to nothing (#11010). The page's surfaces come with and without colours in their
// corners, with one side or two, flat or smooth: many texts, all but a line or two the same, and a phone's driver takes 0.2 to 0.7 s for
// each new one, next to none for one it has just had. The new look does this for a computer, by its patches (look/same-text.ts, which says
// how); it is not there on a phone, so here it is done once for the whole page, in three's own parts, before the first program.
import * as THREE from 'three';

const COLOURED = 'defined( USE_COLOR ) || defined( USE_COLOR_ALPHA ) || defined( USE_INSTANCING_COLOR ) || defined( USE_BATCHING_COLOR )';
/** Only for three's standard surfaces: both parts of those are whole, and it is they that are long. */
const standard = (then: string, otherwise = '') => `\n#ifdef STANDARD\n${then}\n#else\n${otherwise}\n#endif\n`;
const flat = (text: string) => `\n#if defined( STANDARD ) && defined( FLAT_SHADED )\n${text}\n#endif\n`;
const BEGIN = /#ifdef FLAT_SHADED\s+vec3 fdx[\s\S]+?#else\s+vec3 normal = normalize\( vNormal \);\s+#ifdef DOUBLE_SIDED\s+normal \*= faceDirection;\s+#endif\s+#endif/;
/** A flat surface's corners have no normal: that is how the card knows it. Of a surface with one side only its front is ever drawn. */
const NORMAL = `vec3 flatX = dFdx( vViewPosition ), flatY = dFdy( vViewPosition );
vec3 normal = dot( vNormal, vNormal ) > 0.0 ? normalize( vNormal ) * faceDirection : normalize( cross( flatX, flatY ) );`;

type Parts = Record<string, string>;
/** Changes three's parts, all or none. Exported for its test. */
export function sameTextIn(parts: Parts): boolean {
  if (!BEGIN.test(parts.normal_fragment_begin) || !parts.color_fragment.includes('diffuseColor *= vColor;') || !parts.color_pars_fragment.includes('varying vec4 vColor;')) return false;
  parts.color_pars_vertex += `\n#if defined( STANDARD ) && ! ( ${COLOURED} )\nvarying vec4 vColor;\n#endif\n`;
  parts.color_vertex = `#if defined( STANDARD ) && ! ( ${COLOURED} )\nvColor = vec4( 1.0 );\n#endif\n${parts.color_vertex}`;
  parts.color_pars_fragment = standard('varying vec4 vColor;', parts.color_pars_fragment);
  parts.color_fragment = standard('diffuseColor *= vColor;', parts.color_fragment);
  parts.normal_pars_vertex += flat('varying vec3 vNormal;');
  parts.normal_vertex += flat('vNormal = vec3( 0.0 );');
  parts.normal_pars_fragment += flat('varying vec3 vNormal;');
  parts.normal_fragment_begin = parts.normal_fragment_begin.replace(BEGIN, (own) => standard(NORMAL, own));
  return true;
}
let done = false;
export function sameTextOnPhones(): void { if (!done) { done = true; sameTextIn(THREE.ShaderChunk as unknown as Parts); glassInOnePass(THREE.Material.prototype); } }

/** Glass is seen through and has two sides; three draws it twice, its back and then its front, with a program and a text for each. What hides
 *  nothing behind it (it writes no depth) looks the same drawn once, both sides together, but for the order in which two panes of one mesh
 *  lie over each other. `forceSinglePass` is three's word for that; every material sets it as it is made, so it is answered here for all. */
export function glassInOnePass(of: object): void {
  type M = THREE.Material & { asksOnePass?: boolean };
  Object.defineProperty(of, 'forceSinglePass', { configurable: true, get(this: M) { return !!this.asksOnePass || (this.transparent && !this.depthWrite); }, set(this: M, v: boolean) { this.asksOnePass = v; } });
}
