import assert from 'node:assert/strict';
import {test} from 'node:test';
import * as THREE from 'three';
import type {OrbitControls} from 'three/addons/controls/OrbitControls.js';
import {cameraGround} from '../src/camera/WorldCameraGround.ts';
import {WorldRtsCamera} from '../src/camera/WorldRtsCamera.ts';
import {CameraGlide,GEARS,INDOORS,KEY_EASE,cameraSpeed,moveWish} from '../src/camera/WorldCameraSpeed.ts';

type Ground=(x:number,z:number)=>number|null;
/** Your camera looking along -z over `ground`, with things (floors, roofs) a column ray can meet. */
function rig(y:number,ground:Ground=()=>0,things:THREE.Object3D[]=[]){
 cameraGround.bindGround(ground,ground);for(const o of things)o.updateMatrixWorld(true);
 const win=new EventTarget(),doc=Object.assign(new EventTarget(),{defaultView:win,activeElement:null as unknown,hidden:false,querySelector:()=>null});
 const canvas=Object.assign(new EventTarget(),{ownerDocument:doc,focus(){doc.activeElement=canvas;},setPointerCapture(){},hasPointerCapture(){return false;}}) as unknown as HTMLCanvasElement;
 const camera=new THREE.PerspectiveCamera(45,16/9,.1,2400);camera.position.set(0,y,0);
 const controls=Object.assign(new THREE.EventDispatcher(),{target:new THREE.Vector3(0,y,-10),maxPolarAngle:Math.PI}) as unknown as OrbitControls;camera.lookAt(controls.target);canvas.focus();
 let mode:'manual'|'follow'='manual',takeovers=0,columns=0;
 const rts=new WorldRtsCamera(canvas,camera,{controls:()=>controls,mode:()=>mode,takeOver:()=>{mode='manual';takeovers++;},scene:()=>new THREE.Scene(),pickRoots:()=>[],columnAt:()=>{columns++;return things;}});
 const key=(type:string,code:string)=>{const e=new Event(type,{cancelable:true});Object.assign(e,{code,key:code});win.dispatchEvent(e);};
 return {camera,controls,rts,win,down:(...c:string[])=>c.forEach(k=>key('keydown',k)),up:(...c:string[])=>c.forEach(k=>key('keyup',k)),follow:()=>{mode='follow';},takeovers:()=>takeovers,columns:()=>columns,
  /** Runs `seconds` and gives the speed (m/s) of each frame. */
  run(seconds:number,dt=1/60){const out:number[]=[];for(let i=0;i<Math.round(seconds/dt);i++){const p=camera.position.clone();rts.update(dt);out.push(camera.position.distanceTo(p)/dt);}return out;},
  done(){rts.dispose();cameraGround.bindGround(undefined);}};
}
/** The largest change of speed from one frame to the next, as a share of the speed. */
const jerk=(v:number[])=>Math.max(...v.slice(1).map((x,i)=>Math.abs(Math.log(x/v[i]!))));
const slab=(y:number,w=40,x=0,z=0,d=w)=>{const m=new THREE.Mesh(new THREE.BoxGeometry(w,.3,d),new THREE.MeshBasicMaterial());m.position.set(x,y-.15,z);return m;};  // its top is at y

