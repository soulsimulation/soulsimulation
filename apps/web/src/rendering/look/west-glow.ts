// The light the setting sun loses to the dust comes back from the sky around the sunset (#10582): a wide strip along the
// horizon there. What faces it keeps a soft glow, what is turned away or stands behind a wall does not. The sky's own map
// (groups/environment.ts) can't say that: its light reaches every place alike, through closed walls too. But the sun stands
// in the middle of that strip, and its shadow of all still things is there anyway (still-sun.ts). So a surface asks that
// map not at its own place but at four around it, metres apart, to the sides and above, other ones for every pixel: how much of
// the strip it sees. A wall takes all of it, and an edge is metres wide. No new texture and no new pass; nothing is asked
// while there is no glow.
import * as THREE from 'three';
import { insertShaderText } from './material-hooks.ts';
import { isPane } from './glass-film.ts';
import { paneSunUniforms } from './pane-sun.ts';
import type { LookPatch } from './registry.ts';

/** How high the middle of the strip stands, as a sine. */
const HIGH = 0.139;
/** How much of the strip's light a surface gets that looks this much its way (the cosine): a little round the corner, too, as the
 *  strip is wide. Low as it stands, level ground gets a ninth of what a wall does that faces it. */
const ROUND = 0.3;
export const westShare = (cosine: number) => Math.max(0, (cosine + ROUND) / (1 + ROUND)) ** 2;
/** Metres to either side, and the least and most upwards: never below, where the strip ends. */
const ASIDE = 3, ABOVE = [0.3, 3.4] as const, READS = 4;
const uniforms = {
  /** The light on a surface that faces the strip. */
  uWestGlow: { value: new THREE.Color(0, 0, 0) },
  uWestDir: { value: new THREE.Vector3(0, 1, 0) },
  /** A metre to the side and a metre up, in the shadow's map. */
  uWestSide: { value: new THREE.Vector3() }, uWestUp: { value: new THREE.Vector3() },
  // inside the panes it has gone through one, as the sun's own last light has (pane-sun.ts)
  uWestPane: paneSunUniforms.uPaneSunMean, uWestPaneMin: paneSunUniforms.uPaneSunMin, uWestPaneMax: paneSunUniforms.uPaneSunMax,
};
/** Is there a map to ask, now? A page opened after sunset has none: then that light comes from all of the sky. */
export const westKnown = (baked: THREE.DirectionalLight | null | undefined): boolean => (baked?.userData.stillShadow as { ready: boolean } | undefined)?.ready === true;
const side = new THREE.Vector3(), up = new THREE.Vector3();
/** While there is a glow to give the map is kept, though the sun itself is at nothing by then: a page opened after sunset draws its own. */
export function wantWestGlow(sun: THREE.DirectionalLight | undefined, on: boolean) { if (!sun) return; if (on) sun.userData.shadowWanted = true; else delete sun.userData.shadowWanted; }
/** `ground`: the light the strip owes level ground that sees all of it, times the sun's colour. */
export function setWestGlow(ground: number, lights?: { sun: THREE.DirectionalLight; baked: THREE.DirectionalLight | null }) {
  if (!(ground > 0) || !lights?.baked) { uniforms.uWestGlow.value.setRGB(0, 0, 0); return; }
  const { sun, baked } = lights;
  const dir = uniforms.uWestDir.value.copy(sun.position).sub(sun.target.position).setY(0).normalize(), m = baked.shadow.matrix.elements;
  const across = (v: THREE.Vector3, to: THREE.Vector3) => to.set(m[0] * v.x + m[4] * v.y + m[8] * v.z, m[1] * v.x + m[5] * v.y + m[9] * v.z, m[2] * v.x + m[6] * v.y + m[10] * v.z);
  across(side.set(-dir.z, 0, dir.x), uniforms.uWestSide.value); across(up.set(0, 1, 0), uniforms.uWestUp.value);
  dir.multiplyScalar(Math.sqrt(1 - HIGH * HIGH)).setY(HIGH);
  uniforms.uWestGlow.value.copy(sun.color).multiplyScalar(ground / westShare(HIGH));
}
export const westGlowUniforms = uniforms;
const GLSL = /* glsl */`
uniform vec3 uWestGlow, uWestDir, uWestSide, uWestUp, uWestPane, uWestPaneMin, uWestPaneMax;
#if defined( USE_SHADOWMAP ) && defined( SHADOWMAP_TYPE_PCF ) && NUM_DIR_LIGHT_SHADOWS == 2 && ! defined( USE_REVERSED_DEPTH_BUFFER )
float westSees( float aside, float above ) {
	vec3 at = vDirectionalShadowCoord[ 1 ].xyz + uWestSide * aside + uWestUp * above; at.z += directionalLightShadows[ 1 ].shadowBias;
	return any( lessThan( at.xy, vec2( 0.0 ) ) ) || any( greaterThan( at, vec3( 1.0 ) ) ) ? 1.0 : texture( directionalShadowMap[ 1 ], at );
}
vec3 westGlowOn( vec3 n, vec3 world ) {
	float faces = max( 0.0, ( dot( n, ( viewMatrix * vec4( uWestDir, 0.0 ) ).xyz ) + ${ROUND.toFixed(1)} ) / ${(1 + ROUND).toFixed(1)} ); if ( faces <= 0.0 ) return vec3( 0.0 );
	// each read has its own quarter of the width, and its own height in turn; where in it, the pixel says
	float turn = fract( 52.9829189 * fract( dot( gl_FragCoord.xy, vec2( 0.06711056, 0.00583715 ) ) ) ), sees = 0.0;
	for ( int i = 0; i < ${READS}; i ++ ) sees += westSees( ${(2 * ASIDE / READS).toFixed(2)} * ( float( i ) + turn ) - ${ASIDE.toFixed(1)}, mix( ${ABOVE[0].toFixed(1)}, ${ABOVE[1].toFixed(1)}, fract( turn + 0.618 * float( i ) ) ) );
	sees *= ${(1 / READS).toFixed(2)};
	bool within = all( greaterThan( world, uWestPaneMin ) ) && all( lessThan( world, uWestPaneMax ) );
	// pale stems and clay would show all of the panes' colour: theirs is the light of a thinner pane, as the sun's is, and as bright
	vec3 pane = within ? sqrt( max( uWestPane, vec3( 1e-4 ) ) ) : vec3( 1.0 ); if ( within ) pane *= dot( uWestPane, vec3( 0.2126, 0.7152, 0.0722 ) ) / dot( pane, vec3( 0.2126, 0.7152, 0.0722 ) );
	return uWestGlow * pane * faces * faces * sees;
}
#else
vec3 westGlowOn( vec3 n, vec3 world ) { return vec3( 0.0 ); }
#endif`;
type Lit = THREE.Material & { isMeshStandardMaterial?: boolean; isMeshLambertMaterial?: boolean; isMeshPhongMaterial?: boolean; isMeshToonMaterial?: boolean };
export const westGlowPatch: LookPatch = {
  id: 'west-glow', order: 145, uniforms,
  applies: (m: Lit, object, record, tier) => tier === 'full' && record.light.sunsetWest > 0 && record.light.wholeShadows && !!record.subjects.box
    && !!(m.isMeshStandardMaterial || m.isMeshLambertMaterial || m.isMeshPhongMaterial || m.isMeshToonMaterial) && !isPane(m, object, record),
  // vEdenNightWorld is the world position the page's painted night map reads (WorldNightLights.installNightLighting)
  patch: (shader) => THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;')
    && insertShaderText(shader, 'fragmentShader', '#include <shadowmap_pars_fragment>', GLSL)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', /* glsl */`#if defined( RE_IndirectDiffuse )
if ( uWestGlow.r > 0.0 ) irradiance += westGlowOn( normal, vEdenNightWorld );
#endif`, 'before'),
};
