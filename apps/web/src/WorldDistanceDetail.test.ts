import {test} from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import {WorldDistanceDetail} from './WorldDistanceDetail.ts';
import {PHONE_DETAIL,pickQualityTier} from './quality-tier.ts';

test('quality tier: phones get the phone tier, desktops and overrides as asked', () => {
  assert.equal(pickQualityTier({search:'',coarsePointer:true,screen:[390,844]}).tier,'phone');
  assert.equal(pickQualityTier({search:'',coarsePointer:true,screen:[1024,1366]}).tier,'full');   // a large tablet keeps full detail
  assert.equal(pickQualityTier({search:'',coarsePointer:false,screen:[390,844]}).tier,'full');    // a narrow desktop window is not a phone
  assert.equal(pickQualityTier({search:'',coarsePointer:true,screen:[1280,800],deviceMemory:2}).tier,'phone');
  assert.equal(pickQualityTier({search:'?quality=full',coarsePointer:true,screen:[390,844]}).tier,'full');
  assert.equal(pickQualityTier({search:'?quality=phone',coarsePointer:false,screen:[2560,1440]}).tier,'phone');
  const full=pickQualityTier({search:'',coarsePointer:false,screen:[1440,900]});
  assert.deepEqual([full.maxPixelRatio,full.shadowMapSize],[2,2048]);   // desktop: same pixels and shadows
  assert.ok(full.detail&&full.detail.minRadiusPx<=1,'desktop: distance detail under one CSS pixel (PERF-EDEN)');
  assert.equal(pickQualityTier({search:'?desktopDetail=0',coarsePointer:false,screen:[1440,900]}).detail,null);
});

type Rec={mesh:THREE.Mesh;radius:number;list:unknown;ancestor?:{object:THREE.Object3D}};
const records=(d:WorldDistanceDetail)=>{const v=d as unknown as {loose:Rec[];still:Rec[]};return [...v.loose,...v.still];};
const record=(d:WorldDistanceDetail,m:THREE.Mesh)=>records(d).find(c=>c.mesh===m);
function scene(){
  const root=new THREE.Scene(),camera=new THREE.PerspectiveCamera(45,390/844,0.1,2400);camera.position.set(0,2,0);camera.lookAt(0,2,-1);
  const box=(r:number,z:number,name:string)=>{const m=new THREE.Mesh(new THREE.SphereGeometry(r,8,4),new THREE.MeshBasicMaterial());m.name=name;m.position.set(0,2,z);m.castShadow=true;root.add(m);return m;};
  const near=box(0.1,-5,'cup near'),far=box(0.1,-200,'cup far'),house=box(8,-200,'house far'),bench=box(1,-80,'bench mid');
  const body=new THREE.SkinnedMesh(new THREE.SphereGeometry(0.1,8,4),new THREE.MeshBasicMaterial());body.position.set(0,2,-300);root.add(body);
  const sky=box(0.1,-500,'sky');sky.frustumCulled=false;
  root.updateMatrixWorld(true);
  return {root,camera,near,far,house,bench,body,sky};
}

test('distance detail: far small meshes are not drawn and small far casters drop their shadow, render-time only', () => {
  const s=scene(),detail=new WorldDistanceDetail(PHONE_DETAIL);
  detail.apply(s.root,s.camera,844);
  // a 10 cm cup at 200 m is 0.2 px of radius on a phone: not drawn; the same cup at 5 m and an 8 m house at 200 m are
  assert.equal(s.far.visible,false);assert.equal(s.near.visible,true);assert.equal(s.house.visible,true);
  assert.equal(s.bench.visible,true);assert.equal(s.bench.castShadow,false);   // 1 m bench at 80 m: drawn, no shadow
  assert.equal(s.near.castShadow,true);assert.equal(s.house.castShadow,true);
  assert.equal(s.body.visible,true);assert.equal(s.sky.visible,true);         // bodies and unculled overlays untouched
  assert.equal(detail.stats.culled,1);assert.equal(detail.stats.shadowSkipped,1);
  detail.restore();
  assert.equal(s.far.visible,true);assert.equal(s.bench.castShadow,true);
});

