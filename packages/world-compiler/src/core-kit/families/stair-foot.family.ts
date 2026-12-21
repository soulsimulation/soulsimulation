// #9188 a medium body (0.39 m, with its 0.06 m clearance: 0.9 m across) stands at the foot of a house's and a hall's stair.
// Their flights left 0.88 m of floor between the foot and the wall behind it. Each gets one new immutable revision that sets
// make.args.stairFoot: a flight with less floor than that at its foot is made that much shorter from its foot end. Its top,
// width and risers, and every wall, door, room and piece of furniture, are the revision before's, which keeps its bytes.
import type { DefInput } from '../../schemas.ts';
import { ALL_DOORS_BUILDINGS } from './wall-doorways-all.family.ts';
import { SWITCHABLE_LAMP_BUILDINGS } from './switchable-lamp-buildings.family.ts';

type Def = DefInput & { name: string; version: number; make: { kind: string; gen?: string; args?: Record<string, unknown> }; description?: string };

/** The stair-foot revision of each core building: its revision before plus one. */
export const STAIR_FOOT_VERSIONS: Readonly<Record<string, number>> = { 'core-house': 5, 'core-hall': 5 };
/** Metres from the wall to the foot: a medium body's 0.9 m, the 0.02 m the lowest tread's solid stands out, and a little over
 *  for the rounding of a turned building. */
export const STAIR_FOOT = 0.94;

export const STAIR_FOOT_BUILDINGS: DefInput[] = Object.entries(STAIR_FOOT_VERSIONS).map(([name, v]) => {
  const d = ([...ALL_DOORS_BUILDINGS, ...SWITCHABLE_LAMP_BUILDINGS] as Def[]).find((x) => x.name === name && x.version === v - 1);
  if (!d) throw new Error(`stair-foot: ${name}@${v - 1} is not a revision of it`);
  const x = structuredClone(d);
  return { ...x, version: v, make: { ...x.make, args: { ...x.make.args, stairFoot: STAIR_FOOT } },
    description: `${d.description ?? ''} A medium body has room at the foot of its stair.`.trim() } as DefInput;
});
export default STAIR_FOOT_BUILDINGS;
