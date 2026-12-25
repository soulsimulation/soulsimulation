// #9943: soft darkening where things meet, from what is on the screen. The values, and what they do, are in ../screen-shade.ts.
import type * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPass, registerLookPatch } from '../registry.ts';
import { ScreenShade, screenShade } from '../screen-shade.ts';
import { lookMatches } from './subjects.ts';

export const occlusion = { ...screenShade,
  /** Thin marks laid on the ground (wheel tracks), by name, and the share of their light they keep. They are drawn a little nearer
   *  than the ground they lie on, so the page's own contact shading takes them for raised and darkens them along both sides, by
   *  night too: half of what is seen of a track on the plain page. The shading here does not, and they went pale (#10238). */
  marks: [] as string[], markLight: 1,
};

const shades = new WeakMap<THREE.WebGLRenderer, ScreenShade>();
registerLookPass({
  id: 'occlusion', order: 0, gives: 'shade', ownContact: true, wants: (record) => record.occlusion.strength > 0,
  start: (ctx) => { const { renderer } = ctx, shade = new ScreenShade(ctx); shades.set(renderer, shade); return () => { shades.delete(renderer); shade.dispose(); }; },
  draw: (ctx) => shades.get(ctx.renderer)!.draw(ctx),
});

const marks = { uMarkLight: { value: 1 } };
registerLookFrame({ id: 'marks', order: 0, frame: ({ record: { occlusion: k } }) => { marks.uMarkLight.value = k.markLight; } });
registerLookPatch({
  id: 'marks', order: 80, uniforms: marks,
  applies: (material, object, { occlusion: k }, tier) => tier === 'full' && k.strength > 0 && lookMatches(k.marks, material, object),
  patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform float uMarkLight;')
    && insertShaderText(shader, 'fragmentShader', '#include <color_fragment>', 'diffuseColor.rgb *= uMarkLight;'),
});
