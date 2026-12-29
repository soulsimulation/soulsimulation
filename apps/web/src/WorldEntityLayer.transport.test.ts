import test from 'node:test';import assert from 'node:assert/strict';import * as THREE from 'three';import {registerHooks} from 'node:module';import {arrivalMark} from './arrival-marks.ts';
arrivalMark('card-done');
test('two-hand transport follows recorded native pose until persisted arrival, then releases override',async()=>{
 (globalThis as {location?:unknown}).location??=new URL('http://offline.invalid/w/fixture');
 const index=new URL('./gen-mesh/index.ts',import.meta.url).href,h=registerHooks({load(url,c,next){return url===index?{format:'module',shortCircuit:true,source:"export {meshFor} from './registry.ts';"}:next(url,c);}});
 const {WorldEntityLayer}=await import('./WorldEntityLayer.ts').finally(()=>h.deregister());const layer=new WorldEntityLayer(p=>p);layer.active=true;const a=layer as any;
 const entity={id:'load',name:'crate',def:'crate',in:{parent:'world'}},obj=new THREE.Group();a.thingsGroup.add(obj);a.model={entities:new Map([['load',entity]]),resolvedDef:()=>({tags:['upright-carry']}),ground:()=>({extent:[0,0,0,0]})};const zero=new THREE.Vector3();a.drawn.set('load',{obj,from:{p:zero,s:1},to:{p:zero.clone(),s:1},t0:0,dur:.001,defHash:'load',world:true,settled:true});
 const frame:any={body:{p:[0,0,0],yaw:0,state:{grip:{entity:'load'}}},load:{p:[3,.6,2],yaw:.8,state:{}}};
 layer.transportPoses(frame,['body']);layer.update(.016,30000);assert.deepEqual(obj.position.toArray(),[3,.6,2]);assert.ok(Math.abs(obj.rotation.y+.8)<1e-8);
 delete frame.body.state.grip;frame.load.p=[4,0,2];layer.transportPoses(frame,['body']);layer.update(.016,30016);assert.deepEqual(obj.position.toArray(),[4,0,2],'no snap back during final write-back lag');
 a.drawn.get('load').to.p.set(4,0,2);a.drawn.get('load').from.p.set(4,.07,2);frame.body.state.carryContactV1={item:'load'};layer.transportPoses(frame,['body']);layer.update(.016,30024);assert.equal(a.overrides.size,1,'release contact keeps native ownership even when world destination has arrived');assert.deepEqual(obj.position.toArray(),[4,0,2]);delete frame.body.state.carryContactV1;a.drawn.get('load').from.p.set(4,0,2);layer.transportPoses(frame,['body']);layer.update(.016,30032);assert.equal(a.transported.size,0);assert.equal(a.overrides.size,0);assert.deepEqual(obj.position.toArray(),[4,0,2]);
 // PC13 (#692): the recorded roll of a part being raised is drawn too, and let go of when the crew's hands leave it
 a.transported.clear();a.overrides.clear();a.overrideYaw.clear();obj.rotation.set(0,0,0);frame.body.state={grip:{entity:'load'}};frame.load={p:[3,1.8,2],yaw:.2,roll:1.1,state:{}};layer.transportPoses(frame,['body']);layer.update(.016,31000);assert.ok(Math.abs(obj.rotation.z-1.1)<1e-8,'turned');
 delete frame.body.state.grip;a.drawn.get('load').to.p.set(3,1.8,2);frame.load.roll=0;layer.transportPoses(frame,['body']);assert.equal(a.overrideRoll.has('load'),false);assert.equal(obj.rotation.z,0,'as the entity is');
 layer.dispose();
});

