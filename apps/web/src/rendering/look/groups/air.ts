// #9944: light in the air. Sunbeams and the glow around lamps are one screen pass (../air-light.ts), dust is one draw of
// points (../air-dust.ts), and distance is a few sums in each material's own fog: only there does glass near the eye keep
// its contrast while the hill behind it loses some. The page's weather (fog, mist, dust storms, fog banks) stays as it is;
// this is the clear air it leaves out.
import * as THREE from 'three';
import { airLight, ACROSS_FRAG, BLUR_FRAG, MARCH_FRAG, readAirLight, volumeUniforms } from '../air-light.ts';
import { AirDust } from '../air-dust.ts';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPass, registerLookPatch } from '../registry.ts';
import { passMaterial } from '../scene-passes.ts';
import type { ShellMask } from '../shell-mask.ts';
import { volumeShell } from './volume.ts';

export const air = {
  /** The dust's own colour: what it does to the light it sends on. */
  tint: '#ffffff',
  /** Sunbeams: the share of the sun's light that 100 m of lit air send to an eye looking into the sun; 0: none. */
  beams: 0,
  /** What is left of it with a high sun, 0 to 1 (`sunHigh`): with the sun in every pane of a roof at once the lit air is no
   *  beam any more but a veil over all that is dark. */
  beamsHigh: 1,
  /** What is left of that looking across the sun, 0 to 1. With the sun behind there is none. */
  aside: 0.15,
  /** How fast it falls from the one to the other: 0 evenly, towards 1 only close to the sun. */
  forward: 0.6,
  /** A beam is light between shade: this much of it is left in open light, with no shade within `shelter` metres. */
  open: 0.15,
  shelter: 8,
  /** What is left of it before bare sky and the far land: there a beam has nothing dark behind it and reads as a stain, 0 to 1. */
  sky: 1,
  /** The same for an eye inside the shell the volume names: there the sky is behind a pane, dark round it, and the beam comes in
   *  through that pane. */
  skyInside: 1,
  /** How clearly shade cuts into it: 1 as it is, more: a ray with a little shade in it is a good deal darker. */
  crisp: 5,
  /** The same looking across the sun, where the air should show as beams and not as a veil. */
  shaft: 8,
  /** Beams seen from the side, more than 63 degrees from the sun: there they lie side by side before a wall, where against the sun
   *  they add up to one glow. So many times `beams` in place of `aside`; 0: no such light, and nothing below counts. It stays
   *  off the ground, where it would be mist: none up to 2 metres above the foot of `subjects.box`, all from 4.5.
   *  Such beams need the dust of a closed hall: where the volume names a shell, only an eye inside it sees them, less over the
   *  last metres to a wall or door. From inside they also show beyond a door. */
  side: 0,
  /** Only where the shell has thick panes (`glass.thickness`, panes that carry their own): such a shell lets the sun in by wide
   *  openings, and each makes a beam. Through one of many small holes, with a mere film for glass, thin beams add up to mist. */
  sidePanes: false,
  /** The sun's height in degrees up to which there is none of it; whole from half as high again. */
  sideFrom: 0,
  /** In place of `clear` and `through`: beams also stand close by. */
  sideClear: 4,
  sideThrough: 50,
  /** In place of `shaft`: less, and more of the beams is left, with a softer edge. */
  sideShaft: 4,
  /** In place of `tint`: a beam should have the colour of the patch it leaves on a wall; '': as `tint`. */
  sideTint: '',
  /** The most it sends to the eye, as a share of the sun's light on white ground; it comes near that softly. 0: no such end. */
  sideMost: 0,
  /** How unevenly dust hangs in it, 0 to 1, in slow swells about that many metres wide; 0: evenly. */
  swell: 0,
  swellSize: 14,

  /** Metres before the eye that stay clear there: what is near keeps its darks. */
  clear: 15,
  /** Metres into the air by which a third of it is left: with all of a long view added up, beams melt into a veil. */
  through: 50,
  /** Metres above the ground at which a third of the dust in the air is left. */
  height: 60,
  /** Glow in the air around the light volume's lamps: the share of their light that 100 m of air send on; 0: none. */
  glow: 0,
  /** Air lit less than this (1/m², as the volume counts) does not glow, so it stays dark between lamps. */
  glowFrom: 0.04,
  /** Specks of dust around the eye, within `subjects.box` where the record has one; 0: none. */
  specks: 0,
  /** How bright they are in the sun and in lamp light. */
  speckSun: 4,
  speckLamp: 24,
  /** Distance: metres (after `hazeFrom`) at which things on the ground have taken two thirds of the sky's colour; 0: none. */
  haze: 0,
  hazeFrom: 60,
  /** That air is thickest at the ground: metres up at which a third of it is left, so a hill loses its foot first. */
  hazeHeight: 200,
  /** The most of the sky's colour that anything takes, however far: a range on the horizon keeps some of its own. */
  hazeMost: 0.28,
  /** What the pass costs: samples along a ray, and rows of its map (never more than half the picture's). */
  steps: 12,
  rows: 432,
};

