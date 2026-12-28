// #9942: what a boulder is drawn with: clay as coarse as a biscuit, pale on its crests, with rust in its folds, the dust of the ground it
// lies on, and sand blown against its foot. Small stones have a simpler skin (stones.ts).
import * as THREE from 'three';
import { STONE_NOISE } from './stones.ts';
import { GROUND_TINT, groundBase, groundUniforms } from './surface.ts';

/** Noise on a turned lattice: its squares lie with no edge of the stone and no line of the screen. */
const TURN = 'const mat3 STONE_TURN = mat3( 0.36, 0.48, -0.80, -0.80, 0.60, 0.00, 0.48, 0.64, 0.60 );\n';
/** The shape brings `stoneOwn` (its own place, in units of its grain) and `stoneKind` (a number of the rock's, how dusty, metres over
 *  its foot, how hollow). */
export function boulderMaterial(): THREE.MeshStandardMaterial {
  const m = new THREE.MeshStandardMaterial({ roughness: 0.88, metalness: 0 }); m.name = 'look ground boulder';
  m.onBeforeCompile = (shader) => {
    const { uGroundColour, uGroundField, uGroundRegion, uGroundOwn, uGroundMore, uGroundDust } = groundUniforms; Object.assign(shader.uniforms, { uGroundColour, uGroundField, uGroundRegion, uGroundOwn, uGroundMore, uGroundBase: groundBase, uGroundDust });
    shader.vertexShader = shader.vertexShader.replace('#include <common>', `#include <common>\nvarying vec3 vStoneOwn; varying vec2 vStoneKind, vStoneAt, vStoneHigh; varying vec3 vStoneBroad; attribute vec3 stoneOwn; attribute vec4 stoneKind;\n${TURN}${STONE_NOISE}`);
    shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>
vStoneOwn = stoneOwn; vStoneKind = stoneKind.xy; vStoneHigh = stoneKind.zw;
{ // what changes only over a hand and more is worked out at the shape's points, not in every pixel: where its skin is torn, where it is finely grained, and its broad patches
  vec3 p = stoneOwn + stoneKind.xyy * 13.0; vStoneBroad = vec3( stoneNoise( STONE_TURN * p * 0.45 + 17.0 ).x, stoneNoise( STONE_TURN * p * 0.9 + 61.0 ).x, stoneNoise( STONE_TURN * ( p * 0.40 ) + 21.0 ).x );
}
#ifdef USE_INSTANCING
vStoneAt = ( modelMatrix * instanceMatrix * vec4( position, 1.0 ) ).xz;
#else
vStoneAt = ( modelMatrix * vec4( position, 1.0 ) ).xz;
#endif`)
      .replace('#include <color_vertex>', '#include <color_vertex>\nvColor.rgb = color.rgb;'); // of this stone, not of the drawing it stands for
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>
varying vec3 vStoneOwn, vStoneBroad; varying vec2 vStoneKind, vStoneAt, vStoneHigh;
uniform vec3 uGroundDust; uniform sampler2D uGroundColour, uGroundField; uniform vec4 uGroundRegion, uGroundOwn, uGroundMore; uniform float uGroundBase;
${GROUND_TINT}
/** The dust here is that of the ground here: red on what lies in red soil, tan out in the open; and how high the ground lies. */
float stoneLand = -30000.0; // the land's height here
vec3 stoneDust() {
  vec2 at = ( vStoneAt - uGroundRegion.xy ) * uGroundRegion.z + 0.5; vec4 own = texture2D( uGroundColour, at ); float tended = texture2D( uGroundField, at ).a;
  if ( uGroundRegion.w <= 0.0 || max( abs( at.x - 0.5 ), abs( at.y - 0.5 ) ) > 0.5 || own.a < -20000.0 ) return uGroundDust; stoneLand = own.a + uGroundBase;
  return groundTint( uGroundDust, own.rgb, mix( uGroundOwn.x, uGroundOwn.y, tended ) );
}
${TURN}${STONE_NOISE}vec4 stoneAt( vec3 p, vec3 by, float off ) { vec4 n = stoneNoise( STONE_TURN * ( p * by ) + off ); n.yzw = ( n.yzw * STONE_TURN ) * by; return n; }
/** How deep the clay's skin lies here, and its slope: lumps and pits, knobs as broad as a hand, crumbs down to a finger's breadth.
 *  Each goes before it is smaller than two points of the screen. */
vec4 stoneSkin( vec3 p, float px ) {
  vec4 skin = vec4( 0.30, 0.0, 0.0, 0.0 ); float torn = 0.35 + 0.65 * smoothstep( 0.35, 0.65, vStoneBroad.x );
  float show = smoothstep( 0.45, 0.20, px * 2.1 ); vec3 bent = p; if ( show > 0.0 ) { vec4 n = stoneAt( p, vec3( 2.1 ), 0.0 ); bent += 0.02 * n.yzw; skin += 0.22 * show * torn * ( n - vec4( 0.5, 0.0, 0.0, 0.0 ) ); }
  float fine = 0.15 + 0.85 * smoothstep( 0.38, 0.66, vStoneBroad.y );
  show = smoothstep( 0.16, 0.045, px * 4.2 ); if ( show > 0.0 ) { vec4 n = stoneAt( p, vec3( 3.1 ), 71.0 ); float t = clamp( ( n.x - 0.36 ) / 0.28, 0.0, 1.0 ); skin += 0.24 * show * torn * vec4( t * t * ( 3.0 - 2.0 * t ) - 0.5, 4.8 * t * ( 1.0 - t ) / 0.28 * n.yzw ); }
  show = smoothstep( 0.22, 0.08, px * 12.0 ); if ( show > 0.0 ) { vec4 n = stoneAt( p, vec3( 7.0 ), 73.0 ); skin += 0.27 * show * fine * ( n - vec4( 0.5, 0.0, 0.0, 0.0 ) ); }
  show = smoothstep( 0.36, 0.18, px * 13.0 ); if ( show > 0.0 ) skin += ( 0.15 - 0.06 * fine ) * show * ( stoneAt( p, vec3( 13.0 ), 3.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
  skin += 0.50 * ( stoneAt( bent, vec3( 1.1 ), 31.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
  show = smoothstep( 0.45, 0.20, px * 2.7 ); if ( show > 0.0 ) skin += 0.42 * show * ( stoneAt( bent, vec3( 2.7 ), 37.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
  show = smoothstep( 0.60, 0.30, px * 6.1 ); if ( show > 0.0 ) skin += 0.34 * show * ( stoneAt( bent, vec3( 6.1 ), 41.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
  show = smoothstep( 0.45, 0.20, px * 1.9 ); if ( show > 0.0 ) { vec4 n = stoneAt( bent, vec3( 1.9 ), 43.0 ); float t = clamp( ( n.x - 0.66 ) / 0.30, 0.0, 1.0 ); skin -= 0.50 * show * torn * vec4( t * t * ( 3.0 - 2.0 * t ), 6.0 * t * ( 1.0 - t ) / 0.30 * n.yzw ); }
  show = smoothstep( 0.45, 0.20, px * 29.0 ); if ( show > 0.0 ) skin += 0.12 * show * ( stoneAt( p, vec3( 29.0 ), 7.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
  return skin; }`)
      .replace('#include <lights_fragment_end>', `#include <lights_fragment_end>
reflectedLight.indirectDiffuse *= 1.0 + stoneFromSand * ( 0.5 - 0.5 * inverseTransformDirection( normal, viewMatrix ).y ); // the sand before a rock is lit by the same sky, and sends it back in its own colour: most at the foot, and to what faces down
`)
      .replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>
vec3 stoneFromSand = vec3( 0.0 );
{
  vec3 p = vStoneOwn + vStoneKind.xyy * 13.0; float px = length( fwidth( vStoneOwn ) ), face = inverseTransformDirection( normal, viewMatrix ).y; vec4 rise = stoneSkin( p, px ); float skin = rise.x;
  vec3 sx = dFdx( - vViewPosition ), sy = dFdy( - vViewPosition ), r1 = cross( sy, normal ), r2 = cross( normal, sx ); float det = dot( sx, r1 ), size = length( sx ) / max( 1e-5, length( dFdx( vStoneOwn ) ) );
  vec2 dh = vec2( dot( rise.yzw, dFdx( vStoneOwn ) ), dot( rise.yzw, dFdy( vStoneOwn ) ) ) * 0.13 * size; vec3 grad = sign( det ) * ( dh.x * r1 + dh.y * r2 );
  vec3 bent = abs( det ) * normal - grad; if ( dot( bent, bent ) > 0.0 ) normal = normalize( bent ); // seen edge on there is nothing to lean
  float up = mix( face, inverseTransformDirection( normal, viewMatrix ).y, 0.15 );
  vec3 dust = stoneDust(); float high = stoneLand < -20000.0 ? vStoneHigh.x : cameraPosition.y - ( vec4( vViewPosition, 0.0 ) * viewMatrix ).y - stoneLand; // over the ground that lies here
  float broad = vStoneBroad.z - 0.5, less = stoneAt( p, vec3( 1.3 ), 23.0 ).x - 0.5, low = 0.30 - skin;
  float torn = 0.0, show = smoothstep( 0.45, 0.20, px * 4.3 ), much = 0.62 + 0.38 * vStoneKind.y; if ( show > 0.0 ) torn = 0.5 * show * ( stoneNoise( p * 4.3 ).x - 0.5 );
  show = smoothstep( 0.36, 0.18, px * 13.0 ); if ( show > 0.0 ) torn += 0.5 * show * ( stoneNoise( p * 13.0 ).x - 0.5 );
  float dusty = much * 0.75 * smoothstep( 0.10, 0.70, vStoneHigh.y + 0.6 * low + 0.6 * torn - 0.35 * up ); // the wind keeps its top bare; dust stays in its folds and under it
  // sand blown against it, thinning upwards, in tongues; most where the wind meets it
  float met = smoothstep( -0.1, 0.8, - dot( inverseTransformDirection( normal, viewMatrix ).xz, uGroundMore.yz ) );
  float foot = 0.95 * ( 1.0 - smoothstep( 0.04, 0.12 + 0.28 * met, high + ( 0.25 + 0.75 * met ) * ( 0.46 * broad + 0.26 * less - 0.16 * low + 0.30 * torn ) ) );
  // sand has run up against worn clay in tongues, and lies as sand does: a low sun that strikes the stone only grazes it
  foot = max( foot, 0.92 * ( 1.0 - smoothstep( 0.02, 0.17, high + 0.30 * broad + 0.22 * less + 0.10 * torn ) ) );
  normal = normalize( mix( normal, normalize( ( viewMatrix * vec4( 0.0, 1.0, 0.0, 0.0 ) ).xyz ), 0.85 * foot ) );
  stoneFromSand = 0.8 * exp( - max( 0.0, high ) / 0.7 ) * mix( vec3( 0.75 ), dust / max( 0.02, max( dust.r, max( dust.g, dust.b ) ) ), 0.55 );
  diffuseColor.rgb *= ( 1.0 + 0.18 * broad ) * mix( vec3( 1.0 ), vec3( 1.10, 0.97, 0.86 ), 0.4 * smoothstep( -0.1, 0.2, less + 0.6 * broad ) );
  // its crests pale; rust in its folds and pits, on what faces down, and up from the foot
  float rust = max( smoothstep( -0.05, 0.42, vStoneHigh.y - 0.32 * up + 0.45 * less ), max( 0.75 * smoothstep( 0.12, -0.35, skin ), 0.8 * ( 1.0 - smoothstep( 0.05, 0.50, high + 0.5 * broad + 0.35 * less ) ) ) );
  diffuseColor.rgb *= mix( vec3( 1.0 ), vec3( 0.47, 0.21, 0.11 ), rust ) * ( 1.0 + 0.25 * max( 0.0, - vStoneHigh.y ) );
  diffuseColor.rgb *= clamp( 0.92 + 1.25 * ( skin - 0.30 ), 0.35, 1.35 ); diffuseColor.rgb = mix( diffuseColor.rgb, dust, max( dusty * 0.8, foot ) );
  diffuseColor.rgb *= 1.0 - 0.28 * ( 1.0 - smoothstep( 0.05, 0.24, high + 0.16 * broad + 0.08 * less ) ); // where it stands little of the sky reaches it, as the ground before it
}`);
  };
  m.customProgramCacheKey = () => 'look-ground-boulder'; return m;
}
