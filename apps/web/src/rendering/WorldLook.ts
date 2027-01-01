import * as THREE from 'three';
import { browserQuality } from '../drawing/quality-tier.ts';
import { pageWorldId } from '../start/inline-config.ts';
import { lookHere } from './look/first-names.ts';
import { sameTextOnPhones } from './phone-same-text.ts';
/** The look pass for entity (god) worlds — presentation only, deterministic for shots (no time, no randomness):
 *
 *  1. Ambient occlusion: the scene is drawn into a multisampled target with a depth texture; a half-resolution
 *     screen-space pass (12 samples on a fixed per-pixel spiral, normals rebuilt from depth) and a depth-aware blur
 *     darken creases, contact lines and inner corners; a composite multiplies it in and writes the canvas. The target
 *     is flagged like an XR target so three draws into it exactly as into the canvas (tone mapping, sRGB, the fog
 *     chunk's display-space grade): the picture is unchanged except for the occlusion.
 *  2. Highlight roll-off and night exposure: a custom per-channel tone curve that is the identity below 0.8 (so the
 *     day look is unchanged) with a soft shoulder above (instead of a hard clip), and an exposure that rises at night so moonlit builds and warm lamp
 *     pools read instead of sinking to black (the sky dome is not tone mapped, so night stays night).
 *  3. Material detail: world-space value noise mottles albedo (strongest on up-facing ground: large soft patches)
 *     and adds a faint bump to lit surfaces; shiny, transparent and glowing surfaces are left alone.
 *
 *  `?look=flat` turns all of it off, `?post=0` only the occlusion pass, `?detail=0` only the material detail. The
 *  phone tier keeps the old direct draw (no extra targets) and no material detail; the tone curve applies everywhere. */
export type LookSettings = { enabled: boolean; ao: boolean; detail: number; follow: boolean; nightExposure: number; poolGain: number };
/** Tuning dials for shots (`?nightx=`, `?poolgain=`); a bad value keeps the default. */
const num = (v: string | null, d: number) => { const n = v === null ? NaN : Number(v); return Number.isFinite(n) && n > 0 && n < 8 ? n : d; };
export function lookSettings(search: string, tier: 'phone' | 'full', entityWorld: boolean): LookSettings {
  const q = new URLSearchParams(search), on = entityWorld && q.get('look') !== 'flat';
  return { enabled: on, ao: on && tier === 'full' && q.get('post') !== '0', detail: on && tier === 'full' && q.get('detail') !== '0' ? 1 : 0, follow: on, nightExposure: on ? num(q.get('nightx'), 1.4) : 1, poolGain: on ? num(q.get('poolgain'), 1.4) : 1 }; // W2 darker night (were 1.85 / 1.7)
}
/** Exposure for daylight 0 (night) .. 1 (day); null (no clock yet) is day. */
export function lookExposure(daylight: number | null, night: number): number {
  const d = daylight === null || !Number.isFinite(daylight) ? 1 : Math.max(0, Math.min(1, daylight));
  const t = Math.max(0, Math.min(1, d / 0.6)), day = t * t * (3 - 2 * t);
  return night + (1 - night) * day;
}

// ------------------------------------------------------------------ sun shadow box that follows the view
/** The sun's shadow box for a camera (Daylight.follow): centre = the orbit target, half-size from the eye distance in
 *  8 m steps (24..160 m), centre snapped to whole shadow texels (a still camera gives the same shadow every frame), PCF
 *  disk radius about 18 cm of ground (1.25..3.5 texels), normal offset two texels. null for a non-finite camera. */
export function shadowFollowBox(target: { x: number; y: number; z: number }, eye: { x: number; y: number; z: number }, mapSize: number) {
  const dist = Math.hypot(eye.x - target.x, eye.y - target.y, eye.z - target.z);
  if (!Number.isFinite(dist) || ![target.x, target.y, target.z].every(Number.isFinite) || !(mapSize > 0)) return null;
  const half = Math.max(24, Math.min(160, Math.ceil((dist * 0.9 + 12) / 8) * 8)), texel = (2 * half) / mapSize;
  const cx = Math.round(target.x / texel) * texel, cz = Math.round(target.z / texel) * texel, cy = Math.round(target.y);
  return { half, cx, cy, cz, texel, radius: Math.max(1.25, Math.min(3.5, 0.18 / texel)), normalBias: Math.max(0.05, 2 * texel), key: `${half}|${cx}|${cy}|${cz}|${mapSize}` };
}

