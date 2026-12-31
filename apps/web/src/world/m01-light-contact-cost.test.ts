// M01 (Soul Actions maintenance): unrelated world edits keep the 2 Hz lamp-pool gate, a lamp switch still repaints on
// its own frame, halos refresh from known publishers without a scene walk, and a held door leaf is written only when its
// depicted angle changes.
import test from 'node:test';import assert from 'node:assert/strict';import * as THREE from 'three';import {registerHooks} from 'node:module';
import {WorldModel,coreLibrary,applyBatch} from '@souls/world-compiler';
import {GodWorldLiving} from '../light/world-env.ts';
import {handActuatorFrame,HAND_OPEN_ANGLE,HAND_REACH_SECONDS,type HandActuatorMotion} from '../people/social/hand-actuator.ts';

async function fixture(){
 (globalThis as {location?:unknown}).location??=new URL('http://offline.invalid/w/fixture');
 const index=new URL('../gen-mesh/index.ts',import.meta.url).href;
 const hook=registerHooks({load(url,ctx,next){return url===index?{format:'module',shortCircuit:true,source:"export {meshFor} from './registry.ts';"}:next(url,ctx);}});
 const {WorldEntityLayer}=await import('./WorldEntityLayer.ts').finally(()=>hook.deregister());await import('../gen-mesh/kit.mesh.ts');
 const model=new WorldModel({constants:{ground:'land',extent:350},seed:'m01'});model.library=coreLibrary();
 const r=applyBatch(model,{ops:[{op:'place',def:'core/floor-lamp@2',name:'lamp',p:[3,0]},{op:'place',def:'core/door@2',name:'door',p:[-3,0]}]},'god',1);assert.equal(r.result.accepted,true,JSON.stringify(r.result));
 const layer=new WorldEntityLayer(p=>p),inner=layer as unknown as {model:WorldModel;draw:(e:unknown,ease:boolean)=>void;drawn:Map<string,{obj:THREE.Object3D}>;now:number};inner.model=model;layer.active=true;(layer as unknown as {seq:number}).seq=0;inner.now=1000;
 const lamp=model.get('lamp')!,door=model.get('door')!;inner.draw(lamp,false);inner.draw(door,false);
 const living=new GodWorldLiving(layer);living.update(1000,0);
 const diff=(seq:number,e:typeof lamp,state:Record<string,unknown>)=>({type:'edge',kind:'world-diff',seq,by:'god',diff:{upserts:[{...e,state:{...e.state,...state}}],removes:[],defs:[],tiles:[]}});
 return {model,layer,inner,lamp,door,living,diff};
}

test('M01: unrelated edits wait for the 2 Hz pool gate; a lamp switch still repaints on the same frame',async()=>{
 const f=await fixture();const scans=f.living.scans,lightSeq=f.layer.lightSeq;assert.equal(f.living.lights,1);
 for(let i=1;i<=5;i++){f.layer.applyEdge([f.diff(i,f.door,{open:i%2===1})]);f.living.update(1000+i*16,0);}
 assert.equal(f.layer.lightSeq,lightSeq,'a door edit is not lamp-relevant');assert.equal(f.living.scans,scans,'five unrelated edits inside 500 ms: no full entity scan');
 f.living.update(1600,0);assert.equal(f.living.scans,scans+1,'the gated scan still follows unrelated edits (main behaviour)');
 f.layer.applyEdge([f.diff(6,f.lamp,{on:false})]);assert.equal(f.layer.lightSeq,lightSeq+1);
 f.living.update(1616,0);assert.equal(f.living.scans,scans+2,'lamp switch: immediate scan');assert.equal(f.living.lights,0,'pool gone on that frame');
 f.living.dispose();
});

