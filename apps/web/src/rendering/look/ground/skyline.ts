// #9942: the land that no foot reaches: the plain out to the horizon and the ranges on it. The page draws them as one flat
// picture round the camera, painted and without lights (gen-mesh/scenery.mesh.ts, `panorama`), so it can never quite be the
// ground it goes on from. While this is ready that picture is hidden, and the same land stands there as two shapes under the
// scene's own lights: a plain of the ground's own make, with low rises on it that end in no ruled line, and for each range
// one view of a worked out relief (massif.ts) that keeps the outline, place and distance the world gives it.
//
// The view ends at about 2.4 km. What lies beyond is drawn at its true place on the screen but with a depth of its own, in a
// thin slice before the sky, nearer things before farther ones.
import * as THREE from 'three';
import { BEFORE_SKY, SKY_DEPTH } from '../../../atmosphere/sky-depth.ts';
import { insertShaderText } from '../material-hooks.ts';
import type { LookShader } from '../registry.ts';
import { airOf } from '../sky/air.ts';
import { AIR_BEHIND, AIR_UNIFORMS, domeUniforms } from '../sky/dome.ts';
import { FarDesk, type Asked, type Turn } from './far-desk.ts';
import { BIN, CLEAR, crestAt, DEG, ease, LOW, plainLight, sideLight, walkedOf, type Bare, type Lit, type Plain, type PlainAsk, type Range, type Sun, type Walked } from './far-shapes.ts';
import { noise, type Crest, type Relief } from './massif.ts';

/** Metres: where the slice begins (as the page has it), and how the earth falls away (gen-mesh/scenery.mesh.ts, `uK`). */
const NEAR_CAP = 2100, FALLS = (1 - 0.13) / (2 * 6371000);
/** Texels a degree of a range's picture: a screen of 1080 rows and 45 degrees has 24. Behind much air fewer are enough. */
const TEXELS = 36, WIDEST = 4096, TALLEST_ROWS = 512;
/** The first, rough picture of a range has this share of them. */
const ROUGH = 0.3;
/** And where no worker starts, the first has this share: the page works that out in one frame. */
const POOR = 0.12;

const FOOT = 3200;
export const farUniforms = {
  /** x: 1 over the metres of air that leave a third, on the plain; y: 1 with a sky of the look's own; z: 1 over the metres up
   *  to which the ground's dust lies before a range's foot. */
  uFarAir: { value: new THREE.Vector4(0, 0, 1 / FOOT, 0) },
  uHorizon: { value: new THREE.Color() }, uZenith: { value: new THREE.Color() }, uSun: { value: new THREE.Vector4(0, 1, 0, 0) }, uDusk: { value: new THREE.Vector4() },
  uAirAround: domeUniforms.uAirAround, uAirNear: domeUniforms.uAirNear, uAirSun: domeUniforms.uAirSun, uAirDust: domeUniforms.uAirDust, uAirAfter: domeUniforms.uAirAfter,
};
type Sky = { uZenith: { value: THREE.Color }; uHorizon: { value: THREE.Color }; uDusk: { value: THREE.Vector4 }; uSun: { value: THREE.Vector4 } };
/** The sky as it is drawn just now, for the air before the far land. */
export function readFarSky(scene: THREE.Scene, metres: number, kind: Parameters<typeof airOf>[0], drawn: boolean) {
  const sky = (scene.userData.skyNow as (() => Sky | null) | undefined)?.() ?? null, u = farUniforms;
  u.uFarAir.value.set(sky && metres > 0 ? 1 / metres : 0, drawn && airOf(kind) ? 1 : 0, 1 / FOOT, 0); if (!sky) return;
  u.uHorizon.value.copy(sky.uHorizon.value); u.uZenith.value.copy(sky.uZenith.value); u.uSun.value.copy(sky.uSun.value); u.uDusk.value.copy(sky.uDusk.value);
}

/** A place beyond the view: where the earth's curve puts it, at a depth in the slice. That ends just before the page's sky
 *  (atmosphere/sky-depth.ts), and 20 steps of the depth buffer lie in it for each doubling of the distance, up to 262 km. In a long
 *  view the sky stands farther back and the slice is a third as thick: so it fits behind a land that ends as far as 5.6 km away. */