// ------------------------------------------------------------------ daylight shadow filtering
/** Three r185 uses five rotated hardware-PCF samples. On tilted textured panels
 * those sparse samples cross shadow-map texels as daylight moves, producing large
 * pixel jumps even with a fixed camera. Keep the same footprint, bias and moving
 * sun, but integrate it with sixteen samples on full-size maps. Phone maps retain
 * the original five samples. This changes only directional/spot PCF, not point,
 * basic or variance shadows. */
export function stableShadowPCF(chunk: string): string {
  if (chunk.includes('int edenSample = 0')) return chunk;
  const start = chunk.indexOf('float getShadow( sampler2DShadow');
  const begin = chunk.indexOf('shadow = (', start);
  const end = chunk.indexOf(') * 0.2;', begin);
  if (start < 0 || begin < start || end < begin) return chunk;
  const sparse = chunk.slice(begin, end + ') * 0.2;'.length);
  // Fail closed if a Three upgrade changes the sampling contract; do not replace
  // another shadow algorithm merely because it has a similarly named function.
  if (!sparse.includes('vogelDiskSample( 4, 5, phi )') || sparse.split('texture( shadowMap').length !== 6) return chunk;
  const dense = `if ( shadowMapSize.x >= 2048.0 ) {
                  shadow = 0.0;
                  for ( int edenSample = 0; edenSample < 16; edenSample ++ ) {
                    shadow += texture( shadowMap, vec3( shadowCoord.xy + vogelDiskSample( edenSample, 16, phi ) * radius, shadowCoord.z ) );
                  }
                  shadow *= 0.0625;
                } else {
                  ${sparse}
                }`;
  return chunk.slice(0, begin) + dense + chunk.slice(end + ') * 0.2;'.length);
}
let shadowFilterInstalled = false;
export function installStableShadowFilter() {
  if (shadowFilterInstalled) return;
  shadowFilterInstalled = true;
  THREE.ShaderChunk.shadowmap_pars_fragment = stableShadowPCF(THREE.ShaderChunk.shadowmap_pars_fragment);
}

// ------------------------------------------------------------------ the cached sun shadow (SunShadowCache)
const SUN_SHADOW_LINE = 'directLight.color *= ( directLight.visible && receiveShadow ) ? getShadow( directionalShadowMap[ i ], directionalLightShadow.shadowMapSize, directionalLightShadow.shadowIntensity, directionalLightShadow.shadowBias, directionalLightShadow.shadowRadius, vDirectionalShadowCoord[ i ] ) : 1.0;';
const SUN_SHADOW_BLOCK = `#if defined( USE_SHADOWMAP ) && ( UNROLLED_LOOP_INDEX < NUM_DIR_LIGHT_SHADOWS )
		directionalLightShadow = directionalLightShadows[ i ];
		${SUN_SHADOW_LINE}
		#endif`;
/** Before each line that asks a sun map. A sun that gives nothing (night) has no shadow to ask for: 32 reads a point that would
 *  only be multiplied by zero. The light's own number decides, in the one program there is by day and by night. */
const SUN_GIVES = 'if ( directLight.color != vec3( 0.0 ) ) ';
/** Lane PERF-BAKED-SHADOWS: with exactly two shadow-casting directional lights, the second is the sun's cached map of
 *  still things (Daylight.baked: no light of its own). The sun (light 0) is shadowed by the darker of its per-frame map
 *  (what moves) and the cached one, through the same PCF; light 1 takes no shadow lookup. Every other light count keeps
 *  three's loop unchanged. Fails closed (unchanged chunk) if a Three upgrade changes the loop. */
