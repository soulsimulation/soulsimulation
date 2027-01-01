// #10372, #10371: a picture of the past is taken out of the scene and shown again; what builders let go of when a picture is
// `removed` (a loaded model, a fire, a neon tube) stays with it until it is itself let go of, shown before or not.
import test from 'node:test';import assert from 'node:assert/strict';import * as THREE from 'three';import {registerHooks} from 'node:module';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {WorldModel,coreLibrary,applyBatch,type Entity,type StoredDef} from '@souls/world-compiler';
(globalThis as {location?:unknown}).location??=new URL('http://offline.invalid/w/fixture');
type Q4=[number,number,number,number];type V3=[number,number,number];
const meshes=(o:THREE.Object3D)=>{let n=0;o.traverse(x=>{if((x as THREE.Mesh).isMesh&&(x as THREE.Mesh).geometry?.attributes?.position&&x.name!=='hook')n++;});return n;};
const wait=(ms:number)=>new Promise(r=>setTimeout(r,ms)),cam=new THREE.PerspectiveCamera();
/** What a drawn frame calls: a lazy model asks for its file when its hook is first drawn. */
const draw=(root:THREE.Object3D,frame:number)=>root.traverse(o=>{if(o.onBeforeRender===THREE.Object3D.prototype.onBeforeRender)return;try{o.onBeforeRender({info:{render:{frame}}} as never,null as never,cam,null as never,null as never,null as never);}catch{/* a hook that needs a real renderer */}});
async function layerOf(){
 const index=new URL('../gen-mesh/index.ts',import.meta.url).href;
 const hook=registerHooks({load(url,ctx,next){return url===index?{format:'module',shortCircuit:true,source:"export {meshFor} from './registry.ts';"}:next(url,ctx);}});
 const {WorldEntityLayer}=await import('./WorldEntityLayer.ts').finally(()=>hook.deregister());await import('../gen-mesh/kit.mesh.ts');await import('../gen-mesh/mesh.mesh.ts');
 const model=new WorldModel({constants:{ground:'land',extent:350},seed:'twice'});model.library=coreLibrary();
 const layer=new WorldEntityLayer(p=>p),inner=layer as unknown as {model:WorldModel;now:number;seq:number;thingsGroup:THREE.Object3D;drawn:Map<string,{obj:THREE.Object3D}>;draw(e:Entity,ease:boolean):void};
 inner.model=model;layer.active=true;inner.seq=0;inner.now=1000;new THREE.Scene().add(layer.group);return{layer,inner,model};
}
async function statue(sha:string){
 const {setAssetLoader,loadAsset}=await import('../gen-mesh/gltf-assets.ts');
 const g=new THREE.Group();g.add(new THREE.Mesh(new THREE.BoxGeometry(),new THREE.MeshStandardMaterial()));
 const l=new GLTFLoader();l.loadAsync=async()=>({scene:g,scenes:[g],animations:[],userData:{}}) as never;setAssetLoader(l);await loadAsset(sha);
 return{ref:'x/statue@1',name:'x-statue',hash:sha.slice(0,8),tags:[],size:{box:[1,1,1]},components:{},params:{},slots:[],surfaces:[],parts:[],solids:[],make:{kind:'mesh',asset:sha}} as unknown as StoredDef;
}

