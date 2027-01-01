import * as THREE from 'three';
import { STROKE_CONTACT } from '../people/stroke-contact.ts';
import { DT } from '../v2-engine/tick.ts';
import {recordedGameObjects,recordedJuggles} from './recorded-games.ts';
import type {SampledEntity} from '../replay/take/replay.ts';
type Strike = {host:string; count:number; ready:boolean; contact:number|null; arriving:number|null};
const impact=(p:SampledEntity) => {
 const [f,h,r]=STROKE_CONTACT, c=Math.cos(p.yaw), s=Math.sin(p.yaw);
 return [p.p[0]+f*c-r*s,p.p[1]+h,p.p[2]+f*s+r*c];
};
/** A stroke is recorded 550 ms before contact and may reach a take one tick later.
 * Both views use the same flight until then, including any bounce already seen. */
export const SLOW=1.5;
const ANSWER=.55, LEAD=ANSWER-DT, LONG_RETURN=3.5, LATEST=LONG_RETURN-LEAD, STOPS=1.4, LIES=6;
const BOUNCE=1.5, BALL=.075, REBOUND=2.3, RISE=.98;
const CRUISE=1.95, FIRST_RETURN=1.75, EARLIEST=FIRST_RETURN-LEAD, MAX_SPEED=17;
// On the wider court the fast stretch must leave at most 8.4 m for the earliest half-second answer.
// That keeps the distance between pictures below 30 cm at 60 Hz, including height changes.
// Trade cruise speed for rolling speed gradually, preserving distance either side of the transition.
function travel(length:number,s:number){
 const slow=Math.min(SLOW,length/LONG_RETURN);
 const even=Math.max((length-slow*(LONG_RETURN-CRUISE))/CRUISE,(length-8.4)/EARLIEST);
 const cruise=even>slow?(length-slow*LONG_RETURN)/(even-slow):0;
 const width=Math.max(0,Math.min(.4,cruise-EARLIEST,LATEST-cruise));
 const t=Math.min(s,LATEST), rolls=Math.min(Math.max(0,s-LATEST),STOPS);
 const ramp=width>0?Math.max(0,Math.min(1,(t-cruise+width)/(2*width))):Number(t>=cruise);
 const fast=Math.min(t,cruise+width)-width*ramp*ramp;
 const metres=slow*(t+rolls-rolls*rolls/(2*STOPS))+(even-slow)*fast;
 return {u:metres/length,speed:even+(slow-even)*ramp};
}
function towards(length:number,known:number,s:number,answer:number){
 const {u,speed}=travel(length,known), span=answer-known, f=(s-known)/span;
 const average=(1-u)*length/span;
 // Enter the last half second at the current speed when there is room to recover.
 // The slope of f*(1-f)^2 lies in [-1/3,1]. Leave early volleys and run-outs alone.
 const linear=known<BOUNCE || answer>LONG_RETURN || average<=SLOW || average>=MAX_SPEED;
 const change=linear ? 0 : Math.max(3*(average-MAX_SPEED), Math.min(speed-average,3*(average-SLOW)));
 return u+(1-u)*f+change*span/length*f*(1-f)**2;
}
function height(up:number,s:number){
 if(s<=BOUNCE)return up+(BALL-up)*s/BOUNCE+3.6*s*(BOUNCE-s);
 // One rebound. A missed ball comes down on the run-out and rolls to a stop.
 const t=s-BOUNCE;
 return BALL+Math.max(0,RISE*t*(REBOUND-t));
}
/** The ball at s seconds from the hit. A reply bends only the rest of the current arc towards the racket. */
export function flightAt(a:SampledEntity,b:SampledEntity,s:number,answered?:number):[number,number,number]|null{
 if(!Number.isFinite(s)||s<0||s>(answered??LIES))return null;
 const start=impact(a), end=impact(b), floor=(a.p[1]+b.p[1])/2, length=Math.hypot(end[0]-start[0],end[2]-start[2]), up=start[1]-floor;
 if(!(length>0) || (answered!==undefined && !Number.isFinite(answered)))return null;
 const put=(u:number,h:number):[number,number,number]=>[start[0]+(end[0]-start[0])*u,floor+h,start[2]+(end[2]-start[2])*u];
 const known=answered===undefined?Infinity:Math.max(0,answered-LEAD);
 if(answered===undefined||s<=known)return put(travel(length,s).u,height(up,s));
 const way=towards(length,known,s,answered);
 // The record has contacts but no volley flag. Intercept the first arc for a very early
 // answer. Otherwise allow at least 200 ms for the ball to rise from the shared bounce.
 const join=answered<BOUNCE+.2?known:Math.max(known,BOUNCE);
 if(s<=join)return put(way,height(up,s));
 const h=height(up,join), t=s-join, span=answered-join, target=end[1]-floor;
 const curve=join<BOUNCE ? 1 : Math.max(0,(RISE*(REBOUND-2*(join-BOUNCE))-(target-h)/span)/span);
 return put(way,h+(target-h)*t/span+curve*t*(span-t));
}
/** The leg in the air: the hitter's own once the ball is hit, before that the one that is still arriving (#11834). No future picture is needed. */
export function exchangeAt(hitter:SampledEntity,receiver:SampledEntity,now:number){
 const shot=hitter.state.exchange as Strike, other=receiver.state.exchange as Strike;
 if(shot.contact===null || !Number.isFinite(shot.contact))return null;
 const elapsed=(now-shot.contact)/1e6;
 if(elapsed>=0)return flightAt(hitter,receiver,elapsed);
 if(typeof other.arriving!=='number'||elapsed<-ANSWER)return null;
 return flightAt(receiver,hitter,(now-other.arriving)/1e6,(shot.contact-other.arriving)/1e6);
}
/** One prop per recorded court flight; landed boules persist for exactly the current end. */
export class WorldGames{
 readonly group=new THREE.Group();private meshes=new Map<string,THREE.Mesh>();
 private felt=new THREE.MeshStandardMaterial({color:0xf7ff42,emissive:0x9ab000,emissiveIntensity:.6});
 private ball=new THREE.SphereGeometry(1,16,12);private disc=new THREE.CylinderGeometry(.12,.12,.018,24);
 private materials={frisbee:new THREE.MeshStandardMaterial({color:'#e9712e',roughness:.5}),petanque:new THREE.MeshStandardMaterial({color:'#9ca5ac',metalness:.8,roughness:.3}),volleyball:new THREE.MeshStandardMaterial({color:'#f2eee3',roughness:.7}),jack:new THREE.MeshStandardMaterial({color:'#dfb356',roughness:.7})};
 /** #441: the held sets drawn as flying balls this frame: the entity layer hides these. */
 readonly juggledSets=new Set<string>();
 private juggleMaterial(color?:string){const key='#'+(color??'e2583e').replace(/^#/,'');let m=this.juggleMaterials.get(key);if(!m){m=new THREE.MeshStandardMaterial({color:key,roughness:.6});this.juggleMaterials.set(key,m);}return m;}
 private juggleMaterials=new Map<string,THREE.MeshStandardMaterial>();
 constructor(){this.group.name='recorded-games';}
 update(entities:Readonly<Record<string,SampledEntity>>,tick:number){
  const seen=new Set<string>();for(const obj of recordedGameObjects(entities,tick)){seen.add(obj.key);let mesh=this.meshes.get(obj.key);
   if(!mesh){mesh=new THREE.Mesh(obj.kind==='frisbee'?this.disc:this.ball,this.materials[obj.kind]);mesh.name=obj.key;mesh.castShadow=mesh.receiveShadow=true;mesh.userData.gameKind=obj.kind;this.meshes.set(obj.key,mesh);this.group.add(mesh);}
   const size=obj.kind==='volleyball' ? .105 : obj.kind==='petanque' ? .045 : obj.kind==='jack' ? .025 : 1;mesh.scale.setScalar(size);mesh.position.set(...obj.p);mesh.rotation.set(0,obj.progress*Math.PI*4,obj.kind==='frisbee'&&obj.flight ? .08 : 0);mesh.visible=true;
  }
  const waiting=new Map<string,SampledEntity>(), flying: [SampledEntity,Strike][]=[];
  for(const e of Object.values(entities)){
   const shot=e.state?.exchange as Strike|undefined;
   if(!shot||!shot.host)continue;
   if(shot.ready)waiting.set(shot.host,e);
   else if(typeof shot.contact==='number')flying.push([e,shot]);
  }
  for(const [e,shot] of flying){
   const other=waiting.get(shot.host);
   if(!other||(other.state.exchange as Strike).count!==shot.count)continue;
   const p=exchangeAt(e,other,tick*DT*1e6);
   if(!p)continue;
   const key='exchange:'+shot.host;
   seen.add(key);
   let mesh=this.meshes.get(key);
   if(!mesh){
    mesh=new THREE.Mesh(this.ball,this.felt);
    mesh.name=key;mesh.castShadow=true;mesh.userData.gameKind='exchange';
    this.meshes.set(key,mesh);this.group.add(mesh);
   }
   mesh.scale.setScalar(.077);mesh.position.set(...p);
  }
  const juggles=recordedJuggles(entities,tick);this.juggledSets.clear();for(const id of juggles.sets)this.juggledSets.add(id);
  for(const ball of juggles.balls){seen.add(ball.key);let mesh=this.meshes.get(ball.key);if(!mesh){mesh=new THREE.Mesh(this.ball,this.juggleMaterial(ball.color));mesh.name=ball.key;mesh.castShadow=mesh.receiveShadow=true;mesh.scale.setScalar(.04);this.meshes.set(ball.key,mesh);this.group.add(mesh);}mesh.position.set(...ball.p);}
  for(const [key,mesh] of this.meshes)if(!seen.has(key)){mesh.removeFromParent();this.meshes.delete(key);}
 }
 dispose(){this.group.removeFromParent();this.group.clear();this.meshes.clear();this.ball.dispose();this.disc.dispose();this.felt.dispose();Object.values(this.materials).forEach(m=>m.dispose());this.juggleMaterials.forEach(m=>m.dispose());this.juggleMaterials.clear();}
}
