// #9945: light from surfaces the sun and the lamps fall on. The ground around the viewer is lit in a small map of its own
// (../ground-light.ts), and every lit material reads once what comes up from it. `full` only.
import * as THREE from 'three';
import { FLOOR_LIGHT_GLSL, FLOOR_VERTEX_GLSL, FLOOR_VERTEX_MAIN, floorLight, GROUND_LIGHT_GLSL, GroundLight, groundLight, ROOFS_GLSL, SHELL_READ, WALLS_READ } from '../ground-light.ts';
import { arrivalGate } from '../../../gen-mesh/lazy-assets.ts';
import { insertShaderText } from '../material-hooks.ts';
import { lookPatches, registerLookFrame, registerLookPatch, type LookPatch } from '../registry.ts';
import { divided } from './light.ts';
import { lookMatches } from './subjects.ts';
import { volumeLamps, volumeShell } from './volume.ts';

export const bounce = {
  /** Strength of the light from below; 1 is physical, 0: no map, no lookup. */
  strength: 0,
  /** The lamps' share of it: less than 1 where many lamps close to the ground light it more evenly than they would. */
  lamps: 1,
  /** The lamps' light in a closed hall further from them than the light volume shows them (`volume.reach`), and what the walls
   *  send back of it: 1 is physical, but for all that stands in its way; 0: high up they light nothing. */
  lampsFar: 0,
  /** Metres over the floor at which crowns and things on the way have left half of that, and a third at twice the height. */
  lampsHigh: 1e6,
  /** What it takes from the floor much of it comes back from: the lamps' colour times this. */
  lampsTint: '#ffffff',
  /** What the walls of a closed hall (`volume.shell`) send back, 1 is physical; 0: the hall is lit as the open is. */
  walls: 1,
  /** How much of the panes' tint that light keeps: 1 is physical; less, as an eye used to the room sees it. */
  wallsTint: 1,
  /** What that light is by day on the walls' own upright and slanting sides, as bright as it was: so much of it in this colour, 0 to 1 (not
   *  black, which has no brightness to give). Only under thick panes (`glass.thickness`), where such a side has a light of its own at all. It has been thrown back by clay and by the floor and has their colour, and the clay it falls on has the same once more: green
   *  walls, where the artist's are the grey of bone. An eye in the room takes it for nearly white; a picture has to do that for it. */
  wallsTone: '#ffffff', wallsToned: 0,
  /** That light by day, times this were all light on the floor the sun's; less by as much of it as is the sky's, so with a low sun it
   *  goes and shade stays shade. A stand-in, set by hand: patches of sun on ribs and sills light what is near them more than a mean
   *  over the hall says, and how much that is has not been measured. 1 is physical. */
  wallsDay: 1,
  /** How much of the hall's light its floor gets by day in place of the open sky's, less with a low sun, none at night; 0: the floor is lit as the open is. */
  floor: 1,
  /** `wallsDay` for the floor; not set: the same, and floor and things are lit alike. */
  floorDay: undefined as number | undefined,
  /** How much of that light's colour the floor shows, at the same brightness: 1 as it falls, 0 the colour of the open sky's. */
  floorColour: 1,
  /** Metres of ground in the map, along a side. The light from it fades out a third of that away from the viewer; there
   *  the sky's light keeps its one colour of ground (#9591). */
  across: 128,
  /** Metres over the ground up to which things count as ground: beds, low plants, tables, but no canopy. */
  cut: 2.4,
  /** Metres over that in which a wide, closed surface is the roof of a room. */
  roof: 6,
  /** Whether a room under such a roof has a light of its own by day, 0 (nothing is looked up) to 1. Nothing else tells an upper
   *  side indoors from one in the open: with a clear sun outside, rooms go dark and blue (#10238). Needs `strength`. A closed hall
   *  (`volume.shell`) is no such room, and where one is named there are none until it is worked out or known to be missing. */
  roofs: 0,
  /** That light: this much of the page's own plain light, whatever the record makes of the sky outside. */
  rooms: 0.9,
  /** What is left of the mirrored sky in there. */
  roomMirrors: 0.4,
  /** How far the light in a room is without a colour of its own, 0 to 1, by day: it has gone round walls and floor. The page's
   *  light from below is brown, everywhere, and a dark ceiling in it loses its last blue (#10238). Over 0 the light from the ground
   *  comes in that same colour, as strong as ever: what lies below a ceiling is the floor and not the lawn under the house. */
  roomGrey: 0,
  /** Metres up to which the light is worked out; higher up it is as there. */
  high: 60,
};