export function bakedSunShadowChunk(chunk: string): string {
  if (chunk.includes('EDEN_BAKED_SUN') || !chunk.includes(SUN_SHADOW_BLOCK)) return chunk;
  const cached = 'getShadow( directionalShadowMap[ 1 ], directionalLightShadows[ 1 ].shadowMapSize, directionalLightShadows[ 1 ].shadowIntensity, directionalLightShadows[ 1 ].shadowBias, directionalLightShadows[ 1 ].shadowRadius, vDirectionalShadowCoord[ 1 ] )';
  const both = SUN_SHADOW_LINE.replace(/\? (getShadow\( directionalShadowMap\[ i \][^;]*\)) : 1\.0;$/, `? min( $1, ${cached} ) : 1.0;`);
  return chunk.replace(SUN_SHADOW_BLOCK, `#if defined( USE_SHADOWMAP ) && NUM_DIR_LIGHT_SHADOWS == 2 && UNROLLED_LOOP_INDEX == 0 /* EDEN_BAKED_SUN */
		#ifdef LOOK_SUN_SHADE /* rendering/look/sun-shade.ts */
		${SUN_GIVES}directLight.color *= ( directLight.visible && receiveShadow ) ? LOOK_SUN_SHADE : 1.0;
		#else
		directionalLightShadow = directionalLightShadows[ i ];
		${SUN_GIVES}${both}
		#endif
		#elif defined( USE_SHADOWMAP ) && ( UNROLLED_LOOP_INDEX < NUM_DIR_LIGHT_SHADOWS ) && NUM_DIR_LIGHT_SHADOWS != 2
		directionalLightShadow = directionalLightShadows[ i ];
		${SUN_GIVES}${SUN_SHADOW_LINE}
		#endif`);
}
/** True once the lights chunk combines the two sun maps (Daylight creates the cached map only then). */
export function installBakedSunShadow(): boolean {
  THREE.ShaderChunk.lights_fragment_begin = bakedSunShadowChunk(THREE.ShaderChunk.lights_fragment_begin);
  return THREE.ShaderChunk.lights_fragment_begin.includes('EDEN_BAKED_SUN');
}

// ------------------------------------------------------------------ tone curve (CustomToneMapping)
const TONE_GLSL = /* glsl */`vec3 CustomToneMapping( vec3 color ) {
	color *= toneMappingExposure;
	// per channel, like the clip it replaces (saturated neon stays saturated), but a soft shoulder from 0.8 up
	vec3 over = max( color - 0.8, 0.0 );
	return min( color, vec3( 0.8 ) ) + 0.2 * ( 1.0 - exp( - over / 0.2 ) );
}`;
let toneInstalled = false;
/** Patch three's CustomToneMapping once, before programs compile (harmless while the renderer uses another curve). */
export function installLookToneCurve() {
  if (toneInstalled) return; toneInstalled = true;
  const chunk = THREE.ShaderChunk.tonemapping_pars_fragment, stub = 'vec3 CustomToneMapping( vec3 color ) { return color; }';
  if (chunk.includes(stub)) THREE.ShaderChunk.tonemapping_pars_fragment = chunk.replace(stub, TONE_GLSL);
}

// ------------------------------------------------------------------ material detail (shared chunk patch)
/** x strength (0 off), y ground patch strength, z fine mottle strength, w bump strength. Shared by reference. */
const DETAIL = { x: 0, y: 0.10, z: 0.07, w: 0.55 };
/** The ground's patches from high up. All of one size (a cell of 6 m) they lie over a plain like scales; so from 25 m above it on they
 *  gather in some places and thin out in others, over patches of some fifty metres whose outline they bend, and what is finer than
 *  the picture there is left out. What counts is how far the eye is above
 *  that ground: level ground on foot stays as it is, a plain seen from a hill, a roof or a window that high changes too. Not on a phone. */
const HIGH_GLSL = /* glsl */`
		float edenHigh = smoothstep( 25.0, 90.0, cameraPosition.y - edenP.y ) * edenUp;
		if ( edenHigh > 0.0 ) {
			float edenFar = distance( cameraPosition, edenP ), edenDot = edenFar * edenFar / ( cameraPosition.y - edenP.y ) * 0.0008; // metres of ground in a point of the picture
			vec2 edenQ = mat2( 0.8, 0.6, -0.6, 0.8 ) * edenP.xz;
			float edenBroad = ( edenNoise( vec3( edenQ * 0.021 + edenPatch * 0.5, 7.5 ) ) * 0.6 + edenNoise( vec3( edenQ.yx * 0.0063 + 3.0, 19.5 ) ) * 0.4 - 0.5 ) * ( 1.0 - smoothstep( 16.0, 60.0, edenDot ) );
			edenPatch = mix( edenPatch, edenPatch * smoothstep( -0.1, 0.25, edenBroad ) * 0.8 * ( 1.0 - smoothstep( 2.0, 6.0, edenDot ) ) + edenBroad * 1.3, edenHigh );
		}`;
