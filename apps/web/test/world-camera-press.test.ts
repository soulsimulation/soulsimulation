import assert from 'node:assert/strict';
import {test} from 'node:test';
import * as THREE from 'three';
import type {OrbitControls} from 'three/addons/controls/OrbitControls.js';
import {createWorldOrbitControls,WorldNavigation,type NavigationContext} from '../src/WorldNavigation.ts';
import {loadLanding,WorldRtsCamera,NEAR_LIMIT,FULL_TURN_DISTANCE,heldEye} from '../src/WorldRtsCamera.ts';
import {cameraGround,CAMERA_GROUND_MARGIN} from '../src/WorldCameraGround.ts';
await loadLanding(); // a part of its own on the page (#11039): here a double click finds it there

// #10949, what you press is what you turn round: the page's own parts (WorldNavigation, OrbitControls, WorldRtsCamera, the ground
// clamp), wired and stepped in LiveWorld's order. "The same place" is at most 1 px and 0.05 m from the point that was pressed.
const W=1600,H=900,FRAME=1/60;
// (#11223: a page has its own clock, one frame later each frame. The page's code works a number of ms a frame at a mesh's cells: by
// the machine's clock a slow machine got less of them ready in a frame, and the wheel went to another point.)
const machine=performance.now;
type Ground=(x:number,z:number)=>number;
type Box=readonly [x:number,z:number,w:number,h:number,d:number];
const flat:Ground=()=>0,hills:Ground=(x,z)=>4*Math.sin(x*.06)*Math.cos(z*.05)+2*Math.sin(z*.11);
const HOUSES:Box[]=[[6,4,9,6,8],[-22,-14,10,12,10],[26,-30,8,5,8]];
function page({ground=flat,boxes=[],eye=[0,31,70],target=[0,0,0],mode='manual'}:{ground?:Ground;boxes?:Box[];eye?:number[];target?:number[];mode?:NavigationContext['mode']}={}){
  let ms=0;performance.now=()=>ms;cameraGround.bindGround(ground,ground);
  const win=new EventTarget(),doc=Object.assign(new EventTarget(),{defaultView:win,activeElement:null as unknown,hidden:false,querySelector:()=>null}),captured=new Set<number>();
  const canvas:any=Object.assign(new EventTarget(),{ownerDocument:doc,style:{},dataset:{},clientWidth:W,clientHeight:H,getRootNode:()=>doc,
    focus(){if(doc.activeElement===canvas)return;doc.activeElement=canvas;canvas.dispatchEvent(new Event('focus'));},blur(){doc.activeElement=null;canvas.dispatchEvent(new Event('blur'));},
    setPointerCapture(i:number){captured.add(i);},releasePointerCapture(i:number){captured.delete(i);},hasPointerCapture:(i:number)=>captured.has(i),getBoundingClientRect:()=>({left:0,top:0,width:W,height:H})});
  const scene=new THREE.Scene(),things=new THREE.Group(),land=new THREE.PlaneGeometry(600,600,300,300).rotateX(-Math.PI/2),at=land.attributes.position;scene.add(things);
  for(let i=0;i<at.count;i++)at.setY(i,ground(at.getX(i),at.getZ(i)));land.computeVertexNormals();
  things.add(new THREE.Mesh(land,new THREE.MeshBasicMaterial()));  // the drawn land is among the things a click can hit
  for(const [x,z,w,h,d] of boxes){const m=new THREE.Mesh(new THREE.BoxGeometry(w,h,d),new THREE.MeshBasicMaterial());m.position.set(x,ground(x,z)+h/2,z);things.add(m);}
  scene.updateMatrixWorld(true);
  const camera=new THREE.PerspectiveCamera(45,W/H,.1,2400);camera.position.fromArray(eye);camera.lookAt(new THREE.Vector3().fromArray(target));camera.updateMatrixWorld();
  const now={mode,selected:null as string|null};let controls:OrbitControls;
  const make=(t:THREE.Vector3)=>createWorldOrbitControls(camera,canvas,t,{mode:now.mode,navigation:'orbit',lifecycle:''});
  const rts=new WorldRtsCamera(canvas,camera,{controls:()=>controls,mode:()=>now.mode,takeOver:()=>{now.mode='manual';if(!navigation.sync(true))navigation.release(false);},scene:()=>scene,pickRoots:()=>[things],extent:()=>[-300,-300,300,300]});
  controls=make(new THREE.Vector3().fromArray(target));
  const navigation=new WorldNavigation(canvas,camera,()=>controls.target,()=>({mode:now.mode,navigation:'orbit',lifecycle:JSON.stringify([now.selected])}),()=>{const t=controls.target.clone();controls.dispose();controls=make(t);});
  const send=(to:EventTarget,type:string,x:number,y:number,o:object={})=>to.dispatchEvent(Object.assign(new Event(type,{cancelable:true}),{clientX:x,clientY:y,pageX:x,pageY:y,pointerId:1,pointerType:'mouse',button:0,deltaMode:0,deltaY:0,ctrlKey:false,metaKey:false,shiftKey:false,...o}));
  const both=(type:string,x:number,y:number,o:object={})=>{send(canvas,type,x,y,o);send(doc,type,x,y,o);};  // it bubbles
  let shot:(()=>void)|null=null;
  const f={camera,rts,now,canvas,send,things,get controls(){return controls;},
    /** One frame in LiveWorld's order; `shot` stands for Broadcast setting the camera. */
    frame(n=1){for(let i=0;i<n;i++){ms+=FRAME*1000;navigation.update(FRAME);rts.update(FRAME);controls.update();rts.afterControls();if(now.mode==='broadcast')shot?.();
      const raised=cameraGround.apply(camera,scene);if(raised>0&&!rts.raised(raised))camera.lookAt(controls.target);camera.updateMatrixWorld();}},
    broadcast(s:()=>void){shot=s;},
    under(x:number,y:number){const r=new THREE.Raycaster();r.setFromCamera(new THREE.Vector2(x/W*2-1,1-y/H*2),camera);return r.intersectObjects(things.children,false)[0]?.point??null;},
    ray(x:number,y:number){const r=new THREE.Raycaster();r.setFromCamera(new THREE.Vector2(x/W*2-1,1-y/H*2),camera);return r.ray;},
    px(p:THREE.Vector3){const q=p.clone().project(camera);return [(q.x+1)*W/2,(1-q.y)*H/2] as const;},
    /** Another view, set from outside as the page's framings do it, once the last wheel step and glide are over. */
    look(eye:readonly number[],target:readonly number[]){f.frame(60);controls.enableDamping=false;controls.update();controls.enableDamping=true;controls.target.fromArray(target);camera.position.fromArray(eye);camera.lookAt(controls.target);f.frame(2);
      assert.ok(ground!==flat||rts.pivot.distanceTo(new THREE.Vector3().fromArray(target))<1e-6&&camera.getWorldDirection(new THREE.Vector3()).angleTo(rts.pivot.clone().sub(camera.position))<1e-6,'the view that was asked for');},
    down:(x:number,y:number,o={})=>both('pointerdown',x,y,o),move:(x:number,y:number,o={})=>both('pointermove',x,y,{buttons:1,...o}),up:(x:number,y:number,o={})=>both('pointerup',x,y,o),
    /** A press and release as the page handles it: its own selection first, then clickPivot. */
    click(x:number,y:number,select?:string){f.down(x,y);f.frame(4);f.up(x,y);if(select)now.selected=select;rts.clickPivot({clientX:x,clientY:y,pointerType:'mouse'});},
    wheel(x:number,y:number,deltaY:number,n=1,gap=6){for(let i=0;i<n;i++){send(canvas,'wheel',x,y,{deltaY});f.frame(gap);}},
    drag(from:readonly [number,number],by:readonly [number,number],each:()=>void,steps=20){for(let i=1;i<=steps;i++){f.move(from[0]+by[0]*i/steps,from[1]+by[1]*i/steps);f.frame();each();}},
    view(){return {q:camera.quaternion.clone(),p:camera.position.clone()};},
    turned(v:{q:THREE.Quaternion}){return camera.quaternion.angleTo(v.q)*180/Math.PI;},
    ring:()=>rts.marker.visible?((rts.marker.children[0] as THREE.Mesh).material as THREE.Material).opacity:0,
    /** The pivot is the point pressed in the world and stands under its place on the screen, horizon level. */
    held(what:string,world:THREE.Vector3,x:number,y:number){const [px,py]=f.px(rts.pivot),off=Math.hypot(px-x,py-y);assert.ok(off<=1,`${what}: ${off.toFixed(2)} px from the mouse`);
      const d=rts.pivot.distanceTo(world);assert.ok(d<=.05,`${what}: ${d.toFixed(3)} m from the pressed point`);assert.ok(controls.target.distanceTo(rts.pivot)<1e-6,what);
      assert.ok(Math.abs(new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld,0).y)<1e-9,`${what}: level`);
      const g=ground(camera.position.x,camera.position.z);assert.ok(camera.position.y>=g+CAMERA_GROUND_MARGIN-1e-6,`${what}: never underground`);},
    done(){rts.dispose();navigation.dispose();controls.dispose();cameraGround.bindGround(undefined);performance.now=machine;}};
  f.frame(2);return f;
}
const still=(f:ReturnType<typeof page>,v:{q:THREE.Quaternion;p:THREE.Vector3},what:string)=>{assert.ok(f.turned(v)<1e-4,`${what}: the view turned ${f.turned(v)} degrees`);assert.ok(f.camera.position.distanceTo(v.p)<1e-9,`${what}: the eye moved`);};

