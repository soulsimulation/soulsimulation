// Light from the sky and the ground as one environment map (#9591). The sky is a few colours over fixed shapes (overhead,
// horizon, ground, the warm band under a low sun), so the shapes are known at every roughness beforehand, and the map is
// those shapes times the page's present colours: any hour and any weather, no set of hours to hold and none to fade
// between. Redrawing it is 30 small draws, spread over five frames, and only when a colour has changed.
//
// #10877: the shapes were two maps that three's own filter (PMREMGenerator) made anew on every visit, with four programs of its own, before the
// first picture. Nothing in them ever differs. They go by the height alone, the warm band also by a few waves around the horizon, and a filter
// that is equal on all sides keeps every one of those as it is. So each is a line of numbers, worked out here in a few ms, and one program is left.
import * as THREE from 'three';
import { plainly, type Whole } from '../first-picture.ts';
import type { SkyColours } from './sky-colours.ts';

const SIZE = 128, LEVELS = 5;   // three's own count for 128 (128 .. 8 pixels a side)
type Pmrem = THREE.CubeTexture & { isPMREMTexture?: boolean };

/** Shares of [overhead, horizon, ground] in a direction with height `y`; the same curve as the drawn sky (atmosphere/sky.ts). */
export function skyShares(y: number): [number, number, number] {
  if (y >= 0) { const up = y ** 0.55; return [up, 1 - up, 0]; }
  const haze = 0.8 * (1 + y) ** 16;   // far ground, seen through the air
  return [0, haze, 1 - haze];
}
/** The warm band under a low sun, for a sun toward +x: strongest at the horizon on its side. */
export function duskShare(x: number, y: number, z: number): number {
  if (y < 0) return 0;
  const flat = Math.hypot(x, z), side = flat > 1e-4 ? Math.max(x / flat, 0) : 0;
  return Math.exp(-(y + 0.02) * 6) * (0.2 + 0.8 * side * side);
}
/** What is left of `duskShare` at one height when its own height is taken out: 0.2 + 0.8 cos² on the sun's side, as waves around the horizon.
 *  The next ones, 7 and up, are under 0.4 % of it. */
const WAVES = [0, 1, 2, 3, 5] as const, AROUND = [0.2 + 0.8 / 4, 0.8 * 4 / (3 * Math.PI), 0.8 / 4, 0.8 * 4 / (15 * Math.PI), -0.8 * 4 / (105 * Math.PI)];
/** Heights in the table, evenly in the angle, as many as the shapes always had; numbers for each height; samples of the filter towards the edge
 *  of its lobe and halfway around it; and three's own levels for the map of 256 it filtered these from. */
export const HEIGHTS = 128; const NUMBERS = 3 + WAVES.length, OUTWARD = 32, ROUND = 8, FROM_LEVELS = 6;
/** For each level: for each height overhead, horizon, ground, and the warm band's waves. Filtered as three's PMREMGenerator does it: the view
 *  is along the normal, GGX, weighted by the cosine; and between two of its levels a mixture of both, for that is how the map was read before. */
export function skyShapes(): Float32Array {
  const plain = new Float32Array(HEIGHTS * NUMBERS), angle = (j: number) => ((j + 0.5) / HEIGHTS - 0.5) * Math.PI;
  for (let j = 0; j < HEIGHTS; j++) { const y = Math.sin(angle(j)), band = duskShare(0, y, 1) / 0.2; plain.set([...skyShares(y), ...AROUND.map((a) => a * band)], j * NUMBERS); }
  const filtered: Float32Array[] = [plain]; for (let lod = 1; lod < FROM_LEVELS; lod++) filtered.push(filter(plain, (1 - Math.sqrt(1 - lod / (FROM_LEVELS - 1))) ** 2));
  const all = new Float32Array(LEVELS * plain.length);
  for (let i = 0; i < LEVELS; i++) { const lod = i * (FROM_LEVELS - 1) / (LEVELS - 1), at = Math.floor(lod), k = lod - at, a = filtered[at], b = filtered[Math.min(at + 1, FROM_LEVELS - 1)]; for (let n = 0; n < plain.length; n++) all[i * plain.length + n] = a[n] * (1 - k) + b[n] * k; }
  return all;
}
/** The visible normals' distribution with the view along the normal: its samples lie evenly in `x`, as far as light
 *  comes from above the surface, and count by their cosine; each ring is turned against the one before it, or the horizon's edge would show. */