const DETAIL_GLSL = (high: string) => /* glsl */`
#if defined( EDEN_DETAIL_PARS ) && ( defined( STANDARD ) || defined( LAMBERT ) || defined( PHONG ) || defined( TOON ) )
if ( uEdenDetail.x > 0.0 ) {
	#if defined( STANDARD )
	float edenRough = roughnessFactor;
	#else
	float edenRough = 1.0;
	#endif
	float edenGlow = max( totalEmissiveRadiance.r, max( totalEmissiveRadiance.g, totalEmissiveRadiance.b ) );
	// the bump below ends where a grain of it gets finer than a pixel: there each pixel would get one by chance, and what the sun only grazes would
	// glitter (#11530). Asked before the branches: inside one a derivative has no value
	float edenGrains = 2.7 * max( length( dFdx( vEdenNightWorld ) ), length( dFdy( vEdenNightWorld ) ) );
	float edenBump = 1.0 - smoothstep( 0.5, 1.0, edenGrains );
	float edenAmt = uEdenDetail.x * smoothstep( 0.3, 0.7, edenRough ) * step( 0.98, diffuseColor.a ) * ( 1.0 - smoothstep( 0.15, 0.6, edenGlow ) );
	if ( edenAmt > 0.0 ) {
		vec3 edenP = vEdenNightWorld;
		vec3 edenN = inverseTransformDirection( normal, viewMatrix );
		float edenUp = smoothstep( 0.55, 0.92, edenN.y );
		float edenFine = edenNoise( edenP * 2.7 ), edenMid = edenNoise( edenP * 0.8 + 17.0 );
		float edenM = ( edenFine * 0.45 + edenMid * 0.55 ) - 0.5;
		float edenPatch = edenNoise( edenP * vec3( 0.16, 0.5, 0.16 ) + 41.0 ) - 0.5;${high}
		diffuseColor.rgb *= 1.0 + edenAmt * ( 2.0 * uEdenDetail.z * edenM + edenUp * 2.0 * uEdenDetail.y * edenPatch );
		// ground patches drift a touch warmer/cooler, as dry and lush ground do
		diffuseColor.rgb *= 1.0 + edenAmt * edenUp * edenPatch * vec3( 0.06, 0.0, -0.06 );
		// a faint bump from the fine noise's gradient (finite differences, world space, tangent to the face)
		if ( edenBump > 0.0 ) {
			vec3 edenG = vec3( edenNoise( ( edenP + vec3( 0.07, 0.0, 0.0 ) ) * 2.7 ), edenNoise( ( edenP + vec3( 0.0, 0.07, 0.0 ) ) * 2.7 ), edenNoise( ( edenP + vec3( 0.0, 0.0, 0.07 ) ) * 2.7 ) ) - edenFine;
			edenG -= dot( edenG, edenN ) * edenN;
			vec3 edenBent = normalize( edenN - edenAmt * edenBump * uEdenDetail.w * edenG );
			normal = normalize( ( viewMatrix * vec4( edenBent, 0.0 ) ).xyz );
		}
	}
}
#endif
`;
const NOISE_GLSL = /* glsl */`
#define EDEN_DETAIL_PARS
uniform vec4 uEdenDetail;
float edenHash( vec3 p ) { p = fract( p * 0.1031 ); p += dot( p, p.zyx + 31.32 ); return fract( ( p.x + p.y ) * p.z ); }
float edenNoise( vec3 p ) {
	vec3 i = floor( p ), f = fract( p ), u = f * f * ( 3.0 - 2.0 * f );
	return mix( mix( mix( edenHash( i ), edenHash( i + vec3( 1, 0, 0 ) ), u.x ), mix( edenHash( i + vec3( 0, 1, 0 ) ), edenHash( i + vec3( 1, 1, 0 ) ), u.x ), u.y ),
		mix( mix( edenHash( i + vec3( 0, 0, 1 ) ), edenHash( i + vec3( 1, 0, 1 ) ), u.x ), mix( edenHash( i + vec3( 0, 1, 1 ) ), edenHash( i + vec3( 1, 1, 1 ) ), u.x ), u.y ), u.z );
}
`;
let detailInstalled = false;
/** Patch the lit materials' shared chunks once (after installNightLighting, whose world-position varying it reads). */
export function installMaterialDetail() {
  if (detailInstalled) return; detailInstalled = true;
  // where the look runs on a phone it has its own texts; ?sametext=0: before/after comparisons
  const tier = browserQuality().tier, search = typeof location === 'undefined' ? '' : location.search;
  if (tier === 'phone' && lookHere(pageWorldId ?? '', tier, search) === null && new URLSearchParams(search).get('sametext') !== '0') sameTextOnPhones();
  THREE.ShaderChunk.lights_pars_begin += NOISE_GLSL;
  THREE.ShaderChunk.normal_fragment_maps += DETAIL_GLSL(tier === 'phone' ? '' : HIGH_GLSL);
  for (const name of ['lambert', 'phong', 'standard', 'physical', 'toon'] as const) { const lib = THREE.ShaderLib[name]; if (lib) lib.uniforms.uEdenDetail = { value: DETAIL }; }
}
export function setMaterialDetail(k: number) { DETAIL.x = Math.max(0, Math.min(1, k)); }

