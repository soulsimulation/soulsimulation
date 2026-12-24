// #10189: what the mouse finds (hover, click, wheel) goes by the triangle cells: the same things as three's own search over
// every triangle, and the cells of a large model are made in slices.
import {arrivalMark} from '../src/arrival-marks.ts';
import test from 'node:test';import assert from 'node:assert/strict';import * as THREE from 'three';
import {WorldVisibilityInstances} from '../src/WorldVisibilityInstances.ts';import {WorldHover} from '../src/WorldHover.ts';

const rng=(seed:number)=>(a:number,b:number)=>{seed=(Math.imul(seed,1103515245)+12345)>>>0;return a+(b-a)*seed/2**32;};
const dome=(r:number,w=96,h=32)=>new THREE.SphereGeometry(r,w,h,0,2*Math.PI,0,Math.PI/2);
const mat=(o:THREE.MeshBasicMaterialParameters={})=>new THREE.MeshBasicMaterial({side:THREE.DoubleSide,...o});
const shown=(o:THREE.Object3D)=>{for(let p:THREE.Object3D|null=o;p;p=p.parent)if(!p.visible)return false;return true;};
/** Ground, a large dome, clear and nearly solid panes, copies of things, a skinned Soul, Souls drawn as copies, a merged batch,
 *  a sprite, a hidden thing and one under a hidden parent. */
function world(){
 const root=new THREE.Group(),add=(name:string,o:THREE.Object3D,x=0,y=0,z=0,to:THREE.Object3D=root)=>{o.name=name;o.position.set(x,y,z);to.add(o);return o;};
 add('ground',new THREE.Mesh(new THREE.PlaneGeometry(60,60,40,40).rotateX(-Math.PI/2),mat()));
 add('dome',new THREE.Mesh(dome(9),mat()),-8,0,-6);
 add('pane',new THREE.Mesh(dome(6),mat({transparent:true,opacity:.2})),8,0,4);
 add('thick-pane',new THREE.Mesh(dome(3),mat({transparent:true,opacity:.8})),12,0,-9);
 add('see-through',new THREE.Mesh(dome(4),mat()),-10,0,12).userData.cameraTransparent=true;
 const stones=new THREE.InstancedMesh(dome(1.5,32,12),mat(),12),next=rng(3);for(let i=0;i<12;i++)stones.setMatrixAt(i,new THREE.Matrix4().makeTranslation(next(-20,20),0,next(-20,20)));add('stones',stones);
 const soul=(name:string,x:number,z:number)=>{const g=new THREE.CapsuleGeometry(.6,1.4,12,24),n=g.attributes.position.count,bone=new THREE.Bone(),body=new THREE.SkinnedMesh(g,mat());
  g.setAttribute('skinIndex',new THREE.Uint16BufferAttribute(new Uint16Array(n*4),4));g.setAttribute('skinWeight',new THREE.Float32BufferAttribute(Float32Array.from({length:n*4},(_,i)=>i%4?0:1),4));
  const at=add(name,new THREE.Group(),x,1.3,z);body.name=`${name}-body`;body.add(bone);at.add(body);at.updateMatrixWorld(true);body.bind(new THREE.Skeleton([bone]));bone.position.y=.5;return at;};
 soul('soul-in-pane',8,4);soul('soul-in-dome',-8,-6);soul('soul-seen-through',-10,12);
 const crowd=new THREE.InstancedMesh(new THREE.CapsuleGeometry(.5,1.2,8,16),mat(),6);for(let i=0;i<6;i++)crowd.setMatrixAt(i,new THREE.Matrix4().makeTranslation(i*3-6,1.1,9));add('crowd',crowd);
 const batch=new THREE.BatchedMesh(4,4000,12000,mat()),shape=batch.addGeometry(new THREE.SphereGeometry(1,24,16));for(let i=0;i<4;i++)batch.setMatrixAt(batch.addInstance(shape),new THREE.Matrix4().makeTranslation(i*4-6,1,-15));add('batch',batch);
 add('sprite',new THREE.Sprite(new THREE.SpriteMaterial()),3,3,14);
 add('hidden',new THREE.Mesh(dome(8),mat()),8,0,4).visible=false;
 const off=add('off',new THREE.Group(),0,0,0);off.visible=false;add('under-hidden',new THREE.Mesh(dome(12),mat()),0,0,0,off);
 root.updateMatrixWorld(true);return root;
}
function camera(next:(a:number,b:number)=>number){const c=new THREE.PerspectiveCamera(50,1.6,.1,500);c.position.set(next(-28,28),next(1,16),next(-28,28));c.lookAt(next(-14,14),next(0,3),next(-14,14));c.updateMatrixWorld(true);return c;}
const plainly=(roots:readonly THREE.Object3D[],ray:THREE.Raycaster)=>ray.intersectObjects([...roots],true);

