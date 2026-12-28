// #9942: what a rock that lies on the ground is drawn with: the beds and grain of its break, the dust of the ground it lies on, and
// sand blown against its foot. Small stones have a simpler skin (stones.ts).
import * as THREE from 'three';
import { STONE_NOISE } from './stones.ts';
import { GROUND_TINT, groundBase, groundUniforms } from './surface.ts';

/** The shape brings `stoneOwn` (its own place, in units of its grain) and `stoneKind` (a number of the rock's, how dusty, metres over
 *  its foot, how hollow). Copies within `eye.w` metres of `eye` are drawn by the finer of two such materials, the others by the coarser. */
export function rockMaterial(near: { eye: { value: THREE.Vector4 }; fine: boolean }): THREE.MeshStandardMaterial {
  const m = new THREE.MeshStandardMaterial({ roughness: 0.88, metalness: 0 }); m.name = near.fine ? 'look ground strewn near' : 'look ground strewn';
  m.onBeforeCompile = (shader) => {
    const { uGroundColour, uGroundField, uGroundRegion, uGroundOwn, uGroundMore, uGroundDust } = groundUniforms; Object.assign(shader.uniforms, { uGroundColour, uGroundField, uGroundRegion, uGroundOwn, uGroundMore, uGroundBase: groundBase, uGroundDust, uStoneNear: near.eye });
    shader.vertexShader = shader.vertexShader.replace('#include <common>', `#include <common>\nuniform vec4 uStoneNear; varying vec3 vStoneOwn; varying vec2 vStoneKind, vStoneAt; varying vec3 vStoneHigh; attribute vec3 stoneOwn; attribute vec4 stoneKind;`);
    shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>
vStoneOwn = stoneOwn; vStoneKind = stoneKind.xy; vStoneHigh = vec3( stoneKind.zw, 0.0 );
#ifdef USE_INSTANCING
vStoneHigh.z = 1.0; // one of a field of them: it lies in the open
vStoneAt = ( modelMatrix * instanceMatrix * vec4( position, 1.0 ) ).xz;
vStoneKind = fract( vStoneKind + instanceMatrix[ 3 ].xz * 7.31 );
if ( distance( uStoneNear.xyz, ( modelMatrix * vec4( instanceMatrix[ 3 ].xyz, 1.0 ) ).xyz ) ${near.fine ? '>=' : '<'} uStoneNear.w ) transformed *= 0.0;
#else
vStoneAt = ( modelMatrix * vec4( position, 1.0 ) ).xz;
#endif`)
      .replace('#include <color_vertex>', '#include <color_vertex>\nvColor.rgb = color.rgb;'); // of this stone, not of the drawing it stands for
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>
varying vec3 vStoneOwn; varying vec2 vStoneKind, vStoneAt; varying vec3 vStoneHigh;
uniform vec3 uGroundDust; uniform sampler2D uGroundColour, uGroundField; uniform vec4 uGroundRegion, uGroundOwn, uGroundMore; uniform float uGroundBase;
${GROUND_TINT}
/** The dust here is that of the ground here: red on what lies in red soil, tan out in the open; and how high the ground lies. */
float stoneLand = -30000.0; // the land's height here
vec3 stoneDust() {
  vec2 at = ( vStoneAt - uGroundRegion.xy ) * uGroundRegion.z + 0.5; vec4 own = texture2D( uGroundColour, at ); float tended = texture2D( uGroundField, at ).a;
  if ( uGroundRegion.w <= 0.0 || max( abs( at.x - 0.5 ), abs( at.y - 0.5 ) ) > 0.5 || own.a < -20000.0 ) return uGroundDust; stoneLand = own.a + uGroundBase;
  return groundTint( uGroundDust, own.rgb, mix( uGroundOwn.x, uGroundOwn.y, tended ) );
}
// noise on a turned lattice: its squares lie with no edge of the stone and no line of the screen
const mat3 STONE_TURN = mat3( 0.36, 0.48, -0.80, -0.80, 0.60, 0.00, 0.48, 0.64, 0.60 );
${STONE_NOISE}vec4 stoneAt( vec3 p, vec3 by, float off ) { vec4 n = stoneNoise( STONE_TURN * ( p * by ) + off ); n.yzw = ( n.yzw * STONE_TURN ) * by; return n; }
/** How deep the stone's skin lies here, and its slope: a grain of a centimetre at most, on a few stones the bubbles of lava, and on
 *  what lies as rock the hollows and beds of its break. Each goes before it is smaller than two points of the screen. */
vec4 stoneSkin( vec3 p, float px ) {
  // the skin of a break: broad unevenness, the stone's own beds, tipped as it lies and strong in one place and worn away in another,
  // then grain and grit; each ends where the picture could no longer show it, the beds long before, or from far a stone is striped like wood
  vec4 skin = vec4( 0.30, 0.0, 0.0, 0.0 ); float torn = 0.35 + 0.65 * smoothstep( 0.35, 0.65, stoneNoise( STONE_TURN * p * 0.45 + 17.0 ).x );
  float show = smoothstep( 0.45, 0.20, px * 2.1 ); vec3 bent = p; if ( show > 0.0 ) { vec4 n = stoneAt( p, vec3( 2.1 ), 0.0 ); bent += 0.02 * n.yzw; skin += 0.22 * show * torn * ( n - vec4( 0.5, 0.0, 0.0, 0.0 ) ); }
  float fine = 0.15 + 0.85 * smoothstep( 0.38, 0.66, stoneNoise( STONE_TURN * p * 0.9 + 61.0 ).x ), dip = 6.283 * vStoneKind.y, clay = 1.0 - vStoneHigh.z; vec2 tip = 0.45 * vStoneHigh.z * vec2( cos( dip ), sin( dip ) );
  vec3 bed = vec3( p.x, p.y + dot( tip, p.xz ), p.z ); // one that lies singly is worn clay: lumps and pits, no beds
  show = smoothstep( 0.16, 0.045, px * 4.2 ); if ( show > 0.0 ) { vec4 n = stoneAt( bed, mix( vec3( 0.8, 4.2, 0.8 ), vec3( 3.1 ), clay ), 71.0 ); float t = clamp( ( n.x - 0.36 ) / 0.28, 0.0, 1.0 ); n.yw += n.z * tip; skin += 0.24 * show * torn * vec4( t * t * ( 3.0 - 2.0 * t ) - 0.5, 4.8 * t * ( 1.0 - t ) / 0.28 * n.yzw ); }
  show = smoothstep( 0.22, 0.08, px * 12.0 ); if ( show > 0.0 ) { vec4 n = stoneAt( bed, mix( vec3( 2.0, 12.0, 2.0 ), vec3( 7.0 ), clay ), 73.0 ); n.yw += n.z * tip; skin += 0.27 * show * fine * ( n - vec4( 0.5, 0.0, 0.0, 0.0 ) ); }
  show = smoothstep( 0.45, 0.20, px * 13.0 ); if ( show > 0.0 ) skin += ( 0.15 - 0.06 * fine ) * show * ( stoneAt( p, vec3( 13.0 ), 3.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
  if ( vStoneHigh.z > 0.5 ) skin += 0.35 * ( stoneAt( p, vec3( 4.0 ), 0.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) ) + 0.9 * ( stoneAt( p, vec3( 0.75 ), 9.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) ) + 0.55 * smoothstep( 0.16, 0.05, px ) * ( stoneAt( bent, vec3( 0.9, 5.0, 0.9 ), 7.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) ); // in the open its beds are weathered out
  if ( clay > 0.5 ) { // coarse as a biscuit: knobs as broad as a hand, crumbs down to a finger's breadth, and here and there a pit
    skin += 0.50 * ( stoneAt( bent, vec3( 1.1 ), 31.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
    show = smoothstep( 0.45, 0.20, px * 2.7 ); if ( show > 0.0 ) skin += 0.42 * show * ( stoneAt( bent, vec3( 2.7 ), 37.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
    show = smoothstep( 0.60, 0.30, px * 6.1 ); if ( show > 0.0 ) skin += 0.34 * show * ( stoneAt( bent, vec3( 6.1 ), 41.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
    show = smoothstep( 0.45, 0.20, px * 1.9 ); if ( show > 0.0 ) { vec4 n = stoneAt( bent, vec3( 1.9 ), 43.0 ); float t = clamp( ( n.x - 0.66 ) / 0.30, 0.0, 1.0 ); skin -= 0.50 * show * torn * vec4( t * t * ( 3.0 - 2.0 * t ), 6.0 * t * ( 1.0 - t ) / 0.30 * n.yzw ); }
  }
  show = smoothstep( 0.45, 0.20, px * 29.0 ); if ( show > 0.0 ) skin += 0.12 * show * ( stoneAt( p, vec3( 29.0 ), 7.0 ) - vec4( 0.5, 0.0, 0.0, 0.0 ) );
  return skin; }`)
      .replace('#include <lights_fragment_end>', `#include <lights_fragment_end>
reflectedLight.indirectDiffuse *= 1.0 + stoneFromSand * ( 0.5 - 0.5 * inverseTransformDirection( normal, viewMatrix ).y ); // the sand before a rock is lit by the same sky, and sends it back in its own colour: most at the foot, and to what faces down
`)
      .replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>
vec3 stoneFromSand = vec3( 0.0 );
{
  vec3 p = vStoneOwn + vStoneKind.xyy * 13.0; float px = length( fwidth( vStoneOwn ) ), near = 1.0, face = inverseTransformDirection( normal, viewMatrix ).y; vec4 rise = stoneSkin( p, px ); float skin = rise.x;
  vec3 sx = dFdx( - vViewPosition ), sy = dFdy( - vViewPosition ), r1 = cross( sy, normal ), r2 = cross( normal, sx ); float det = dot( sx, r1 ), size = length( sx ) / max( 1e-5, length( dFdx( vStoneOwn ) ) );
  vec2 dh = vec2( dot( rise.yzw, dFdx( vStoneOwn ) ), dot( rise.yzw, dFdy( vStoneOwn ) ) ) * ( vStoneHigh.z > 0.5 ? 0.075 : 0.13 ) * size * near; vec3 grad = sign( det ) * ( dh.x * r1 + dh.y * r2 );
  vec3 bent = abs( det ) * normal - grad; if ( dot( bent, bent ) > 0.0 ) normal = normalize( bent ); // seen edge on there is nothing to lean
  // dark stone with a tone of its own; fine dust lies on what faces up, and rises from the ground
  float up = mix( face, inverseTransformDirection( normal, viewMatrix ).y, 0.15 );
  vec3 dust = stoneDust(); float high = stoneLand < -20000.0 ? vStoneHigh.x : cameraPosition.y - ( vec4( vViewPosition, 0.0 ) * viewMatrix ).y - stoneLand; // over the ground that lies here
  // dust lies where it can: on what faces up, in the cracks and creases, and blown against the foot. Its edge is ragged, as fine as the picture shows it
  float broad = stoneAt( p, vec3( 0.40 ), 21.0 ).x - 0.5, less = stoneAt( p, vec3( 1.3 ), 23.0 ).x - 0.5, low = 0.30 - skin;
  float torn = 0.5 * ( stoneNoise( p * 4.3 ).x - 0.5 ) * smoothstep( 0.45, 0.20, px * 4.3 ) + 0.5 * ( stoneNoise( p * 13.0 ).x - 0.5 ) * smoothstep( 0.45, 0.20, px * 13.0 ), much = 0.62 + 0.38 * vStoneKind.y, dusty;
  if ( vStoneHigh.z > 0.5 ) { // one of a field of them, out in the open: in soft passages too, and between its grains
    dusty = 0.6 * smoothstep( 0.18, 0.90, 0.9 * up + 0.60 * broad + ( 0.25 + 0.45 * smoothstep( 0.1, 0.6, up ) ) * less + 0.90 * low + 1.10 * vStoneHigh.y );
    dusty = much * max( dusty, smoothstep( 0.35, 0.90, up + ( stoneNoise( p * 5.0 ).x - 0.5 ) * 0.8 ) );
  } else {
    dusty = much * 0.75 * smoothstep( 0.10, 0.70, vStoneHigh.y + 0.6 * low + 0.6 * torn - 0.35 * up ); // the wind keeps its top bare; dust stays in its folds and under it
  }
  // sand blown against it, thinning upwards, in tongues; on one that lies singly only where the wind meets it
  float met = vStoneHigh.z > 0.5 ? 1.0 : smoothstep( -0.1, 0.8, - dot( inverseTransformDirection( normal, viewMatrix ).xz, uGroundMore.yz ) );
  float foot = 0.95 * ( 1.0 - smoothstep( 0.04, 0.12 + 0.28 * met, high + ( 0.25 + 0.75 * met ) * ( 0.46 * broad + 0.26 * less - 0.16 * low + ( vStoneHigh.z > 0.5 ? 0.0 : 0.30 * torn ) ) ) );
  if ( vStoneHigh.z < 0.5 ) { // sand has run up against worn clay in tongues, and lies as sand does: a low sun that strikes the stone only grazes it
    foot = max( foot, 0.92 * ( 1.0 - smoothstep( 0.02, 0.17, high + 0.30 * broad + 0.22 * less + 0.10 * torn ) ) );
    normal = normalize( mix( normal, normalize( ( viewMatrix * vec4( 0.0, 1.0, 0.0, 0.0 ) ).xyz ), 0.85 * foot ) );
  }
  stoneFromSand = 0.8 * exp( - max( 0.0, high ) / 0.7 ) * mix( vec3( 0.75 ), dust / max( 0.02, max( dust.r, max( dust.g, dust.b ) ) ), 0.55 );
  float field = vStoneHigh.z > 0.5 ? 1.0 : 0.4; // no stone has one colour; one seen from near is all but of one
  diffuseColor.rgb *= ( 1.0 + 0.45 * field * broad ) * mix( vec3( 1.0 ), vec3( 1.10, 0.97, 0.86 ), field * smoothstep( -0.1, 0.2, less + 0.6 * broad ) );
  if ( vStoneHigh.z > 0.5 ) diffuseColor.rgb *= clamp( 1.0 - 0.25 * max( 0.0, vStoneHigh.y ) - 0.40 * smoothstep( 0.55, 1.0, - vStoneHigh.y ) * ( 0.8 + 1.2 * less ), 0.5, 1.0 ); // worn edges are bare and dark
  else { // its crests pale; rust in its folds and pits, on what faces down, and up from the foot
    float rust = max( smoothstep( -0.05, 0.42, vStoneHigh.y - 0.32 * up + 0.45 * less ), max( 0.75 * smoothstep( 0.12, -0.35, skin ), 0.8 * ( 1.0 - smoothstep( 0.05, 0.50, high + 0.5 * broad + 0.35 * less ) ) ) );
    diffuseColor.rgb *= mix( vec3( 1.0 ), vec3( 0.47, 0.21, 0.11 ), rust ) * ( 1.0 + 0.25 * max( 0.0, - vStoneHigh.y ) );
  }
  diffuseColor.rgb *= mix( 1.0, clamp( 0.92 + 1.25 * ( skin - 0.30 ), 0.35, 1.35 ), near ); diffuseColor.rgb = mix( diffuseColor.rgb, dust, max( dusty * 0.8, foot ) );
  diffuseColor.rgb *= 1.0 - 0.28 * ( 1.0 - smoothstep( 0.05, 0.24, high + 0.16 * broad + 0.08 * less ) ); // where it stands little of the sky reaches it, as the ground before it
}`);
  };
  m.customProgramCacheKey = () => `look-ground-rock:${near.fine}`; return m;
}
