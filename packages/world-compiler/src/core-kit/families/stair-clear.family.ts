// #8883 a medium body (0.39 m, with its 0.06 m clearance: 0.9 m across) climbs a cottage's stair and walks off its landing.
// On core-cottage@4 the passage beside the stairwell upstairs left 0.91 m between the rail and the landing's wall, the line
// ran 0.445 m from the flight's rail and turned 0.4 m short of a wall: room for a standard body only. One new immutable
// revision sets three make.args: corridor (the passage beyond the flight; the landing's wall moves toward the front and the
// rooms there give the depth), frontRoom (a shallow house keeps its 0.95 m flight, its front rooms give more), and
// stairClear (the line runs in the middle of the flight's clear width and turns that far short of a wall).
// core-cottage@4 keeps its bytes, its walls and its line.
import type { DefInput } from '../../schemas.ts';
import { STAIR_TURN_BUILDINGS, STAIR_TURN_VERSIONS } from './stair-turn.family.ts';

type Def = DefInput & { name: string; version: number; make: { kind: string; gen?: string; args?: Record<string, unknown> }; description?: string };

/** The stair-clear revision of each core building: its stair-turn revision plus one. */
export const STAIR_CLEAR_VERSIONS: Readonly<Record<string, number>> = { 'core-cottage': 5 };
/** What the revision sets, metres. stairClear: a medium body's 0.39 m, its 0.06 m clearance and a little over for the
 *  rounding of a turned building. */
export const STAIR_CLEAR_ARGS = { corridor: 1.3, frontRoom: 1.6, stairClear: 0.5 } as const;

export const STAIR_CLEAR_BUILDINGS: DefInput[] = Object.entries(STAIR_CLEAR_VERSIONS).map(([name, v]) => {
  const d = (STAIR_TURN_BUILDINGS as Def[]).find((x) => x.name === name && x.version === STAIR_TURN_VERSIONS[name]);
  if (!d || STAIR_TURN_VERSIONS[name] !== v - 1) throw new Error(`stair-clear: ${name}@${v - 1} is not its stair-turn revision`);
  const x = structuredClone(d);
  return { ...x, version: v, make: { ...x.make, args: { ...x.make.args, ...STAIR_CLEAR_ARGS } },
    description: `${d.description ?? ''} A medium body climbs its stair and walks off its landing.`.trim() } as DefInput;
});
export default STAIR_CLEAR_BUILDINGS;