test('nearest: the hits of three\'s own search in the same order, at 1,500 rays, but for what is itself hidden',()=>{
 const root=world(),rays=new WorldVisibilityInstances(),next=rng(7),met=new Set<string>(),ray=new THREE.Raycaster();
 const told=(h:THREE.Intersection)=>[h.object.name,h.instanceId??h.batchId??'',h.distance,...h.point.toArray()].join('|');
 for(let i=0;i<1500;i++){
  ray.setFromCamera(new THREE.Vector2(next(-1,1),next(-1,1)),camera(next));const got=rays.nearest([root],ray).filter(h=>shown(h.object)),want=plainly([root],ray).filter(h=>shown(h.object));
  assert.deepEqual(got.map(told),want.map(told),`ray ${i}`);for(const h of got)met.add(h.object.name);
 }
 for(const name of['ground','dome','pane','thick-pane','see-through','stones','soul-in-pane-body','soul-in-dome-body','crowd','batch','sprite'])assert.ok(met.has(name),`${name} is met`);
});

test('the hover finds the same target as with every triangle, at 1,200 places of the mouse',(t)=>{
 const before=(globalThis as {document?:unknown}).document,part=()=>({setAttribute(){},addEventListener(){},removeEventListener(){},append(){},remove(){},style:{},hidden:true,className:''});
 (globalThis as {document?:unknown}).document={createElement:part};t.after(()=>{(globalThis as {document?:unknown}).document=before;});
 const root=world(),next=rng(11),named=new Set(['soul-in-pane','soul-in-dome','soul-seen-through','crowd','dome','thick-pane','stones','hidden','under-hidden']),found=new Map<string,number>();
 const canvas={...part(),parentElement:part(),getBoundingClientRect:()=>({left:0,top:0,width:1600,height:1000})} as unknown as HTMLCanvasElement,view=camera(next);
 const hover=new WorldHover(canvas,view,{scene:()=>root,roots:()=>[root],places:()=>[],available:()=>true,inspect(){},entity:id=>named.has(id)?{kind:id.startsWith('soul')?'soul':'object',id,name:id,point:new THREE.Vector3()}:null});
 const quick=WorldVisibilityInstances.prototype.nearest;t.after(()=>{WorldVisibilityInstances.prototype.nearest=quick;});
 for(let i=0;i<1200;i++){
  view.copy(camera(next));view.updateMatrixWorld(true);const x=next(0,1600),y=next(0,1000);
  WorldVisibilityInstances.prototype.nearest=quick;const got=hover.pick(x,y);WorldVisibilityInstances.prototype.nearest=(roots,ray)=>plainly(roots,ray);const want=hover.pick(x,y);
  assert.deepEqual(got,want,`place ${i}`);if(got)found.set(got.id,(found.get(got.id)??0)+1);
 }
 for(const id of['soul-in-pane','soul-seen-through','crowd','dome','thick-pane','stones'])assert.ok((found.get(id)??0)>2,`${id} is found (${found.get(id)??0})`);
 assert.ok(!found.has('hidden')&&!found.has('under-hidden'));
});

test('ready: the cells of a large model, alone or in copies, are made in slices, and are those made at once',()=>{
 for(const copies of[false,true]){
  const make=()=>{const g=dome(9,420,210),m=copies?new THREE.InstancedMesh(g,mat(),2):new THREE.Mesh(g,mat());if(m instanceof THREE.InstancedMesh)for(let i=0;i<2;i++)m.setMatrixAt(i,new THREE.Matrix4().makeTranslation(i*30,0,0));m.updateMatrixWorld(true);return m;};
  const ray=new THREE.Raycaster(new THREE.Vector3(1,20,2),new THREE.Vector3(0,-1,0)),away=new THREE.Raycaster(new THREE.Vector3(90,20,2),new THREE.Vector3(0,-1,0));
  const mesh=make(),rays=new WorldVisibilityInstances(),index=mesh.geometry.index!,array=index.array;assert.equal(rays.ready([mesh],away,0),true,'nothing to make for a ray that passes it by');
  let steps=1;while(!rays.ready([mesh],ray,0))assert.ok(++steps<100);assert.ok(steps>=8,`${steps} slices`);
  let reads=0;Object.defineProperty(index,'array',{get:()=>{reads++;return array;}});const got=rays.nearest([mesh],ray);assert.equal(reads,0,'by the cells');
  const want=ray.intersectObject(mesh,true);assert.ok(want.length>0);assert.deepEqual(got.map(h=>[h.distance,h.instanceId]),want.map(h=>[h.distance,h.instanceId]));
 }
});

