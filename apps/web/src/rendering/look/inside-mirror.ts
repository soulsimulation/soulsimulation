// What glass inside a space mirrors (#9596): the page's own scene, drawn from one point to a small cube, one side a frame,
// with the sky's light where nothing stands, then filtered once for every roughness.
//
// The scene is drawn as it stands before the page's own draw, into a target flagged as WorldPost's is, so that three uses
// the programs it already has. Nothing of the page notices: its hooks do not run, its shadow maps are read and not drawn
// again, no matrix is updated and no object is moved, and everything set for the draw is put back in the same call.
import * as THREE from 'three';
import { GRADE_A } from '../../atmosphere/grade.ts';

/** Sides drawn at this many times the size, then averaged. */
const FINER = 2;
/** A share of the exposure, so that what the screen would show as white keeps its brightness; 8 bits are too few for that at night. */
const DIMMED = 0.35;
/** What groups/tone.ts puts in the materials' own text, backwards: the map holds light, and the curve comes once, where
 *  the glass is drawn. The page's curve is straight in the range used here; 'agx' is not undone. */
export const UNDO_TONE = /* glsl */`
    vec3 undoToe( vec3 c, float veil ) { float least = max( min( c.r, min( c.g, c.b ) ), 0.0 ); return c + ( least < veil ? 2.0 * sqrt( veil * least ) - least : veil ); }
    vec3 undoNeutral( vec3 c ) {
      float peak = min( max( c.r, max( c.g, c.b ) ), 0.98 ); if ( peak < 0.76 ) return c;
      float was = 0.0576 / ( 1.0 - peak ) + 0.52, white = 1.0 - 1.0 / ( 0.15 * ( was - peak ) + 1.0 );
      return max( ( min( c, vec3( peak ) ) - peak * white ) / ( 1.0 - white ), 0.0 ) * was / peak;
    }`;
/** Up first: the least stands there, and the first side also wakes on the graphics card what the page's own camera had not seen. */
const SIDES = [2, 0, 3, 1, 4, 5] as const;
const NO_HOOK = () => {};
const VERT = 'varying vec2 vAt;\nvoid main() { vAt = position.xy; gl_Position = vec4( position.xy, 0.0, 1.0 ); }';
const DIR = 'varying vec2 vAt; uniform mat4 uUnproject; uniform mat4 uTurn;\nvec3 direction() { return normalize( mat3( uTurn ) * ( uUnproject * vec4( vAt, 1.0, 1.0 ) ).xyz ); }\n';
const material = (uniforms: Record<string, THREE.IUniform>, main: string) => new THREE.ShaderMaterial({ uniforms: { uUnproject: { value: new THREE.Matrix4() }, uTurn: { value: new THREE.Matrix4() }, ...uniforms }, vertexShader: VERT, fragmentShader: DIR + main, blending: THREE.NoBlending, depthTest: false, depthWrite: false, toneMapped: false });
function cube(size: number, name: string, mipmaps: boolean) {
  const t = new THREE.WebGLCubeRenderTarget(size, { type: THREE.HalfFloatType, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: mipmaps, depthBuffer: false, colorSpace: THREE.LinearSRGBColorSpace });
  t.texture.name = name; return t;
}
/** three's own list of levels for a filtered map of this size (PMREMGenerator: down to 8 pixels a side). */
export const mirrorLevels = (size: number) => Math.log2(size) - 2;

