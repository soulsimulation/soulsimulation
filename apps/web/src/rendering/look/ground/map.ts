// #9942: a square of ground seen from straight above, drawn when the page starts, when the camera has gone on and when
// something was built or taken away: the ground's own colour and height, and beside it what stands on it, blurred. From
// that the shader and the stones know where walls, trunks and plants meet the ground, in any world and for any shape.
import * as THREE from 'three';
import { aside } from './detail.ts';
import { FAR, GROUND_LAYOUT } from './surface.ts';

export type Region = { x: number; z: number; size: number; base: number };
/** `tended`: raked and trodden, not blown over. */
export type MapGround = { mesh: THREE.Mesh; tended: boolean };
export type MapThing = { object: THREE.Mesh; plant: boolean };
export type MapScales = { /** Metres: how far a thing's nearness reaches (contact, gathered sand, what grows). */ contact: number; gather: number; growth: number; /** Gathered sand lies more on the side away from the wind (radians, 0 is towards +x). */ wind: number };
const SIDE = 1024, LEE = 256;
/** Side of the coarse picture of the ground's colour that stones may take theirs from, and the rows it fills in the notes. */
const HUES = 128, HUE_ROWS = HUES * HUES / SIDE;
/** Metres over and under the middle that a height is written down for, in 65534 steps of 4 mm. */
const REACH = 128;
/** No ground here. */
const NONE = -30000;

/** The square to draw for a camera: around what it looks at, or around itself when it looks far. It moves in steps, and only
 *  when the camera has really gone on, so it is not drawn again for every metre. */
export function regionFor(eye: THREE.Vector3, forward: THREE.Vector3, ground: number, size: number, last: Region | null): Region {
  const high = Math.max(1.5, eye.y - ground), flat = Math.hypot(forward.x, forward.z), hit = forward.y < -1e-3 ? high / -forward.y * flat : Infinity;
  const reach = Math.min(hit, Math.max(size * 0.25, high * 4)), x = eye.x + (flat > 1e-6 ? forward.x / flat * reach : 0), z = eye.z + (flat > 1e-6 ? forward.z / flat * reach : 0);
  if (last && last.size === size && Math.max(Math.abs(x - last.x), Math.abs(z - last.z)) < size * 0.22 && Math.abs(last.base - ground) < 12) return last;
  const step = size / 16;
  return { x: Math.round(x / step) * step, z: Math.round(z / step) * step, size, base: Math.round(ground) };
}