test('distance detail: follows moving and scaled meshes and the camera', () => {
  const s=scene(),detail=new WorldDistanceDetail(PHONE_DETAIL);
  s.far.scale.setScalar(50);s.root.updateMatrixWorld(true);   // a 5 m object at 200 m is kept
  detail.apply(s.root,s.camera,844);assert.equal(s.far.visible,true);detail.restore();
  s.far.scale.setScalar(1);s.camera.position.set(0,2,-195);s.root.updateMatrixWorld(true);
  detail.apply(s.root,s.camera,844);assert.equal(s.far.visible,true);assert.equal(s.near.visible,false);detail.restore();
  assert.equal(s.near.visible,true);
});

test('far bodies stay drawn but stop casting shadows on phones; near bodies and desktops keep them', () => {
  const s=scene();s.body.castShadow=true;
  const nearBody=new THREE.SkinnedMesh(new THREE.SphereGeometry(0.4,8,4),new THREE.MeshBasicMaterial());nearBody.position.set(0,1,-10);nearBody.castShadow=true;s.root.add(nearBody);s.root.updateMatrixWorld(true);
  const phone=new WorldDistanceDetail(PHONE_DETAIL);phone.apply(s.root,s.camera,844);
  assert.equal(s.body.visible,true);assert.equal(s.body.castShadow,false);assert.equal(nearBody.castShadow,true);assert.equal(phone.stats.bodyShadowsSkipped,1);
  phone.restore();assert.equal(s.body.castShadow,true,'restored after the frame');
  // PERF-EDEN: the desktop tier too stops a body 300 m away from casting (beyond 60 m); the release-0.6 tier (?desktopDetail=1) keeps every body's shadow
  const desk=new WorldDistanceDetail(pickQualityTier({search:'',coarsePointer:false,screen:[1440,900]}).detail!);desk.apply(s.root,s.camera,900);
  assert.equal(s.body.castShadow,false);assert.equal(nearBody.castShadow,true);assert.equal(desk.stats.bodyShadowsSkipped,1);desk.restore();assert.equal(s.body.castShadow,true);
  const old=new WorldDistanceDetail(pickQualityTier({search:'?desktopDetail=1',coarsePointer:false,screen:[1440,900]}).detail!);old.apply(s.root,s.camera,900);
  assert.equal(s.body.castShadow,true);assert.equal(old.stats.bodyShadowsSkipped,0);old.restore();
});

test('PERF-PASSES: a mesh inside a frozen thing keeps its world sphere while the freeze lasts; the same answers, and it follows a thaw and a move', () => {
  const s=scene(),detail=new WorldDistanceDetail(PHONE_DETAIL);
  // the far cup and the bench hang from "things" the layer froze: userData.frozenDrawn with a `frozen` list that a new freeze replaces
  const thing=new THREE.Group();s.root.add(thing);thing.add(s.far,s.bench);let frozen:{frozen?:unknown}={frozen:[]};thing.userData.frozenDrawn=frozen;s.root.updateMatrixWorld(true);
  detail.apply(s.root,s.camera,844);
  assert.equal(s.far.visible,false);assert.equal(s.bench.castShadow,false);assert.equal(s.near.visible,true);detail.restore();
  assert.equal(record(detail,s.far)!.list,frozen.frozen,'the far cup cached its world sphere against the freeze');
  assert.equal(record(detail,s.near)!.list,undefined,'a loose mesh caches nothing');
  // the thing thaws (its list goes), moves next to the camera, and freezes again with a new list: the cup is seen at its new place
  frozen.frozen=undefined;thing.position.set(0,0,195);s.root.updateMatrixWorld(true);
  detail.apply(s.root,s.camera,844);assert.equal(s.far.visible,true,'thawed: read from its matrix again');detail.restore();
  frozen={frozen:[]};thing.userData.frozenDrawn=frozen;detail.apply(s.root,s.camera,844);assert.equal(s.far.visible,true);assert.equal(record(detail,s.far)!.list,frozen.frozen,'cached against the new freeze');detail.restore();
  // while frozen the cache is trusted: the camera moving is still followed (distance is per frame)
  s.camera.position.set(0,2,400);s.root.updateMatrixWorld(true);detail.apply(s.root,s.camera,844);assert.equal(s.far.visible,false,'a 10 cm cup 205 m away');detail.restore();
});

