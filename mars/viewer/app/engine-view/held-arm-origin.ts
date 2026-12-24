/** Immutable observed held boundaries. These times are drawing observations, never native transfer phases. */
import type {SampledHuman} from './humans.ts';
import {heldProjections} from './held-projection.ts';
export const HELD_ARM_EASE=.4;
export type HeldArmOrigin={
  at:number; age:number; hands:readonly ('left'|'right')[]; sample:SampledHuman;
  history?:readonly {offset:number;age:number;hands:readonly ('left'|'right')[];sample:SampledHuman}[];
  context?:object;
  /** Internal collapsed poses for the isolated evaluator, never sampled from the previous painted frame: by hand, how long ago (s) it was given up, and the pose it had then. */
  drawn?:readonly {hand:'left'|'right';age:number;origin:import('./humans.ts').DrawnOrigin}[];
};
/** Contents/tint changes do not manufacture another pickup. Native binding/local frame changes do. */
export function heldArmBinding(sample:Pick<SampledHuman,'heldEntries'|'nativeHands'>):string|undefined {
  if(!sample.heldEntries||!sample.nativeHands)return undefined;
  const projections=heldProjections(sample.heldEntries,sample.nativeHands);if(projections.length!==sample.heldEntries.entries.length)return undefined;
  return JSON.stringify(projections.map(({entry,hand})=>[entry.id,entry.kind,entry.parent,entry.slot,hand,entry.pos,entry.rot]).sort((a,b)=>String(a[0]).localeCompare(String(b[0]))));
}
export function heldArmHands(...samples:Pick<SampledHuman,'heldEntries'|'nativeHands'>[]):('left'|'right')[]{
  return [...new Set(samples.flatMap(s=>heldProjections(s.heldEntries,s.nativeHands).map(p=>p.hand)))];
}
/** #10436: how far (0–1) both hands are free for a gesture made with both arms: 0 while one holds something, and eased
 *  over HELD_ARM_EASE as a thing comes into a hand or leaves it. */
export function bothHandsFree(s:Pick<SampledHuman,'heldEntries'|'nativeHands'|'heldArmOrigin'>):number{
  const free=(x:Pick<SampledHuman,'heldEntries'|'nativeHands'>)=>heldArmHands(x).length?0:1,now=free(s),o=s.heldArmOrigin;
  if(!o||o.age>=HELD_ARM_EASE)return now;
  const x=Math.max(0,o.age/HELD_ARM_EASE),was=free(o.sample);return was+(now-was)*x*x*(3-2*x);
}
