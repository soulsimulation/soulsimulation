/** #6499: the ways of a body down to a load it is about to hold and up from one it let go. It needs longer for them than the
 *  0.3 s its hands have (carry-page.ts), by how far down it is (humans.ts `stoopPosture`). Loaded with the people's drawing
 *  (people-kit.ts), which alone uses them. */
import {setStoops,type CarryHands,type NativeCarryBody,type Stand,type Stoop,type StoopsAt} from './carry-page.ts';
import {worldPoint,type RecordedCarry} from './recorded-carry.ts';
import type {CarryGrips} from './source/carry-record.ts';
/** How long before a hold and after it the page looks for a way down or up, µs. */
const STOOP=700000;
/** A body took hold at `at`; the page has known of it since `known` (drawn time, -Infinity: all along). */
type HoldStart={at:number;known:number;grips:CarryGrips};
const startsOf=new WeakMap<object,Map<string,HoldStart[]>>();
function starts(records:RecordedCarry){
 const{record,crews,known}=records.holdsOnRecord(),old=startsOf.get(record);if(old)return old;
 const all=new Map<string,HoldStart[]>();startsOf.set(record,all);
 for(const h of crews){let before=new Set<string>();for(const{at,value}of h){
  const now=new Set(value.phase==='souls:released'?[]:value.holds.map(p=>p.body));
  // The first tick of a hold is dated one tick after it began (`sinceUs`).
  for(const body of now)if(!before.has(body)){const list=all.get(body)??[];all.set(body,list);
   list.push({at:value.sinceUs<at&&at-value.sinceUs<=100000?value.sinceUs:at,known:known.get(value)??-Infinity,grips:value});}
  before=now;}}
 return all;
}
export const stoopsAt:StoopsAt=(records,at,byBody,held)=>{
 const out=new Map<string,{stoop:Stoop;waits:NativeCarryBody}>(),began=starts(records);
 for(const[body,entity]of byBody){const drawn=held[entity];if(drawn&&!drawn.preparing&&drawn.phase!=='souls:released')continue;
  const add=(g:CarryGrips,when:number,loadAt:number,part:(hands:CarryHands,at:Stand)=>Stoop)=>{if(records.keptAt(g.load,at))return;
   const pose=records.pose(g.load,loadAt),person=records.pose(body,when),order=records.anatomical(g,body)??[0,1],hold=g.holds.find(h=>h.body===body);if(!pose||!person||!hold)return;
   const points=hold.handsUm.map(p=>worldPoint(pose,p)),hands={left:points[order[0]],right:points[order[1]]},was=out.get(entity);
   out.set(entity,{stoop:{...was?.stoop,...part(hands,{p:person.p,yaw:-2*Math.atan2(person.q[2],person.q[0])})},
    waits:was?.waits??{body,crew:g.crew,load:g.load,grip:hold.grip,phase:g.phase,sinceUs:g.sinceUs,hands,order,assignment:{source:'historical-boundary',chosenAt:when},weight:0,preparing:g.phase!=='souls:released'}});};
  const next=(began.get(body)??[]).reduce<HoldStart|null>((a,s)=>s.at>at&&s.at-at<=STOOP&&(!a||s.at<a.at)?s:a,null),end=records.releaseBefore(body,at);
  if(next)add(next.grips,next.at,at,(hands,stand)=>({down:{hands,at:stand,before:(next.at-at)/1e6,known:(next.at-next.known)/1e6}}));
  if(end&&at-end.sinceUs<STOOP)add(end,end.sinceUs,end.sinceUs,(hands,stand)=>({up:{hands,at:stand,after:(at-end.sinceUs)/1e6}}));
 }
 return out;
};
setStoops(stoopsAt);
