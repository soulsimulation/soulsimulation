import assert from 'node:assert/strict';
import {test} from 'node:test';
import * as THREE from 'three';
import type {OrbitControls} from 'three/addons/controls/OrbitControls.js';
import {WorldPlaceCamera} from '../src/camera/WorldPlaceCamera.ts';
import {WorldRtsCamera} from '../src/camera/WorldRtsCamera.ts';
import {WorldPlacePreviews} from '../src/places/WorldPlacePreviews.ts';
import {worldPlaceView} from '../src/places/WorldPlaces.ts';
import {WorldAuthoredBoundaries} from '../src/camera/WorldAuthoredBoundaries.ts';
import {authoredBoundaryDeclarationV1} from '../../../packages/engine-contract/src/authored-boundaries-v1.ts';

// Test ID kept from main; Explore now replaces a pending RTS flight and a pending re-aim (head-look blend).
void test('Explore replaces pending RTS flight and orbit glide, retaining its endpoint across scene refreshes',()=>{
 const win=new EventTarget(),doc=Object.assign(new EventTarget(),{defaultView:win,activeElement:null,querySelector:()=>null});
 const canvas=Object.assign(new EventTarget(),{ownerDocument:doc}) as unknown as HTMLCanvasElement;
 const controls=Object.assign(new THREE.EventDispatcher(),{target:new THREE.Vector3(),maxPolarAngle:Math.PI,update(){}}) as unknown as OrbitControls;
 const camera=new THREE.PerspectiveCamera(45,16/9,.1,2000);camera.position.set(0,10,10);
 let mode:'follow'|'manual'='follow';const rts=new WorldRtsCamera(canvas,camera,{controls:()=>controls,mode:()=>mode,takeOver:()=>{mode='manual';},scene:()=>new THREE.Scene(),pickRoots:()=>[]}),framing=new WorldPlaceCamera();
 try{rts.flyTo(new THREE.Vector3(150,0,150));rts.update(.1);
  for(const id of ['fountain','gallery','int-office-studio']){win.dispatchEvent(Object.assign(new Event('keydown',{cancelable:true}),{code:'ArrowRight',key:'ArrowRight'}));rts.update(.1);assert.ok(rts.headLook.yaw!==0,'a head turn is pending');win.dispatchEvent(Object.assign(new Event('keydown',{cancelable:true}),{code:'KeyW',key:'w'}));const view=worldPlaceView(id)!;framing.place(camera,()=>controls,view,()=>{mode='manual';},()=>{rts.release();});
   for(let i=0;i<100;i++){rts.update(.05);framing.initial(()=>{camera.position.set(400,200,400);});}
   assert.deepEqual(camera.position.toArray(),view.p);assert.deepEqual(controls.target.toArray(),view.target);assert.equal(mode,'manual');assert.deepEqual(rts.headLook,{yaw:0,pitch:0},'Explore replaced the head turn');
  }
 }finally{rts.dispose();}
 const fresh=new WorldPlaceCamera();let calls=0;fresh.initial(()=>calls++);fresh.initial(()=>calls++);assert.equal(calls,1,'initial real scenery is still framed exactly once');
});

void test('the next rendered frame sweeps from the selected legal endpoint while manual wall crossing stays blocked',()=>{
 const camera=new THREE.PerspectiveCamera(),target=new THREE.Vector3(),framing=new WorldPlaceCamera(),view=worldPlaceView('int-office-studio')!,oldEye=new THREE.Vector3(100,4.7,18.5);
 camera.position.copy(oldEye);const boundaries=new WorldAuthoredBoundaries();boundaries.bind({body:{scene:{authoredBoundaries:{...authoredBoundaryDeclarationV1('fixture-wall',[{id:'wall-between-views',buildingId:'fixture',kind:'wall',c:[99,3,18.5],half:[.1,3,5],yaw:0}]),acceptedAtTick:1}}}});
 framing.place(camera,()=>({target,update(){}}),view,()=>{},()=>{});
 const frameStart=camera.position.clone(); // LiveWorld records this before any movement/update on every RAF.
 assert.equal(boundaries.constrain(camera,target,frameStart,1),false);assert.deepEqual(camera.position.toArray(),view.p);
 assert.equal(boundaries.constrain(camera,target,oldEye,1),true,'the same wall still blocks an actual manual sweep from the old eye');
});

