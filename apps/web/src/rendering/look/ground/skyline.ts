// #9942: the land that no foot reaches: the plain out to the horizon and the ranges on it. The page draws them as one flat
// picture round the camera, painted and without lights (gen-mesh/scenery.mesh.ts, `panorama`), so it can never quite be the
// ground it goes on from. While this is ready that picture is hidden, and the same land stands there as two shapes under the
// scene's own lights: a plain of the ground's own make, with low rises on it that end in no ruled line, and for each range
// one view of a worked out relief (massif.ts) that keeps the outline, place and distance the world gives it.
//
// The view ends at about 2.4 km. What lies beyond is drawn at its true place on the screen but with a depth of its own, in a
// thin slice before the sky, nearer things before farther ones.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import type { LookShader } from '../registry.ts';
import { airOf } from '../sky/air.ts';
import { AIR_BEHIND, AIR_UNIFORMS, domeUniforms } from '../sky/dome.ts';
import { massif, noise, sunlit, type Relief } from './massif.ts';

const DEG = Math.PI / 180, ease = (a: number, b: number, x: number) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
/** Metres: where the slice begins (as the page has it), and how the earth falls away (gen-mesh/scenery.mesh.ts, `uK`). */
const NEAR_CAP = 2100, FALLS = (1 - 0.13) / (2 * 6371000);
/** Texels a degree of a range's picture: a screen of 1080 rows and 45 degrees has 24. Behind much air fewer are enough. */
const TEXELS = 36, WIDEST = 4096, TALLEST_ROWS = 512;
/** The first, rough picture of a range has this share of them. */
const ROUGH = 0.3;

const FOOT = 2000;
export const farUniforms = {
  /** x: 1 over the metres of air that leave a third, on the plain; y: 1 with a sky of the look's own; z: 1 over the metres up
   *  to which the ground's dust lies before a range's foot. */
  uFarAir: { value: new THREE.Vector4(0, 0, 1 / FOOT, 0) },
  uHorizon: { value: new THREE.Color() }, uZenith: { value: new THREE.Color() }, uSun: { value: new THREE.Vector4(0, 1, 0, 0) }, uDusk: { value: new THREE.Vector4() },
  uAirAround: domeUniforms.uAirAround, uAirNear: domeUniforms.uAirNear, uAirSun: domeUniforms.uAirSun, uAirDust: domeUniforms.uAirDust,
};
type Sky = { uZenith: { value: THREE.Color }; uHorizon: { value: THREE.Color }; uDusk: { value: THREE.Vector4 }; uSun: { value: THREE.Vector4 } };
/** The sky as it is drawn just now, for the air before the far land. */
export function readFarSky(scene: THREE.Scene, metres: number, kind: Parameters<typeof airOf>[0], drawn: boolean) {
  const sky = (scene.userData.skyNow as (() => Sky | null) | undefined)?.() ?? null, u = farUniforms;
  u.uFarAir.value.set(sky && metres > 0 ? 1 / metres : 0, drawn && airOf(kind) ? 1 : 0, 1 / FOOT, 0); if (!sky) return;
  u.uHorizon.value.copy(sky.uHorizon.value); u.uZenith.value.copy(sky.uZenith.value); u.uSun.value.copy(sky.uSun.value); u.uDusk.value.copy(sky.uDusk.value);
}

/** A place beyond the view: where the earth's curve puts it, at a depth in the slice. That ends just before the page's sky
 *  (0.99999), and 20 steps of the depth buffer lie in it for each doubling of the distance, up to 262 km. */
const PLACE = /* glsl */`
  if ( projectionMatrix[ 2 ][ 3 ] == 0.0 ) gl_Position = vec4( 2.0, 2.0, 2.0, 1.0 ); // a map shows no horizon
  else {
    float farAway = max( length( transformed.xz - cameraPosition.xz ), 1.0 );
    gl_Position.z = ( 0.9999885 - 2.4e-6 * clamp( log2( 262144.0 / farAway ), 0.0, 7.0 ) ) * gl_Position.w;
  }`;
