// #9945: light from surfaces the sun and the lamps fall on. The ground around the viewer is lit in a small map of its own
// (../ground-light.ts), and every lit material reads once what comes up from it. `full` only.
import * as THREE from 'three';
import { GROUND_LIGHT_GLSL, GroundLight, groundLight } from '../ground-light.ts';
import { insertShaderText } from '../material-hooks.ts';
import { lookPatches, registerLookFrame, registerLookPatch, type LookPatch } from '../registry.ts';
import { lookMatches } from './subjects.ts';
import { insidePicture } from './reflections.ts';
import { volumeShell } from './volume.ts';
import { arrivalOver } from '../../../arrival-marks.ts';

export const bounce = {
  /** Strength of the light from below; 1 is physical, 0: no map, no lookup. */
  strength: 0,
  /** The lamps' share of it: less than 1 where many lamps close to the ground light it more evenly than they would. */
  lamps: 1,
  /** What the walls of a closed hall (`volume.shell`) send back, 1 is physical; 0: the hall is lit as the open is. */
  walls: 1,
  /** Metres of ground in the map, along a side. The light from it fades out a third of that away from the viewer; there
   *  the sky's light keeps its one colour of ground (#9591). */
  across: 128,
  /** Metres over the ground up to which things count as ground: beds, low plants, tables, but no canopy. */
  cut: 2.4,
  /** Metres over that in which a wide, closed surface is the roof of a room. */
  roof: 6,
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
	#if defined( USE_ENVMAP ) && defined( ENVMAP_TYPE_PMREM ) && ( defined( STANDARD ) || defined( LAMBERT ) || defined( PHONG ) )
	// the page has light from below already, in the sky's map and its hemisphere light: this puts the ground's own in its place
	iblIrradiance = max( vec3( 0.0 ), iblIrradiance + groundLightFor( vEdenNightWorld, groundN, true ) );
	#else
	irradiance = max( vec3( 0.0 ), irradiance + groundLightFor( vEdenNightWorld, groundN, false ) );
	#endif
}
#endif`, 'before'),
});

let mine: GroundLight | null = null, opening = 0;
/** The frames under the arrival card, and the one that lifts it, work it all out at once, as a still picture does: the light came up over the first
 *  seconds, and the walls' over six, in front of whoever arrives (#10597). The mark is there before that frame is drawn, and the sun's shadow only
 *  from the second frame on: so one more counts than the mark says. */
const OPENING = 2;
registerLookFrame({
  id: 'bounce', order: 20,   // after the sky's light and the lamps, before what mirrors them
  start: () => { (globalThis as Record<string, unknown>).__lookHall = () => ({ known: !!volumeShell.now?.plan, walled: (mine as unknown as { walled?: number } | null)?.walled ?? 0, mirror: !!insidePicture() }); return () => { mine?.dispose(); mine = null; volumeShell.wanted = false; }; },
  frame(ctx) {
    const { renderer, scene, camera, target, light, dt, seconds, changed, tier, daylight, groundHeight, record: { bounce: k, tone, volume: v, glass } } = ctx;
    opening = arrivalOver() ? Math.max(0, opening - 1) : OPENING;
    // where a draw may be put off until its programs are linked (`whole`), "all at once" could wait for ever: there it stays by the frame
    const shot = ctx.shot || (opening > 0 && !('whole' in ctx));
    if (tier !== 'full' || !(k.strength > 0) || daylight === null) { mine?.dispose(); mine = null; volumeShell.wanted = false; return; }
    volumeShell.wanted = k.walls > 0;
    mine ??= new GroundLight();
    if (changed) mine.forget();
    mine.tone = tone;
    const lamps = v.strength > 0 ? lookPatches().find((p) => p.id === 'volume')?.uniforms : null;
    mine.frame({ renderer, scene, eye: camera.position, target, light, dt, seconds, shot, tuning: k, glass, groundHeight, lamps: (lamps ?? null) as Parameters<GroundLight['frame']>[0]['lamps'],
      shell: volumeShell.now && k.walls > 0 ? { mask: volumeShell.now, is: (mesh) => lookMatches(v.shell, Array.isArray(mesh.material) ? mesh.material[0] : mesh.material, mesh) } : null });
  },
});
