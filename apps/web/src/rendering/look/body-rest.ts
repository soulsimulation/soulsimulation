/** At night no shadow of the sun says where a floating body is. Here the body keeps some of the lamps' light from the
 *  ground below it (#10211).
 *
 *  The light volume (groups/volume.ts) tells how strong the lamps' light is at a point and where most of it comes from. A
 *  ball as large as the body hides a part of that: r² / d² of what is over the point, times how squarely it stands before the
 *  middle of the light. The dark is strongest below the body and leans a little away from the lamps. A lamp's own sharp shadow
 *  is left out: the lamps stand low and are many, and it would lie metres away from the body.
 *
 *  True as that is, nobody sees it: four percent for a head 1.2 m up, and the eye takes the head for pasted on. A strength
 *  over 1 is a stand-in: it raises small shares by so much, up to MOST, and draws the dark together under the body.
 *
 *  Reckoned in the pass of screen-shade.ts, for every point on the screen: there it can be held against the shade that
 *  is there already, and the stronger one counts. Nothing by day, nothing on phones. */
import * as THREE from 'three';

/** Bodies reckoned with at once, the nearest to the camera; and how far away the last of them may be, metres. */
export const REST_MOST = 8, REST_REACH = 25;
/** The last part of that way over which a body's share comes in, so none appears at once. */
const FADE = 0.25;
/** Raised, a body never takes more than this. */
const MOST = 0.3;
/** Metres over the ground from which a body's share gets less, and where it is gone. */
const HIGH = [1.3, 2.5] as const;
/** A body fills about half the disc of the ball round it. */
const FILLS = 0.75;
/** Between so many of its radii away a body's last half percent fades out; farther points pass it over. */
const FAR = [10, 14] as const;

/** For the pass that reckons with them. */
export const restUniforms = {
  uRestBodies: { value: 0 },
  /** Middle, and radius: less while the body's share comes in. */
  uRestAt: { value: Array.from({ length: REST_MOST }, () => new THREE.Vector4()) },
  uRestMuch: { value: 0 },
};
const nearest: THREE.Sphere[] = [], away: number[] = [];

/** Once a frame. `much`: 0 by day, or when nothing is wanted; then the ground asks for no body at all. */
export function restBodies(balls: Iterable<THREE.Sphere>, eye: THREE.Vector3 | null, much: number): void {
  nearest.length = away.length = 0; restUniforms.uRestMuch.value = much; restUniforms.uRestBodies.value = 0; if (!(much > 0) || !eye) return;
  // one more than are reckoned with: where that one stands, the share of the others has run out
  for (const ball of balls) {
    const d = eye.distanceTo(ball.center); if (!(d < REST_REACH)) continue;
    let k = away.length; while (k > 0 && away[k - 1] > d) k--;
    if (k > REST_MOST) continue; away.splice(k, 0, d); nearest.splice(k, 0, ball); if (away.length > REST_MOST + 1) away.length = nearest.length = REST_MOST + 1;
  }
  const end = Math.min(REST_REACH, away[REST_MOST] ?? REST_REACH), n = Math.min(REST_MOST, nearest.length);
  for (let i = 0; i < n; i++) { const { center, radius } = nearest[i]; restUniforms.uRestAt.value[i].set(center.x, center.y, center.z, FILLS * radius * Math.sqrt(Math.min(1, Math.max(0, (end - away[i]) / (FADE * end))))); }
  restUniforms.uRestBodies.value = n; nearest.length = 0;
}

export const REST_GLSL = /* glsl */`
uniform vec4 uRestAt[ ${REST_MOST} ];
uniform int uRestBodies;
uniform float uRestMuch;
/** The share of the lamps' light left at a point. cell: towards the lamps, and how strong they are. */
float restLeaves( vec3 at, vec3 up, vec4 cell ) {
	vec3 from = normalize( up + 0.5 * cell.xyz / max( cell.w, 1e-5 ) ); float hidden = 0.0, below = 0.0;
	for ( int i = 0; i < uRestBodies; i ++ ) {
		vec3 to = uRestAt[ i ].xyz - at; float r = max( uRestAt[ i ].w, 1e-4 ), dd = dot( to, to ); if ( dd > ${(FAR[1] ** 2).toFixed(1)} * r * r ) continue;
		float d = max( sqrt( dd ), r );
		float over = max( dot( to, from ), 0.0 ) / d, share = over * r * r / ( d * d ), cube = over * over * over;
		share *= ( 1.0 - smoothstep( ${HIGH[0].toFixed(1)}, ${HIGH[1].toFixed(1)}, dot( to, up ) ) ) * smoothstep( 1.4, 1.8, d / r ) * ( 1.0 - smoothstep( ${FAR[0].toFixed(1)}, ${FAR[1].toFixed(1)}, d / r ) ); // not on the body itself, nor far away
		hidden += share; below += share * cube * cube;
	}
	// raised only on what lies flat, and all bodies together keep no more than one could
	float raised = max( uRestMuch - 1.0, 0.0 ) * smoothstep( 0.6, 0.9, up.y );
	return 1.0 - max( min( hidden * min( 1.0, uRestMuch ), 1.0 ), ${MOST} * ( 1.0 - exp( - raised * below / ${MOST} ) ) );
}`;