test('ready begins again when the model changes under way',()=>{
 const mesh=new THREE.Mesh(dome(9,420,210),mat()),rays=new WorldVisibilityInstances(),ray=new THREE.Raycaster(new THREE.Vector3(1,20,2),new THREE.Vector3(0,-1,0));mesh.updateMatrixWorld(true);
 for(let i=0;i<4;i++)assert.equal(rays.ready([mesh],ray,0),false);
 const p=mesh.geometry.attributes.position;for(let i=0;i<p.count;i++)p.setY(i,p.getY(i)*2);p.needsUpdate=true;mesh.geometry.computeBoundingSphere();
 while(!rays.ready([mesh],ray,0));const got=rays.nearest([mesh],ray),want=ray.intersectObject(mesh,true);assert.deepEqual(got.map(h=>h.distance),want.map(h=>h.distance));assert.ok(want[0]!.point.y>10);
});

test('before the mouse comes, the cells of every large model are made in slices, so the first press reads no triangles',async(t)=>{
 const media=globalThis.matchMedia;let fine=false;globalThis.matchMedia=(()=>({matches:fine})) as unknown as typeof matchMedia;t.after(()=>{globalThis.matchMedia=media;});
 const before=(globalThis as {document?:unknown}).document,part=()=>({setAttribute(){},addEventListener(){},removeEventListener(){},append(){},remove(){},style:{},hidden:true,className:''});
 (globalThis as {document?:unknown}).document={createElement:part};t.after(()=>{(globalThis as {document?:unknown}).document=before;});
 const root=new THREE.Group(),alone=new THREE.Mesh(dome(9,420,210),mat()),many=new THREE.InstancedMesh(dome(6,420,210),mat(),2);for(let i=0;i<2;i++)many.setMatrixAt(i,new THREE.Matrix4().makeTranslation(30+i*20,0,0));
 root.add(alone,many);root.updateMatrixWorld(true);let reads=0;for(const m of[alone,many]){const index=m.geometry.index!,array=index.array;Object.defineProperty(index,'array',{get:()=>{reads++;return array;}});}
 const canvas={...part(),parentElement:part(),getBoundingClientRect:()=>({left:0,top:0,width:1600,height:1000})} as unknown as HTMLCanvasElement,view=new THREE.PerspectiveCamera(50,1.6,.1,500);view.position.set(1,40,2);view.lookAt(1,0,2);view.updateMatrixWorld(true);
 const make=()=>new WorldHover(canvas,view,{scene:()=>root,roots:()=>[root],places:()=>[],available:()=>true,inspect(){},entity:()=>null});
 let now=1000;const frames=(h:WorldHover,n:number,go=0)=>{for(let i=0;i<n;i++){view.position.x+=go;h.update(now+=40);}view.position.x-=go*n;};
 const touch=make();fine=true;const hover=make();
 frames(hover,20);assert.equal(reads,0,'nothing under the arrival card');arrivalMark('card-done');await new Promise(r=>setImmediate(r));
 frames(touch,20);assert.equal(reads,0,'nothing on a device without a mouse');
 hover.update(now+=40);reads=0;frames(hover,20,.5);assert.equal(reads,0,'nothing while the camera goes 12 m a second');
 frames(hover,400);assert.ok(reads>0,'made before the mouse comes');reads=0;
 assert.equal(hover.pick(800,500),null);for(const x of[1,31,51]){const ray=new THREE.Raycaster(new THREE.Vector3(x,40,2),new THREE.Vector3(0,-1,0));assert.ok(new WorldVisibilityInstances().nearest([root],ray).length>0);}
 assert.equal(reads,0,'the press goes by the cells');
});

test('readyAll: the largest and nearest model has its cells first',()=>{
 const make=(x:number,n:number)=>{const m=new THREE.Mesh(dome(9,n,210),mat());m.position.x=x;m.updateMatrixWorld(true);return m;},small=make(-30,60),far=make(400,420),near=make(20,420),rays=new WorldVisibilityInstances(),eye=new THREE.Vector3(0,2,0),order:THREE.Mesh[]=[];
 for(const m of[small,far,near]){const index=m.geometry.index!,array=index.array;Object.defineProperty(index,'array',{get:()=>{if(order.at(-1)!==m)order.push(m);return array;}});}
 let steps=0;while(!rays.readyAll([small,far,near],eye,0))assert.ok(++steps<200);assert.deepEqual(order.map(m=>m.position.x),[20,-30,400]);
});