test('shared ancestors are read once per apply, with current visibility and nearest freeze marker on every frame',()=>{
  const root=new THREE.Scene(),outer=new THREE.Group(),inner=new THREE.Group(),camera=new THREE.PerspectiveCamera(45,390/844,.1,2400);
  root.add(outer);outer.add(inner);camera.position.set(0,2,0);
  let shown=true,reads=0,freezeReads=0,mark:{frozen?:unknown}={frozen:[]};
  Object.defineProperty(outer,'visible',{get:()=>{reads++;return shown;},set:v=>{shown=v;},configurable:true});
  Object.defineProperty(outer.userData,'frozenDrawn',{get:()=>{freezeReads++;return mark;},configurable:true});
  const nested:unknown[]=[],meshes:THREE.Mesh[]=[];inner.userData.frozenDrawn={frozen:nested};
  for(let i=0;i<128;i++){const m=new THREE.Mesh(new THREE.SphereGeometry(.1,8,4),new THREE.MeshBasicMaterial());m.position.set(0,2,-200);m.castShadow=true;inner.add(m);meshes.push(m);}
  root.updateMatrixWorld(true);const detail=new WorldDistanceDetail(PHONE_DETAIL);
  const lists=(list:unknown)=>meshes.every(m=>record(detail,m)!.list===list);
  detail.apply(root,camera,844);assert.equal(reads,1);assert.equal(freezeReads,1);assert.ok(meshes.every(m=>!m.visible));assert.ok(lists(nested),'nearest marker still wins');detail.restore();
  shown=false;reads=freezeReads=0;detail.apply(root,camera,844);assert.equal(reads,1);detail.restore();assert.ok(meshes.every(m=>m.visible&&m.castShadow),'nothing under a hidden ancestor stays changed');
  shown=true;mark={};delete inner.userData.frozenDrawn;outer.position.z=195;root.updateMatrixWorld(true);reads=freezeReads=0;
  detail.apply(root,camera,844);assert.equal(reads,1);assert.equal(freezeReads,1);assert.ok(meshes.every(m=>m.visible&&m.castShadow));assert.ok(lists(undefined),'thaw is seen on the next apply');detail.restore();
  mark={frozen:[]};detail.apply(root,camera,844);assert.ok(lists(mark.frozen));detail.dispose();
});

test('a mesh under a hidden parent mesh is skipped, and a mesh that changes its parent follows the new one at once',()=>{
  const root=new THREE.Scene(),group=new THREE.Group(),hidden=new THREE.Group(),camera=new THREE.PerspectiveCamera(45,390/844,.1,2400);
  root.add(group,hidden);hidden.visible=false;camera.position.set(0,2,0);
  const mesh=new THREE.Mesh(new THREE.SphereGeometry(.1,8,4),new THREE.MeshBasicMaterial()),child=new THREE.Mesh(new THREE.SphereGeometry(8,8,4),new THREE.MeshBasicMaterial());
  mesh.position.set(0,2,-200);mesh.castShadow=child.castShadow=true;mesh.add(child);group.add(mesh);root.updateMatrixWorld(true);
  const detail=new WorldDistanceDetail(PHONE_DETAIL);detail.apply(root,camera,844);
  assert.equal(mesh.visible,false);assert.equal(child.visible,true);assert.equal(child.castShadow,true,'child is skipped after its parent mesh is culled');detail.restore();
  hidden.add(mesh);root.updateMatrixWorld(true);detail.apply(root,camera,844);assert.equal(mesh.visible,true,'the hidden parent is seen in the same picture and the mesh skipped');assert.equal(child.castShadow,true);detail.dispose();
  assert.equal(records(detail).length,0,'disposing lets go of every mesh');
  let listening=0;root.traverse(o=>{listening+=(o as unknown as {_listeners?:{childadded?:unknown[]}})._listeners?.childadded?.length??0;});assert.equal(listening,0,'and listens to nobody');
});