for(const [name,ground,boxes] of [['flat land',flat,[]],['hills',hills,[]],['houses',flat,HOUSES]] as [string,Ground,Box[]][])
test(`#10949 the pressed point is the pivot after any mix of click, wheel and drag: ${name}`,()=>{
  const f=page({ground,boxes});try{
    let at=[1050,600] as const,world=f.under(...at)!,v=f.view();
    f.click(...at);still(f,v,'on release');f.frame(60);still(f,v,'a second after the click');f.held('click',world,...at);
    for(let round=1;round<=3;round++){
      f.wheel(...at,-100,5);f.frame(40);f.held(`round ${round}, five notches in`,world,...at);assert.ok(f.turned(v)<1e-4,'the wheel does not turn the view');
      f.wheel(...at,100,5);f.frame(40);f.held(`round ${round}, five notches out`,world,...at);assert.ok(f.turned(v)<1e-4,'nor out');
    }
    assert.ok(f.camera.position.distanceTo(v.p)<.05,'five in and five out end where they began');
    for(const by of [[220,0],[-260,0],[0,-120],[0,200],[160,140]] as const){
      at=[520,560];world=f.under(...at)!;v=f.view();f.down(...at);still(f,v,'press');f.frame();still(f,v,'press, a frame later');f.held('press elsewhere',world,...at);
      f.drag(at,by,()=>f.held(`drag ${by}`,world,...at));assert.ok(f.camera.position.distanceTo(v.p)>1,'the drag moved the eye');
      f.up(at[0]+by[0],at[1]+by[1]);f.frame(90);f.held(`after the drag ${by}`,world,...at);
    }
  }finally{f.done();}
});

