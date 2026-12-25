// What stands high in the look's sky (#9942): a course from the horizon up, deeper and browner overhead; and, by a value of its
// own, a few bands of thin ice with flat veils of dust low over the land. Drawn in the page's sky dome alone: the two colours that
// the light and the mirrors read stay as they are, so nothing on the ground changes.
import * as THREE from 'three';
import { luma } from './air.ts';
import { smooth } from './weather-now.ts';

export const highUniforms = {
  /** x: the course; y: the ice; z: the dust veils. */
  uAirHigh: { value: new THREE.Vector3() },
  /** x: how far the ice has gone round, in turns; z: the evening's warmth away from the sun. */
  uAirHighTurn: { value: new THREE.Vector3() },
  /** After sunset. Where on the horizon the sun went down, x and z; z of it: how much of the glow there is. */
  uAirAfter: { value: new THREE.Vector3(1, 0, 0) },
  /** The bands and the veils, drawn once (bands.ts). */
  uAirBands: { value: null as THREE.Texture | null }, uAirVeils: { value: null as THREE.Texture | null },
  /** The ice's colour away from the sun, and what comes on top toward it. */
  uAirHighLit: { value: new THREE.Vector3() },
  uAirHighSide: { value: new THREE.Vector3() },
};
/** The bands of ice: degrees round from +x towards +z at midnight, height, tilt, half length and half width; and how dense. Placed one by one
 *  and each along a great circle, so that it is straight in every picture and two or three are in one: parallel rows run together behind
 *  the dome like rays, and rows of one height round the sky smile. */
export const BANDS: readonly (readonly [number, number, number, number, number, number])[] = [
  [152.5, 27, 9, 40, 3.6, 0.8], [202.5, 21, -5, 36, 2.6, 0.6], [242.5, 38, 12, 40, 4.6, 0.7], [280.5, 18, 5, 34, 2.6, 0.7], [314.5, 31, -9, 40, 4, 0.75],
  [358.5, 23, 4, 36, 3, 0.7], [34.5, 37, 11, 40, 4.4, 0.7], [67.5, 20, -6, 36, 2.4, 0.65], [110.5, 31, 5, 38, 3.4, 0.75]];