test('a statue painted until noon and plain since: ten o\'clock, one o\'clock, ten again and the present show it each time',async()=>{
 const {ThingsPast}=await import('../v2-engine/things-then.ts'),{CreatorKinds}=await import('../v2-engine/creator-kinds.ts');
 const def=await statue('c'.repeat(64)),{layer,inner,model}=await layerOf(),id='e_00000001';model.defs.set('x/statue@1',def);
 const e={id,def:'x/statue@1',in:{parent:'world'},p:[0,0,0],r:0,by:'v2',born:0,v:1} as unknown as Entity;model.entities.set(id,e);inner.draw(e,false);
 const Q=2**30,node=(x:string,kind:string,extra={})=>({id:x,kind,parent:'root',pos:[0,0,0],rot:[Q,0,0,0],slot:null,...extra}),root=node('root','souls:world',{parent:null});
 const paint=node('s.1','x:statue@aa',{origin:id,tint:[['tint:whole',0xff0000]]}),plain=node('s.1','x:statue@aa',{origin:id}),now=new Map([root,plain].map(n=>[n.id,n])) as never,kinds=new CreatorKinds();
 const from={changes:[12],parts:{recorded:{*nodesAt(us:number){yield root;yield us<12?paint:plain;},hasSamples:()=>false}}} as never;
 const past=new ThingsPast(()=>now,()=>kinds);let t=1000;
 const at=async(us:number|null)=>{let out:ReturnType<typeof past.at>={};for(let i=0;i<60;i++){t+=20;out=past.at(us,layer,us===null?null:from);layer.pastThings(out);layer.update(.02,t);draw(inner.thingsGroup,i);await wait(2);}
  const p=out[`${id}@then`]?.made?.object,d=inner.drawn.get(id)!.obj;return{today:d.visible?meshes(d):0,picture:p?.parent&&p.visible?meshes(p):0};};
 const today={today:1,picture:0},then={today:0,picture:1};
 assert.deepEqual([await at(null),await at(10),await at(13),await at(10),await at(null),await at(10)],[today,then,today,then,today,then]);layer.dispose();
});

test('a fire of the past burns as often as it is shown, and is let go of once, shown or not',async()=>{
 const {layer,model}=await layerOf(),{flameStats}=await import('../fx/flames.ts'),before=flameStats.mounted;
 assert.equal(applyBatch(model,{ops:[{op:'place',def:'core/campfire@1',name:'fire',p:[3,0]}]},'god',1).result.accepted,true);
 const e={...model.get('fire')!,state:{on:true,lit:true}} as Entity,made=layer.pictureThen({e,defs:[]})!;assert.equal(flameStats.mounted,before+1);
 const then={[`${e.id}@then`]:{pose:{p:[3,0,0] as V3,q:[1,0,0,0] as Q4},made,e}};
 for(let i=0;i<3;i++){layer.pastThings(then);assert.ok(made.object.parent);layer.pastThings({});assert.equal(made.object.parent,null);assert.equal(flameStats.mounted,before+1,'it burns on, out of the scene');}
 made.dispose();assert.equal(flameStats.mounted,before);
 layer.pictureThen({e,defs:[]})!.dispose();assert.equal(flameStats.mounted,before,'made and never shown');layer.dispose();
});

test('a picture leaves what the page remembers of today\'s thing alone: a fire that burns now does not catch again after a look back at it out',async()=>{
 const {layer,inner,model}=await layerOf();
 applyBatch(model,{ops:[{op:'place',def:'core/campfire@1',name:'fire',p:[3,0]}]},'god',1);
 const fire=model.get('fire')!,def=model.resolvedDef(fire.def)!;model.defs.set('x/fire@1',{...def,ref:'x/fire@1',tags:[...def.tags,'hand-operated']} as StoredDef); // one a hand lights
 const lit={...fire,def:'x/fire@1',state:{on:true,lit:true}} as Entity,out={...lit,state:{on:false,lit:false}} as Entity;
 // a fire that catches hides the flames it was built with at once and grows its own
 const catches=(e:Entity)=>{const d=inner.drawn.get(e.id);if(d){d.obj.removeFromParent();inner.drawn.delete(e.id);}inner.draw(e,false);let hidden=0;inner.drawn.get(e.id)!.obj.traverse(o=>{if((o as THREE.Mesh).isMesh&&!o.visible)hidden++;});return hidden;};
 catches(lit);const steady=catches(lit);
 layer.pictureThen({e:out,defs:[]})!.dispose();assert.equal(catches(lit),steady);
 catches(out);assert.ok(catches(lit)>steady,'one lit by hand does');layer.dispose();
});

