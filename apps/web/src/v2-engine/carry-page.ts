// The old page samples this public recording at its depicted body clock, once per render (never at wall time).
import type {CarriedParts} from './take-parts.ts';
import {entityId} from './entity-id.ts';
import {layerDraws} from './layer-draws.ts';
import {EASE_US,worldPoint,type NativePose,type DrawingAssignment} from './recorded-carry.ts';
import {nameOf,thingWords,type Load} from './doing.ts';
import {setCarryHeading,type CarryHeading} from './carry-heading.ts';
import type {CarryObservation,RecordedCarry} from './recorded-carry.ts';
import type {CarryGrips} from './source/carry-record.ts';
import {underBetween,underOf,type Under,type Unders} from '../things/plate-thing.ts';
import type {NodeRec} from './source/source.ts';
export type CarryHands={left:[number,number,number];right:[number,number,number]};
// assignment describes the adapter's unlabelled-pair drawing choice, never a native left/right fact.
export type NativeCarryBody={body:string;crew:string;load:string;grip:string;phase:string;sinceUs:number;untilUs?:number;hands:CarryHands;order:[number,number];weight:number;assignment:Omit<DrawingAssignment,'order'>;preparing?:boolean;/** the underside of the flat piece each hand is on (hands-under.ts) */under?:Unders};
/** That underside for a hold's two hand points, in their order; none where the load has no flat piece there. */
const undersOf=(source:CarriedParts,kind:string,pose:NativePose,handsUm:readonly(readonly number[])[]):(Under|null)[]=>handsUm.map(p=>{const plate=source.plateAt(kind,p);return plate&&underOf(plate,q=>worldPoint(pose,q.map(v=>v*1000)as[number,number,number]));});
const sides=(u:(Under|null)[],order:readonly number[])=>u[0]||u[1]?{under:{left:u[order[0]],right:u[order[1]]}}:{};
export type CarryPageFrame={at:number;loads:Record<string,NativePose>;bodies:Record<string,NativeCarryBody>;observations:CarryObservation[];preparations:CarryGrips[];contactStates:ReturnType<CarriedParts['recorded']['contactStates']>;phaseHistory:Record<string,CarryGrips[]>;readonly evidence:Record<string,ReturnType<CarriedParts['recorded']['evidence']>>;errors:string[]};
/** #6499: what a page's `bodies` were read from, for who draws them and needs more of the record than the holds of that moment (stoop.ts). */
export type CarriersRead={bodies:Record<string,NativeCarryBody>;records:CarriedParts['recorded'];at:number;byBody:ReadonlyMap<string,string>;unsure:ReadonlySet<string>};
const readFrom=new WeakMap<object,CarriersRead>();
export const carriersFrom=(bodies:object)=>readFrom.get(bodies);
let current:CarriedParts|null=null;
let bodies:ReadonlyMap<string,string>=new Map();
export const setNativeBodyEntities=(map:ReadonlyMap<string,string>)=>{bodies=map;};
export const nativeBodyEntities=()=>bodies;
export const setCarryPage=(parts:CarriedParts|null)=>{if(current!==parts){current?.recorded.resetDrawingAssignments();parts?.recorded.resetDrawingAssignments();}current=parts;setCarryHeading(parts?(entity,at)=>carrySays(parts,bodies,entity,at):null,()=>parts?carriersIn(parts,bodies):new Set());};
/** carry-heading.ts: the heading (atan2(dz, dx), as bridge.ts reads a turn) the world has the body drawn as
 *  `entity` turned to at `at` µs while it is in an unreleased native hold, or has let go and not stepped away, else null. */
export function carryHeadingAt(entity:string,at:number,byBody:ReadonlyMap<string,string>=bodies,source:CarriedParts|null=current):number|null{
 return source?headingOf(source,source.recorded.facing(at,b=>byBody.get(b)===entity),at):null;}