const f = (x: number) => x.toFixed(4), v3 = (v: THREE.Vector3) => `vec3( ${f(v.x)}, ${f(v.y)}, ${f(v.z)} )`;
function band([round, height, tilt, long, wide, dense]: (typeof BANDS)[number], k: number): string {
  const r = THREE.MathUtils.DEG2RAD, a = round * r, h = height * r, c = new THREE.Vector3(Math.cos(h) * Math.cos(a), Math.sin(h), Math.cos(h) * Math.sin(a));
  const e = new THREE.Vector3(-Math.sin(a), 0, Math.cos(a)), n = c.clone().cross(e); if (n.y < 0) n.negate();
  const co = Math.cos(tilt * r), si = Math.sin(tilt * r), along = e.clone().multiplyScalar(co).addScaledVector(n, si), across = n.clone().multiplyScalar(co).addScaledVector(e, -si);
  return `    clear *= airBand( q, ${v3(c)}, ${v3(along)}, ${v3(across)}, vec2( ${f(long * r)}, ${f(wide * r)} ), ${f(dense)}, ${k.toFixed(1)} );`;
}
/** The glow after sunset, for the sky and for the air before the far land. */
export const AFTERGLOW = /* glsl */`
uniform vec3 uAirAfter;
// long after sunset the dust high up is still lit: wide and bluish over the place where the sun went down, dusty rose on the other side
vec3 airAfterglow( vec3 d ) {
  float to = dot( d.xz, uAirAfter.xy ) / max( length( d.xz ), 0.001 ), y = max( d.y, 0.0 ), near = exp( ( to - 1.0 ) * 1.25 ), e = ( y - 0.10 ) / 0.28;
  return uAirAfter.z * ( vec3( 0.048, 0.108, 0.168 ) * near * exp( - y / ( 0.16 + 0.16 * near ) ) + vec3( 0.084, 0.036, 0.021 ) * pow( max( 0.0, 0.5 - 0.5 * to ), 1.3 ) * exp( - e * e ) );
}
`;
/** How high up the pictures reach, as a direction's y: no ice and no dust lies higher. */
export const BANDS_TOP = 0.88, VEILS_TOP = 0.30;
/** What is drawn into them once. */
export const BANDS_DRAW = /* glsl */`
// a veil: soft above, firmer below, with a thin shade under it. x: its light, y: its shade
vec2 airVeil( float y, float around, float turns, float height, float row ) {
  if ( abs( y - height ) > 0.13 ) return vec2( 0.0 );
  float e = y - height - 0.06 * ( textureLod( uNoise, vec2( around * turns, row ), 1.0 ).r - 0.5 ), under = e + 0.028; if ( e > 0.10 || e < - 0.08 ) return vec2( 0.0 );
  float there = smoothstep( 0.40, 0.75, textureLod( uNoise, vec2( around * turns * 2.0 + 0.3, row + 0.2 ), 1.0 ).g );
  return there * vec2( exp( - e * e / ( e > 0.0 ? 0.0012 : 0.00022 ) ), exp( - under * under / 0.0003 ) );
}
// what one band of ice lets through: firmer below, frayed above, wider toward one end, of threads and with ragged ends
float airBand( vec3 q, vec3 c, vec3 along, vec3 across, vec2 size, float dense, float k ) {
  float to = dot( q, c ); if ( to < 0.69 ) return 1.0;
  float x = dot( q, along ) / to, u = x / size.x; if ( abs( u ) > 1.25 ) return 1.0;
  float t = dot( q, across ) / to + size.y * 0.30 * sin( x * 2.3 + k * 2.0 ); t *= 1.0 + 0.45 * u; float y = t / size.y;
  if ( y < - 1.65 || y > 2.95 ) return 1.0;
  float soft = textureLod( uNoise, vec2( x * 0.45 + k * 0.31, t * 2.2 + k * 0.17 ), 1.5 ).g, row = t + x * 0.03;
  // most of what is near a band lies beside it: where less ice is left than a step of the screen's colours, nothing more is read
  y += 1.1 * ( soft - 0.5 ); float past = 1.0 - smoothstep( - 0.3, 2.4, y ), most = dense * smoothstep( - 1.1, - 0.1, y ) * past * sqrt( past ) * ( 0.3 + 0.7 * smoothstep( 0.3, 0.7, soft ) );
  if ( most < 0.004 ) return 1.0;
  float thin = textureLod( uNoise, vec2( x * 0.5 + k * 0.57, row * 9.0 + k * 0.41 ), 1.0 ).r; most *= pow( 1.0 - smoothstep( 0.05, 1.0, abs( u ) + 0.5 * ( thin - 0.5 ) ), 1.3 );
  if ( most < 0.004 ) return 1.0;
  float ice = most * ( 0.22 + 0.78 * smoothstep( 0.30, 0.70, 0.48 * thin + 0.52 * textureLod( uNoise, vec2( x * 1.7 + k * 0.23, row * 32.0 ), 1.1 ).g ) );
  return 1.0 - ice * ( 1.0 - 0.45 * ice ); // its core stays thin enough to show the threads
}
float bandsClear( vec3 q ) {
  float clear = 1.0;
${BANDS.map(band).join('\n')}
  return clear;
}
// half of what there is, or two of them would not go into one byte; whole turns of the noise go round, so there is no seam
vec2 bandVeils( float y, float around ) { return 0.5 * ( airVeil( y, around, 2.0, 0.080, 0.3 ) + airVeil( y, around, 3.0, 0.135, 0.7 ) ); }
`;
export const HIGH_PARS = /* glsl */`
uniform vec3 uAirHigh, uAirHighTurn, uAirHighLit, uAirHighSide; uniform sampler2D uAirBands, uAirVeils;
// overhead one looks through less dust: darker, and at least as tan as low down; round the sun it stays light, and a low sun's blue has a warm sky opposite
vec3 airCourse( vec3 col, vec3 d, float off ) {
  col *= 1.0 + vec3( - 0.595, - 0.723, - 0.875 ) * uAirHigh.x * smoothstep( - 0.03, 0.74, d.y ) * ( 1.0 - 0.8 * exp( - off * off * 1.5 ) );
  return col * ( 1.0 + vec3( 0.045, - 0.02, - 0.13 ) * uAirHighTurn.z * smoothstep( 0.45, 1.15, off ) );
}
vec3 airAfter( vec3 col, vec3 d ) {
  col += airAfterglow( d );
  // so dark and so even a sky shows the steps of the screen's colours as bands: about one step of noise hides them
  float n = fract( 52.9829189 * fract( dot( gl_FragCoord.xy, vec2( 0.06711056, 0.00583715 ) ) ) ) - 0.5;
  return col * ( 1.0 + n * 0.011 / sqrt( max( col.g, 0.004 ) ) );
}
vec3 airHigh( vec3 col, vec3 d, float off ) {
  if ( d.y <= 0.0 || d.y >= ${BANDS_TOP.toFixed(2)} ) return col;
  float around = atan( d.z, d.x ) * 0.15915494;
  if ( uAirHigh.y > 0.0 ) {
    float ice = textureLod( uAirBands, vec2( around - uAirHighTurn.x, d.y / ${BANDS_TOP.toFixed(2)} ), 0.0 ).r;
    col = mix( col, uAirHighLit + uAirHighSide * exp( - off * off * 2.2 ), uAirHigh.y * ice * smoothstep( 0.05, 0.20, d.y ) );
  }
  if ( uAirHigh.z > 0.0 && d.y < ${VEILS_TOP.toFixed(2)} ) {
    vec2 veil = textureLod( uAirVeils, vec2( around, d.y / ${VEILS_TOP.toFixed(2)} ), 0.0 ).rg * 2.0;
    col *= 1.0 + uAirHigh.z * ( 1.0 - exp( - off * off * 9.0 ) ) * ( veil.x * vec3( 0.10, 0.09, 0.07 ) - veil.y * vec3( 0.05, 0.055, 0.06 ) );
  }
  return col;
}
`;