// ------------------------------------------------------------------ ambient occlusion pass
const VERT = /* glsl */`varying vec2 vUv; void main() { vUv = uv; gl_Position = vec4( position.xy, 0.0, 1.0 ); }`;
const DEPTH_GLSL = /* glsl */`
uniform highp sampler2D tDepth; uniform mat4 uProjInv; uniform vec2 uDepthSize;
vec3 edenView( vec2 uv, float d ) { vec4 v = uProjInv * vec4( uv * 2.0 - 1.0, d * 2.0 - 1.0, 1.0 ); return v.xyz / v.w; }
// the view-space point of the depth texel under uv, rebuilt at that texel's own centre (rebuilding at uv itself puts
// grazing ground off its plane by up to half a texel of depth: striped self-occlusion)
vec3 edenViewAt( vec2 uv, out float d ) { uv = ( floor( uv * uDepthSize ) + 0.5 ) / uDepthSize; d = texture2D( tDepth, uv ).x; return edenView( uv, d ); }
`;
const AO_FRAG = /* glsl */`
${DEPTH_GLSL}
uniform vec2 uTexel; uniform vec2 uProjScale; uniform float uRadius; uniform float uIntensity; uniform float uFadeFar;
varying vec2 vUv;
const int SAMPLES = 12;
void main() {
	float d, dn;
	vec3 P = edenViewAt( vUv, d );
	if ( d >= 0.99999 ) { gl_FragColor = vec4( 1.0 ); return; }
	vec2 dx = vec2( uTexel.x, 0.0 ), dy = vec2( 0.0, uTexel.y );
	vec3 Pr = edenViewAt( vUv + dx, dn ), Pl = edenViewAt( vUv - dx, dn ), Pu = edenViewAt( vUv + dy, dn ), Pd = edenViewAt( vUv - dy, dn );
	vec3 ex = abs( Pr.z - P.z ) < abs( P.z - Pl.z ) ? Pr - P : P - Pl;
	vec3 ey = abs( Pu.z - P.z ) < abs( P.z - Pd.z ) ? Pu - P : P - Pd;
	vec3 N = normalize( cross( ex, ey ) );
	float z = -P.z;
	vec2 scale = uRadius * uProjScale / z;            // the world radius in uv at this depth
	float px = scale.x / uTexel.x;                     // ... in (half-resolution) pixels
	if ( px < 1.5 ) { gl_FragColor = vec4( 1.0 ); return; }
	scale *= min( 1.0, 48.0 / px );                    // bound the footprint close up (cache and cost)
	float R2 = uRadius * uRadius;
	// a 4×4 interleaved rotation (Bayer order), which the 4×4 blur removes exactly: no noise pattern survives
	ivec2 cell = ivec2( mod( gl_FragCoord.xy, 4.0 ) );
	float k = float( ( ( cell.x & 1 ) ^ ( cell.y & 1 ) ) * 8 + ( cell.y & 1 ) * 4 + ( ( cell.x >> 1 ) ^ ( cell.y >> 1 ) ) * 2 + ( cell.y >> 1 ) );
	float phi = ( k + 0.5 ) / 16.0 * 6.2831853;
	float jitter = fract( k * 0.618034 );
	float occ = 0.0;
	for ( int i = 0; i < SAMPLES; i ++ ) {
		float t = ( float( i ) + jitter ) / float( SAMPLES ), a = phi + float( i ) * 2.3999632;
		vec2 suv = vUv + vec2( cos( a ), sin( a ) ) * scale * t;
		float sd;
		vec3 v = edenViewAt( suv, sd ) - P;
		if ( sd >= 0.99999 ) continue;
		float vv = dot( v, v );
		float falloff = max( 0.0, 1.0 - vv / R2 );
		occ += falloff * max( 0.0, dot( v, N ) * inversesqrt( vv + 1e-4 ) - 0.12 );
	}
	float ao = 1.0 - uIntensity * occ / float( SAMPLES );
	ao = mix( clamp( ao, 0.0, 1.0 ), 1.0, smoothstep( uFadeFar * 0.55, uFadeFar, z ) );
	gl_FragColor = vec4( ao, ao, ao, 1.0 );
}`;
const BLUR_FRAG = /* glsl */`
${DEPTH_GLSL}
uniform sampler2D tAo; uniform vec2 uTexel;
varying vec2 vUv;
void main() {
	float dn, z = -edenViewAt( vUv, dn ).z;
	float sum = 0.0, wsum = 0.0;
	for ( int j = -2; j <= 1; j ++ ) for ( int i = -2; i <= 1; i ++ ) {
		vec2 uv = vUv + vec2( float( i ), float( j ) ) * uTexel;
		float sz = -edenViewAt( uv, dn ).z;
		float w = 1.0 / ( 1e-3 + abs( sz - z ) / max( z, 1e-3 ) * 40.0 );
		sum += texture2D( tAo, uv ).r * w; wsum += w;
	}
	float ao = sum / max( wsum, 1e-5 );
	gl_FragColor = vec4( ao, ao, ao, 1.0 );
}`;
const COMPOSITE_FRAG = /* glsl */`
uniform sampler2D tColor; uniform sampler2D tAo; uniform float uStrength; uniform float uDebug;
varying vec2 vUv;
void main() {
	vec4 c = texture2D( tColor, vUv );
	float ao = texture2D( tAo, vUv ).r;
	gl_FragColor = uDebug > 0.5 ? vec4( vec3( ao ), 1.0 ) : vec4( c.rgb * mix( 1.0, ao, uStrength ), 1.0 );
}`;

