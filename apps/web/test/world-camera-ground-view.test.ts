import assert from 'node:assert/strict';
import {test} from 'node:test';
import * as THREE from 'three';
import {OrbitControls} from 'three/addons/controls/OrbitControls.js';
import {authoredBoundaryDeclarationV1} from '../../../packages/engine-contract/src/authored-boundaries-v1.ts';
import {cameraGround,CAMERA_GROUND_MARGIN} from '../src/WorldCameraGround.ts';
import {WorldRtsCamera} from '../src/WorldRtsCamera.ts';
import {WorldAuthoredBoundaries} from '../src/WorldAuthoredBoundaries.ts';

// The rule (your camera, called Free): when the ground or a solid thing stops the eye, the view keeps its pitch and its heading.
type Ground=(x:number,z:number)=>number;
const hill:Ground=(_x,z)=>Math.max(0,-z-2)*.5,rough:Ground=(x,z)=>hill(x,z)+Math.sin(z*1.7)*.6+Math.cos(x*1.3)*.4,cliff:Ground=(_x,z)=>z<-6?10:0;
/** `gaze`: degrees up; `head`: of these, how much is the head's own turn over the pivot (a right-drag). */
function rig(ground:Ground,{y=1.2,gaze=0,head=0}={}){
 let land=ground;const provider=(x:number,z:number)=>land(x,z);cameraGround.bindGround(provider,provider);
 const win=new EventTarget(),doc=Object.assign(new EventTarget(),{defaultView:win,activeElement:null as unknown,hidden:false,querySelector:()=>null});
 const canvas=Object.assign(new EventTarget(),{ownerDocument:doc,focus(){doc.activeElement=canvas;},setPointerCapture(){},hasPointerCapture(){return false;}}) as unknown as HTMLCanvasElement;
 const camera=new THREE.PerspectiveCamera(45,16/9,.1,2400),scene=new THREE.Scene(),rad=Math.PI/180,controls=new OrbitControls(camera,null);Object.assign(controls,{enableDamping:true,minDistance:2,maxDistance:1400,maxPolarAngle:Math.PI*.99});  // the real one: its update() changes the target's last digits
 camera.position.set(0,y,0);
 controls.target.set(0,y+10*Math.sin((gaze-head)*rad),-10*Math.cos((gaze-head)*rad));camera.lookAt(controls.target);canvas.focus();
 let mode:'manual'|'follow'='manual';
 const rts=new WorldRtsCamera(canvas,camera,{controls:()=>controls,mode:()=>mode,takeOver:()=>{mode='manual';},scene:()=>scene,pickRoots:()=>[]});
 const send=(to:EventTarget,type:string,o:object)=>to.dispatchEvent(Object.assign(new Event(type,{cancelable:true}),o));
 const view=()=>{const d=camera.getWorldDirection(new THREE.Vector3());return {pitch:Math.asin(d.y)/rad,yaw:Math.atan2(d.x,-d.z)/rad};};
 let turned=0,under=0,lifts=0;
 const f={camera,controls,rts,view,down:(...c:string[])=>c.forEach(code=>send(win,'keydown',{code,key:code})),up:(...c:string[])=>c.forEach(code=>send(win,'keyup',{code,key:code})),drag:(dx:number,dy:number)=>{
   send(canvas,'pointerdown',{button:2,pointerId:1,clientX:0,clientY:0});send(canvas,'pointermove',{pointerId:1,clientX:dx,clientY:dy});send(doc,'pointerup',{pointerId:1});},
  follow:()=>{mode='follow';},land:(g:Ground)=>{land=g;},
  /** One frame in LiveWorld's order; `orbit` stands for what OrbitControls does to the eye. Returns the lift. */
  frame(dt=1/60,orbit?:()=>void){rts.update(dt);orbit?.();controls.update();rts.afterControls();const raised=cameraGround.apply(camera,scene);
   if(raised>0&&!rts.raised(raised))camera.lookAt(controls.target);if(raised>0)lifts++;return raised;},
  /** Runs `seconds`; the greatest turn from `from` in degrees, the deepest the eye came under its margin and the frames that lifted it add up in `seen`. */
  run(seconds:number,from=view()){for(let i=0;i<Math.round(seconds*60);i++){f.frame();const v=view();turned=Math.max(turned,Math.abs(v.pitch-from.pitch),Math.abs(v.yaw-from.yaw));under=Math.max(under,land(camera.position.x,camera.position.z)+CAMERA_GROUND_MARGIN-camera.position.y);}return from;},
  seen:()=>({turned,under,lifts}),done(){rts.dispose();cameraGround.bindGround(undefined);}};
 f.frame();if(head)f.drag(0,-head*rad/.004);return f;
}
const still=(f:ReturnType<typeof rig>,what:string,lifted=true)=>{const s=f.seen();assert.ok(s.turned<1e-4,`${what}: the view turned ${s.turned} degrees`);assert.ok(s.under<1e-9,`${what}: ${s.under} m under the lowest eye`);if(lifted)assert.ok(s.lifts>10,`${what}: the ground never lifted the eye`);};