type Lit = THREE.Material & { isMeshStandardMaterial?: boolean; isMeshLambertMaterial?: boolean; isMeshPhongMaterial?: boolean; isMeshToonMaterial?: boolean };
// In a glTF roughness and metalness are one picture, and three binds it once for each. Read as one it leaves a texture free:
// a material may have 16, and the grid is one more.
const METAL = '#include <metalnessmap_fragment>';
registerLookPatch({
  id: 'one-rough-map', order: -10,
  applies: (m: Lit & { roughnessMap?: THREE.Texture | null; metalnessMap?: THREE.Texture | null }, _object, { bounce: k }, tier) => tier === 'full' && k.strength > 0 && !!m.roughnessMap && m.roughnessMap === m.metalnessMap,
  patch: (shader) => insertShaderText(shader, 'fragmentShader', METAL, '#define metalnessMap roughnessMap', 'before') && insertShaderText(shader, 'fragmentShader', METAL, '#undef metalnessMap'),
});
/** The ground's own patch knows what it is drawn on (./ground.ts). */
const wearsGround: LookPatch['applies'] = (...of) => !!lookPatches().find((p) => p.id === 'ground')?.applies(...of);
registerLookPatch({
  id: 'bounce', order: 140, uniforms: groundLight,
  // the ground itself looks up, and its surface (#9942) has no sampler to spare: what the world calls ground, and whatever
  // the page lays on it that wears the ground's look, sand at the foot of a wall; else it would end in an edge there
  applies: (m: Lit, object, record, tier) => tier === 'full' && record.bounce.strength > 0 && !lookMatches(record.ground.of, m, object) && !wearsGround(m, object, record, tier) && !!(m.isMeshStandardMaterial || m.isMeshLambertMaterial || m.isMeshPhongMaterial || m.isMeshToonMaterial),
  // vEdenNightWorld is the world position the page's painted night map reads (WorldNightLights.installNightLighting)
  patch: (shader) => THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', GROUND_LIGHT_GLSL)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', /* glsl */`#if defined( RE_IndirectDiffuse )
if ( uGroundLightOn > 0.0 ) {
	vec3 groundN = transformNormalByInverseViewMatrix( normal, viewMatrix );
	#ifdef LOOK_ROOMS
	vec3 roomLight = irradiance; // the page's own, in a room without its colour (the patch below)
	#endif
	#if defined( USE_ENVMAP ) && defined( ENVMAP_TYPE_PMREM ) && ( defined( STANDARD ) || defined( LAMBERT ) || defined( PHONG ) )
	// the page has light from below already, in the sky's map and its hemisphere light: this puts the ground's own in its place
	iblIrradiance = max( vec3( 0.0 ), iblIrradiance + groundLightFor( vEdenNightWorld, groundN, true ) );
	#ifdef LOOK_ROOMS
	if ( lookRoom > 0.0 ) iblIrradiance = mix( iblIrradiance, roomLight * dot( iblIrradiance, LOOK_LUMA ) / max( dot( roomLight, LOOK_LUMA ), 1e-4 ), lookRoom );
	#endif
	#else
	irradiance = max( vec3( 0.0 ), irradiance + groundLightFor( vEdenNightWorld, groundN, false ) );
	#ifdef LOOK_ROOMS
	if ( lookRoom > 0.0 ) irradiance = mix( irradiance, roomLight * dot( irradiance, LOOK_LUMA ) / max( dot( roomLight, LOOK_LUMA ), 1e-4 ), lookRoom );
	#endif
	#endif
}
#endif`, 'before'),
});

// A wall of the hall sees its other walls and few panes: it reads the light of a wall in place of the hall's, in the same one read.
registerLookPatch({
  id: 'hall-wall', order: 145, named: true,   // after the one above
  applies: (m, object, record, tier) => record.bounce.walls > 0 && record.volume.strength > 0 && record.volume.shell.length > 0 && !m.transparent && lookMatches(record.volume.shell, m, object) && lookPatches().find((p) => p.id === 'bounce')!.applies(m, object, record, tier),
  patch: (shader) => { const was = shader.fragmentShader; shader.fragmentShader = was.replace(WALLS_READ, SHELL_READ); return shader.fragmentShader !== was; },
});

