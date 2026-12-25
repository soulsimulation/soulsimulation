// Sunlight coloured by the panes it comes through (#9615).
//
// The page's shadow maps know shade and no shade, no colour, so panes throw no shadow at all (./pane-glass.ts) and the sun
// comes in white. Here a small picture taken from the sun says for each ray which colour the glass leaves of it and how far
// along the first pane stands; whatever a lit surface gets from the sun is multiplied by that. Ribs keep their shadow in
// the page's own maps, so the picture can be coarse where it matters least: its patches end at the ribs.
//
// Decided, not physical, and not the same for a high sun and a low one:
// Under a high sun a pane changes the hue of the light and hardly its strength (`sunBright`, a share of white light's
// luminance). Real glass of these colours takes two thirds of it, and a patch of teal light on red sand is then the dullest
// place of the floor; it is meant to be the brightest. The glass is pale in the middle and deep at the rim (`sunMiddle`,
// `rimDepth` in ./pane-glass.ts), so red sand stays warm inside a patch, and the patch gets a coloured edge.
// Under a low sun a patch shows its pane's colour, and is darker by about what the pane takes (`lowSunMiddle`,
// `lowSunBright`): long patches of blue and teal beside sand in shade. For both, what lies in a patch sends back a share of
// that light as it came (`sunPale`, `lowSunPale`), as dust does: teal light on the sand's own red would be brown.
//
// No new texture unit: the ground has none left. The light volume (groups/volume.ts) shows lamps after dark, and by day its
// unit is free, so the picture of the panes is that texture's other content: a volume of one layer.
//
// The change at dusk, by the strength of the page's night lights (0 by day, 1 at night), and by the clock of a world whose
// sun sets at about 18:03 and whose daylight goes on until about 19:10:
//   up to 0.38   18:11  the picture: every patch in its pane's colour. The lamps glow, but throw no light yet.
//   0.38 to 0.55 18:19  each patch goes over to the mean colour of all panes: sunlight inside stays coloured, evenly.
//   0.55         18:19  the texture changes hands. Nobody reads it at this moment: the picture's share and the lamps' are 0.
//   0.55 to 0.75 18:27  the lamps' light comes up while the daylight goes down.
// At dawn the same, backwards. Whoever reads the lamps or the panes elsewhere (./air-light.ts) gets the same shares.
import * as THREE from 'three';
import { isPane } from './glass-film.ts';
import { volumeUniforms } from './air-light.ts';
import { CORNER, PARS, paneUniforms, panesNow, SHARED } from './pane-glass.ts';
import { lookPatches, registerLookFrame, registerLookPatch } from './registry.ts';

/** Pixels a side of the picture. Over a shell of a hundred metres one is 10 to 15 cm, about the blur of the sun's own
 *  width at the height of such a roof. */
const SIZE = 1024;
/** Radians the sun goes before the picture is drawn anew, about every four seconds. Under a pane 50 m up its patch has then
 *  moved by 1.5 cm, a small part of one of the picture's pixels. */
const MOVED = 3e-4;
/** Sines of the sun's height between which a low sun's numbers go over to a high one's. Half way patches are grey on red
 *  ground, so it is short: some ten minutes. */
const LOW_TO_HIGH = [0.34, 0.48] as const;
/** Strength of the lamps between which the picture gives way to the mean colour, and between which the lamps are let in. */
const PICTURE_ENDS = [0.38, 0.55] as const, LAMPS_BEGIN = [0.55, 0.75] as const;
/** For another shader that lights something with the sun (shafts in the air): spread these into its uniforms, put PANE_SUN_GLSL
 *  after its precision lines, and multiply the sun's colour at a place of the world by `paneSunlight( place )`. Runs after order
 *  61 in the frame: before that the volume's unit still holds the lamps. */
