// #10601: meadows and lawns. The page draws them as one green; here they stand taller in some places and shorter in others,
// from a step to forty metres across, the low sun draws those places out, and light comes through the blades against it.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { lookMatches } from './subjects.ts';

export const grass = {
  /** Which materials or meshes are turf (patterns as in `subjects`); none: the page's stays. */
  of: [] as string[],
  /** How much the tall and the short places differ, and how many of the short ones have dried; 1: a meadow in summer. */
  patches: 1, dry: 0.6,
  /** Metres: how high the tall places stand over the short ones, for the light they catch and the shade they throw. */
  high: 0.3,
  /** Light that comes through the blades when one looks towards a low sun. */
  through: 0.8,
};

const uniforms = { uGrass: { value: new THREE.Vector4() }, uGrassSun: { value: new THREE.Vector3(0, 1, 0) } };
const PARS = /* glsl */`
uniform vec4 uGrass; uniform vec3 uGrassSun; float grassLit = 0.0, grassTall = 0.0, grassGreen = 0.0;
/** How high it stands, before the edge is drawn: slow changes of 18 and 6 metres, frayed down to a tuft. */
float grassField( vec2 p ) {
  vec2 q = p + 3.4 * vec2( edenNoise( p * 0.23 + 3.0 ), edenNoise( p * 0.23 + 19.0 ) );
  return edenNoise( q * 0.055 + 11.0 ) * 0.48 + edenNoise( q.yx * 0.17 + 5.0 ) * 0.28 + edenNoise( p * 0.83 + 27.0 ) * 0.15 + edenNoise( p.yx * 3.1 ) * 0.09;
}
float grassStands( float field ) { return smoothstep( 0.46, 0.60, field ); }`;
const COLOUR = /* glsl */`{
  vec2 gw = vEdenW.xz; float field = grassField( gw ), mown = step( 4.5, edenStyle.x ) * step( edenStyle.x, 5.5 );
  grassGreen = smoothstep( 0.0, 0.05, diffuseColor.g - max( diffuseColor.r, diffuseColor.b ) ) * smoothstep( 0.72, 0.90, normalize( vEdenN ).y ) * ( 1.0 - 0.75 * mown );
  grassTall = grassStands( field ); float parched = uGrass.y * ( 1.0 - grassTall ) * smoothstep( 0.44, 0.66, edenNoise( gw * 0.075 + 53.0 ) * 0.62 + edenNoise( gw * 0.41 + 7.0 ) * 0.24 + edenNoise( gw * 2.3 ) * 0.14 );
  vec3 kind = mix( mix( vec3( 1.14, 1.10, 0.94 ), vec3( 1.85, 1.40, 0.86 ), parched ), vec3( 0.56, 0.72, 0.58 ), grassTall );
  kind *= 1.0 + ( 0.25 + 0.75 * grassTall ) * ( ( edenNoise( gw * 2.1 + 41.0 ) - 0.5 ) * 0.55 + ( edenNoise( gw * 7.3 + 13.0 ) - 0.5 ) * 0.50 ); // tufts, dark between them
  diffuseColor.rgb *= mix( vec3( 1.0 ), kind, uGrass.x * grassGreen );
  // taller towards the sun: this place lies in its shade; taller here than there: its side is lit
  vec2 towards = uGrassSun.xz; float flat_ = max( length( towards ), 1e-3 ), reach = clamp( uGrass.z * flat_ / max( uGrassSun.y, 0.05 ), 0.12, 1.6 );
  grassLit = ( grassTall - grassStands( grassField( gw + towards / flat_ * reach ) ) ) * grassGreen * smoothstep( 0.02, 0.10, uGrassSun.y ) * smoothstep( 0.30, 0.10, max( fwidth( gw.x ), fwidth( gw.y ) ) );
}`;
const LIGHT = /* glsl */`{
  reflectedLight.directDiffuse *= 1.0 + ( grassLit > 0.0 ? 0.45 : 0.75 ) * grassLit;
  vec2 look_ = normalize( vEdenW.xz - cameraPosition.xz + 1e-4 ), sun_ = uGrassSun.xz / max( length( uGrassSun.xz ), 1e-3 );
  float into = smoothstep( 0.0, 1.0, dot( look_, sun_ ) ) * smoothstep( 0.75, 0.15, uGrassSun.y ) * grassGreen;
  reflectedLight.directDiffuse *= 1.0 + uGrass.w * into * ( 0.45 + 0.55 * grassTall ) * vec3( 0.85, 1.0, 0.20 );
}`;

registerLookPatch({
  id: 'grass', order: 110, uniforms,
  applies: (material, object, { grass: v }, tier) => tier === 'full' && v.of.length > 0 && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && lookMatches(v.of, material, object),
  patch: (shader) => shader.fragmentShader.includes('float edenNoise(vec2 p)') && shader.fragmentShader.includes('uniform float edenTime;')
    && insertShaderText(shader, 'fragmentShader', 'void main() {', PARS, 'before')
    && insertShaderText(shader, 'fragmentShader', '#include <roughnessmap_fragment>', COLOUR, 'before')
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', LIGHT),
});
registerLookFrame({
  id: 'grass', order: 110,
  frame({ record: { grass: v }, changed, light }) {
    if (!v.of.length) return;
    if (changed) uniforms.uGrass.value.set(v.patches, v.dry, v.high, v.through);
    uniforms.uGrassSun.value.copy(light.sun.position).sub(light.sun.target.position).normalize();
  },
});