/** The picture as WorldPost has just drawn it, for what the look does with it before the canvas. */
export type SceneDrawn = { renderer: THREE.WebGLRenderer; camera: THREE.PerspectiveCamera; target: THREE.WebGLRenderTarget; output: THREE.WebGLRenderTarget | null;
  /** The page's contact shading and how much of it counts; null when it was left out. */
  contact: THREE.Texture | null; strength: number };
/** While one stands here for a scene (rendering/look/scene-passes.ts fills it in), the scene is drawn into a half-float
 *  target and `finish` writes the output; false: the page's own composite does, which can read that target as well. */
export type SceneFinish = { ownContact: boolean; begin(): void; end(): void; finish(drawn: SceneDrawn): boolean };
export const sceneFinish = new WeakMap<THREE.Scene, SceneFinish>();

/** 4× MSAA at one drawing-buffer pixel per CSS pixel, 2× on high-density screens (their pixels are already small). */
const byRatio = (renderer: THREE.WebGLRenderer) => renderer.getPixelRatio() >= 1.5 ? 2 : 4;
const lookSamples = new WeakMap<THREE.WebGLRenderer, number>();
/** With the look (`half`: its passes read half-float targets) a renderer keeps the number its first such target had. The page lowers its sharpness
 *  while one watches (adaptive-resolution.ts), and with the other number the driver finishes every program anew: 38 of them, 2.8 s on an M1 Pro. */
