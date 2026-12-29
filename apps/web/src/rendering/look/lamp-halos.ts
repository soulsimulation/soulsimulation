/** Soft halos around lamps that are bodies of glass (#9602): one instanced draw of two triangles per lamp, no texture.
 *
 *  Not the page's own lamp glow (../../atmosphere/halos.ts): that one puts its light over the lamp's head, and adds up without
 *  end. Here the body draws its own bright core, so a halo begins where that fades, and where halos crowd they level off:
 *  each takes only what is left to white, and a lamp among many gets a smaller share (`crowdShare`).
 *  Colours go to the screen as they are: no tone curve, no exposure, no fog. */
import * as THREE from 'three';

const VERT = /* glsl */`
attribute vec4 aLamp; // middle of the body in the world, its radius
attribute float aShare;
uniform vec2 uShape; // how far the halo reaches, where it starts: in radii from the middle
varying vec3 vRing; // place across the sprite in radii, and how far below the middle that is in the world
varying float vShare;
void main() {
	vec4 at = viewMatrix * vec4( aLamp.xyz, 1.0 );
	float away = length( at.xyz );
	vRing.xy = position.xy * 2.0 * uShape.x;
	vRing.z = - vRing.x * viewMatrix[ 1 ].x - vRing.y * viewMatrix[ 1 ].y;
	vShare = aShare;
	at.xy += vRing.xy * aLamp.w;
	// drawn as if just before the glass: the same picture, but what the body stands on does not cut it, and no part of the body
	// looks out through it as a darker disc (by the depth, not the way: away from the middle of the view the way is longer)
	at.xyz *= 1.0 - min( 0.9, 1.02 * aLamp.w / max( - at.z, 1e-3 ) );
	gl_Position = aLamp.w > 0.0 && away > aLamp.w * 1.1 ? projectionMatrix * at : vec4( 0.0, 0.0, 2.0, 1.0 );
}`;
/** The first part of its way, as a share, over which a halo comes in. */
export const COMES_IN = 0.15;
const FRAG = /* glsl */`
uniform vec3 uColour;
uniform vec2 uShape;
varying vec3 vRing;
varying float vShare;
void main() {
	float out01 = ( length( vRing.xy ) - uShape.y ) / ( uShape.x - uShape.y );
	if ( out01 <= 0.0 || out01 >= 1.0 ) discard;
	float left = 1.0 - out01;
	// gone below the body's foot, before the ground there would cut it in a line
	gl_FragColor = vec4( uColour * ( vShare * left * left * left * smoothstep( 0.0, ${COMES_IN}, out01 ) * ( 1.0 - smoothstep( 0.7, 1.5, vRing.z ) ) ), 1.0 );
}`;

/** What a lamp's halo keeps of its strength with `near` others (each counted by how close it is, 0 to 1) around it. */
export const crowdShare = (near: number, crowd: number) => crowd > 0 ? 1 / (1 + near / crowd) : 1;

/** For each lamp (x, y, z, radius in `at`), how many others are within `reach` metres, each counted by how close it is. */
export function neighbours(at: ArrayLike<number>, count: number, reach: number): Float32Array {
  const near = new Float32Array(count), cells = new Map<string, number[]>(), cell = (m: number) => Math.floor(m / reach);
  for (let i = 0; i < count; i++) { const k = `${cell(at[i * 4])},${cell(at[i * 4 + 1])},${cell(at[i * 4 + 2])}`, c = cells.get(k); if (c) c.push(i); else cells.set(k, [i]); }
  for (let i = 0; i < count; i++) {
    const x = at[i * 4], y = at[i * 4 + 1], z = at[i * 4 + 2], cx = cell(x), cy = cell(y), cz = cell(z);
    for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) for (let c = -1; c <= 1; c++) for (const j of cells.get(`${cx + a},${cy + b},${cz + c}`) ?? []) {
      if (j !== i && at[j * 4 + 3] > 0) near[i] += Math.max(0, 1 - Math.hypot(at[j * 4] - x, at[j * 4 + 1] - y, at[j * 4 + 2] - z) / reach);
    }
  }
  return near;
}

export class LampHalos {
  mesh: THREE.Mesh | null = null;
  /** x, y, z, radius per lamp: write here, then `moved`. */
  at = new Float32Array(0);
  share = new Float32Array(0);
  readonly uniforms = { uShape: { value: new THREE.Vector2(2, 1) }, uColour: { value: new THREE.Color(0, 0, 0) } };
  private readonly scene: THREE.Scene;
  private readonly material = new THREE.ShaderMaterial({
    name: 'lamp halos', vertexShader: VERT, fragmentShader: FRAG, uniforms: this.uniforms, transparent: true, depthWrite: false, toneMapped: false, fog: false,
    // what is there keeps its place, the halo takes what is left to white: any number of them never burns out
    blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcColorFactor,
    blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor, // what a pixel says of its brightness (groups/bloom.ts) stays
  });
  constructor(scene: THREE.Scene) { this.scene = scene; }
  /** Room for `count` lamps, and that many drawn. */
  resize(count: number) {
    if (this.at.length < count * 4) {
      this.drop();
      const room = Math.ceil(count * 1.25), plane = new THREE.PlaneGeometry(1, 1), geometry = new THREE.InstancedBufferGeometry();
      this.at = new Float32Array(room * 4); this.share = new Float32Array(room);
      geometry.index = plane.index; geometry.setAttribute('position', plane.attributes.position);
      geometry.setAttribute('aLamp', new THREE.InstancedBufferAttribute(this.at, 4).setUsage(THREE.DynamicDrawUsage));
      geometry.setAttribute('aShare', new THREE.InstancedBufferAttribute(this.share, 1).setUsage(THREE.DynamicDrawUsage));
      const mesh = this.mesh = new THREE.Mesh(geometry, this.material);
      mesh.name = 'look: lamp halos'; mesh.frustumCulled = false; mesh.renderOrder = 1e6 + 1; mesh.userData.cameraTransparent = true; mesh.raycast = () => {};
      this.scene.add(mesh);
    }
    if (this.mesh) (this.mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = count;
  }
  moved() { if (this.mesh) for (const name of ['aLamp', 'aShare']) this.mesh.geometry.attributes[name].needsUpdate = true; }
  private drop() { this.mesh?.removeFromParent(); this.mesh?.geometry.dispose(); this.mesh = null; }
  dispose() { this.drop(); this.at = this.share = new Float32Array(0); this.material.dispose(); }
}