export const paneSunUniforms = {
  /** World to the picture: across 0 to 1, along the ray 0 to 1. */
  uPaneSun: { value: new THREE.Matrix4() },
  /** How much of the picture is used; its soft step behind a pane, as a share of the way; the whole effect, 0 to 1. */
  uPaneSunHow: { value: new THREE.Vector3() },
  /** Metres outside the box all panes stand in after which none of the colour is left. */
  uPaneSunOutside: { value: 25 },
  /** A box turned by an eighth round the panes: least and most of (x + z) and (x - z), by the root of 2. */
  uPaneSunTurned: { value: new THREE.Vector4() },
  /** `pale` of the record. */
  uPaneSunPale: { value: 0 },
  /** For the ground: `lowSunRed` of the record, and how low the sun is, 0 to 1 (0 too where the record asks for no red). */
  uPaneSunRed: { value: new THREE.Vector2() },
  /** For pale bodies: the power of the light's colour, 1 for as it is; how much stronger it is than the others' light where a
   *  patch is as dark as its middle, and how much darker than clear sunlight that is (below 0: brighter). */
  uPaneSunOnThings: { value: new THREE.Vector3(1, 0, 1) },
  /** The panes' mean colour, and the box all of them stand in. */
  uPaneSunMean: { value: new THREE.Color(1, 1, 1) }, uPaneSunMin: { value: new THREE.Vector3() }, uPaneSunMax: { value: new THREE.Vector3() },
};
/** Needs `uniform sampler3D uVolume;` above it (`volumeUniforms()` in ./air-light.ts has the uniform). */
export const PANE_SUN_GLSL = /* glsl */`
uniform mat4 uPaneSun; uniform float uPaneSunPale, uPaneSunOutside; uniform vec2 uPaneSunRed; uniform vec4 uPaneSunTurned; uniform vec3 uPaneSunOnThings, uPaneSunHow, uPaneSunMean, uPaneSunMin, uPaneSunMax;
// the share of that light, coloured c, that a surface sends back as it came, without its own colour
float paneSunShare( vec3 c ) { return uPaneSunPale * ( 1.0 - min( min( c.r, c.g ), c.b ) / max( max( c.r, c.g ), max( c.b, 1e-4 ) ) ); }
// 1 for light that is clearly blue, 0 for green, olive and warm light
float paneSunBlue( vec3 c ) { return smoothstep( 1.25, 1.75, c.b / max( max( c.r, c.g ), 1e-4 ) ); }
// that share for the ground: under a low sun only of blue light. It has to be seen on red ground, but green light sent back as it
// came, over ground that is red in the light of the sky, is moss
float paneSunGroundShare( vec3 c ) { return paneSunShare( c ) * mix( 1.0, paneSunBlue( c ), uPaneSunRed.y ); }
// that light on ground of its own colour: red sand under green light is olive, so all but blue light keeps as much red as lit
// sand needs to stay redder than it is green
vec3 paneSunOnGround( vec3 c, vec3 own ) {
	return vec3( max( c.r, min( 1.0, uPaneSunRed.x * ( 1.0 - paneSunBlue( c ) ) * c.g * min( own.g / max( own.r, 1e-4 ), 0.6 ) ) ), c.gb );
}
// that light on what is not the ground: ceramic, stems and skin show all of its colour and look painted where red ground only
// looks lit, so they get the light of a thinner pane, colour to a power, and stronger, the more the pane took: clear sunlight
// stays what it is
vec3 paneSunOn( vec3 c ) {
	const vec3 seen = vec3( 0.2126, 0.7152, 0.0722 );
	vec3 thin = pow( max( c, vec3( 1e-4 ) ), vec3( uPaneSunOnThings.x ) );
	float left = dot( c, seen ), gain = 1.0 + uPaneSunOnThings.y * clamp( ( 1.0 - left ) / uPaneSunOnThings.z, 0.0, 1.0 );
	// beside clear sunlight, on pale clay, a pane that made it brighter would be seen at once: the net of light in it too ends below that
	float most = mix( 1.0, 0.95, smoothstep( 0.0, 0.15, 1.0 - min( min( c.r, c.g ), c.b ) / max( max( c.r, c.g ), max( c.b, 1e-4 ) ) ) );
	return thin * min( left * gain, most ) / dot( thin, seen );
}
// 1 in the hall, and less and less outside. Light that comes out of it again has gone through two panes; at full strength it lay on the
// open land for hundreds of metres under a low sun, like paint. Outside is outside the box all panes stand in, or outside the one
// turned by an eighth, which cuts its corners; the two metres are for the panes' corners that nobody looked at
float paneSunHere( vec3 at ) {
	vec2 turned = vec2( at.x + at.z, at.x - at.z ) * 0.70711;
	vec2 straight = max( max( uPaneSunMin.xz - at.xz, at.xz - uPaneSunMax.xz ), 0.0 ); turned = max( max( uPaneSunTurned.xy - turned, turned - uPaneSunTurned.zw ), 0.0 );
	return 1.0 - smoothstep( 2.0, 2.0 + uPaneSunOutside, sqrt( max( dot( straight, straight ), dot( turned, turned ) ) ) );
}
// what panes leave of the sun's light on its way to this place
vec3 paneSunlight( vec3 at ) {
	if ( uPaneSunHow.z <= 0.0 ) return vec3( 1.0 );
	vec3 left = all( greaterThan( at, uPaneSunMin ) ) && all( lessThan( at, uPaneSunMax ) ) ? uPaneSunMean : vec3( 1.0 );
	vec3 p = ( uPaneSun * vec4( at, 1.0 ) ).xyz;
	if ( uPaneSunHow.x > 0.0 && all( greaterThan( p.xy, vec2( 0.0 ) ) ) && all( lessThan( p.xy, vec2( 1.0 ) ) ) ) {
		vec4 pane = textureLod( uVolume, vec3( p.xy, 0.5 ), 0.0 );
		left = mix( left, mix( vec3( 1.0 ), pane.rgb, smoothstep( uPaneSunHow.y, 3.0 * uPaneSunHow.y, p.z - pane.a ) * paneSunHere( at ) ), uPaneSunHow.x );
	}
	return mix( vec3( 1.0 ), left, uPaneSunHow.z );
}`;
/** `BEGINS` is the first line of what the include stands for: another patch may have written it out already. */
const ANCHOR = '#include <lights_fragment_begin>', BEGINS = 'vec3 geometryPosition = - vViewPosition;', INFO = 'getDirectionalLightInfo( directionalLight, directLight );';
const DIRECT = 'RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );';
/** The sun is the first of the lights that come from one direction (it throws a shadow, and those come first). What it lights
 *  through a pane shows a share of that light as it is, whatever its own colour: teal on red sand alone would be brown, and
 *  sand has dust and polish on it that send back every colour. */