const headingOf=(source:CarriedParts,body:string|null,at:number)=>body?source.recorded.way(body,at):null;
/** The world turns a body to its hold up to so long after the hold began, µs: drawn, it faces that way from the first moment, as its hands are there. */
const TURNED_IN=150000;
/** Round by more than this in one tick (rad), the world has turned a holder at once: a thing that passes over its head. Drawn, it goes round at the
 *  page's own pace (half round in HALF_ROUND, takes.ts TURN_RATE), and is round by that tick. */
const AT_ONCE=.6,HALF_ROUND=600000,TICK=50000;
const roundTo=(from:number,to:number)=>Math.atan2(Math.sin(to-from),Math.cos(to-from));
/** The way holder `body` is drawn at `at`. */
function heldWay(source:CarriedParts,body:string,at:number):number|null{
 const r=source.recorded,since=r.heldSince(body,at,TURNED_IN),t=since===null?at:since+TURNED_IN,now=r.way(body,t);if(now===null)return null;
 for(let k=1,was=now;k<HALF_ROUND/TICK;k++){const next=r.way(body,t+k*TICK);if(next===null||!r.holder(t+k*TICK,b=>b===body))return now;
  const by=roundTo(was,next);if(Math.abs(by)>AT_ONCE){const u=1-k*TICK/(Math.abs(by)/Math.PI*HALF_ROUND);return u<=0?now:now+roundTo(now,next)*u*u*(3-2*u);}
  was=next;}
 return now;}
/** The same, and whether it still holds: from the moment it lets go the page turns it as any body that stands (#9733). */
const carrySays=(source:CarriedParts,byBody:ReadonlyMap<string,string>,entity:string,at:number)=>{const held=source.recorded.holder(at,b=>byBody.get(b)===entity);if(held)return heldWay(source,held,at);
 const stands=carryHeadingAt(entity,at,byBody,source);return stands===null?null:{stands};};
const carriersIn=(source:CarriedParts,byBody:ReadonlyMap<string,string>)=>new Set([...source.recorded.carriers()].flatMap(body=>byBody.get(body)??[]));
/** The same for a window of the past, from its own record of the holds: the page's knows nothing of that time (takes.ts `Frame.carries`). */
export const pastCarries=(source:CarriedParts,byBody:()=>ReadonlyMap<string,string>)=>():CarryHeading=>{const by=byBody(),some=carriersIn(source,by);return(entity,at)=>some.has(entity)?carrySays(source,by,entity,at):null;};
/** #11169: whether a thing goes on a course of its own (a boat, a cart somebody drives), or stands in or on one that does: the page
 *  draws it where the course has it (bridge.ts `things`), not where its record last put it down. Not what a body in it holds. */
