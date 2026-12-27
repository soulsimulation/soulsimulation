// The old page samples this public recording at its depicted body clock, once per render (never at wall time).
import type {CarriedParts} from './take-parts.ts';
import {entityId} from './entity-id.ts';
import {layerDraws} from './layer-draws.ts';
import {worldPoint,type NativePose,type DrawingAssignment} from './recorded-carry.ts';
import {nameOf,thingWords,type Load} from './doing.ts';
import {setCarryHeading} from './carry-heading.ts';
import type {CarryObservation,RecordedCarry} from './recorded-carry.ts';
import type {CarryGrips} from './source/carry-record.ts';
import type {NodeRec} from './source/source.ts';
export type CarryHands={left:[number,number,number];right:[number,number,number]};
// assignment describes the adapter's unlabelled-pair drawing choice, never a native left/right fact.
export type NativeCarryBody={body:string;crew:string;load:string;grip:string;phase:string;sinceUs:number;untilUs?:number;hands:CarryHands;order:[number,number];weight:number;assignment:Omit<DrawingAssignment,'order'>;preparing?:boolean};
export type CarryPageFrame={at:number;loads:Record<string,NativePose>;bodies:Record<string,NativeCarryBody>;observations:CarryObservation[];preparations:CarryGrips[];contactStates:ReturnType<CarriedParts['recorded']['contactStates']>;phaseHistory:Record<string,CarryGrips[]>;evidence:Record<string,ReturnType<CarriedParts['recorded']['evidence']>>;errors:string[]};
/** #6499: what a page's `bodies` were read from, for who draws them and needs more of the record than the holds of that moment (stoop.ts). */
export type CarriersRead={bodies:Record<string,NativeCarryBody>;records:CarriedParts['recorded'];at:number;byBody:ReadonlyMap<string,string>;unsure:ReadonlySet<string>};
const readFrom=new WeakMap<object,CarriersRead>();
export const carriersFrom=(bodies:object)=>readFrom.get(bodies);
let current:CarriedParts|null=null;
let bodies:ReadonlyMap<string,string>=new Map();
export const setNativeBodyEntities=(map:ReadonlyMap<string,string>)=>{bodies=map;};
export const nativeBodyEntities=()=>bodies;
export const setCarryPage=(parts:CarriedParts|null)=>{if(current!==parts){current?.recorded.resetDrawingAssignments();parts?.recorded.resetDrawingAssignments();}current=parts;setCarryHeading(parts?carrySays:null,()=>new Set([...bodies].flatMap(([body,entity])=>parts?.recorded.ownedBetween(body,-Infinity,Infinity)?[entity]:[])));};
/** carry-heading.ts: the heading (atan2(dz, dx), as bridge.ts reads a turn) the world has the body drawn as
 *  `entity` turned to at `at` µs while it is in an unreleased native hold, or has let go and not stepped away, else null. The live take only: a replayed past
 *  builds its chunks in the history worker, which has no carry feed, so its carriers still face their travel. */
export function carryHeadingAt(entity:string,at:number,byBody:ReadonlyMap<string,string>=bodies,source:CarriedParts|null=current):number|null{
 return source?headingOf(source,source.recorded.facing(at,b=>byBody.get(b)===entity),at):null;}
const headingOf=(source:CarriedParts,body:string|null,at:number)=>{const pose=body?source.recorded.pose(body,at):null;return pose?-2*Math.atan2(pose.q[2],pose.q[0]):null;};
/** The same, and whether it still holds: from the moment it lets go the page turns it as any body that stands (#9733). */
const carrySays=(entity:string,at:number)=>{const held=current!.recorded.holder(at,b=>bodies.get(b)===entity);if(held)return headingOf(current!,held,at);
 const stands=carryHeadingAt(entity,at);return stands===null?null:{stands};};
/** #11169: whether a thing goes on a course of its own (a boat, a cart somebody drives), or stands in or on one that does: the page
 *  draws it where the course has it (bridge.ts `things`), not where its record last put it down. Not what a body in it holds. */
