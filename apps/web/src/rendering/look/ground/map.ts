// #9942: a square of ground seen from straight above, drawn when the page starts, when the camera has gone on and when
// something was built or taken away: the ground's own colour and height, and beside it what stands on it, blurred. From
// that the shader and the stones know where walls, trunks and plants meet the ground, in any world and for any shape.
import * as THREE from 'three';
import { aside, drawFull } from './detail.ts';
import { FAR, GROUND_LAYOUT } from './surface.ts';

export type Region = { x: number; z: number; size: number; base: number };
/** `tended`: raked and trodden, not blown over. */
export type MapGround = { mesh: THREE.Mesh; tended: boolean };
export type MapThing = { object: THREE.Mesh; plant: boolean };
export type MapScales = { /** Metres: how far a thing's nearness reaches (contact, gathered sand, what grows). */ contact: number; gather: number; growth: number; /** Gathered sand lies more on the side away from the wind (radians, 0 is towards +x). */ wind: number };
const SIDE = 1024, LEE = 256;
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

export class GroundMap {
  region: Region | null = null;
  /** Goes up with every finished map, when its values can be read. */
  version = 0;
  /** Linear colour of the ground, and its height over `region.base`. */
  colour: THREE.WebGLRenderTarget;
  /** Covered, gathered, plants, tended; each 0 to 1. */
  field: THREE.WebGLRenderTarget;
  /** Sand the wind drops behind large things, and hollows. */
  lee: THREE.WebGLRenderTarget;
  /** Loose sand, bedrock, dark sand, rubble. */
  land: THREE.WebGLRenderTarget;
  /** The same for the wide land around; and how ripples bend and humps slope. */
  far: THREE.WebGLRenderTarget; bend: THREE.WebGLRenderTarget;
  private readonly spare: THREE.WebGLRenderTarget; private readonly spareLee: THREE.WebGLRenderTarget;
  private things: THREE.WebGLRenderTarget | null = null;
  private heights: Uint16Array | null = null;
  private marks: Uint8Array | null = null;
  private solid: Uint8Array | null = null;
  private reading = 0;
  constructor() {
    const of = (type: THREE.TextureDataType, side = SIDE) => new THREE.WebGLRenderTarget(side, side, { type, depthBuffer: type === THREE.HalfFloatType && side === SIDE, generateMipmaps: false, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter });
    this.colour = of(THREE.HalfFloatType); this.field = of(THREE.UnsignedByteType); this.spare = of(THREE.UnsignedByteType); this.lee = of(THREE.HalfFloatType, LEE); this.spareLee = of(THREE.HalfFloatType, LEE); this.land = of(THREE.UnsignedByteType); this.far = of(THREE.UnsignedByteType); this.bend = of(THREE.HalfFloatType, SIDE / 2);
    for (const { texture } of [this.land, this.far]) { texture.generateMipmaps = true; texture.minFilter = THREE.LinearMipmapLinearFilter; }
  }
  draw(renderer: THREE.WebGLRenderer, region: Region, grounds: readonly MapGround[], standing: readonly MapThing[], scales: MapScales, detail: THREE.Texture) {
    const { x, z, size, base } = region, half = size / 2, texel = size / SIDE;
    // looking straight down, with +x to the right and +z up in the picture, so that a place's texel is its share of the square
    const camera = new THREE.OrthographicCamera(-half, half, half, -half, 0, 2000); camera.position.set(x, base + 1000, z); camera.up.set(0, 0, -1); camera.lookAt(x, base, z);
    const mirror = new THREE.Matrix4().makeScale(1, -1, 1); // z grows downwards in such a view; turned over, faces turn too
    camera.updateMatrixWorld(true); camera.projectionMatrix.premultiply(mirror); camera.projectionMatrixInverse.copy(camera.projectionMatrix).invert();
    const material = (fragmentShader: string, uniforms: Record<string, THREE.IUniform>, vertexColors: boolean) => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: WORLD, fragmentShader, uniforms, side: THREE.DoubleSide, vertexColors, toneMapped: false });
    const made: THREE.Material[] = [], reach = new THREE.Box3(new THREE.Vector3(x - half, -1e6, z - half), new THREE.Vector3(x + half, 1e6, z + half)), box = new THREE.Box3();
    const proxies = (from: readonly THREE.Mesh[], wear: (mesh: THREE.Mesh, i: number) => THREE.Material) => {
      const scene = new THREE.Scene(); scene.matrixWorldAutoUpdate = false;
      from.forEach((mesh, i) => {
        const many = mesh as THREE.InstancedMesh;
        if (!many.isInstancedMesh) { if (!mesh.geometry.boundingBox) mesh.geometry.computeBoundingBox(); if (!box.copy(mesh.geometry.boundingBox!).applyMatrix4(mesh.matrixWorld).intersectsBox(reach)) return; }
        const own = wear(mesh, i); if (!made.includes(own)) made.push(own);
        let proxy: THREE.Mesh;
        if (many.isInstancedMesh) { const p = proxy = new THREE.InstancedMesh(mesh.geometry, own, 0); p.instanceMatrix = many.instanceMatrix; p.count = many.count; } else proxy = new THREE.Mesh(mesh.geometry, own);
        proxy.frustumCulled = false; proxy.matrixAutoUpdate = proxy.matrixWorldAutoUpdate = false; proxy.matrixWorld.copy(mesh.matrixWorld); scene.add(proxy);
      });
      return scene;
    };
    const paint = new Map<string, THREE.ShaderMaterial>();
    const ground = proxies(grounds.map((g) => g.mesh), (mesh) => {
      const m = (Array.isArray(mesh.material) ? mesh.material[0] : mesh.material) as THREE.MeshStandardMaterial, colours = m.vertexColors && !!mesh.geometry.attributes.color, key = `${colours}${m.color?.getHex() ?? 0}`;
      let own = paint.get(key); if (!own) paint.set(key, own = material(GROUND, { uBase: { value: base }, uTint: { value: m.color ?? new THREE.Color(1, 1, 1) } }, colours));
      return own;
    });
    const slab = (plant: number) => material(THINGS, { uBase: { value: base }, uPlant: { value: plant }, uTint: { value: new THREE.Color() }, uGround: { value: this.colour.texture }, uRegion: { value: new THREE.Vector3(x, z, 1 / size) } }, false), bare = slab(0), plants = slab(1);
    for (const m of [bare, plants]) { m.blending = THREE.CustomBlending; m.blendSrc = THREE.OneFactor; m.blendDst = THREE.ZeroFactor; m.blendSrcAlpha = THREE.ZeroFactor; m.blendDstAlpha = THREE.OneFactor; }
    const rake = material(TENDED, { uTint: { value: new THREE.Color() }, uGround: { value: this.colour.texture }, uRegion: { value: new THREE.Vector3(x, z, 1 / size) }, uBase: { value: base } }, false), tended = proxies(grounds.filter((g) => g.tended).map((g) => g.mesh), () => rake); rake.depthWrite = false; made.push(rake);
    const things = proxies(standing.map((t) => t.object), (_, i) => standing[i].plant ? plants : bare);
    this.things ??= new THREE.WebGLRenderTarget(SIDE * 2, SIDE * 2, { type: THREE.UnsignedByteType, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, generateMipmaps: false });
    aside(renderer, () => {
      renderer.setRenderTarget(this.colour); renderer.setClearColor(0x000000, NONE); renderer.render(ground, camera);
      renderer.setRenderTarget(this.things); renderer.setClearColor(0x000000, 0); renderer.render(tended, camera); renderer.autoClear = false; renderer.render(things, camera); renderer.autoClear = true;
    });
    const full = (fragmentShader: string, uniforms: Record<string, THREE.IUniform>) => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: FULL, fragmentShader, uniforms, depthTest: false, depthWrite: false, toneMapped: false });
    const split = full(SPLIT, { uFrom: { value: this.things.texture } }), width = new THREE.Vector3(scales.contact, scales.gather, scales.growth).divideScalar(texel), blur = full(BLUR, { uFrom: { value: null }, uStep: { value: new THREE.Vector2() }, uWidth: { value: width }, uShift: { value: new THREE.Vector2() }, uDone: { value: 0 }, uSlab: { value: this.things.texture } });
    drawFull(renderer, split, (draw) => draw(this.field));
    const solid = this.look(renderer, this.field); // what stands here, before it is blurred
    drawFull(renderer, blur, (draw) => {
      const u = blur.uniforms;
      u.uFrom.value = this.field.texture; u.uStep.value.set(1 / SIDE, 0); draw(this.spare);
      u.uFrom.value = this.spare.texture; u.uDone.value = 1; u.uStep.value.set(0, 1 / SIDE); u.uShift.value.set(-Math.cos(scales.wind), -Math.sin(scales.wind)).multiplyScalar(scales.gather * 0.45 / size); draw(this.field);
    });
    const drop = full(DROP, { uFrom: { value: this.field.texture }, uHeight: { value: this.colour.texture }, uStep: { value: new THREE.Vector2(1 / LEE, 0) }, uShift: { value: new THREE.Vector2(-Math.cos(scales.wind), -Math.sin(scales.wind)).multiplyScalar(11 / size) }, uDone: { value: 0 } });
    drawFull(renderer, drop, (draw) => { draw(this.spareLee); const u = drop.uniforms; u.uFrom.value = this.spareLee.texture; u.uStep.value.set(0, 1 / LEE); u.uShift.value.set(0, 0); u.uDone.value = 1; draw(this.lee); });
    const land = full(LAND, { uGroundDetail: { value: detail }, uLee: { value: this.lee.texture }, uWhat: { value: 0 }, uRegion: { value: new THREE.Vector3(x, z, 1 / size) }, uWind: { value: new THREE.Vector2(Math.cos(scales.wind), Math.sin(scales.wind)) } });
    drawFull(renderer, land, (draw) => { const u = land.uniforms; draw(this.land); u.uWhat.value = 2; draw(this.bend); u.uWhat.value = 1; u.uRegion.value.z = 1 / FAR; draw(this.far); });
    for (const m of new Set([...made, split, blur, drop, land, bare, plants])) m.dispose();
    this.region = region; this.heights = this.marks = this.solid = null;
    this.read(renderer, solid);
  }
  private look(renderer: THREE.WebGLRenderer, from: THREE.WebGLRenderTarget) { return renderer.readRenderTargetPixelsAsync(from, 0, 0, SIDE, SIDE, new Uint8Array(SIDE * SIDE * 4)) as Promise<Uint8Array>; }
  /** The pictures back into memory, without waiting for the card. */
  private read(renderer: THREE.WebGLRenderer, first: Promise<Uint8Array>) {
    const mine = ++this.reading, heights = new Uint16Array(SIDE * SIDE * 4);
    void Promise.all([renderer.readRenderTargetPixelsAsync(this.colour, 0, 0, SIDE, SIDE, heights), this.look(renderer, this.field), first])
      .then(([, marks, solid]) => { if (mine !== this.reading) return; this.heights = heights; this.marks = marks; this.solid = solid; this.version++; })
      .catch((e: unknown) => { if (mine === this.reading) console.warn('look: ground map not read:', e); });
  }
  get ready() { return !!this.heights; }
  get side() { return SIDE; }
  /** Height of the ground, or null where there is none. */
  height(x: number, z: number): number | null {
    const r = this.region, h = this.heights; if (!r || !h) return null;
    const u = ((x - r.x) / r.size + 0.5) * SIDE - 0.5, v = ((z - r.z) / r.size + 0.5) * SIDE - 0.5, i = Math.floor(u), j = Math.floor(v);
    if (i < 0 || j < 0 || i > SIDE - 2 || j > SIDE - 2) return null;
    const at = (a: number, b: number) => THREE.DataUtils.fromHalfFloat(h[(b * SIDE + a) * 4 + 3]), a = at(i, j), b = at(i + 1, j), c = at(i, j + 1), d = at(i + 1, j + 1);
    if (Math.min(a, b, c, d) < -20000) return null;
    const p = u - i, q = v - j; return r.base + (a * (1 - p) + b * p) * (1 - q) + (c * (1 - p) + d * p) * q;
  }
  /** One channel of the field at the nearest texel, 0 to 1. */
  mark(x: number, z: number, channel: 0 | 1 | 2 | 3): number {
    const r = this.region, m = this.marks; if (!r || !m) return 0;
    const i = Math.floor(((x - r.x) / r.size + 0.5) * SIDE), j = Math.floor(((z - r.z) / r.size + 0.5) * SIDE);
    return i < 0 || j < 0 || i >= SIDE || j >= SIDE ? 0 : m[(j * SIDE + i) * 4 + channel] / 255;
  }
  /** Does something stand in this square of the map? */
  stands(i: number, j: number): boolean { return !!this.solid && i >= 0 && j >= 0 && i < SIDE && j < SIDE && this.solid[(j * SIDE + i) * 4 + 1] > 80; }
  /** The ground's own colour there, linear, into `out`. */
  tint(x: number, z: number, out: THREE.Color): THREE.Color {
    const r = this.region, h = this.heights; if (!r || !h) return out;
    const i = Math.max(0, Math.min(SIDE - 1, Math.floor(((x - r.x) / r.size + 0.5) * SIDE))), j = Math.max(0, Math.min(SIDE - 1, Math.floor(((z - r.z) / r.size + 0.5) * SIDE))), k = (j * SIDE + i) * 4, f = THREE.DataUtils.fromHalfFloat;
    return out.setRGB(f(h[k]), f(h[k + 1]), f(h[k + 2]));
  }
  dispose() { this.reading++; this.colour.dispose(); this.field.dispose(); this.spare.dispose(); this.lee.dispose(); this.spareLee.dispose(); this.land.dispose(); this.far.dispose(); this.bend.dispose(); this.things?.dispose(); this.things = null; this.heights = this.marks = this.solid = null; this.region = null; }
}
