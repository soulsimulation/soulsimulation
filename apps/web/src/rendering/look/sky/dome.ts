// The drawn sky of the look's own air (#9997), written into the page's sky dome (atmosphere/sky.ts): the glow around the sun,
// a sun of its own size, a veil of ice, two moons, and stars that differ in brightness. The two base colours, their
// curve from the horizon up, the clouds, the rainbow, lightning and the fog's veil stay the page's.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import type { LookShader } from '../registry.ts';

export const domeUniforms = {
  /** rgb of the wide glow, times its strength; w: 1 over its reach. */
  uAirAround: { value: new THREE.Vector4(0, 0, 0, 1) },
  /** rgb right beside the sun; w: how much of it. */
  uAirNear: { value: new THREE.Vector4() },
  /** x: how low the sun is, 0 to 1; y: width of its disc, radians; z: the ice veil; w: stars. */
  uAirSun: { value: new THREE.Vector4(0, 0.0098, 0, 0) },
  uAirIce: { value: new THREE.Color() },
  /** The dust by day. x and y: how far round its two banks have drifted, radians; z: how much of it there is. */
  uAirDust: { value: new THREE.Vector4() },
  /** This sky's light over that of the page's, for the far land, which is as bright as the page's sky. */
  uAirFar: { value: 1 },
  /** xyz direction, w how well it is seen. */
  uAirMoonNear: { value: new THREE.Vector4(0, -1, 0, 0) },
  uAirMoonFar: { value: new THREE.Vector4(0, -1, 0, 0) },
};
/** The air of this sky without what stands in it: its dust, darker away from the sun, and the glow about it. Land far away fades into
 *  the same (../ground/skyline.ts). Wants uHorizon and uSun, as the page's sky has them. */