// Before what comes up from below is put in: that is worked out for the place itself, and stays whole.
const roofs = { uGroundLightRoofs: { value: 0 }, uRoomLight: { value: new THREE.Vector3(1, 1, 0) } }, END = '#include <lights_fragment_end>';
registerLookPatch({
  id: 'roofs', order: 130, uniforms: roofs,
  applies: (m, object, record, tier) => record.bounce.roofs > 0 && lookPatches().find((p) => p.id === 'bounce')!.applies(m, object, record, tier),
  // the functions of both stand after `common`, this one's last, as it goes in first
  patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <common>', ROOFS_GLSL) && insertShaderText(shader, 'fragmentShader', END, /* glsl */`#if defined( RE_IndirectDiffuse )
if ( uGroundLightRoofs > 0.0 ) {
	vec3 roofN = transformNormalByInverseViewMatrix( normal, viewMatrix );
	float roofed = roofOver( vEdenNightWorld, roofN );
	lookRoom = uRoomLight.z > 0.0 ? min( 1.0, roofed / uGroundLightRoofs ) * smoothstep( 0.0, 0.25, uGroundLightRoofs ) : 0.0; // whole until dusk is nearly over
	irradiance *= mix( 1.0, uRoomLight.x, roofed ); // so far the page's hemisphere light and nothing else, by day
	irradiance = mix( irradiance, vec3( dot( irradiance, LOOK_LUMA ) ), lookRoom * uRoomLight.z );
	iblIrradiance *= 1.0 - roofed;
	#if defined( RE_IndirectSpecular )
	radiance *= mix( 1.0, uRoomLight.y, roofed );
	clearcoatRadiance *= mix( 1.0, uRoomLight.y, roofed );
	#endif
}
#endif`, 'before'),
});
// The ground of a closed hall: the hall's light from above in place of the open sky's, as for all that stands on it.
registerLookPatch({
  id: 'floor-light', order: 141, uniforms: floorLight,
  applies: (m: Lit, object, record, tier) => tier === 'full' && record.bounce.strength > 0 && record.bounce.walls > 0 && record.bounce.floor > 0 && record.volume.shell.length > 0 && wearsGround(m, object, record, tier),
  patch: (shader) => THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;')
    && insertShaderText(shader, 'vertexShader', '#include <common>', FLOOR_VERTEX_GLSL) && insertShaderText(shader, 'vertexShader', '#include <begin_vertex>', FLOOR_VERTEX_MAIN)
    && insertShaderText(shader, 'fragmentShader', '#include <common>', FLOOR_LIGHT_GLSL)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', /* glsl */`#if defined( RE_IndirectDiffuse )
if ( uGroundLightOn > 0.0 ) {
	// the shape's own side, not a grain's: shade a grain would glitter
	float floorUp = 0.5 + 0.5 * transformNormalByInverseViewMatrix( nonPerturbedNormal, viewMatrix ).y, floorHall = floorInHall( vEdenNightWorld ) * floorUp;
	vec3 floorSky = vec3( 0.0 ), floorSees = diffuseColor.rgb * vec3( 0.2126, 0.7152, 0.0722 );
	#if NUM_HEMI_LIGHTS > 0
	for ( int i = 0; i < NUM_HEMI_LIGHTS; i ++ ) floorSky += getHemisphereLightIrradiance( hemisphereLights[ i ], normal );
	#endif
	irradiance = max( vec3( 0.0 ), irradiance - floorSky * floorHall );
	#if defined( USE_ENVMAP ) && defined( ENVMAP_TYPE_PMREM )
	vec3 floorHas = floorFrom( floorSky + iblIrradiance, vFloorLight, floorSees, uFloorHue );
	iblIrradiance = mix( iblIrradiance, floorHas, floorHall );
	#else
	irradiance += floorFrom( floorSky, vFloorLight, floorSees, uFloorHue ) * floorHall;
	#endif
}
#endif`, 'before'),
});

let mine: GroundLight | null = null, rough = false;
registerLookFrame({
  id: 'floor-light', order: 45,   // after the ground's own pictures, one of which carries it, and before the mirrors that show the ground
  start: () => () => {},
  frame({ renderer, light, record: { bounce: tuning } }) { mine?.lightFloor({ renderer, light, tuning }); },
});
let weighed: readonly { weight: number }[] = [], weight = 0;
const weightOf = (all: readonly { weight: number }[]) => { if (all !== weighed) { weighed = all; weight = all.reduce((s, l) => s + l.weight, 0); } return weight; };
registerLookFrame({
  id: 'bounce', order: 20,   // after the sky's light and the lamps, before what mirrors them
  start: () => () => { mine?.dispose(); mine = null; volumeShell.wanted = false; },
  frame({ renderer, scene, camera, target, light, dt, seconds, shot, changed, tier, daylight, early, whole, roughly, groundHeight, record: { bounce: k, tone, volume: v, glass, subjects } }) {
    if (tier !== 'full' || !(k.strength > 0) || daylight === null) { mine?.dispose(); mine = null; volumeShell.wanted = false; return; }
    volumeShell.wanted = k.walls > 0;
    mine ??= new GroundLight();
    if (changed) mine.forget();
    if (!shot && (early || !mine.there(renderer) || !mine.tried(renderer, whole))) return; // #10212: the light comes up a little later, and holds nothing up
    mine.tone = tone; roofs.uGroundLightRoofs.value = k.roofs * daylight; roofs.uRoomLight.value.set(k.rooms / Math.max(0.02, divided.hemi * divided.skyShare), k.roomMirrors, k.roomGrey);
    const lamps = v.strength > 0 ? lookPatches().find((p) => p.id === 'volume')?.uniforms : null;
    const named = k.walls > 0 && v.strength > 0 && v.shell.length > 0 && subjects.box !== null;
    if (rough && !roughly) mine.renew(); rough = !!roughly;
    mine.frame({ whole, roughly, noHall: !named || (volumeShell.none && !arrivalGate.pending()), renderer, scene, eye: camera.position, target, light, dt, seconds, shot, tuning: k, glass, groundHeight, far: { weight: weightOf(volumeLamps.all), reach: v.reach }, lamps: (lamps ?? null) as Parameters<GroundLight['frame']>[0]['lamps'],
      shell: volumeShell.now && k.walls > 0 ? { mask: volumeShell.now, is: (mesh) => lookMatches(v.shell, Array.isArray(mesh.material) ? mesh.material[0] : mesh.material, mesh) } : null });
  },
});