export const SLICE = 2.4e-6, SLICE_LONG = 8e-7, DOUBLINGS = 7;
const PLACE = /* glsl */`
  if ( projectionMatrix[ 2 ][ 3 ] == 0.0 ) gl_Position = vec4( 2.0, 2.0, 2.0, 1.0 ); // a map shows no horizon
  else {
    float farAway = max( length( transformed.xz - cameraPosition.xz ), 1.0 );
    gl_Position.z = ( uSkyDepth - ${BEFORE_SKY.toExponential()} - ( uSkyDepth > 0.999995 ? ${SLICE_LONG.toExponential()} : ${SLICE.toExponential()} ) * clamp( log2( 262144.0 / farAway ), 0.0, ${DOUBLINGS.toFixed(1)} ) ) * gl_Position.w;
  }`;
/** Ranges stand round the eye, as in the page's picture. */
const ROUND = 'transformed.xz += cameraPosition.xz;';
const FALL = `{ vec2 farOff = transformed.xz - cameraPosition.xz; transformed.y -= dot( farOff, farOff ) * ${FALLS.toExponential(4)}; }`;
function farVertex(shader: LookShader, first = '', cap = NEAR_CAP): boolean {
  shader.uniforms.uSkyDepth = SKY_DEPTH; shader.vertexShader = `uniform float uSkyDepth;\n${shader.vertexShader}`;
  return insertShaderText(shader, 'vertexShader', '#include <begin_vertex>', `${first}\n${FALL}`) && insertShaderText(shader, 'vertexShader', '#include <project_vertex>', PLACE)
    && insertShaderText(shader, 'vertexShader', '#include <fog_vertex>', `#ifdef USE_FOG\nvFogDepth = min( vFogDepth, ${cap.toFixed(1)} );\n#endif`); // the scene's fog as at the end of the view: beyond, the air below counts
}
/** The air before what is far away: the sky just behind it takes over with distance, so that the last rise fades and does not end. */
/** Metres at which the scene's own fog stops counting before a range, for the plain it is the end of the view: rock stands out of the
 *  dust that lies on the ground. */
const ROCK_CAP = 900;
/** Metres of air at most before the plain and the feet of ranges: the dust in it comes from that ground and has its colour, so more of it
 *  would only draw a pale seam where they meet. */
const HAZE = 18000;
/** The same before the plain where it is seen past near land: with more of it the plain is a pale strip, lighter at noon than that land and than the feet of the ranges behind. */
const HAZE_PLAIN = 11000;
/** Where near land hides a range's foot, its flank would begin at that edge as clear as at the crest. So at most `VEIL` of a flank comes through
 *  low down, and all of it from `VEIL_TOP` times `FOOT` up. What far air has made paler already stays as it is: the least counts. */
