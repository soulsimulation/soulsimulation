// #9591: the sky and the ground light the scene.
import { Color } from 'three';
import type * as THREE from 'three';
import type { SkyDome } from '../../../atmosphere/sky.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { applyAnisotropy, raiseAnisotropy } from '../environment/anisotropy.ts';
import { readSky, skyColours } from '../environment/sky-colours.ts';
import { roughReadsOnce } from '../environment/rough.ts';
import { DUSK_ON_GROUND, SkyLight } from '../environment/sky-light.ts';
import { westGlow } from './light.ts';
import { toNight } from './tone.ts';

export const environment = {
  /** Light the scene from the page's own sky and ground. */
  on: false,
  /** Strength of all of it. */
  strength: 1,
  /** What is left of the page's hemisphere light meanwhile. */
  hemi: 0.12,
  /** The sky's light, times the drawn sky. */
  sky: 1,
  /** How much of the drawn sky's colour its light keeps: 1 all, 0 grey of the same brightness. */
  skyHue: 1,
  /** An eye used to the dark sees faint light bluer than it is: the drawn night sky's light goes this share of the way to this
   *  colour, as bright as before. '': the drawn colour. Lamps are warm, and a cool light from above sets them off. */
  nightColour: '',
  nightCool: 1,
  /** The night sky's light, times the drawn night sky. */
  nightSky: 1,
  /** The least light the sky gives when it is dark (scene-linear, mean of overhead and horizon), however dark it is drawn.
   *  Unlike `nightSky` it adds nothing at dusk, while the drawn sky is still bright. */
  nightLeast: 0,
  /** Colour of the ground, as it throws light back up. */
  ground: '#5b5040',
  /** How much of that light gets through, where nothing knows yet which places see the ground (#9608). */
  bounce: 0.62,
  /** Anisotropic filtering of colour textures; 0 leaves them as they are. */
  anisotropy: 0,
};

type Lit = { map: SkyLight; environment: THREE.Texture | null; intensity: number };
const lit = new WeakMap<THREE.Scene, Lit>(), colours = skyColours(), glow = new Color();

registerLookFrame({
  id: 'environment', order: -50,
  // whether there is a map, and its size, is part of every lit program: put there only by the first frame, the programs linked
  // before it are linked a second time. It is the map itself, still empty, so nothing about it can differ later
  beforeLink: ({ renderer, scene, record: { environment: k } }) => { if (!k.on) return; hang(renderer, scene, k.strength); return () => off(scene); },
  start: ({ scene, light, renderer }) => () => { off(scene, light); queueMicrotask(() => applyAnisotropy(renderer)); },   // after the materials gave theirs back
  frame: ({ renderer, scene, light, record: { environment: k, tone }, daylight, changed, shot }) => {
    applyAnisotropy(renderer);
    if (!k.on) { off(scene, light); return; }
    const { map } = hang(renderer, scene, k.strength);
    light.setSkyShare(k.hemi);
    const dome = (scene.userData.skyNow as (() => SkyDome['uniforms'] | null) | undefined)?.() ?? null;
    const sky = readSky({ dome, background: scene.background as THREE.Color, sun: light.sun, daylight: daylight ?? 1, toNight: toNight(renderer, daylight, tone) }, k, colours);
    if (westGlow.ground > 0 && k.strength > 0) sky.dusk.add(glow.copy(westGlow.colour).multiplyScalar(westGlow.ground / (DUSK_ON_GROUND * k.strength)));   // light the fading sun hands on
    map.update(renderer, sky, map.draws === 0 || changed || shot);
  },
});
function hang(renderer: THREE.WebGLRenderer, scene: THREE.Scene, strength: number): Lit {
  let mine = lit.get(scene);
  if (!mine) lit.set(scene, mine = { map: new SkyLight(renderer), environment: scene.environment, intensity: scene.environmentIntensity });
  scene.environment = mine.map.texture; scene.environmentIntensity = strength;
  return mine;
}
function off(scene: THREE.Scene, light?: { setSkyShare(k: number): void }) {
  const mine = lit.get(scene); if (!mine) return;
  lit.delete(scene); light?.setSkyShare(1);
  scene.environment = mine.environment; scene.environmentIntensity = mine.intensity;
  mine.map.dispose();
}

registerLookPatch(roughReadsOnce);
registerLookPatch({
  id: 'anisotropy', order: 0,
  applies: (_material, _object, { environment: k }) => k.anisotropy > 1,
  enter: (material, _object, { record }) => raiseAnisotropy(material, record.environment.anisotropy),
});
