// #11531: what rain and dust have left on the outer walls of houses: damp at the foot, thin runs under sills and eaves. Drawn by the walls' own
// shader (WorldEdenRealism.ts), which has it whether a look is on or not; this only says how much. Not on phones.
import { edenLived } from '../../../WorldEdenRealism.ts';
import { registerLookFrame } from '../registry.ts';

export const weather = {
  /** How much of it there is; 0: walls as if built today, 1: as after some years. */
  walls: 0,
};
const none = () => { edenLived.value.x = 0; };
registerLookFrame({ id: 'weather', order: 15, start: () => none, frame({ record, tier }) { edenLived.value.x = tier === 'full' ? record.weather.walls : 0; } });