const VEIL = 0.5, VEIL_FROM = 0.1, VEIL_TOP = 2.8;
export function farAir(shader: LookShader, rock = false): boolean {
  if (!insertShaderText(shader, 'fragmentShader', '#include <fog_fragment>', /* glsl */`#ifdef USE_FOG
if ( uFarAir.x > 0.0 && ! isOrthographic ) {
  vec3 farTo = vEdenAtmosW - cameraPosition; float farAway = length( farTo ), farUp = max( farTo.y, 0.0 ) * uFarAir.z;
  // under a low sun the dust that lies on the ground shines, and the more of it one looks through: the last kilometres go over into the sky
  float farLow = ( 1.0 - smoothstep( 0.06, 0.42, uSun.y ) ) * smoothstep( - 0.25, - 0.05, uSun.y ), farIn = clamp( farAway - 2600.0, 0.0, 10000.0 ), farDust = exp( - farLow * farIn * farIn / ( farIn + 1500.0 ) / 4000.0 );
${rock ? /* glsl */`float farLeft = min( 1.0, 1.3 * exp( - vRock.w * uFarAir.x * 0.33 ) );
  farLeft = mix( min( farLeft, max( 0.30, 0.72 * farDust * exp( - min( vRock.w, ${HAZE.toFixed(1)} ) * uFarAir.x ) ) ), farLeft, smoothstep( 0.0, 1.0, farUp ) );
  farLeft = min( farLeft, mix( ${VEIL.toFixed(2)}, 1.0, smoothstep( ${VEIL_FROM.toFixed(2)}, ${VEIL_TOP.toFixed(2)}, farUp ) ) );` // more of a flank comes through than of the ground at its foot, and there still enough that dark rock over a dark plain has no white seam between
    : `float farLeft = farDust * exp( - clamp( farAway - ${NEAR_CAP.toFixed(1)}, 0.0, ${HAZE_PLAIN.toFixed(1)} ) * uFarAir.x );`}
  vec3 farDir = farTo / farAway; farDir = normalize( vec3( farDir.x, max( farDir.y, 0.0 ) * 0.35, farDir.z ) ); // the air is that of low down
  vec3 farSky = mix( uHorizon, uZenith, pow( max( farDir.y, 0.0 ), 0.55 ) );
  if ( uFarAir.y > 0.5 ) { float off = length( farDir - uSun.xyz ); farSky = airEven( farSky, farDir, off ); if ( uAirAfter.z > 0.0 ) farSky += airAfterglow( farDir ); farSky = airGlow( farSky, farDir, off ); }
  else farSky += uDusk.rgb * uDusk.w * exp( - max( farDir.y + 0.02, 0.0 ) * 6.0 ) * ( 0.2 + 0.8 * pow( max( dot( normalize( farDir.xz ), normalize( uSun.xz + 1e-5 ) ), 0.0 ), 2.0 ) );
  gl_FragColor.rgb = mix( linearToOutputTexel( vec4( farSky, 1.0 ) ).rgb, gl_FragColor.rgb, farLeft );
}
#endif`, 'before')) return false;
  shader.fragmentShader = `${AIR_UNIFORMS}\nuniform vec4 uFarAir, uSun, uDusk; uniform vec3 uHorizon, uZenith;\n${AIR_BEHIND}${shader.fragmentShader}`; return true;
}

/** Reads the ranges back from that picture; null: there is water at the horizon, which stays the page's. */
/** Degrees over which the end of a range comes down to the plain. */
const NOSE = 4;
export function rangesOf(geometry: THREE.BufferGeometry): Range[] | null {
  const p = geometry.attributes.position, far = geometry.attributes.far; if (!p || !far) return null;
  const by = new Map<number, { away: number; high: Float32Array }>(), n = Math.round(360 / BIN);
  for (let i = 0; i < p.count; i++) {
    const layer = far.getZ(i); if (layer <= 0) { if (layer < -0.501) return null; continue; }
    let r = by.get(layer); if (!r) by.set(layer, r = { away: far.getX(i), high: new Float32Array(n).fill(-1) });
    const at = ((Math.atan2(p.getX(i), -p.getZ(i)) / DEG + 360) % 360) / BIN, y = p.getY(i);
    for (const k of [Math.floor(at + 0.1), Math.ceil(at - 0.1)]) r.high[k % n] = Math.max(r.high[k % n], y);
  }
  const ranges = [...by].map(([layer, { away, high }]) => {
    // it begins after the longest stretch without it
    let gap = 0, end = 0; for (let s = 0; s < n; s++) { let l = 0; while (l < n && high[(s + l) % n] <= 0.5) l++; if (l > gap) { gap = l; end = s + l; } if (l === n) break; }
    const start = gap ? end % n : 0, count = n - gap, crest = new Float32Array(Math.max(2, count + (gap ? 0 : 1)));
    for (let i = 0; i < crest.length; i++) crest[i] = Math.max(0, high[(start + i) % n]);
    // single teeth in the picture's outline would stand as towers in a relief; and a range that stops short ends in a nose
    for (let k = 0; k < 4; k++) { let was = crest[0]; for (let i = 1; i < crest.length - 1; i++) { const own = crest[i]; crest[i] = own * 0.5 + (was + crest[i + 1]) * 0.25; was = own; } }
    return { from: start * BIN, to: (start + crest.length - 1) * BIN, away, layer, crest };
  }).filter((r) => r.to - r.from > 1 && r.crest.some((y) => y > 1));
  // an end that no nearer range stands before
  const open = ranges.map((r) => r.to - r.from > 359 ? [false, false] : [r.from, r.to].map((b) => !ranges.some((o) => o.away < r.away && crestAt(o, b) / o.away > 0.5 * Math.max(crestAt(r, r.from + NOSE), crestAt(r, r.to - NOSE)) / r.away)));
  ranges.forEach((r, k) => { for (let i = 0; i < r.crest.length; i++) for (const [end, at] of [[0, i], [1, r.crest.length - 1 - i]]) if (open[k][end] && at * BIN < NOSE) { const t = at * BIN / NOSE, bent = t + 1.6 * t * (1 - t) * (noise(at * BIN * 0.8, r.layer, 7 + end) - 0.4); r.crest[i] *= Math.min(1, Math.max(0, bent)); } });
  return ranges;
}