test('the shapes only a picture had are thrown away with it; those drawn today stay',async()=>{
 const {layer,inner,model}=await layerOf(),{registerMesh}=await import('../gen-mesh/registry.ts'),shared=new THREE.BoxGeometry(),material=new THREE.MeshStandardMaterial();let live=0,wrong=0;
 shared.addEventListener('dispose',()=>{wrong++;});
 // a building, a sign, a stretched thing: shapes of its own, and some that all of its kind have
 registerMesh({gen:'tag:test-own',build(){const g=new THREE.Group(),own=new THREE.BoxGeometry();live++;own.addEventListener('dispose',()=>{live--;});g.add(new THREE.Mesh(shared,material),new THREE.Mesh(own,material));return g;}});
 model.defs.set('x/sign@1',{ref:'x/sign@1',name:'x-sign',hash:'h',tags:['test-own'],size:{box:[1,1,1]},components:{},params:{},slots:[],surfaces:[],parts:[],solids:[],make:model.resolvedDef('core/bench@1')!.make} as unknown as StoredDef);
 const e={id:'e_00000002',def:'x/sign@1',in:{parent:'world'},p:[8,0,0],r:0,by:'v2',born:0,v:1} as unknown as Entity;model.entities.set(e.id,e);inner.draw(e,false);assert.equal(live,1);
 for(let i=0;i<20;i++){const made=layer.pictureThen({e,defs:[]})!;layer.pastThings({[`${e.id}@then`]:{pose:{p:[8,0,0] as V3,q:[1,0,0,0] as Q4},made,e}});assert.equal(live,2);made.dispose();layer.pastThings({});assert.equal(live,1,'after each look back only today\'s');}
 assert.equal(wrong,0,'what today\'s is drawn with is not thrown away');layer.dispose();
});

test('a car whose lamps were lit then is shown with them lit, and one that was dark, dark, whatever it is today',async()=>{
 const {layer,inner,model}=await layerOf(),{registerMesh}=await import('../gen-mesh/registry.ts');
 registerMesh({gen:'tag:test-car',build(){const g=new THREE.Group();g.add(new THREE.Mesh(new THREE.BoxGeometry(),new THREE.MeshStandardMaterial({emissive:0xffffff,emissiveIntensity:1})));return g;}});
 const def={ref:'x/car@1',name:'x-car',hash:'car',tags:['test-car'],size:{box:[1,1,1]},components:{light:{color:'#ffffff',intensity:1,radius:5},route:{path:[[0,0],[5,0]],speed:1}},params:{},slots:[],surfaces:[],parts:[],solids:[],make:model.resolvedDef('core/bench@1')!.make} as unknown as StoredDef;model.defs.set(def.ref,def);
 const car=(on:boolean)=>({id:'e_00000003',def:def.ref,in:{parent:'world'},p:[8,0,0],r:0,by:'v2',born:0,v:1,state:{on}}) as unknown as Entity;
 const glow=(o:THREE.Object3D)=>{let most=0;o.traverse(x=>{const m=(x as THREE.Mesh).material as THREE.MeshStandardMaterial|undefined;if(m?.emissive)most=Math.max(most,m.emissiveIntensity);});return most;};
 for(const today of [true,false]){model.entities.set(car(today).id,car(today));inner.draw(car(today),false);
  const lit=layer.pictureThen({e:car(true),defs:[]})!,dark=layer.pictureThen({e:car(false),defs:[]})!;lit.step?.(2);dark.step?.(2);
  assert.ok(glow(lit.object)>0,'lit');assert.equal(glow(dark.object),0,'dark');
  const x=lit.object.children[0].position.x;lit.step?.(9);assert.equal(lit.object.children[0].position.x,x,'its lamps alone: where it stands is the world\'s to say');lit.dispose();dark.dispose();}
 layer.dispose();
});
