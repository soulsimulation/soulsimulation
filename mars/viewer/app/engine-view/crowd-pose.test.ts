// #8118, #8116: which bodies a draw poses, and that leaving the others out changes nothing one can see.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {createRig,templateFromGltf,type Template} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews,setHumanGround,type SampledHuman} from './humans.ts';
import {TakePeople} from './take-replay.ts';
import {Runtime} from '../../engine/runtime/runtime.ts';
import {Spatial} from '../../engine/spatial/service.ts';
import {emptyWorld,human} from '../../engine/world/factory.ts';
import {TakeRecorder} from '../../engine/take/recorder.ts';
import {openGround} from '../../engine/test/frame-fixtures.ts';

const rigDir=process.env.HUMAN_RIG_DIR??fileURLToPath(new URL('../../public/modular/environment/',import.meta.url));
async function template(name:'woman'):Promise<Template> {
  const loader=new GLTFLoader();
  loader.register(()=>({name:'crowd-test-material',loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read=async(file:string)=>{const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name],mesh=await read(wire.mesh);mesh.animations=(await read(wire.clips)).animations;
  return templateFromGltf(name,mesh);
}
const woman=await template('woman'),ID='someone';
/** 160 ticks of one body that changes what it does every few ticks. */
const take=(()=>{
  const scene=openGround(),world=emptyWorld('crowd-pose',scene),body=human(ID,1,-1,{yaw:.3});
  world.entities[ID]=body;body.human!.baseActivity='idle';
  const runtime=new Runtime(world,new Map(),{spatial:new Spatial(scene)},[]),recorder=new TakeRecorder(runtime,{rulesVersion:'crowd-pose'});
  const acts=['idle','wave','tell-story','nod','idle','clap','point','cheer'];
  for(let k=0;k<160;k++){body.human!.activity=acts[Math.floor(k/9)%acts.length];runtime.step();}
  return recorder.finish();
})();
const viewsOf=(people:TakePeople)=>(people as unknown as {humans:HumanViews}).humans;
/** Sees everything with x of at least `from`. */
const seeing=(from:number,sun:THREE.Vector3|null=null)=>({eye:new THREE.Vector3(from+2,2,3),frustum:new THREE.Frustum(...Array.from({length:6},()=>new THREE.Plane(new THREE.Vector3(1,0,0),-from))),nearM:40,farM:90,sun});
const bones=(holder:THREE.Object3D)=>{const out:number[][]=[];holder.updateMatrixWorld(true);holder.traverse(o=>{if((o as THREE.Bone).isBone)out.push([...o.matrixWorld.elements]);});return out;};
const apart=(a:number[][],b:number[][])=>Math.max(...a.map((m,i)=>Math.max(...m.map((x,j)=>Math.abs(x-b[i][j])))));
const at=(people:TakePeople,k:number)=>people.show(1+k/60,1000+k/60);
const ground=(run:()=>void)=>()=>{setHumanGround(()=>0);try{run();}finally{setHumanGround(null);}};
/** Standing bodies, at the x given; `more` by id. */
const crowd=(xs:Record<string,number>,more:Record<string,Partial<SampledHuman>>={})=>{
  const views=new HumanViews();views.setBodyTemplates(new Map([['woman',woman]]));let k=0;
  const draw=()=>{k++;views.setFrame(Object.entries(xs).map(([id,x])=>({id,p:[x,0,0],yaw:0,walk:0,walkDist:0,bodyModel:'woman',activity:'idle',baseActivity:'idle',...more[id]})),1000+k/60);views.render(1);return Object.keys(xs).filter(id=>views.posedOnLastDraw(id));};
  return {views,draw,times:(n:number)=>{const c:Record<string,number>={};for(let i=0;i<n;i++)for(const id of draw())c[id]=(c[id]??0)+1;return c;}};
};

test('a pose after draws that left the body out is the one a body posed on every draw has',ground(()=>{
  const all=new TakePeople(take),some=new TakePeople(take);for(const p of [all,some])p.setTemplates([woman]);
  some.setViewer(seeing(10)); // the body is 9 m out: one draw in 8
  let posed=0,left=0,late=0,origins=0;
  for(let k=0;k<420;k++){
    at(all,k);at(some,k);
    if(k%50===13){some.setViewer(seeing(0));const who=some.catchUp();late+=who.length;if(who.length)assert(apart(bones(all.bodyObject(ID)!),bones(some.bodyObject(ID)!))<1e-6,'brought in by the camera, draw '+k);some.setViewer(seeing(10));some.catchUp();continue;}
    if(!some.posedOnLastDraw(ID)){left++;continue;}
    posed++;assert(apart(bones(all.bodyObject(ID)!),bones(some.bodyObject(ID)!))<1e-6,'draw '+k);
    if((viewsOf(some) as unknown as {views:Map<string,{clipOrigin?:unknown}>}).views.get(ID)!.clipOrigin)origins++;
  }
  assert(posed>=45&&left>posed*6,`${posed} posed, ${left} left out`);
  assert(late>=6,`${late} brought in late`);assert(origins>0,'some of them in the middle of a crossfade');
}));

test('a body far from the view rests longest, one near it less, one in it not at all',ground(()=>{
  const c=crowd({far:-300,near:-8,seen:5});c.views.viewer=seeing(0);c.draw();
  assert.deepEqual(c.times(128),{far:2,near:16,seen:128});
}));

test('whoever comes near the view or into it is posed on that draw, whatever its turn',ground(()=>{
  const xs={who:0},c=crowd(xs);c.views.viewer=seeing(0);
  for(let k=0;k<40;k++){
    xs.who=-300;c.draw();c.draw();c.draw();
    xs.who=k%2?-10:5;assert.deepEqual(c.draw(),['who'],k%2?'near':'into it');
  }
}));

test('a low sun: a body whose shadow reaches the view does not rest, however far it is',ground(()=>{
  const east=(up:number)=>new THREE.Vector3(-1,up,0).normalize(); // behind them, so their shadows fall towards the view
  const c=crowd({a:-40}),count=(sun:THREE.Vector3|null)=>{c.views.viewer=seeing(0,sun);c.draw();return c.times(128).a;};
  assert.equal(count(null),2,'no sun');
  assert.equal(count(east(2)),2,'a high sun: a shadow of 1.2 m');
  assert.equal(count(east(.06)),64,'a sun just over the horizon: a shadow of 40 m, seen from 41 m: as often as a body there');
  assert.equal(count(new THREE.Vector3(1,.06,0).normalize()),2,'as low, but the shadow falls away from the view');
}));

test('on a roof: a shadow falls further from there, and into the view',ground(()=>{
  const count=(y:number)=>{const views=new HumanViews();views.setBodyTemplates(new Map([['woman',woman]]));views.viewer=seeing(0,new THREE.Vector3(-Math.sqrt(3),1,0).normalize());let n=0;
    for(let k=0;k<=128;k++){views.setFrame([{...person('w',-22),p:[-22,y,0]}],1000+k/60);views.render(1);if(k&&views.posedOnLastDraw('w'))n++;}return n;};
  assert.equal(count(0),2,'on the ground: a shadow of 4 m, seen from 22 m');
  assert.equal(count(12),128,'12 m up: a shadow of 25 m');
  setHumanGround(()=>12);assert.equal(count(12),2,'on a hill as high: 4 m again');
}));

test('at night: a body that holds something, which may be a lamp, does not rest as long',ground(()=>{
  const c=crowd({empty:-300,lamp:-300},{lamp:{prop:'lantern'}});c.views.viewer=seeing(0);c.draw();
  assert.deepEqual(c.times(128),{empty:2,lamp:16});
}));

test('a cut: the bodies in the new view are posed in its first picture, each one once',ground(()=>{
  const xs={a:-300,b:-305,c:400},c=crowd(xs);c.views.viewer=seeing(0);for(let k=0;k<5;k++)c.draw();
  while(c.draw().some(id=>id!=='c'));// a draw that leaves both out
  const was=c.views.bodyObject('a')!.position.x;xs.a=-290;while(c.draw().includes('a'));
  assert.equal(c.views.bodyObject('a')!.position.x,was,'left where it was');
  c.views.viewer=seeing(-295); // the camera cuts after the people were posed
  assert.deepEqual(c.views.catchUp(),['a','b'],'a is in the view, b near it; c was posed already');
  assert.equal(c.views.bodyObject('a')!.position.x,-290);assert(c.views.posedOnLastDraw('a'));
  assert.deepEqual(c.views.catchUp(),[],'nobody twice');
}));

test('those who do something together, or carry one load, are posed on the same draws',ground(()=>{
  const ids=['p','q','r','s'],c=crowd({p:-300,q:-302,r:-300,s:-303,x:5,y:-9},{p:{partner:'q'},q:{partner:'p'},r:{load:'beam'},s:{load:'beam'},x:{partner:'y'},y:{partner:'x'}});
  c.views.viewer=seeing(0);c.draw();const n:Record<string,number>={};
  for(let k=0;k<128;k++){const d=c.draw();for(const id of ids)if(d.includes(id))n[id]=(n[id]??0)+1;assert.equal(d.includes('p'),d.includes('q'),'partners');assert.equal(d.includes('r'),d.includes('s'),'carriers');assert(d.includes('y'),'with the partner in view');}
  for(const id of ids)assert(n[id]>=2&&n[id]<=4,id+' '+n[id]);
}));

/** The same people drawn twice, `all` posed on every draw, `some` as the view asks; `move` changes them before draw k. */
const twins=(people:SampledHuman[],move:(k:number,who:Record<string,SampledHuman>)=>void,from=0)=>{
  const [all,some]=[new HumanViews(),new HumanViews()],who=Object.fromEntries(people.map(p=>[p.id,p]));let k=0;
  for(const v of [all,some])v.setBodyTemplates(new Map([['woman',woman]]));some.viewer=seeing(from);
  return {all,some,draw(){k++;move(k,who);for(const v of [all,some]){v.setFrame(structuredClone(people),1000+k/60);v.render(1);}return k;},
    far:(id:string)=>apart(bones(all.bodyObject(id)!),bones(some.bodyObject(id)!))};
};
const person=(id:string,x:number,more:Partial<SampledHuman>={}):SampledHuman=>({id,p:[x,0,0],yaw:0,walk:0,walkDist:0,bodyModel:'woman',activity:'idle',baseActivity:'idle',...more});
/** Both hands on a load at chest height in front of a body at x that walks along z. */
const loaded=(p:SampledHuman,k:number)=>{const z=k*.02,x=p.p[0];p.p=[x,0,z];p.walk=1;p.walkDist=z;p.hands={left:[x+.35,1,z-.2],right:[x+.35,1,z+.2]};};

test('a beam carried by two, one of them outside the view: both are posed on every draw, so hands and beam stay together',ground(()=>{
  const t=twins([person('in',2,{load:'beam'}),person('out',-20,{load:'beam'})],(k,who)=>{loaded(who.in,k);loaded(who.out,k);});
  for(let k=0;k<60;k++){t.draw();for(const id of ['in','out']){assert(t.some.posedOnLastDraw(id));assert(t.far(id)<1e-6,id);}}
}));

test('what a body near the view holds, and its shadow in the view, are as fresh as if it stood in it',ground(()=>{
  const walk=(k:number,who:Record<string,SampledHuman>)=>{for(const p of Object.values(who)){p.p=[p.p[0],0,k*.02];p.walk=1;p.walkDist=k*.02;}};
  const held=twins([person('who',-6,{prop:'lantern'})],walk),shade=twins([person('who',-6)],walk);shade.some.viewer=seeing(0,new THREE.Vector3(-1,.3,0).normalize());
  for(let k=0;k<60;k++)for(const [t,what] of [[held,'held'],[shade,'shadow']] as const){t.draw();assert(t.some.posedOnLastDraw('who'),what);assert(t.far('who')<1e-6,what);}
}));

test('whom the camera brings into view in the middle of a carry, on a seat or on a ride has the right pose in that picture',ground(()=>{
  const cases:Record<string,(k:number,p:SampledHuman)=>void>={
    carry:(k,p)=>loaded(p,k),
    seat:(_k,p)=>{p.activity=p.baseActivity='sit';p.seatHeight=.45;},
    ride:(k,p)=>{p.activity='ride';p.baseActivity='sit';p.seatHeight=.5;p.p=[p.p[0],0,k*.2];},
    walk:(k,p)=>{p.p=[p.p[0],0,k*.03];p.walk=1;p.walkDist=k*.03;},
  };
  for(const [what,move] of Object.entries(cases)){
    let late=0;const t=twins([person('who',-60)],(k,who)=>move(k,who.who));t.draw();
    for(let k=0;k<80;k++){
      t.some.viewer=seeing(0);t.some.catchUp();t.draw();if(k%9!==8)continue;
      const posed=t.some.posedOnLastDraw('who');t.some.viewer=seeing(-61);const who=t.some.catchUp(); // the camera's cut, after the people
      assert.equal(who.length,posed?0:1,what);late+=who.length;assert(t.far('who')<1e-6,`${what}, draw ${k}: ${t.far('who')}`);
      t.draw();assert(t.some.posedOnLastDraw('who'));assert(t.far('who')<1e-6,what+', the next picture');
    }
    assert(late>=5,`${what}: ${late} times brought in late`);
  }
}));

test('the readout tells the pose of this draw, also of a body that the draw left out, and moves nobody',ground(()=>{
  const t=twins([person('in',2),person('out',-60)],(k,who)=>{for(const p of Object.values(who)){p.p=[p.p[0],0,k*.03];p.walk=1;p.walkDist=k*.03;}});let left=0;
  for(let k=0;k<40;k++){
    t.draw();if(k%7!==6)continue;if(!t.some.posedOnLastDraw('out')){left++;assert(t.far('out')>.01,'its last pose is an older one');}
    const holder=t.some.bodyObject('in')!;holder.position.y+=.25;holder.updateMatrixWorld(true);const before=bones(holder); // a boat under it
    const a=t.all.bones(),b=t.some.bones();
    for(const id of ['in','out'])assert.deepEqual(rounded(b[id]),rounded(a[id]),id);
    assert(t.far('out')<1e-6);assert(apart(before,bones(holder))<1e-6,'where the page had moved it');
  }
  assert(left>=3);
}));
const rounded=(v:unknown)=>JSON.parse(JSON.stringify(v,(_k,x)=>typeof x==='number'?+x.toFixed(5)+0:x));

test('the bones are left out of the walks for a picture, the meshes are not, and the skin still follows them',()=>{
  const rig=createRig(woman),all:THREE.Object3D[]=[],walked:THREE.Object3D[]=[];
  rig.holder.traverse(o=>all.push(o));rig.holder.traverseVisible(o=>walked.push(o));
  const meshes=(l:THREE.Object3D[])=>l.filter(o=>(o as THREE.Mesh).isMesh).length,visibleBones=walked.filter(o=>(o as THREE.Bone).isBone).length;
  assert.equal(meshes(walked),meshes(all));assert(meshes(all)>0);
  assert.equal(visibleBones,0);assert(walked.length<all.length/2,`${walked.length} of ${all.length}`);
  const head=rig.model.getObjectByName('Head')!,skin=all.find(o=>(o as THREE.SkinnedMesh).isSkinnedMesh) as THREE.SkinnedMesh;
  rig.holder.updateMatrixWorld();const before=head.getWorldPosition(new THREE.Vector3());head.parent!.position.y+=.5;rig.holder.updateMatrixWorld();
  assert(head.getWorldPosition(new THREE.Vector3()).distanceTo(before)>.01,'a bone that is not visible still moves');
  assert(skin.skeleton.bones.includes(head as THREE.Bone));
});