for(const [gaze,head] of [[0,0],[-35,0],[40,40],[-20,30]] as const)test(`the ground stops the eye and never turns the view: looking ${gaze} degrees up, ${head} of them by the head`,()=>{
 for(const [name,ground,keys,lifts] of [['down on flat ground',()=>0,['KeyQ'],false],['down on a hill',hill,['KeyQ'],false],['forward up a hill',hill,['KeyW'],true],['forward and down up a hill',hill,['KeyW','KeyQ'],true],['running up a hill, sideways too',hill,['KeyW','KeyD','ShiftLeft'],true],['over rough ground',rough,['KeyW'],true],['onto a cliff',cliff,['KeyW','ShiftLeft'],false]] as [string,Ground,string[],boolean][]){
  const f=rig(ground,{y:name.startsWith('down')?4:1.8,gaze,head});try{f.down(...keys);const from=f.run(5);f.up(...keys);f.run(2,from);still(f,name,lifts);
   const y=f.camera.position.y;f.down('KeyE');f.frame();assert.ok(f.camera.position.y>y,`${name}: up starts in the first frame`);}finally{f.done();}}
});
test('touch: the stick up a hill and a two-finger lowering keep the view',()=>{
 for(const head of [0,35]){const f=rig(hill,{y:1.8,head,gaze:head-10});try{f.rts.setTouchHeld(true);f.rts.setStick(1,.3);const from=f.run(4);f.rts.setStick(0,0);for(let i=0;i<40;i++){f.rts.touchRise(12);f.run(1/60,from);}f.rts.setTouchHeld(false);f.run(2,from);still(f,'touch');}finally{f.done();}}
});
test('ground that rises under a standing eye lifts it and does not turn the view',()=>{
 for(const head of [0,35]){const f=rig(()=>0,{y:2,head});try{const from=f.view();f.land(()=>6);f.run(1,from);assert.equal(f.camera.position.y,6+CAMERA_GROUND_MARGIN);assert.equal(f.seen().lifts,1);still(f,'raised',false);}finally{f.done();}}
});
test('looking around while walking uphill turns the view by the drag alone',()=>{
 const f=rig(hill,{y:1.8});try{f.down('KeyW');f.run(1);const a=f.view();f.drag(50,-60);f.frame();const b=f.view();assert.ok(Math.abs(b.yaw-a.yaw-50*.004*180/Math.PI)<1e-4&&Math.abs(b.pitch-a.pitch-60*.004*180/Math.PI)<1e-4,JSON.stringify([a,b]));}finally{f.done();}
});
test('an orbit or a flight held on its pivot stays on it at the ground',()=>{
 const f=rig(()=>0,{y:1.3,gaze:-2});try{const pivot=f.rts.pivot.clone(),raised=f.frame(1/60,()=>{f.camera.position.y-=.8;});assert.ok(raised>0);assert.ok(f.rts.pivot.equals(pivot));
  assert.ok(f.camera.getWorldDirection(new THREE.Vector3()).angleTo(pivot.clone().sub(f.camera.position))<1e-6);
  const to=new THREE.Vector3(0,3,-60);f.land(hill);f.rts.flyTo(to,8);for(let i=0;i<90;i++)f.frame();assert.ok(f.rts.pivot.distanceTo(to)<1e-9,'the flight ends on its point');assert.ok(f.camera.getWorldDirection(new THREE.Vector3()).angleTo(to.sub(f.camera.position))<1e-6);}finally{f.done();}
});
test('Follow, and a target set by somebody else, are not this camera\'s to correct',()=>{
 const f=rig(()=>0);try{f.controls.target.set(4,1,-3);assert.equal(f.rts.raised(1),false);f.frame();f.follow();const pivot=f.rts.pivot.clone();assert.equal(f.rts.raised(1),false);assert.ok(f.rts.pivot.equals(pivot));}finally{f.done();}
});
test('settling the pivot after a zoom does not turn the view',()=>{
 const f=rig((x,z)=>Math.sin(x*.7+1)*.5+Math.cos(z*.9)*.5-1,{y:14,gaze:-25});try{const before=f.camera.getWorldDirection(new THREE.Vector3());assert.ok(f.rts.reanchor());f.frame();assert.ok(before.angleTo(f.camera.getWorldDirection(new THREE.Vector3()))*180/Math.PI<1e-4);}finally{f.done();}
});
test('a solid thing stops the eye and leaves the head where it was turned',()=>{
 const camera=new THREE.PerspectiveCamera(),from=new THREE.Vector3(0,1.7,2),target=new THREE.Vector3(0,1.7,-10);camera.position.set(0,1.7,-2);camera.lookAt(3,4,-10);const q=camera.quaternion.clone(),b=new WorldAuthoredBoundaries();
 b.bind({body:{scene:{authoredBoundaries:{...authoredBoundaryDeclarationV1('test',[{id:'wall',buildingId:'house',c:[0,1.5,0],half:[3,1.5,.1],yaw:0}]),acceptedAtTick:0}}}});
 assert.ok(b.at(1).length,'the wall counts');assert.equal(b.constrain(camera,target,from,1),true);assert.ok(camera.position.z>0);assert.ok(camera.quaternion.angleTo(q)<1e-9);assert.ok(Math.abs(target.z-camera.position.z+8)<1e-9);
});
