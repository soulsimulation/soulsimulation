// #8883 a medium body (0.39 m, with its 0.06 m clearance) climbs a cottage's stair and walks off its landing. On
// core-cottage@4 the passage beside the stairwell upstairs left 0.91 m clear, the line beside the flight's rail 0.445 m and
// its turns 0.4 m short of a wall: room for a standard body only. One new immutable revision sets make.args.bodyClear: the
// line runs in the middle of the flight's clear width, turns that far short of a wall, and the landing leaves twice that
// clear (its rooms give up to 0.1 m of depth before a flight narrows). core-cottage@4 keeps its bytes and its line.
import type { DefInput } from '../../schemas.ts';
import { STAIR_TURN_BUILDINGS, STAIR_TURN_VERSIONS } from './stair-turn.family.ts';

type Def = DefInput & { name: string; version: number; make: { kind: string; gen?: string; args?: Record<string, unknown> }; description?: string };

/** The body-clear revision of each core building: its stair-turn revision plus one. */
export const BODY_CLEAR_VERSIONS: Readonly<Record<string, number>> = { 'core-cottage': 5 };
/** Metres a body's centre keeps from walls and rails on the way up: a medium body's 0.39 m, its 0.06 m clearance and a
 *  little over for the rounding of a turned building. */
export const BODY_CLEAR = 0.5;

export const BODY_CLEAR_BUILDINGS: DefInput[] = Object.entries(BODY_CLEAR_VERSIONS).map(([name, v]) => {
  const d = (STAIR_TURN_BUILDINGS as Def[]).find((x) => x.name === name && x.version === STAIR_TURN_VERSIONS[name]);
  if (!d || STAIR_TURN_VERSIONS[name] !== v - 1) throw new Error(`body-clear: ${name}@${v - 1} is not its stair-turn revision`);
  const x = structuredClone(d);
  return { ...x, version: v, make: { ...x.make, args: { ...x.make.args, bodyClear: BODY_CLEAR } },
    description: `${d.description ?? ''} A medium body climbs its stair and walks off its landing.`.trim() } as DefInput;
});
export default BODY_CLEAR_BUILDINGS;