test('the curve: 1.5 m/s at the lowest eye, always rising up to 1,400 m, no flat part, near the old speed from 20 m up',()=>{
 assert.equal(cameraSpeed(1.2),1.5);assert.ok(cameraSpeed(1.7)<1.7);
 for(let h=1.3;h<1400;h*=1.02)assert.ok(cameraSpeed(h*1.01)>cameraSpeed(h),`rises at ${h}`);
 for(let h=1.2;h<8;h+=.1)assert.ok(Math.abs(cameraSpeed(h+.1)-cameraSpeed(h)-.0375)<1e-9,'the same rise for every metre');
 for(const h of [20,50,100,300])assert.ok(cameraSpeed(h)/(3*h/8)<1.15&&cameraSpeed(h)/(3*h/8)>1,`${h} m`);
 assert.equal(cameraSpeed(5000),cameraSpeed(1400));assert.equal(cameraSpeed(NaN),1.5);
});
test('Shift: at least 4 times walking everywhere, 6 times (9 m/s, as before) at the ground',()=>{
 const run=(h:number)=>GEARS.run.times*cameraSpeed(h)+GEARS.run.plus;assert.equal(run(1.2),9);
 for(const h of [1.2,3,8,30,300,1400]){const k=run(h)/cameraSpeed(h);assert.ok(k>=4&&k<=6,`${h} m: ${k}`);}
});
test('the same path at 30, 60 and 144 frames a second and with uneven frames: straight on, diagonal, running, rising',()=>{
 for(const keys of [['KeyW'],['KeyW','KeyD'],['KeyW','ShiftLeft'],['KeyE'],['KeyE','KeyW','ShiftLeft']]){
  const walk=(frames:number[])=>{const f=rig(2);try{let t=0;f.down(...keys);for(const dt of frames){f.rts.update(dt);t+=dt;}f.up(...keys);const at=f.camera.position.clone();for(let i=0;i<30;i++)f.rts.update(1/30);return {t,at,end:f.camera.position.clone()};}finally{f.done();}};
  const even=(n:number)=>Array.from({length:n},()=>1/n),a=walk(even(144)),wild:number[]=[];for(let t=0,i=0;t<1-1e-9;i++){const dt=Math.min(1-t,[.004,.031,.012,.066,.02][i%5]!);wild.push(dt);t+=dt;}
  for(const frames of [even(30),even(60),wild]){const b=walk(frames),far=a.end.distanceTo(new THREE.Vector3(0,2,0));assert.ok(Math.abs(b.t-1)<1e-9);
   assert.ok(b.at.distanceTo(a.at)<far*.004+1e-9,`${keys}: ${b.at.distanceTo(a.at)} of ${far}`);assert.ok(b.end.distanceTo(a.end)<far*.004+1e-9,`${keys} end: ${b.end.distanceTo(a.end)} of ${far}`);}
 }
});
test('starts in the first frame, 95% within 0.22 s; let go, it stands still again within 0.4 s and has gone as far as without easing',()=>{
 const f=rig(1.2);try{f.down('KeyW');const v=f.run(1);assert.ok(v[0]!>.1);assert.ok(v[13]!/1.5>.94,`after 0.22 s ${v[13]}`);assert.ok(v[2]!/1.5<.6,'not at once');
  f.up('KeyW');const out=f.run(.5);assert.ok(out[0]!>.8*1.5*.9&&out.slice(24).every(x=>x===0));assert.ok(Math.abs(-f.camera.position.z-1.5)<1e-9,`${f.camera.position.z}`);}finally{f.done();}
});
test('a 10 m cliff, up and down: no step in the speed, settled within two seconds',()=>{
 for(const [ground,y] of [[(x:number,z:number)=>z<-2?0:10,12],[(x:number,z:number)=>z<-2?10:0,12]] as [Ground,number][]){
  const f=rig(y,ground);try{f.down('KeyW');f.run(.5);const v=f.run(5),want=cameraSpeed(y-ground(0,-99)!);assert.ok(jerk(v)<.06,`jump ${jerk(v)}`);assert.ok(Math.abs(v.at(-1)!-want)<want*.01,`${v.at(-1)} ${want}`);}finally{f.done();}}
});
/** One frame as the page draws it: your camera, then the clamp that lifts the eye over the ground (LiveWorld's order). */
const pageFrame=(f:ReturnType<typeof rig>,dt:number)=>{f.rts.update(dt);const raised=cameraGround.apply(f.camera,new THREE.Scene());if(raised>0&&!f.rts.raised(raised))f.camera.lookAt(f.controls.target);};
/** Speed over the map (m/s) of each frame, and where the eye is after each. */
const pageRun=(f:ReturnType<typeof rig>,seconds:number,dt:number)=>{const v:number[]=[],z:number[]=[];for(let i=0;i<Math.round(seconds/dt);i++){const was=f.camera.position.z;pageFrame(f,dt);v.push((was-f.camera.position.z)/dt);z.push(-f.camera.position.z);}return {v,z};};
const GEAR_KEYS=[['KeyW'],['KeyW','ShiftLeft']] as const,asked=(keys:readonly string[],h:number)=>keys.length>1?4*cameraSpeed(h)+3:cameraSpeed(h);
for(const degrees of [30,35,60])test(`uphill at ${degrees} degrees, forward and backward: the page lifts the eye with the ground, so it stays walking pace (Shift: 9 m/s) at every frame rate`,()=>{
 const rise=Math.tan(degrees*Math.PI/180);
 for(const [way,to] of [['KeyW',-1],['KeyS',1]] as const)for(const shift of [false,true]){const hill=(_x:number,z:number)=>Math.max(0,z*to)*rise,want=shift?9:1.5,ends=[30,60,144].map(fps=>{const f=rig(1.2,hill);try{f.down(way,...(shift?['ShiftLeft']:[]));const {v,z}=pageRun(f,4,1/fps),late=v.slice(fps).map(Math.abs);
   assert.ok(late.every(x=>Math.abs(x/want-1)<.02),`${way} ${fps}/s: ${Math.min(...late)} to ${Math.max(...late)}, asked ${want}`);return Math.abs(z.at(-1)!);}finally{f.done();}});
  assert.ok(Math.max(...ends)/Math.min(...ends)<1.01,`${way}: ${ends}`);}
});
test('a 10 m cliff met from below: lifted onto it in one frame, no step and no surge in the speed at any frame rate',()=>{
 for(const keys of GEAR_KEYS)for(const fps of [30,60,144]){const cliff=(_x:number,z:number)=>z<-12?10:0,f=rig(1.7,cliff);try{f.down(...keys);pageRun(f,.5,1/fps);const {v}=pageRun(f,10,1/fps);
  assert.ok(f.camera.position.y>=11.2&&f.camera.position.z<-12,'it is on the cliff');assert.ok(jerk(v)<.06*60/Math.min(60,fps),`${keys} ${fps}/s: jump ${jerk(v)}`);const want=asked(keys,f.camera.position.y-10);assert.ok(Math.max(...v)<want*1.2,`${Math.max(...v)}, asked ${want}`);assert.ok(Math.abs(v.at(-1)!/want-1)<.01);}finally{f.done();}}
});
test('a lift while the world stands (a frame of no time) or before the keys are held leaves nothing in the speed',()=>{
 let level=0;const f=rig(1.7,()=>level);try{f.down('KeyW');f.run(1);level=10;cameraGround.apply(f.camera,new THREE.Scene());f.rts.update(0);const v=f.run(3);assert.ok(Math.max(...v)<cameraSpeed(1.7)*1.02&&jerk(v)<.06,`${Math.max(...v)}`);
  f.up('KeyW');f.run(1);level=40;cameraGround.apply(f.camera,new THREE.Scene());f.down('KeyW');const w=f.run(1);assert.ok(Math.max(...w)<=cameraSpeed(1.2)*1.001,`${Math.max(...w)}`);}finally{f.done();}
});
test('roofs under the open sky do not count: flying over houses changes nothing',()=>{
 const f=rig(14,()=>0,[slab(10,6,0,-20),slab(5,6,0,-40)]);try{f.down('KeyW');f.run(.6);const v=f.run(6);assert.ok(Math.max(...v)-Math.min(...v)<.01);}finally{f.done();}
});
test('upstairs indoors the floor counts: walking pace on the third storey, and no step through the door from the open',()=>{
 const f=rig(9.6,()=>0,[slab(8,40,0,-25),slab(11,40,0,-25)]);try{f.down('KeyW');f.run(.5);const v=f.run(12);
  assert.ok(v[0]!>4,'outside: from the land');assert.ok(Math.abs(v.at(-1)!-cameraSpeed(1.6))<.02,`inside ${v.at(-1)}`);assert.ok(jerk(v)<.06,`jump ${jerk(v)}`);}finally{f.done();}
});
test('a stairwell from the ground floor up: no jerk where the 3 m over the land are passed',()=>{
 // steps of 0.18 m each 0.28 m, four storeys, a roof at 13 m; the eye goes up with E and W as a viewer would
 const steps=Array.from({length:66},(_,i)=>slab(.18*(i+1),4,0,-1-i*.28-.14,.28)),f=rig(1.7,()=>0,[...steps,slab(13.6,60)]);
 try{const v:number[]=[];f.down('KeyW');f.run(.6);f.camera.position.y=1.7;for(let i=0;i<60*20&&f.camera.position.z>-18;i++){const p=f.camera.position,z=p.z;const step=Math.max(0,Math.min(66,Math.floor((-p.z-1)/.28)+1));p.y+=(.18*step+1.7-p.y)*.15;f.rts.update(1/60);v.push((z-p.z)*60);}
  assert.ok(f.camera.position.y>11,`climbed to ${f.camera.position.y}`);assert.ok(jerk(v)<.06,`jump ${jerk(v)}`);assert.ok(Math.max(...v)<2.8&&Math.min(...v)>1.4,`${Math.min(...v)} to ${Math.max(...v)}`);}finally{f.done();}
});
test('under a bridge or a market roof outdoors, 4 m up: the cover is met, the land counts',()=>{
 for(const land of [[] as THREE.Object3D[],[slab(0,80)]]){const open=rig(4),f=rig(4,()=>0,[slab(6,8,0,-10),...land]);try{f.down('KeyW');f.run(.6);const v=f.run(6);
  assert.ok(Math.max(...v)-Math.min(...v)<.01&&Math.abs(v[0]!-cameraSpeed(4))<.01,`${Math.min(...v)} to ${Math.max(...v)}`);}finally{f.done();open.done();}}
});
test('rays: none while standing, on the ground floor or without a column; at most a few a second while moving',()=>{
 const room=[slab(8),slab(11)],still=rig(9.6,()=>0,room);try{still.run(2);assert.equal(still.columns(),0);still.down('KeyW');still.run(2);assert.ok(still.columns()>0&&still.columns()<=2*(2/INDOORS.EVERY+1),`${still.columns()}`);
  still.up('KeyW');still.run(1);const n=still.columns();still.run(2);assert.equal(still.columns(),n);}finally{still.done();}
 const low=rig(1.7,()=>0,room);try{low.down('KeyW');low.run(2);assert.equal(low.columns(),0);}finally{low.done();}
});
test('up and down: a held E doubles its way like today, stops growing at 120 m/s; Q slows to the ground and does not tilt the view there',()=>{
 const f=rig(1.7);try{f.down('KeyE');f.run(8.5);assert.ok(f.camera.position.y>80&&f.camera.position.y<130,`${f.camera.position.y}`);f.run(10);const v=f.run(1);assert.ok(Math.abs(v[0]!-120)<.01);}finally{f.done();}
 const g=rig(9);try{const gaze=g.camera.getWorldDirection(new THREE.Vector3());g.down('KeyQ');g.run(12);assert.ok(Math.abs(g.camera.position.y-1.2)<1e-6,`${g.camera.position.y}`);
  assert.ok(Math.abs(g.controls.target.y-1.2)<1e-6,'the pivot stays level with the eye');assert.ok(g.camera.getWorldDirection(new THREE.Vector3()).angleTo(gaze)<1e-6);}finally{g.done();}
});
test('a lost window, Escape and Follow stop it dead; what is left of a movement never takes the camera back',()=>{
 for(const how of ['blur','escape','follow'] as const){const f=rig(5);try{f.down('KeyW');f.run(.5);assert.equal(f.takeovers(),1);
  if(how==='blur')f.win.dispatchEvent(new Event('blur'));else if(how==='escape'){const e=new Event('keydown');Object.assign(e,{key:'Escape',code:'Escape'});f.win.dispatchEvent(e);}else{f.up('KeyW');f.follow();}
  const v=f.run(1);assert.ok(v.every(x=>x===0),how);assert.equal(f.takeovers(),1,how);}finally{f.done();}}
});
test('the glide turns with the view: no sideways drift after a turn of the head',()=>{
 const f=rig(1.7);try{f.down('KeyW');f.run(.5);f.down('ArrowRight');f.run(1);const p=f.camera.position.clone(),d=f.camera.getWorldDirection(new THREE.Vector3());f.rts.update(1/60);
  assert.ok(f.camera.position.clone().sub(p).normalize().angleTo(d.setY(0).normalize())<1e-6);}finally{f.done();}
});
test('the glide alone: a wish of nothing from rest gives nothing',()=>{
 const g=new CameraGlide(),none=moveWish({forward:0,right:0,up:0},GEARS.walk);assert.deepEqual(g.step(none,.02,()=>1.5),{forward:0,right:0,up:0});assert.equal(g.moving,false);
 g.step(moveWish({forward:1,right:0,up:0},GEARS.walk),KEY_EASE,()=>1.5);assert.equal(g.moving,true);g.stop();assert.equal(g.moving,false);
});