const ICE = 0.54, white = new THREE.Vector3(), warm = new THREE.Vector3(), cool = new THREE.Vector3();
/** How much of the glow after sunset there is at this height of the sun, degrees: it comes as the last daylight goes and stays for more than an hour. */
export const afterAt = (sun: number) => (1 - smooth(-9, 3, sun)) * smooth(-23, -9, sun);
/** Sets it for a moment; `sun`: towards it. */
export function setAfter(amount: number, sun: { x: number; y: number; z: number }): void {
  const flat = Math.hypot(sun.x, sun.z) || 1; highUniforms.uAirAfter.value.set(sun.x / flat, sun.z / flat, amount * afterAt(Math.asin(Math.max(-1, Math.min(1, sun.y))) * THREE.MathUtils.RAD2DEG));
}
/** Sets them for a moment. `deep`: how much of the course, 0 to 1; `amount`: of the ice and the veils; `height`: of the sun, degrees. */
export function setHigh(deep: number, amount: number, height: number, low: number, hours: number, horizon: THREE.Color, near: THREE.Color): void {
  // the ice goes round once a day, some four hours across a picture; at night there is so little of it that the stars stay
  const { uAirHigh, uAirHighTurn, uAirHighLit, uAirHighSide } = highUniforms, turn = (hours / 24) % 1;
  uAirHigh.value.set(deep * smooth(-9, 6, height) * (1 - 0.35 * low), amount * ICE * (0.05 + 0.95 * smooth(-13, -5, height)), amount * smooth(-6, 8, height));
  uAirHighTurn.value.set(turn, 0, deep * low * smooth(-2, 8, height));
  if (amount <= 0) return;
  // ice is the first to take the evening's colour and the last to lose it: up there the sun sets later
  const l = luma(horizon), up = smooth(-13, 3, height), late = up * (1 - smooth(-3, 9, height)), glow = (1 - smooth(5, 17, height)) * smooth(-13, -6, height);
  white.set(1, 0.97, 0.915).multiplyScalar(l * 1.45 + 0.02); warm.set(1, 0.56, 0.38).multiplyScalar(0.2 * up + 0.36 * late + l * 1.55 + 0.02);
  cool.set(near.r, near.g, near.b).multiplyScalar(0.3 * up + 0.4 * late + l * 0.7 + 0.02);
  uAirHighLit.value.copy(white).lerp(warm, glow); uAirHighSide.value.copy(white).multiplyScalar(0.35 * (1 - glow)).addScaledVector(cool, glow).addScaledVector(warm, -glow);
}