test('#10949 the wheel stops 2 m before the wall under the mouse and never goes through it',()=>{
  const f=page({boxes:[[0,0,14,9,10]],eye:[0,6,40],target:[0,3,0]});try{
    const at=[900,430] as const,wall=f.under(...at)!,v=f.view();assert.ok(Math.abs(wall.z-5)<1e-6,'the front wall');
    f.wheel(...at,-100,60);f.frame(30);f.held('at the wall',wall,...at);assert.ok(f.turned(v)<1e-4);
    assert.ok(Math.abs(f.camera.position.distanceTo(wall)-NEAR_LIMIT)<.01,`${f.camera.position.distanceTo(wall)} m before it`);
    const p=f.camera.position.clone();f.click(...at);f.frame(20);assert.ok(f.camera.position.distanceTo(p)<1e-6,'a press at the wall does not push the eye back');f.held('press at the wall',wall,...at);
    f.wheel(...at,100,3);assert.ok(f.camera.position.distanceTo(wall)>2.5,'out again');
  }finally{f.done();}
});

test('#10949 over the sky the pivot is on the mouse\'s ray, as far out as before',()=>{
  const f=page({eye:[0,4,40],target:[0,4,0]});try{
    const v=f.view(),d=f.camera.position.distanceTo(f.rts.pivot),ray=f.ray(700,200);assert.equal(f.under(700,200),null);
    f.click(700,200);f.frame(10);still(f,v,'a click on the sky');assert.ok(ray.distanceToPoint(f.rts.pivot)<1e-6);assert.ok(Math.abs(f.camera.position.distanceTo(f.rts.pivot)-d)<1e-6);
    const far=f.ray(800,448).at(5000,new THREE.Vector3());f.down(800,448);f.frame();still(f,v,'a press past the far limit');
    assert.ok(Math.abs(f.camera.position.distanceTo(f.rts.pivot)-d)<1e-6&&f.ray(800,448).distanceToPoint(f.rts.pivot)<1e-6,`not ${far.length()} m out`);
  }finally{f.done();}
});

test('#10949 over the sky the wheel goes on along the mouse\'s ray, every step as far as the first; on land it goes to the land',()=>{
  for(const gap of [6,40]){const f=page({eye:[0,4,240],target:[0,4,200]});try{
    const v=f.view(),d=f.camera.position.distanceTo(f.rts.pivot),ray=f.ray(700,200),eyes=[v.p];
    for(let i=0;i<40;i++){f.wheel(700,200,-100,1,gap);eyes.push(f.camera.position.clone());assert.ok(ray.distanceToPoint(f.camera.position)<1e-6&&ray.distanceToPoint(f.rts.pivot)<1e-6,'on the ray');}
    const step=eyes.slice(1).map((p,i)=>p.distanceTo(eyes[i]!)),first=gap===40?step[0]!:step[9]!;assert.ok(Math.abs(first-d*.12)<.1,`${first} m a step`);assert.ok(Math.abs(step[39]!-first)<.05,`the last ${step[39]} m, the first ${first} m`);
    f.frame(60);assert.ok(f.turned(v)<1e-4);assert.ok(Math.abs(f.camera.position.distanceTo(f.rts.pivot)-d)<1e-3,'the pivot as far out as before');
    const at=[800,700] as const,land=f.under(...at)!;f.wheel(...at,-100,5);f.frame(60);f.held('then on land',land,...at);
    assert.ok(Math.abs(f.camera.position.distanceTo(land)/eyes[40]!.distanceTo(land)-Math.exp(-.6))<.05,'five steps toward it');
  }finally{f.done();}}
});