export const rockUniforms = { uRockDust: { value: new THREE.Color() }, uRockSand: { value: new THREE.Color() }, uRockStone: { value: new THREE.Color() } };
export const ROCK_PARS = /* glsl */`uniform sampler2D uRockSide, uRockLit; uniform vec3 uRockDust, uRockSand, uRockStone; varying vec4 vRock; varying vec2 vRockWay;`;
/** Colour, slope and roughness of a mountain side. `rockLit` is how much of the sun reaches it, `rockOpen` how much of the sky. */
export const ROCK_MAIN = /* glsl */`
float rockLit = 1.0, rockOpen = 1.0;
{
  vec4 side = texture2D( uRockSide, vRock.xy ), more = texture2D( uRockLit, vRock.xy );
  float across = side.r * 2.0 - 1.0, up = side.g, towards = sqrt( max( 0.0, 1.0 - across * across - up * up ) );
  vec3 rockN = normalize( vec3( across * - vRockWay.y - towards * vRockWay.x, up, across * vRockWay.x - towards * vRockWay.y ) );
  normal = normalize( ( viewMatrix * vec4( rockN, 0.0 ) ).xyz );
  rockLit = more.r; rockOpen = side.b; float rubble = side.a, bed = more.g;
  // hard beds are dark basalt, soft ones rust; dust of the plain lies on what is flat, and the rubble is as much dust as stone
  vec3 stone = mix( uRockDust * vec3( 0.76, 0.60, 0.51 ), uRockSand * vec3( 1.08, 0.92, 0.84 ), smoothstep( 0.10, 0.80, bed ) * 0.9 );
  vec3 plain = mix( uRockDust, uRockSand, 0.22 ), rock = mix( stone, plain, smoothstep( 0.60, 0.92, up ) * 0.85 );
  diffuseColor.rgb = mix( rock, mix( plain, stone, 0.30 * vRock.y / ( vRock.y + 0.10 ) ), rubble * 0.90 );
  // the plain climbs into the foot: its colour, as light as the ground's own make has it there, and its light from above
  float foot = 1.0 - smoothstep( 0.0, 900.0, vRock.z ); diffuseColor.rgb = mix( diffuseColor.rgb, plain * 1.3, foot * 0.9 );
  normal = normalize( mix( normal, ( viewMatrix * vec4( 0.0, 1.0, 0.0, 0.0 ) ).xyz, foot * 0.8 ) ); rockLit = mix( rockLit, 1.0, foot * 0.7 ); rockOpen = mix( rockOpen, 1.0, foot * 0.8 );
  roughnessFactor = 1.0;
}`;
// no shine: a flank seen at a flat angle would mirror the sky as a white line
export const ROCK_LIT = /* glsl */`reflectedLight.directDiffuse *= rockLit; reflectedLight.indirectDiffuse *= 0.35 + 0.65 * rockOpen; reflectedLight.directSpecular = reflectedLight.indirectSpecular = vec3( 0.0 );`;
export const rockPatch = (shader: LookShader) => insertShaderText(shader, 'fragmentShader', '#include <common>', ROCK_PARS) && insertShaderText(shader, 'fragmentShader', '#include <normal_fragment_maps>', ROCK_MAIN) && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', ROCK_LIT);