function pool(){
  const root=new THREE.Scene(),camera=new THREE.PerspectiveCamera(45,1,0.1,2400);camera.position.set(0,2,5);camera.lookAt(0,2,0);
  const mesh=new THREE.InstancedMesh(new THREE.SphereGeometry(.08,8,4),new THREE.MeshBasicMaterial(),8);mesh.count=1;mesh.frustumCulled=true;root.add(mesh);root.updateMatrixWorld(true);
  return {root,camera,mesh};
}
const options={minRadiusPx:1,shadowNear:40,shadowPerMetre:20,shadowMaxRadius:6,standInDistance:Infinity,rescanFrames:90};

test('distance detail: an instanced pool hidden at scale 0 during a scan is drawn as soon as it is shown again, with no new scan', () => {
  const {root,camera,mesh}=pool(),detail=new WorldDistanceDetail(options);
  mesh.boundingSphere=new THREE.Sphere(new THREE.Vector3(0,2,0),0);   // every instance at scale 0: what EntityInstancer.updateBounds leaves
  detail.apply(root,camera,800);assert.equal(mesh.visible,false,'nothing to draw while it has no size');detail.restore();
  mesh.boundingSphere.radius=.16;                                     // shown again, 1 frame after the scan
  detail.apply(root,camera,800);assert.equal(mesh.visible,true,'drawn on the next frame');detail.restore();
});

test('distance detail: an instanced pool is judged where its instances are now, not where the scan saw them', () => {
  const {root,camera,mesh}=pool(),detail=new WorldDistanceDetail(options);
  mesh.boundingSphere=new THREE.Sphere(new THREE.Vector3(0,2,-3000),.16);
  detail.apply(root,camera,800);assert.equal(mesh.visible,false,'far away: under a pixel');detail.restore();
  mesh.boundingSphere.center.set(0,2,0);
  detail.apply(root,camera,800);assert.equal(mesh.visible,true,'carried here since the scan');detail.restore();
});

test('P2 churn: render-time lists are reused across frames, every change is undone and no mesh is held after restore', () => {
  const s=scene(),detail=new WorldDistanceDetail(PHONE_DETAIL);s.body.castShadow=true;
  const thing=new THREE.Group();s.root.add(thing);thing.add(s.bench);thing.userData.frozenDrawn={frozen:[]};s.root.updateMatrixWorld(true);
  const lists=detail as unknown as {hidden:unknown[];noShadow:unknown[]};
  for(let frame=0;frame<5;frame++){
    detail.apply(s.root,s.camera,844);
    assert.deepEqual([s.far.visible,s.bench.castShadow,s.body.castShadow],[false,false,false],'frame '+frame);
    assert.deepEqual([detail.stats.culled,detail.stats.shadowSkipped,detail.stats.bodyShadowsSkipped],[1,1,1]);
    detail.restore();
    assert.deepEqual([s.far.visible,s.bench.castShadow,s.body.castShadow],[true,true,true],'restored '+frame);
    assert.ok([...lists.hidden,...lists.noShadow].every(m=>m===null),'no mesh retained after restore');
  }
  const hiddenStore=lists.hidden;detail.apply(s.root,s.camera,844);assert.equal(lists.hidden,hiddenStore,'the same array, not a regrown one');
  detail.dispose();assert.equal(s.far.visible,true);assert.equal(lists.hidden.length,0);
});