export function sunThroughPanes(chunk: string): string | null {
  const at = chunk.indexOf(INFO), hit = at < 0 ? -1 : chunk.indexOf(DIRECT, at); if (hit < 0) return null;
  const of = (name: string) => `material.${name} = mix( material.${name}, vec3( dot( material.${name}, vec3( 0.2126, 0.7152, 0.0722 ) ) ), paneSunPale );`;
  return `${chunk.slice(0, at)}${INFO}
		#if UNROLLED_LOOP_INDEX == 0
		directLight.color *= paneSunColour;
		vec3 paneSunOwn = material.diffuseColor; ${of('diffuseColor')}
		#ifdef STANDARD
		vec3 paneSunBody = material.diffuseContribution; ${of('diffuseContribution')}
		#endif
		#endif${chunk.slice(at + INFO.length, hit)}${DIRECT}
		#if UNROLLED_LOOP_INDEX == 0
		material.diffuseColor = paneSunOwn;
		#ifdef STANDARD
		material.diffuseContribution = paneSunBody;
		#endif
		#endif${chunk.slice(hit + DIRECT.length)}`;
}
type Lit = THREE.Material & { isMeshStandardMaterial?: boolean; isMeshLambertMaterial?: boolean; isMeshPhongMaterial?: boolean; isMeshToonMaterial?: boolean };
registerLookPatch({
  id: 'pane-sun', order: 290, uniforms: paneSunUniforms, // after the volume, whose texture it reads, and after everybody who looks for the line it takes the place of
  applies: (m: Lit, object, record, tier) => tier === 'full' && record.glass.sunlight > 0 && record.glass.thickness > 0 && !!record.subjects.box && record.volume.strength > 0
    && !!(m.isMeshStandardMaterial || m.isMeshLambertMaterial || m.isMeshPhongMaterial || m.isMeshToonMaterial) && !isPane(m, object, record),
  patch: (shader, { material, record, tier }) => {
    const isGround = lookPatches().some((p) => p.id === 'ground' && p.applies(material, null, record, tier)), text = shader.fragmentShader.replace(ANCHOR, () => THREE.ShaderChunk.lights_fragment_begin), lit = sunThroughPanes(text);
    if (!text.includes('uniform sampler3D uVolume;')) return true; // the volume was left out, and said so
    if (!lit || !lit.includes(BEGINS)) return false;
    shader.fragmentShader = lit.replace('uniform sampler3D uVolume;', () => `uniform sampler3D uVolume;\n${PANE_SUN_GLSL}`).replace(BEGINS, () => `vec3 paneSunColour = ${isGround ? 'paneSunOnGround( paneSunlight( vEdenNightWorld ), diffuseColor.rgb )' : 'paneSunOn( paneSunlight( vEdenNightWorld ) )'};\nfloat paneSunPale = ${isGround ? 'paneSunGroundShare' : 'paneSunShare'}( paneSunColour );\n${BEGINS}`);
  },
});