/** Ranges stand round the eye, as in the page's picture. */
const ROUND = 'transformed.xz += cameraPosition.xz;';
const FALL = `{ vec2 farOff = transformed.xz - cameraPosition.xz; transformed.y -= dot( farOff, farOff ) * ${FALLS.toExponential(4)}; }`;
function farVertex(shader: LookShader, first = '', cap = NEAR_CAP): boolean {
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
export function farAir(shader: LookShader, rock = false): boolean {
  if (!insertShaderText(shader, 'fragmentShader', '#include <fog_fragment>', /* glsl */`#ifdef USE_FOG
if ( uFarAir.x > 0.0 && ! isOrthographic ) {
  vec3 farTo = vEdenAtmosW - cameraPosition; float farAway = length( farTo ), farUp = max( farTo.y, 0.0 ) * uFarAir.z;
  // under a low sun the dust that lies on the ground shines, and the more of it one looks through: the last kilometres go over into the sky
  float farLow = ( 1.0 - smoothstep( 0.06, 0.42, uSun.y ) ) * smoothstep( - 0.25, - 0.05, uSun.y ), farIn = clamp( farAway - ${NEAR_CAP.toFixed(1)}, 0.0, 10000.0 ), farDust = exp( - farLow * farIn * farIn / ( farIn + 4000.0 ) / 6000.0 );
${rock ? /* glsl */`float farLeft = min( 1.0, 1.3 * exp( - vRock.w * uFarAir.x * 0.33 ) );
  farLeft = mix( min( farLeft, 0.72 * farDust * exp( - min( vRock.w, ${HAZE.toFixed(1)} ) * uFarAir.x ) ), farLeft, smoothstep( 0.0, 1.0, farUp ) );` // more of a flank comes through than of the ground at its foot
    : `float farLeft = farDust * exp( - clamp( farAway - ${NEAR_CAP.toFixed(1)}, 0.0, ${HAZE.toFixed(1)} ) * uFarAir.x );`}
  vec3 farDir = farTo / farAway; farDir = normalize( vec3( farDir.x, max( farDir.y, 0.0 ) * 0.35, farDir.z ) ); // the air is that of low down
  vec3 farSky = mix( uHorizon, uZenith, pow( max( farDir.y, 0.0 ), 0.55 ) );
  if ( uFarAir.y > 0.5 ) { float off = length( farDir - uSun.xyz ); farSky = airGlow( airEven( farSky, farDir, off ), farDir, off ); }
  else farSky += uDusk.rgb * uDusk.w * exp( - max( farDir.y + 0.02, 0.0 ) * 6.0 ) * ( 0.2 + 0.8 * pow( max( dot( normalize( farDir.xz ), normalize( uSun.xz + 1e-5 ) ), 0.0 ), 2.0 ) );
  gl_FragColor.rgb = mix( linearToOutputTexel( vec4( farSky, 1.0 ) ).rgb, gl_FragColor.rgb, farLeft );
}
#endif`, 'before')) return false;
  shader.fragmentShader = `${AIR_UNIFORMS}\nuniform vec4 uFarAir, uSun, uDusk; uniform vec3 uHorizon, uZenith;\n${AIR_BEHIND}${shader.fragmentShader}`; return true;
}

/** The land one walks on, half its sides in metres: the plain rises from 100 m outside its edge on and does so wholly 1,000 m farther out.
 *  Round a small land it begins no nearer to the middle than LOW, and is whole at RISES. */
export type Walked = readonly [number, number];
const LOW = 1250, RISES = 2300, CLEAR = 100;
const outside = (x: number, z: number, away: number, [hx, hz]: Walked, over: number, small: number) => Math.min(ease(LOW, small, away), ease(CLEAR, CLEAR + over, Math.hypot(Math.max(Math.abs(x) - hx, 0), Math.max(Math.abs(z) - hz, 0))));
/** Half the sides of the land that a ring of land about (cx, cz) leaves open: of all that lies in one direction, its rim is the nearest. */
export function walkedOf(points: Iterable<readonly [number, number]>, cx: number, cz: number): [number, number] {
  const rim = new Map<number, [number, number, number]>(); for (const [px, pz] of points) { const x = px - cx, z = pz - cz, away = Math.hypot(x, z), at = Math.round(Math.atan2(x, z) / DEG * 2); if (away < (rim.get(at)?.[2] ?? Infinity)) rim.set(at, [x, z, away]); }
  let hx = 0, hz = 0; for (const [x, z] of rim.values()) { hx = Math.max(hx, Math.abs(x)); hz = Math.max(hz, Math.abs(z)); } return [hx, hz];
}
/** Height of the plain over its level, metres: nothing where one walks, then low rises and dunes, broader and higher the farther
 *  off. The first of them stand where the ring of land about the world still is: without them that would end in a ruled line. */
export function risesAt(x: number, z: number, away: number, land: Walked = [0, 0]): number {
  const near = outside(x, z, away, land, 1000, RISES), far = ease(8000, 24000, away); if (near <= 0) return 0;
  const broad = noise(x / 3300 + 7, z / 3300, 71), some = noise(x / 1150, z / 1150, 72), small = noise(x / 430, z / 430, 73), dune = 1 - Math.abs(2 * noise(x / 760 + z / 2100, z / 900, 76) - 1);
  return near * (30 * ease(0.42, 0.95, broad) * ease(1800, 5000, away) + 12 * ease(0.30, 0.85, some) + 3.5 * small + 6 * dune * dune) + far * (85 * ease(0.45, 0.95, noise(x / 9500, z / 9500, 74)) + 30 * noise(x / 4100, z / 4100, 75));
}
/** The plain as a wheel about the world's middle. `foot`: metres it climbs towards a range that stands there (bearing, distance). */
export function plainGeometry(cx: number, cz: number, level: number, inner: number, foot: (bearing: number, away: number) => number, sectors = 900, land: Walked = [0, 0]): THREE.BufferGeometry {
  const radii: number[] = []; for (let r = inner; r < LOW; r *= 1.16) radii.push(r);
  for (let r = Math.max(LOW, inner); r < 62000; r *= r < 9000 ? 1.03 : 1.05) radii.push(r); radii.push(66000);
  const n = radii.length, position = new Float32Array(sectors * n * 3), normal = new Float32Array(sectors * n * 3), index = new Uint32Array(sectors * (n - 1) * 6);
  const high = (x: number, z: number, r: number, b: number) => risesAt(x, z, r, land) + foot(b, r) - 0.4 * (1 - outside(x, z, r, land, 200, LOW + 200)) - 160 * ease(52000, 66000, r);
  for (let s = 0; s < sectors; s++) {
    const b = s / sectors * Math.PI * 2, dx = Math.sin(b), dz = -Math.cos(b);
    for (let k = 0; k < n; k++) {
      const r = radii[k], x = dx * r, z = dz * r, o = (s * n + k) * 3, e = Math.max(30, r * 0.02), y = high(x, z, r, b);
      position[o] = cx + x; position[o + 1] = level + y; position[o + 2] = cz + z;
      const out = (high(x + dx * e, z + dz * e, r + e, b) - y) / e, turn = e / r, side = (high(Math.sin(b + turn) * r, -Math.cos(b + turn) * r, r, b + turn) - y) / e, l = Math.hypot(out, side, 1);
      normal[o] = (-out * dx + side * dz) / l; normal[o + 1] = 1 / l; normal[o + 2] = (-out * dz - side * dx) / l;
    }
  }
  let i = 0; for (let k = 0; k < n - 1; k++) for (let s = 0; s < sectors; s++) { const a = s * n + k, b = ((s + 1) % sectors) * n + k; index.set([a, b, a + 1, b, b + 1, a + 1], i); i += 6; }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(position, 3)); g.setAttribute('normal', new THREE.BufferAttribute(normal, 3)); g.setAttribute('sunlit', new THREE.BufferAttribute(new Uint8Array(sectors * n).fill(255), 1, true)); g.setIndex(new THREE.BufferAttribute(index, 1));
  return g;
}