test('P2 rescan: candidates and ancestry records are reused; removals, reparenting and new geometry are followed', () => {
  const s=scene(),detail=new WorldDistanceDetail({...PHONE_DETAIL,rescanFrames:1});
  const thing=new THREE.Group(),other=new THREE.Group();s.root.add(thing,other);thing.add(s.far);thing.userData.frozenDrawn={frozen:[]};s.root.updateMatrixWorld(true);
  detail.apply(s.root,s.camera,844);detail.restore();
  const first=record(detail,s.far)!;
  assert.equal(first.ancestor?.object,thing);assert.equal(s.far.visible,true);
  detail.apply(s.root,s.camera,844);assert.equal(s.far.visible,false);detail.restore();
  assert.equal(record(detail,s.far),first,'the same candidate');
  other.add(s.far);s.root.updateMatrixWorld(true);detail.apply(s.root,s.camera,844);detail.restore();
  assert.equal(first.ancestor?.object,other,'a reparented mesh gets its new chain');
  s.far.geometry=new THREE.SphereGeometry(20,8,4);detail.apply(s.root,s.camera,844);assert.equal(first.radius,20);assert.equal(s.far.visible,true,'a new, larger geometry is drawn');detail.restore();
  const count=records(detail).length;s.near.removeFromParent();detail.apply(s.root,s.camera,844);detail.restore();
  assert.equal(records(detail).length,count-1);assert.ok(!record(detail,s.near),'a removed mesh is no longer a candidate');
});

/** The rules asked of every mesh from its matrix, as each picture did before #10669: what is not drawn, and what casts no shadow.
 *  One that came since the last picture (not in `known`) is drawn whole: nothing has given it its matrix yet. */
function plain(root:THREE.Object3D,camera:THREE.PerspectiveCamera,height:number,o:typeof options,known:Set<THREE.Object3D>){
  const none=new Set<string>(),px=height/(2*Math.tan(camera.fov*Math.PI/360))*camera.zoom,at=new THREE.Vector3(),e=new THREE.Vector3();
  const walk=(obj:THREE.Object3D)=>{
    if(!obj.visible)return;const m=obj as THREE.Mesh;
    if(m.isMesh&&known.has(m)&&m.frustumCulled&&!m.userData.keepDetail){
      const s=(m as THREE.InstancedMesh).boundingSphere??m.geometry.boundingSphere!,r=s.radius*e.setFromMatrixScale(m.matrixWorld).toArray().reduce((a,b)=>Math.max(a,b)),d=at.copy(s.center).applyMatrix4(m.matrixWorld).distanceTo(camera.position)-r;
      if(d>0&&r*px/d<o.minRadiusPx){none.add('hidden '+m.name);return;}
      if(d>0&&m.castShadow&&r<o.shadowMaxRadius&&d>o.shadowNear+o.shadowPerMetre*r)none.add('no shadow '+m.name);
    }
    for(const c of obj.children)walk(c);
  };walk(root);return [...none].sort();
}
/** The same of a picture as this pass left it, before `restore`. */
function left(root:THREE.Object3D,before:Map<THREE.Object3D,[boolean,boolean]>){
  const none:string[]=[];const walk=(o:THREE.Object3D)=>{const [v,c]=before.get(o)!;if(!v)return;if(!o.visible){none.push('hidden '+o.name);return;}if(c&&!o.castShadow)none.push('no shadow '+o.name);o.children.forEach(walk);};walk(root);return none.sort();
}
const seeded=(n:number)=>()=>{n=(n+0x6d2b79f5)|0;let t=Math.imul(n^n>>>15,1|n);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296;};