// ---- the picture
const VERTEX = /* glsl */`
attribute vec3 color; varying vec3 vColour, vFacing;
${CORNER}
void main() {
	vFacing = mat3( modelMatrix ) * normal; vColour = color; paneCorner( ( modelMatrix * vec4( position, 1.0 ) ).xyz, vFacing );
	gl_Position = projectionMatrix * modelViewMatrix * vec4( position, 1.0 );
}`;
const FRAGMENT = /* glsl */`
uniform vec3 uColour, uToSun; uniform float uRipple, uBright, uHue;
varying vec3 vColour, vFacing, vPaneAt; varying vec4 vPane;
${PARS}${SHARED}float paneHash( vec3 p ) { p = fract( p * vec3( 0.1031, 0.1030, 0.0973 ) ); p += dot( p, p.yxz + 33.33 ); return fract( ( p.x + p.y ) * p.z ); }
float paneNoise( vec3 p ) {
	vec3 i = floor( p ), f = p - i; f *= f * ( 3.0 - 2.0 * f );
	return mix( mix( mix( paneHash( i ), paneHash( i + vec3( 1, 0, 0 ) ), f.x ), mix( paneHash( i + vec3( 0, 1, 0 ) ), paneHash( i + vec3( 1, 1, 0 ) ), f.x ), f.y ),
		mix( mix( paneHash( i + vec3( 0, 0, 1 ) ), paneHash( i + vec3( 1, 0, 1 ) ), f.x ), mix( paneHash( i + vec3( 0, 1, 1 ) ), paneHash( i + 1.0 ), f.x ), f.y ), f.z );
}
void main() {
	if ( vPane.w <= 0.0 ) discard; // the first face of a slab that a ray meets; where it leaves the shell it is not counted again
	vec3 n = normalize( vFacing ); float cosine = clamp( dot( uToSun, n ), 0.0, 1.0 ), px = max( fwidth( vPane.z ), 1e-5 );
	float mirrored = 0.04 + 0.96 * pow( 1.0 - cosine, 5.0 );
	vec3 left = paneThrough( vColour * uColour, vPane.xyz, cosine, px ) * ( 1.0 - mirrored ) * ( 1.0 - mirrored );
	left *= 1.0 - paneDust( vPaneAt, n, paneInward( vPaneAt, n, vPane.z ), vPane.z, px );
	// the hue of the pane at (nearly) the strength of white light
	float whole = uBright * mix( 0.8, 1.0, smoothstep( 0.0, uPaneDepth.z, vPane.z ) ); // the deep rim is never lighter than the middle
	left *= max( 1.0, whole / max( dot( left, vec3( 0.2126, 0.7152, 0.0722 ) ), 0.02 ) ); left = mix( vec3( dot( left, vec3( 0.2126, 0.7152, 0.0722 ) ) ), left, uHue );
	// soft towards the frame: the sun is not a point
	left *= mix( 0.6, 1.0, smoothstep( 0.0, 0.3, vPane.z ) );
	// melted glass is a little uneven: rays come together along a soft net, as on the floor of a pool
	vec3 net = 0.55 * vPaneAt + 40.0 + 7.0 * vPane.y; net += 0.9 * ( vec3( paneNoise( net + 5.0 ), paneNoise( net + 17.0 ), paneNoise( net + 31.0 ) ) - 0.5 );
	// only ever lighter, thin and few, and most of them where the glass is thick
	float fold = pow( 1.0 - abs( 2.0 * paneNoise( 1.3 * net ) - 1.0 ), 9.0 );
	left *= 1.0 + uRipple * fold * mix( 0.3, 1.0, exp( - max( vPane.z, 0.0 ) / uPaneDepth.z ) );
	gl_FragColor = vec4( left, gl_FragCoord.z );
}`;
/** The picture once more, softened by a pixel or two: read between two pixels it showed them as teeth on a smooth beam.
 *  Where no pane is, the way to the nearest one goes on for three pixels, one further than any colour: between the way to a
 *  pane and no pane at all, a place behind the pane's edge counted as one before it, in clear sunlight. The same where a
 *  much farther pane shows in a slim gap between two near ones: a place between them had a ragged spot of clear sunlight.
 *  A pane that stands nearly along the sun's rays is up to half a metre farther from one pixel to the next, more than the way on
 *  which its light begins: each pixel has the nearest way of those beside it, or the light under its rim was in ragged spots. */