/** One range as the page's picture has it: bearings in degrees, left to right, and the crest over them. */
export type Range = { from: number; to: number; away: number; layer: number; crest: Float32Array };
const BIN = 0.3;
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

type Shown = { range: Range; side: Relief; lit: Uint8Array; light: THREE.DataTexture; picture: THREE.DataTexture; mesh: THREE.Mesh };
const texture = (data: Uint8Array, w: number, h: number) => { const t = new THREE.DataTexture(data as Uint8Array<ArrayBuffer>, w, h, THREE.RGBAFormat); t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.generateMipmaps = true; t.anisotropy = 2; t.needsUpdate = true; return t; };
const crestAt = (r: Range, degrees: number) => { const at = ((degrees - r.from) % 360 + 360) % 360 / BIN, i = Math.floor(at); return i >= r.crest.length - 1 ? 0 : r.crest[i] + (r.crest[i + 1] - r.crest[i]) * (at - i); };

/** Metres of air before a range at a bearing. The picture has each at one distance; land runs on: towards an end it comes nearer to the
 *  distance of the range that goes on from there, or draws back where none does. So the air changes within a range, not only between two. */
export function airBefore(range: Range, ranges: readonly Range[]): (degrees: number) => number {
  const span = range.to - range.from, near = (a: number, b: number) => Math.abs(((a - b) % 360 + 540) % 360 - 180) < 8;
  const [left, right] = [range.from, range.to].map((end, k) => { if (span > 359) return 0; const next = ranges.find((o) => o !== range && near(k ? o.from : o.to, end)); return next ? 0.4 * (next.away - range.away) : 0.25 * range.away; });
  return (b) => { const u = (b - range.from) / span; return range.away + left * (1 - ease(0, 0.5, u)) + right * ease(0.5, 1, u); };
}

