// #8503, #8497: Chiba's projector table with its real tops. core-mars-projector-table@1 (mars.json) keeps its bytes: one
// mesh with the projector and the laptop in it, and one box 975 mm high, so a cup set on it stood 193 mm above the runner.
// @2 is the same table alone, each part a box of its own at the mesh's measures; the projector and the laptop are things of
// their own that stand on it, so nothing is set down through them and their tops are never offered as the table's.
import mars from '../mars.json' with { type: 'json' };
import type { DefInput } from '../../schemas.ts';

const v1 = (mars as unknown as DefInput[]).find((d) => d.name === 'core-mars-projector-table' && d.version === 1);
if (!v1) throw new Error('projector-table: core-mars-projector-table@1 is not in mars.json');

/** The tops of the cloth and of the runner across its middle, m. The slot is at the cloth's, the lower one: the engine
 * holds a table's top to be where its slot is, so a slot at the runner's would refuse what stands on the cloth. */
export const CLOTH_TOP = 0.766;
export const RUNNER_TOP = 0.782;
const LICENCE = v1.description!.slice(v1.description!.indexOf('Licence:'));
const box = (at: number[], size: number[], color: string, more: object = {}) => ({ kind: 'box', at, size, color, collide: true, ...more });
const leg = (x: number, z: number) => box([x, 0.35, z], [0.025, 0.7, 0.025], '#3d4542');

export const PROJECTOR_TABLE_2 = {
  ...structuredClone(v1), version: 2,
  description: `projector table from the Mars 2026 campus: a 0.74 × 1.18 m cloth at 0.766 m and a runner across it at 0.782 m Souls put things on. ${LICENCE}`,
  make: { kind: 'gen', gen: 'kit/2', args: { round: 0, shapes: [
    box([0.007, 0.73, 0], [0.72, 0.045, 1.16], '#b9a78b'),
    leg(-0.293, 0.5), leg(-0.293, -0.5), leg(0.307, 0.5), leg(0.307, -0.5),
    box([0.007, 0.76, 0], [0.74, 0.012, 1.18], '#d1bda4'),
    box([0.007, 0.774, 0], [0.75, 0.016, 0.35], '#5f5878'),
    box([-0.375, 0.565, 0], [0.014, 0.4, 0.35], '#5f5878'),
  ] } },
  size: { box: [0.764, RUNNER_TOP, 1.18], scale: [0.5, 2] },
  slots: [{ ...v1.slots![0], p: [0, CLOTH_TOP, 0], height: CLOTH_TOP }],
  components: { ...v1.components, surface: { height: CLOTH_TOP } },
} as unknown as DefInput;

export const PROJECTOR_1 = {
  schema: 'def/1', name: 'core-mars-projector', version: 1, form: 'point', layer: 'solid', anchor: 'base',
  description: `white projector from the Mars 2026 campus; its lens points along its x. ${LICENCE}`,
  tags: ['mars', 'mars-campus', 'appliance', 'projector'],
  make: { kind: 'gen', gen: 'kit/2', args: { round: 0, shapes: [
    box([0, 0.0575, 0], [0.32, 0.115, 0.28], '#d6d6ca'),
    { kind: 'cyl', at: [0.18, 0.0625, 0], r: 0.042, h: 0.035, segments: 16, roll: Math.PI / 2, color: '#303e43', collide: true },
  ] } },
  size: { box: [0.355, 0.115, 0.28], scale: [0.5, 2] },
  components: { foundation: { kind: 'none' } }, overlaps: ['mars-campus'],
} as unknown as DefInput;

export const PRESENTER_LAPTOP_1 = {
  schema: 'def/1', name: 'core-mars-presenter-laptop', version: 1, form: 'point', layer: 'solid', anchor: 'base',
  description: `presenter's open laptop from the Mars 2026 campus; its screen faces against its x. ${LICENCE}`,
  tags: ['mars', 'mars-campus', 'appliance', 'laptop', 'computer'],
  make: { kind: 'gen', gen: 'kit/2', args: { round: 0, shapes: [
    box([0, 0.0085, 0], [0.25, 0.017, 0.32], '#39494f'),
    box([0.125, 0.0985, 0], [0.015, 0.19, 0.32], '#30444d', { roll: -0.15 }),
  ] } },
  size: { box: [0.272, 0.194, 0.32], scale: [0.5, 2] },
  components: { foundation: { kind: 'none' } }, overlaps: ['mars-campus'],
} as unknown as DefInput;

export default [PROJECTOR_TABLE_2, PROJECTOR_1, PRESENTER_LAPTOP_1];
