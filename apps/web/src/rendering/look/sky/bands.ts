// The bands of thin ice and the veils of dust (high.ts) stand still in a sky that only turns, so they are drawn once, seen from
// inside, into two small pictures: all the way round, and up as high as a direction's own y. The sky then reads each of them once,
// where it would ask the noise up to a dozen times for every point of every frame. A strip at a time, so no frame has it all to do.
import * as THREE from 'three';
import { aside } from '../ground/detail.ts';
import { BANDS_DRAW, BANDS_TOP, highUniforms, VEILS_TOP } from './high.ts';

const FULL = 'out vec2 at; void main() { at = position.xy * 0.5 + 0.5; gl_Position = vec4( position.xy, 0.0, 1.0 ); }';
/** Texels round and up. Up they are finer than a screen's points at the horizon, where the finest threads are, and coarser higher up. */
export const BANDS_SIZE = [2048, 2048] as const, VEILS_SIZE = [1024, 256] as const;
/** Strips the bands are cut into, one a frame. */
export const STRIPS = 16;
const picture = ([wide, high]: readonly [number, number], format: THREE.PixelFormat) => new THREE.WebGLRenderTarget(wide, high, { format, type: THREE.UnsignedByteType, depthBuffer: false, generateMipmaps: false, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.ClampToEdgeWrapping });
export class SkyBands {
  private readonly bands = picture(BANDS_SIZE, THREE.RedFormat); private readonly veils = picture(VEILS_SIZE, THREE.RGFormat);
  private readonly material = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: FULL, uniforms: { uNoise: { value: null as THREE.Texture | null }, uWhat: { value: 0 } }, depthTest: false, depthWrite: false, toneMapped: false, fragmentShader: `
in vec2 at; layout( location = 0 ) out highp vec4 drawn; uniform sampler2D uNoise; uniform float uWhat;
${BANDS_DRAW}
void main() {
  if ( uWhat > 0.5 ) { drawn = vec4( bandVeils( at.y * ${VEILS_TOP.toFixed(2)}, at.x ), 0.0, 1.0 ); return; }
  float y = at.y * ${BANDS_TOP.toFixed(2)}, r = sqrt( 1.0 - y * y ), a = at.x * 6.2831853; drawn = vec4( 1.0 - bandsClear( vec3( cos( a ) * r, y, sin( a ) * r ) ), 0.0, 0.0, 1.0 );
}` });
  private readonly quad = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([-1, 3, 0, -1, -1, 0, 3, -1, 0], 3)), this.material);
  private readonly stage = new THREE.Scene(); private readonly eye = new THREE.Camera(); private done = 0;
  constructor() { this.quad.frustumCulled = false; this.stage.add(this.quad); }
  /** All of it is there. */
  get ready() { return this.done > STRIPS; }
  /** Draws the next strip, or all that is left while nobody looks. */
  step(renderer: THREE.WebGLRenderer, noise: THREE.Texture | null, all = false) {
    if (!noise) return; this.material.uniforms.uNoise.value = noise;
    while (!this.ready) {
      const k = this.done++, target = k < STRIPS ? this.bands : this.veils, high = target.height / (k < STRIPS ? STRIPS : 1);
      this.material.uniforms.uWhat.value = k < STRIPS ? 0 : 1; target.scissorTest = true; target.scissor.set(0, k < STRIPS ? k * high : 0, target.width, high);
      aside(renderer, () => { renderer.setRenderTarget(target); renderer.render(this.stage, this.eye); });
      if (this.ready) { highUniforms.uAirBands.value = this.bands.texture; highUniforms.uAirVeils.value = this.veils.texture; } else if (!all) return;
    }
  }
  dispose() { if (highUniforms.uAirBands.value === this.bands.texture) highUniforms.uAirBands.value = highUniforms.uAirVeils.value = null; this.done = 0; this.bands.dispose(); this.veils.dispose(); this.material.dispose(); this.quad.geometry.dispose(); }
}