/** Metres over the level up to which a place lies in the shadow of a range: their blocks stand many kilometres high, and at low sun
 *  that shade goes far over the plain and up the next one. `sun` towards it; the place seen from the middle. */
export function shadowOver(x: number, z: number, ranges: readonly Range[], sun: THREE.Vector3, not?: Range): number {
  const flat = Math.hypot(sun.x, sun.z); if (sun.y <= 0 || flat < 1e-4) return -Infinity;
  const sx = sun.x / flat, sz = sun.z / flat, climb = sun.y / flat, on = x * sx + z * sz; let high = -Infinity;
  for (const r of ranges) {
    const under = on * on - x * x - z * z + r.away * r.away; if (r === not || under < 0) continue;
    const root = Math.sqrt(under); for (const t of [-on - root, -on + root]) if (t > 1) { const crest = crestAt(r, Math.atan2(x + sx * t, -(z + sz * t)) / DEG); if (crest > 0) high = Math.max(high, crest - t * climb); }
  }
  return high;
}
/** How much of the sun is left at a height near the edge of such a shadow, which is never sharp from so far. */
const past = (shadow: number, y: number) => 1 - ease(-250, 250, shadow - y);

/** The far land of one page's picture. Worked out a little a frame: `ready` once there is something of all of it, then finer. */
export class Skyline {
  readonly group = new THREE.Group();
  ready = false;
  readonly rocks: THREE.MeshStandardMaterial[] = [];
  readonly picture: THREE.Mesh;
  /** Metres of air that leave a third of what lies behind them: the world's own number. */
  readonly air: number;
  private readonly shown = new Map<Range, Shown>();
  private work: Generator<void, void, void> | null;
  private readonly sun = new THREE.Vector3(0, 0, 0);
  private readonly plain: THREE.MeshStandardMaterial;
  private readonly level: number;
  private readonly ranges: readonly Range[];
  private floor: THREE.Mesh | null = null;
  private readonly middle = new THREE.Vector2();
  /** The page's flat picture; what the plain is drawn with; the ring of land between, if there is one; all at once, or rough first. */
  constructor(picture: THREE.Mesh, ranges: Range[], plain: THREE.MeshStandardMaterial, ring: THREE.Mesh | null, atOnce: boolean) {
    const { uBase, uVis } = (picture.material as THREE.ShaderMaterial).uniforms; this.level = uBase.value as number; this.air = uVis.value as number;
    this.picture = picture; this.plain = plain; this.ranges = ranges; this.group.name = 'look far land'; this.group.userData.lookFar = true; this.group.userData.cameraTransparent = true;
    this.work = this.make(ranges, ring, atOnce);
  }
  private put(mesh: THREE.Mesh, order: number) { mesh.frustumCulled = false; mesh.renderOrder = order; mesh.castShadow = mesh.receiveShadow = false; mesh.raycast = () => {}; mesh.userData.lookFar = true; mesh.userData.cameraTransparent = true; mesh.matrixAutoUpdate = false; this.group.add(mesh); return mesh; }
  private *make(ranges: Range[], ring: THREE.Mesh | null, atOnce: boolean): Generator<void, void, void> {
    let cx = 0, cz = 0, inner = 600, land: Walked = [0, 0];
    if (ring) { // the plain begins under it, just outside the land one walks on
      ring.updateWorldMatrix(true, false); const p = ring.geometry.attributes.position, v = new THREE.Vector3(), box = new THREE.Box3(), at = (i: number) => v.fromBufferAttribute(p, i).applyMatrix4(ring.matrixWorld);
      for (let i = 0; i < p.count; i++) box.expandByPoint(at(i)); box.getCenter(v); cx = v.x; cz = v.z;
      const all = Array.from({ length: p.count }, (_, i) => { at(i); return [v.x, v.z] as const; }), aways = all.map(([x, z]) => Math.hypot(x - cx, z - cz)), least = aways.reduce((a, b) => Math.min(a, b)), most = aways.reduce((a, b) => Math.max(a, b));
      land = walkedOf(all, cx, cz); inner = Math.min(least * 1.45, most * 0.8, Math.max(LOW, least + CLEAR)); // before it rises anywhere
    }
    // at a range's foot what has come down from it lies as a long slope, here more and there less
    const foot = (b: number, away: number) => { let y = 0; for (const r of ranges) if (away > r.away * 0.6) y = Math.max(y, crestAt(r, b / DEG) * (0.012 + 0.022 * noise(b / DEG * 0.6, r.layer, 81) + 0.006 * noise(b / DEG * 2.6, r.layer, 82)) * Math.pow(ease(r.away * 0.6, r.away, away), 2)); return y; };
    this.floor = this.put(new THREE.Mesh(plainGeometry(cx, cz, this.level, inner, foot, 900, land), this.plain), 1e6 - 2); this.floor.name = 'look far plain'; this.middle.set(cx, cz); yield; yield* this.shadePlain();
    for (const scale of atOnce ? [1] : [ROUGH, 1]) {
      for (const range of ranges) { yield* this.side(range, scale); yield* this.shade(this.sun, this.shown.get(range)!); }
      this.ready = true;
    }
  }
  /** Works one range out and puts it up, or in the place of its rougher picture. */
  private *side(range: Range, scale: number): Generator<void, void, void> {
    const span = range.to - range.from, texels = scale * TEXELS * Math.min(1, Math.max(0.4, Math.sqrt(Math.exp(-range.away / this.air) / 0.33))), width = Math.min(WIDEST, Math.round(span * texels)), heights = new Float32Array(width), step = span * DEG * range.away / width; let top = 0;
    for (let x = 0; x < width; x++) { const b = range.from + (x + 0.5) / width * span, l = range.layer; heights[x] = crestAt(range, b) * (1 - 0.06 * Math.pow(noise(b * 1.7, l, 91), 2) - 0.02 * noise(b * 5.3, l, 92) - 0.009 * noise(b * 14, l, 93)); // no edge of rock is that even
      top = Math.max(top, heights[x]); }
    const rows = Math.max(12, Math.min(TALLEST_ROWS, Math.ceil(top / range.away / DEG * texels))), side = yield* massif({ heights, step, rows, seed: 17 + range.layer * 101 });
    const n = width * rows, a = new Uint8Array(n * 4), b = new Uint8Array(n * 4);
    for (let i = 0; i < n; i++) {
      const l = Math.hypot(side.along[i], side.into[i], 1), o = i * 4;
      a[o] = Math.round((-side.along[i] / l * 0.5 + 0.5) * 255); a[o + 1] = Math.round(255 / l); a[o + 2] = Math.round(side.open[i] * 255); a[o + 3] = Math.round(side.rubble[i] * 255);
      b[o] = 255; b[o + 1] = Math.round(side.bed[i] * 255); b[o + 3] = 255;
    }
    yield;
    const was = this.shown.get(range), picture = texture(a, width, rows), light = texture(b, width, rows), geometry = sideGeometry(range, side, this.level, airBefore(range, this.ranges)); let mesh = was?.mesh;
    if (!mesh) {
      const material = new THREE.MeshStandardMaterial({ roughness: 1, metalness: 0 }); material.name = 'look far rock'; this.rocks.push(material);
      const own = { uRockSide: { value: picture }, uRockLit: { value: light } }; material.userData.rock = own;
      material.onBeforeCompile = (shader) => {
        Object.assign(shader.uniforms, own); shader.vertexShader = `attribute vec4 rock; varying vec4 vRock; varying vec2 vRockWay;\n${shader.vertexShader}`;
        if (!farVertex(shader, `${ROUND} vRock = rock; vRockWay = normal.xz;`, ROCK_CAP)) throw Error('far land: the shader text it edits is not there');
      }; material.customProgramCacheKey = () => 'look far rock';
      mesh = this.put(new THREE.Mesh(geometry, material), 1e6 - 1); mesh.name = 'look far rock';
    } else {
      const own = (mesh.material as THREE.Material).userData.rock; own.uRockSide.value = picture; own.uRockLit.value = light;
      mesh.geometry.dispose(); mesh.geometry = geometry; was!.picture.dispose(); was!.light.dispose();
    }
    const { crest, deep, field, fieldDeep, step: along, stepIn } = side; // the rest of it is in the pictures now
    this.shown.set(range, { range, side: { width, rows, crest, deep, field, fieldDeep, step: along, stepIn }, lit: new Uint8Array(n), light, picture, mesh });
  }
  private *shade(sun: THREE.Vector3, { range, side, lit, light }: Shown): Generator<void, void, void> {
    const span = range.to - range.from, one: [number, number, number] = [0, 0, 0];
    yield* sunlit(side, (x) => { const b = (range.from + (x + 0.5) / side.width * span) * DEG, s = Math.sin(b), c = Math.cos(b); one[0] = sun.x * c + sun.z * s; one[1] = sun.y; one[2] = sun.x * s - sun.z * c; return one; }, lit);
    const data = light.image.data as Uint8Array;
    for (let x = 0; x < side.width; x++) { // and what another range takes of it
      const b = (range.from + (x + 0.5) / side.width * span) * DEG, shadow = shadowOver(Math.sin(b) * range.away, -Math.cos(b) * range.away, this.ranges, sun, range);
      for (let k = 0; k < side.rows; k++) { const i = k * side.width + x; data[i * 4] = shadow > -250 ? lit[i] * past(shadow, (k + 0.5) / side.rows * side.crest[x]) : lit[i]; }
      if (x % 200 === 199) yield;
    }
    light.needsUpdate = true; yield;
  }
  /** The shadows of the ranges on the plain. They end before the land one walks on: that is lit by the page, which knows no ranges. */
  private *shadePlain(): Generator<void, void, void> {
    const p = this.floor!.geometry.attributes.position, lit = this.floor!.geometry.attributes.sunlit as THREE.BufferAttribute;
    for (let i = 0; i < p.count; i++) {
      const x = p.getX(i) - this.middle.x, z = p.getZ(i) - this.middle.y, away = Math.hypot(x, z);
      lit.setX(i, away < 3000 ? 1 : 1 - (1 - past(shadowOver(x, z, this.ranges, this.sun), p.getY(i) - this.level)) * ease(3000, 11000, away)); if (i % 1500 === 1499) yield;
    }
    lit.needsUpdate = true; yield;
  }
  private *shadeAll(): Generator<void, void, void> { yield* this.shadePlain(); for (const s of this.shown.values()) yield* this.shade(this.sun, s); }
  /** `sun`: towards it. `until`: work until then; Infinity: all of it now. */
  step(sun: THREE.Vector3, until: number) {
    if (!this.work && this.sun.angleTo(sun) > 1.2 * DEG && sun.lengthSq() > 0) { this.sun.copy(sun); this.work = this.shadeAll(); }
    if (!this.ready && this.sun.lengthSq() === 0) this.sun.copy(sun);
    while (this.work && (until === Infinity || performance.now() < until)) if (this.work.next().done) this.work = null;
  }
  dispose() { this.group.removeFromParent(); this.work = null; for (const m of this.group.children) (m as THREE.Mesh).geometry.dispose(); for (const s of this.shown.values()) { s.picture.dispose(); s.light.dispose(); } for (const m of this.rocks) m.dispose(); this.picture.visible = true; }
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
