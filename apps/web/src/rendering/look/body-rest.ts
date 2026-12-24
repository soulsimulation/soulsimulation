/** At night no shadow of the sun says where a floating body is. Here the body keeps some of the lamps' light from the
 *  ground below it (#10211).
 *
 *  The light volume (groups/volume.ts) tells the ground how strong the lamps' light is at a point and where most of it
 *  comes from. A ball as large as the body hides a part of that: r² / d² of what is over the point, times how squarely it
 *  stands before the middle of the light. So the dark is strongest below the body, soft, weaker the higher it floats, and
 *  leans away from the lamps. It is a share of the lamps' light only, reckoned where the ground reads that light anyway:
 *  no pass, no texture, nothing by day, nothing on phones. A lamp's own sharp shadow is left out: the lamps stand low and
 *  are many, and it would lie metres away from the body.
 *
 *  True as that is, nobody sees it: four percent for a head 1.2 m up, and the eye takes the head for pasted on. A strength
 *  over 1 is a stand-in: it raises small shares by so much, up to MOST, and draws the dark together under the body. */
import * as THREE from 'three';
import { insertShaderText } from './material-hooks.ts';
import { lookPatches, type LookPatch } from './registry.ts';

/** Bodies reckoned with at once, the nearest to the camera; and how far away the last of them may be, metres. */
export const REST_MOST = 8, REST_REACH = 25;
/** The last part of that way over which a body's share comes in, so none appears at once. */
const FADE = 0.25;
/** Raised, a body never takes more than this. */
const MOST = 0.55;
/** A body fills about half the disc of the ball round it. */
const FILLS = 0.75;

const uniforms = {
  uRestBodies: { value: 0 },
  /** Middle, and radius: less while the body's share comes in. */
  uRestAt: { value: Array.from({ length: REST_MOST }, () => new THREE.Vector4()) },
  uRestMuch: { value: 0 },
};
const nearest: THREE.Sphere[] = [], away: number[] = [];

/** Once a frame. `much`: 0 by day, or when nothing is wanted; then the ground asks for no body at all. */
export function restBodies(balls: Iterable<THREE.Sphere>, eye: THREE.Vector3 | null, much: number): void {
  nearest.length = away.length = 0; uniforms.uRestMuch.value = much; uniforms.uRestBodies.value = 0; if (!(much > 0) || !eye) return;
  // one more than are reckoned with: where that one stands, the share of the others has run out
  for (const ball of balls) {
    const d = eye.distanceTo(ball.center); if (!(d < REST_REACH)) continue;
    let k = away.length; while (k > 0 && away[k - 1] > d) k--;
    if (k > REST_MOST) continue; away.splice(k, 0, d); nearest.splice(k, 0, ball); if (away.length > REST_MOST + 1) away.length = nearest.length = REST_MOST + 1;
  }
  const end = Math.min(REST_REACH, away[REST_MOST] ?? REST_REACH), n = Math.min(REST_MOST, nearest.length);
  for (let i = 0; i < n; i++) { const { center, radius } = nearest[i]; uniforms.uRestAt.value[i].set(center.x, center.y, center.z, FILLS * radius * Math.sqrt(Math.min(1, Math.max(0, (end - away[i]) / (FADE * end))))); }
  uniforms.uRestBodies.value = n; nearest.length = 0;
}

export const REST_GLSL = /* glsl */`
uniform vec4 uRestAt[ ${REST_MOST} ];
uniform int uRestBodies;
uniform float uRestMuch;
/** The share of the lamps' light left at a point of the ground. cell: towards the lamps, and how strong they are. */
float restLeaves( vec3 at, vec3 up, vec4 cell ) {
	if ( uRestBodies == 0 ) return 1.0;
	vec3 from = normalize( up + 0.5 * cell.xyz / max( cell.w, 1e-5 ) ); float left = 1.0;
	for ( int i = 0; i < uRestBodies; i ++ ) {
		vec3 to = uRestAt[ i ].xyz - at; float r = uRestAt[ i ].w, d = max( length( to ), r + 1e-4 );
		float over = max( dot( to, from ), 0.0 ) / d, share = over * r * r / ( d * d ), cube = over * over * over;
		left *= 1.0 - max( min( 1.0, uRestMuch ) * share, ${MOST} * ( 1.0 - exp( - uRestMuch * share * cube * cube / ${MOST} ) ) );
	}
	return left;
}`;
/** What comes straight from the lamps, as groups/volume.ts reckons it; what else it adds stays as it is. */
const LAMPS = 'max( 0.0, 0.25 * volumeCell.w + 0.5 * dot( volumeCell.xyz, volumeN ) )';
export const bodyRest: LookPatch = {
  id: 'body-rest', order: 151, uniforms, // after the volume, whose line it changes
  applies: (material, object, record, tier) => tier === 'full' && record.light.underBodies > 0 && record.subjects.bodies.length > 0 && !!record.subjects.box && record.volume.strength > 0
    && lookPatches().some((p) => p.id === 'ground' && p.applies(material, object, record, tier)),
  patch: (shader) => {
    if (!shader.fragmentShader.includes('uniform sampler3D uVolume;')) return true; // the volume was left out, and said so
    if (!shader.fragmentShader.includes(LAMPS)) return false;
    shader.fragmentShader = shader.fragmentShader.replace(LAMPS, () => `${LAMPS} * restLeaves( vEdenNightWorld, volumeN, volumeCell )`);
    return insertShaderText(shader, 'fragmentShader', '#include <common>', REST_GLSL);
  },
};