const isBody=(n:NodeRec)=>!!n.soul||/:(body|humanoid)(@|$)/.test(n.kind);
function goesAlong(records:RecordedCarry,n:NodeRec,at:number,held:ReadonlySet<string>){let goes=false;for(let on:NodeRec|null=n,k=0;on&&k<32;k++){if(isBody(on)||held.has(on.id))return false;goes||=!!on.course;on=on.parent===null?null:records.nodeAt(on.parent,at);}return goes;}
export function carryPageAt(at:number,byBody:ReadonlyMap<string,string>,source:CarriedParts|null=current):CarryPageFrame|null{
 if(!source)return null;const records=source.recorded,loads:Record<string,NativePose>={},bodies:Record<string,NativeCarryBody>={},observations=records.observations(at),errors:string[]=[],proven=new Set<string>(),ambiguous=new Set<string>();
 if(records.error)errors.push('carry-record:'+records.error);
 // Static construction parts keep their recorded quaternion too; the actual furnished piece path stays untouched.
 const held=new Set(observations.filter(o=>o.grips.phase!=='souls:released').map(o=>o.grips.load));
 for(const n of records.loadNodesAt(at,new Set(observations.map(o=>o.grips.load)))){const id=n.id;
  if(isBody(n)||goesAlong(records,n,at,held))continue;
  const pose=records.pose(id,at);if(pose){loads[layerDraws(n)&&n.origin?n.origin:entityId(id)]=pose;proven.add(id);}
 }
 const depicted=[...observations,...records.retiring(at).map(grips=>({grips,members:null,pose:records.pose(grips.load,at),at}))];
 for(const o of depicted.sort((a,b)=>Number(a.grips.phase==='souls:released')-Number(b.grips.phase==='souls:released'))){const g=o.grips;if(!o.pose){errors.push('load-frame:'+g.load);continue;}
  const n=records.nodeAt(g.load,at);if(!n){errors.push('load-node:'+g.load);continue;}if(g.phase==='souls:released'&&goesAlong(records,n,at,held))continue;loads[layerDraws(n)&&n.origin?n.origin:entityId(g.load)]=o.pose;
  const released=g.phase==='souls:released';
  if(!released&&!o.members){errors.push('crew-members:'+g.crew);continue;}
  if(!released&&(o.members!.length!==g.holds.length||o.members!.some(m=>!g.holds.some(h=>h.body===m.body))))errors.push('crew-contacts:'+g.crew);
  if(!released&&g.untilUs!==undefined&&at>=g.untilUs){for(const h of g.holds)records.drawingAssignment(g,h.body,at);errors.push('expired-phase:'+g.crew);continue;}
  const weight=released?Math.max(0,1-(at-g.sinceUs)/EASE_US):1;
  proven.add(g.load);
  if(!weight)continue;
  for(const h of g.holds){const entity=byBody.get(h.body),choice=entity?records.drawingAssignment(g,h.body,at):null,order=choice?.order;if(!entity||!order||!choice){errors.push('carrier-frame:'+h.body);continue;}
   if(!released&&!o.members?.some(m=>m.body===h.body)){errors.push('carrier-membership:'+h.body);continue;}
   const points=h.handsUm.map(p=>worldPoint(o.pose!,p));
   if(ambiguous.has(entity)||released&&bodies[entity])continue;
   if(bodies[entity]){errors.push('ambiguous-carrier:'+h.body);delete bodies[entity];ambiguous.add(entity);continue;}
   bodies[entity]={body:h.body,crew:g.crew,load:g.load,grip:h.grip,phase:g.phase,sinceUs:g.sinceUs,...(g.untilUs!==undefined?{untilUs:g.untilUs}:{}),hands:{left:points[order[0]],right:points[order[1]]},order,assignment:{source:choice.source,chosenAt:choice.chosenAt},weight,...sides(undersOf(source,n.kind,o.pose!,h.handsUm),order)};
  }
 }
 const preparing=records.preparing(at);
 for(const{grips:g,holds,on}of preparing){const pose=records.pose(g.load,at);if(!pose){errors.push('prepare-load-frame:'+g.load);continue;}const n=records.nodeAt(g.load,at);if(!n){errors.push('prepare-load-node:'+g.load);continue;}
  loads[layerDraws(n)&&n.origin?n.origin:entityId(g.load)]=pose;proven.add(g.load);
  for(const h of holds){const entity=byBody.get(h.body),existing=entity?bodies[entity]:null;if(!entity||existing&&existing.phase!=='souls:released'||ambiguous.has(entity))continue;const choice=records.drawingAssignment(g,h.body,at,false),order=choice?.order;if(!order||!choice){errors.push('prepare-carrier-frame:'+h.body);continue;}const points=h.handsUm.map(p=>worldPoint(pose,p)),release=records.releaseBefore(h.body,at),prior=release&&release.sinceUs+EASE_US>on-EASE_US?release:null,start=Math.max(on-EASE_US,prior?.sinceUs??-Infinity),u=Math.max(0,Math.min(1,(at-start)/(on-start))),blend=u*u*(3-2*u);
   const hands:CarryHands={left:points[order[0]],right:points[order[1]]};let weight=blend,under=undersOf(source,n.kind,pose,h.handsUm);
   if(prior){const oldPose=records.pose(prior.load,at),oldOrder=records.anatomical(prior,h.body),old=prior.holds[0];if(!oldPose||!oldOrder){errors.push('prepare-release-frame:'+h.body);continue;}const oldPoints=old.handsUm.map(p=>worldPoint(oldPose,p)),releaseWeight=Math.max(0,1-(at-prior.sinceUs)/EASE_US);weight=releaseWeight+(1-releaseWeight)*blend;const left=records.nodeAt(prior.load,at),was=left?undersOf(source,left.kind,oldPose,old.handsUm):[null,null],now=under;under=[];for(const i of [0,1])under[order[i]]=underBetween(was[oldOrder[i]],now[order[i]],blend);for(const[side,i]of[['left',0],['right',1]]as const)hands[side]=oldPoints[oldOrder[i]].map((n,k)=>n+(hands[side][k]-n)*blend)as[number,number,number];}
   bodies[entity]={body:h.body,crew:g.crew,load:g.load,grip:h.grip,phase:g.phase,sinceUs:g.sinceUs,hands,order,assignment:{source:choice.source,chosenAt:choice.chosenAt},weight,preparing:true,...sides(under,order)};
  }
 }
 readFrom.set(bodies,{bodies,records,at,byBody,unsure:ambiguous});
 let evidence:CarryPageFrame['evidence']|undefined; // only a check of the page reads it: worked out when it is asked for
 const contactStates=records.contactStates(at);return{at,loads,bodies,observations,preparations:preparing.map(p=>p.grips),contactStates,phaseHistory:Object.fromEntries(contactStates.map(o=>[o.crew,records.phaseHistory(o.crew,at)])),get evidence(){return evidence??=Object.fromEntries([...proven].map(id=>[id,records.evidence(id,at)]));},errors};
}

