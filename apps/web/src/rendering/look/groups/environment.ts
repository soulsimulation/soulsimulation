// #9591: the sky and the ground light the scene.
import type * as THREE from 'three';
import type { SkyDome } from '../../../atmosphere/sky.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { divided } from './light.ts';
import { applyAnisotropy, raiseAnisotropy } from '../environment/anisotropy.ts';
import { readSky, skyColours, skyOnGround } from '../environment/sky-colours.ts';
import { roughReadsOnce } from '../environment/rough.ts';
import '../same-text.ts';
import { SkyLight } from '../environment/sky-light.ts';

export const environment = {
  /** Light the scene from the page's own sky and ground. */
  on: false,
  /** Strength of all of it. */
  strength: 1,
  /** What is left of the page's hemisphere light meanwhile. */
  hemi: 0.12,
  /** The map gives flat ground just the light taken from the page's hemisphere light, at every hour and in every weather;
   *  `strength` is then a share of that, and 1 leaves the ground as bright as it was; so is `nightSky`, by night (#10238). */
  hold: false,
  /** The sky's light, times the drawn sky. */
  sky: 1,
  /** How much of the drawn sky's colour its light keeps: 1 all, 0 grey of the same brightness. */
  skyHue: 1,
  /** The night sky's light, times the drawn night sky. */
  nightSky: 1,
  /** The least light the sky gives when it is dark, before `nightSky`, as linear light (a drawn clear night is at about 0.01);
   *  0: only what is drawn. Unlike a higher `nightSky` it adds next to nothing at dusk. With `hold` it does nothing. */
  nightLeast: 0,
  /** Colour of the light that `nightLeast` adds, times the drawn night sky's: a drawn night can be warmer at its horizon than
   *  moonlight is. White leaves it. */
  nightColour: '#ffffff',
  /** Colour of the ground, as it throws light back up. */
  ground: '#5b5040',
  /** How much of that light gets through, where nothing knows yet which places see the ground (#9608). */
  bounce: 0.62,
  /** Anisotropic filtering of colour textures; 0 leaves them as they are. */
  anisotropy: 0,
};

type Lit = { map: SkyLight; environment: THREE.Texture | null; intensity: number };
const lit = new WeakMap<THREE.Scene, Lit>(), colours = skyColours();

registerLookFrame({
  id: 'environment', order: -50,
  // whether there is a map, and its size, is part of every lit program: put there only by the first frame, the programs linked
  // before it are linked a second time. It is the map itself, still empty, so nothing about it can differ later
  beforeLink: ({ renderer, scene, record: { environment: k }, whole }) => { if (!k.on) return; hang(renderer, scene, k.strength).map.shape(whole); return () => off(scene); },
  start: ({ scene, light, renderer }) => () => { off(scene, light); queueMicrotask(() => applyAnisotropy(renderer)); },   // after the materials gave theirs back
  frame: ({ renderer, scene, light, record: { environment: k }, daylight, changed, shot, whole }) => {
    applyAnisotropy(renderer);
    if (!k.on) { off(scene, light); return; }
    const { map } = hang(renderer, scene, k.strength);
    light.setSkyShare(k.hemi); divided.skyShare = k.hemi;
    const dome = (scene.userData.skyNow as (() => SkyDome['uniforms'] | null) | undefined)?.() ?? null;
    map.update(renderer, readSky({ dome, background: scene.background as THREE.Color, sun: light.sun, daylight: daylight ?? 1 }, k, colours), map.draws === 0 || changed || shot, whole);
    if (k.hold) scene.environmentIntensity = k.strength * (1 + (k.nightSky - 1) * (1 - (daylight ?? 1))) * (1 - k.hemi) * divided.sky / Math.max(1e-3, Math.PI * skyOnGround(colours));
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
  lit.delete(scene); light?.setSkyShare(1); divided.skyShare = 1;
  scene.environment = mine.environment; scene.environmentIntensity = mine.intensity;
  mine.map.dispose();
}

registerLookPatch(roughReadsOnce);
registerLookPatch({
  id: 'anisotropy', order: 0,
  applies: (_material, _object, { environment: k }) => k.anisotropy > 1,
  enter: (material, _object, { record }) => raiseAnisotropy(material, record.environment.anisotropy),
});