void test('actual library and office preview meshes fill the transparent thumbnail without cropping',async()=>{
 // The library and the office where the first Eden has them, each a body with its roof, and the furniture of their rooms in a second group.
 const quarter={group:new THREE.Group()},interiors={group:new THREE.Group()},solid=new THREE.BoxGeometry(1,1,1),plain=new THREE.MeshStandardMaterial();
 const part=(owner:THREE.Object3D,p:[number,number,number],size:[number,number,number])=>{const mesh=new THREE.Mesh(solid,plain);mesh.position.set(...p);mesh.scale.set(...size);owner.add(mesh);};
 for(const [name,x,z,w,h,d] of [['eden-library-1',74,-7,10,3.1,8],['eden-office-1',92,15,12,9.2,8]] as const){const g=new THREE.Group();g.name=name;g.position.set(x,0,z);part(g,[0,h/2,0],[w,h,d]);part(g,[0,h+.1,0],[w+.4,.2,d+.4]);quarter.group.add(g);part(interiors.group,[x+2,.5,z],[1.2,.8,.7]);}
 let rendered=0;const captures:{points:THREE.Vector3[];box:THREE.Box3}[]=[];
 const unit=new THREE.BoxGeometry(.7,1,.1),material=new THREE.MeshBasicMaterial(),plaque=new THREE.Mesh(unit,material);plaque.matrixAutoUpdate=false;plaque.matrix.makeTranslation(0,2,3.7);plaque.matrixWorldNeedsUpdate=true;quarter.group.getObjectByName('eden-library-1')!.add(plaque);
 const outlierGeometry=new THREE.BoxGeometry(3,100,3),outlier=new THREE.Mesh(outlierGeometry,material);outlier.position.set(74,50,-7);quarter.group.add(outlier);
 const hidden=new THREE.Group(),hiddenMesh=new THREE.Mesh(unit,material);hidden.visible=false;hiddenMesh.position.set(0,800,0);hidden.add(hiddenMesh);quarter.group.getObjectByName('eden-library-1')!.add(hidden);
 const renderer={autoClear:false,getRenderTarget:()=>null,setRenderTarget(){},getViewport:(v:THREE.Vector4)=>v,setViewport(){},getScissor:(v:THREE.Vector4)=>v,setScissor(){},getScissorTest:()=>false,setScissorTest(){},getClearColor:(v:THREE.Color)=>v,getClearAlpha:()=>1,setClearColor(){},render(scene:THREE.Scene,camera:THREE.Camera){
  rendered++;camera.updateMatrixWorld(true);const box=new THREE.Box3().setFromObject(scene),points:THREE.Vector3[]=[];
  for(const x of [box.min.x,box.max.x])for(const y of [box.min.y,box.max.y])for(const z of [box.min.z,box.max.z])points.push(new THREE.Vector3(x,y,z).project(camera));
  captures.push({points,box:box.clone()});
  throw Error('geometry-only projection capture');
 }};
 const previews=new WorldPlacePreviews(renderer as unknown as THREE.WebGLRenderer,()=>[quarter.group,interiors.group]);
 try{for(const id of ['gallery','library','int-office-studio'] as const)await previews.capture(id);assert.equal(rendered,3);for(const {points,box} of captures){assert.ok(box.min.x>68&&box.max.x<100&&box.max.y<10,'selected actual building has no origin ghost, high background, or hidden-child outlier');assert.ok(points.every(p=>Math.abs(p.x)<=.881&&Math.abs(p.y)<=.881&&p.z>-1&&p.z<1),JSON.stringify(points.map(p=>p.toArray())));const width=Math.max(...points.map(p=>p.x))-Math.min(...points.map(p=>p.x)),height=Math.max(...points.map(p=>p.y))-Math.min(...points.map(p=>p.y));assert.ok(Math.max(width,height)>=1.4,JSON.stringify({width,height,points:points.map(p=>p.toArray())}));}}finally{previews.dispose();solid.dispose();plain.dispose();unit.dispose();outlierGeometry.dispose();material.dispose();}
});

void test('live interior previews retain the authored room eye and refuse an occluded view', async () => {
 const view = worldPlaceView('int-office-studio')!;
 const world = new THREE.Scene(), owner = new THREE.Group(); owner.name = 'eden-office-1';
 const geometry = new THREE.BoxGeometry(2, 2, 2), material = new THREE.MeshBasicMaterial();
 const mesh = new THREE.Mesh(geometry, material); mesh.position.fromArray(view.target); owner.add(mesh); world.add(owner);
 const cameras: THREE.PerspectiveCamera[] = []; let reads = 0, compiled = 0;
 const renderer = {
  autoClear: false, getRenderTarget: () => null, setRenderTarget() {},
  getViewport: (v: THREE.Vector4) => v, setViewport() {},
  getScissor: (v: THREE.Vector4) => v, setScissor() {}, getScissorTest: () => false, setScissorTest() {},
  getClearColor: (v: THREE.Color) => v, getClearAlpha: () => 1, setClearColor() {},
  async compileAsync() { compiled++; },
  render(_scene: THREE.Scene, camera: THREE.PerspectiveCamera) { cameras.push(camera.clone()); },
  shadowMap: { autoUpdate: true, needsUpdate: false },
  async readRenderTargetPixelsAsync(_target: unknown, _x: number, _y: number, _w: number, _h: number, pixels: Uint8Array) {
   // The isolated subject exists, but the live scene fully occludes it.
   pixels.fill(reads++ === 0 ? 255 : 0);
  },
 };
 const previews = new WorldPlacePreviews(renderer as unknown as THREE.WebGLRenderer, () => [owner], () => world);
 try {
  assert.equal(await previews.capture('int-office-studio'), null, 'a blocked room photograph is not published');
  assert.equal(compiled, 3); assert.equal(reads, 2); assert.equal(cameras.length, 3, 'one room-eye visibility check; no exterior fallback');
  for (const camera of cameras) {
   assert.deepEqual(camera.position.toArray(), view.p);
   const direction = new THREE.Vector3().fromArray(view.target).sub(camera.position).normalize();
   assert.ok(camera.getWorldDirection(new THREE.Vector3()).distanceTo(direction) < 1e-10);
   assert.equal(camera.fov, 64);
  }
 } finally { previews.dispose(); geometry.dispose(); material.dispose(); }
});
