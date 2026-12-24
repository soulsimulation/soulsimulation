/** #4932: the things that have been driven since the page began, by the page's entity ids: the layer that draws them draws
 *  each where the take has it (WorldEntityLayer.rideNames), and where it was put down once the take no longer names it. */
const driven = new Set<string>();
export const isDriven = (entity: string): void => { driven.add(entity); };
export const drivenThings = (): ReadonlySet<string> => driven;
