// #10601: still and flowing water. The page draws it as a flat colour with three regular waves; here it is dark looking down,
// mirrors the sky the more the flatter one looks, and its waves go under a pixel one size after the other.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookPatch, registerLookFrame } from '../registry.ts';
import { lookMatches } from './subjects.ts';

export const water = {
  /** Which meshes are water (patterns as in `subjects`); none: the page's water stays. */
  of: [] as string[],
  /** How steep its waves are: 1, a light breeze. Gusts and calm places come and go within that. */
  waves: 1,
  /** How much of its own colour comes back out of the depth: 1, as the page paints it. */
  body: 0.8,
};

const uniforms = { uWaterLook: { value: new THREE.Vector4(1, 0.8, 0, 0) } };
/** Seven waves, none a multiple of another: length in metres, direction in degrees, slope. Speed follows from the length, as on deep water. */
const WAVES = [[6.1, 18, 0.030], [3.7, -34, 0.036], [2.3, 51, 0.040], [1.33, -9, 0.040], [0.71, 74, 0.040], [0.39, -58, 0.042], [0.21, 27, 0.045]] as const;
const f = (n: number) => n.toFixed(4);
const wave = ([length, degrees, slope]: readonly [number, number, number]) => {
  const k = 2 * Math.PI / length, a = degrees * Math.PI / 180, x = f(Math.cos(a)), z = f(Math.sin(a));
  // each bends round slow changes of its own size: straight crests side by side would read as a grid
  // and they come in groups, high here and nearly gone a few lengths on
  return `  { vec2 d = vec2( ${x}, ${z} ); float s = smoothstep( ${f(length * 0.5)}, ${f(length * 0.18)}, wPixel ), b = sin( dot( wp, vec2( ${f(-Math.sin(a) * k * 0.31)}, ${f(Math.cos(a) * k * 0.31)} ) ) + uTime * ${f(Math.sqrt(9.81 * k) * 0.23)} + ${f(length * 7)} );
    float h = cos( dot( wp, d ) * ${f(k)} + 1.4 * b - uTime * ${f(Math.sqrt(9.81 * k))} ) * ( 0.62 + 0.62 * sin( dot( wp, d.yx ) * ${f(k * 0.19)} + dot( wp, d ) * ${f(k * 0.11)} - 1.9 * b - uTime * ${f(Math.sqrt(9.81 * k) * 0.06)} ) ); wSlope += ( d + 0.43 * vec2( - d.y, d.x ) * cos( 1.7 * b ) ) * h * ${f(slope)} * s; wLost += ${f(slope * slope * 0.55)} * ( 1.0 - s ); }`;
};
const PAGE_CAP = /gl_FragColor\.rgb = min\(gl_FragColor\.rgb, uFlow/;

registerLookPatch({
  id: 'water', order: 120, uniforms,
  applies: (material, object, { water: v }, tier) => tier === 'full' && v.of.length > 0 && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && lookMatches(v.of, material, object),
  patch: (shader) => {
    if (!shader.fragmentShader.includes('varying vec3 vWaterWorld;') || !PAGE_CAP.test(shader.fragmentShader)) return false;
    // the page holds the glint of its flat colour down; this water has its own
    shader.fragmentShader = shader.fragmentShader.replace(PAGE_CAP, 'if ( false ) gl_FragColor.rgb = min(gl_FragColor.rgb, uFlow');
    return insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform vec4 uWaterLook;')
      && insertShaderText(shader, 'fragmentShader', '#include <lights_physical_fragment>', /* glsl */`{
  vec2 wp = vWaterWorld.xz, wSlope = vec2( 0.0 ), wAcross = max( abs( dFdx( wp ) ), abs( dFdy( wp ) ) ); float wPixel = max( wAcross.x, wAcross.y ), wLost = 0.0;
${WAVES.map(wave).join('\n')}
  // cat's paws: a breeze ruffles it here and leaves it smooth there, 10 to 40 m wide, and goes on
  vec2 wg = wp + uTime * vec2( 0.9, 0.35 ); float wGust = 0.5 + 0.28 * sin( wg.x * 0.113 + 1.7 * sin( wg.y * 0.071 ) ) + 0.22 * sin( wg.y * 0.197 - 1.3 * sin( wg.x * 0.133 + 2.0 ) );
  float wStrong = uWaterLook.x * mix( 0.45, 1.35, smoothstep( 0.15, 0.85, wGust ) ); wSlope *= wStrong; wLost *= wStrong * wStrong;
  vec3 wN = normalize( vec3( - wSlope.x, 1.0, - wSlope.y ) ), wEye = normalize( cameraPosition - vWaterWorld ); float wUp = wEye.y < 0.0 ? - 1.0 : 1.0;
  // a slope that would face away from the eye is hidden behind the wave before it
  wN = normalize( wN * wUp + wEye * max( 0.0, 0.02 - dot( wN * wUp, wEye ) ) );
  normal = normalize( ( viewMatrix * vec4( wN, 0.0 ) ).xyz );
  roughnessFactor = pow( 0.0004 + 2.0 * wLost, 0.25 ); metalnessFactor = 0.0;   // what is smaller than a pixel is roughness
  float wMirror = 0.02 + 0.98 * pow( 1.0 - clamp( dot( wN, wEye ), 0.0, 1.0 ), 5.0 );
  diffuseColor.rgb *= uWaterLook.y * ( 1.0 - wMirror ); diffuseColor.a = mix( max( diffuseColor.a, 0.88 ), 1.0, wMirror );
}`, 'before');
  },
});
registerLookFrame({ id: 'water', order: 120, frame({ record: { water: v }, changed }) { if (changed) uniforms.uWaterLook.value.set(v.waves, v.body, 0, 0); } });