export function pageSamples(renderer: THREE.WebGLRenderer, half: boolean): number {
  if (!half) return byRatio(renderer);
  let n = lookSamples.get(renderer); if (!n) lookSamples.set(renderer, n = byRatio(renderer)); return n;
}
/** A target of the kind the page's scene is drawn into. */
export function pageTarget(renderer: THREE.WebGLRenderer, w: number, h: number, half: boolean): THREE.WebGLRenderTarget {
  const depthTexture = new THREE.DepthTexture(w, h); depthTexture.type = THREE.FloatType;  // 32-bit float depth: 24-bit steps band the occlusion on near ground
  const target = new THREE.WebGLRenderTarget(w, h, { samples: pageSamples(renderer, half), depthBuffer: true, depthTexture, type: half ? THREE.HalfFloatType : THREE.UnsignedByteType });
  target.texture.colorSpace = THREE.SRGBColorSpace;
  // ... but stored as plain RGBA8 (display-encoded bytes, read back raw): the multisample buffer is RGBA8 for XR targets
  target.texture.internalFormat = half ? 'RGBA16F' : 'RGBA8';
  // draw into it exactly as into the canvas: three tone-maps and encodes for XR targets (WebGLRenderer, WebGLPrograms)
  (target as unknown as { isXRRenderTarget: boolean }).isXRRenderTarget = true;
  target.texture.generateMipmaps = false; target.texture.minFilter = target.texture.magFilter = THREE.NearestFilter;
  return target;
}

