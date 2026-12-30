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
/** One approved stroke, one bounce. Endpoints use the same racket centre as the pose.
 * A new observation never launches a shot from the current turn alone. */
export function flightAt(a:SampledEntity,b:SampledEntity,seconds:number):[number,number,number]|null{
 const total=1.5, bounce=1.04;
 if(!Number.isFinite(seconds)||seconds<0||seconds>total)return null;
 const u=seconds/total, start=impact(a), end=impact(b), floor=(a.p[1]+b.p[1])/2+.075;
 const down=seconds<=bounce, t=down?seconds:seconds-bounce, span=down?bounce:total-bounce;
 const y0=down?start[1]:floor, y1=down?floor:end[1];
 return [start[0]+(end[0]-start[0])*u,y0+(y1-y0)*t/span+4.905*t*(span-t),start[2]+(end[2]-start[2])*u];
}
/** During the next backswing, finish only the previous recorded flight.
 * Do not bridge a pause or draw a second ball. No future frames are needed. */
export function exchangeAt(hitter:SampledEntity,receiver:SampledEntity,now:number){
 const shot=hitter.state.exchange as Strike, other=receiver.state.exchange as Strike;
 if(shot.contact===null || !Number.isFinite(shot.contact))return null;
 const elapsed=(now-shot.contact)/1e6;
 // A short exchange takes 1.75 s at practice pace. Draw one complete arc
 // even if nobody responds. Never repeat the flight to cover a long pause.
 const pace=1.5/1.75;
 if(elapsed>=0)return flightAt(hitter,receiver,elapsed*pace);
 if(typeof other.arriving!=='number'||elapsed<-.55)return null;
 const atCommit=((shot.contact-other.arriving)/1e6-.55)*pace;
 if(atCommit<=0||atCommit>=1.5)return null;
 return flightAt(receiver,hitter,1.5+(1.5-atCommit)*elapsed/.55);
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