export const AIR_BEHIND = /* glsl */`
// one very wide, faint bank of dust, soft on top, a little firmer below, where its own shade lies. x: its light, y: its shade
vec2 airBank( vec2 f, float turn, float height, vec2 soft, float bend, float y ) {
  vec2 to = vec2( cos( turn ), sin( turn ) ); float s = f.x * to.y - f.y * to.x;
  float t = y - height - 0.05 * sin( s * 2.4 + bend ) - 0.018 * sin( s * 5.3 + bend * 3.1 );
  return smoothstep( - 0.15, 0.95, dot( f, to ) ) * vec2( exp( - t * t / ( t > 0.0 ? soft.x : soft.y ) ), exp( - ( t + 0.13 ) * ( t + 0.13 ) / 0.009 ) );
}
// haze that thickens toward the horizon, on some sides more than on others, and two banks in it. No lookups: a few waves
vec3 airDust( vec3 col, vec3 d ) {
  float y = max( d.y, 0.0 ); vec2 f = d.xz / max( length( d.xz ), 1e-3 );
  float side = 0.55 * sin( dot( f, vec2( 2.1, 1.4 ) ) + uAirDust.x ) + 0.45 * sin( dot( f, vec2( - 1.8, 2.7 ) ) + uAirDust.y + 2.1 );
  col = mix( col, uHorizon * vec3( 1.06, 1.05, 1.03 ), exp( - y / ( 0.12 + 0.065 * side ) ) * ( 0.6 + 0.3 * side ) * uAirDust.z );
  vec2 bank = airBank( f, uAirDust.x + 0.9, 0.21, vec2( 0.016, 0.008 ), 1.0, y ) + vec2( 0.8, 0.6 ) * airBank( f, uAirDust.y + 3.6, 0.43, vec2( 0.03, 0.016 ), 2.3, y );
  return col * ( 1.0 + uAirDust.z * ( bank.x * vec3( 0.28, 0.265, 0.225 ) - bank.y * vec3( 0.075, 0.09, 0.11 ) ) );
}
vec3 airEven( vec3 col, vec3 d, float off ) {
  if ( uAirDust.z > 0.0 ) col = airDust( col, d );
  // away from the sun the sky is darker, more so when it is low
  return col * ( 1.0 - mix( 0.14 * uAirDust.z, 0.12, uAirSun.x ) * smoothstep( 0.4, 1.8, off ) );
}
vec3 airGlow( vec3 col, vec3 d, float off ) {
  float low = uAirSun.x, dusty = mix( 0.65, 1.0, smoothstep( - 0.03, 0.14, d.y ) );
  col += uAirAround.rgb * exp( - off * uAirAround.w ) * mix( 1.0, dusty, low );
  // beside the sun: a small bright heart and a softer glow about it, both stronger the lower it stands
  float heart = mix( exp( - off * 24.0 ) + 0.5 * exp( - off * 8.0 ), 3.5 * exp( - off * 28.0 ) + 1.1 * exp( - off * 7.5 ), low );
  col = mix( col, uAirNear.rgb, ( 1.0 - exp( - uAirNear.w * heart ) ) * mix( 1.0, dusty, low ) );
  return col;
}
`;
export const AIR_UNIFORMS = 'uniform vec4 uAirAround, uAirNear, uAirSun, uAirDust;';
const PARS = /* glsl */`
uniform vec4 uAirAround, uAirNear, uAirSun, uAirDust, uAirMoonNear, uAirMoonFar; uniform vec3 uAirIce;
// one star in a lit cell; few are bright and many are faint, as counts of real ones go
vec3 airStars( vec3 s, float n, float keep, float faint, float top, float pixel ) {
  vec3 q = s * n, cell = floor( q ); float w = pixel * n, hs = h3( cell ); if ( hs < keep ) return vec3( 0.0 );
  float u = ( hs - keep ) / ( 1.0 - keep ), b = min( faint * pow( max( u, 0.003 ), - 0.7 ), top );
  vec3 at = cell + 0.5 + ( vec3( h3( cell + 3.1 ), h3( cell + 7.7 ), h3( cell + 1.3 ) ) - 0.5 ) * 0.7;
  float warm = fract( u * 173.0 ); // most are white, some bluish, a few orange
  vec3 tint = warm > 0.86 ? vec3( 1.0, 0.8, 0.6 ) : mix( vec3( 1.0, 0.97, 0.92 ), vec3( 0.8, 0.88, 1.0 ), warm );
  return tint * smoothstep( w * ( 0.8 + 0.35 * min( b, 1.0 ) ) + 0.02, 0.0, length( q - at ) ) * b * ( 0.95 + 0.05 * sin( uBow.z * ( 1.3 + warm * 3.0 ) + warm * 40.0 ) );
}
// a small dark moon, lit by the sun; "shape" pulls it out of the round
vec3 airMoon( vec3 col, vec3 d, vec4 moon, float radius, float shape ) {
  float edge = max( length( fwidth( d ) ) / radius, 0.02 ); // before the way out below: past it neighbours have no value
  vec3 o = d - moon.xyz; if ( moon.w <= 0.0 || dot( o, o ) > radius * radius * 4.0 ) return col;
  vec3 e1 = normalize( cross( moon.xyz, vec3( 0.3, 1.0, 0.2 ) ) ), e2 = cross( e1, moon.xyz );
  vec2 p = vec2( dot( o, e1 ), dot( o, e2 ) ) / radius; float turn = atan( p.y, p.x );
  p *= vec2( 1.0, 1.0 + 0.38 * shape ) * ( 1.0 + shape * ( 0.07 * sin( turn * 2.0 + 0.8 ) + 0.06 * sin( turn * 3.0 + 2.1 ) ) );
  float r = length( p );
  vec3 n = e1 * p.x + e2 * p.y - moon.xyz * sqrt( max( 0.0, 1.0 - r * r ) );
  float lit = smoothstep( - 0.05, 0.35, dot( n, uSun.xyz ) ), pits = 1.0 - shape * 0.45 * smoothstep( 0.5, 0.75, texture2D( uNoise, p * 0.4 + 0.3 ).b );
  return mix( col, max( col, vec3( 0.74, 0.7, 0.64 ) * ( lit * pits + 0.02 ) ), smoothstep( 1.0 + edge, 1.0 - edge, r ) * moon.w );
}
${AIR_BEHIND}vec3 airSky( vec3 col, vec3 d, float up ) {
  float off = length( d - uSun.xyz ), low = uAirSun.x, pixel = length( fwidth( d ) );
  col = airEven( col, d, off );
  if ( uAirSun.w > 0.0 && d.y > 0.0 ) {
    vec3 s = uStarRot * d;
    // the Milky Way: a narrow uneven band with a dark lane; whole turns of the noise go round it, so it has no seam.
    // It is mostly faint stars: the denser it is, the more cells of a fine layer hold one
    float b = dot( s, normalize( vec3( 0.42, 0.55, - 0.72 ) ) ), along = atan( s.z, s.x ) * 0.15915494;
    float clouds = textureLod( uNoise, vec2( along * 5.0, b * 0.8 ), 0.0 ).r * 0.6 + textureLod( uNoise, vec2( along * 13.0, b * 2.07 + 0.3 ), 0.0 ).a * 0.4;
    float lane = textureLod( uNoise, vec2( along * 8.0, b * 1.27 + 0.5 ), 0.0 ).g, off = b + ( clouds - 0.5 ) * 0.12;
    float milky = exp( - off * off * 60.0 ) * smoothstep( 0.15, 0.9, clouds ) * ( 1.0 - 0.7 * smoothstep( 0.45, 0.7, lane ) * exp( - off * off * 500.0 ) );
    vec3 stars = airStars( s, 62.0, 0.955, 0.36, 1.8, pixel ) + airStars( s, 170.0, 0.88, 0.06, 0.5, pixel );
    if ( milky > 0.03 ) stars += airStars( s, 330.0, 1.0 - 0.75 * milky, 0.045, 0.22, pixel );
    col += ( stars + vec3( 0.0075, 0.0072, 0.0068 ) * milky ) * uAirSun.w * smoothstep( 0.0, 0.2, d.y );
  }
  col = airGlow( col, d, off );
  col = airMoon( col, d, uAirMoonFar, 0.0014, 0.0 );
  col = airMoon( col, d, uAirMoonNear, 0.006, 1.0 );
  if ( uSun.w > 0.0 ) { float edge = max( fwidth( off ), 1e-5 ); col = mix( col, max( col, mix( vec3( 1.0 ), uAirNear.rgb, low * 0.5 ) * 1.1 ), smoothstep( uAirSun.y + edge, uAirSun.y - edge, off ) * uSun.w ); }
  if ( uAirSun.z > 0.0 && d.y > 0.02 ) { // ice, very high and thin: long threads along one wind
    vec2 p = d.xz / ( d.y + 0.12 ); p = vec2( dot( p, vec2( 0.8, 0.6 ) ), dot( p, vec2( - 0.6, 0.8 ) ) ) + uCloud.yz * 0.3;
    float bend = texture2D( uNoise, p * vec2( 0.05, 0.09 ) ).g, threads = texture2D( uNoise, vec2( p.x * 0.07, p.y * 0.55 + bend * 0.5 ) ).r, sheet = texture2D( uNoise, p * 0.06 + 0.4 ).a;
    col = mix( col, uAirIce, uAirSun.z * smoothstep( 0.35, 0.85, sheet ) * ( 0.35 + 0.65 * smoothstep( 0.3, 0.8, threads ) ) * smoothstep( 0.02, 0.22, d.y ) );
  }
  return col;
}
`;
const BASE = 'vec3 col=mix(uHorizon,uZenith,pow(up,.55));';
/** The page's own dusk, stars, sun and moon are not drawn; its clouds only while there are any. A moon a creator gave the world is
 *  (#11978, atmosphere/sky.ts): its text asks for `uMoonUp`. */