const soft = new THREE.ShaderMaterial({ name: 'panes from the sun, softened', depthTest: false, depthWrite: false, toneMapped: false, uniforms: { uFrom: { value: null as THREE.Texture | null } },
  vertexShader: 'varying vec2 vAt; void main() { vAt = uv; gl_Position = vec4( position.xy, 0.0, 1.0 ); }',
  fragmentShader: /* glsl */`uniform sampler2D uFrom; varying vec2 vAt;
void main() {
	vec4 own = texture2D( uFrom, vAt ); vec3 light = vec3( 0.0 ); float way = 0.0, many = 0.0, nearest = 1.0, beside = own.a;
	for ( int j = - 3; j <= 3; j ++ ) for ( int i = - 3; i <= 3; i ++ ) {
		vec2 off = vec2( float( i ), float( j ) ); vec4 c = texture2D( uFrom, vAt + off / ${SIZE}.0 ); vec2 near = max( 3.0 - abs( off ), 0.0 );
		light += c.rgb * near.x * near.y; float w = ( 4.0 - abs( off.x ) ) * ( 4.0 - abs( off.y ) ) * step( c.a, 0.9999 ); way += c.a * w; many += w; nearest = min( nearest, c.a ); if ( max( abs( off.x ), abs( off.y ) ) < 1.5 ) beside = min( beside, c.a );
	}
	gl_FragColor = vec4( light / 81.0, own.a > 0.9999 ? ( many > 0.0 ? way / many : own.a ) : own.a - nearest > 0.03 ? nearest : beside );
}` }), whole = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), soft); whole.frustumCulled = false;
const page = new THREE.Scene().add(whole);
const flat = new THREE.Scene(), eye = new THREE.OrthographicCamera(), toSun = { value: new THREE.Vector3(0, 1, 0) }, /** as `uPaneDepth`, for the light */ depth = { value: new THREE.Vector3(1, 1, 1) }, ripple = { value: 0 }, bright = { value: 0 }, hue = { value: 1 };
flat.matrixWorldAutoUpdate = false;
let target: THREE.WebGL3DRenderTarget | null = null, first: THREE.WebGLRenderTarget | null = null, drawnFor = -1, deep = 1;
/** The volume's own texture while the picture is in its place. */
let kept: { texture: THREE.Data3DTexture | null } | null = null;
const box = new THREE.Box3(), part = new THREE.Box3(), corner = new THREE.Vector3(), middle = new THREE.Vector3(), least = new THREE.Vector3(), most = new THREE.Vector3(), sun = new THREE.Vector3(), drawnAt = new THREE.Vector3(), clear = new THREE.Color();
const UNIT = new THREE.Matrix4().makeScale(0.5, 0.5, 0.5).setPosition(0.5, 0.5, 0.5);

