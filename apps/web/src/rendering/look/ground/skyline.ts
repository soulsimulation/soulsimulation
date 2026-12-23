// #9942: the land that no foot reaches: the plain out to the horizon and the ranges on it. The page draws them as one flat
// picture round the camera (panorama), its ranges in smooth facets. This gives that picture what a mountain side is made of:
// beds of harder and softer rock with ledges, gullies between buttresses, cones of rubble at the foot; and the plain the same
// dust and dark sand as the ground near by. Outlines, places and distances stay what the world says.
import * as THREE from 'three';

export const skylineUniforms = { uRockSun: { value: new THREE.Vector3(0, 1, 0) }, uRockShare: { value: 0 }, uRockAmount: { value: 0 }, uRockDust: { value: new THREE.Color() }, uRockSand: { value: new THREE.Color() }, uRockStone: { value: new THREE.Color() } };

/** For each corner of the picture: how far up its range it stands (0 foot, 1 crest; -1: the plain), and its range's height. */
export function rises(geometry: THREE.BufferGeometry): THREE.Float32BufferAttribute {
  const p = geometry.attributes.position, far = geometry.attributes.far, crest = new Map<string, number>(), most = new Map<number, number>(), out = new Float32Array(p.count * 2);
  const slot = (i: number) => Math.round((Math.atan2(p.getX(i), -p.getZ(i)) * 180 / Math.PI + 720) / 0.6);
  for (let i = 0; i < p.count; i++) { const layer = far.getZ(i); if (layer <= 0) continue; const y = p.getY(i); most.set(layer, Math.max(most.get(layer) ?? 0, y)); for (let d = -1; d <= 1; d++) { const k = `${layer}:${slot(i) + d}`; crest.set(k, Math.max(crest.get(k) ?? 0, y)); } }
  for (let i = 0; i < p.count; i++) { const layer = far.getZ(i); out[i * 2] = layer <= 0 ? -1 : p.getY(i) / Math.max(1, crest.get(`${layer}:${slot(i)}`) ?? 1); out[i * 2 + 1] = layer <= 0 ? 0 : most.get(layer)!; }
  return new THREE.Float32BufferAttribute(out, 2);
}

