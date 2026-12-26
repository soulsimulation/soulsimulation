// #9447: a medium body (0.39 m, with its 0.06 m clearance: 0.9 m across) stands on a bridge's first and last plank.
// core-bridge@1 (terrain.json) keeps its bytes: its end planks come out 0.75 to 0.96 m deep, by the bridge's length. @2 is the
// same bridge with make.args.endPlank: the plank beside an end one gives it the depth it lacks. The ends, the arch, the
// rails' line and the picture are @1's.
import terrain from '../terrain.json' with { type: 'json' };
import type { DefInput } from '../../schemas.ts';

type Def = DefInput & { description?: string; make: { kind: string; args?: Record<string, unknown> } };
const v1 = terrain.find((d) => d.name === 'core-bridge' && d.version === 1)! as unknown as Def;

/** Metres: a medium body's 0.9 m, and 0.1 m for the rounding of a bridge that lies aslant. */
export const END_PLANK = 1;

export const BRIDGE_2 = {
  ...structuredClone(v1), version: 2,
  description: `${v1.description} A medium body has room on its first and last plank.`,
  make: { ...v1.make, args: { ...v1.make.args, endPlank: END_PLANK } },
} as DefInput;
export default [BRIDGE_2];