let still: MediaQueryList | null = null;
/** Seconds the dust has been moving; one fixed instant on a `?shot` page and for people who ask for less motion. */
export const dustTime = (seconds: number, shot: boolean, less: boolean) => shot || less ? 100 : seconds % 3600;

/** How high the sun is: 0 up to 20 degrees, 1 from 50. */
export const sunHigh = ({ position: p, target: { position: t } }: Pick<THREE.DirectionalLight, 'position' | 'target'>) => THREE.MathUtils.smoothstep((p.y - t.y) / Math.max(p.distanceTo(t), 1e-6), 0.34, 0.77);

const eyeAt = new THREE.Vector3();
/** How far inside a shell this place is, 0 to 1, without a step at the wall: the share of the places a few metres round it. */
export function insideShell(shell: Pick<ShellMask, 'at'> | null, { x, y, z }: THREE.Vector3): number {
  let inside = 0; if (!shell) return 0;
  for (let k = -3; k <= 3; k++) for (let j = 0; j <= 1; j++) for (let i = -3; i <= 3; i++) inside += shell.at(x + i, y + j, z + k);
  return THREE.MathUtils.smoothstep(inside / 98, 0.1, 0.9);
}

registerLookPass({
  id: 'air', order: 100, gives: 'light',
  wants: ({ air: k }) => k.beams > 0 || k.glow > 0,
  start: ({ uniforms }) => {
    still ??= globalThis.matchMedia?.('(prefers-reduced-motion: reduce)') ?? null;
    const none = { uVolume: { value: null }, uVolumeMin: { value: new THREE.Vector3() }, uVolumeSize: { value: new THREE.Vector3(1, 1, 1) }, uVolumeLight: { value: new THREE.Color(0, 0, 0) } };
    const lamps = volumeUniforms(), strength = { uAirBeams: { value: 0 }, uAirGlow: { value: 0 } };
    march = passMaterial(MARCH_FRAG, { ...uniforms, ...airLight, ...none, ...lamps, uAirClose: { value: 0 }, ...strength, uAirThrough: { value: 50 }, uAirShelter: { value: 0 }, uAirClear: { value: 0 }, uAirSwell: { value: new THREE.Vector3(0, 14, 0) }, uAirNear: { value: new THREE.Vector2(4, 50) } });
    across = passMaterial(ACROSS_FRAG, { ...uniforms, tAir: { value: null }, uAirSize: { value: new THREE.Vector2() } });
    blur = passMaterial(BLUR_FRAG, { ...uniforms, ...airLight, ...strength, uVolumeLight: lamps?.uVolumeLight ?? none.uVolumeLight, tAir: { value: null }, uAirSize: { value: new THREE.Vector2() }, uAirOpen: { value: 0 }, uAirCrisp: { value: 1 }, uAirShaft: { value: 1 }, uAirBare: { value: 1 }, uAirTint: { value: new THREE.Color() }, uAirSideTint: { value: new THREE.Color() } });
    return () => { march?.dispose(); across?.dispose(); blur?.dispose(); march = across = blur = null; };
  },
  draw: ({ record: { air: k, subjects: { box }, volume: { shell } }, light, camera, height, seconds, shot, map, fill }) => {
    if (!march || !across || !blur) return null;
    const lamps = march.uniforms.uVolumeLight.value as THREE.Color, inside = insideShell(volumeShell.now, camera.getWorldPosition(eyeAt)), sun = readAirLight(light, k, box, shell.length ? inside : 1) && k.beams > 0, glow = k.glow > 0 && lamps.r > 0 && !!march.uniforms.uVolume.value;
    if (!sun && !glow) return null;
    if (march.defines.STEPS !== k.steps) { march.defines.STEPS = k.steps; march.needsUpdate = true; }
    march.uniforms.uAirBeams.value = sun ? k.beams * (1 + (k.beamsHigh - 1) * sunHigh(light.sun)) / 100 : 0; march.uniforms.uAirGlow.value = glow ? k.glow / 100 : 0; march.uniforms.uAirClose.value = k.glowFrom; march.uniforms.uAirShelter.value = k.shelter; march.uniforms.uAirThrough.value = k.through; march.uniforms.uAirClear.value = k.clear; (march.uniforms.uAirNear.value as THREE.Vector2).set(k.sideClear, k.sideThrough); blur.uniforms.uAirShaft.value = k.shaft; (blur.uniforms.uAirTint.value as THREE.Color).set(k.tint); (blur.uniforms.uAirSideTint.value as THREE.Color).set(k.sideTint || k.tint); blur.uniforms.uAirOpen.value = k.open; blur.uniforms.uAirCrisp.value = k.crisp; blur.uniforms.uAirBare.value = THREE.MathUtils.lerp(k.sky, k.skyInside, inside);
    (march.uniforms.uAirSwell.value as THREE.Vector3).set(k.swell, Math.max(k.swellSize, 0.1), 0.2 * dustTime(seconds, shot, still?.matches ?? false));
    const scale = Math.min(0.5, k.rows / height), rough = map('air-rough', scale), half = map('air-half', scale), to = map('air', scale);
    fill(march, rough);
    across.uniforms.tAir.value = rough.texture; blur.uniforms.tAir.value = half.texture;
    for (const m of [across, blur]) (m.uniforms.uAirSize.value as THREE.Vector2).set(rough.width, rough.height);
    fill(across, half);
    fill(blur, to);
    return to.texture;
  },
});
let march: THREE.ShaderMaterial | null = null, across: THREE.ShaderMaterial | null = null, blur: THREE.ShaderMaterial | null = null;