test('#10949 past the far limit the wheel goes on to the land and stops before it; at a wall\'s top the sky is no crawl; the sky has an end',()=>{
  const f=page({eye:[0,60,0],target:[0,55,-40]});try{
    const at=[800,386] as const,ray=f.ray(...at),goal=ray.at(ray.origin.y/-ray.direction.y,new THREE.Vector3()),d=goal.distanceTo(ray.origin);assert.ok(ray.direction.y<0&&d>f.rts.farLimit()&&d<1100,`${d} m`);
    f.wheel(...at,-100,120,3);f.frame(60);assert.ok(f.rts.pivot.distanceTo(goal)<.05,`the land it saw: ${f.rts.pivot.distanceTo(goal)} m`);f.held('far land',goal,...at);assert.ok(f.camera.position.distanceTo(goal)<60,`${f.camera.position.distanceTo(goal)} m before it`);
  }finally{f.done();}
  const g=page({boxes:[[0,0,14,5,10]],eye:[0,6,40],target:[0,4,0]});try{
    g.wheel(...g.px(new THREE.Vector3(0,4.6,5)),-100,60);g.frame(30);assert.ok(g.camera.position.distanceTo(g.rts.pivot)<2.01);const p=g.camera.position.clone();g.wheel(800,5,-100,1,60);assert.equal(g.under(800,5),null);
    const step=g.camera.position.distanceTo(p);assert.ok(step>1.5,`${step} m a step`);
    g.wheel(800,5,-100,2000,2);g.frame(60);assert.ok(g.camera.position.y<=g.rts.farLimit()+1e-6&&Math.abs(g.camera.position.z)<=300+g.rts.farLimit(),`${g.camera.position.toArray()}`);
    const end=g.view();g.wheel(800,5,-100,5);g.frame(30);still(g,end,'at the end');g.wheel(800,5,100,3);g.frame(30);assert.ok(g.camera.position.distanceTo(end.p)>.5,'steps out still leave it');
  }finally{g.done();}
});

test('#10949 neither a chosen Soul nor a trackpad\'s last wheel steps lose the click',()=>{
  for(const [what,select,momentum] of [['choosing a Soul','s_a',0],['momentum',undefined,6]] as const){const f=page();try{
    const at=[520,560] as const,world=f.under(...at)!;f.click(...at,select);if(momentum)f.wheel(...at,-6,momentum,2);f.frame(60);f.held(what,world,...at);
    f.down(...at);f.drag(at,[150,40],()=>f.held(`${what}, then a drag`,world,...at));f.up(670,600);f.frame(5);
  }finally{f.done();}}
});

test('#10949 the first drag out of Broadcast turns round the pressed point and leaves no lit ring',()=>{
  const f=page({mode:'broadcast'}),eye=f.camera.position.clone(),aim=new THREE.Vector3(0,1,0);try{
    f.broadcast(()=>{f.camera.position.copy(eye);f.controls.target.copy(aim);f.camera.lookAt(aim);});f.frame(5);
    const at=[700,520] as const,v=f.view();f.down(...at);f.frame(2);assert.ok(f.turned(v)<1e-4&&f.rts.pivot.distanceTo(aim)<1e-6,'a press alone leaves Broadcast as it is');
    f.move(at[0]+4,at[1]);f.frame();f.move(at[0]+8,at[1]);f.now.mode='manual';f.camera.updateMatrixWorld();const world=f.under(...at)!;  // LiveWorld takes over at 6 px
    f.frame();f.drag([at[0]+8,at[1]],[150,-30],()=>{f.held('the drag that takes over',world,...at);assert.ok(f.ring()>.8,'the ring is lit in the drag');});
    f.up(at[0]+158,at[1]-30);f.frame(120);assert.equal(f.ring(),0,'and fades after it');
    f.click(...at);f.frame(120);assert.equal(f.ring(),0);
  }finally{f.done();}
  const g=page({mode:'broadcast'});try{const t=g.rts.pivot.clone(),v=g.view();g.click(400,700);g.frame(30);assert.equal(g.now.mode,'broadcast');still(g,v,'a click in Broadcast');assert.ok(g.rts.pivot.distanceTo(t)<1e-9);}finally{g.done();}
});