export class InsideMirror {
  readonly size: number;
  private readonly view: THREE.WebGLRenderTarget;
  private readonly sides: THREE.WebGLCubeRenderTarget;
  private readonly out: THREE.WebGLCubeRenderTarget;
  private readonly eye = new THREE.CubeCamera(0.5, 1500, null as unknown as THREE.WebGLCubeRenderTarget);
  private readonly quad = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3)));
  private readonly flat = new THREE.Scene();
  private readonly flatCamera = new THREE.Camera();
  private readonly toLight = material({ uDrawn: { value: null }, uSky: { value: null }, uExposure: { value: 1 }, uNeutral: { value: 0 }, uVeil: { value: 0 } }, /* glsl */`
    uniform sampler2D uDrawn; uniform samplerCube uSky; uniform float uExposure, uNeutral, uVeil;
    ${UNDO_TONE}
    void main() {
      vec4 c = texture2D( uDrawn, vAt * 0.5 + 0.5 );
      vec3 s = c.rgb / max( c.a, 1e-3 ), light = mix( s / 12.92, pow( ( s + 0.055 ) / 1.055, vec3( 2.4 ) ), step( 0.04045, s ) );
      if ( uNeutral > 0.5 ) light = undoToe( undoNeutral( light ), 0.04 );
      if ( uVeil > 0.0 ) light = undoToe( light, uVeil );
      gl_FragColor = vec4( mix( textureLod( uSky, direction(), 0.0 ).rgb, light / uExposure, c.a ), 1.0 );
    }`);
  private readonly filter = material({ uFrom: { value: null }, uRough: { value: 0 }, uTexels: { value: 0 }, uSky: { value: null }, uSkyLod: { value: 0 }, uShare: { value: 1 } }, /* glsl */`
    uniform samplerCube uFrom, uSky; uniform float uRough, uTexels, uSkyLod, uShare;
    vec4 share( vec3 light, vec3 n ) { return vec4( uShare < 1.0 ? mix( textureLod( uSky, n, uSkyLod ).rgb, light, uShare ) : light, 1.0 ); }
    void main() {
      vec3 n = direction(), sum = vec3( 0.0 ); float weight = 0.0, a2 = pow( uRough, 4.0 );
      if ( uRough == 0.0 ) { gl_FragColor = share( textureLod( uFrom, n, 0.0 ).rgb, n ); return; }
      vec3 t = normalize( cross( abs( n.y ) < 0.9 ? vec3( 0.0, 1.0, 0.0 ) : vec3( 1.0, 0.0, 0.0 ), n ) ), b = cross( n, t );
      for ( int i = 0; i < 48; i ++ ) { // GGX, looking straight at the surface; each sample from the level its share of the lobe covers
        float x = ( float( i ) + 0.5 ) / 48.0, q = 1.0 / ( 1.0 - x + a2 * x ), l = ( 1.0 - x - a2 * x ) * q, phi = float( i ) * 2.39996323;
        if ( l <= 0.0 ) continue;
        vec3 d = n * l + ( t * cos( phi ) + b * sin( phi ) ) * 2.0 * sqrt( a2 * x * ( 1.0 - x ) ) * q;
        sum += textureLod( uFrom, d, max( 0.0, 0.5 * log2( a2 * q * q * uTexels / 48.0 ) + 0.5 ) ).rgb * l; weight += l;
      }
      gl_FragColor = share( sum / weight, n );
    }`);
  /** How many of SIDES are drawn; 6: all. */
  private side = 6; private made = false;
  /** How much of the picture the filtered map holds. */
  share = 1;

  constructor(size: number) {
    this.size = size;
    this.view = new THREE.WebGLRenderTarget(size * FINER, size * FINER, { type: THREE.UnsignedByteType, colorSpace: THREE.SRGBColorSpace, generateMipmaps: false, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter });
    // as the canvas and WorldPost's target: three draws with the programs it has, tone-mapped and encoded, in plain bytes
    this.view.texture.internalFormat = 'RGBA8'; (this.view as unknown as { isXRRenderTarget: boolean }).isXRRenderTarget = true;
    this.sides = cube(size, 'sides of the inside', true); this.out = cube(size, 'light of the inside', false);
    for (let i = 0; i < mirrorLevels(size); i++) (this.out.texture.mipmaps as unknown[]).push({ width: size >> i, height: size >> i });
    (this.out.texture as THREE.CubeTexture & { isPMREMTexture?: boolean }).isPMREMTexture = true;
    this.eye.coordinateSystem = THREE.WebGLCoordinateSystem; this.eye.updateCoordinateSystem();
    this.quad.frustumCulled = false; this.flat.add(this.quad);
  }
  /** Filtered as three filters an environment; holds the last whole capture. */
  get texture(): THREE.CubeTexture { return this.out.texture; }
  get busy() { return this.side < 6; }
  /** Draw it anew, from this point. */
  begin(at: THREE.Vector3) { this.eye.position.copy(at); this.eye.updateMatrixWorld(true); this.side = 0; }

  /** One side, and with the last one the filtered map: true when that is done. `left` are not drawn, `still` lose their
   *  own hooks for the draw, `tone` is the curve the materials wear. */
  step(renderer: THREE.WebGLRenderer, scene: THREE.Scene, sky: THREE.Texture, day: number, left: readonly THREE.Object3D[], still: readonly THREE.Object3D[], tone: { curve: string; veil: number } = { curve: 'page', veil: 0 }, whole: (draw: () => void) => boolean = (draw) => { draw(); return true; }): boolean {
    if (this.side >= 6) return false;
    const target = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel();
    const side = SIDES[this.side], camera = this.eye.children[side] as THREE.PerspectiveCamera, u = this.toLight.uniforms;
    try {
      const exposure = this.draw(renderer, scene, camera, 1 + (DIMMED - 1) * day, left, still, whole); if (exposure === null) return false;
      u.uExposure.value = exposure;
      u.uNeutral.value = tone.curve === 'neutral' ? 1 : 0; u.uVeil.value = tone.veil; u.uDrawn.value = this.view.texture; u.uSky.value = sky;
      this.sides.texture.mipmapsAutoUpdate = this.side === 5;
      // both programs are asked for with the first side, into a map that holds nothing yet
      if (!whole(() => { this.face(renderer, this.sides, 0, side, this.toLight); if (!this.made) this.face(renderer, this.out, 0, 0, this.filter); })) return false;
      this.made = true; if (++this.side < 6) return false;
      this.sift(renderer, sky); return true;
    } catch (e) { this.side = 6; throw e; } finally { renderer.setRenderTarget(target, face, level); }
  }

  /** The filtered map anew, with `share` of the picture in it and the rest the sky's light, as whatever mirrors it had it before there was a picture. */
  rise(renderer: THREE.WebGLRenderer, sky: THREE.Texture, share: number) {
    this.share = share; if (this.busy) return; // the sides are being drawn: their last one does it
    const target = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel();
    try { this.sift(renderer, sky); } finally { renderer.setRenderTarget(target, face, level); }
  }
  private sift(renderer: THREE.WebGLRenderer, sky: THREE.Texture) {
    const f = this.filter.uniforms, last = this.out.texture.mipmaps.length - 1, levels = Math.max(sky.mipmaps?.length ?? 0, 1) - 1;
    f.uFrom.value = this.sides.texture; f.uTexels.value = 6 * this.size * this.size; f.uSky.value = sky; f.uShare.value = this.share;
    for (let i = 0; i <= last; i++) { f.uSkyLod.value = i * levels / last; f.uRough.value = 1 - Math.sqrt(1 - i / last); for (let s = 0; s < 6; s++) this.face(renderer, this.out, i, s, this.filter); }
  }

  /** The scene from `camera` into `view`; returns the exposure it was drawn with, or null if not all of it could be drawn yet. */
  private draw(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.PerspectiveCamera, dimmed: number, left: readonly THREE.Object3D[], still: readonly THREE.Object3D[], whole: (draw: () => void) => boolean): number | null {
    const { shadowMap } = renderer, { autoUpdate, needsUpdate } = shadowMap, { background, matrixWorldAutoUpdate, onBeforeRender, onAfterRender } = scene, exposure = renderer.toneMappingExposure, { autoClear } = renderer;
    const fog = scene.fog as THREE.FogExp2 & THREE.Fog | null, density = fog?.density, far = fog?.far, grade = GRADE_A.x, clear = renderer.getClearColor(new THREE.Color()), alpha = renderer.getClearAlpha();
    const masks = left.map((o) => o.layers.mask), hooks = still.map((o) => Object.getOwnPropertyDescriptor(o, 'onBeforeRender'));
    try {
      for (const o of left) o.layers.mask = 0;
      for (const o of still) o.onBeforeRender = NO_HOOK;
      scene.onBeforeRender = scene.onAfterRender = NO_HOOK; scene.matrixWorldAutoUpdate = false; scene.background = null;
      // air and colour grade belong to the way from the eye, and work on what the screen shows
      GRADE_A.x = 0; if (fog) { if (density !== undefined) fog.density = 0; if (far !== undefined) fog.far = 1e9; }
      shadowMap.autoUpdate = shadowMap.needsUpdate = false;
      renderer.toneMappingExposure = exposure * dimmed; renderer.autoClear = true; renderer.setClearColor(0, 0);
      renderer.setRenderTarget(this.view); if (!whole(() => renderer.render(scene, camera))) return null;
    } finally {
      left.forEach((o, i) => { o.layers.mask = masks[i]; });
      still.forEach((o, i) => { const had = hooks[i]; if (had) Object.defineProperty(o, 'onBeforeRender', had); else delete (o as Partial<THREE.Object3D>).onBeforeRender; });
      Object.assign(scene, { onBeforeRender, onAfterRender, matrixWorldAutoUpdate, background });
      GRADE_A.x = grade; if (fog) { if (density !== undefined) fog.density = density; if (far !== undefined) fog.far = far; }
      shadowMap.autoUpdate = autoUpdate; shadowMap.needsUpdate = needsUpdate;
      renderer.toneMappingExposure = exposure; renderer.autoClear = autoClear; renderer.setClearColor(clear, alpha);
    }
    return exposure * dimmed;
  }
  /** One side of one level, a texel at a time. */
  private face(renderer: THREE.WebGLRenderer, to: THREE.WebGLCubeRenderTarget, level: number, side: number, using: THREE.ShaderMaterial) {
    const camera = this.eye.children[side] as THREE.PerspectiveCamera, px = this.size >> level;
    using.uniforms.uUnproject.value.copy(camera.projectionMatrixInverse); using.uniforms.uTurn.value.copy(camera.matrixWorld);
    this.quad.material = using; to.viewport.set(0, 0, px, px);
    renderer.setRenderTarget(to, side, level); renderer.render(this.flat, this.flatCamera);
    to.viewport.set(0, 0, this.size, this.size);
  }
  dispose() { for (const t of [this.view, this.sides, this.out]) t.dispose(); this.toLight.dispose(); this.filter.dispose(); this.quad.geometry.dispose(); }
}