let dust: AirDust | null = null;
registerLookFrame({
  id: 'air-dust', order: 100, // after the volume
  start: ({ scene }) => { const mine = dust = new AirDust(scene); still ??= globalThis.matchMedia?.('(prefers-reduced-motion: reduce)') ?? null; return () => { mine.dispose(); if (dust === mine) dust = null; }; },
  frame: ({ record: { air: k, subjects: { box }, volume: { shell } }, tier, light, renderer, camera, seconds, shot }) => {
    if (!dust) return;
    dust.resize(tier === 'full' ? k.specks : 0);
    if (!k.specks || tier !== 'full') return;
    const u = dust.own, lamps = volumeUniforms();
    dust.show(readAirLight(light, k, box, shell.length ? insideShell(volumeShell.now, camera.getWorldPosition(eyeAt)) : 1) || (!!lamps?.uVolume.value && lamps.uVolumeLight.value.r > 0));
    u.uDustTime.value = dustTime(seconds, shot, still?.matches ?? false);
    u.uDustScale.value = renderer.domElement.height / (2 * Math.tan(camera.fov * Math.PI / 360));
    u.uDustLight.value.set(k.speckSun, k.speckLamp); u.uDustTint.value.set(k.tint); u.uAirClose.value = k.glowFrom;
  },
});

