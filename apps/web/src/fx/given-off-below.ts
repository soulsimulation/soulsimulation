// What is under a spot that drips (fx/given-off.ts): a drop stops on the first thing below it, a roof, a tree, a table, as rain
// does (atmosphere/rain-cover.ts, whose way this is, around the camera and only while the world is wet). Each spot has a small
// tile of its own, drawn from the spot straight down, so what is over it, its own cloud or roof, is not in it.
import * as THREE from 'three';

/** Tiles in all, and their size in the picture they share; deeper than `DEEP` m is not looked. */
export const TILES = 64;
const SIDE = 8, PX = 64;
export const DEEP = 64;
const material = new THREE.ShaderMaterial({ name: 'given off: what is below', side: THREE.DoubleSide, fog: false, uniforms: { uBox: { value: new THREE.Vector4() } },
  vertexShader: `#include <common>
#include <batching_pars_vertex>
uniform vec4 uBox; varying float vDown;
void main(){
#include <batching_vertex>
#include <begin_vertex>
 vec4 w = vec4(transformed, 1.);
#ifdef USE_BATCHING
 w = batchingMatrix * w;
#endif
#ifdef USE_INSTANCING
 w = instanceMatrix * w;
#endif
 w = modelMatrix * w; vDown = (uBox.w - w.y) / ${DEEP.toFixed(1)};
 gl_Position = vec4((w.x - uBox.x) / uBox.z, (w.z - uBox.y) / uBox.z, vDown * 2. - 1., 1.);
}`,
  fragmentShader: `varying float vDown;
void main(){ if (vDown < 0.) discard; float h = floor(clamp(vDown, 0., 1.) * 65535.); gl_FragColor = vec4(floor(h / 256.) / 255., mod(h, 256.) / 255., 0., 1.); }` });
/** It is looked from this far under the spot, m, so the edge it drips from isn't in the way. */
export const FROM = 0.02;
/** The card's side: metres down from the spot to the first thing under (x, z), or -1. `t`: tile + 1, half its width, its middle. */
export const BELOW = /* glsl */`
uniform highp sampler2D uBelow;
float below(vec4 t, vec2 xz){
  vec2 at = (xz - t.zw) / (2. * t.y) + .5; if (t.x < .5 || any(lessThan(at, vec2(0.))) || any(greaterThanEqual(at, vec2(1.)))) return -1.;
  float n = t.x - 1.; vec4 h = texture2D(uBelow, (vec2(mod(n, ${SIDE}.), floor(n / ${SIDE}.)) + at) / ${SIDE}.);
  return h.a < .5 ? -1. : (h.r * 255. * 256. + h.g * 255.) / 65535. * ${DEEP.toFixed(1)} + ${FROM};
}`;
/** What stops no rain: people and animals (they move on), particles, lines, see-through effects, and the open ground (the page knows it). */
function passes(o: THREE.Object3D): boolean {
  const any = o as THREE.Mesh & { isSkinnedMesh?: boolean; isPoints?: boolean; isLine?: boolean; isSprite?: boolean };
  if (any.isSkinnedMesh || any.isPoints || any.isLine || any.isSprite || o.userData.noRainCover) return true;
  if (!any.isMesh) return false;
  const mat = (Array.isArray(any.material) ? any.material[0] : any.material) as THREE.Material | undefined, r = any.geometry?.boundingSphere?.radius ?? 0;
  return !mat || !mat.visible || mat.side === THREE.BackSide || (mat.transparent && !mat.depthWrite) || r * Math.max(Math.abs(o.scale.x), Math.abs(o.scale.y), Math.abs(o.scale.z)) > 120;
}
export class GivenOffBelow {
  readonly target = new THREE.WebGLRenderTarget(SIDE * PX, SIDE * PX, { minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, generateMipmaps: false });
  private scene = new THREE.Scene(); private camera = new THREE.OrthographicCamera(); private hidden: THREE.Object3D[] = []; private hooked: [THREE.Object3D, THREE.Object3D['onBeforeRender']][] = []; private colour = new THREE.Color();
  constructor() { this.scene.matrixWorldAutoUpdate = false; this.scene.overrideMaterial = material; this.camera.rotation.x = -Math.PI / 2; this.camera.matrixWorldAutoUpdate = false; }
  /** Draws tile `n`: what stands in `things` below (x, y, z), `half` m to each side. Their places are taken as they were last
   *  worked out. Between two pictures, never inside one: what follows the camera of a picture (a hook on a mesh, a level of
   *  detail, the counters) is then set by that picture's own camera again. The hooks themselves are not run for this one. */
  draw(renderer: THREE.WebGLRenderer, things: THREE.Object3D, n: number, x: number, y: number, z: number, half: number) {
    const c = this.camera, t = this.target, px = (n % SIDE) * PX, py = Math.floor(n / SIDE) * PX;
    c.left = c.bottom = -half; c.right = c.top = half; c.near = 0; c.far = DEEP; c.updateProjectionMatrix(); c.position.set(x, y, z); c.updateMatrixWorld(true);
    material.uniforms.uBox.value.set(x, z, half, y); t.viewport.set(px, py, PX, PX); t.scissor.set(px, py, PX, PX); t.scissorTest = true;
    things.traverseVisible((o) => { if (passes(o)) this.hidden.push(o); else if (Object.hasOwn(o, 'onBeforeRender')) this.hooked.push([o, o.onBeforeRender]); });
    for (const o of this.hidden) o.visible = false; for (const [o] of this.hooked) o.onBeforeRender = () => {};
    const was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel(), alpha = renderer.getClearAlpha(), { autoClear } = renderer, { autoUpdate, needsUpdate } = renderer.shadowMap, xr = renderer.xr.enabled; renderer.getClearColor(this.colour);
    this.scene.children = [things];   // looked at, not moved: it stays where it is in the page's own scene
    try {
      renderer.xr.enabled = false; renderer.shadowMap.autoUpdate = false; renderer.shadowMap.needsUpdate = false; renderer.autoClear = false; renderer.setRenderTarget(t); renderer.setClearColor(0, 0); renderer.clear(true, true, false); renderer.render(this.scene, c);
    } finally {
      this.scene.children = []; renderer.setRenderTarget(was, face, level); renderer.setClearColor(this.colour, alpha); renderer.autoClear = autoClear; renderer.shadowMap.autoUpdate = autoUpdate; renderer.shadowMap.needsUpdate = needsUpdate; renderer.xr.enabled = xr;
      for (const o of this.hidden) o.visible = true; for (const [o, hook] of this.hooked) o.onBeforeRender = hook; this.hidden.length = this.hooked.length = 0;
    }
  }
  dispose() { this.target.dispose(); }
}