const isBody=(n:NodeRec)=>!!n.soul||/:(body|humanoid)(@|$)/.test(n.kind);
function goesAlong(records:RecordedCarry,n:NodeRec,at:number,held:ReadonlySet<string>){let goes=false;for(let on:NodeRec|null=n,k=0;on&&k<32;k++){if(isBody(on)||held.has(on.id))return false;goes||=!!on.course;on=on.parent===null?null:records.nodeAt(on.parent,at);}return goes;}
export function carryPageAt(at:number,byBody:ReadonlyMap<string,string>,source:CarriedParts|null=current):CarryPageFrame|null{
 if(!source)return null;const records=source.recorded,loads:Record<string,NativePose>={},bodies:Record<string,NativeCarryBody>={},observations=records.observations(at),errors:string[]=[],evidence:CarryPageFrame['evidence']={},ambiguous=new Set<string>();
 if(records.error)errors.push('carry-record:'+records.error);
 // Static construction parts keep their recorded quaternion too; the actual furnished piece path stays untouched.
 const held=new Set(observations.filter(o=>o.grips.phase!=='souls:released').map(o=>o.grips.load));
 for(const n of records.loadNodesAt(at,held)){const id=n.id;
  if(isBody(n)||goesAlong(records,n,at,held))continue;
  const pose=records.pose(id,at);if(pose){loads[layerDraws(n)&&n.origin?n.origin:entityId(id)]=pose;evidence[id]=records.evidence(id,at);}
 }
 const depicted=[...observations,...records.retiring(at).map(grips=>({grips,members:null,pose:records.pose(grips.load,at),at}))];
 for(const o of depicted.sort((a,b)=>Number(a.grips.phase==='souls:released')-Number(b.grips.phase==='souls:released'))){const g=o.grips;if(!o.pose){errors.push('load-frame:'+g.load);continue;}
  const n=records.nodeAt(g.load,at);if(!n){errors.push('load-node:'+g.load);continue;}if(g.phase==='souls:released'&&goesAlong(records,n,at,held))continue;loads[layerDraws(n)&&n.origin?n.origin:entityId(g.load)]=o.pose;
  const released=g.phase==='souls:released';
  if(!released&&!o.members){errors.push('crew-members:'+g.crew);continue;}
  if(!released&&(o.members!.length!==g.holds.length||o.members!.some(m=>!g.holds.some(h=>h.body===m.body))))errors.push('crew-contacts:'+g.crew);
  if(!released&&g.untilUs!==undefined&&at>=g.untilUs){for(const h of g.holds)records.drawingAssignment(g,h.body,at);errors.push('expired-phase:'+g.crew);continue;}
  const weight=released?Math.max(0,1-(at-g.sinceUs)/300000):1;
  evidence[g.load]=records.evidence(g.load,at);
  if(!weight)continue;
  for(const h of g.holds){const entity=byBody.get(h.body),choice=entity?records.drawingAssignment(g,h.body,at):null,order=choice?.order;if(!entity||!order||!choice){errors.push('carrier-frame:'+h.body);continue;}
   if(!released&&!o.members?.some(m=>m.body===h.body)){errors.push('carrier-membership:'+h.body);continue;}
   const points=h.handsUm.map(p=>worldPoint(o.pose!,p));
   if(ambiguous.has(entity)||released&&bodies[entity])continue;
   if(bodies[entity]){errors.push('ambiguous-carrier:'+h.body);delete bodies[entity];ambiguous.add(entity);continue;}
   bodies[entity]={body:h.body,crew:g.crew,load:g.load,grip:h.grip,phase:g.phase,sinceUs:g.sinceUs,...(g.untilUs!==undefined?{untilUs:g.untilUs}:{}),hands:{left:points[order[0]],right:points[order[1]]},order,assignment:{source:choice.source,chosenAt:choice.chosenAt},weight};
  }
 }
 const preparing=records.preparing(at);
 for(const{grips:g,holds}of preparing){const pose=records.pose(g.load,at);if(!pose){errors.push('prepare-load-frame:'+g.load);continue;}const n=records.nodeAt(g.load,at);if(!n){errors.push('prepare-load-node:'+g.load);continue;}
  loads[layerDraws(n)&&n.origin?n.origin:entityId(g.load)]=pose;evidence[g.load]=records.evidence(g.load,at);
  for(const h of holds){const entity=byBody.get(h.body),existing=entity?bodies[entity]:null;if(!entity||existing&&existing.phase!=='souls:released'||ambiguous.has(entity))continue;const choice=records.drawingAssignment(g,h.body,at,false),order=choice?.order;if(!order||!choice){errors.push('prepare-carrier-frame:'+h.body);continue;}const points=h.handsUm.map(p=>worldPoint(pose,p)),release=records.releaseBefore(h.body,at),prior=release&&release.sinceUs+300000>g.sinceUs-300000?release:null,start=Math.max(g.sinceUs-300000,prior?.sinceUs??-Infinity),u=Math.max(0,Math.min(1,(at-start)/(g.sinceUs-start))),blend=u*u*(3-2*u);
   const hands:CarryHands={left:points[order[0]],right:points[order[1]]};let weight=blend;
   if(prior){const oldPose=records.pose(prior.load,at),oldOrder=records.anatomical(prior,h.body),old=prior.holds[0];if(!oldPose||!oldOrder){errors.push('prepare-release-frame:'+h.body);continue;}const oldPoints=old.handsUm.map(p=>worldPoint(oldPose,p)),releaseWeight=Math.max(0,1-(at-prior.sinceUs)/300000);weight=releaseWeight+(1-releaseWeight)*blend;for(const[side,i]of[['left',0],['right',1]]as const)hands[side]=oldPoints[oldOrder[i]].map((n,k)=>n+(hands[side][k]-n)*blend)as[number,number,number];}
   bodies[entity]={body:h.body,crew:g.crew,load:g.load,grip:h.grip,phase:g.phase,sinceUs:g.sinceUs,hands,order,assignment:{source:choice.source,chosenAt:choice.chosenAt},weight,preparing:true};
  }
 }
 readFrom.set(bodies,{bodies,records,at,byBody,unsure:ambiguous});
 const contactStates=records.contactStates(at);return{at,loads,bodies,observations,preparations:preparing.map(p=>p.grips),contactStates,phaseHistory:Object.fromEntries(contactStates.map(o=>[o.crew,records.phaseHistory(o.crew,at)])),evidence,errors};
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
