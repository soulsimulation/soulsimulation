// #9943: soft darkening where things meet, from what is on the screen. The values, and what they do, are in ../screen-shade.ts.
import type * as THREE from 'three';
import { lookProbe, registerLookPass } from '../registry.ts';
import { ScreenShade, screenShade, shadeByNight } from '../screen-shade.ts';
import { restUniforms } from '../body-rest.ts';
import { lampLaw } from '../light-volume.ts';
import { volumeLamps, volumeUniforms } from './volume.ts';

export const occlusion = { ...screenShade };

const shades = new WeakMap<THREE.WebGLRenderer, ScreenShade>();
registerLookPass({
  id: 'occlusion', order: 0, gives: 'shade', ownContact: true, wants: (record) => record.occlusion.strength > 0,
  start: (ctx) => { const { renderer } = ctx, shade = new ScreenShade({ ...ctx, uniforms: { ...ctx.uniforms, ...volumeUniforms, ...restUniforms } }); shades.set(renderer, shade); const away = lookProbe('__lampCast', () => ({ ...shade.cast.stats, known: shade.cast.bodies.count, searchMs: shade.cast.bodies.took })); return () => { away(); shades.delete(renderer); shade.dispose(); }; },
  draw: (ctx) => shades.get(ctx.renderer)!.draw(ctx, volumeUniforms.uVolume.value && Math.max(...volumeUniforms.uVolumeLight.value.toArray()) > 0 ? shadeByNight(ctx.light.elevation) : 0, { all: volumeLamps.all, law: lampLaw(ctx.record.volume) }),
});