test('#10949 the wheel, the keys and a new press between two frames of a drag read the view as it is drawn',()=>{
  const f=page();try{
    const at=[1200,650] as const,world=f.under(...at)!;f.down(...at);f.drag(at,[80,20],()=>f.held('drag',world,...at),8);
    const off=(x:number,y:number,p=f.rts.pivot)=>Math.hypot(f.px(p)[0]-x,f.px(p)[1]-y);
    f.move(1290,675);f.wheel(1290,675,-100,1,0);f.frame();assert.ok(off(...at,world)<20,`the wheel in a drag does not re-aim the view: ${off(...at,world)} px`);f.frame(30);assert.ok(off(1290,675)<=1,'its point is the pivot');
    const held=f.rts.pivot.clone();f.move(1300,675);f.up(1300,675);f.down(500,600);f.frame();
    assert.ok(off(1290,675,held)<=1,`a press before the next frame does not re-aim the view: ${off(1290,675,held)} px`);assert.ok(off(500,600)<=1,'and sets its pivot');
  }finally{f.done();}
});

test('#10949 a drag stops where the view would pass straight down, the pressed point still at its place',()=>{
  for(const at of [[800,450],[800,250],[1300,300],[400,800]] as const){const f=page({boxes:HOUSES});try{
    const world=f.under(...at)!;f.down(...at);let last=f.view(),most=0;f.drag(at,[0,1500],()=>{f.held(`far down from ${at}`,world,...at);most=Math.max(most,f.turned(last));last=f.view();},150);
    assert.ok(most<4.2,`10 px a frame turn the view 4 degrees at most: ${most}`);f.up(at[0],at[1]+1500);f.frame(120);f.held(`far down from ${at}`,world,...at);
    assert.ok(f.camera.getWorldDirection(new THREE.Vector3()).y<-.8,'it came to look down');
  }finally{f.done();}}
});

test('#10949 a drag up to the ground: the eye stays above it, the pressed point at its place',()=>{
  for(const [ground,boxes] of [[flat,HOUSES],[hills,[]]] as [Ground,Box[]][]){const f=page({ground,boxes});try{
    const at=[1000,400] as const,world=f.under(...at)!;f.down(...at);f.drag(at,[60,-700],()=>f.held('at the ground',world,...at),60);f.up(1060,-300);f.frame(120);f.held('at the ground',world,...at);
  }finally{f.done();}}
});

test('#10949 zooming out where the land rises behind: the eye is lifted, the pivot stays in the world and the view does not turn',()=>{
  const f=page({ground:(_x,z)=>Math.max(0,z-45)*.9,eye:[0,8,40],target:[0,0,0]});try{
    const at=[800,600] as const,world=f.under(...at)!,v=f.view();f.wheel(...at,100,12);f.frame(30);
    assert.ok(f.camera.position.y>10,'lifted');assert.ok(f.turned(v)<1e-4,`turned ${f.turned(v)}`);assert.ok(f.rts.pivot.distanceTo(world)<.05,`${f.rts.pivot.distanceTo(world)} m`);
  }finally{f.done();}
});

test('#10949 a press ends what is left of the last drag\'s glide; the view does not turn round the new pivot',()=>{
  const f=page();try{
    f.down(800,450);f.drag([800,450],[300,0],()=>{},6);f.up(1100,450);f.frame(2);
    const world=f.under(520,560)!,v=f.view();f.down(520,560);f.frame(30);still(f,v,'a press in the glide');f.held('a press in the glide',world,520,560);
  }finally{f.done();}
});

test('#10949 a middle-drag and a Shift-drag (pan) leave the view as it is',()=>{
  for(const [what,o] of [['middle',{button:1}],['pan',{shiftKey:true}]] as const){const f=page();try{
    f.click(500,600);f.frame(5);const at=[1000,560] as const,world=f.under(...at)!,v=f.view();f.down(...at,o);f.drag(at,[30,90],()=>assert.ok(f.turned(v)<1e-4,`${what}: ${f.turned(v)}`),12);
    f.up(1030,650,o);f.frame(60);assert.ok(f.turned(v)<1e-4);assert.ok(f.camera.position.distanceTo(v.p)>.5,`${what} moved the eye`);
    if(what==='middle')f.held(what,world,...at);
  }finally{f.done();}}
});

test('#10949 after a head turn a press takes the view as it is: nothing eases back',()=>{
  const f=page();try{
    f.click(500,600);f.frame(3);f.send(f.canvas,'pointerdown',800,450,{button:2,pointerId:2});f.send(f.canvas,'pointermove',950,400,{pointerId:2});f.send(f.canvas.ownerDocument,'pointerup',950,400,{button:2,pointerId:2});f.frame(3);
    const v=f.view(),at=[700,620] as const,world=f.under(...at)!;f.down(...at);f.frame(30);still(f,v,'press after a head turn');f.held('press after a head turn',world,...at);
    f.drag(at,[120,30],()=>f.held('drag after a head turn',world,...at));
  }finally{f.done();}
});