test('full native world quaternion wins over legacy ride/easing for both actual instance matrices and object roots',async()=>{
 const index=new URL('./gen-mesh/index.ts',import.meta.url).href,h=registerHooks({load(url,c,next){return url===index?{format:'module',shortCircuit:true,source:"export {meshFor} from './registry.ts';"}:next(url,c);}});
 const {WorldEntityLayer}=await import('./WorldEntityLayer.ts').finally(()=>h.deregister());
 for(const instanced of [false,true]){const layer=new WorldEntityLayer(p=>p);layer.active=true;const a=layer as any,obj=new THREE.Group(),zero=new THREE.Vector3();a.thingsGroup.add(obj);
  a.model={entities:new Map([['load',{id:'load',in:{parent:'world'}}]]),resolvedDef:()=>({}),ground:()=>({extent:[0,0,0,0]})};
  const proto=new THREE.Group();proto.add(new THREE.Mesh(new THREE.BoxGeometry(1,2,3),new THREE.MeshStandardMaterial()));if(instanced)a.instancer.ensure('native',proto);
  a.drawn.set('load',{obj,from:{p:zero,s:1},to:{p:new THREE.Vector3(99,0,99),s:1},t0:0,dur:10,defHash:'load',world:true,settled:true,...(instanced?{inst:'native'}:{})});
  a.overrides.set('load',new THREE.Vector3(77,0,77));a.overrideYaw.set('load',.9);
  for(const angle of [0,.8,1.5]){const q=new THREE.Quaternion().setFromEuler(new THREE.Euler(.4,angle,-.7,'XYZ')),p:[number,number,number]=[1,.8,2];layer.nativeTransportPoses({load:{p,q:[q.w,q.x,q.y,q.z]}});layer.update(.016,31000+angle*1000);
   const matrix=instanced?(()=>{const m=new THREE.Matrix4(),pool=a.instancer.pools.get('native');pool.meshes[0].getMatrixAt(pool.slots.get('load'),m);return m;})():(obj.updateMatrixWorld(true),obj.matrixWorld);
   const expected=new THREE.Matrix4().compose(new THREE.Vector3(...p),q,new THREE.Vector3(1,1,1));assert(Math.max(...matrix.elements.map((n,i)=>Math.abs(n-expected.elements[i])))<1e-6,`${instanced?'instance':'root'} retains all quaternion axes`);
  }
  layer.nativeTransportPoses({});a.overrides.clear();a.overrideYaw.clear();a.drawn.get('load').to.p.set(5,0,6);a.drawn.get('load').from.p.set(5,0,6);layer.update(.016,51000);assert.deepEqual(obj.position.toArray(),[5,0,6],'removing native observation releases ownership');layer.dispose();
 }
});

test('#7084: a part redrawn mid-carry is inside its pool\'s culling sphere on the frame it is placed', async () => {
 const index=new URL('./gen-mesh/index.ts',import.meta.url).href,h=registerHooks({load(url,c,next){return url===index?{format:'module',shortCircuit:true,source:"export {meshFor} from './registry.ts';"}:next(url,c);}});
 const {WorldEntityLayer}=await import('./WorldEntityLayer.ts').finally(()=>h.deregister());
 const layer=new WorldEntityLayer(p=>p);layer.active=true;const a=layer as any,zero=new THREE.Vector3();
 a.model={entities:new Map([['load',{id:'load',in:{parent:'world'}}],['other',{id:'other',in:{parent:'world'}}]]),resolvedDef:()=>({}),ground:()=>({extent:[0,0,0,0]})};
 const proto=new THREE.Group();proto.add(new THREE.Mesh(new THREE.BoxGeometry(1,2,3),new THREE.MeshStandardMaterial()));a.instancer.ensure('frame',proto);
 // another thing of the same kind, far off, settled in the pool; the pool's sphere is measured around it
 a.instancer.set('frame','other',new THREE.Vector3(100,0,100),0,1);a.instancer.updateBounds();
 // the carried part was redrawn by a diff (its tilt changed): a new drawn record, its slot not yet taken
 a.drawn.set('load',{obj:new THREE.Object3D(),from:{p:zero,s:1},to:{p:zero.clone(),s:1},t0:0,dur:2.5,defHash:'load:tilt',inst:'frame',settled:false});
 const p:[number,number,number]=[1,.8,2];layer.nativeTransportPoses({load:{p,q:[1,0,0,0]}});layer.update(.016,40000);
 const mesh=a.instancer.pools.get('frame').meshes[0] as THREE.InstancedMesh;
 assert.ok(!mesh.frustumCulled||mesh.boundingSphere!.containsPoint(new THREE.Vector3(...p)),'the part is drawn this frame, not culled until the next');
 layer.dispose();
});