const PARS = /* glsl */`
varying vec4 vRise; // along the range in metres, up in metres, share of the crest, the range's height
uniform vec3 uRockSun, uRockDust, uRockSand, uRockStone; uniform float uRockShare, uRockAmount;
float rockHash( vec2 p ) { vec3 q = fract( vec3( p.xyx ) * 0.1031 ); q += dot( q, q.yzx + 33.33 ); return fract( ( q.x + q.y ) * q.z ); }
float rockNoise( vec2 p ) { vec2 i = floor( p ), t = p - i; t = t * t * ( 3.0 - 2.0 * t ); return mix( mix( rockHash( i ), rockHash( i + vec2( 1.0, 0.0 ) ), t.x ), mix( rockHash( i + vec2( 0.0, 1.0 ) ), rockHash( i + vec2( 1.0 ) ), t.x ), t.y ); }
float rockFbm( vec2 p ) { return 0.5 * rockNoise( p ) + 0.27 * rockNoise( p * 2.13 + 7.0 ) + 0.15 * rockNoise( p * 4.41 + 3.0 ) + 0.08 * rockNoise( p * 9.1 + 1.0 ); }
/** Up the beds: how far this height stands back (ledges), and which bed it is. All in shares of the range's height. */
vec2 rockBeds( float y, float x ) { float v = y * 9.0 + 3.0 * rockNoise( vec2( y * 4.3, x * 0.35 ) ) + 1.2 * rockNoise( vec2( x * 0.7, 3.0 ) ) + 0.6 * rockFbm( vec2( x * 9.0, y * 9.0 ) ), n = floor( v ), t = v - n, hard = 0.35 + 0.5 * rockHash( vec2( n, 5.0 ) ); return vec2( ( n + smoothstep( hard, 1.0, t ) ) / 11.0, n ); }
/** The mountain side's distance towards the eye, in shares of its height, and how much of it is rubble. crest: how high it is just here. */
vec2 rockSide( vec2 p, float crest ) {
  float x = p.x + 0.10 * ( rockNoise( p * vec2( 3.0, 2.0 ) ) - 0.5 ), big = abs( 2.0 * rockNoise( vec2( x * 1.25, 1.0 + p.y * 0.25 ) ) - 1.0 ), mid = abs( 2.0 * rockNoise( vec2( x * 3.9 + 5.0, 2.0 + p.y * 0.6 ) ) - 1.0 ), thin = abs( 2.0 * rockNoise( vec2( x * 13.0 + 9.0, p.y * 1.7 ) ) - 1.0 );
  float gully = 0.34 * sqrt( big ) + 0.15 * sqrt( mid ) + 0.06 * thin, wall = gully - 0.50 * rockBeds( p.y, x ).x - 0.10 * p.y + 0.10 * rockFbm( p * 9.0 ) + 0.05 * rockFbm( p * 27.0 );
  // rubble comes out of the gullies in cones and lies at the foot
  float cone = 0.20 + 0.22 * ( 1.0 - big ) + 0.26 * ( 1.0 - abs( 2.0 * rockNoise( vec2( x * 2.7, 11.0 ) ) - 1.0 ) ), fan = 0.05 + 0.20 * sqrt( big ) - 1.05 * ( p.y - cone * crest ) + 0.03 * rockFbm( p * vec2( 24.0, 7.0 ) );
  return vec2( max( wall, fan ), smoothstep( -0.03, 0.03, fan - wall ) );
}
vec3 rockColour( vec3 was, float light ) {
  float tall = max( vRise.w, 1.0 ); vec2 p = vRise.xy / tall; float e = 0.004 + 0.7 * length( vec2( dFdx( p.y ), dFdy( p.y ) ) );
  float crest = clamp( p.y / max( vRise.z, 0.02 ), 0.05, 1.0 ); vec2 here = rockSide( p, crest ); float dx = ( rockSide( p + vec2( e, 0.0 ), crest ).x - here.x ) / e, dy = ( rockSide( p + vec2( 0.0, e ), crest ).x - here.x ) / e;
  vec3 outward = normalize( vec3( -vRockWay.x, 0.0, -vRockWay.y ) ), along = vec3( -vRockWay.y, 0.0, vRockWay.x );
  vec3 n = normalize( outward - along * dx - vec3( 0.0, 1.0, 0.0 ) * dy );
  vec2 bed = rockBeds( p.y, p.x ); float tone = rockHash( vec2( bed.y, 17.0 ) ), dusty = clamp( 0.25 + 0.9 * n.y + 0.4 * ( rockFbm( p * 9.0 ) - 0.5 ), 0.0, 1.0 );
  vec3 stone = mix( uRockStone, uRockSand * 1.25, 0.25 + 0.55 * tone ); stone = mix( stone, uRockDust, 0.30 + 0.45 * dusty );
  vec3 rubble = mix( uRockDust, uRockSand, 0.30 + 0.35 * rockFbm( p * vec2( 30.0, 12.0 ) ) );
  vec3 made = mix( stone, rubble, here.y ) * ( 0.88 + 0.24 * rockFbm( p * 40.0 ) );
  float lit = mix( 1.0, 0.45 + 1.10 * max( 0.0, dot( n, uRockSun ) ), uRockShare ) * ( 0.80 + 0.20 * smoothstep( -0.5, 0.9, n.y ) );
  return mix( was, made * lit * light, uRockAmount );
}
`;
/** The picture's own material with this in it; it keeps the page's own uniforms, which the page sets as before. */
export function skylineMaterial(was: THREE.ShaderMaterial): THREE.ShaderMaterial | null {
  const v = 'varying float vD, vHz, vW;', vEnd = 'vColor = color; vD = D;', fLine = 'vec3 c = vColor * mix(uGroundLit, vec3(uLight), clamp(vW, 0.0, 1.0));';
  if (!was.vertexShader.includes(v) || !was.vertexShader.includes(vEnd) || !was.fragmentShader.includes(v) || !was.fragmentShader.includes(fLine)) return null;
  const now = new THREE.ShaderMaterial({ name: 'look skyline', fog: was.fog, side: was.side, uniforms: { ...was.uniforms, ...skylineUniforms },
    vertexShader: was.vertexShader.replace(v, `${v}\nattribute vec2 rise; varying vec4 vRise; varying vec2 vRockWay; varying vec2 vRockAt;`)
      .replace(vEnd, `vRockWay = normalize( position.xz ); vRise = vec4( atan( position.x, - position.z ) * D, position.y, rise ); vRockAt = cameraPosition.xz + vRockWay * D;\n  ${vEnd}`),
    fragmentShader: was.fragmentShader.replace(v, `${v}\nvarying vec2 vRockWay; varying vec2 vRockAt;${PARS}`)
      .replace(fLine, `${fLine}
  if ( vRise.z >= 0.0 ) c = rockColour( c, uLight );
  else if ( vW < 0.5 ) { // the plain: dust and dark sand in long patches, as far as they can still be told apart
    float patches = 0.6 * rockFbm( vRockAt / vec2( 1400.0, 900.0 ) ) + 0.4 * rockFbm( vRockAt / vec2( 5200.0, 3700.0 ) + 9.0 );
    vec3 land = mix( uRockDust, uRockSand, 0.10 + 0.50 * smoothstep( 0.34, 0.70, patches ) );
    c = mix( c, land * 1.5 * uGroundLit, uRockAmount );
  }`) });
  now.toneMapped = was.toneMapped; return now;
}