// Distance. The sky behind a thing gives the colour: the same sums as in the sky's own shader (atmosphere/sky.ts), without
// its clouds, sun and stars, and mixed in where the page mixes its fog, so that at the end of the ground the two are one.
const haze = {
  uAirZenith: { value: new THREE.Color() }, uAirHorizon: { value: new THREE.Color() }, uAirDusk: { value: new THREE.Vector4() },
  uAirSunFlat: { value: new THREE.Vector2(1, 0) },
  /** x: 1 over the distance, 0 while there is no sky to take the colour from; y: where it starts; z: 1 over its height. */
  uAirHaze: { value: new THREE.Vector4() },
};
const HAZE_GLSL = /* glsl */`
uniform vec3 uAirZenith, uAirHorizon; uniform vec4 uAirHaze, uAirDusk; uniform vec2 uAirSunFlat;
// how much of a thing's own colour comes through that much air, for an eye and a thing at these heights
float airComesThrough( float away, float eyeY, float up ) {
	float rise = clamp( up * uAirHaze.z, - 20.0, 20.0 );
	float deep = max( away - uAirHaze.y, 0.0 ) * uAirHaze.x * exp( - max( eyeY, 0.0 ) * uAirHaze.z ) * ( abs( rise ) < 1e-3 ? 1.0 : ( 1.0 - exp( - rise ) ) / rise );
	return 1.0 - uAirHaze.w * ( 1.0 - exp( - deep / uAirHaze.w ) ); // goes over smoothly into the most it may take
}
vec3 airSkyBehind( vec3 dir ) {
	float side = max( dot( normalize( dir.xz + 1e-5 ), uAirSunFlat ), 0.0 );
	return mix( uAirHorizon, uAirZenith, pow( max( dir.y, 0.0 ), 0.55 ) ) + uAirDusk.rgb * ( uAirDusk.w * exp( - max( dir.y + 0.02, 0.0 ) * 6.0 ) * ( 0.2 + 0.8 * side * side ) );
}
`;
const FOG = '#include <fog_fragment>';
registerLookPatch({
  id: 'air-distance', order: 960, uniforms: haze, // after 'sky-share', which reads the colour before this
  applies: (m, _object, { air: k }) => {
    const own = m as THREE.ShaderMaterial & { fog?: boolean };
    return k.haze > 0 && own.fog === true && m.blending === THREE.NormalBlending && (!own.isShaderMaterial || own.fragmentShader.includes(FOG));
  },
  patch: (shader) => {
    if (!THREE.ShaderChunk.fog_pars_fragment.includes('varying vec3 vEdenAtmosW;')) return false;
    if (!insertShaderText(shader, 'fragmentShader', FOG, /* glsl */`float airLeft = 1.0;
#ifdef USE_FOG
if ( uAirHaze.x > 0.0 && ! isOrthographic ) {
	vec3 airTo = vEdenAtmosW - cameraPosition; float airAway = length( airTo );
	if ( airAway > uAirHaze.y ) { // what is nearer has nothing to work out
		airLeft = airComesThrough( airAway, cameraPosition.y, airTo.y );
		gl_FragColor.rgb = mix( linearToOutputTexel( vec4( airSkyBehind( airTo / airAway ), 1.0 ) ).rgb, gl_FragColor.rgb, airLeft );
	}
}
#endif`, 'before')) return false;
    shader.fragmentShader = HAZE_GLSL + shader.fragmentShader.replace('gl_FragColor.a = 1.0 - lookPart;', 'gl_FragColor.a = 1.0 - lookPart * airLeft;');
  },
});
// Land beyond the view's reach (gen-mesh/scenery.mesh.ts) is drawn by a shader of its own, close behind everything else but
// with its real distance in `vD`: it takes the same air, or the ground would end in a line where it begins.
const FAR_FOG = 'float fd = fogDensity * min(vD, uNearCap);', FAR_AT = 'gl_Position = p;';
registerLookPatch({
  id: 'air-distance-far', order: 960, uniforms: haze,
  applies: (m, _object, { air: k }) => k.haze > 0 && (m as THREE.ShaderMaterial).isShaderMaterial === true && (m as THREE.ShaderMaterial).fragmentShader.includes(FAR_FOG),
  patch: (shader) => {
    if (!insertShaderText(shader, 'vertexShader', FAR_AT, 'vAirTo = wp - cameraPosition;') || !insertShaderText(shader, 'fragmentShader', FAR_FOG, /* glsl */`if ( uAirHaze.x > 0.0 ) {
	vec3 airDir = normalize( vAirTo );
	gl_FragColor.rgb = mix( linearToOutputTexel( vec4( airSkyBehind( airDir ), 1.0 ) ).rgb, gl_FragColor.rgb, airComesThrough( vD, cameraPosition.y, max( airDir.y, 0.0 ) * vD ) );
}`, 'before')) return false;
    shader.vertexShader = `varying vec3 vAirTo;\n${shader.vertexShader}`; shader.fragmentShader = `varying vec3 vAirTo;\n${HAZE_GLSL}${shader.fragmentShader}`;
  },
});
type Sky = { uZenith: { value: THREE.Color }; uHorizon: { value: THREE.Color }; uDusk: { value: THREE.Vector4 }; uSun: { value: THREE.Vector4 } };
registerLookFrame({
  id: 'air-distance', start: () => () => { haze.uAirHaze.value.setScalar(0); },
  frame: ({ record: { air: k }, scene }) => {
    const sky = k.haze > 0 ? (scene.userData.skyNow as (() => Sky | null) | undefined)?.() : null;
    haze.uAirHaze.value.set(sky ? 1 / k.haze : 0, k.hazeFrom, 1 / k.hazeHeight, k.hazeMost);
    if (!sky) return;
    haze.uAirZenith.value.copy(sky.uZenith.value); haze.uAirHorizon.value.copy(sky.uHorizon.value); haze.uAirDusk.value.copy(sky.uDusk.value);
    const { x, z } = sky.uSun.value, flat = Math.hypot(x, z);
    if (flat > 1e-4) haze.uAirSunFlat.value.set(x / flat, z / flat);
  },
});