export function plainGeometry({ position, normal, index, lit }: Plain): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(position, 3)); g.setAttribute('normal', new THREE.BufferAttribute(normal, 3)); g.setAttribute('sunlit', new THREE.BufferAttribute(lit, 1, true)); g.setIndex(new THREE.BufferAttribute(index, 1));
  return g;
}
type Shown = { range: Range; side: Relief | null; light: THREE.DataTexture | null; picture: THREE.DataTexture | null; mesh: THREE.Mesh };
type SideAsk = { side: Crest; lit: Lit };
type Asks = { floor: Asked<{ plain: PlainAsk }>; rough: Asked<SideAsk>[]; fine: Asked<SideAsk>[]; poor: (() => SideAsk)[] };
/** The shape of what has none yet. */
const nothing = () => { const g = new THREE.BufferGeometry(); for (const name of ['position', 'normal']) g.setAttribute(name, new THREE.BufferAttribute(new Float32Array(9), 3)); return g; };
const texture = (data: Uint8Array, w: number, h: number) => { const t = new THREE.DataTexture(data as Uint8Array<ArrayBuffer>, w, h, THREE.RGBAFormat); t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.generateMipmaps = true; t.anisotropy = 2; t.needsUpdate = true; return t; };


/** Metres of air before a range at a bearing. The picture has each at one distance; land runs on: towards an end it comes nearer to the
 *  distance of the range that goes on from there, or draws back where none does. So the air changes within a range, not only between two. */
export function airBefore(range: Range, ranges: readonly Range[]): (degrees: number) => number {
  const span = range.to - range.from, near = (a: number, b: number) => Math.abs(((a - b) % 360 + 540) % 360 - 180) < 8;
  const [left, right] = [range.from, range.to].map((end, k) => { if (span > 359) return 0; const next = ranges.find((o) => o !== range && near(k ? o.from : o.to, end)); return next ? 0.4 * (next.away - range.away) : 0.25 * range.away; });
  return (b) => { const u = (b - range.from) / span; return range.away + left * (1 - ease(0, 0.5, u)) + right * ease(0.5, 1, u); };
}

/** A material wears the look only after it was drawn once (../runtime.ts, `collect`), and then its program is made: until then it
 *  would stand there bare and grey. So what is new is drawn unseen so many times. */
const UNSEEN = 3;
/** What wind and frost have left of a range's edge at a bearing, 1 all of it: a few broad notches, none like the next, here close
 *  together and there far apart, and small teeth on some stretches only. */