test('#10949 a tap sets the pivot without a turn; a double click from there lands without a snap (#10950)',()=>{
  const f=page();try{
    const at=[1100,640] as const,world=f.under(...at)!,v=f.view(),touch={pointerType:'touch'},before=f.rts.pivot.clone();
    f.down(...at,touch);f.frame();assert.ok(f.rts.pivot.distanceTo(before)<1e-9,'a finger down is not yet a tap');f.up(...at,touch);f.rts.clickPivot({clientX:at[0],clientY:at[1],pointerType:'touch'});f.frame(30);
    still(f,v,'tap');f.held('tap',world,...at);
    f.send(f.canvas,'dblclick',...at);let last=f.view(),most=0;for(let i=0;i<110;i++){f.frame();most=Math.max(most,f.turned(last));last=f.view();}
    assert.ok(most<2,`no snap in the flight: ${most} degrees in a frame`);assert.ok(f.rts.pivot.distanceTo(world)<.05,'round the same place');assert.ok(Math.abs(f.camera.position.y-1.7)<.01,'at eye height');
  }finally{f.done();}
});

test('#10949 Follow keeps its own drag: a press there sets no pivot',()=>{
  const f=page({mode:'follow'});try{const t=f.rts.pivot.clone();f.click(400,700);f.frame(10);assert.ok(f.rts.pivot.distanceTo(t)<1e-9);assert.equal(f.now.mode,'follow');assert.deepEqual(f.rts.headLook,{yaw:0,pitch:0});}finally{f.done();}
});

test('#10949 math: heldEye puts the pivot at its place in any view, level, at the same distance, past straight down too',()=>{
  const pivot=new THREE.Vector3(3,2,-5),camera=new THREE.PerspectiveCamera();
  for(const place of [[0,0,-1],[.4,.2,-1],[-.5,-.35,-1],[.7,.4,-1]])for(let up=-89;up<=89;up+=8)for(let round=0;round<360;round+=45){
    const at=new THREE.Vector3(...place as [number,number,number]).normalize(),pitch=up*Math.PI/180,yaw=round*Math.PI/180,eye=heldEye(pivot,{yaw,pitch,place:at},30);
    camera.position.copy(eye);camera.lookAt(eye.clone().add(new THREE.Vector3(Math.sin(yaw)*Math.cos(pitch),Math.sin(pitch),-Math.cos(yaw)*Math.cos(pitch))));const seen=pivot.clone().sub(eye).normalize().applyQuaternion(camera.quaternion.clone().invert());
    assert.ok(seen.distanceTo(at)<1e-9,`${place} at ${up}, ${round}: ${seen.toArray()}`);assert.ok(Math.abs(eye.distanceTo(pivot)-30)<1e-9);
  }
});

const RAD=Math.PI/180;
test('#10949 looking steeply down, with the mouse past straight down: a press and a wheel step turn nothing',()=>{
  const f=page();try{
    for(const tilt of [60,66,70,72,75,80,84.6])for(const y of [600,700,800,880])for(const x of [800,300]){
      f.look([0,60*Math.sin(tilt*RAD),60*Math.cos(tilt*RAD)],[0,0,0]);const what=`tilt ${tilt}, press ${x},${y}`,v=f.view(),world=f.under(x,y)!;
      f.down(x,y);f.frame(3);still(f,v,what);f.held(what,world,x,y);f.up(x,y);f.frame(3);still(f,v,`${what}, released`);
      for(const way of [100,-100]){f.wheel(x,y,way);f.frame(20);assert.ok(f.turned(v)<1e-4,`${what}: a wheel step turned ${f.turned(v)}`);f.held(`${what}, wheel`,world,x,y);}
    }
    f.look([0,31,70],[0,0,0]);f.down(800,450);f.drag([800,450],[0,500],()=>{},20);f.up(800,950);f.frame(200);const v=f.view();
    assert.ok(Math.abs(Math.asin(f.camera.getWorldDirection(new THREE.Vector3()).y)/RAD+84.6)<.01,'a drag stops at 85 degrees, as a head turn does');
    f.wheel(900,600,100,1,30);assert.ok(f.turned(v)<1e-4,`after the drag a step out turned ${f.turned(v)}`);
  }finally{f.done();}
});

test('#10949 the mouse moving between two frames does not re-aim the view: a click finds what is seen',()=>{
  const f=page({boxes:HOUSES});try{
    for(const at of [[1200,650],[300,700],[1000,400]] as const){const world=f.under(...at)!,v=f.view();f.down(...at);f.frame(4);
      for(let i=1;i<=6;i++){f.move(at[0]+i%2,at[1]);still(f,v,`move ${i}`);}
      assert.ok(f.under(...at)!.distanceTo(world)<1e-6);f.up(...at);assert.ok(f.under(...at)!.distanceTo(world)<1e-6,'at the release');f.frame(30);}
  }finally{f.done();}
});

