// What stands high in the look's sky (#9942): a course from the horizon up, deeper and browner overhead, combed streaks of ice
// along a high wind and flat veils of dust low over the land. Drawn in the page's sky dome alone: the two colours that the
// light and the mirrors read stay as they are, so nothing on the ground changes.
import * as THREE from 'three';
import { luma } from './air.ts';
import { smooth } from './weather-now.ts';

export const highUniforms = {
  /** x: the course; y: the ice; z: how far it has drifted along the wind; w: the dust veils. */
  uAirHigh: { value: new THREE.Vector4() },
  /** The high wind's direction, x and z; z of it: the evening's warmth away from the sun. */
  uAirHighWind: { value: new THREE.Vector3(1, 0, 0) },
  /** The ice's colour away from the sun, and what comes on top toward it. */
  uAirHighLit: { value: new THREE.Vector3() },
  uAirHighSide: { value: new THREE.Vector3() },
};
/** So far along the wind every reading of the noise and every wave below has made whole turns: the drift may start over there. */
export const HIGH_TURN = 200;
export const HIGH_PARS = /* glsl */`
uniform vec4 uAirHigh; uniform vec3 uAirHighWind, uAirHighLit, uAirHighSide;
// overhead one looks through less dust: darker, and at least as tan as low down; round the sun it stays light, and a low sun's blue has a warm sky opposite
vec3 airCourse( vec3 col, vec3 d, float off ) {
  col *= 1.0 + vec3( - 0.595, - 0.723, - 0.875 ) * uAirHigh.x * smoothstep( - 0.03, 0.74, d.y ) * ( 1.0 - 0.8 * exp( - off * off * 1.5 ) );
  return col * ( 1.0 + vec3( 0.045, - 0.02, - 0.13 ) * uAirHighWind.z * smoothstep( 0.45, 1.15, off ) );
}
// a veil: soft above, firmer below, with a thin shade under it
vec3 airVeil( float y, float around, float turns, float height, float row ) {
  float e = y - height - 0.06 * ( textureLod( uNoise, vec2( around * turns, row ), 1.0 ).r - 0.5 ), under = e + 0.028;
  float there = smoothstep( 0.40, 0.75, textureLod( uNoise, vec2( around * turns * 2.0 + 0.3, row + 0.2 ), 1.0 ).g );
  return there * ( exp( - e * e / ( e > 0.0 ? 0.0012 : 0.00022 ) ) * vec3( 0.10, 0.09, 0.07 ) - exp( - under * under / 0.0003 ) * vec3( 0.05, 0.055, 0.06 ) );
}
vec3 airHigh( vec3 col, vec3 d, float off ) {
  if ( uAirHigh.y > 0.0 && d.y > 0.05 ) {
    vec2 p = d.xz / ( d.y + 0.17 ); float a = dot( p, uAirHighWind.xy ) - uAirHigh.z, b = dot( p, vec2( - uAirHighWind.y, uAirHighWind.x ) );
    float turn = a * 6.2831853 / ${HIGH_TURN.toFixed(1)}, bend = 0.5 + 0.22 * sin( turn * 16.0 + b * 0.75 ) + 0.16 * sin( turn * 7.0 - b * 1.35 + 2.1 ) + 0.07 * sin( turn * 41.0 + b * 2.3 + 4.0 );
    float v = b * 4.6 + 1.2 * sin( b * 1.1 + 0.6 ) + bend * 6.2, i = floor( v ), t = v - i; // rows of uneven width; t: across one
    // firmer on one side, thinning out toward the other, and half as much high up, where it is too near to look fine; whole groups are missing, or the sky would look combed from edge to edge
    float there = 1.15 * smoothstep( 0.0, 0.34, t ) * pow( 1.0 - t, 1.2 ) * smoothstep( 0.05, 0.32, d.y ) * ( 1.0 - 0.5 * smoothstep( 0.40, 0.62, d.y ) ) * smoothstep( 0.40, 0.62, textureLod( uNoise, vec2( a * 0.015 + 0.45, b * 0.21 + 0.45 ), 1.0 ).r );
    if ( there > 0.002 ) there *= smoothstep( 0.48, 0.82, 0.55 * textureLod( uNoise, vec2( a * 0.085 + i * 0.37, i * 0.217 + 0.13 ), 1.0 ).a + 0.45 * textureLod( uNoise, vec2( a * 0.03 + 0.4, b * 0.05 + 0.2 ), 1.0 ).b );
    if ( there > 0.002 ) { // threads that part slowly from the row they lie in
      float slant = b + a * 0.06 + bend * 1.25, blur = log2( max( 1.0, 0.10 / ( ( d.y + 0.17 ) * ( d.y + 0.17 ) ) ) );
      float comb = 0.55 * textureLod( uNoise, vec2( a * 0.05, slant * 2.0 ), blur + 0.6 ).r + 0.45 * textureLod( uNoise, vec2( a * 0.09 + 0.3, slant * 6.5 + 0.5 ), blur + 1.6 ).g;
      col = mix( col, uAirHighLit + uAirHighSide * exp( - off * off * 2.2 ), uAirHigh.y * there * ( 1.0 - ( 1.0 - smoothstep( 0.34, 0.66, comb ) ) * smoothstep( - 0.25, 0.30, t ) ) );
    }
  }
  if ( uAirHigh.w > 0.0 && d.y > 0.0 && d.y < 0.30 ) {
    float around = atan( d.z, d.x ) * 0.15915494; // whole turns of the noise go round, so there is no seam
    col *= 1.0 + uAirHigh.w * ( 1.0 - exp( - off * off * 9.0 ) ) * ( airVeil( d.y, around, 2.0, 0.080, 0.3 ) + airVeil( d.y, around, 3.0, 0.135, 0.7 ) );
  }
  return col;
}
`;

