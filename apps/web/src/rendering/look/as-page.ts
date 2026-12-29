import * as THREE from 'three';
import { pageSamples, pageTarget, sceneFinish } from '../WorldLook.ts';

const QUAD = 'varying vec2 vAt; uniform vec2 uPart;\nvoid main() { vAt = ( position.xy * 0.5 + 0.5 ) * uPart; gl_Position = vec4( position.xy, 0.0, 1.0 ); }';

/** The page's scene drawn beside the page, for a mirror or for the light the ground sends back. The driver finishes a program anew, a
 *  tenth of a second each, for every kind of target it draws into: how a pixel and its depth are stored, and how many samples it has. On a first
 *  visit that held the page for three seconds, with 27 programs drawn into a target of another kind. So such a picture is drawn into
 *  one of the page's own kind, and copied from there: WorldPost's for this scene as it is now, with the look's passes or without.
 *  Not covered: a WorldPost that failed draws straight to the canvas, which is of another kind again. */
export class AsPage {
  private view: THREE.WebGLRenderTarget | null = null;
  private readonly width: number; private readonly height: number; private readonly filter: THREE.MagnificationTextureFilter;
  private readonly quad = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3)), new THREE.ShaderMaterial({ name: 'copy with depth',
    uniforms: { uFrom: { value: null }, uDepth: { value: null }, uPart: { value: new THREE.Vector2(1, 1) } }, vertexShader: QUAD, blending: THREE.NoBlending, depthFunc: THREE.AlwaysDepth, toneMapped: false,
    fragmentShader: 'varying vec2 vAt; uniform sampler2D uFrom, uDepth;\nvoid main() { gl_FragColor = texture2D( uFrom, vAt ); gl_FragDepth = texture2D( uDepth, vAt ).x; }' }));
  private readonly flat = new THREE.Scene();
  private readonly camera = new THREE.Camera();
  constructor(width: number, height = width, filter: THREE.MagnificationTextureFilter = THREE.NearestFilter) { this.width = width; this.height = height; this.filter = filter; this.quad.frustumCulled = false; this.flat.add(this.quad); }
  /** Where to draw: its lower left corner, that large. */
  target(renderer: THREE.WebGLRenderer, scene: THREE.Scene, width = this.width, height = this.height): THREE.WebGLRenderTarget {
    const half = sceneFinish.has(scene);
    if (this.view?.samples !== pageSamples(renderer, half) || this.view.texture.type !== (half ? THREE.HalfFloatType : THREE.UnsignedByteType)) { this.free(); this.view = pageTarget(renderer, this.width, this.height, half); this.view.texture.minFilter = this.view.texture.magFilter = this.filter; }
    const { view } = this; view.viewport.set(0, 0, width, height); view.scissor.copy(view.viewport); view.scissorTest = true; return view;
  }
  /** What copies it, for whoever asks for programs early. */
  get copying(): THREE.ShaderMaterial { return this.quad.material; }
  get texture() { return this.view!.texture; }
  /** What was drawn last, with its depth, into `to` as that has its viewport. */
  copy(renderer: THREE.WebGLRenderer, to: THREE.WebGLRenderTarget) {
    const { uniforms: u } = this.quad.material, { viewport } = this.view!, { autoClear } = renderer;
    u.uFrom.value = this.view!.texture; u.uDepth.value = this.view!.depthTexture; u.uPart.value.set(viewport.z / this.width, viewport.w / this.height);
    renderer.autoClear = false; renderer.setRenderTarget(to); try { renderer.render(this.flat, this.camera); } finally { renderer.autoClear = autoClear; }
  }
  private free() { this.view?.depthTexture?.dispose(); this.view?.dispose(); this.view = null; }
  dispose() { this.free(); this.quad.geometry.dispose(); this.quad.material.dispose(); }
}