test('#9849: looking back, a thing is where it was then and hidden while it is in a hand; back in the present it lies and is turned as it is', async () => {
 const index=new URL('./gen-mesh/index.ts',import.meta.url).href,h=registerHooks({load(url,c,next){return url===index?{format:'module',shortCircuit:true,source:"export {meshFor} from './registry.ts';"}:next(url,c);}});
 const {WorldEntityLayer}=await import('./WorldEntityLayer.ts').finally(()=>h.deregister());const {setHeldKindResolver}=await import('./v2-engine/held-kind.ts');
 const entry={id:'n-1',kind:'fixture:thing',parent:'b',slot:1,pos:[0,0,0],rot:[1,0,0,0]} as never,then={p:[1,.5,2] as [number,number,number],q:[Math.SQRT1_2,0,Math.SQRT1_2,0] as [number,number,number,number]};
 for(const instanced of [false,true]){const layer=new WorldEntityLayer(p=>p);layer.active=true;const a=layer as any,obj=new THREE.Group(),today=new THREE.Vector3(5,0,6);a.thingsGroup.add(obj);
  a.model={entities:new Map([['thing',{id:'thing',in:{parent:'world'},r:[.7,.1,.2]}]]),resolvedDef:()=>({}),ground:()=>({extent:[0,0,0,0]}),worldPose:()=>({x:5,y:0,z:6,yaw:.7,s:1})};
  const proto=new THREE.Group();proto.add(new THREE.Mesh(new THREE.BoxGeometry(1,2,3),new THREE.MeshStandardMaterial()));if(instanced)a.instancer.ensure('native',proto);
  obj.position.copy(today);obj.rotation.set(.1,.7,.2);a.drawn.set('thing',{obj,from:{p:today.clone(),s:1},to:{p:today.clone(),s:1},t0:0,dur:.001,defHash:'thing',world:true,settled:true,...(instanced?{inst:'native'}:{})});
  let now=30000;const frame=(pose?:typeof then|null)=>{layer.nativeTransportPoses({});layer.pastThings(pose===undefined?undefined:{thing:{entry,pose}});layer.update(.016,now+=16);return {seen:layer.keptView('thing')!.visible,p:obj.position.toArray(),turn:obj.rotation.toArray().slice(0,3)};};
  const before=frame();assert.deepEqual([before.seen,before.p],[true,[5,0,6]]);
  const past=frame(then);assert.deepEqual([past.seen,past.p],[true,[1,.5,2]]);assert.ok(Math.abs(obj.quaternion.y-Math.SQRT1_2)<1e-6);
  assert.equal(frame(null).seen,false,'in a hand, so not here');assert.equal(frame(null).seen,false);assert.equal(frame(then).seen,true,'laid down again');assert.equal(frame(null).seen,false);
  const back=frame();assert.deepEqual([back.seen,back.p],[true,[5,0,6]]);back.turn.forEach((v,i)=>assert.ok(Math.abs((v as number)-[.1,.7,.2][i])<1e-9,'turned as it is now'));assert.equal(a.past.size,0);
  // what the layer does not have today is made from its record, once, and let go of with the past
  let made=0,gone=0;const undo=setHeldKindResolver(()=>({}) as never);layer.heldPicture=(()=>{made++;const object=new THREE.Group();return {object,grip:[0,0,0],bounds:{min:[0,0,0],max:[1,1,1]},dispose(){gone++;object.removeFromParent();}};}) as never;
  const copy=(pose:typeof then|null)=>{layer.pastThings({other:{entry,pose}});return a.past.get('other').made?.object as THREE.Object3D|undefined;};
  assert.equal(copy(null),undefined,'nothing is made for a thing that is in a hand');const world=a.model,real=layer.heldPicture;a.model=null;layer.heldPicture=(()=>null) as never;assert.equal(copy(then),undefined);a.model=world;layer.heldPicture=real;
  const o=copy(then)!;assert.deepEqual([o.visible,o.position.toArray(),o.parent===a.thingsGroup],[true,[1,.5,2],true]);
  assert.equal(copy(null)!.visible,false);assert.equal(copy(then),o);layer.pastThings();assert.deepEqual([made,gone,o.parent],[1,1,null]);undo();layer.dispose();
 }
});