const WORLD = /* glsl */`
out vec3 vAt; out vec3 vTint; uniform vec3 uTint;
void main() {
  vec4 at = vec4( position, 1.0 );
  #ifdef USE_INSTANCING
  at = instanceMatrix * at;
  #endif
  at = modelMatrix * at; vAt = at.xyz;
  vTint = uTint;
  #if defined( USE_COLOR ) || defined( USE_COLOR_ALPHA )
  vTint *= color.rgb;
  #endif
  gl_Position = projectionMatrix * viewMatrix * at;
}`;
const GROUND = 'in vec3 vAt; in vec3 vTint; out vec4 result; uniform float uBase; void main() { result = vec4( vTint, vAt.y - uBase ); }';
/** What is cut by a slab lying on the ground: the inside of a wall shows its back, the top of a low thing its front. */
const THINGS = /* glsl */`
in vec3 vAt; in vec3 vTint; out vec4 result; uniform sampler2D uGround; uniform vec3 uRegion; uniform float uBase, uPlant;
void main() {
  float ground = texture( uGround, ( vAt.xz - uRegion.xy ) * uRegion.z + 0.5 ).a;
  float high = vAt.y - uBase - ground; bool top = ! gl_FrontFacing; // the picture is turned over (see draw), and faces with it
  if ( ground < -20000.0 || high > 0.5 || high < -1.5 ) discard;
  float stands = ! top || high > 0.10 ? 1.0 : 0.0;
  result = vec4( stands, uPlant * stands, ! top || high < -0.03 ? 0.0 : 1.0, 0.0 );
}`;
/** Tended ground where it is the highest, into the fourth channel, which the things drawn after it leave alone. */
const TENDED = 'in vec3 vAt; in vec3 vTint; out vec4 result; uniform sampler2D uGround; uniform vec3 uRegion; uniform float uBase; void main() { if ( vAt.y - uBase < texture( uGround, ( vAt.xz - uRegion.xy ) * uRegion.z + 0.5 ).a - 0.04 ) discard; result = vec4( 0.0, 0.0, 0.0, 1.0 ); }';
const BLUR = /* glsl */`
in vec2 at; out vec4 result; uniform sampler2D uFrom; uniform vec2 uStep; uniform vec3 uWidth; uniform vec2 uShift; uniform float uDone; uniform sampler2D uSlab;
void main() {
  vec4 sum = vec4( 0.0 ); vec3 all = vec3( 0.0 );
  for ( int i = -20; i <= 20; i ++ ) {
    float d = float( i ); vec3 w = exp( -0.5 * d * d / ( uWidth * uWidth ) );
    vec4 here = texture( uFrom, at + uStep * d ), far = texture( uFrom, at + uStep * d + uShift );
    sum.r += here.r * w.r; sum.g += far.g * w.g; sum.b += here.b * w.b; if ( i > -3 && i < 3 ) sum.a += here.a * 0.2;
    all += w;
  }
  sum.rgb /= all; if ( uDone > 0.5 ) { vec4 t = texture( uSlab, at ); sum.g = ( 1.0 - exp( -7.0 * sum.g ) ) * ( 1.0 - 0.8 * t.b * ( 1.0 - t.r ) ); } // a thin shell is a wall too; floors and mats stay swept
  result = vec4( sum.rgb, sum.a );
}`;
/** Where the wind drops its sand, coarse: behind what stands high (r), and in hollows of the land, 0.5 on a plain (g). One
 *  way at a time; the second time the land's own height is taken off its blurred one. */
const DROP = /* glsl */`
in vec2 at; out vec4 result; uniform sampler2D uFrom, uHeight; uniform vec2 uStep, uShift; uniform float uDone;
float height( vec2 p ) { float a = texture( uHeight, p ).a; return a < -20000.0 ? 0.0 : a; }
void main() {
  float r = 0.0, g = 0.0, all = 0.0;
  for ( int i = -20; i <= 20; i ++ ) { float d = float( i ), w = exp( -0.5 * d * d / 64.0 ); vec2 p = at + uStep * d; vec4 t = texture( uFrom, p + uShift ); r += t.r * w; g += ( uDone > 0.5 ? texture( uFrom, p ).g : height( p ) ) * w; all += w; }
  r /= all; g /= all; result = vec4( uDone > 0.5 ? 1.0 - exp( -9.0 * r ) : r, uDone > 0.5 ? clamp( 0.5 + 0.35 * ( g - height( at ) ), 0.0, 1.0 ) : g, 0.0, 1.0 );
}`;
/** How the land is laid out there (surface.ts), so that no pixel of the page has to work it out. */
const LAND = `in vec2 at; out vec4 result; uniform sampler2D uLee; uniform vec3 uRegion; uniform vec2 uWind; uniform float uWhat; ${GROUND_LAYOUT}
void main() { vec2 gp = ( at - 0.5 ) / uRegion.z + uRegion.xy; groundDx = vec2( ${(1 / SIDE).toFixed(8)} / uRegion.z, 0.0 ); groundDy = groundDx.yx; result = uWhat > 1.5 ? groundBend( gp ) : groundLand( gp, uWind, uWhat > 0.5 ? vec2( 0.0, 0.5 ) : texture( uLee, at ).rg ); }`;
/** From the drawn slab to the channels the blur works on: what lies or stands here, gathered, plants, tended. */
const SPLIT = 'in vec2 at; out vec4 result; uniform sampler2D uFrom; void main() { vec4 t = texture( uFrom, at ); result = vec4( max( t.r, t.b ), t.r * ( 1.0 - 0.7 * t.g ), t.g, t.a ); }';
const FULL = 'out vec2 at; void main() { at = position.xy * 0.5 + 0.5; gl_Position = vec4( position.xy, 0.0, 1.0 ); }';