/** #10147: the load body `body` has its hands on at `at` by the world's record of the holds, for the words of its card (doing.ts
 *  `loadWords`); null for none. The past's records carry no names, so there a thing is called as the live page knows it now, as the label
 *  names the Soul itself. */
export function loadOf(records:RecordedCarry,body:string,at:number,live:RecordedCarry|undefined=current?.recorded):Load|null{
 const g=records.loadsAt(at).get(body),load=g&&records.nodeAt(g.load,at);if(!load)return null;
 const named=(id:string)=>{const n=records.nodeAt(id,at),now=live?.nodes.get(id);return n?.name??n?.placeName??now?.name??now?.placeName??null;};
 const run=records.nodeAt(g.crew,at)?.partOf,on=run&&records.nodeAt(run,at)?.parent,site=on&&records.nodeAt(on,at);
 return{what:thingWords(named(g.load),load.kind),with:g.holds.filter(h=>h.body!==body).map(h=>nameOf(h.body,{name:named(h.body)})),site:site?thingWords(named(site.id),site.kind):null};
}
/** The same of a past moment, by the page's entity id and the past's own record of the holds; null where it has none. */
export function pastLoad(past:{carry(at:number):{parts:CarriedParts;bodies:ReadonlyMap<string,string>}|null}|null,entity:string,at:number):Load|null{
 const w=past?.carry(at),held=w?.parts.recorded.loadsAt(at);if(!w||!held?.size)return null;
 let of=heldAs.get(held);if(!of)heldAs.set(held,of=new Map([...held.keys()].map(b=>[w.bodies.get(b),b])));
 const body=of.get(entity);return body?loadOf(w.parts.recorded,body,at):null;
}
/** Those with a load at a moment by their entity ids, made once with the answer of `loadsAt` it is read from. */
const heldAs=new WeakMap<object,Map<string|undefined,string>>();

export function carryOwnerBetween(entity:string,fromSeconds:number,toSeconds:number,byBody:ReadonlyMap<string,string>,source:CarriedParts|null=current){if(!source)return false;for(const[body,id]of byBody)if(id===entity)return source.recorded.ownedBetween(body,Math.round(fromSeconds*1e6),Math.round(toSeconds*1e6));return false;}
/** #12105: the things in Souls' hands at a moment, by the ids the page draws them under. */
export function heldLoads(at:number,source:CarriedParts|null=current):string[]{
 if(!source)return[];return[...new Set([...source.recorded.loadsAt(at).values()].map(g=>g.load))].flatMap(id=>{const n=source.recorded.nodeAt(id,at);return n?[layerDraws(n)&&n.origin?n.origin:entityId(id)]:[];});
}