function filter(plain: Float32Array, alpha: number): Float32Array {
  const out = new Float32Array(plain.length), a2 = alpha * alpha, sum = new Float64Array(NUMBERS);
  for (let j = 0; j < HEIGHTS; j++) {
    const e = ((j + 0.5) / HEIGHTS - 0.5) * Math.PI, up = Math.sin(e), flat = Math.cos(e); let weight = 0; sum.fill(0);
    for (let i = 0; i < OUTWARD; i++) {
      const x = (i + 0.5) / OUTWARD / (1 + a2), turn = (i * 0.618034) % 1, q = 1 / (1 - x + a2 * x), cos = (1 - x - a2 * x) * q, sin = 2 * alpha * Math.sqrt(x * (1 - x)) * q;
      for (let r = 0; r < ROUND; r++) { // the other half is its mirror picture
        const phi = (r + turn) / ROUND * Math.PI, along = cos * flat - sin * Math.cos(phi) * up, y = cos * up + sin * Math.cos(phi) * flat, side = sin * Math.sin(phi), away = Math.hypot(along, side), c = away > 1e-6 ? along / away : 1;
        const at = Math.min(Math.max((Math.asin(Math.min(1, Math.max(-1, y))) / Math.PI + 0.5) * HEIGHTS - 0.5, 0), HEIGHTS - 1), low = Math.min(Math.floor(at), HEIGHTS - 2), k = at - low, c2 = 2 * c * c - 1, c3 = 2 * c * c2 - c, c4 = 2 * c * c3 - c2, c5 = 2 * c * c4 - c3;
        for (let n = 0; n < NUMBERS; n++) { const from = low * NUMBERS + n, wave = n < 4 ? 1 : n === 4 ? c : n === 5 ? c2 : n === 6 ? c3 : c5; sum[n] += (plain[from] * (1 - k) + plain[from + NUMBERS] * k) * wave * cos; }
        weight += cos;
      }
    }
    for (let n = 0; n < NUMBERS; n++) out[j * NUMBERS + n] = sum[n] / weight;
  }
  return out;
}
/** Two lines of the picture for a level: four numbers in each. Between two heights the card mixes, between two lines it never does. */
function shapesMap(): THREE.DataTexture {
  const shapes = skyShapes(), data = new Uint16Array(HEIGHTS * LEVELS * 2 * 4);
  for (let i = 0, o = 0; i < LEVELS; i++) for (let half = 0; half < 2; half++) for (let j = 0; j < HEIGHTS; j++) for (let c = 0; c < 4; c++) data[o++] = THREE.DataUtils.toHalfFloat(shapes[(i * HEIGHTS + j) * NUMBERS + half * 4 + c]);
  const t = new THREE.DataTexture(data, HEIGHTS, LEVELS * 2, THREE.RGBAFormat, THREE.HalfFloatType);
  t.minFilter = t.magFilter = THREE.LinearFilter; t.name = 'sky shapes'; t.needsUpdate = true; return t;
}
function cube(name: string): THREE.WebGLCubeRenderTarget {
  const t = new THREE.WebGLCubeRenderTarget(SIZE, { type: THREE.HalfFloatType, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: false, depthBuffer: false, colorSpace: THREE.LinearSRGBColorSpace });
  t.texture.name = name;
  for (let i = 0; i < LEVELS; i++) (t.texture.mipmaps as unknown[]).push({ width: SIZE >> i, height: SIZE >> i });
  return t;
}
const VERT = 'varying vec3 vDir;\nvoid main() { vDir = position; gl_Position = projectionMatrix * modelViewMatrix * vec4( position, 1.0 ); }';
const material = (uniforms: Record<string, THREE.IUniform>, fragmentShader: string) => new THREE.ShaderMaterial({ uniforms, vertexShader: VERT, fragmentShader, side: THREE.BackSide, blending: THREE.NoBlending, depthTest: false, depthWrite: false });

export class SkyLight {
  private readonly shapes = shapesMap();
  private readonly out = cube('light of the sky and the ground');
  private readonly box = new THREE.Mesh(new THREE.BoxGeometry(5, 5, 5));
  private readonly eye = new THREE.CubeCamera(1, 10, this.out);
  private readonly mix: THREE.ShaderMaterial;
  private readonly drawn = new Float32Array(14).fill(NaN);
  private next = LEVELS;
  /** Levels drawn so far, for tests and the curious. */
  draws = 0;
  private asked = false;
  private readonly renderer: THREE.WebGLRenderer;

