// Light from the sky and the ground as one environment map (#9591). The sky is a few colours over fixed shapes (overhead,
// horizon, ground, the warm band under a low sun), so the shapes are filtered once, at every roughness, and the map is
// those shapes times the page's present colours: any hour and any weather, no set of hours to hold and none to fade
// between. Redrawing it is 30 small draws, spread over five frames, and only when a colour has changed.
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
function shapeMap(shares: (x: number, y: number, z: number) => readonly number[]): THREE.DataTexture {
  const W = 256, H = 128, data = new Uint16Array(W * H * 4);
  for (let j = 0, o = 0; j < H; j++) for (let i = 0; i < W; i++, o += 4) {
    const up = ((j + 0.5) / H - 0.5) * Math.PI, round = ((i + 0.5) / W - 0.5) * 2 * Math.PI;
    const s = shares(Math.cos(up) * Math.cos(round), Math.sin(up), Math.cos(up) * Math.sin(round));
    for (let c = 0; c < 4; c++) data[o + c] = THREE.DataUtils.toHalfFloat(c < 3 ? s[c] ?? 0 : 1);
  }
  const t = new THREE.DataTexture(data, W, H, THREE.RGBAFormat, THREE.HalfFloatType);
  t.mapping = THREE.EquirectangularReflectionMapping; t.minFilter = t.magFilter = THREE.LinearFilter; t.needsUpdate = true;
  return t;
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
  private readonly shapes = cube('sky shapes');
  private readonly dusk = cube('dusk shape');
  private readonly out = cube('light of the sky and the ground');
  private readonly box = new THREE.Mesh(new THREE.BoxGeometry(5, 5, 5));
  private readonly eye = new THREE.CubeCamera(1, 10, this.out);
  private readonly mix: THREE.ShaderMaterial;
  private readonly drawn = new Float32Array(14).fill(NaN);
  private next = LEVELS;
  /** Levels drawn so far, for tests and the curious. */
  draws = 0;

  /** What is still to be done once: the two shapes. Each is drawn until nothing of it was left out. */
  private once: { draw(): void; end(): void }[];

  constructor(renderer: THREE.WebGLRenderer) {
    const filter = new THREE.PMREMGenerator(renderer);
    const small = (to: THREE.WebGLCubeRenderTarget, shares: Parameters<typeof shapeMap>[0]) => {
      const map = shapeMap(shares); let full: THREE.WebGLCubeRenderTarget | null = null;
      const copy = material({ uFrom: { value: null as THREE.Texture | null }, uLod: { value: 0 } }, 'varying vec3 vDir; uniform samplerCube uFrom; uniform float uLod;\nvoid main() { gl_FragColor = textureLod( uFrom, vDir, uLod ); }');
      return { draw: () => {
        full = filter.fromEquirectangular(map, full); copy.uniforms.uFrom.value = full.texture; const last = full.texture.mipmaps.length - 1;
        for (let i = 0; i < LEVELS; i++) { copy.uniforms.uLod.value = i * last / (LEVELS - 1); this.level(renderer, to, i, copy); }   // the same roughness, not the same size
      }, end: () => { map.dispose(); full?.dispose(); copy.dispose(); } };
    };
    this.once = [small(this.shapes, (_x, y) => skyShares(y)), small(this.dusk, (x, y, z) => [duskShare(x, y, z)]), { draw: () => {}, end: () => filter.dispose() }];
    this.mix = material({ uShapes: { value: this.shapes.texture }, uDusk: { value: this.dusk.texture }, uLod: { value: 0 }, uColour: { value: [0, 1, 2, 3].map(() => new THREE.Color()) }, uToSun: { value: new THREE.Vector2(1, 0) } }, /* glsl */`
      varying vec3 vDir; uniform samplerCube uShapes, uDusk; uniform float uLod; uniform vec3 uColour[ 4 ]; uniform vec2 uToSun;
      void main() {
        vec3 s = textureLod( uShapes, vDir, uLod ).rgb;
        vec3 d = vec3( dot( vDir.xz, uToSun ), vDir.y, dot( vDir.xz, vec2( - uToSun.y, uToSun.x ) ) );
        gl_FragColor = vec4( uColour[ 0 ] * s.r + uColour[ 1 ] * s.g + uColour[ 2 ] * s.b + uColour[ 3 ] * textureLod( uDusk, d, uLod ).r, 1.0 );
      }`);
    (this.out.texture as Pmrem).isPMREMTexture = true;
  }
  get texture(): THREE.CubeTexture { return this.out.texture; }

  /** Draws the shapes, or what of them was left out before; true once they are there. */
  shape(whole: Whole = plainly): boolean {
    while (this.once.length) { if (!whole(this.once[0].draw, true)) return false; this.once.shift()!.end(); }
    return true;
  }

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
      this.mix.uniforms.uLod.value = this.next; if (!patient(() => this.level(renderer, this.out, this.next, this.mix), true)) return; this.next++; this.draws++;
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
  dispose() { for (const o of this.once) o.end(); this.once = []; for (const t of [this.shapes, this.dusk, this.out]) t.dispose(); this.mix.dispose(); this.box.geometry.dispose(); }
}
