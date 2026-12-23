// #9806: nine pieces of Mars furniture whose top is where it is drawn. Each @2 (mars.json) keeps its bytes: one box as
// high as the highest thing in its mesh, so a cup set on the study table stood on the level of its lamp. @3 is the same
// mesh with boxes of its own (a footprint sidecar, worlds/core-assets/mars-tops/): the same sides, and the top people use.
// - What stands on it in the mesh (a grinder, a laptop, tubs) has no box: the engine offers a thing's highest box as its
//   top, and a cup would go on the coffee machine.
// - The coffee counter's and the long shelf's one top is two boxes side by side. A thing is tried on the first alone, from
//   its middle out, so the first is nearly the whole top, ending where its middle is clear: the middle of the whole is in
//   the grinder, and in a tub.
// - The sink counter's lip is the 0.1 m strip that is drawn: @2 was a box of 2.1 by 2 m, empty but for that strip.
import mars from '../mars.json' with { type: 'json' };
import type { DefInput } from '../../schemas.ts';

/** Its name, its top in metres, and its sidecar. */
export const MARS_TOPS: [name: string, top: number, footprint: string][] = [
  ['coffee-counter', 0.922, '03a50f5c395816becd7ce1e10a0b95ac3a150b20bef90a2145ce4c565749d170'],
  ['sink-counter-lip-2', 0.947, '3a4cad0a5ae22858df2da2f4bea4396244f660a9534b36a3191b9f0bbe6aee08'],
  ['dry-goods-long-shelf', 0.045, '64832941209b16e840d8fe85fef26846a5a01ded2ef8fa561f3ee489cbaa3233'],
  ['study-table', 0.758, 'dfee7d5b923beb6d8039a8f0b8a34c3c18697513ad5cb80a975079f677ef5b8a'],
  ['prep-table', 0.927, 'df964eca18adccfb1820d2961816aa74706e4e396e3894e34932b3c593d83c98'],
  ['marzipan-desk-laptop', 0.778, '86179af33e2631f0d210990ff230b9b5e4c2459f961d529653bf0a7071856a6d'],
  ['tool-library-low-table', 0.51, '6fdf5fc23ee4a6721ecba3e361fbf47e707909c233b348f40dad47647c7d7638'],
  ['tea-table', 0.55, '73608e7527ce3fb70706c6c15767529d0e065dd1a3aef246db18c97034de1800'],
  ['og-worktop', 0.935, '6462031bbbe3caf126304c174e1f843fafce3711ebcd4839c071fa276f8b7c04'],
];

/** Where the lip's strip is, seen from the thing's middle, m; the others' place is at their middle. */
const LIP = [-0.843, -0.086];

export default MARS_TOPS.map(([name, top, footprint]) => {
  const old = (mars as unknown as DefInput[]).find((d) => d.name === `core-mars-${name}` && d.version === 2);
  if (!old) throw new Error(`mars-tops: core-mars-${name}@2 is not in mars.json`);
  const d = structuredClone(old) as DefInput & { make: object }, lip = name === 'sink-counter-lip-2', [x, z] = lip ? LIP : [0, 0];
  const said = lip ? 'a 0.1 × 1.75 m strip at 0.947 m' : null;
  return {
    ...d, version: 3,
    description: d.description!.replace(/a ([\d.]+ × [\d.]+ m) top at [\d.]+ m/, (_, size) => said ?? `a ${size} top at ${top} m`),
    make: { ...d.make, footprint },
    slots: [{ ...d.slots![0], p: [x, top, z], height: top, ...(lip ? { capacity: 7 } : {}) }],
    components: { ...d.components, surface: { height: top } },
  } as unknown as DefInput;
});