  constructor(renderer: THREE.WebGLRenderer) {
    this.renderer = renderer;
    this.mix = material({ uShapes: { value: this.shapes }, uLevel: { value: 0 }, uColour: { value: [0, 1, 2, 3].map(() => new THREE.Color(0, 0, 0)) }, uToSun: { value: new THREE.Vector2(1, 0) } }, /* glsl */`
      varying vec3 vDir; uniform sampler2D uShapes; uniform float uLevel; uniform vec3 uColour[ 4 ]; uniform vec2 uToSun;
      void main() {
        vec3 dir = normalize( vDir ); vec2 at = vec2( asin( clamp( dir.y, -1.0, 1.0 ) ) / 3.141592653589793 + 0.5, ( uLevel * 2.0 + 0.5 ) / ${LEVELS * 2}.0 );
        vec4 a = textureLod( uShapes, at, 0.0 ), b = textureLod( uShapes, at + vec2( 0.0, ${1 / (LEVELS * 2)} ), 0.0 );
        float c = dot( dir.xz, uToSun ) / max( length( dir.xz ), 1e-5 ), c2 = 2.0 * c * c - 1.0, c3 = 2.0 * c * c2 - c, c5 = 2.0 * c * ( 2.0 * c * c3 - c2 ) - c3;
        float dusk = max( a.a + dot( b, vec4( c, c2, c3, c5 ) ), 0.0 );
        gl_FragColor = vec4( uColour[ 0 ] * a.r + uColour[ 1 ] * a.g + uColour[ 2 ] * a.b + uColour[ 3 ] * dusk, 1.0 );
      }`);
    (this.out.texture as Pmrem).isPMREMTexture = true;
  }
  get texture(): THREE.CubeTexture { return this.out.texture; }

  /** Asks for the one program before there is a colour to draw with it; true once it is there. */
  shape(whole: Whole = plainly): boolean { return this.asked ||= whole(() => this.level(this.renderer, this.out, LEVELS - 1, this.mix), true); }

  /** Keep the map at these colours. `whole`: all of it in this frame, exactly (the first frame, a still picture). `patient`: how it is drawn. */
  update(renderer: THREE.WebGLRenderer, now: SkyColours, whole: boolean, patient: Whole = plainly) {
    if (!this.shape(patient)) return;
    if (this.next >= LEVELS && this.stale(now, whole)) {
      const c = this.mix.uniforms.uColour.value as THREE.Color[];
      [now.zenith, now.horizon, now.ground, now.dusk].forEach((from, i) => { c[i].copy(from).toArray(this.drawn, i * 3); });
      (this.mix.uniforms.uToSun.value as THREE.Vector2).copy(now.toSun).toArray(this.drawn, 12);
      this.next = 0;
    }
    while (this.next < LEVELS) {
      this.mix.uniforms.uLevel.value = this.next; if (!patient(() => this.level(renderer, this.out, this.next, this.mix), true)) return; this.next++; this.draws++;
      if (!whole) return;
    }
  }
  /** More than a third of a percent off what is drawn: well under one step of a screen's colour. */
  private stale(now: SkyColours, exact: boolean): boolean {
    const all = [now.zenith, now.horizon, now.ground, now.dusk], was = this.drawn;
    if (Number.isNaN(was[0])) return true;
    const top = Math.max(1e-4, ...all.flatMap((c) => [c.r, c.g, c.b])), off = exact ? 1e-6 : top / 300;
    if (all.some((c, i) => Math.abs(c.r - was[i * 3]) > off || Math.abs(c.g - was[i * 3 + 1]) > off || Math.abs(c.b - was[i * 3 + 2]) > off)) return true;
    return Math.hypot(now.toSun.x - was[12], now.toSun.y - was[13]) * Math.max(now.dusk.r, now.dusk.g, now.dusk.b) > off;
  }
  /** One level of a cube, as three's own filter draws it. */
  private level(renderer: THREE.WebGLRenderer, to: THREE.WebGLCubeRenderTarget, level: number, using: THREE.Material) {
    const side = SIZE >> level;
    this.box.material = using; this.eye.renderTarget = to; this.eye.activeMipmapLevel = level;
    to.viewport.set(0, 0, side, side);
    this.eye.update(renderer, this.box as unknown as THREE.Scene);
    to.viewport.set(0, 0, SIZE, SIZE);
  }
  dispose() { for (const t of [this.shapes, this.out]) t.dispose(); this.mix.dispose(); this.box.geometry.dispose(); }
}