/** All that stones and drifts want to know of the pictures, in one small one: reading a picture back holds the page until the
 *  card has come to it, so it is done once and not for each of them. Two bytes of height (none: no ground), one of gathered sand;
 *  in the last one bit for something standing here, three for covered, two each for plants and tended. In rows after them the
 *  ground's colour, coarse. `heightIn`, `markIn` read it. */
const NOTE = /* glsl */`
in vec2 at; out vec4 result; uniform sampler2D uColour, uField, uSlab;
void main() {
  ivec2 p = ivec2( gl_FragCoord.xy );
  if ( p.y >= ${SIDE} ) { int n = ( p.y - ${SIDE} ) * ${SIDE} + p.x; result = vec4( sqrt( clamp( texelFetch( uColour, ivec2( n % ${HUES}, n / ${HUES} ) * ${SIDE / HUES} + ${SIDE / HUES / 2}, 0 ).rgb, 0.0, 1.0 ) ), 1.0 ); return; }
  vec4 field = texelFetch( uField, p, 0 ), slab = texture( uSlab, ( vec2( p ) + 0.5 ) / ${SIDE}.0 ); float high = texelFetch( uColour, p, 0 ).a;
  float code = abs( high ) < ${REACH}.0 ? 1.0 + floor( ( high / ${REACH * 2}.0 + 0.5 ) * 65533.0 + 0.5 ) : 0.0;
  float bits = ( slab.r * ( 1.0 - 0.7 * slab.g ) > 0.314 ? 128.0 : 0.0 ) + 16.0 * min( 7.0, floor( field.r * 8.0 ) ) + 4.0 * floor( field.b * 3.0 + 0.5 ) + floor( field.a * 3.0 + 0.5 );
  result = vec4( floor( code / 256.0 ), mod( code, 256.0 ), floor( field.g * 255.0 + 0.5 ), bits ) / 255.0;
}`;
/** Height over the middle at texel k, or null. */
export const heightIn = (notes: Uint8Array, k: number): number | null => { const code = notes[k * 4] * 256 + notes[k * 4 + 1]; return code ? ((code - 1) / 65533 - 0.5) * REACH * 2 : null; };
/** Covered, gathered, plants or tended at texel k, 0 to 1. */
export const markIn = (notes: Uint8Array, k: number, channel: 0 | 1 | 2 | 3): number => { const bits = notes[k * 4 + 3], c = bits >> 4 & 7; return channel === 1 ? notes[k * 4 + 2] / 255 : channel === 0 ? (c ? (c + 0.5) / 8 : 0) : channel === 2 ? (bits >> 2 & 3) / 3 : (bits & 3) / 3; };

