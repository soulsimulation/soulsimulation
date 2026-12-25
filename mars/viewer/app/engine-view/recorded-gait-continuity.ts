// Presentation phase anchor, not canonical odometry or locomotion truth.
import type {Take} from '../../engine/take/types.ts';
import {walkTotals} from './take-walk.ts';
type Chunk={fromTick:number;toTick:number;take:Take};
type Offsets=Record<string,number>;
const keys=new WeakMap<Take,string>();
const key=(t:Take)=>{let k=(globalThis as any).__old?undefined:keys.get(t);if(!k)keys.set(t,k=JSON.stringify([t.id,t.startTick,t.ticks,t.baselineStateHash,t.finalStateHash,t.rulesVersion,t.dt]));return k;};
/** Metres walked in a take, worked out once: the page asks for every part it keeps each time a new one is shown, and a
 *  take is never changed after it is made (a part made again is a new take). */
const walked=new WeakMap<Take,Offsets>();
const walkedIn=(t:Take)=>{let m=walked.get(t);if(!m)walked.set(t,m=walkTotals(t));return m;};
const adjacent=(a:Chunk,b:Chunk)=>a.toTick===b.fromTick&&a.take.startTick+a.take.ticks===b.take.startTick&&a.take.finalStateHash===b.take.baselineStateHash&&a.take.rulesVersion===b.take.rulesVersion&&a.take.dt===b.take.dt;
const carries=(a:Take,b:Take,id:string)=>a.finalState.entities[id]?.kind==='human'&&b.tracks[id]?.[0]?.[0]===0&&(b.entities0?.[id]??b.finalState.entities[id])?.kind==='human';
/** Keeps a bounded, world/epoch-local visual phase origin. New history extending
 * before that origin can have signed phase distance; this is never total journey
 * distance. Only exact adjacent public state-hash chains carry it across seams.
 * Unknown gaps/lifetimes start an independent origin, with no guessed travel. */
export class RecordedGaitContinuity {
 private cache=new Map<string,Offsets>();
 /** #8116: a take's offsets as last counted on, and from which take and which offsets of it. While both are still the ones
  *  before it, they stand: a new part costs one part, not each one that is kept. (Weak: no part keeps the one before it.) */
 private counted=new WeakMap<Take,{a:WeakRef<Take>;from:WeakRef<Offsets>;out:Offsets}>();
 offsets(chunks:readonly Chunk[],target:Chunk):Offsets{
  const index=chunks.indexOf(target);if(index<0)return{};
  let lo=index,hi=index;while(lo>0&&adjacent(chunks[lo-1],chunks[lo]))lo--;while(hi+1<chunks.length&&adjacent(chunks[hi],chunks[hi+1]))hi++;
  let anchor=lo;for(let i=lo;i<=hi;i++)if(this.cache.has(key(chunks[i].take))){anchor=i;break;}
  const offsets:Offsets[]=[];offsets[anchor]=this.cache.get(key(chunks[anchor].take))??{};
  for(let i=anchor-1;i>=lo;i--){const a=chunks[i].take,b=chunks[i+1].take,total=walkedIn(a),out:Offsets={};for(const id of Object.keys(total))out[id]=carries(a,b,id)?(offsets[i+1][id]??0)-total[id]:this.cache.get(key(a))?.[id]??0;offsets[i]=out;}
  for(let i=anchor+1;i<=hi;i++){const a=chunks[i-1].take,b=chunks[i].take,had=this.counted.get(b);if(!(globalThis as any).__old&&had&&had.a.deref()===a&&had.from.deref()===offsets[i-1]){offsets[i]=had.out;continue;}
   const total=walkedIn(a),out:Offsets={};this.counted.set(b,{a:new WeakRef(a),from:new WeakRef(offsets[i-1]),out});for(const id of Object.keys(walkedIn(b)))out[id]=carries(a,b,id)?(offsets[i-1][id]??0)+(total[id]??0):0;offsets[i]=out;}
  for(let i=lo;i<=hi;i++){const k=key(chunks[i].take);this.cache.delete(k);this.cache.set(k,offsets[i]);}
  while(this.cache.size>256)this.cache.delete(this.cache.keys().next().value!);
  return{...offsets[index]};
 }
}
