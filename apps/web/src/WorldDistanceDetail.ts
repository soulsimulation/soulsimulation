import * as THREE from 'three';
import type {DistanceDetailOptions} from './quality-tier.ts';
/** Lane phones (V4): lower detail at a distance, for the phone quality tier.
 *
 * A phone shows the same world in a 390-pixel-wide window. Much of what the desktop view draws is, on that screen,
 * smaller than a pixel or two: cups on far tables, distant plants, fence posts across the lake. Each still costs a draw
 * call (and another in the shadow pass) on a GPU and CPU several times slower than a laptop's. Two render-time rules:
 *  - a mesh whose bounding sphere projects to less than `minRadiusPx` CSS pixels of radius is not drawn this frame;
 *  - a small shadow caster beyond `shadowNear + shadowPerMetre·radius` metres does not cast (as WorldShadowDetail does
 *    for the Eden expansion on every tier).
 * Like WorldShadowDetail it is render-time only: `apply` runs just before renderer.render and `restore` right after,
 * so scene state, picking, tests and the static batches' change checks never see a hidden mesh. Lines, points, sprites
 * and anything with frustum culling turned off (sky, horizon, overlays) are never touched. Skinned bodies (Souls, kin)
 * are never hidden; beyond `standInDistance` metres they stop casting shadows (release 0.6: a resident 100 m away is a
 * few pixels tall on a phone, yet each of its body parts cost a skinned draw in the shadow pass).
 *
 * Whom it asks (#10669; Eden: 8,413 meshes, ~2 ms of script a picture when each was asked in each):
 *  - a mesh inside a frozen thing (WorldEntityLayer.freeze: `userData.frozenDrawn` on the thing, with its `frozen` list
 *    replaced at every freeze) keeps its world sphere and its answer. Both rules compare the distance to a limit, so the
 *    answer stands until the camera has travelled the way to the nearer limit; a camera that stands or turns asks nobody. A
 *    new view height or lens forgets the answers, a thaw or a new freeze the sphere too;
 *  - everything else is asked in every picture, from its matrix;
 *  - what is added to the scene is found by three's `childadded` and asked in its first picture. What no event tells (another
 *    geometry, another mark) is found by a search that goes round the whole scene once in `rescanFrames` pictures, a
 *    slice in each. */
