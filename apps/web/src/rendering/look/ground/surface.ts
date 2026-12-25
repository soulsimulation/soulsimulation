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
  /** Over how many metres two grounds run into each other, dust gathered at things, relief left under a low sun, share of dark sand. */
  uGroundMix: { value: new THREE.Vector4() },
  /** Of a dry lake bed: its mud split into plates, damp places, places trodden smooth; and, of any ground, how far its own colour is what it is made of. */
  uGroundDry: { value: new THREE.Vector4() },
  /** Sparkle, the wind's direction, bedrock. */
  uGroundMore: { value: new THREE.Vector4() },
  /** The land's slow parts, seen from above: loose sand, bedrock, dark sand, rubble; on a lake bed, where feet go. */
  uGroundLand: { value: null as THREE.Texture | null },
  /** The same for the wide land around, coarse. */
  uGroundFar: { value: null as THREE.Texture | null },
  /** Its middle. */
  uGroundFarAt: { value: new THREE.Vector2() },
  /** How ripples bend, and the slope of low humps. */
  uGroundBend: { value: null as THREE.Texture | null },
  /** 1; larger: every layer goes at a shorter distance, as if pixels were that much larger. */
  uGroundCoarse: { value: 1 },
  uGroundSun: { value: new THREE.Vector3(0, 1, 0) },
  /** Fine bright dust, dark sand, bedrock: what the ground is made of. */
  uGroundDust: { value: new THREE.Color(1, 1, 1) },
  uGroundSand: { value: new THREE.Color(1, 1, 1) },
  uGroundRock: { value: new THREE.Color(1, 1, 1) },
  /** How much the mesh's own colour still tints them: open land, tended ground; and how far it takes over again far away;
   *  and how light tended ground is beside open land. */
  uGroundOwn: { value: new THREE.Vector4(1, 1, 1, 1) },
};
/** Metres: side of the wide land that is laid out coarsely. */
export const FAR = 4096;
const f = (n: number) => n.toFixed(4), per = (tile: number) => f(1 / tile);
/** Reading the stored detail. */
export const GROUND_READ = /* glsl */`
precision highp sampler2DArray;
uniform sampler2DArray uGroundDetail;
vec2 groundDx, groundDy;
/** One layer at a scale (tiles a metre), turned: xy its slope in the turned frame's own directions, turned back; zw as stored. */
vec4 groundAt( vec2 p, float scale, float layer, vec2 turn, vec2 off ) {
  mat2 m = mat2( turn.x, - turn.y, turn.y, turn.x );
  vec4 t = textureGrad( uGroundDetail, vec3( m * p * scale + off, layer ), m * groundDx * scale, m * groundDy * scale );
  t.xy = ( ( t.xy - 0.50196 ) * ${f(2 * SLOPE)} ) * m; return t;
}
/** The four stored slow changes. */
vec4 groundRaw( vec2 p, float scale, vec2 turn ) { mat2 m = mat2( turn.x, - turn.y, turn.y, turn.x ); return textureGrad( uGroundDetail, vec3( m * p * scale, ${f(LAYER.soft)} ), m * groundDx * scale, m * groundDy * scale ); }
`;
/** How the land is laid out, for drawing it from above (map.ts): all that is slow is worked out there, once. */
export const GROUND_LAYOUT = GROUND_READ + /* glsl */`
float groundHash( vec2 p ) { vec3 q = fract( vec3( p.xyx ) * 0.1031 ); q += dot( q, q.yzx + 33.33 ); return fract( ( q.x + q.y ) * q.z ); }
float groundNoise( vec2 p ) { vec2 i = floor( p ), t = p - i, u = t * t * t * ( t * ( t * 6.0 - 15.0 ) + 10.0 ); return mix( mix( groundHash( i ), groundHash( i + vec2( 1.0, 0.0 ) ), u.x ), mix( groundHash( i + vec2( 0.0, 1.0 ) ), groundHash( i + vec2( 1.0 ) ), u.x ), u.y ); }
/** Smooth noise and how it rises: value, d/dx, d/dy. */
vec3 groundRise( vec2 p ) {
  vec2 i = floor( p ), t = p - i, u = t * t * t * ( t * ( t * 6.0 - 15.0 ) + 10.0 ), v = 30.0 * t * t * ( t * ( t - 2.0 ) + 1.0 );
  float a = groundHash( i ), b = groundHash( i + vec2( 1.0, 0.0 ) ), c = groundHash( i + vec2( 0.0, 1.0 ) ), d = groundHash( i + vec2( 1.0 ) ), k = a - b - c + d;
  return vec3( a + ( b - a ) * u.x + ( c - a ) * u.y + k * u.x * u.y, v * ( vec2( b - a, c - a ) + k * u.yx ) );
}
/** A slow change over the land, 0 to 1; worked out, not stored: a stored one has too few steps to bend ripples by. */
float groundSoft( vec2 p, float metres, vec2 off ) { p = p / metres * 2.6 + off * 17.0 + 400.0; return 0.68 * groundNoise( p ) + 0.32 * groundNoise( p.yx * 2.17 + 31.0 ); }
/** How the land is laid out: loose sand, bedrock, dark sand (all before their edges are drawn), rubble. lee: where the wind
 *  drops sand (map.ts). */
vec4 groundLand( vec2 gp, vec2 wind, vec2 lee ) {
  mat2 toWind = mat2( wind.x, - wind.y, wind.y, wind.x ); vec2 inWind = toWind * gp, ox = groundDx, oy = groundDy;
  vec4 softer = groundRaw( gp, 1.0 / 430.0, vec2( 0.6157, -0.7880 ) ), soft = groundRaw( gp, 1.0 / 81.0, vec2( 0.8829, 0.4695 ) );
  float hollow = 1.0 - groundRise( gp / 9.0 + 71.0 ).x;
  float dune = softer.x * 0.62 + soft.z * 0.32 + ( lee.g - 0.5 ) * 0.5 + ( hollow - 0.5 ) * 0.12 + 0.24 * lee.r, bare = softer.y * 0.55 + soft.y * 0.45 - ( hollow - 0.5 ) * 0.12;
  // dark sand in long tails, no two of a length: a slow change drawn out along the wind, at two sizes
  vec2 bent = vec2( inWind.x + ( soft.x - 0.5 ) * 9.0, inWind.y + ( softer.w - 0.5 ) * 26.0 + ( soft.w - 0.5 ) * 3.0 ); vec2 dx = toWind * ox, dy = toWind * oy;
  groundDx = dx * vec2( 0.11, 1.0 ); groundDy = dy * vec2( 0.11, 1.0 ); float broad = groundRaw( bent * vec2( 0.11, 1.0 ), 1.0 / 190.0, vec2( 1.0, 0.0 ) ).y;
  groundDx = dx * vec2( 0.17, 1.0 ); groundDy = dy * vec2( 0.17, 1.0 ); float narrow = groundRaw( bent * vec2( 0.17, 1.0 ), 1.0 / 47.0, vec2( 1.0, 0.0 ) ).x;
  groundDx = ox; groundDy = oy;
  float tail = max( smoothstep( 0.50, 0.86, broad + ( softer.z - 0.5 ) * 0.6 + ( soft.y - 0.5 ) * 0.22 ), 0.8 * smoothstep( 0.54, 0.88, narrow + ( softer.z - 0.5 ) * 0.5 + ( soft.w - 0.5 ) * 0.3 ) );
  return vec4( dune, bare, tail, soft.z * 0.55 + softer.z * 0.45 );
}
/** How ripples bend here (metres along and across the wind), and how the humps of some nine metres slope. */
vec4 groundBend( vec2 gp ) { return vec4( ( groundSoft( gp, 19.0, vec2( 0.37, 0.61 ) ) - 0.5 ) * 2.8, ( groundSoft( gp, 61.0, vec2( 0.0 ) ) - 0.5 ) * 9.0, groundRise( gp / 9.0 + 71.0 ).yz * 0.05 ); }
`;
/** A share of the page's own hue at a colour's own brightness. */
export const GROUND_TINT = /* glsl */`vec3 groundTint( vec3 what, vec3 own, float share ) { const vec3 k = vec3( 0.2126, 0.7152, 0.0722 ); return mix( what, own * dot( what, k ) / max( dot( own, k ), 0.02 ), share ); }`;
export const GROUND_PARS = GROUND_READ + /* glsl */`
uniform sampler2D uGroundColour, uGroundField, uGroundLand, uGroundFar, uGroundBend;
uniform vec4 uGroundRegion, uGroundRelief, uGroundMix, uGroundMore; uniform vec3 uGroundSun, uGroundDust, uGroundSand, uGroundRock; uniform vec4 uGroundOwn; uniform vec2 uGroundFarAt; uniform float uGroundCoarse; uniform vec4 uGroundDry;
#ifdef GROUND_TRACK
varying vec3 vGroundAcross;
#endif
/** A material tinted by the ground's own colour, as bright as it was. */
${GROUND_TINT}
/** With "self" the ground is made of the mesh's own colour, and a colour here says what dust, sand and rock are beside it. */
vec3 groundMade( vec3 what, vec3 own, float share ) { return mix( groundTint( what, own, share ), own * what, uGroundDry.w ); }
`;
/** The mesh's own colour, before the page's surface detail speckles it. */
export const GROUND_OWN = 'vec3 groundOwn = diffuseColor.rgb;';
/** After the page's own surface detail, which it replaces: colour, normal and roughness of ground. What is smaller than a
 *  pixel is neither read nor drawn: every layer fades by its size on the screen, so far land costs little and is still. */
