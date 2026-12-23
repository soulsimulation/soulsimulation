// #9942: the ground's shader text. Everything is worked out from the place in the world, so two meshes of ground that lie
// on one another (a floor over a plain) draw the same sand, and their border is where the colours mix, not where a mesh ends.
import * as THREE from 'three';
import { LAYER, SLOPE, TILE } from './detail.ts';

export const groundUniforms = {
  uGroundDetail: { value: null as THREE.Texture | null },
  uGroundColour: { value: null as THREE.Texture | null },
  uGroundField: { value: null as THREE.Texture | null },
  /** Middle x, z, one over the side, 1 when there is a map. */
  uGroundRegion: { value: new THREE.Vector4(0, 0, 1, 0) },
  /** Ripples, crust and clods, lumps, grains. */
  uGroundRelief: { value: new THREE.Vector4() },
  /** Mixed border in metres, dust gathered at things, damp, share of dark sand. */
  uGroundMix: { value: new THREE.Vector4() },
  /** Sparkle, the wind's direction, bedrock. */
  uGroundMore: { value: new THREE.Vector4() },
  uGroundSun: { value: new THREE.Vector3(0, 1, 0) },
  /** Fine bright dust, dark sand, bedrock: what the ground is made of. */
  uGroundDust: { value: new THREE.Color(1, 1, 1) },
  uGroundSand: { value: new THREE.Color(1, 1, 1) },
  uGroundRock: { value: new THREE.Color(1, 1, 1) },
  /** How much the mesh's own colour still tints them: open land, tended ground; and how far it takes over again far away. */
  uGroundOwn: { value: new THREE.Vector3(1, 1, 1) },
};
const f = (n: number) => n.toFixed(4), per = (tile: number) => f(1 / tile);
export const GROUND_PARS = /* glsl */`
precision highp sampler2DArray;
uniform sampler2DArray uGroundDetail; uniform sampler2D uGroundColour, uGroundField;
uniform vec4 uGroundRegion, uGroundRelief, uGroundMix, uGroundMore; uniform vec3 uGroundSun, uGroundDust, uGroundSand, uGroundRock; uniform vec3 uGroundOwn;
vec2 groundDx, groundDy;
/** One layer at a scale (tiles a metre), turned: xy its slope in the turned frame's own directions, turned back; zw as stored. */
vec4 groundAt( vec2 p, float scale, float layer, vec2 turn, vec2 off ) {
  mat2 m = mat2( turn.x, - turn.y, turn.y, turn.x );
  vec4 t = textureGrad( uGroundDetail, vec3( m * p * scale + off, layer ), m * groundDx * scale, m * groundDy * scale );
  t.xy = ( ( t.xy - 0.50196 ) * ${f(2 * SLOPE)} ) * m; return t;
}
float groundHash( vec2 p ) { vec3 q = fract( vec3( p.xyx ) * 0.1031 ); q += dot( q, q.yzx + 33.33 ); return fract( ( q.x + q.y ) * q.z ); }
float groundNoise( vec2 p ) { vec2 i = floor( p ), t = p - i, u = t * t * t * ( t * ( t * 6.0 - 15.0 ) + 10.0 ); return mix( mix( groundHash( i ), groundHash( i + vec2( 1.0, 0.0 ) ), u.x ), mix( groundHash( i + vec2( 0.0, 1.0 ) ), groundHash( i + vec2( 1.0 ) ), u.x ), u.y ); }
/** Smooth noise and how it rises: value, d/dx, d/dy. */
vec3 groundRise( vec2 p ) {
  vec2 i = floor( p ), t = p - i, u = t * t * t * ( t * ( t * 6.0 - 15.0 ) + 10.0 ), v = 30.0 * t * t * ( t * ( t - 2.0 ) + 1.0 );
  float a = groundHash( i ), b = groundHash( i + vec2( 1.0, 0.0 ) ), c = groundHash( i + vec2( 0.0, 1.0 ) ), d = groundHash( i + vec2( 1.0 ) ), k = a - b - c + d;
  return vec3( a + ( b - a ) * u.x + ( c - a ) * u.y + k * u.x * u.y, v * ( vec2( b - a, c - a ) + k * u.yx ) );
}
/** A material tinted by the ground's own colour, as bright as it was. */
vec3 groundTint( vec3 what, vec3 own, float share ) { const vec3 k = vec3( 0.2126, 0.7152, 0.0722 ); return mix( what, own * dot( what, k ) / max( dot( own, k ), 0.02 ), share ); }
/** The four stored slow changes. */
vec4 groundRaw( vec2 p, float scale, vec2 turn ) { mat2 m = mat2( turn.x, - turn.y, turn.y, turn.x ); return textureGrad( uGroundDetail, vec3( m * p * scale, ${f(LAYER.soft)} ), m * groundDx * scale, m * groundDy * scale ); }
/** A slow change over the land, 0 to 1; worked out, not stored: a stored one has too few steps to bend ripples by. */
float groundSoft( vec2 p, float metres, vec2 off ) { p = p / metres * 2.6 + off * 17.0 + 400.0; return 0.68 * groundNoise( p ) + 0.32 * groundNoise( p.yx * 2.17 + 31.0 ); }
`;
/** The mesh's own colour, before the page's surface detail speckles it. */
export const GROUND_OWN = 'vec3 groundOwn = diffuseColor.rgb;';
/** After the page's own surface detail, which it replaces: colour, normal and roughness of ground. */
export const GROUND_MAIN = /* glsl */`
float groundSparkle = 0.0;
{
  vec3 gP = vEdenNightWorld; vec2 gp = gP.xz; float gFar = length( vViewPosition );
  groundDx = dFdx( gp ); groundDy = dFdy( gp );
  float gPixel = max( length( groundDx ), length( groundDy ) );
  vec3 gN = inverseTransformDirection( nonPerturbedNormal, viewMatrix ); if ( gN.y < 0.0 ) gN = - gN;
  vec2 wind = uGroundMore.yz;
  // slow changes over the land: 90, 27 and 8 metres
  float gA = groundSoft( gp, 93.0, vec2( 0.0 ) ), gB = groundSoft( gp, 27.0, vec2( 0.37, 0.61 ) );
  // and stored ones, a cell of which is 4 metres, 21 metres and less than one
  vec4 soft = groundRaw( gp, 1.0 / 81.0, vec2( 0.8829, 0.4695 ) ), softer = groundRaw( gp, 1.0 / 430.0, vec2( 0.6157, -0.7880 ) ), fine = vec4( 0.5 );
  if ( gPixel < 0.35 ) fine = groundRaw( gp, 1.0 / 17.7, vec2( 0.9272, -0.3746 ) );
  float gC = soft.x, gD = fine.x;

  // what stands here, and which ground this is; the border is carried off by the wind, in tongues and then grain by grain
  vec2 gUv = ( gp - uGroundRegion.xy ) * uGroundRegion.z + 0.5, gIn = smoothstep( 0.5, 0.46, abs( gUv - 0.5 ) ); float gMap = uGroundRegion.w * gIn.x * gIn.y;
  vec4 lumps = vec4( 0.0, 0.0, 0.45, 0.25 ), lumps2 = lumps, grains = vec4( 0.0, 0.0, 0.40, 0.25 );
  if ( gPixel < 0.20 ) lumps = groundAt( gp, ${per(TILE.lumps)}, ${f(LAYER.lumps)}, vec2( 0.8910, 0.4540 ), vec2( 0.0 ) );
  if ( gPixel < 0.50 ) lumps2 = groundAt( gp, ${per(TILE.lumps * 2.63)}, ${f(LAYER.lumps)}, vec2( 0.2079, -0.9781 ), vec2( 0.31, 0.77 ) );
  if ( gPixel < 0.03 ) grains = groundAt( gp, ${per(TILE.grains)}, ${f(LAYER.grains)}, vec2( 0.9613, -0.2756 ), vec2( 0.0 ) );
  vec4 field = vec4( 0.0 ); vec3 gBase = groundOwn; float tended = 0.0;
  if ( gMap > 0.0 ) {
    field = texture2D( uGroundField, gUv ) * gMap;
    vec2 loose = vec2( gC - 0.5, soft.w - 0.5 ) * 3.2 + ( vec2( lumps2.z, lumps.z ) - 0.5 ) * 0.9 + ( vec2( grains.w, lumps.w ) - 0.5 ) * 0.22, there = gUv + loose * uGroundMix.x * uGroundRegion.z;
    vec4 other = texture2D( uGroundColour, there ); tended = texture2D( uGroundField, there ).a * gMap;
    gBase = mix( gBase, other.rgb, gMap * step( -20000.0, other.a ) );
  }
  float gather = smoothstep( 0.10, 0.70, field.g ), damp = clamp( smoothstep( 0.03, 0.22, field.b * ( 0.7 + 0.6 * lumps2.z ) + ( gD - 0.5 ) * 0.10 ) * uGroundMix.z, 0.0, 1.0 );
  float steep = smoothstep( 0.96, 0.86, gN.y ), wild = 1.0 - tended;
  mat2 toWind = mat2( wind.x, - wind.y, wind.y, wind.x ); vec2 inWind = toWind * gp;

  // low humps and hollows of two to nine metres that a low sun draws out
  vec3 hump = groundRise( gp / 9.0 + 71.0 ), hump2 = groundRise( gp.yx / 2.7 + 17.0 );
  float hollow = 1.0 - ( hump.x * 0.65 + hump2.x * 0.35 );
  vec2 gS = ( hump.yz * 0.40 / 9.0 + hump2.zy * 0.10 / 2.7 ) * uGroundRelief.z * mix( 0.35, 1.0, wild );

  // bedrock: flat pale slabs of which the sand leaves the higher parts bare
  vec4 rock = vec4( 0.0 ); float bare = uGroundMore.w * wild * ( 1.0 - gather ) * smoothstep( 650.0, 160.0, gFar ) * smoothstep( 0.62, 0.78, gB * 0.42 + soft.y * 0.58 ), rocky = 0.0;
  if ( bare > 0.0 ) { rock = groundAt( gp, ${per(TILE.bedrock)}, ${f(LAYER.bedrock)}, vec2( 0.8480, 0.5299 ), vec2( 0.0 ) ); rocky = smoothstep( 0.0, 0.16, rock.z - 1.04 + 0.90 * bare - 0.55 * ( lumps2.z - 0.45 ) - 0.25 * ( gD - 0.5 ) ); }

  // where the wind has packed the ground, broken it into plates and clods, or left loose sand
  float packed_ = smoothstep( 0.50, 0.64, gA * 0.25 + gC * 0.40 + gD * 0.35 ), loose_ = ( 1.0 - packed_ ) * ( 1.0 - damp ) * ( 1.0 - 0.75 * gather ) * ( 1.0 - rocky ) * ( 1.0 - 0.8 * bare ) * wild;

  // two sizes of ripples: in fields with ragged ends, bent round slopes and things
  vec2 q = inWind; q.x += ( gB - 0.5 ) * 2.4 + ( gC - 0.5 ) * 0.36 + ( gD - 0.5 ) * 0.05 + gP.y * 0.9 + field.g * 0.8; q.y += ( gA - 0.5 ) * 9.0;
  groundDx = toWind * groundDx; groundDy = toWind * groundDy;
  vec4 small = vec4( 0.0, 0.0, 0.45, 0.5 ), small2 = small;
  if ( gPixel < 0.16 ) { small = groundAt( q, ${per(TILE.ripples)}, ${f(LAYER.ripples)}, vec2( 1.0, 0.0 ), vec2( 0.0 ) ); small2 = groundAt( q, ${per(TILE.ripples * 1.71)}, ${f(LAYER.ripples)}, vec2( 0.9781, 0.2079 ), vec2( 0.4, 0.2 ) ); }
  vec4 large = groundAt( q, ${per(TILE.ripples * 17)}, ${f(LAYER.ripples)}, vec2( 0.9903, -0.1392 ), vec2( 0.15, 0.55 ) );
  groundDx = groundDx * toWind; groundDy = groundDy * toWind;
  vec4 ripple = mix( small, small2, smoothstep( 0.46, 0.54, gC ) );
  float swell = uGroundRelief.x * loose_ * smoothstep( 0.47, 0.60, gA * 0.45 + softer.x * 0.55 );
  float rippled = uGroundRelief.x * loose_ * smoothstep( 0.46, 0.66, soft.z * 0.6 + gD * 0.25 + ripple.w * 0.15 + 0.10 * swell ) * mix( 1.0, 0.35 + 0.65 * smoothstep( 0.75, 0.35, large.z ), swell );
  gS += ( ripple.xy * rippled * 0.85 + large.xy * swell * 0.95 ) * toWind;

  // thin crust, broken into low plates and clods; on tended ground the furrows of a rake
  float crusted = uGroundRelief.y * packed_ * wild * ( 1.0 - gather ) * ( 1.0 - rocky ) * ( 1.0 - steep ); vec4 crust = vec4( 0.0 );
  if ( crusted > 0.01 ) { crust = groundAt( gp, ${per(TILE.crust)}, ${f(LAYER.crust)}, vec2( 0.7431, 0.6691 ), vec2( 0.0 ) ); crusted *= smoothstep( 0.40, 0.62, lumps2.z * 0.5 + gD * 0.5 ); gS += crust.xy * crusted * 0.9; }
  float raked = 0.0;
  if ( tended > 0.01 ) {
    float way = ( gB - 0.5 ) * 2.6 + 0.6; vec2 along = vec2( cos( way ), sin( way ) ); float line = dot( gp, vec2( - along.y, along.x ) ) * 7.5 + ( gD - 0.5 ) * 1.1 + ( lumps.z - 0.5 ) * 0.5;
    raked = tended * ( 1.0 - damp ) * ( 1.0 - gather ) * smoothstep( 0.45, 0.56, gC * 0.6 + gD * 0.4 ) * smoothstep( 0.030, 0.012, gPixel ) * ( 0.45 + 0.55 * lumps2.z );
    gS += vec2( - along.y, along.x ) * cos( line * 6.2832 ) * 0.32 * raked;
  }
  float settled = uGroundRelief.z * ( 1.0 - 0.55 * gather ) * mix( 0.62, 1.0, 1.0 - loose_ ) * ( 1.0 - 0.75 * rocky );
  gS += lumps.xy * 0.58 * settled + lumps2.xy * 0.60 * settled + grains.xy * 0.55 * uGroundRelief.w * ( 1.0 - 0.6 * damp ) * ( 1.0 - 0.7 * rocky );
  gS = mix( gS, rock.xy * 0.95 + gS * 0.35, rocky );
  vec3 gBent = normalize( gN - ( vec3( gS.x, 0.0, gS.y ) - gN * dot( vec3( gS.x, 0.0, gS.y ), gN ) ) );
  normal = normalize( ( viewMatrix * vec4( gBent, 0.0 ) ).xyz );

  // two materials lie over each other. The wind sorts dark coarse sand out into streaks, onto crests and the sides that
  // face it; fine bright dust settles behind them, in hollows and against things, down to the single grain
  vec3 gOwn = gBase; float ownShare = mix( uGroundOwn.x, uGroundOwn.y, tended );
  vec3 dust = groundTint( uGroundDust, gOwn, ownShare ), dark = groundTint( uGroundSand, gOwn, ownShare * 0.6 );
  groundDx = toWind * groundDx * vec2( 0.16, 1.0 ); groundDy = toWind * groundDy * vec2( 0.16, 1.0 );
  float streak = groundRaw( vec2( inWind.x * 0.16 + ( gA - 0.5 ) * 9.0, inWind.y + ( gB - 0.5 ) * 6.0 + ( gD - 0.5 ) * 0.9 ), 1.0 / 115.0, vec2( 1.0, 0.0 ) ).y, wisp = 0.5;
  if ( gPixel < 0.35 ) wisp = groundRaw( vec2( inWind.x * 0.16, inWind.y + ( gC - 0.5 ) * 1.4 ), 1.0 / 14.6, vec2( 1.0, 0.0 ) ).z;
  float facing = clamp( - dot( gS, wind ) * 1.6, -1.0, 1.0 ); // a slope that rises with the wind faces it
  float gWay = smoothstep( 1200.0, 120.0, gFar ), wide = softer.y * 0.6 + softer.z * 0.4;
  float share = 0.36 + ( streak - 0.5 ) * 1.15 * gWay + ( gB - 0.5 ) * 0.55 * gWay + ( wide - 0.5 ) * 0.9 + ( wisp - 0.5 ) * 0.65 * gWay - ( hollow - 0.5 ) * 0.55 - facing * 0.10
    + ( large.z - 0.45 ) * 0.75 * swell + ( ripple.z - 0.45 ) * 0.42 * rippled - ( lumps2.z < 0.45 ? 0.10 : 0.0 ) * settled;
  share = mix( share, 0.46 + ( gC - 0.5 ) * 0.7 + ( gB - 0.5 ) * 0.4 + ( wisp - 0.5 ) * 0.45 + ( lumps.z - 0.5 ) * 0.35, tended );
  share -= 0.60 * gather * uGroundMix.y + 0.14 * crusted * crust.w;
  #ifdef GROUND_TAIL
  share -= 0.30;
  #endif
  float gGrain = grains.w > 0.5 ? grains.w * 2.0 - 1.0 : 0.5, gSee = smoothstep( 0.010, 0.0025, gPixel ); // single grains, while they can be seen
  float gDark = clamp( uGroundMix.w * smoothstep( 0.14, 0.92, share + ( grains.w - 0.5 ) * 0.55 * gSee + ( lumps.z - 0.5 ) * 0.16 ), 0.0, 0.92 );
  gBase = mix( dust, dark, gDark );
  // dust is not one colour either: redder and paler places, metres wide
  gBase *= mix( vec3( 1.0 ), mix( vec3( 0.93, 0.98, 1.08 ), vec3( 1.09, 1.0, 0.89 ), smoothstep( 0.32, 0.68, gA * 0.35 + gC * 0.3 + gD * 0.35 ) ), 0.8 );

  float gLight = 1.0;
  gLight *= 1.0 + 0.14 * ( ripple.z - 0.42 ) * rippled;
  gLight *= ( 1.0 + 0.30 * ( lumps.z - 0.45 ) * settled ) * ( 1.0 + 0.34 * ( lumps2.z - 0.45 ) * settled ) * ( 1.0 + 0.16 * ( hump.x - 0.5 ) );
  gLight *= mix( 1.0, ( 0.80 + 0.50 * grains.z ) * ( 0.72 + 0.58 * gGrain ), uGroundRelief.w * 0.9 * ( 1.0 - 0.6 * rocky ) );
  float gGrit = lumps.w > 0.5 ? lumps.w * 2.0 - 1.0 : -1.0; // grit: chips of dark stone, a few pale
  if ( gGrit >= 0.0 ) gBase = mix( gBase, mix( uGroundSand * ( 0.62 + 0.5 * fine.z ), dust, 0.18 + 0.5 * fine.w ), smoothstep( 0.0, 0.16, gGrit ) * 0.75 * min( 1.0, settled * 1.4 ) * ( 1.0 - 0.7 * gather ) );
  gBase = mix( gBase, mix( dust, uGroundRock, 0.45 ) * ( 0.88 + 0.3 * crust.z ), crusted * crust.w * 0.55 );
  if ( rocky > 0.0 ) { // stone: beds of slightly different tone, dust in its joints and on its flat top
    vec3 stone = mix( groundTint( uGroundRock, gOwn, uGroundOwn.x * 0.4 ), dust, 0.35 ) * ( 0.72 + 0.44 * rock.w ) * ( 0.90 + 0.22 * grains.z );
    float dusty = smoothstep( 0.34, 0.70, gD * 0.4 + lumps.z * 0.35 + ( 1.0 - rock.z ) * 0.5 );
    gBase = mix( gBase, mix( stone, dust, 0.72 * dusty ), rocky ); gLight = mix( gLight, 1.0, 0.6 * rocky ); gLight *= mix( 1.0, 0.55 + 0.45 * smoothstep( 0.0, 0.35, rocky ), step( 0.001, rocky ) * ( 1.0 - rocky ) );
  }
  gBase *= gLight; gBase = mix( gBase, gBase * vec3( 0.42, 0.37, 0.36 ), damp );
  // the land goes on in a mesh and a picture that this does not reach: far off it is the page's own colour again
  diffuseColor.rgb = mix( gBase, groundOwn, uGroundOwn.z * smoothstep( 350.0, 1500.0, gFar ) );
  roughnessFactor = mix( mix( 0.96, 0.84, gDark ), 0.62, damp * smoothstep( 0.3, 0.7, 1.0 - lumps.z * 0.5 ) );

  // a few grains are little mirrors: each faces its own way and flashes when the sun, the grain and the eye line up
  float gNear = smoothstep( 0.012, 0.002, gPixel ) * uGroundMore.x * ( 1.0 - damp ) * ( 0.25 + 0.75 * gDark );
  if ( gNear > 0.0 ) {
    vec2 cell = floor( gp * 260.0 ); vec3 r = fract( sin( vec3( dot( cell, vec2( 127.1, 311.7 ) ), dot( cell, vec2( 269.5, 183.3 ) ), dot( cell, vec2( 419.2, 371.9 ) ) ) ) * 43758.5453 );
    vec3 facet = normalize( vec3( r.x - 0.5, 0.55, r.y - 0.5 ) ), half_ = normalize( uGroundSun + normalize( cameraPosition - gP ) );
    groundSparkle = gNear * step( 0.93, r.z ) * ( 0.3 + 0.7 * fract( r.z * 57.0 ) ) * smoothstep( 0.3, 0.7, gC ) * smoothstep( 0.972, 0.996, dot( facet, half_ ) );
  }
}`;
/** With the sun's share of light known (shadows and all), the flashing grains. */
export const GROUND_LIT = 'reflectedLight.directSpecular += groundSparkle * reflectedLight.directDiffuse / max( vec3( 0.02 ), diffuseColor.rgb ) * 2.2;';