test('#10949 what the camera sees through is no place for the pivot: the wheel goes on through glass',()=>{
  const f=page({eye:[0,6,40],target:[0,3,0]});try{
    const glass=new THREE.Mesh(new THREE.PlaneGeometry(30,30),new THREE.MeshBasicMaterial({transparent:true,opacity:.1})),pane=new THREE.Group();glass.position.set(0,5,20);pane.userData.cameraTransparent=true;pane.add(glass);
    pane.updateMatrixWorld(true);const land=f.under(800,470)!;f.things.add(pane);
    f.down(800,470);f.frame();f.held('a press through it',land,800,470);f.up(800,470);f.wheel(800,470,-100,40);f.frame(30);assert.ok(f.camera.position.z<18,`stopped at z ${f.camera.position.z}`);
  }finally{f.done();}
});

test('#10949 a small wheel step after a drag leaves its glide; toward a far point it ends it',()=>{
  const f=page();try{
    f.down(800,450);f.drag([800,450],[200,0],()=>{},10);f.up(1000,450);let p=f.camera.position.clone();f.frame();const before=f.camera.position.distanceTo(p);
    f.send(f.canvas,'wheel',1000,450,{deltaY:-4});p=f.camera.position.clone();f.frame();const after=f.camera.position.distanceTo(p);assert.ok(before>2&&after>before*.85,`${before} m a frame, then ${after}`);
    f.frame(2);p=f.camera.position.clone();f.send(f.canvas,'wheel',800,170,{deltaY:-.1});f.frame();assert.ok(f.camera.position.distanceTo(f.rts.pivot)>100&&f.camera.position.distanceTo(p)<.5,`no leap: ${f.camera.position.distanceTo(p)} m, the point ${f.camera.position.distanceTo(f.rts.pivot)} m off`);
  }finally{f.done();}
});

test('#10949 round a far point a drag turns slower: the eye goes no farther than round one 60 m off, the point under the mouse',()=>{
  const f=page(),most=FULL_TURN_DISTANCE*40*RAD;try{  // 100 px are 40 degrees; the way along the circle at 60 m
    const went=(distance:number,by:readonly [number,number])=>{const tilt=12*RAD;f.look([0,distance*Math.sin(tilt),distance*Math.cos(tilt)],[0,0,0]);const world=f.under(800,450)!,v=f.view();
      assert.ok(Math.abs(f.camera.position.distanceTo(world)-distance)<.01);f.down(800,450);f.drag([800,450],by,()=>f.held(`${distance} m off`,world,800,450),10);f.up(800+by[0],450+by[1]);f.frame(200);f.held(`${distance} m off, after it`,world,800,450);
      return {rise:f.camera.position.y-v.p.y,far:f.camera.position.distanceTo(v.p),turn:f.turned(v)};};
    for(const by of [[0,100],[100,0]] as const){const near=went(20,by),at=went(FULL_TURN_DISTANCE,by);
      assert.ok(Math.abs(at.turn-near.turn)<.01&&(by[0]!==0||Math.abs(at.turn-40)<.5),`60 m and nearer: ${near.turn} and ${at.turn} degrees`);assert.ok(Math.abs(at.far/near.far-3)<.01,'as far as the distance says');
      for(const distance of [80,110,150]){const far=went(distance,by);assert.ok(far.rise<=most&&far.far<=most,`${distance} m off, ${by}: rises ${far.rise} m, goes ${far.far}; at 60 m ${at.rise}, ${at.far}`);
        assert.ok(far.far>at.far*.9,'and not stuck');}
      if(by[0]===0)for(const distance of [200,280])assert.ok(Math.abs(went(distance,by).turn-14)<.3,`${distance} m off: still a turn`);}
  }finally{f.done();}
});

/** Every press on a grid, looking 5 to 85 degrees down, dragged four ways at 10 px a frame, then a wheel step in and one out: the
 * most the view turns in a frame, and the farthest the pivot is from its place on the screen. */
function sweep(f:ReturnType<typeof page>){
  let turn=0,off=0,where='',n=0;const lens=(b:boolean,what:string)=>{if(b)where=what;};
  for(let tilt=5;tilt<=85;tilt+=8)for(const x of [60,450,800,1150,1540])for(const y of [40,250,450,650,860])for(const [dx,dy] of [[10,0],[-10,0],[0,10],[0,-10]] as const){
    f.look([0,1.5+60*Math.sin(tilt*RAD),60*Math.cos(tilt*RAD)],[0,1.5,0]);let last=f.view();n++;
    const see=(what:string,held=true)=>{const t=f.turned(last);last=f.view();lens(t>turn,`tilt ${tilt}, ${x},${y} ${dx},${dy}: ${what}`);turn=Math.max(turn,t);if(held){const [px,py]=f.px(f.rts.pivot);off=Math.max(off,Math.hypot(px-x,py-y));}};
    f.down(x,y);f.frame();see('press');for(let i=1;i<=24;i++){f.move(x+dx*i,y+dy*i);f.frame();see(`drag ${i}`);}
    f.up(x+dx*24,y+dy*24);for(let i=0;i<4;i++){f.frame();see('glide');}
    for(const way of [-100,100]){f.send(f.canvas,'wheel',x,y,{deltaY:way});for(let i=0;i<8;i++){f.frame();see(`wheel ${way}`);}}
  }
  return {turn,off,where,n};
}
test('#10949 every press from a view 5 to 85 degrees down, drags and wheel steps: no frame turns more than on main (3.66 degrees), the pivot at its place',()=>{
  for(const [ground,boxes] of [[flat,HOUSES],[hills,[]]] as [Ground,Box[]][]){const f=page({ground,boxes});try{
    const s=sweep(f);assert.equal(s.n,1100);assert.ok(s.turn<=3.66+.1,`${s.turn} degrees in a frame: ${s.where}`);assert.ok(s.off<=1,`${s.off} px from its place`);
  }finally{f.done();}}
});