test('#10669: over a long walk, with everything that can happen on the way, the answers are those of asking every mesh in every picture',()=>{
  const rnd=seeded(7),between=(a:number,b:number)=>a+(b-a)*rnd(),pick=<T>(l:T[])=>l[Math.floor(rnd()*l.length)];
  const root=new THREE.Scene(),town=new THREE.Group(),camera=new THREE.PerspectiveCamera(45,1.6,.1,4000),o={...options,shadowPerMetre:12};root.name='scene';town.name='town';root.add(town);
  type Thing=THREE.Group&{userData:{frozenDrawn?:{frozen?:unknown}}};const things:Thing[]=[];let names=0,revision=0;
  const freeze=(t:Thing)=>{t.updateMatrixWorld(true);t.userData.frozenDrawn={frozen:[]};revision++;},thaw=(t:Thing)=>{if(t.userData.frozenDrawn){delete t.userData.frozenDrawn;revision++;}};
  const mesh=()=>{const m=new THREE.Mesh(new THREE.SphereGeometry(Math.exp(between(-4,2)),6,4));m.geometry.computeBoundingSphere();m.name='m'+names++;m.castShadow=rnd()<.8;m.position.set(between(-3,3),between(0,4),between(-3,3));return m;};
  const thing=()=>{const t=new THREE.Group() as Thing;t.name='t'+names++;const part=new THREE.Group();part.name=t.name+' part';t.add(part);for(let i=0;i<4;i++)(rnd()<.5?t:part).add(mesh());t.position.set(between(-300,300),0,between(-300,300));town.add(t);things.push(t);return t;};
  for(let i=0;i<150;i++){const t=thing();if(i%5)freeze(t);}
  const pool=new THREE.InstancedMesh(new THREE.SphereGeometry(.1,6,4),new THREE.MeshBasicMaterial(),4);pool.name='pool';pool.castShadow=true;pool.boundingSphere=new THREE.Sphere(new THREE.Vector3(),1);root.add(pool);
  const detail=new WorldDistanceDetail(o),goal=new THREE.Vector3();let height=900,asked=0,pictures=0,known=0,met=new Set<THREE.Object3D>();root.traverse(x=>met.add(x));camera.position.set(0,2,0);
  const events:(()=>void)[]=[
    ()=>{camera.position.set(between(-300,300),between(1,120),between(-300,300));},                 // a cut
    ()=>{camera.fov=between(20,70);},()=>{camera.zoom=between(1,3);},()=>{height=pick([500,900,1400]);},
    ()=>{const t=pick(things);thaw(t);t.position.x+=between(-200,200);},                            // thawed and moved
    ()=>{const t=pick(things);thaw(t);t.scale.setScalar(between(.3,3));t.updateMatrixWorld(true);freeze(t);},
    ()=>{const t=pick(things);if(!t.userData.frozenDrawn)freeze(t);},
    ()=>{const t=pick(things);t.visible=!t.visible;},
    ()=>{const m=pick(pick(things).children) as THREE.Mesh;m.visible=!m.visible;},
    ()=>{freeze(thing());},()=>{thing();},                                                          // two that arrive
    ()=>{const t=things.splice(Math.floor(rnd()*things.length),1)[0];thaw(t);t.removeFromParent();},
    ()=>{const t=pick(things);thaw(t);t.add(mesh());freeze(t);},                                    // a part that was still loading
    ()=>{const a=pick(things),b=pick(things);if(a!==b&&a.children.length>1){thaw(a);thaw(b);b.add(a.children.at(-1)!);}},
    ()=>{pool.boundingSphere!.center.set(between(-300,300),0,between(-300,300));pool.boundingSphere!.radius=pick([0,.1,2]);},
  ];
  for(let i=0;i<4000;i++){
    if(i%400===0)goal.set(between(-250,250),between(1,60),between(-250,250));
    if(i%400<250)camera.position.lerp(goal,.02);                                                    // walks, then stands
    if(rnd()<.08)pick(events)();
    root.updateMatrixWorld();const before=new Map<THREE.Object3D,[boolean,boolean]>();root.traverse(x=>before.set(x,[x.visible,x.castShadow]));
    const want=plain(root,camera,height,o,met);met=new Set(before.keys());detail.apply(root,camera,height,revision);
    assert.deepEqual(left(root,before),want,'picture '+i);
    detail.restore();root.traverse(x=>assert.deepEqual([x.visible,x.castShadow],before.get(x),'given back'));
    asked+=detail.stats.asked;known+=detail.stats.candidates;pictures++;
  }
  assert.ok(asked<known*.45,`a third of it moves; asked ${asked} of ${known} in ${pictures} pictures`);
});