function letGo() {
  for (const m of worn.values()) m.dispose(); worn.clear(); flat.clear();
  target?.dispose(); first?.dispose(); target = first = null; drawnFor = -1; paneSunUniforms.uPaneSunHow.value.set(0, 0, 0);
}
/** One draw of each mesh of panes, as the sun sees them. */
/** One material for all panes of a colour. It stays when panes come and go: with the last of them its program would go as
 *  well, and be linked anew each time a part of a shell is drawn at another level of detail. */
const worn = new Map<string, THREE.ShaderMaterial>();
function materialOf({ r, g, b }: THREE.Color): THREE.ShaderMaterial {
  const key = `${r} ${g} ${b}`; let m = worn.get(key);
  if (!m) worn.set(key, m = new THREE.ShaderMaterial({ name: 'panes from the sun', vertexShader: VERTEX, fragmentShader: FRAGMENT, side: THREE.FrontSide, transparent: true, depthTest: false, depthWrite: false, toneMapped: false,
      uniforms: { ...paneUniforms, uPaneDepth: depth, uColour: { value: new THREE.Color(r, g, b) }, uToSun: toSun, uRipple: ripple, uBright: bright, uHue: hue },
      // of two shells in a row both take from the light, and the nearer one says where it begins
      blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.ZeroFactor, blendDst: THREE.SrcColorFactor, blendEquationAlpha: THREE.MinEquation, blendSrcAlpha: THREE.OneFactor, blendDstAlpha: THREE.OneFactor }));
  return m;
}
function setUp(panes: readonly THREE.Mesh[]) {
  flat.clear(); box.makeEmpty();
  for (const { geometry, matrixWorld, material } of panes) {
    const mesh = new THREE.Mesh(geometry, materialOf((material as THREE.MeshStandardMaterial).color));
    mesh.matrixAutoUpdate = false; mesh.frustumCulled = false; mesh.matrix.copy(matrixWorld); mesh.matrixWorld.copy(matrixWorld); flat.add(mesh);
    if (!geometry.boundingBox) geometry.computeBoundingBox();
    box.union(part.copy(geometry.boundingBox!).applyMatrix4(matrixWorld));
  }
  const now = new Set(flat.children.map((m) => (m as THREE.Mesh).material)); if (now.size) for (const [key, m] of worn) if (!now.has(m)) { m.dispose(); worn.delete(key); }
}
/** The box of `uPaneSunTurned`, by up to some thousand corners of each mesh. */
export function turnedBox(panes: readonly THREE.Mesh[], out: THREE.Vector4): THREE.Vector4 {
  out.set(Infinity, Infinity, -Infinity, -Infinity);
  for (const { geometry: { attributes: { position } }, matrixWorld } of panes) for (let i = 0, step = Math.max(1, Math.floor(position.count / 8192)); i < position.count; i += step) {
    const { x, z } = corner.fromBufferAttribute(position as THREE.BufferAttribute, i).applyMatrix4(matrixWorld), a = (x + z) * Math.SQRT1_2, b = (x - z) * Math.SQRT1_2;
    out.set(Math.min(out.x, a), Math.min(out.y, b), Math.max(out.z, a), Math.max(out.w, b));
  }
  return out;
}
/** The mean of what the panes leave of light that comes straight through them, by some of their corners. */
export function paneMean(panes: readonly THREE.Mesh[], thickness: number, out: THREE.Color, bright = 0, hue = 1, depth = 1): THREE.Color {
  let r = 0, g = 0, b = 0, n = 0;
  for (const { geometry: { attributes: { color, _pane: pane } }, material } of panes) {
    const { color: own } = material as THREE.MeshStandardMaterial;
    for (let i = 0, step = Math.max(1, Math.floor(color.count / 512)); i < color.count; i += step) {
      const way = depth * (pane.getX(i) || thickness) / thickness, through = (c: number) => Math.max(c, 0.002) ** way;
      r += through(color.getX(i) * own.r); g += through(color.getY(i) * own.g); b += through(color.getZ(i) * own.b); n++;
    }
  }
  if (!n) return out.setRGB(1, 1, 1);
  const light = 0.2126 * r + 0.7152 * g + 0.0722 * b, grey = light * (1 - hue); // drawn as bright as the patches are
  return out.setRGB(r * hue + grey, g * hue + grey, b * hue + grey).multiplyScalar(Math.max(0.92 / n, bright / Math.max(light, 1e-6)));
}
/** Look from the sun so that all of the box is in sight, however it stands. Returns how deep the view is, in metres. */
export function lookFromSun(of: THREE.Box3, towardsSun: THREE.Vector3, camera: THREE.OrthographicCamera): number {
  const away = of.getSize(least).length() / 2 + 1;
  camera.up.set(0, 1, 0); if (Math.abs(towardsSun.y) > 0.999) camera.up.set(0, 0, 1);
  of.getCenter(middle); camera.position.copy(middle).addScaledVector(towardsSun, away); camera.lookAt(middle); camera.updateMatrixWorld(true);
  least.setScalar(Infinity); most.setScalar(-Infinity);
  for (let i = 0; i < 8; i++) { corner.set(i & 1 ? of.max.x : of.min.x, i & 2 ? of.max.y : of.min.y, i & 4 ? of.max.z : of.min.z).applyMatrix4(camera.matrixWorldInverse); least.min(corner); most.max(corner); }
  Object.assign(camera, { left: least.x - 0.5, right: most.x + 0.5, bottom: least.y - 0.5, top: most.y + 0.5, near: 0, far: 2 * away }); camera.updateProjectionMatrix();
  return 2 * away;
}
function draw(renderer: THREE.WebGLRenderer, softened: boolean) {
  target ??= new THREE.WebGL3DRenderTarget(SIZE, SIZE, 1, { type: THREE.HalfFloatType, format: THREE.RGBAFormat, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, generateMipmaps: false, depthBuffer: false });
  const was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel(), alpha = renderer.getClearAlpha(), { autoClear } = renderer, { autoUpdate, needsUpdate } = renderer.shadowMap;
  renderer.getClearColor(clear);
  try {
    renderer.shadowMap.autoUpdate = false; renderer.shadowMap.needsUpdate = false; renderer.autoClear = false;
    if (softened) first ??= new THREE.WebGLRenderTarget(SIZE, SIZE, { type: THREE.HalfFloatType, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, generateMipmaps: false, depthBuffer: false });
    renderer.setRenderTarget(softened ? first : target, 0); renderer.setClearColor(0xffffff, 1); renderer.clear(true, false, false); renderer.render(flat, eye);
    if (softened) { soft.uniforms.uFrom.value = first!.texture; renderer.setRenderTarget(target, 0); renderer.render(page, eye); }
  } finally { renderer.setClearColor(clear, alpha); renderer.autoClear = autoClear; renderer.shadowMap.autoUpdate = autoUpdate; renderer.shadowMap.needsUpdate = needsUpdate; renderer.setRenderTarget(was, face, level); }
}
/** The volume gets its own texture back, before it looks at it. */
function handBack() {
  const slot = volumeUniforms()?.uVolume;
  if (kept && slot) { if (slot.value === target?.texture as unknown) slot.value = kept.texture; else kept.texture?.dispose(); }
  kept = null;
}
registerLookFrame({ id: 'pane-sun-before', order: -90, frame: handBack });
registerLookFrame({
  id: 'pane-sun', order: 61, // after the panes, and the volume
  start: () => () => { handBack(); letGo(); },
  frame({ renderer, light, night, tier, changed, whole, record: { glass: v, volume, subjects } }) {
    const { meshes: panes, version } = panesNow, lamps = volumeUniforms();
    if (!(v.sunlight > 0) || !(v.thickness > 0) || !subjects.box || !(volume.strength > 0) || tier !== 'full' || !panes.length || !lamps) { if (drawnFor >= 0) letGo(); return; }
    const dark = night || 0, picture = 1 - THREE.MathUtils.smoothstep(dark, ...PICTURE_ENDS), anew = version !== drawnFor || changed;
    if (anew) { setUp(panes); paneSunUniforms.uPaneSunMin.value.copy(box.min); paneSunUniforms.uPaneSunMax.value.copy(box.max); turnedBox(panes, paneSunUniforms.uPaneSunTurned.value); paneMean(panes, v.thickness, paneSunUniforms.uPaneSunMean.value, v.lowSunBright, v.lowSunHue, (v.lowSunMiddle + v.rimDepth) / 2); ripple.value = v.ripple; drawnFor = version; drawnAt.setScalar(0); }
    paneSunUniforms.uPaneSunHow.value.set(picture, 0, Math.min(1, v.sunlight));
    lamps.uVolumeLight.value.multiplyScalar(THREE.MathUtils.smoothstep(dark, ...LAMPS_BEGIN)); // one texture, one content
    if (!(picture > 0)) return;
    sun.copy(light.sun.position).sub(light.sun.target.position).normalize();
    if (!target || sun.distanceToSquared(drawnAt) > MOVED ** 2) {
      deep = lookFromSun(box, sun, eye); paneSunUniforms.uPaneSun.value.multiplyMatrices(UNIT, eye.projectionMatrix).multiply(eye.matrixWorldInverse);
      const high = THREE.MathUtils.smoothstep(sun.y, ...LOW_TO_HIGH), at = (low: number, noon: number) => THREE.MathUtils.lerp(low, noon, high);
      bright.value = at(v.lowSunBright, v.sunBright); hue.value = at(v.lowSunHue, v.sunHue); paneSunUniforms.uPaneSunPale.value = at(v.lowSunPale, v.sunPale); paneSunUniforms.uPaneSunRed.value.set(at(v.lowSunRed, 0), v.lowSunRed > 0 ? 1 - high : 0);
      const middle = at(v.lowSunMiddle, v.sunMiddle), thinner = v.sunOnThings !== 0 && middle > v.sunOnThings;
      paneSunUniforms.uPaneSunOnThings.value.set(thinner ? v.sunOnThings / middle : 1, thinner ? v.sunBright / Math.max(bright.value, 1e-3) - 1 : 0, 1 - bright.value || 1e-3);
      depth.value.set(middle, v.rimDepth, Math.max(v.sunRimWidth, 1e-3));
      toSun.value.copy(sun); if (whole(() => draw(renderer, v.sunSoft), true)) drawnAt.copy(sun); else drawnAt.setScalar(0); // again in the next frame
    }
    if (!target) return; // not even begun: the driver is still at the last programs, and the cover is up (#10212)
    paneSunUniforms.uPaneSunHow.value.y = 0.15 / deep;
    kept = { texture: lamps.uVolume.value }; lamps.uVolume.value = target!.texture as unknown as THREE.Data3DTexture;
  },
});