type Ancestor={object:THREE.Object3D;parent?:Ancestor;frame:number;scan:number;shown:boolean;frozen:unknown;/** the thing whose mark `frozen` is */holder?:THREE.Object3D};
/** `list` is the freeze list the world sphere `wx..wr` belongs to; `at` its place among the still or the loose ones, or -1. */
type Candidate={mesh:THREE.Mesh;centre:THREE.Vector3;radius:number;ancestor?:Ancestor;list:unknown;holder?:THREE.Object3D;wx:number;wy:number;wz:number;wr:number;still:boolean;at:number;round:number;/** the picture it came in */since:number};
type Body={mesh:THREE.SkinnedMesh;known:boolean;round:number};
type FrozenMark={frozen?:unknown};
const DRAWN=0,NO_SHADOW=1,HIDDEN=2,tmpBody=new THREE.Vector3();
/** More arrivals than this between two pictures (a page that draws nothing for a while): the whole scene is searched instead. */
const MANY=4096;
/** Metres from the shadow limit within which a body's place is read exactly: more than one walks or rides in a picture. */
const NEAR_LIMIT=5;
export class WorldDistanceDetail{
 private frame=0;private hidden:(THREE.Mesh|null)[]=[];private noShadow:(THREE.Mesh|null)[]=[];private hiddenCount=0;private noShadowCount=0;
 private known=new WeakMap<THREE.Mesh,Candidate>();private ancestors=new WeakMap<THREE.Object3D,Ancestor>();private ancestorTrail:(Ancestor|null)[]=[];private scanTrail:(THREE.Object3D|null)[]=[];
 /** Asked in every picture. */
 private loose:Candidate[]=[];
 /** Asked again when `travelled` reaches `askAt`; until then `answer` stands. Both by the candidate's place in `still`. */
 private still:Candidate[]=[];private askAt=new Float64Array(1024);private answer=new Uint8Array(1024);
 private travelled=0;private lastEye=new THREE.Vector3();private lastPx=NaN;private lastRevision:number|undefined;
 private bodies:Body[]=[];private knownBodies=new WeakMap<THREE.Object3D,Body>();
 /** The search: what is left of this round, the objects it has seen, how many the last one saw. */
 private root:THREE.Object3D|null=null;private toVisit:THREE.Object3D[]=[];private seen=0;private size=0;private round=0;private scans=0;
 private arrived=new Set<THREE.Object3D>();private all=true;
 private sphere=new THREE.Sphere();
 /** Last apply(): meshes not drawn, casters skipped, meshes known, those asked anew, CPU ms. */
 readonly stats={culled:0,shadowSkipped:0,candidates:0,asked:0,bodyShadowsSkipped:0,cpuMs:0};
 private o:DistanceDetailOptions;
 constructor(o:DistanceDetailOptions){this.o=o;}
 private readonly onChild=(ev:{child:THREE.Object3D})=>{if(this.all)return;if(this.arrived.size<MANY)this.arrived.add(ev.child);else{this.all=true;this.arrived.clear();}};
 /** The records of an object's parents up to the scene; a record whose `scan` is older is read again. */
 private chain(o:THREE.Object3D|null):Ancestor|undefined{
  const trail=this.scanTrail,ancestors=this.ancestors,scan=this.scans;let t=0,a:Ancestor|undefined;
  while(o&&o!==this.root&&!((a=ancestors.get(o))&&a.scan===scan)){trail[t++]=o;o=o.parent;}
  let parent=o&&o!==this.root?a:undefined;
  while(t>0){
   const object=trail[--t]!;trail[t]=null;let rec=ancestors.get(object);
   if(rec){rec.parent=parent;rec.scan=scan;}else{rec={object,parent,frame:-1,scan,shown:true,frozen:undefined};ancestors.set(object,rec);}
   parent=rec;
  }
  return parent;
 }
 /** One object of the scene, met by the search or on its arrival: its parents and its own sphere are read anew, and it is asked in this picture. */
 private visit(obj:THREE.Object3D){
  obj.addEventListener('childadded',this.onChild);
  const m=obj as THREE.Mesh;if(!m.isMesh)return;
  if((m as THREE.SkinnedMesh).isSkinnedMesh){
   if(m.userData.keepDetail)return;
   let b=this.knownBodies.get(m);if(!b){b={mesh:m as THREE.SkinnedMesh,known:false,round:-1};this.knownBodies.set(m,b);}
   if(b.round<0)this.bodies.push(b);b.round=this.round;return;
  }
  if(!m.frustumCulled||m.userData.keepDetail){const c=this.known.get(m);if(c)this.drop(c);return;}
  const im=m as THREE.InstancedMesh;
  if(im.isInstancedMesh){if(!im.boundingSphere)im.computeBoundingSphere();if(!im.boundingSphere)return;this.sphere.copy(im.boundingSphere);}
  else{const g=m.geometry;if(!g)return;if(!g.boundingSphere)g.computeBoundingSphere();if(!g.boundingSphere||!Number.isFinite(g.boundingSphere.radius))return;this.sphere.copy(g.boundingSphere);}
  let c=this.known.get(m);
  if(!c){c={mesh:m,centre:new THREE.Vector3(),radius:0,ancestor:undefined,list:undefined,wx:0,wy:0,wz:0,wr:0,still:false,at:-1,round:0,since:0};this.known.set(m,c);}
  if(c.at<0)c.since=this.frame;
  c.centre.copy(this.sphere.center);c.radius=this.sphere.radius;c.ancestor=this.chain(m.parent);c.round=this.round;this.setLoose(c);
 }
 private setLoose(c:Candidate){
  if(c.still)this.drop(c);
  if(c.at<0){c.at=this.loose.length;this.loose.push(c);}
 }
 private setStill(c:Candidate){
  this.drop(c);const at=c.at=this.still.length;c.still=true;this.still.push(c);
  if(at===this.askAt.length){const a=new Float64Array(at*2),b=new Uint8Array(at*2);a.set(this.askAt);b.set(this.answer);this.askAt=a;this.answer=b;}
 }
 /** Out of its list: the last one takes its place. */
 private drop(c:Candidate){
  if(c.at<0)return;
  const list=c.still?this.still:this.loose,last=list.pop()!;
  if(last!==c){list[c.at]=last;if(c.still){this.askAt[c.at]=this.askAt[last.at];this.answer[c.at]=this.answer[last.at];}last.at=c.at;}
  c.at=-1;c.still=false;c.list=undefined;c.holder=undefined;
 }
 /** Arrivals first, then a slice of the round; a round that is through drops what it has not met. */
 private search(root:THREE.Object3D){
  if(root!==this.root){this.release();this.root=root;}
  this.scans++;
  for(const o of this.arrived){let p:THREE.Object3D|null=o;while(p&&p!==root)p=p.parent;if(p)o.traverse(c=>{this.size++;this.visit(c);});}
  this.arrived.clear();
  const visit=this.toVisit;
  if(this.all){visit.length=0;this.all=false;this.size=Infinity;}
  if(!visit.length){visit.push(root);this.seen=0;this.round++;}
  for(let left=Math.ceil(this.size/this.o.rescanFrames);left>0&&visit.length;left--){
   const o=visit.pop()!;if(o!==root&&!o.parent)continue;   // it left while it waited
   this.seen++;this.visit(o);for(let i=o.children.length-1;i>=0;i--)visit.push(o.children[i]);
  }
  if(visit.length)return;
  this.size=this.seen;
  // down from the end: the one that takes a dropped one's place has been looked at
  for(let i=this.loose.length-1;i>=0;i--)if(this.loose[i].round<this.round)this.drop(this.loose[i]);
  for(let i=this.still.length-1;i>=0;i--)if(this.still[i].round<this.round)this.drop(this.still[i]);
  let n=0;for(const b of this.bodies)if(b.round===this.round)this.bodies[n++]=b;else b.round=-1;
  if(this.bodies.length!==n)this.bodies.length=n;
 }
 private ancestorState(a:Ancestor):Ancestor{
  if(a.frame===this.frame)return a;
  // An indexed stack that keeps its backing store: `length=0` after each walk freed it, and the next walk regrew it
  // (P2 phones: ~150 bytes per thing per frame, most of this pass's allocation).
  const trail=this.ancestorTrail;let n=0;
  for(let next:Ancestor|undefined=a;next&&next.frame!==this.frame;next=next.parent)trail[n++]=next;
  while(n>0){
   const next=trail[--n]!,up=next.parent;trail[n]=null;next.frame=this.frame;
   next.shown=next.object.visible&&(up?.shown??true);
   const own=(next.object.userData.frozenDrawn as FrozenMark|undefined)?.frozen;
   next.frozen=own||up?.frozen;next.holder=own?next.object:up?.holder;
  }
  return a;
 }
 /** What the rules say of a sphere `d` metres before the camera. */
 private judge(r:number,d:number,px:number){
  if(d<=0)return DRAWN;
  if(r*px/d<this.o.minRadiusPx)return HIDDEN;
  return r<this.o.shadowMaxRadius&&d>this.o.shadowNear+this.o.shadowPerMetre*r?NO_SHADOW:DRAWN;
 }
 private askStill(i:number,px:number,cam:THREE.Vector3){
  const c=this.still[i],r=c.wr,far=Math.sqrt((c.wx-cam.x)**2+(c.wy-cam.y)**2+(c.wz-cam.z)**2);
  this.answer[i]=this.judge(r,far-r,px);
  // the distances at which the answer changes, and the way to the nearer one (a hair less, for rounding)
  const hide=this.o.minRadiusPx>0?r+r*px/this.o.minRadiusPx:Infinity,shadow=r<this.o.shadowMaxRadius?r+this.o.shadowNear+this.o.shadowPerMetre*r:Infinity;
  this.askAt[i]=this.travelled+Math.min(Math.abs(far-hide),Math.abs(far-shadow))-1e-6*(1+far+this.travelled);
 }
 private put(m:THREE.Mesh,answer:number){
  if(answer===HIDDEN){m.visible=false;this.hidden[this.hiddenCount++]=m;}
  else if(m.castShadow){m.castShadow=false;this.noShadow[this.noShadowCount++]=m;}
 }
 /** Call right before renderer.render. `viewHeight` is the canvas height in CSS pixels. `revision` changes whenever a thing
  *  freezes or thaws (WorldEntityLayer.staticRevision); without it the marks are read in every picture. */
 apply(root:THREE.Object3D,camera:THREE.PerspectiveCamera,viewHeight:number,revision?:number){
  const t0=performance.now();this.frame++;this.search(root);
  const cam=camera.position,px=viewHeight/(2*Math.tan(camera.fov*Math.PI/360))*(camera.zoom||1);
  const step=this.lastEye.distanceTo(cam);this.lastEye.copy(cam);
  if(px===this.lastPx&&Number.isFinite(step))this.travelled+=step;else{this.travelled=0;this.askAt.fill(-1);}
  this.lastPx=px;let asked=0;
  // Indexed loops: a for-of here allocated an iterator result per candidate until the optimizing tier took over.
  if(revision===undefined||revision!==this.lastRevision)for(let i=this.still.length-1;i>=0;i--){
   const c=this.still[i];if(this.ancestorState(c.ancestor!).frozen!==c.list)this.setLoose(c);
  }
  this.lastRevision=revision;
  for(let i=0;i<this.loose.length;i++){
   const c=this.loose[i],m=c.mesh,a=c.ancestor&&this.ancestorState(c.ancestor),frozen=a?.frozen;
   // drawn whole in the picture it comes in: only that picture's render gives it its matrix, and a pool of models its bounds (glb-instances.ts)
   if(c.since===this.frame&&this.frame>1)continue;
   if(!frozen&&(!m.visible||a&&!a.shown))continue;
   asked++;
   // An instanced pool's sphere moves and resizes between scans (EntityInstancer.updateBounds): its things move, and a pool
   // all at scale 0 (kept in a shut drawer, a cut interior) has radius 0. Read it now: a scan's copy of that radius would cull the pool until the next scan.
   const live=(m as THREE.InstancedMesh).isInstancedMesh?(m as THREE.InstancedMesh).boundingSphere:null;if(live){c.centre.copy(live.center);c.radius=live.radius;}
   const e=m.matrixWorld.elements,scale=Math.sqrt(Math.max(e[0]*e[0]+e[1]*e[1]+e[2]*e[2],e[4]*e[4]+e[5]*e[5]+e[6]*e[6],e[8]*e[8]+e[9]*e[9]+e[10]*e[10]));
   const w=tmpBody.copy(c.centre).applyMatrix4(m.matrixWorld);c.wx=w.x;c.wy=w.y;c.wz=w.z;c.wr=c.radius*scale;
   if(frozen){this.setStill(c);c.list=frozen;c.holder=a!.holder;this.askAt[c.at]=-1;i--;continue;}   // asked below; the last loose one has come to this place
   const answer=this.judge(c.wr,w.distanceTo(cam)-c.wr,px);if(answer!==DRAWN)this.put(m,answer);
  }
  const {askAt,answer,still,travelled}=this;
  for(let i=0,n=still.length;i<n;i++){
   if(!(travelled<askAt[i])){this.askStill(i,px,cam);asked++;}
   if(answer[i]===DRAWN)continue;
   const c=still[i],m=c.mesh;if(m.visible&&c.holder!.visible)this.put(m,answer[i]);
  }
  this.stats.culled=this.hiddenCount;this.stats.shadowSkipped=this.noShadowCount;
  this.stats.bodyShadowsSkipped=this.applyBodies(cam);
  this.stats.candidates=this.loose.length+still.length;this.stats.asked=asked;this.stats.cpuMs=performance.now()-t0;
 }
 /** A body's place is read from the last picture's matrix; only near the limit, and in its first picture, are its
  *  parents brought up to date for it. */
 private applyBodies(cam:THREE.Vector3){
  const limit=this.o.standInDistance;let skipped=0;if(!Number.isFinite(limit))return 0;
  for(let i=0;i<this.bodies.length;i++){
   const b=this.bodies[i],m=b.mesh;if(!m.castShadow||!m.parent)continue;
   let far=tmpBody.setFromMatrixPosition(m.matrixWorld).distanceTo(cam);
   if(!b.known||!(Math.abs(far-limit)>NEAR_LIMIT)){far=m.getWorldPosition(tmpBody).distanceTo(cam);b.known=true;}
   if(far>limit){m.castShadow=false;this.noShadow[this.noShadowCount++]=m;skipped++;}
  }
  return skipped;
 }
 /** Call right after renderer.render. */
 /** The lists keep their length between frames: truncating them (`length=0`) freed V8's backing store, so the next frame
  *  regrew it push by push (P2 phones: ~160 KB a frame with a few thousand meshes culled or shadow-skipped). Slots are
  *  cleared, so a removed mesh is not held. */
 restore(){
  const hidden=this.hidden,noShadow=this.noShadow;
  for(let i=0;i<this.hiddenCount;i++){hidden[i]!.visible=true;hidden[i]=null;}
  for(let i=0;i<this.noShadowCount;i++){noShadow[i]!.castShadow=true;noShadow[i]=null;}
  this.hiddenCount=0;this.noShadowCount=0;
 }
 /** Between `apply` and `restore`: all drawn and casting again until the function that comes back is called, for a shadow map that outlasts this picture (#11785). */
 uncover():()=>void{
  const set=(on:boolean)=>{for(let i=0;i<this.hiddenCount;i++)this.hidden[i]!.visible=on;for(let i=0;i<this.noShadowCount;i++)this.noShadow[i]!.castShadow=on;};
  set(true);return()=>set(false);
 }
 private release(){
  this.root?.traverse(o=>o.removeEventListener('childadded',this.onChild));this.root=null;
  this.loose=[];this.still=[];this.bodies=[];this.known=new WeakMap();this.knownBodies=new WeakMap();this.ancestors=new WeakMap();this.arrived.clear();this.toVisit=[];this.all=true;
 }
 dispose(){this.restore();this.release();this.hidden=[];this.noShadow=[];}
}