test('looking back, a picture that is lent is drawn while it is told, and is its keeper\'s when the past ends', async () => {
 const index=new URL('./gen-mesh/index.ts',import.meta.url).href,h=registerHooks({load(url,c,next){return url===index?{format:'module',shortCircuit:true,source:"export {meshFor} from './registry.ts';"}:next(url,c);}});
 const {WorldEntityLayer}=await import('./WorldEntityLayer.ts').finally(()=>h.deregister());
 const layer=new WorldEntityLayer(p=>p);layer.active=true;const a=layer as any;let gone=0;
 const picture=()=>{const object=new THREE.Group();return{object,dispose(){gone++;object.removeFromParent();}};},one=picture(),two=picture(),pose={p:[1,0,2] as [number,number,number],q:[1,0,0,0] as [number,number,number,number]};
 const shown=(o:THREE.Object3D)=>o.parent===a.thingsGroup&&o.visible,still=layer.staticRevision;
 layer.pastThings({'x@then':{pose,made:one}});assert.deepEqual([shown(one.object),one.object.position.toArray()],[true,[1,0,2]]);assert.ok(layer.staticRevision>still,'its shadow is drawn');
 layer.pastThings({'x@then':{pose,made:two}});assert.deepEqual([shown(one.object),shown(two.object)],[false,true],'another shape takes its place in one step');
 layer.pastThings();assert.deepEqual([shown(two.object),gone,a.past.size],[false,0,0],'out of the scene, and not thrown away');
 layer.pastThings({'x@then':{pose,made:two}});assert.ok(shown(two.object),'shown again as it was made');layer.dispose();
});

test('#11606: a ride the page holds in its native pose stays there, and its platform goes round with its seats', async () => {
 const index=new URL('./gen-mesh/index.ts',import.meta.url).href,h=registerHooks({load(url,c,next){return url===index?{format:'module',shortCircuit:true,source:"export {meshFor} from './registry.ts';"}:next(url,c);}});
 const {WorldEntityLayer}=await import('./WorldEntityLayer.ts').finally(()=>h.deregister());
 const layer=new WorldEntityLayer(p=>p);layer.active=true;const a=layer as any,obj=new THREE.Group(),wheel=new THREE.Group(),zero=new THREE.Vector3();wheel.name='role:wheel';obj.add(wheel);a.thingsGroup.add(obj);
 const entity={id:'ride',def:'ride',in:{parent:'world'}},def={components:{spin:{axis:'y',rpm:0,role:'wheel'}},tags:[]};
 a.model={entities:new Map([['ride',entity]]),resolvedDef:()=>def,ground:()=>({extent:[0,0,0,0]})};
 a.drawn.set('ride',{obj,from:{p:zero,s:1},to:{p:zero.clone(),s:1},t0:0,dur:.001,defHash:'ride',world:true,settled:false,k:0,motion:{entity,def,yaw:0}});
 const p:[number,number,number]=[3,0,2],q=new THREE.Quaternion().setFromEuler(new THREE.Euler(0,.8,0));
 for(const [k,angle] of [0,1.2,2.9].entries()){layer.nativeTransportPoses({ride:{p,q:[q.w,q.x,q.y,q.z]}});layer.seatTurn('ride',{axis:'y',angle});layer.update(.016,40000+k*16);
  assert.ok(Math.abs(wheel.rotation.y-angle)<1e-9,`the platform at ${angle}`);assert.deepEqual(obj.position.toArray(),p);assert.ok(obj.quaternion.angleTo(q)<1e-6,'the thing itself is turned as the world has it');}
 layer.dispose();
});