/** One finished set of pictures of a square, or one in the making. */
class Sheet {
  region: Region | null = null;
  /** Linear colour of the ground, and its height over `region.base`. */
  readonly colour = picture(THREE.HalfFloatType, SIDE, true);
  /** Covered, gathered, plants, tended; each 0 to 1. */
  readonly field = picture(THREE.UnsignedByteType);
  /** Loose sand, bedrock, dark sand, rubble. */
  readonly land = picture(THREE.UnsignedByteType, SIDE, false, true);
  /** How ripples bend and humps slope. */
  readonly bend = picture(THREE.HalfFloatType, SIDE / 2);
  notes: Uint8Array | null = null;
  dispose() { for (const t of [this.colour, this.field, this.land, this.bend]) t.dispose(); this.notes = null; this.region = null; }
}
function picture(type: THREE.TextureDataType, side = SIDE, depth = false, small = false, rows = side) {
  return new THREE.WebGLRenderTarget(side, rows, { type, depthBuffer: depth, generateMipmaps: small, minFilter: small ? THREE.LinearMipmapLinearFilter : THREE.LinearFilter, magFilter: THREE.LinearFilter });
}
const full = (fragmentShader: string, uniforms: Record<string, THREE.IUniform>) => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: FULL, fragmentShader, uniforms, depthTest: false, depthWrite: false, toneMapped: false });
const paint = (fragmentShader: string, uniforms: Record<string, THREE.IUniform>, vertexColors = false) => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: WORLD, fragmentShader, uniforms, side: THREE.DoubleSide, vertexColors, toneMapped: false });
/** Corners drawn in one frame, at most, and strips a wide pass is cut into. */
const CORNERS = 600_000, STRIPS = 4;
/** Metres the camera's square may go on before the wide land is laid out again round it. */
const FAR_STEP = FAR / 8;

/** The pictures are made a piece a frame, beside the ones in use, and change places with them when they can be read. All
 *  programs and materials live as long as the map. */
