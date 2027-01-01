// #9946: plants the page has grown (#9941) move in a slow air. A plant bends from its root, more the higher and the
// further out, large ones slower than small ones; the parts of one crown are not quite in step, and each leaf stirs a little on
// its own stalk. One function of the place in the plant moves stem and leaves alike, so nothing parts and nothing slides.
//
// It is all in the vertex shader: no pass, no lookup, no matrix written. The sun's shadow stays still, as that map is kept
// from frame to frame; so light and shadow are looked up where the plant stands at rest, or it would flicker in its own.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { GROWN } from '../plant-surface.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';

export const motion = {
  /** Metres a crown seven metres up leans at most to one side in the slow air; 0: everything stands still. */
  sway: 0,
  /** Metres the tip of a leaf stirs on its own. */
  leaf: 0.012,
  /** Seconds a plant of nine metres takes to and fro; smaller ones are quicker. */
  period: 7,
  /** Where the air goes, degrees from +x towards +z. */
  way: 25,
};

const uniforms = {
  /** Seconds; metres of lean; metres of a leaf's own; seconds to and fro. */
  uAir: { value: new THREE.Vector4(0, 0, 0, 7) },
  uAirWay: { value: new THREE.Vector2(1, 0) },
};
/* `position` is the place in the plant, 1 about 1.4 times its greatest height or width (growth/plan.ts, unitOf). */
const MOVE = /* glsl */`vec3 airMove = vec3( 0.0 );
if ( uAir.y > 0.0 ) {
	mat4 airStands = modelMatrix * AIR_STANDS; float airSize = length( airStands[ 1 ].xyz ), airTall = airSize / 1.4, airTime = uAir.x; vec2 airAt = airStands[ 3 ].xz, airSide = vec2( - uAirWay.y, uAirWay.x );
	vec3 airIn = position.xyz * 1.4; float airUp = clamp( airIn.y, 0.0, 1.2 ), airOut = min( dot( airIn.xz, airIn.xz ), 1.0 );
	float airOwn = fract( sin( dot( floor( airAt * 8.0 ), vec2( 12.9898, 78.233 ) ) ) * 43758.5453 ) * 6.2831853, airTurn = 6.2831853 / ( uAir.w * clamp( sqrt( airTall / 9.0 ), 0.45, 1.3 ) );
	// the air comes in long slow breaths that cross the place
	float airPuff = 0.5 + 0.5 * sin( airTime * 0.23 - dot( airAt, uAirWay ) * 0.06 + 1.6 * sin( airTime * 0.087 + dot( airAt, airSide ) * 0.05 ) );
	// one side of a crown is a little behind the other
	float airA = sin( airTime * airTurn + airOwn + 1.9 * airIn.x + 0.7 * airUp ), airB = sin( airTime * airTurn * 0.73 + airOwn * 1.7 + 2.3 * airIn.z ), airC = sin( airTime * airTurn * 1.31 + airOwn * 0.6 + 2.6 * airIn.x - 1.7 * airIn.z );
	float airBend = smoothstep( 0.0, 0.5, airUp ) * min( 1.0, pow( airUp * airTall / 7.0, 1.1 ) ), airLift = 0.5 + 0.5 * airPuff; // by metres over its root: a wide low plant leans as a slim one of its height, a thick foot hardly
	vec2 airLean = uAirWay * ( 0.4 * airPuff + 0.6 * airA * airLift ) + airSide * 0.4 * airB * airLift;
	airMove = uAir.y * airBend * vec3( airLean.x, 0.9 * airOut * airC * airLift, airLean.y );
	// a leaf on its stalk; a thick petal hardly at all
	float airSkin = floor( leaf.z * 3.0 + 0.5 ), airReach = min( grain.x * 0.0018, 1.0 );
	if ( airSkin > 0.5 && airSkin < 2.5 ) airMove += uAir.z * ( airSkin > 1.5 ? 1.0 : 0.12 ) * airReach * airReach * airLift * sin( airTime * 6.2831853 / ( 2.1 + 2.3 * fract( grain.w * 0.00731 ) ) + grain.w * 0.0062831853 + airOwn ) * vec3( 0.4 * uAirWay.x, 1.0, 0.4 * uAirWay.y );
	airMove = vec3( dot( airStands[ 0 ].xyz, airMove ), dot( airStands[ 1 ].xyz, airMove ), dot( airStands[ 2 ].xyz, airMove ) ) / ( airSize * airSize );
	transformed += airMove;
}`;
registerLookPatch({
  id: 'motion', order: 170, uniforms,
  applies: (material, _object, { motion: k }) => material.userData[GROWN] === true && k.sway > 0,
  patch: (shader) => insertShaderText(shader, 'vertexShader', '#include <common>', 'uniform vec4 uAir;\nuniform vec2 uAirWay;')
    && insertShaderText(shader, 'vertexShader', '#include <begin_vertex>', `#ifdef USE_BATCHING\n#define AIR_STANDS batchingMatrix\n#elif defined( USE_INSTANCING )\n#define AIR_STANDS instanceMatrix\n#endif\n#ifdef AIR_STANDS\n${MOVE}\n#endif`)
    && insertShaderText(shader, 'vertexShader', '#include <worldpos_vertex>', '#ifdef AIR_STANDS\ntransformed -= airMove;\n#endif', 'before'),
});

let still: MediaQueryList | null = null;
registerLookFrame({
  id: 'motion',
  start: () => { still ??= globalThis.matchMedia?.('(prefers-reduced-motion: reduce)') ?? null; },
  frame({ record: { motion: k }, seconds }) {
    const way = THREE.MathUtils.degToRad(k.way + 20 * Math.sin(seconds / 45));   // it never quite settles
    uniforms.uAir.value.set(seconds, still?.matches ? 0 : k.sway, k.leaf, k.period); uniforms.uAirWay.value.set(Math.cos(way), Math.sin(way));
  },
});