/** One per live view. render() replaces renderer.render(scene, camera) for the main picture. */
export class WorldPost {
  private readonly size = new THREE.Vector2();
  private target: THREE.WebGLRenderTarget | null = null;
  private aoTarget: THREE.WebGLRenderTarget | null = null;
  private blurTarget: THREE.WebGLRenderTarget | null = null;
  private readonly quad: THREE.Mesh;
  private readonly quadScene = new THREE.Scene();
  private readonly quadCamera = new THREE.Camera();
  private readonly ao: THREE.ShaderMaterial;
  private readonly blur: THREE.ShaderMaterial;
  private readonly composite: THREE.ShaderMaterial;
  /** Occlusion radius (m), intensity, composite strength, fade distance (m). */
  readonly params = { radius: 1.4, intensity: 2.0, strength: 0.65, fadeFar: 170 };
  failed = false;
  constructor() {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute([-1, 3, 0, -1, -1, 0, 3, -1, 0], 3));
    geometry.setAttribute('uv', new THREE.Float32BufferAttribute([0, 2, 0, 0, 2, 0], 2));
    const mat = (fragmentShader: string, uniforms: Record<string, THREE.IUniform>) => new THREE.ShaderMaterial({ vertexShader: VERT, fragmentShader, uniforms, depthTest: false, depthWrite: false, toneMapped: false });
    this.ao = mat(AO_FRAG, { tDepth: { value: null }, uProjInv: { value: new THREE.Matrix4() }, uDepthSize: { value: new THREE.Vector2(1, 1) }, uTexel: { value: new THREE.Vector2() }, uProjScale: { value: new THREE.Vector2() }, uRadius: { value: 1 }, uIntensity: { value: 1 }, uFadeFar: { value: 150 } });
    this.blur = mat(BLUR_FRAG, { tDepth: { value: null }, uProjInv: { value: new THREE.Matrix4() }, uDepthSize: { value: new THREE.Vector2(1, 1) }, tAo: { value: null }, uTexel: { value: new THREE.Vector2() } });
    this.composite = mat(COMPOSITE_FRAG, { tColor: { value: null }, tAo: { value: null }, uStrength: { value: 0.6 }, uDebug: { value: typeof location !== 'undefined' && new URLSearchParams(location.search).get('post') === 'ao' ? 1 : 0 } });
    this.quad = new THREE.Mesh(geometry, this.ao); this.quad.frustumCulled = false; this.quadScene.add(this.quad);
  }
  private ensure(renderer: THREE.WebGLRenderer, half: boolean) {
    renderer.getDrawingBufferSize(this.size);
    const w = Math.max(1, Math.floor(this.size.x)), h = Math.max(1, Math.floor(this.size.y));
    if (this.target && this.target.width === w && this.target.height === h && (this.target.texture.type === THREE.HalfFloatType) === half) return;
    this.disposeTargets();
    const target = pageTarget(renderer, w, h, half);
    // occlusion at half the CSS resolution: half the drawing buffer at ratio 1, a quarter on high-density screens
    const shift = renderer.getPixelRatio() >= 1.5 ? 2 : 1, hw = Math.max(1, w >> shift), hh = Math.max(1, h >> shift), small = () => { const t = new THREE.WebGLRenderTarget(hw, hh, { depthBuffer: false, type: THREE.UnsignedByteType }); t.texture.generateMipmaps = false; t.texture.minFilter = t.texture.magFilter = THREE.LinearFilter; return t; };
    this.target = target; this.aoTarget = small(); this.blurTarget = small();
  }
  /** Has the driver make the programs of the three passes now, beside the page: they need nothing of the world. Asked for in the first frame they
   *  came behind all of the world's own, and the page stood 1.6 s in a small world and 2.5 s in a town until they were there. */
  ask(renderer: THREE.WebGLRenderer) {
    if (!renderer.compile) return; const was = renderer.getRenderTarget(), kept = new THREE.WebGLRenderTarget(1, 1, { depthBuffer: false });
    // into a target of its own or onto the canvas: three writes another program for each
    try { for (const [pass, to] of [[this.ao, kept], [this.blur, kept], [this.composite, null]] as const) { this.quad.material = pass; renderer.setRenderTarget(to); renderer.compile(this.quadScene, this.quadCamera); } }
    catch { /* linked when they are drawn */ } finally { renderer.setRenderTarget(was); kept.dispose(); }
  }
  /** Draw scene through the look pass; falls back to a plain draw (and stays there) if a target cannot be made. */
  render(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera) {
    if (this.failed || !(camera as THREE.PerspectiveCamera).isPerspectiveCamera) { renderer.render(scene, camera); return; }
    const previous = renderer.getRenderTarget(), autoReset = renderer.info.autoReset;
    try {
      const finish = sceneFinish.get(scene), shaded = !finish?.ownContact;
      this.ensure(renderer, finish !== undefined);
      const target = this.target!, aoTarget = this.aoTarget!, blurTarget = this.blurTarget!;
      if (autoReset) renderer.info.reset();
      renderer.info.autoReset = false;
      renderer.setRenderTarget(target); finish?.begin();
      try { renderer.render(scene, camera); } finally { finish?.end(); }
      const cam = camera as THREE.PerspectiveCamera; // projection as drawn (scene.onBeforeRender fits the near plane)
      const p = this.params;
      if (shaded) {
        const u = this.ao.uniforms;
        u.tDepth.value = target.depthTexture; u.uProjInv.value.copy(cam.projectionMatrixInverse); u.uDepthSize.value.set(target.width, target.height);
        u.uTexel.value.set(1 / aoTarget.width, 1 / aoTarget.height);
        u.uProjScale.value.set(cam.projectionMatrix.elements[0] * 0.5, cam.projectionMatrix.elements[5] * 0.5);
        u.uRadius.value = p.radius; u.uIntensity.value = p.intensity; u.uFadeFar.value = p.fadeFar;
        this.quad.material = this.ao; renderer.setRenderTarget(aoTarget); renderer.render(this.quadScene, this.quadCamera);
        const b = this.blur.uniforms; b.tDepth.value = target.depthTexture; b.uProjInv.value.copy(cam.projectionMatrixInverse); b.uDepthSize.value.set(target.width, target.height); b.tAo.value = aoTarget.texture; b.uTexel.value.set(1 / aoTarget.width, 1 / aoTarget.height);
        this.quad.material = this.blur; renderer.setRenderTarget(blurTarget); renderer.render(this.quadScene, this.quadCamera);
      }
      if (finish?.finish({ renderer, camera: cam, target, output: previous, contact: shaded ? blurTarget.texture : null, strength: p.strength })) return;
      const c = this.composite.uniforms; c.tColor.value = target.texture; c.tAo.value = blurTarget.texture; c.uStrength.value = shaded ? p.strength : 0;
      this.quad.material = this.composite; renderer.setRenderTarget(previous); renderer.render(this.quadScene, this.quadCamera);
    } catch (e) {
      this.failed = true; console.warn('look pass unavailable; drawing directly', e);
      renderer.setRenderTarget(previous); renderer.render(scene, camera);
    } finally { renderer.info.autoReset = autoReset; }
  }
  private disposeTargets() { this.target?.depthTexture?.dispose(); this.target?.dispose(); this.aoTarget?.dispose(); this.blurTarget?.dispose(); this.target = this.aoTarget = this.blurTarget = null; }
  dispose() { this.disposeTargets(); this.ao.dispose(); this.blur.dispose(); this.composite.dispose(); this.quad.geometry.dispose(); }
}