test('M01: a held leaf is written only when its depicted angle changes, and ends at the swing angle',async()=>{
 const f=await fixture(),stats=f.layer.stats,leaf=()=>f.inner.drawn.get(f.door.id)!.obj.getObjectByName('role:door')!;
 const m:HandActuatorMotion={target:f.door.id,at:[-3,1,0],startTick:100,opening:{hinge:[-3.5,0,0],yaw:0,radius:.88,height:2.1,handleY:1.04,from:0,to:HAND_OPEN_ANGLE,side:1,bodyPolicy:'door-natural-v2'}};
 const entities={a:{state:{handActuator:m}},b:{state:{}}},w0=stats.leafWrites;
 f.layer.drawHandActuators(entities,100,.05);f.layer.drawHandActuators(entities,100,.05);assert.equal(stats.leafWrites-w0,1,'same depicted tick twice: one write');
 for(let t=101;t<100+HAND_REACH_SECONDS/.05;t++)f.layer.drawHandActuators(entities,t,.05);assert.equal(stats.leafWrites-w0,1,'reach: the leaf has not moved, no writes');
 let writes=stats.leafWrites,t=113;for(;t<200;t++){const before=handActuatorFrame(m,(t-1-100)*.05).angle,now=handActuatorFrame(m,(t-100)*.05).angle;f.layer.drawHandActuators(entities,t,.05);assert.equal(stats.leafWrites-writes,now===before?0:1);writes=stats.leafWrites;assert.equal(leaf().rotation.y,now);}
 assert.ok(Math.abs(leaf().rotation.y-HAND_OPEN_ANGLE)<1e-9,'release/idle keep the opened angle');
 f.inner.draw({...f.door,state:{...f.door.state,open:true}},false);f.layer.drawHandActuators(entities,t,.05);assert.ok(Math.abs(leaf().rotation.y-HAND_OPEN_ANGLE)<1e-9,'a redrawn leaf gets the depicted angle');
 f.living.dispose();
});

test('M01: a switched publisher refreshes halos without walking the scene; a detached one still triggers a full collect',async()=>{
 (globalThis as {location?:unknown}).location??=new URL('http://offline.invalid/w/fixture');const {createWorldAtmosphere}=await import('../light/WorldAtmosphere.ts');
 const scene=new THREE.Scene(),camera=new THREE.PerspectiveCamera(),source=new THREE.Group(),other=new THREE.Group();
 source.userData.edenLightSources=[[0,0,0,'lamp',1],[3,0,0,'lamp',1]];other.userData.edenLightSources=[[9,0,0,'lamp',1]];scene.add(source,other);
 for(let i=0;i<500;i++)scene.add(new THREE.Object3D());
 const atmosphere=createWorldAtmosphere(scene),frame=(seconds:number)=>atmosphere.update({seconds,dt:1/30,clock:'2026-10-15T21:00:00',daylight:0,camera,eden:true,profile:'world',reducedMotion:true});
 try{
  frame(0);const halos=scene.getObjectByName('atmosphere: lamp glow') as THREE.InstancedMesh,collects=atmosphere.inspect().lightCollects,refreshes=atmosphere.inspect().lightRefreshes;assert.equal(halos.count,3);
  source.userData.edenLightSources=[[0,0,0,'lamp',1]];frame(.01);assert.equal(halos.count,2);
  assert.equal(atmosphere.inspect().lightCollects,collects,'no scene walk for a switch');assert.equal(atmosphere.inspect().lightRefreshes,refreshes+1);
  frame(.02);assert.equal(atmosphere.inspect().lightRefreshes,refreshes+1,'unchanged frames do nothing');
  other.removeFromParent();frame(.03);assert.equal(halos.count,1);assert.equal(atmosphere.inspect().lightCollects,collects+1,'a detached publisher: full collect');
 }finally{atmosphere.dispose();}
});