const ICE = 0.54, DRIFT = 0.35, white = new THREE.Vector3(), warm = new THREE.Vector3(), cool = new THREE.Vector3();
/** Sets them for a moment. `amount`: how much of all this, 0 to 1; `height`: of the sun, degrees; `wind`: the high one, degrees from +x towards +z. */
export function setHigh(amount: number, height: number, low: number, hours: number, wind: number, horizon: THREE.Color, near: THREE.Color): void {
  const { uAirHigh, uAirHighWind, uAirHighLit, uAirHighSide } = highUniforms, to = wind * THREE.MathUtils.DEG2RAD;
  // the ice drifts across a view in hours; at night there is so little of it that the stars stay
  uAirHigh.value.set(amount * smooth(-9, 6, height) * (1 - 0.35 * low), amount * ICE * (0.05 + 0.95 * smooth(-13, -5, height)), (hours * DRIFT) % HIGH_TURN, amount * smooth(-6, 8, height));
  uAirHighWind.value.set(Math.cos(to), Math.sin(to), amount * low * smooth(-2, 8, height));
  if (amount <= 0) return;
  // ice is the first to take the evening's colour and the last to lose it: up there the sun sets later
  const l = luma(horizon), up = smooth(-13, 3, height), late = up * (1 - smooth(-3, 9, height)), glow = (1 - smooth(5, 17, height)) * smooth(-13, -6, height);
  white.set(1, 0.97, 0.915).multiplyScalar(l * 1.45 + 0.02); warm.set(1, 0.56, 0.38).multiplyScalar(0.2 * up + 0.36 * late + l * 1.55 + 0.02);
  cool.set(near.r, near.g, near.b).multiplyScalar(0.3 * up + 0.4 * late + l * 0.7 + 0.02);
  uAirHighLit.value.copy(white).lerp(warm, glow); uAirHighSide.value.copy(white).multiplyScalar(0.35 * (1 - glow)).addScaledVector(cool, glow).addScaledVector(warm, -glow);
}