export const GROUND_MAIN = /* glsl */`
float groundSparkle = 0.0, groundTouch = 0.0;
{
  vec3 gP = vEdenNightWorld; vec2 gp = gP.xz; float gFar = length( vViewPosition );
  groundDx = dFdx( gp ); groundDy = dFdy( gp );
  float gPixel = max( length( groundDx ), length( groundDy ) ) * uGroundCoarse;
  #define SEEN( size ) smoothstep( size, 0.45 * size, gPixel )
  vec3 gN = inverseTransformDirection( nonPerturbedNormal, viewMatrix ); if ( gN.y < 0.0 ) gN = - gN;
  vec2 wind = uGroundMore.yz; mat2 toWind = mat2( wind.x, - wind.y, wind.y, wind.x ); vec2 inWind = toWind * gp;
  // slow changes over the land, stored: a cell of them is 4 metres and less than one
  vec4 soft = groundRaw( gp, 1.0 / 81.0, vec2( 0.8829, 0.4695 ) ), fine = vec4( 0.5 );
  float nearF = SEEN( 0.40 ); if ( nearF > 0.0 ) fine = mix( fine, groundRaw( gp, 1.0 / 17.7, vec2( 0.9272, -0.3746 ) ), nearF );

  vec4 lumps = vec4( 0.0, 0.0, 0.45, 0.25 ), lumps2 = lumps, grains = vec4( 0.0, 0.0, 0.40, 0.25 );
  float seen = SEEN( 0.12 ); if ( seen > 0.0 ) lumps = mix( lumps, groundAt( gp, ${per(TILE.lumps)}, ${f(LAYER.lumps)}, vec2( 0.8910, 0.4540 ), vec2( 0.0 ) ), seen );
  seen = SEEN( 0.45 ); if ( seen > 0.0 ) lumps2 = mix( lumps2, groundAt( gp, ${per(TILE.lumps * 2.63)}, ${f(LAYER.lumps)}, vec2( 0.2079, -0.9781 ), vec2( 0.31, 0.77 ) ), seen );
  // read twice as large, a stone would be a boulder with steps for edges: only the sand of it
  lumps2.xy *= 1.0 - smoothstep( 0.36, 0.50, lumps2.w );
  // the grains' tile is short: every metre or so another part of it is read, so nothing comes back within a few steps
  seen = SEEN( 0.02 ); if ( seen > 0.0 ) {
    float part = fine.y * 11.0, turn = smoothstep( 0.35, 0.65, fract( part ) ); part = floor( part );
    vec4 g = vec4( 0.0 );
    if ( turn < 1.0 ) g += ( 1.0 - turn ) * groundAt( gp, ${per(TILE.grains)}, ${f(LAYER.grains)}, vec2( 0.9613, -0.2756 ), fract( part * vec2( 0.7549, 0.5698 ) ) );
    if ( turn > 0.0 ) g += turn * groundAt( gp, ${per(TILE.grains)}, ${f(LAYER.grains)}, vec2( 0.9613, -0.2756 ), fract( ( part + 1.0 ) * vec2( 0.7549, 0.5698 ) ) );
    // chips lie in drifts of the land's own, bare sand between
    float bareSand = smoothstep( 0.44, 0.52, g.w ) * ( 1.0 - smoothstep( 0.20, -0.10, ( lumps.z - 0.45 ) * 0.9 + ( lumps2.z - 0.45 ) * 0.5 + ( fine.x - 0.5 ) * 0.9 ) );
    grains = mix( grains, mix( g, vec4( 0.0, 0.0, 0.30, 0.25 ), bareSand ), seen );
  }

  // what stands here, and which ground this is. Two grounds have no line between them: the wind carries sand in over the
  // floor and feet carry soil out, in tongues along the wind, frayed down to the grain; where things stand, less far
  vec2 gUv = ( gp - uGroundRegion.xy ) * uGroundRegion.z + 0.5, gIn = smoothstep( 0.5, 0.46, abs( gUv - 0.5 ) ); float gMap = uGroundRegion.w * gIn.x * gIn.y;
  vec4 field = vec4( 0.0 ), land = vec4( 0.0 ), bend = vec4( 0.0 ); vec3 gBase = groundOwn; float tended = 0.0;
  if ( gMap > 0.0 ) {
    field = texture2D( uGroundField, gUv ) * gMap; land = texture2D( uGroundLand, gUv ) * gMap; bend = texture2D( uGroundBend, gUv ) * gMap;
    tended = field.a; vec4 other = texture2D( uGroundColour, gUv ); gBase = mix( gBase, other.rgb, gMap * step( -20000.0, other.a ) * ( 1.0 - uGroundDry.w ) ); // made of its own colour: as sharp as the mesh has it
    #ifdef GROUND_TRACK
    gBase = mix( gBase, other.rgb, gMap * step( -20000.0, other.a ) ); // of the ground under it
    #endif
    if ( tended > 0.01 && tended < 0.99 && uGroundMix.x > 0.0 ) {
      // which way the floor lies, and how many metres off its edge is: the map holds a soft step of known width
      vec2 e = vec2( 0.75 * uGroundRegion.z, 0.0 ), over = vec2( texture2D( uGroundField, gUv + e.xy ).a - texture2D( uGroundField, gUv - e.xy ).a, texture2D( uGroundField, gUv + e.yx ).a - texture2D( uGroundField, gUv - e.yx ).a );
      over /= max( length( over ), 1e-4 ); float inside = 0.59 * max( 0.2, 0.4 * uGroundMix.x ) * log( tended / ( 1.0 - tended ) ), at_ = 4.0 * tended * ( 1.0 - tended );
      // how far a tongue reaches is asked where it starts from the edge, so each hangs together with its own ground and none is an island
      vec2 wasX = groundDx, wasY = groundDy, root = vec2( - over.y, over.x ); // kept, not asked for again: in a branch that not all four points of a block take, how fast a value changes is not defined
      root = toWind * ( gp - 0.88 * clamp( inside, -4.0, 4.0 ) * ( over + root * clamp( 1.6 * dot( wind, root ) * dot( wind, over ), -0.8, 0.8 ) ) + 0.55 * ( fine.zx - 0.5 ) ); // aslant, as the wind blows
      groundDx = toWind * groundDx * vec2( 0.28, 1.0 ); groundDy = toWind * groundDy * vec2( 0.28, 1.0 );
      vec4 blown = groundRaw( vec2( root.x * 0.28, root.y ), 1.0 / 10.0, vec2( 0.9950, 0.0998 ) );
      groundDx = wasX; groundDy = wasY;
      float carried = clamp( ( blown.x - 0.5 ) * 1.2, -0.22, 0.22 ) * ( 1.0 - 0.6 * smoothstep( 0.15, 0.55, field.g ) ) + at_ * ( ( fine.y - 0.5 ) * 0.35 + ( lumps2.z - 0.45 ) * 0.35 + ( lumps.z - 0.45 ) * 0.30 );
      // nowhere an edge: the one thins out in the other, grain by grain, over a metre and more. Where no grain can be seen it is the
      // same share of both, mixed; and no grain is a square, for its value runs on between four corners
      float grainy = smoothstep( 0.0040, 0.0020, gPixel ), soft_ = 0.36;
      if ( grainy > 0.0 ) {
        vec2 q = mat2( 0.8, 0.6, -0.6, 0.8 ) * gp * 150.0, c = mod( floor( q ), 512.0 ), w = fract( q ); w = w * w * ( 3.0 - 2.0 * w );
        vec4 g = fract( sin( c.x * 12.9898 + c.y * 78.233 + vec4( 0.0, 12.9898, 78.233, 91.2228 ) ) * 43758.5453 );
        carried += ( mix( mix( g.x, g.y, w.x ), mix( g.z, g.w, w.x ), w.y ) - 0.5 ) * 1.1 * sqrt( at_ ) * grainy; soft_ = mix( soft_, 0.05, grainy );
      }
      // each side's own colour from well beyond the border, where it is whole
      over *= ( uGroundMix.x + 0.6 ) * uGroundRegion.z;
      vec4 floor_ = texture2D( uGroundColour, gUv + over ), plain_ = texture2D( uGroundColour, gUv - over );
      tended = smoothstep( 0.5 - soft_, 0.5 + soft_, tended + carried );
      if ( min( floor_.a, plain_.a ) > -20000.0 ) gBase = mix( gBase, mix( plain_.rgb, floor_.rgb, tended ), gMap );
    }
    // right behind a thing its shadow begins a little late, and a bright line would run along its foot
    if ( field.r > 0.3 && uGroundSun.y > 0.0 ) groundTouch = smoothstep( 0.54, 0.70, texture2D( uGroundField, gUv + normalize( uGroundSun.xz + 1e-4 ) * 0.22 * uGroundRegion.z ).r ) * step( 0.02, length( uGroundSun.xz ) );
  }
  if ( gMap < 1.0 ) { // laid out from above too, coarsely; and out to the horizon by what is stored, drawn out over kilometres
    vec4 wide = uGroundRegion.w * texture2D( uGroundFar, ( gp - uGroundFarAt ) * ${(1 / FAR).toFixed(8)} + 0.5 ); vec2 out_ = abs( gp - uGroundFarAt ); float beyond = smoothstep( ${f(FAR * 0.33)}, ${f(FAR * 0.47)}, max( out_.x, out_.y ) );
    if ( beyond > 0.0 ) {
      vec4 a = groundRaw( gp, 1.0 / 15000.0, vec2( 0.8829, 0.4695 ) ), b = groundRaw( gp, 1.0 / 47000.0, vec2( 0.6157, -0.7880 ) );
      wide = mix( wide, vec4( 0.5 * a.x + 0.5 * b.x + 0.03, 0.4, smoothstep( 0.42, 0.74, 0.45 * a.y + 0.55 * b.y + 0.3 * ( a.w - 0.5 ) ), 0.5 ), beyond );
    }
    land += ( 1.0 - gMap ) * wide;
  }
  float gather = smoothstep( 0.10, 0.70, field.g ), wild = 1.0 - tended, open = wild * ( 1.0 - gather );
  float steep = smoothstep( 0.96, 0.86, gN.y );

  // low humps and hollows of some nine metres that a low sun draws out
  vec2 gS = bend.zw * uGroundRelief.z * mix( 0.35, 1.0, wild );

  // one part of the land is loose sand, and lies where the wind drops it: behind large things, in hollows, in a few fields.
  // Another is flat bedrock in broken plates under dust. The rest is packed soil: rubble, crust, stones
  float dune = open * ( 1.0 - steep ) * smoothstep( 0.60, 0.70, land.x + ( fine.w - 0.5 ) * 0.07 );
  // long streaks along the wind: where the dark sand lies thick, and how far it runs over a plate's rim
  float wisp = 0.5;
  if ( wild > 0.0 && nearF > 0.0 ) {
    vec2 wasX = groundDx, wasY = groundDy; groundDx = toWind * groundDx * vec2( 0.17, 1.0 ); groundDy = toWind * groundDy * vec2( 0.17, 1.0 );
    wisp = mix( wisp, groundRaw( vec2( inWind.x * 0.17, inWind.y + ( soft.x - 0.5 ) * 1.4 ), 1.0 / 14.6, vec2( 1.0, 0.0 ) ).z, nearF ); groundDx = wasX; groundDy = wasY;
  }
  float bare = uGroundMore.w * open * ( 1.0 - dune ) * smoothstep( 0.49, 0.64, land.y ) * smoothstep( 900.0, 300.0, gFar ) * smoothstep( 0.05, 0.008, field.a ), rocky = 0.0, ledge = 0.0; vec4 rock = vec4( 0.0 );
  if ( bare > 0.0 ) { rock = groundAt( gp, ${per(TILE.bedrock)}, ${f(LAYER.bedrock)}, vec2( 0.8480, 0.5299 ), vec2( 0.0 ) ); 
    // an edge is as wide as a pixel is long on the ground: seen flat over the land, plates melt into the soil and do not end in stairs
    float soft_ = 0.04 + 0.10 * smoothstep( 0.004, 0.03, gPixel ) + 0.36 * smoothstep( 0.05, 0.80, max( length( groundDx ), length( groundDy ) ) );
    float over_ = smoothstep( 0.30, 0.80, land.z + ( wisp - 0.5 ) * 1.1 + ( fine.x - 0.5 ) * 0.35 ); // the sand stands higher there
    float stands_ = rock.z - 0.42 * over_ - 0.78 + 0.52 * bare - 0.30 * ( lumps2.z - 0.45 ) - 0.30 * ( fine.x - 0.5 ) - 0.5 * ( soft.w - 0.5 ) + 0.10 * ( grains.z - 0.45 );
    rocky = smoothstep( - soft_, soft_, stands_ );
    // a plate has a thickness: where it breaks off steeply its face is dark, most on the side away from the sun. Only what stands out of the sand has one: none where a plate goes down into it, or lies under it
    float steep_ = length( rock.xy );
    ledge = smoothstep( -0.02, 0.02, stands_ ) * smoothstep( 0.16, 0.07, stands_ ) * smoothstep( 0.18, 0.45, steep_ ) * smoothstep( 0.05, 0.015, gPixel ) * ( 0.55 + 0.45 * dot( rock.xy / max( steep_, 1e-3 ), uGroundSun.xz / max( length( uGroundSun.xz ), 1e-3 ) ) ); }
  float packed_ = ( 1.0 - dune ) * open * ( 1.0 - rocky );

  // ripples: two sizes, only on loose sand, bent round slopes and things, their fields with ragged ends
  float calm = mix( uGroundMix.z, 1.0, smoothstep( 0.174, 0.5, uGroundSun.y ) ); // under a low sun every slope of a hand's width would be half black, half bright, like water
  vec4 ripple = vec4( 0.0, 0.0, 0.45, 0.5 ), large = ripple; float rippled = 0.0, swell = 0.0;
  if ( dune > 0.01 && gPixel < 0.60 ) {
    vec2 q = inWind; q.x += bend.x + ( soft.x - 0.5 ) * 0.36 + ( fine.x - 0.5 ) * 0.07 + gP.y * 0.9 + field.g * 0.8; q.y += bend.y;
    groundDx = toWind * groundDx; groundDy = toWind * groundDy;
    float s1 = SEEN( 0.09 ), s2 = SEEN( 0.60 );
    if ( s1 > 0.0 ) ripple = mix( ripple, mix( groundAt( q, ${per(TILE.ripples)}, ${f(LAYER.ripples)}, vec2( 1.0, 0.0 ), vec2( 0.0 ) ), groundAt( q, ${per(TILE.ripples * 1.71)}, ${f(LAYER.ripples)}, vec2( 0.9781, 0.2079 ), vec2( 0.4, 0.2 ) ), smoothstep( 0.44, 0.56, soft.x ) ), s1 );
    large = mix( large, groundAt( q, ${per(TILE.ripples * 14)}, ${f(LAYER.ripples)}, vec2( 0.9903, -0.1392 ), vec2( 0.15, 0.55 ) ), s2 );
    groundDx = groundDx * toWind; groundDy = groundDy * toWind;
    swell = uGroundRelief.x * dune * smoothstep( 0.45, 0.62, soft.z * 0.4 + ( bend.y / 9.0 + 0.5 ) * 0.6 );
    rippled = uGroundRelief.x * dune * smoothstep( 0.34, 0.60, soft.w * 0.45 + fine.z * 0.40 + ripple.w * 0.15 ) * mix( 1.0, 0.35 + 0.65 * smoothstep( 0.75, 0.35, large.z ), swell );
    gS += ( ripple.xy * rippled * 0.78 * calm + large.xy * swell * 0.48 ) * toWind;
  }

  // thin crust, broken into flakes and clods
  float dry = uGroundDry.x, split = 0.0, pressed = 0.0, rim = 0.0, trod = uGroundDry.z * open * smoothstep( 0.30, 0.72, land.w + ( fine.x - 0.5 ) * 0.30 + ( soft.y - 0.5 ) * 0.35 );
  #ifdef GROUND_TRACK
  { // a wheel has pressed it flat and pushed a low rim up on both sides; its edge runs out in crumbs, and in places it is worn away
    const vec3 k = vec3( 0.2126, 0.7152, 0.0722 ); float across = abs( vGroundAcross.x ) + ( lumps.z - 0.45 ) * 0.42 + ( fine.y - 0.5 ) * 0.20 + ( grains.w - 0.4 ) * 0.10;
    pressed = mix( 1.0, smoothstep( 0.02, 0.10, 1.0 - dot( groundOwn, k ) / max( dot( gBase, k ), 0.02 ) ), gMap ) * smoothstep( 0.34, 0.20, ( lumps2.z - 0.45 ) * 0.9 + ( fine.x - 0.5 ) * 0.9 + 0.20 );
    if ( across > 0.97 || pressed < 0.04 + 0.5 * grains.w * SEEN( 0.02 ) ) discard;
    float up = clamp( ( across - 0.52 ) / 0.26, 0.0, 1.0 ), down = clamp( ( across - 0.78 ) / 0.19, 0.0, 1.0 ); rim = smoothstep( 0.0, 1.0, up ) * ( 1.0 - smoothstep( 0.0, 1.0, down ) ) * pressed;
    gS += vGroundAcross.yz * sign( vGroundAcross.x ) * ( up * ( 1.0 - up ) * 1.5 - down * ( 1.0 - down ) * 1.7 ) * pressed * SEEN( 0.05 );
    trod = 1.0; }
  #endif
  vec4 crust = vec4( 0.0 ), broad = vec4( 0.0, 0.0, 0.8, 0.5 );
  // a lake bed dries out in some places before others: there it stays dark, smooth and whole for longer
  float damp = uGroundDry.y * open * ( 1.0 - dune ) * ( 1.0 - trod ) * smoothstep( 0.48, 0.66, land.y + ( fine.x - 0.5 ) * 0.22 + ( lumps2.z - 0.45 ) * 0.16 );
  // and it splits in fields tens of metres wide, into large plates here and small ones there; between them it is smooth, or sand has blown over it
  float cracked = 1.0, plate = 1.0; vec4 vast = vec4( 0.5 );
  if ( dry > 0.0 ) {
    vast = groundRaw( gp, 1.0 / 310.0, vec2( 0.4540, 0.8910 ) ); float field_ = vast.x * 0.55 + soft.x * 0.28 + fine.x * 0.17 - 0.5; plate = field_ > 0.0 ? 1.0 : 1.9;
    cracked = mix( 1.0, smoothstep( 0.012, 0.045, abs( field_ ) + ( lumps2.z - 0.45 ) * 0.03 ) * smoothstep( 0.60, 0.52, vast.y * 0.68 + soft.y * 0.20 + fine.w * 0.12 ), dry );
  }
  float crusted = uGroundRelief.y * packed_ * ( 1.0 - steep ) * mix( smoothstep( 0.46, 0.62, soft.x * 0.40 + fine.x * 0.40 + lumps2.z * 0.22 ), cracked, dry ) * ( 1.0 - trod ) * SEEN( 0.10 * plate );
  #ifdef GROUND_TRACK
  crusted = 0.55 * dry * pressed * ( 1.0 - rim ) * smoothstep( 0.35, 0.60, fine.z ) * SEEN( 0.05 ); plate = 0.42; // what is left of the plates under a wheel
  #endif
  if ( crusted > 0.01 ) { crust = groundAt( gp, ${per(TILE.crust)} / plate, ${f(LAYER.crust)}, vec2( 0.7431, 0.6691 ), vec2( 0.0 ) ); gS += crust.xy * crusted * ( 0.85 - 0.50 * dry * smoothstep( 0.65, 0.25, uGroundSun.y ) ) * calm; }
  if ( dry > 0.0 ) { // its plates again some three times as wide, faint, from some eight metres on: what is left of them there
    float wide_ = dry * packed_ * cracked * ( 1.0 - trod ) * SEEN( 0.32 ) * smoothstep( 0.006, 0.020, gPixel ); if ( wide_ > 0.0 ) { broad = mix( broad, groundAt( gp, ${per(TILE.crust * 3.3)}, ${f(LAYER.crust)}, vec2( 0.3420, 0.9397 ), vec2( 0.17, 0.59 ) ), wide_ ); gS += broad.xy * 0.18 * wide_; }
    split = dry * crusted; crusted *= 1.0 - dry;
  }
  float settled = ( 1.0 + 1.3 * rim ) * uGroundRelief.z * ( 1.0 - 0.55 * gather ) * ( 1.0 - 0.45 * dune ) * ( 1.0 - 0.75 * rocky );
  gS += ( lumps.xy * 0.58 + lumps2.xy * 0.62 ) * settled * calm + grains.xy * 0.55 * ( 0.4 + 0.6 * calm ) * uGroundRelief.w * ( 1.0 - 0.7 * rocky );

  // rubble: stones of a hand to a forearm, as a pattern where real ones (stones.ts) are no longer drawn; in loose fields
  float strewn = 0.0, far_ = smoothstep( 0.04, 0.15, gPixel ) * SEEN( 0.55 ) * packed_ * smoothstep( 0.36, 0.58, land.w ) * ( 1.0 - dry );
  if ( far_ > 0.0 ) { vec4 r = groundAt( gp, 1.0 / 29.0, ${f(LAYER.lumps)}, vec2( 0.5592, 0.8290 ), vec2( 0.13, 0.41 ) ); strewn = far_ * smoothstep( 0.32, 0.52, r.w ); gS += r.xy * 0.75 * far_; }
  gS = mix( gS, rock.xy * 0.95 * SEEN( 0.14 ) + gS * 0.35, rocky );
  vec3 gBent = normalize( gN - ( vec3( gS.x, 0.0, gS.y ) - gN * dot( vec3( gS.x, 0.0, gS.y ), gN ) ) );
  normal = normalize( ( viewMatrix * vec4( gBent, 0.0 ) ).xyz );

  // two materials lie over each other. Fine bright dust covers the land; the wind sorts dark coarse sand out of it into long
  // tails, no two of a length, onto crests and the sides that face it, down to the single grain
  vec3 gOwn = gBase; float ownShare = mix( uGroundOwn.x, uGroundOwn.y, tended );
  vec3 dust = groundMade( uGroundDust, gOwn, ownShare ), dark = groundMade( uGroundSand, gOwn, ownShare * 0.6 ), gSand = mix( uGroundSand, dark, uGroundDry.w ), gRock = mix( uGroundRock, gOwn * uGroundRock, uGroundDry.w );
  float facing = clamp( - dot( gS, wind ) * 1.6, -1.0, 1.0 ); // a slope that rises with the wind faces it
  float share = 0.20 + 0.50 * wild * smoothstep( 0.05, 0.95, land.z + ( wisp - 0.5 ) * 0.7 + ( fine.x - 0.5 ) * 0.35 + ( lumps2.z - 0.45 ) * 0.25 ) + 0.26 * dune + ( wisp - 0.5 ) * 0.40 - facing * 0.10
    + ( large.z - 0.45 ) * 0.45 * swell + ( ripple.z - 0.45 ) * 0.42 * rippled - ( lumps2.z < 0.45 ? 0.08 : 0.0 ) * settled;
  share = mix( share, 0.44 + ( soft.x - 0.5 ) * 0.55 + ( fine.x - 0.5 ) * 0.35 + ( lumps.z - 0.5 ) * 0.35, tended );
  share += trod * ( 0.22 + ( fine.z - 0.5 ) * 0.5 ) * ( 1.0 - 0.8 * rim ); // where feet go the crust is broken to dust
  share += dry * open * ( ( 1.0 - cracked ) * 0.42 + ( vast.z - 0.5 ) * 0.7 ); // blown sand, in sheets of its own
  share -= 0.60 * gather * uGroundMix.y + 0.10 * crusted * crust.w;
  #ifdef GROUND_TAIL
  share -= 0.30;
  #endif
  float gGrain = grains.w > 0.5 ? grains.w * 2.0 - 1.0 : 0.5, gSee = smoothstep( 0.010, 0.0025, gPixel ); // single grains, while they can be seen
  float gDark = clamp( uGroundMix.w * smoothstep( 0.10, 0.92, share + ( grains.w - 0.5 ) * 0.55 * gSee + ( lumps.z - 0.5 ) * 0.16 ), 0.0, 0.92 );
  gBase = mix( dust, dark, gDark );
  // dust is not one colour either: redder and paler places, metres wide
  gBase *= mix( mix( vec3( 0.95, 0.99, 1.06 ), vec3( 0.98, 1.0, 1.02 ), dry ), mix( vec3( 1.07, 1.0, 0.91 ), vec3( 1.02, 1.0, 0.97 ), dry ), smoothstep( 0.30, 0.70, mix( land.w, soft.z, dry ) * 0.4 + soft.x * 0.3 + fine.x * 0.3 ) );

  float gLight = 1.0 + 0.14 * ( ripple.z - 0.42 ) * rippled;
  gLight *= ( 1.0 + 0.30 * ( lumps.z - 0.45 ) * settled ) * ( 1.0 + 0.34 * ( lumps2.z - 0.45 ) * settled );
  gLight *= mix( 1.0, ( 0.80 + 0.50 * grains.z ) * ( 0.72 + 0.58 * gGrain ), uGroundRelief.w * 0.9 * ( 1.0 - 0.6 * rocky ) );
  float gGrit = lumps.w > 0.5 ? lumps.w * 2.0 - 1.0 : -1.0; // grit: chips of dark stone, a few pale
  if ( gGrit >= 0.0 ) gBase = mix( gBase, mix( gSand * ( 0.62 + 0.5 * fine.z ), dust, 0.18 + 0.5 * fine.w ), smoothstep( 0.0, 0.16, gGrit ) * 0.75 * min( 1.0, settled * 1.4 ) * ( 1.0 - 0.7 * gather ) );
  gBase = mix( gBase, mix( dust, gRock, 0.45 ) * ( 0.88 + 0.3 * crust.z ), crusted * crust.w * 0.35 );
  if ( rocky > 0.0 ) { // stone: beds of slightly different tone; in its joints and on its flat top lies what lies round it, so none shines out of dark sand
    float tone_ = clamp( ( rock.w - 0.25 ) / 0.75, 0.0, 1.0 );
    vec3 stone = mix( groundMade( uGroundRock, gOwn, uGroundOwn.x * 0.4 ), gBase, 0.35 ) * ( 0.70 + 0.48 * tone_ ) * ( 0.90 + 0.22 * grains.z );
    stone = mix( stone, dark, mix( 0.65, 0.92, smoothstep( 0.008, 0.03, gPixel ) ) * gDark ); // where dark sand blows, a film of it lies on the plates too, so that it runs out and doesn't end at their rim
    float dusty = smoothstep( 0.30, 0.66, fine.x * 0.35 + soft.x * 0.2 + lumps.z * 0.25 + ( 1.0 - rock.z ) * 0.5 );
    gBase = mix( gBase, mix( stone, gBase * ( 0.90 + 0.20 * tone_ ), 0.60 * dusty ), rocky ) * ( 1.0 - 0.60 * rocky * smoothstep( 0.24, 0.08, rock.w ) ); gLight = mix( gLight, 1.0, 0.2 * rocky );
  }
  gBase *= 1.0 - 0.62 * ledge;
  gBase = mix( gBase, gSand * 0.80, strewn * 0.62 );
  if ( dry > 0.0 ) { // plates of slightly different tone, dark in the gaps; blown sand lies in the gaps of some
    float gap = smoothstep( 0.55, 0.12, crust.z ), filled = smoothstep( 0.30, 0.70, 0.6 * gDark + 0.9 * ( fine.z - 0.5 ) + 0.7 * ( soft.z - 0.5 ) + 0.18 );
    groundTouch = max( groundTouch, 0.90 * split * smoothstep( 0.80, 0.30, crust.z ) * ( 1.0 - 0.35 * filled ) * smoothstep( 0.65, 0.25, uGroundSun.y ) ); // a low sun does not reach down into them
    gLight *= mix( 1.0, ( 0.93 + 0.16 * crust.w ) * ( 1.0 - 0.55 * gap * ( 1.0 - 0.8 * filled ) ), split );
    gLight *= mix( 1.0, ( 0.94 + 0.12 * broad.w ) * ( 1.0 - 0.22 * smoothstep( 0.55, 0.12, broad.z ) ), 1.0 - filled );
    gBase *= mix( vec3( 1.0 + 0.14 * dry ), vec3( 0.82, 0.79, 0.76 ), damp ); // the dry crust is a little paler than the whole, which keeps its brightness
  }
  gBase *= gLight * mix( 1.0, uGroundOwn.w, tended ) * ( 1.0 - 0.10 * pressed * ( 1.0 - rim ) + 0.05 * rim );
  gBase *= 1.0 - 0.30 * smoothstep( 0.16, 0.50, field.r ); // where a thing stands on it, little of the sky reaches the ground
  // the land goes on in a mesh and a picture that this does not reach: far off it is the page's own colour again
  diffuseColor.rgb = mix( gBase, groundOwn, uGroundOwn.z * smoothstep( 350.0, 1500.0, gFar ) );
  roughnessFactor = mix( mix( 0.96, 0.84, gDark ), 0.62, damp );

  // a few grains are little mirrors: each faces its own way and flashes when the sun, the grain and the eye line up
  float gNear = smoothstep( 0.012, 0.002, gPixel ) * uGroundMore.x * ( 0.10 + 0.90 * gDark ); // dust has none
  if ( gNear > 0.0 ) {
    vec2 cell = floor( gp * 260.0 ); vec3 r = fract( sin( vec3( dot( cell, vec2( 127.1, 311.7 ) ), dot( cell, vec2( 269.5, 183.3 ) ), dot( cell, vec2( 419.2, 371.9 ) ) ) ) * 43758.5453 );
    vec3 facet = normalize( vec3( r.x - 0.5, 0.55, r.y - 0.5 ) ), half_ = normalize( uGroundSun + normalize( cameraPosition - gP ) );
    groundSparkle = gNear * step( 0.97, r.z ) * ( 1.0 - smoothstep( 0.14, 0.14 + max( 0.10, 260.0 * gPixel ), length( fract( gp * 260.0 ) - 0.5 ) ) ) * // a grain is a point of a millimetre, not a square of four
       ( 0.3 + 0.7 * fract( r.z * 57.0 ) ) * smoothstep( 0.3, 0.7, soft.x ) * smoothstep( 0.972, 0.996, dot( facet, half_ ) );
  }
}`;
/** With the sun's share of light known (shadows and all), the flashing grains. */
export const GROUND_LIT = 'reflectedLight.directDiffuse *= 1.0 - groundTouch; reflectedLight.directSpecular += groundSparkle * reflectedLight.directDiffuse / max( vec3( 0.02 ), diffuseColor.rgb ) * 2.2;';
/** A track's strip says of each point how far across it lies, -1 to 1, and which way that is (groups/ground.ts, `across`). */
export const TRACK_VERTEX_PARS = '#ifdef GROUND_TRACK\nattribute vec3 lookAcross;\nvarying vec3 vGroundAcross;\n#endif';
export const TRACK_VERTEX = '#ifdef GROUND_TRACK\nvGroundAcross = vec3( lookAcross.x, ( mat3( modelMatrix ) * vec3( lookAcross.y, 0.0, lookAcross.z ) ).xz );\n#endif';