test('#10372: looking back, a lamp put out since is lit, lights the ground then and there, and a door shut since stands open; today is as it was, with nothing built again',async()=>{
 const f=await fixture(),q=[1,0,0,0] as [number,number,number,number],glow=(o:THREE.Object3D)=>{let g=0;o.traverse(x=>{const m=(x as THREE.Mesh).material as THREE.MeshStandardMaterial|undefined;if(m?.emissive&&x.visible)g=Math.max(g,m.emissiveIntensity*Math.max(m.emissive.r,m.emissive.g,m.emissive.b));});return g;};
 f.layer.applyEdge([f.diff(1,f.lamp,{on:false})]);f.living.update(1016,0);assert.equal(f.living.lights,0,'today it is out');
 const lampToday=f.inner.drawn.get(f.lamp.id)!.obj,doorToday=f.inner.drawn.get(f.door.id)!.obj,seq=f.layer.lightSeq;
 const lit={...f.model.get('lamp')!,state:{on:true}} as typeof f.lamp,open={...f.model.get('door')!,state:{open:true}} as typeof f.door;
 const lamp=f.layer.pictureThen({e:lit,defs:[]})!,door=f.layer.pictureThen({e:open,defs:[]})!;assert.ok(lamp&&door);
 let leaf:THREE.Object3D|null=null;door.object.traverse(o=>{if(o.userData.role==='door')leaf=o;});assert.ok(Math.abs(leaf!.rotation.y)>1,'its leaf stands open');
 const then={[f.lamp.id]:{pose:null},[`${f.lamp.id}@then`]:{pose:{p:[3,0,0] as [number,number,number],q},made:lamp,e:lit,inPlaceOf:f.lamp.id},[f.door.id]:{pose:null},[`${f.door.id}@then`]:{pose:{p:[-3,0,0] as [number,number,number],q},made:door,e:open,inPlaceOf:f.door.id}};
 f.layer.pastThings(then);assert.equal(f.layer.lightSeq,seq+1);f.living.update(1032,0);assert.equal(f.living.lights,1,'its light is on the ground on that frame');
 assert.deepEqual([lamp.object.visible,door.object.visible],[true,true]);assert.ok(glow(lamp.object)>0,'its shade glows');
 const scans=f.living.scans;for(let i=0;i<10;i++){f.layer.pastThings(then);f.living.update(1040+i,0);}assert.equal(f.living.scans,scans,'nothing is read again while nothing changes');
 // it stood elsewhere: so does its light
 f.layer.pastThings({...then,[`${f.lamp.id}@then`]:{pose:{p:[20,0,5],q},made:lamp,e:lit}});const c=[...f.layer.lightCandidates()!].filter(e=>e.id.startsWith(f.lamp.id));assert.deepEqual(c.map(e=>[e.id,e.p,e.state?.on]),[[`${f.lamp.id}@then`,[20,0,5],true]]);
 f.layer.pastThings();f.living.update(1100,0);assert.equal(f.living.lights,0,'today it is out again');
 assert.equal(f.inner.drawn.get(f.lamp.id)!.obj,lampToday);assert.equal(f.inner.drawn.get(f.door.id)!.obj,doorToday);assert.deepEqual([lamp.object.parent,door.object.parent],[null,null]);
 lamp.dispose();door.dispose();f.living.dispose();
});

test('#11482: on a page that has long been open, the sky has the palette of the moment looked back to in its first frame, and today\'s again in the present',async()=>{
 const f=await fixture(),{createWorldAtmosphere}=await import('../light/WorldAtmosphere.ts');(f.model.state as {sky:object}).sky={palette:'eden-summer'};
 const scene=new THREE.Scene();scene.background=new THREE.Color('#9fc4e8');scene.add(new THREE.DirectionalLight(),new THREE.HemisphereLight(),f.living.group);
 const camera=new THREE.PerspectiveCamera(),atmosphere=createWorldAtmosphere(scene);let s=0;
 const frame=(then:string|null)=>{s+=.05;f.living.update(2000+s*1000,1,false,then);atmosphere.update({seconds:s,dt:.05,daylight:1,camera,eden:true,reducedMotion:false,clock:'2026-06-21T12:00:00-07:00',profile:'world',weather:{kind:'clear',clouds:0,rain:0,wind:0,fog:0} as never,indoors:()=>false});
  return (scene.userData.skyNow as()=>Record<string,{value:THREE.Color}>)().uZenith.value.getHexString();};
 try{
  while(s<60)frame(null);const today=frame(null),then=frame('mars-desert');assert.notEqual(then,today,'in one frame');
  for(let i=0;i<20;i++)assert.equal(frame('mars-desert'),then);
  assert.equal(frame(null),today,'and back in one');
 }finally{atmosphere.dispose();f.living.dispose();}
});