const PAGE = ['if(uDusk.w>0.0){', 'if(night>0.0&&d.y>-.02){', 'if(uSun.w>0.0){'] as const, MOON = 'if(uMoon.w>0.0){', OWN_MOON = 'if(uMoonUp>0.0){', CLOUDS = 'if(d.y>0.015){';
export const isSkyDome = (m: THREE.Material) => { const s = m as THREE.ShaderMaterial; return s.isShaderMaterial === true && !!s.uniforms.uZenith && !!s.uniforms.uStarRot; };
export function drawAir(shader: LookShader): boolean {
  const own = shader.fragmentShader.includes(OWN_MOON), page = own ? PAGE : [...PAGE, MOON];
  for (const text of [...page, CLOUDS]) if (!shader.fragmentShader.includes(text)) return false;
  for (const text of page) shader.fragmentShader = shader.fragmentShader.replace(text, () => text.replace('if(', 'if(false&&'));
  shader.fragmentShader = shader.fragmentShader.replace(CLOUDS, () => CLOUDS.replace('if(', 'if(uCloud.x>0.0&&'));
  return insertShaderText(shader, 'fragmentShader', 'void main(){', PARS, 'before') && insertShaderText(shader, 'fragmentShader', BASE, 'col = airSky( col, d, up );')
    // the page's grade (atmosphere/grade.ts) warms what is light toward evening, as the Earth's air does; these colours are
    // the air's own, so that much is taken out beforehand. And a dark, even sky shows the steps of 8 bits: a grain of half a step hides them
    && insertShaderText(shader, 'fragmentShader', '#include <colorspace_fragment>', `{
  float light = smoothstep( 0.45, 1.0, dot( gl_FragColor.rgb, vec3( 0.2126, 0.7152, 0.0722 ) ) ) * uEdenGradeA.w * uEdenGradeA.x;
  vec3 warm = 1.0 + vec3( 0.11, 0.022, - 0.11 ) * light;
  gl_FragColor.rgb = min( gl_FragColor.rgb, warm.b * mix( vec3( 1.0 ), vec3( 0.95, 0.975, 1.0 ), uAirSun.x ) ) / warm; // no brighter than the grade lets blue be, or white turns yellow; a low sun's a little bluer
}
gl_FragColor.rgb += ( h( gl_FragCoord.xy * 0.017 ) - 0.5 ) / 255.0;`);
}

// Land beyond the view's reach (gen-mesh/scenery.mesh.ts) has no lights: it is as bright as the page's sky. Under this one it
// would glow in front of a darker sky. Its haze stays the page's.
const FAR = ['mix(uGroundLit, vec3(uLight), clamp(vW, 0.0, 1.0))', 'uHaze * uLight'] as const;
export const isFarLand = (m: THREE.Material) => { const s = m as THREE.ShaderMaterial; return s.isShaderMaterial === true && FAR.every((text) => s.fragmentShader.includes(text)); };
export function lightFar(shader: LookShader): boolean {
  if (!FAR.every((text) => shader.fragmentShader.includes(text))) return false;
  for (const text of FAR) shader.fragmentShader = shader.fragmentShader.replace(text, () => text.replace(/uLight/g, '(uLight * uAirFar)'));
  shader.fragmentShader = `uniform float uAirFar;\n${shader.fragmentShader.replace('float dims = 1.0;', 'float dims = uAirFar;')}`;   // ranges in relief have their own light (#10774)
  return true;
}