export function worn(bearing: number, layer: number): number {
  const ease = (a: number, b: number, v: number) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
  const b = bearing + 1.6 * noise(bearing * 0.31, layer, 94), rough = 0.45 + 1.4 * ease(0.3, 0.8, noise(bearing * 0.43, layer, 95));
  return 1 - 0.085 * ease(0.40, 1, noise(b * 0.83, layer, 91)) * (0.3 + 1.1 * noise(b * 0.37, layer, 96)) - rough * (0.018 * noise(b * 3.9, layer, 92) + 0.008 * noise(b * 13, layer, 93));
}
/** The far land of one page's picture. Worked out a little a frame: first the plain, `ready` once the ranges stand there too. */
export class Skyline {
  readonly group = new THREE.Group();
  ready = false;
  readonly rocks: THREE.MeshStandardMaterial[] = [];
  readonly picture: THREE.Mesh;
  /** Sends a picture to the card now, not in the frame that first draws it. */
  send: (picture: THREE.Texture) => void = () => {};
  private watched = true;
  /** Metres of air that leave a third of what lies behind them: the world's own number. */
  readonly air: number;
  private readonly shown = new Map<Range, Shown>();
  private readonly unseen = new Map<THREE.Material, number>();
  /** Drawn since the last step: behind the arrival card many steps go by without a frame. */
  private readonly drawn = new Set<THREE.Material>();
  /** What has no shape yet: it stands in the scene, so that its program is linked with all the others, and is not seen. */
  private readonly empty = new Set<THREE.Material>();
  private work: Generator<Turn, void, void> | null = null;
  private asks: Asks | null = null;
  private readonly desk: FarDesk;
  private readonly sun = new THREE.Vector3(0, 0, 0);
  private readonly plain: THREE.MeshStandardMaterial;
  private readonly level: number;
  private readonly ranges: readonly Range[];
  private readonly ring: THREE.Mesh | null;
  private readonly floor: THREE.Mesh;
  private readonly middle = new THREE.Vector2();
  /** The fine ranges stand too: nothing more is to come. */
  done = false;
  /** The page's flat picture; what the plain is drawn with; the ring of land between, if there is one. */
  constructor(picture: THREE.Mesh, ranges: Range[], plain: THREE.MeshStandardMaterial, ring: THREE.Mesh | null, desk = new FarDesk()) {
    this.desk = desk; const { uBase, uVis } = (picture.material as THREE.ShaderMaterial).uniforms; this.level = uBase.value as number; this.air = uVis.value as number;
    this.picture = picture; this.plain = plain; this.ranges = ranges; this.ring = ring; this.group.name = 'look far land'; this.group.userData.lookFar = true; this.group.userData.cameraTransparent = true;
    this.floor = this.put(new THREE.Mesh(nothing(), plain), 1e6 - 2); this.floor.name = 'look far plain';
    for (const range of ranges) {
      const material = new THREE.MeshStandardMaterial({ roughness: 1, metalness: 0 }); material.name = 'look far rock'; this.rocks.push(material);
      const own = { uRockSide: { value: null as THREE.Texture | null }, uRockLit: { value: null as THREE.Texture | null } }; material.userData.rock = own;
      material.onBeforeCompile = (shader) => {
        Object.assign(shader.uniforms, own); shader.vertexShader = `attribute vec4 rock; varying vec4 vRock; varying vec2 vRockWay;\n${shader.vertexShader}`;
        if (!farVertex(shader, `${ROUND} vRock = rock; vRockWay = normal.xz;`, ROCK_CAP)) throw Error('far land: the shader text it edits is not there');
      }; material.customProgramCacheKey = () => 'look far rock';
      const mesh = this.put(new THREE.Mesh(nothing(), material), 1e6 - 1); mesh.name = 'look far rock'; this.shown.set(range, { range, mesh, side: null, light: null, picture: null });
    }
  }
  private put(mesh: THREE.Mesh, order: number) { mesh.frustumCulled = false; mesh.renderOrder = order; mesh.castShadow = mesh.receiveShadow = false; mesh.raycast = () => {}; mesh.userData.lookFar = true; mesh.userData.cameraTransparent = true; mesh.matrixAutoUpdate = false; const m = mesh.material as THREE.Material; m.colorWrite = m.depthWrite = false; this.unseen.set(m, UNSEEN); this.empty.add(m); mesh.onBeforeRender = () => { this.drawn.add(m); }; this.group.add(mesh); return mesh; }
  /** The plain is there, with its shadows and its own look; the ranges may still be the picture's. It lies before the picture. */
  get plainReady() { return !this.unseen.has(this.plain); }
  /** It was in the scene before the first link and wears the look already: no frame need go by unseen. */
  linked() { for (const m of this.unseen.keys()) this.unseen.set(m, 0); }
  /** Asks for all of it, with its light: the plain, a rough picture of every range, and only then the fine ones. `sun`: towards it. */
  ask(sun: THREE.Vector3) {
    if (this.asks || sun.lengthSq() === 0) return; this.sun.copy(sun); const { ring, ranges } = this;
    let cx = 0, cz = 0, inner = 600, land: Walked = [0, 0];
    if (ring) { // the plain begins under it, just outside the land one walks on
      ring.updateWorldMatrix(true, false); const p = ring.geometry.attributes.position, v = new THREE.Vector3(), box = new THREE.Box3(), at = (i: number) => v.fromBufferAttribute(p, i).applyMatrix4(ring.matrixWorld);
      for (let i = 0; i < p.count; i++) box.expandByPoint(at(i)); box.getCenter(v); cx = v.x; cz = v.z;
      const all = Array.from({ length: p.count }, (_, i) => { at(i); return [v.x, v.z] as const; }), aways = all.map(([x, z]) => Math.hypot(x - cx, z - cz)), least = aways.reduce((a, b) => Math.min(a, b)), most = aways.reduce((a, b) => Math.max(a, b));
      land = walkedOf(all, cx, cz); inner = Math.min(least * 1.45, most * 0.8, Math.max(LOW, least + CLEAR)); // before it rises anywhere
    }
    const { x, y, z } = sun, light = { x, y, z }; this.middle.set(cx, cz);
    this.asks = { floor: this.desk.ask({ plain: { cx, cz, level: this.level, inner, ranges, sectors: 900, land, sun: light } }), rough: ranges.map((r) => this.desk.ask(this.sideAsk(r, ROUGH, light))), fine: ranges.map((r) => this.desk.ask(this.sideAsk(r, 1, light), 1)), poor: ranges.map((r) => () => this.sideAsk(r, POOR, light)) };
    this.work = this.make(this.asks);
  }
  private *make({ floor, rough, fine, poor }: Asks): Generator<Turn, void, void> {
    const ground = plainGeometry(yield* floor.get()); this.floor.geometry.dispose(); this.floor.geometry = ground; this.empty.delete(this.plain); yield;
    const later: number[] = [];
    for (const [k, range] of this.ranges.entries()) if (fine[k].there || this.desk.hurry) yield* this.side(range, yield* fine[k].get()); else { later.push(k); yield* this.side(range, yield* rough[k].get(poor[k])); }
    while (this.unseen.size) yield true;
    this.ready = true;
    for (const k of later) yield* this.side(this.ranges[k], yield* fine[k].get());
    this.done = true; this.desk.close();
  }
  private sideAsk(range: Range, scale: number, sun: Sun): SideAsk {
    const span = range.to - range.from, texels = scale * TEXELS * Math.min(1, Math.max(0.4, Math.sqrt(Math.exp(-range.away / this.air) / 0.33))), width = Math.min(WIDEST, Math.round(span * texels)), heights = new Float32Array(width), step = span * DEG * range.away / width; let top = 0;
    for (let x = 0; x < width; x++) { const b = range.from + (x + 0.5) / width * span; heights[x] = crestAt(range, b) * worn(b, range.layer);
      top = Math.max(top, heights[x]); }
    const rows = Math.max(12, Math.min(TALLEST_ROWS, Math.ceil(top / range.away / DEG * texels)));
    return { side: { heights, step, rows, seed: 17 + range.layer * 101 }, lit: { of: this.ranges.indexOf(range), ranges: this.ranges, sun } };
  }
  /** Puts one range up, or in the place of its rougher picture. Its pictures have up to 2 MB each. Once somebody looks on, they go to the
   *  card in one frame and are used in the next. */
  private *side(range: Range, { relief: side, picture: a, light: b }: Bare): Generator<Turn, void, void> {
    const { width, rows } = side, now = this.shown.get(range)!, picture = texture(a, width, rows), light = texture(b, width, rows), geometry = sideGeometry(range, side, this.level, airBefore(range, this.ranges));
    let kept = false; try { this.send(picture); this.send(light); if (this.watched) yield true; kept = true; } finally { if (!kept) { picture.dispose(); light.dispose(); geometry.dispose(); } }
    const m = now.mesh.material as THREE.Material, own = m.userData.rock; own.uRockSide.value = picture; own.uRockLit.value = light; this.empty.delete(m);
    now.mesh.geometry.dispose(); now.mesh.geometry = geometry; now.picture?.dispose(); now.light?.dispose(); Object.assign(now, { side, light, picture });
  }
  private *shade(sun: THREE.Vector3, { range, side, light }: Shown): Generator<void, void, void> { if (!side || !light) return; yield* sideLight(side, range, this.ranges, sun, light.image.data as Uint8Array); light.needsUpdate = true; yield; }
  private *shadePlain(): Generator<void, void, void> {
    const { position, sunlit } = this.floor.geometry.attributes; yield* plainLight(position.array, { cx: this.middle.x, cz: this.middle.y, level: this.level, ranges: this.ranges }, this.sun, sunlit.array as Uint8Array); sunlit.needsUpdate = true; yield;
  }
  private *shadeAll(): Generator<void, void, void> { yield* this.shadePlain(); for (const s of this.shown.values()) yield* this.shade(this.sun, s); }
  /** `sun`: towards it. `until`: work until then; Infinity: all of it now. `watched`: the page's cover has gone. */
  step(sun: THREE.Vector3, until: number, watched = true) {
    this.desk.hurry = until === Infinity; this.watched = watched && !this.desk.hurry; this.ask(sun);
    for (const [m, left] of this.unseen) if (left > 0) { if (this.drawn.has(m)) this.unseen.set(m, left - 1); } else if (!this.empty.has(m)) { this.unseen.delete(m); if (m === this.plain) m.colorWrite = m.depthWrite = true; } // the ranges: overPicture
    this.drawn.clear();
    if (!this.work && this.sun.angleTo(sun) > 1.2 * DEG && sun.lengthSq() > 0) { this.sun.copy(sun); this.work = this.shadeAll(); }
    while (this.work && (until === Infinity || performance.now() < until)) { const turn = this.work.next(); if (turn.done) this.work = null; else if (turn.value) break; }
  }
  dispose() { this.group.removeFromParent(); this.work?.return(); this.work = null; this.desk.close(); for (const m of this.unseen.keys()) m.colorWrite = m.depthWrite = true; this.unseen.clear(); for (const m of this.group.children) (m as THREE.Mesh).geometry.dispose(); for (const s of this.shown.values()) { s.picture?.dispose(); s.light?.dispose(); } for (const m of this.rocks) m.dispose(); this.picture.visible = true; }
}
/** The hook that makes a ground material stand beyond the view. */
export function farGround(material: THREE.MeshStandardMaterial) {
  material.onBeforeCompile = (shader) => {
    shader.vertexShader = `attribute float sunlit; varying float vSunlit;\n${shader.vertexShader}`; shader.fragmentShader = `varying float vSunlit;\n${shader.fragmentShader}`;
    if (!farVertex(shader, 'vSunlit = sunlit;') || !insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', 'reflectedLight.directDiffuse *= vSunlit; reflectedLight.directSpecular *= vSunlit;')) throw Error('far land: the shader text it edits is not there');
  }; material.customProgramCacheKey = () => 'look far ground';
}
/** Upright, where the range stands, its upper edge along the crest that the relief has. */
function sideGeometry(range: Range, side: Relief, level: number, air: (degrees: number) => number): THREE.BufferGeometry {
  const span = range.to - range.from, n = Math.max(2, Math.round(span * 12)), position = new Float32Array((n + 1) * 6), rock = new Float32Array((n + 1) * 8), way = new Float32Array((n + 1) * 6), index: number[] = [];
  for (let i = 0; i <= n; i++) {
    const u = i / n, b = (range.from + u * span) * DEG, x = Math.sin(b), z = -Math.cos(b), at = Math.min(side.width - 1, Math.max(0, Math.round(u * side.width - 0.5))), top = side.crest[at];
    position.set([x * range.away, level, z * range.away, x * range.away, level + top, z * range.away], i * 6);
    way.set([x, 0, z, x, 0, z], i * 6); const before = air(range.from + u * span); rock.set([u, 0, 0, before, u, 1, top, before], i * 8);
    if (i) index.push(i * 2 - 2, i * 2, i * 2 - 1, i * 2 - 1, i * 2, i * 2 + 1);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(position, 3)); g.setAttribute('normal', new THREE.BufferAttribute(way, 3)); g.setAttribute('rock', new THREE.BufferAttribute(rock, 4)); g.setIndex(index); return g;
}
