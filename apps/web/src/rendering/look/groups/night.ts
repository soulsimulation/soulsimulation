// #9598: round bodies that are lamps glow from their middle after dusk. The film draws it (../glass-film.ts, filmLight);
// strength follows the page's night lights and the colour is the light volume's, so a lamp and the light it throws on the
// ground (volume.ts) come and go as one.
import * as THREE from 'three';
import { filmLight } from '../glass-film.ts';
import { registerLookFrame } from '../registry.ts';

export const night = {
  /** Light from the middle of each round body at full night, in `volume.color`; 0: none. */
  glow: 0,
  /** How much of the light a round body's material gives off by itself moves from its skin to its middle at night, and takes
   *  that colour, 0 to 1. */
  middle: 0,
  /** How tightly both keep to the middle: from 1, the whole body, to about 12, a small bright core. The rim stays glass. */
  tight: 5,
  /** 0: one even fall. Towards 1 a small core, nearly white, with deeper colour around it at a third of the strength. */
  core: 0,
};

const colour = new THREE.Color(), dark = () => { filmLight.orbs.value.set(0, 0, 0, 0); };
registerLookFrame({
  id: 'night',
  start: () => dark,
  frame({ record: { night: v, volume }, night: now, changed }) {
    if (changed) { filmLight.tight.value = v.tight; filmLight.core.value = v.core; }
    if (!(now > 0)) { dark(); return; }
    colour.set(volume.color).multiplyScalar(v.glow * now);
    filmLight.orbs.value.set(colour.r, colour.g, colour.b, v.middle * Math.min(1, now));
  },
});
