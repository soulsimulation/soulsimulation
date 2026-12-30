import * as THREE from 'three';
import { STROKE_CONTACT } from '../../../mars/viewer/app/engine-view/stroke-contact.ts';
import { DT } from './v2-engine/tick.ts';
import {recordedGameObjects,recordedJuggles} from '../../../mars/viewer/app/engine-view/recorded-games.ts';
import type {SampledEntity} from '../../../mars/viewer/engine/take/replay.ts';
type Strike = {host:string; count:number; ready:boolean; contact:number|null; arriving:number|null};
const impact=(p:SampledEntity) => {
 const [f,h,r]=STROKE_CONTACT, c=Math.cos(p.yaw), s=Math.sin(p.yaw);
 return [p.p[0]+f*c-r*s,p.p[1]+h,p.p[2]+f*s+r*c];
};
/** #12279: a leg of a rally, in seconds from its hit. Nobody knows how long it will be: the next stroke is on record only `ANSWER` before its
 *  hit. So the ball flies evenly for as long as an answer usually takes, and after that hops and rolls on at `SLOW`, never standing in the air. */
export const SLOW=1.5; // m/s over the ground: the least between two hits up to 3.5 s apart, set before the rest
const ANSWER=.55, EVEN=1.95, LATEST=3.5-ANSWER, STOPS=1.4, LIES=6, HOPS=[0,1.5,EVEN,2.2,2.36], PULL=3.6, BALL=.075;
/** A leg as long as nobody has answered it: [the way it has gone, 0 to 1 at the strings opposite, its height over the floor]. */
function openLeg(length:number,from:number,s:number):[number,number]{
 const slow=Math.min(SLOW,length/LATEST), even=(length-slow*(LATEST+ANSWER-EVEN))/EVEN;
 const late=Math.max(0,s-LATEST), rolls=Math.min(late,STOPS);
 const way=even*Math.min(s,EVEN)+slow*(Math.max(0,Math.min(s,LATEST)-EVEN)+rolls-rolls*rolls/(2*STOPS));
 const n=HOPS.findIndex((_,i)=>i<HOPS.length-1&&s<HOPS[i+1]);
 if(n<0)return [way/length,BALL];
 const t=s-HOPS[n], span=HOPS[n+1]-HOPS[n];
 return [way/length,(n?BALL:from+(BALL-from)*t/span)+PULL*t*(span-t)];
}
/** Where the ball of one leg is `s` seconds after `a` hit it towards `b`, null when there is none. `answered`: b's own hit, in seconds after
 *  a's, once it is on record: the ball then goes evenly to the strings, with one bounce on the way. */
export function flightAt(a:SampledEntity,b:SampledEntity,s:number,answered?:number):[number,number,number]|null{
 if(!Number.isFinite(s)||s<0||s>(answered??LIES))return null;
 const start=impact(a), end=impact(b), floor=(a.p[1]+b.p[1])/2, length=Math.hypot(end[0]-start[0],end[2]-start[2]), up=start[1]-floor;
 const put=(u:number,h:number):[number,number,number]=>[start[0]+(end[0]-start[0])*u,floor+h,start[2]+(end[2]-start[2])*u];
 const known=answered===undefined?Infinity:Math.max(0,answered-ANSWER);
 if(s<=known)return put(...openLeg(length,up,s));
 const [u,h]=openLeg(length,up,known), left=answered!-known, t=s-known;
 // where it comes down before the strings: at the place of its first bounce, or a third of the way that is left
 const first=openLeg(length,up,HOPS[1])[0], down=u<first?(first-u)/(1-u)*left:left/3, falls=t<=down;
 const x=falls?t:t-down, span=falls?down:left-down, from=falls?h:BALL, to=falls?BALL:end[1]-floor;
 return put(u+(1-u)*t/left,from+(to-from)*x/span+PULL*x*(span-x));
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
