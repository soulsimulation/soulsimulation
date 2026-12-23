// The old page samples this public recording at its depicted body clock, once per render (never at wall time).
import type {CarriedParts} from './take-parts.ts';
import {entityId} from './entity-id.ts';
import {layerDraws} from './layer-draws.ts';
import {worldPoint,type NativePose,type DrawingAssignment} from './recorded-carry.ts';
import {setCarryHeading} from './carry-heading.ts';
import type {CarryObservation} from './recorded-carry.ts';
import type {CarryGrips} from './source/carry-record.ts';
export type CarryHands={left:[number,number,number];right:[number,number,number]};
/** #6499: a body on its way down to a load it is about to hold, or up from one it let go: where its hands are on the load
 *  (metres), where it stands and how it is turned then (`at`), and s until the hold and since the page knew of it, or s since it let go.
 *  The body needs longer than the hands' 0.3 s for its way, by how far down it is (humans.ts `stoopPosture`). */
type Stand={p:[number,number,number];yaw:number};
export type Stoop={down?:{hands:CarryHands;at:Stand;before:number;known:number};up?:{hands:CarryHands;at:Stand;after:number}};
const STOOP=700000;
// assignment describes the adapter's unlabelled-pair drawing choice, never a native left/right fact.
export type NativeCarryBody={body:string;crew:string;load:string;grip:string;phase:string;sinceUs:number;untilUs?:number;hands:CarryHands;order:[number,number];weight:number;assignment:Omit<DrawingAssignment,'order'>;preparing?:boolean;stoop?:Stoop};
export type CarryPageFrame={at:number;loads:Record<string,NativePose>;bodies:Record<string,NativeCarryBody>;observations:CarryObservation[];preparations:CarryGrips[];contactStates:ReturnType<CarriedParts['recorded']['contactStates']>;phaseHistory:Record<string,CarryGrips[]>;evidence:Record<string,ReturnType<CarriedParts['recorded']['evidence']>>;errors:string[]};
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
export function carryPageAt(at:number,byBody:ReadonlyMap<string,string>,source:CarriedParts|null=current):CarryPageFrame|null{
 if(!source)return null;const records=source.recorded,loads:Record<string,NativePose>={},bodies:Record<string,NativeCarryBody>={},observations=records.observations(at),errors:string[]=[],evidence:CarryPageFrame['evidence']={},ambiguous=new Set<string>();
 if(records.error)errors.push('carry-record:'+records.error);
 // Static construction parts keep their recorded quaternion too; the actual furnished piece path stays untouched.
 for(const n of records.loadNodesAt(at,new Set(observations.map(o=>o.grips.load)))){const id=n.id;
  if(n.soul||/:(body|humanoid)(@|$)/.test(n.kind))continue;
  const pose=records.pose(id,at);if(pose){loads[layerDraws(n)&&n.origin?n.origin:entityId(id)]=pose;evidence[id]=records.evidence(id,at);}
 }
 const depicted=[...observations,...records.retiring(at).map(grips=>({grips,members:null,pose:records.pose(grips.load,at),at}))];
 for(const o of depicted.sort((a,b)=>Number(a.grips.phase==='souls:released')-Number(b.grips.phase==='souls:released'))){const g=o.grips;if(!o.pose){errors.push('load-frame:'+g.load);continue;}
  const n=records.nodeAt(g.load,at);if(!n){errors.push('load-node:'+g.load);continue;}loads[layerDraws(n)&&n.origin?n.origin:entityId(g.load)]=o.pose;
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
 for(const[entity,stoop]of stoopsAt(records,at,byBody,bodies))if(!ambiguous.has(entity)){const b=bodies[entity]??=stoop.waits;b.stoop=stoop.stoop;}
 const contactStates=records.contactStates(at);return{at,loads,bodies,observations,preparations:preparing.map(p=>p.grips),contactStates,phaseHistory:Object.fromEntries(contactStates.map(o=>[o.crew,records.phaseHistory(o.crew,at)])),evidence,errors};
}

/** The ways down and up of the bodies that hold nothing at `at`, by the entity each is drawn as. `waits`: the same body as a
 *  carrier whose hands are not on the load yet, or no longer (weight 0). */
function stoopsAt(records:CarriedParts['recorded'],at:number,byBody:ReadonlyMap<string,string>,held:Record<string,NativeCarryBody>){
 const out=new Map<string,{stoop:Stoop;waits:NativeCarryBody}>();
 const add=(body:string,g:CarryGrips,when:number,loadAt:number,part:(hands:CarryHands,at:Stand)=>Stoop)=>{const entity=byBody.get(body),drawn=entity?held[entity]:undefined;
  if(!entity||drawn&&!drawn.preparing&&drawn.phase!=='souls:released')return;
  const pose=records.pose(g.load,loadAt),person=records.pose(body,when),order=records.anatomical(g,body)??[0,1],hold=g.holds.find(h=>h.body===body);if(!pose||!person||!hold)return;
  const points=hold.handsUm.map(p=>worldPoint(pose,p)),hands={left:points[order[0]],right:points[order[1]]},was=out.get(entity);
  const stoop={...was?.stoop,...part(hands,{p:person.p,yaw:-2*Math.atan2(person.q[2],person.q[0])})};
  out.set(entity,{stoop,waits:was?.waits??{body,crew:g.crew,load:g.load,grip:hold.grip,phase:g.phase,sinceUs:g.sinceUs,hands,order,assignment:{source:'historical-boundary',chosenAt:when},weight:0,preparing:g.phase!=='souls:released'}});};
 for(const{body,start}of records.takingHold(at,STOOP))add(body,start.grips,start.at,at,(hands,stand)=>({down:{hands,at:stand,before:(start.at-at)/1e6,known:(start.at-start.known)/1e6}}));
 for(const{body,grips}of records.lettingGo(at,STOOP))add(body,grips,grips.sinceUs,grips.sinceUs,(hands,stand)=>({up:{hands,at:stand,after:(at-grips.sinceUs)/1e6}}));
 return out;
}

export function carryOwnerBetween(entity:string,fromSeconds:number,toSeconds:number,byBody:ReadonlyMap<string,string>,source:CarriedParts|null=current){if(!source)return false;for(const[body,id]of byBody)if(id===entity)return source.recorded.ownedBetween(body,Math.round(fromSeconds*1e6),Math.round(toSeconds*1e6));return false;}