export class GroundMap {
  /** Goes up with every finished map. */
  version = 0;
  /** Where the wind blows to: its share along x and z. */
  readonly wind = new THREE.Vector2();
  /** Where the wide picture has its middle. */
  readonly farAt = new THREE.Vector2(Infinity, Infinity);
  readonly far = picture(THREE.UnsignedByteType, SIDE, false, true);
  private farOld = false;
  /** The next set of pictures brings a new wide one too. Until then the old one is used, where it was laid out. */
  renewFar() { this.farOld = true; }
  private shown = new Sheet(); private next = new Sheet();
  private readonly spare = picture(THREE.UnsignedByteType); private readonly lee = picture(THREE.HalfFloatType, LEE); private readonly spareLee = picture(THREE.HalfFloatType, LEE);
  private readonly noted = picture(THREE.UnsignedByteType, SIDE, false, false, SIDE + HUE_ROWS);
  private readonly things = new THREE.WebGLRenderTarget(SIDE * 2, SIDE * 2, { type: THREE.UnsignedByteType, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, generateMipmaps: false });
  private work: Generator<void, void> | null = null;
  private readonly uBase = { value: 0 }; private readonly uRegion = { value: new THREE.Vector3() }; private readonly uGround = { value: null as THREE.Texture | null }; private readonly none = { value: new THREE.Color() };
  private readonly paints = new Map<string, THREE.ShaderMaterial>();
  private readonly bare = this.slab(0); private readonly plant = this.slab(1);
  private readonly rake = paint(TENDED, { uTint: this.none, uGround: this.uGround, uRegion: this.uRegion, uBase: this.uBase });
  private readonly split = full(SPLIT, { uFrom: { value: this.things.texture } });
  private readonly blur = full(BLUR, { uFrom: { value: null }, uStep: { value: new THREE.Vector2() }, uWidth: { value: new THREE.Vector3() }, uShift: { value: new THREE.Vector2() }, uDone: { value: 0 }, uSlab: { value: this.things.texture } });
  private readonly drop = full(DROP, { uFrom: { value: null }, uHeight: this.uGround, uStep: { value: new THREE.Vector2() }, uShift: { value: new THREE.Vector2() }, uDone: { value: 0 } });
  private readonly note = full(NOTE, { uColour: this.uGround, uField: { value: null }, uSlab: { value: this.things.texture } });
  private readonly lay = full(LAND, { uGroundDetail: { value: null }, uLee: { value: this.lee.texture }, uWhat: { value: 0 }, uRegion: { value: new THREE.Vector3() }, uWind: { value: new THREE.Vector2() } });
  private readonly quad = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([-1, 3, 0, -1, -1, 0, 3, -1, 0], 3)), this.split);
  private readonly stage = new THREE.Scene(); private readonly eye = new THREE.Camera();
  constructor() { this.quad.frustumCulled = false; this.stage.add(this.quad); this.rake.depthWrite = false; }
  private slab(plant: number) {
    const m = paint(THINGS, { uBase: this.uBase, uPlant: { value: plant }, uTint: this.none, uGround: this.uGround, uRegion: this.uRegion });
    m.blending = THREE.CustomBlending; m.blendSrc = THREE.OneFactor; m.blendDst = THREE.ZeroFactor; m.blendSrcAlpha = THREE.ZeroFactor; m.blendDstAlpha = THREE.OneFactor; return m;
  }
  get colour() { return this.shown.colour; } get field() { return this.shown.field; } get land() { return this.shown.land; } get bend() { return this.shown.bend; }
  get region() { return this.shown.region; }
  /** The square in the making, or the one in use. */
  get aim() { return this.next.region ?? this.shown.region; }
  get busy() { return !!this.work; }
  /** Begins a new set of pictures; `step` makes them. */
  start(renderer: THREE.WebGLRenderer, region: Region, grounds: readonly MapGround[], standing: readonly MapThing[], scales: MapScales, detail: THREE.Texture) {
    this.next.region = region; this.work = this.make(renderer, region, grounds, standing, scales, detail);
  }
  /** The next piece. A failed one gives the attempt up, and the pictures in use stay. */
  step(): void { if (!this.work) return; try { if (this.work.next().done) this.work = null; } catch (e) { this.work = null; this.next.region = null; console.warn('look: ground map not made:', e); } }
  private *make(renderer: THREE.WebGLRenderer, region: Region, grounds: readonly MapGround[], standing: readonly MapThing[], scales: MapScales, detail: THREE.Texture): Generator<void, void> {
    const { x, z, size, base } = region, half = size / 2, texel = size / SIDE, to = this.next, wind = this.wind.set(Math.cos(scales.wind), Math.sin(scales.wind));
    // looking straight down, with +x to the right and +z up in the picture, so that a place's texel is its share of the square
    const camera = new THREE.OrthographicCamera(-half, half, half, -half, 0, 2000); camera.position.set(x, base + 1000, z); camera.up.set(0, 0, -1); camera.lookAt(x, base, z);
    const mirror = new THREE.Matrix4().makeScale(1, -1, 1); // z grows downwards in such a view; turned over, faces turn too
    camera.updateMatrixWorld(true); camera.projectionMatrix.premultiply(mirror); camera.projectionMatrixInverse.copy(camera.projectionMatrix).invert();
    this.uBase.value = base; this.uRegion.value.set(x, z, 1 / size); this.uGround.value = to.colour.texture;
    const reach = new THREE.Box3(new THREE.Vector3(x - half, -1e6, z - half), new THREE.Vector3(x + half, 1e6, z + half)), box = new THREE.Box3();
    /** Stand-ins that wear our paint, in scenes of so many corners. */
    const proxies = (from: readonly THREE.Mesh[], wear: (mesh: THREE.Mesh, i: number) => THREE.Material) => {
      const scenes: THREE.Scene[] = []; let left = 0;
      from.forEach((mesh, i) => {
        const many = mesh as THREE.InstancedMesh, g = mesh.geometry;
        if (!many.isInstancedMesh) { if (!g.boundingBox) g.computeBoundingBox(); if (!box.copy(g.boundingBox!).applyMatrix4(mesh.matrixWorld).intersectsBox(reach)) return; }
        const corners = (g.index ? g.index.count : g.attributes.position.count) * (many.isInstancedMesh ? many.count : 1);
        if (!scenes.length || corners > left) { const s = new THREE.Scene(); s.matrixWorldAutoUpdate = false; scenes.push(s); left = CORNERS; } left -= corners;
        const own = wear(mesh, i); let proxy: THREE.Mesh;
        if (many.isInstancedMesh) { const p = proxy = new THREE.InstancedMesh(g, own, 0); p.instanceMatrix = many.instanceMatrix; p.count = many.count; } else proxy = new THREE.Mesh(g, own);
        proxy.frustumCulled = false; proxy.matrixAutoUpdate = proxy.matrixWorldAutoUpdate = false; proxy.matrixWorld.copy(mesh.matrixWorld); scenes[scenes.length - 1].add(proxy);
      });
      return scenes;
    };
    /** A list of scenes into one picture, one a frame. */
    const draw = function* (target: THREE.WebGLRenderTarget, alpha: number, scenes: readonly THREE.Scene[]) {
      let first = true; for (const scene of scenes.length ? scenes : [new THREE.Scene()]) { aside(renderer, () => { renderer.setRenderTarget(target); renderer.setClearColor(0x000000, alpha); renderer.autoClear = first; renderer.render(scene, camera); }); first = false; yield; }
    };
    const { quad, stage, eye } = this;
    /** One full-screen pass, in strips. */
    const pass = function* (target: THREE.WebGLRenderTarget, material: THREE.ShaderMaterial, strips = 1) {
      const { width, height } = target;
      for (let k = 0; k < strips; k++) { quad.material = material; target.scissorTest = strips > 1; target.scissor.set(0, Math.floor(height * k / strips), width, Math.ceil(height / strips)); aside(renderer, () => { renderer.setRenderTarget(target); renderer.render(stage, eye); }); yield; }
      target.scissorTest = false; target.scissor.set(0, 0, width, height);
    };
    yield* draw(to.colour, NONE, proxies(grounds.map((g) => g.mesh), (mesh) => {
      const m = (Array.isArray(mesh.material) ? mesh.material[0] : mesh.material) as THREE.MeshStandardMaterial, colours = m.vertexColors && !!mesh.geometry.attributes.color, key = `${colours}${m.color?.getHex() ?? 0}`;
      let own = this.paints.get(key); if (!own) this.paints.set(key, own = paint(GROUND, { uBase: this.uBase, uTint: { value: m.color?.clone() ?? new THREE.Color(1, 1, 1) } }, colours)); return own;
    }));
    yield* draw(this.things, 0, [...proxies(grounds.filter((g) => g.tended).map((g) => g.mesh), () => this.rake), ...proxies(standing.map((t) => t.object), (_, i) => standing[i].plant ? this.plant : this.bare)]);
    yield* pass(to.field, this.split);
    const b = this.blur.uniforms; b.uWidth.value.set(scales.contact, scales.gather, scales.growth).divideScalar(texel); b.uDone.value = 0; b.uShift.value.set(0, 0); b.uFrom.value = to.field.texture; b.uStep.value.set(1 / SIDE, 0);
    yield* pass(this.spare, this.blur, STRIPS);
    b.uFrom.value = this.spare.texture; b.uDone.value = 1; b.uStep.value.set(0, 1 / SIDE); b.uShift.value.copy(wind).multiplyScalar(-scales.gather * 0.45 / size);
    yield* pass(to.field, this.blur, STRIPS);
    this.note.uniforms.uField.value = to.field.texture; yield* pass(this.noted, this.note);
    const notes = new Uint8Array(SIDE * (SIDE + HUE_ROWS) * 4); let fail: unknown = null, wait = true;
    renderer.readRenderTargetPixelsAsync(this.noted, 0, 0, SIDE, SIDE + HUE_ROWS, notes).then(() => { wait = false; }, (e: unknown) => { wait = false; fail = e; }); yield;
    const d = this.drop.uniforms; d.uFrom.value = to.field.texture; d.uStep.value.set(1 / LEE, 0); d.uShift.value.copy(wind).multiplyScalar(-11 / size); d.uDone.value = 0;
    yield* pass(this.spareLee, this.drop);
    d.uFrom.value = this.spareLee.texture; d.uStep.value.set(0, 1 / LEE); d.uShift.value.set(0, 0); d.uDone.value = 1;
    yield* pass(this.lee, this.drop);
    const l = this.lay.uniforms; l.uGroundDetail.value = detail; l.uWind.value.copy(wind); l.uRegion.value.set(x, z, 1 / size); l.uWhat.value = 0; yield* pass(to.land, this.lay, STRIPS);
    l.uWhat.value = 2; yield* pass(to.bend, this.lay, 2);
    while (wait) yield; // the card is not waited for
    if (fail) throw fail;
    if (this.farOld || Math.max(Math.abs(x - this.farAt.x), Math.abs(z - this.farAt.y)) > FAR_STEP) { l.uWhat.value = 1; l.uRegion.value.set(x, z, 1 / FAR); this.farAt.set(x, z); this.farOld = false; yield* pass(this.far, this.lay); }
    to.notes = notes;
    this.next = this.shown; this.shown = to; this.next.region = null; this.version++;
  }
  get ready() { return !!this.shown.notes; }
  get side() { return SIDE; }
  /** Height of the ground, or null where there is none. */
  height(x: number, z: number): number | null {
    const { region: r, notes: h } = this.shown; if (!r || !h) return null;
    const u = ((x - r.x) / r.size + 0.5) * SIDE - 0.5, v = ((z - r.z) / r.size + 0.5) * SIDE - 0.5, i = Math.floor(u), j = Math.floor(v);
    if (i < 0 || j < 0 || i > SIDE - 2 || j > SIDE - 2) return null;
    const k = j * SIDE + i, a = heightIn(h, k), b = heightIn(h, k + 1), c = heightIn(h, k + SIDE), d = heightIn(h, k + SIDE + 1);
    if (a === null || b === null || c === null || d === null) return null;
    const p = u - i, q = v - j; return r.base + (a * (1 - p) + b * p) * (1 - q) + (c * (1 - p) + d * p) * q;
  }
  /** One channel of the field at the nearest texel, 0 to 1. */
  mark(x: number, z: number, channel: 0 | 1 | 2 | 3): number {
    const { region: r, notes: m } = this.shown; if (!r || !m) return 0;
    const i = Math.floor(((x - r.x) / r.size + 0.5) * SIDE), j = Math.floor(((z - r.z) / r.size + 0.5) * SIDE);
    return i < 0 || j < 0 || i >= SIDE || j >= SIDE ? 0 : markIn(m, j * SIDE + i, channel);
  }
  /** Does something stand in this square of the map? */
  stands(i: number, j: number): boolean { const s = this.shown.notes; return !!s && i >= 0 && j >= 0 && i < SIDE && j < SIDE && s[(j * SIDE + i) * 4 + 3] > 127; }
  /** The ground's own colour there, linear, into `out`. */
  tint(x: number, z: number, out: THREE.Color): THREE.Color {
    const { region: r, notes: h } = this.shown; if (!r || !h) return out;
    const cell = (v: number) => Math.max(0, Math.min(HUES - 1, Math.floor((v / r.size + 0.5) * HUES))), k = (SIDE * SIDE + cell(z - r.z) * HUES + cell(x - r.x)) * 4, part = (c: number) => (h[k + c] / 255) ** 2;
    return out.setRGB(part(0), part(1), part(2));
  }
  dispose() {
    this.work = null; this.shown.dispose(); this.next.dispose(); for (const t of [this.far, this.spare, this.lee, this.spareLee, this.noted, this.things]) t.dispose();
    for (const m of [...this.paints.values(), this.bare, this.plant, this.rake, this.split, this.blur, this.drop, this.note, this.lay]) m.dispose(); this.paints.clear(); this.quad.geometry.dispose();
  }
}