test('#10669: a camera that stands or turns asks nobody of a still world, and the search takes a slice of it in each picture',()=>{
  const root=new THREE.Scene(),camera=new THREE.PerspectiveCamera(45,1.6,.1,4000),geometry=new THREE.SphereGeometry(.2,6,4);let visits=0;
  for(let i=0;i<900;i++){const t=new THREE.Group();t.add(new THREE.Mesh(geometry));t.position.set(i%30*10,0,Math.floor(i/30)*10);t.userData.frozenDrawn={frozen:[]};root.add(t);}
  root.updateMatrixWorld(true);const detail=new WorldDistanceDetail(options),inner=detail as unknown as {visit(o:THREE.Object3D):void},visit=inner.visit.bind(detail);inner.visit=o=>{visits++;visit(o);};
  detail.apply(root,camera,900,1);detail.restore();assert.equal(visits,1801,'the whole scene at first');
  let most=0,asked=0;for(let i=0;i<180;i++){visits=0;camera.rotation.y+=.1;detail.apply(root,camera,900,1);detail.restore();most=Math.max(most,visits);asked=Math.max(asked,detail.stats.asked);}
  assert.ok(most<=21,'a ninetieth in each picture: '+most);assert.ok(asked<=2*21,'only those it met: '+asked);
  // another geometry in a thing that stays frozen: nothing tells of it, the search finds it within a round
  const far=root.children[899].children[0] as THREE.Mesh;detail.apply(root,camera,900,1);assert.equal(far.visible,false);detail.restore();far.geometry=new THREE.SphereGeometry(5,6,4);
  let round=0;for(;round<200;round++){detail.apply(root,camera,900,1);const drawn=far.visible;detail.restore();if(drawn)break;}
  assert.ok(round<=91,'found after '+round);
});

test('#10669: bodies far from the shadow limit are read where they were last drawn, and exactly near it and at first',()=>{
  const root=new THREE.Scene(),camera=new THREE.PerspectiveCamera(45,1.6,.1,4000),body=new THREE.SkinnedMesh(new THREE.SphereGeometry(.4,6,4)),at={...options,standInDistance:60};body.castShadow=true;
  const casts=(z:number)=>{body.position.z=z;detail.apply(root,camera,900,1);const c=body.castShadow;detail.restore();root.updateMatrixWorld();return c;};
  const detail=new WorldDistanceDetail(at);root.add(body);
  assert.equal(casts(-80),false,'its matrix was never read yet');
  for(const [z,want] of [[-79,false],[-62,false],[-61,false],[-59.9,true],[-60.1,false],[-58,true],[-40,true]] as const)assert.equal(casts(z),want,'at '+z);
});

test('#10669: what comes into the scene is drawn whole in its first picture, before three has given it its matrix or its pool its bounds',()=>{
  const root=new THREE.Scene(),camera=new THREE.PerspectiveCamera(45,1.6,.1,4000),detail=new WorldDistanceDetail(options),picture=()=>{detail.apply(root,camera,900,1);const drawn=root.children.map(c=>[c.visible,c.castShadow]);root.updateMatrixWorld();detail.restore();return drawn;};
  camera.position.set(500,2,0);picture();
  // a small thing drawn anew in its place, right before a camera far from the world's middle
  const cup=new THREE.Mesh(new THREE.SphereGeometry(.1,6,4));cup.castShadow=true;cup.position.set(500,2,-3);root.add(cup);assert.deepEqual(picture(),[[true,true]]);assert.deepEqual(picture(),[[true,true]]);
  // a pool of models (glb-instances.ts): no copies and no bounds until the hook of the scene's own render
  const pool=new THREE.InstancedMesh(cup.geometry,new THREE.MeshBasicMaterial(),4);pool.count=0;pool.castShadow=true;root.add(pool);assert.deepEqual(picture()[1],[true,true]);
  // and one that is far off is left out from its second picture
  const far=cup.clone();far.position.x=-500;root.add(far);assert.deepEqual(picture()[2],[true,true]);assert.equal(picture()[2][0],false);detail.dispose();
});
