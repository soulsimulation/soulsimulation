/** Dust that drifts in the light (#9944): soft specks in a cube of air that goes along with the eye. A speck is as bright
 *  as the beam or the lamp's glow it is in, read once per speck; in shade and in the dark there is none. One draw of points. */
import * as THREE from 'three';
import { airLight, AIR_LIGHT_GLSL, VOLUME_GLSL, volumeUniforms } from './air-light.ts';

/** Metres: the side of the cube. A speck that leaves it on one side comes back on the other, where it is faded out. */
const CUBE = 26;
const VERT = /* glsl */`
${AIR_LIGHT_GLSL}
${VOLUME_GLSL}
attribute float aSpeck; // 0..1: its size, its pace
uniform float uDustTime, uDustScale; uniform vec2 uDustLight; uniform vec3 uDustTint, uDustMin, uDustMax;
varying vec3 vLight;
void main() {
	float t = uDustTime * ( 0.6 + 0.8 * aSpeck ), turn = aSpeck * 40.0;
	vec3 home = position + vec3( 0.05 * t + 0.3 * sin( t * 0.11 + turn ), 0.25 * sin( t * 0.07 + turn * 1.7 ) - 0.008 * t, 0.03 * t + 0.3 * cos( t * 0.09 + turn ) );
	vec3 at = cameraPosition + mod( home - cameraPosition, ${CUBE.toFixed(1)} ) - ${(CUBE / 2).toFixed(1)}, off = at - cameraPosition;
	float away = length( off );
	vec3 light = vec3( 0.0 );
	if ( all( greaterThan( at, uDustMin ) ) && all( lessThan( at, uDustMax ) ) && away < ${(CUBE / 2).toFixed(1)} ) {
		float known; if ( uAirSun.r > 0.0 ) light += uAirSun * ( uDustLight.x * airSunAt( at, known ) * known * ( 0.25 + 0.75 * airTowardsSun( off / away ) ) );
		if ( uVolumeLight.r > 0.0 ) light += uVolumeLight * ( uDustLight.y * airLampsAt( ( at - uVolumeMin ) / uVolumeSize ) );
	}
	float px = ( 0.012 + 0.024 * aSpeck * aSpeck ) * uDustScale / max( away, 0.01 ); // across, in pixels
	// one smaller than two pixels is drawn that large and that much fainter: it never blinks on its way over the grid
	vLight = light * uDustTint * min( 1.0, px * px / 4.0 ) * smoothstep( 0.6, 2.0, away ) * smoothstep( ${(CUBE / 2).toFixed(1)}, ${(CUBE * 0.3).toFixed(1)}, away );
	gl_Position = vLight.r > 0.004 ? projectionMatrix * viewMatrix * vec4( at, 1.0 ) : vec4( 0.0, 0.0, 2.0, 1.0 );
	gl_PointSize = clamp( px, 2.0, 9.0 ) + 1.0;
}`;
const FRAG = /* glsl */`
varying vec3 vLight;
void main() {
	float left = 1.0 - min( 1.0, 2.0 * length( gl_PointCoord - 0.5 ) );
	gl_FragColor = vec4( min( vLight, vec3( 0.8 ) ) * left * left * ( 3.0 - 2.0 * left ), 1.0 );
}`;

export class AirDust {
  private points: THREE.Points | null = null;
  readonly own = { uDustTime: { value: 0 }, uDustScale: { value: 1000 }, uDustLight: { value: new THREE.Vector2() }, uDustTint: { value: new THREE.Color() }, uDustMin: { value: new THREE.Vector3() }, uDustMax: { value: new THREE.Vector3() }, uAirClose: { value: 0.05 } };
  private readonly scene: THREE.Scene;
  private count = 0;
  constructor(scene: THREE.Scene) { this.scene = scene; }
  /** That many specks, always in the same places. */
  resize(count: number) {
    if (count === this.count) return;
    this.dispose(); this.count = count;
    if (!count) return;
    // steps of an irrational size on each axis fill the cube evenly, without a lattice and without chance
    const at = new Float32Array(count * 3), speck = new Float32Array(count), step = (i: number, by: number) => (i * by) % 1;
    for (let i = 0; i < count; i++) { at.set([step(i + 1, 0.8191725134) * CUBE, step(i + 1, 0.6710436067) * CUBE, step(i + 1, 0.5497004779) * CUBE], i * 3); speck[i] = step(i + 1, 0.6180339887); }
    const geometry = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(at, 3)).setAttribute('aSpeck', new THREE.BufferAttribute(speck, 1));
    const points = this.points = new THREE.Points(geometry, new THREE.ShaderMaterial({
      name: 'drifting dust', vertexShader: VERT, fragmentShader: FRAG, uniforms: { ...airLight, uVolume: { value: null }, uVolumeMin: { value: new THREE.Vector3() }, uVolumeSize: { value: new THREE.Vector3(1, 1, 1) }, uVolumeLight: { value: new THREE.Color(0, 0, 0) }, ...volumeUniforms(), ...this.own },
      transparent: true, depthWrite: false, toneMapped: false, fog: false,
      // it takes what is left to white: specks over one another never burn out
      blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcColorFactor,
    }));
    points.name = 'look: drifting dust'; points.frustumCulled = false; points.renderOrder = 1e6 + 2; points.userData.cameraTransparent = true; points.raycast = () => {};
    this.scene.add(points);
  }
  show(on: boolean) { if (this.points) this.points.visible = on; }
  dispose() { this.count = 0; if (!this.points) return; this.points.removeFromParent(); this.points.geometry.dispose(); (this.points.material as THREE.Material).dispose(); this.points = null; }
}