test('#10950 a large mesh that changes every frame does not hold the wheel up: after 6 frames the ground is the point',()=>{
  const f=page({eye:[0,31,70]}),now=performance.now;try{
    const wave=new THREE.Mesh(new THREE.PlaneGeometry(400,400,120,120).rotateX(-Math.PI/2),new THREE.MeshBasicMaterial());wave.position.y=.02;f.things.add(wave);f.things.updateMatrixWorld(true);
    let t=0;performance.now=()=>t+=5;  // each look at the clock is 5 ms later: no frame finishes the mesh's cells
    const on=()=>{wave.geometry.attributes.position.needsUpdate=true;f.frame();};
    const from=f.camera.position.clone(),at=[900,500] as const;f.send(f.canvas,'wheel',...at,{deltaY:-300});
    let waited=0;while(waited<60&&f.camera.position.distanceTo(from)<1e-6){on();waited++;}
    assert.ok(waited<=8,`${waited} frames`);assert.ok(Math.abs(f.rts.pivot.y)<.05,'the ground');for(let i=0;i<60;i++)on();
    const gone=1-f.camera.position.distanceTo(f.rts.pivot)/from.distanceTo(f.rts.pivot);assert.ok(gone>.25,`the wheel went on: ${gone.toFixed(2)}`);
    const [x,y]=f.px(f.rts.pivot);assert.ok(Math.hypot(x-at[0],y-at[1])<=1,'under the mouse');
  }finally{performance.now=now;f.done();}
});

test('#10950 the wheel at a house of 1.5 million triangles, not prepared yet: its box stands in, the eye stops before it',()=>{
  for(const n of [300,600]){const f=page({eye:[0,20,60],target:[0,4,0]});let t=0;try{
    performance.now=()=>t+=5;  // no frame finishes the house's cells
    const m=new THREE.Mesh(new THREE.BoxGeometry(20,12,10,n,n,8),new THREE.MeshBasicMaterial());m.position.set(0,6,0);f.things.add(m);f.things.updateMatrixWorld(true);
    for(let i=0;i<40;i++)f.wheel(W/2,H/2,-120,1,1);f.frame(60);assert.ok(f.camera.position.z>5&&f.camera.position.distanceTo(f.rts.pivot)>=NEAR_LIMIT-.01,`${n}: ${f.camera.position.toArray()}`);
  }finally{f.done();}}
});

test('#10950 a land mesh that is not prepared is no box: over a valley the wheel goes down to the land; a house from straight above still stops it',()=>{
  const valley:Ground=(x)=>Math.min(40,Math.abs(x)*.8),f=page({ground:valley,eye:[0,90,30],target:[0,0,0]}),now=performance.now;let t=0;try{
    performance.now=()=>t+=5;  // no frame finishes the land's cells
    const land=f.things.children[0] as THREE.Mesh;const on=()=>{land.geometry.attributes.position.needsUpdate=true;f.frame();};
    for(let i=0;i<60;i++){f.send(f.canvas,'wheel',W/2,H/2,{deltaY:-120});on();}for(let i=0;i<60;i++)on();assert.ok(f.rts.pivot.y<2&&f.camera.position.y<20,`eye ${f.camera.position.toArray()}, pivot ${f.rts.pivot.toArray()}`);
  }finally{performance.now=now;f.done();}
  const g=page({eye:[0,60,2],target:[0,0,0]});try{
    performance.now=()=>t+=5;
    const m=new THREE.Mesh(new THREE.BoxGeometry(20,12,10,600,600,8),new THREE.MeshBasicMaterial());m.position.set(0,6,0);g.things.add(m);g.things.updateMatrixWorld(true);
    for(let i=0;i<40;i++)g.wheel(W/2,H/2,-120,1,1);g.frame(60);assert.ok(g.camera.position.y>12,`${g.camera.position.toArray()}`);
  }finally{g.done();}
});
