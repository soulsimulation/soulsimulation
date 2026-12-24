// How dust sends sunlight back (#9942). An even matt surface under a sun ten degrees high gets a sixth of the light and is a
// sixth as bright. Regolith is not: its grains throw light back at grazing angles, and most toward the sun, so a plain
// darkens little until shortly before sunset. After McEwen (1991): a share L of the light goes by the angles alone, the rest is matt.
// Worked out from the smooth ground, so the relief on it and its shadows stay as they are drawn.
import * as THREE from 'three';
import { smooth } from '../sky/weather-now.ts';

/** L over the angle between sun and eye in degrees, his curve for a dusty ground; not less than 0. */
const CURVE = [1, -0.019, 2.42e-4, -1.46e-6] as const;
/** How far above matt it goes at most, how flat a look or a sun still counts: without it the far plain would glow at the horizon. */
const MOST = 1.5, FLAT = 0.15, SUN = 0.05;
/** From these heights of the sun (their sines) on it fades out, to nothing well below noon. */
const FULL = 0.35, NONE = 0.8;
/** How much of it there is under a sun of this height, the sine of it. */
export const dustyAt = (amount: number, up: number) => up <= 0 ? 0 : amount * (1 - smooth(FULL, NONE, up));
const n = (x: number) => { const t = x.toString(); return /[.e]/.test(t) ? t : `${t}.0`; };
/** The factor on the sun's light. `sunUp`, `eyeUp`: cosines from the smooth ground's normal; `between`: of the angle from sun to eye. */
export const DUSTY = /* glsl */`
float groundDustyBy( float sunUp, float eyeUp, float between, float amount ) {
  float a = degrees( acos( clamp( between, -1.0, 1.0 ) ) ), l = clamp( ${n(CURVE[0])} + a * ( ${n(CURVE[1])} + a * ( ${n(CURVE[2])} + a * ${n(CURVE[3])} ) ), 0.0, 1.0 );
  float more = max( 0.0, l * ( 2.0 / ( max( sunUp, ${n(SUN)} ) + sqrt( eyeUp * eyeUp + ${n(FLAT * FLAT)} ) ) - 1.0 ) );
  return 1.0 + amount * ${n(MOST)} * ( 1.0 - exp( - more / ${n(MOST)} ) );
}`;
/** The same number here, for tests. */
export function dustyBy(sunUp: number, eyeUp: number, between: number, amount: number): number {
  const a = Math.acos(Math.max(-1, Math.min(1, between))) * 180 / Math.PI, l = Math.max(0, Math.min(1, CURVE[0] + a * (CURVE[1] + a * (CURVE[2] + a * CURVE[3]))));
  const more = Math.max(0, l * (2 / (Math.max(sunUp, SUN) + Math.sqrt(eyeUp * eyeUp + FLAT * FLAT)) - 1));
  return 1 + amount * MOST * (1 - Math.exp(-more / MOST));
}
/** three's own way of asking a light from afar for its colour, whose place the ground takes. */
const ASKED = ['light.color = directionalLight.color;', 'light.direction = directionalLight.direction;', 'light.visible = true;'];
export const dustyFits = () => { const c = THREE.ShaderChunk.lights_pars_begin, at = c.indexOf('void getDirectionalLightInfo('), body = c.slice(at, c.indexOf('}', at)); return at >= 0 && ASKED.every((t) => body.includes(t)) && body.split(';').length === ASKED.length + 1; };
/** Before the lights: the sun, and it alone, comes with the factor, so that light through a pane, which is worked out from it, has the
 *  same; the soft fill light and the lamps have none. */
export const DUSTY_ON = /* glsl */`
#define getDirectionalLightInfo( from, light ) light.color = from.color * ( dot( from.direction, groundToSun ) > 0.9999 ? groundDusty : 1.0 ); light.direction = from.direction; light.visible = true
`;
/** What it needs, from a smooth normal and a place in the world. */
export const dustySun = (normal: string, place: string) => `if ( uGroundDusty > 0.0 ) { vec3 dustyEye = normalize( cameraPosition - ${place} ); groundToSun = normalize( ( viewMatrix * vec4( uGroundSun, 0.0 ) ).xyz ); groundDusty = groundDustyBy( dot( ${normal}, uGroundSun ), dot( ${normal}, dustyEye ), dot( dustyEye, uGroundSun ), uGroundDusty ); }`;
export const DUSTY_OFF = '#undef getDirectionalLightInfo\n';
