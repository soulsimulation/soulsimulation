// A Soul who works at something was drawn with a hand that swung beside it, or stood with both arms down. The working hand is at the point
// the world names; out of an arm's reach it keeps that height and the body does not stretch after it (at-work.ts).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {type HumanViews, setHumanGround} from './humans.ts';
import {TakePeople} from './take-replay.ts';
import {handAtWork, type Work} from './at-work.ts';
import {gestureFrom} from '../../../../apps/web/src/v2-engine/take-gestures.ts';
import {chunkOf} from '../../../../apps/web/src/v2-engine/takes.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'at-work-test-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh=await read(wire.mesh);
  mesh.animations=(await read(wire.clips)).animations;
  return templateFromGltf(name,mesh);
}
type Side='left'|'right';
type Hands={left:THREE.Vector3;right:THREE.Vector3};
/** Work of the body at 0,0 that looks along x, from `start` to `end` s, its hand at world point [x, up, z] m. */
type Craft={start:number;end:number;hand:Side;at:readonly [number,number,number]};
/** Both palms at each frame of [from, to) s, by the take path in the half-second parts a page gets. A page that comes in at `from` has
 *  only the parts from there on. */
function film(source:Awaited<ReturnType<typeof template>>,name:string,id:string,works:readonly Craft[],[from,to]:readonly [number,number],fps=20):Hands[] {
  const gestures=works.map(w=>{const g=gestureFrom({name:'souls:craft',start:w.start*1e6,ends:[w.end*1e6],limbs:['souls:hand-'+w.hand]});assert(g);g.touch=[w.at[0]*1000,w.at[2]*1000,w.at[1]*1000];return g;});
  const body={entity:id,node:id,soul:'s',name:'P',heading:0,samples:[{at:0,p:[0,0,0]}],held:[],heldEntries:[],gestures,look:{family:'humanoid',model:name,params:{}}};
  type Read=ConstructorParameters<typeof TakePeople>[0];
  const takes=Array.from({length:Math.ceil(to*2)+1},(_,k)=>chunkOf([body] as unknown as Parameters<typeof chunkOf>[0],k*10,{rulesVersion:'at-work',datetime:null},10).take as unknown as Read);
  const first=Math.floor(from*2);let now=first;
  const people=new TakePeople(takes[first]);people.setTemplates([source]);people.setBodyTemplates(new Map([[name,source]]));
  const out:Hands[]=[];
  try {
    for(let n=0;n<(to-from)*fps;n++){
      const at=from+n/fps,k=Math.floor(at*2+1e-9);
      if(k!==now){people.setTake(takes[now=k]);people.setWaterHistory(takes.slice(first,k+1));}
      people.show(at-now*.5,40+at);
      const arms=(people as unknown as {humans:HumanViews}).humans.bones()[id].arms as {side:Side;palm:number[]}[],palm=(s:Side)=>new THREE.Vector3(...arms.find(a=>a.side===s)!.palm);
      out.push({left:palm('left'),right:palm('right')});
    }
  } finally {people.dispose();}
  return out;
}
const EASEL=[.55,1.25,0] as const, BENCH=[.75,.92,0] as const;
setHumanGround(()=>0);

for(const name of Object.keys(CHARACTER_WIRE))test(`the working hand of ${name} is at the point the world names, the other lies by the work`,async()=>{
  const source=await template(name);
  for(const hand of ['right','left'] as const){
    const other=hand==='right'?'left':'right',easel=film(source,name,'a',[{start:0,end:9,hand,at:EASEL}],[2,8]),ups=easel.map(f=>f[hand].y);
    // (its fingers are at the picture: the palm is a hand's breadth before it, and no hand is in it; the other arm hangs)
    for(const f of easel){assert(Math.abs(f[hand].z)<.09&&f[hand].x>EASEL[0]-.14&&f[hand].x<EASEL[0]-.07,`${hand}: ${f[hand].x.toFixed(3)} m ahead, ${f[hand].z.toFixed(3)} m aside`);
      assert(f[other].y<.95&&f[other].x<.25,`${other}: ${f[other].y.toFixed(3)} m high, ${f[other].x.toFixed(3)} m ahead`);assert(f[hand].y>EASEL[1]&&f[hand].y<EASEL[1]+.16,`${hand}: ${f[hand].y.toFixed(3)} m high`);}
    assert(Math.max(...ups)-Math.min(...ups)>.05,'and makes strokes there');
    // out of an arm's reach: over the near part of the bench at its height, no further out than the arm goes
    for(const f of film(source,name,'a',[{start:0,end:9,hand,at:BENCH}],[2,8])){
      assert(f[hand].y>BENCH[1]&&f[hand].y<BENCH[1]+.18,`${hand}: ${f[hand].y.toFixed(3)} m high at the bench`);
      assert(f[hand].x>.35&&f[hand].x<BENCH[0],`${hand}: ${f[hand].x.toFixed(3)} m ahead`);
      assert(f[other].y<BENCH[1]+.08&&f[other].x>.3,`${other}: beside the work, ${f[other].y.toFixed(3)} m high`);
    }
  }
});

test('two who work side by side do not stroke in step, and each has the same strokes on every page',async()=>{
  const source=await template('casual'),ups=(id:string)=>film(source,'casual',id,[{start:0,end:9,hand:'right',at:EASEL}],[2,8]).map(f=>f.right.y);
  const a=ups('v2_a'),b=ups('v2_b'),again=ups('v2_a');
  assert.deepEqual(again,a);
  assert(Math.max(...a.map((y,i)=>Math.abs(y-b[i])))>.03);
});

test('a page that comes in while somebody works shows the picture of one that watched from the start',async()=>{
  const source=await template('casual');
  for(const at of [EASEL,BENCH]){
    const works=[{start:1,end:20,hand:'right' as const,at}],all=film(source,'casual','a',works,[0,12]);
    // (an arm comes in over the third of a second in which any act's does)
    for(const from of [3,6.5,9]){const late=film(source,'casual','a',works,[from,12]),i=from*20;
      late.forEach((f,n)=>{for(const s of ['left','right'] as const)assert(f[s].distanceTo(all[i+n][s])<.002,`in at ${from} s, ${n/20} s later: the ${s} hand is ${f[s].distanceTo(all[i+n][s]).toFixed(3)} m off`);});}
    // the world writes the work again as it goes on: the hand does not start anew
    const again=film(source,'casual','a',[{...works[0],end:9},{...works[0],start:6,end:20}],[0,12]);
    again.forEach((f,n)=>assert(f.right.distanceTo(all[n].right)<.002,`${n/20} s: ${f.right.distanceTo(all[n].right).toFixed(3)} m off after a second record`));
  }
});

test('no hand jumps as work begins and ends',async()=>{
  const source=await template('casual');
  for(const at of [EASEL,BENCH]){const f=film(source,'casual','a',[{start:1,end:6,hand:'right',at}],[0,8]);
    f.forEach((now,i)=>{if(i)for(const s of ['left','right'] as const)assert(now[s].distanceTo(f[i-1][s])<.26,`${i/20} s: the ${s} hand goes ${now[s].distanceTo(f[i-1][s]).toFixed(3)} m in a frame`);});}
});

test('one function places one hand or two about a point, says how far a hand stays off, and never jumps at the arm\'s end',()=>{
  const v=(x:number,y:number,z:number)=>new THREE.Vector3(x,y,z),fwd=v(1,0,0),right=v(0,0,1),arm=.62;
  const place=(work:Work,side:0|1,point:readonly number[],from=v(.4,.9,0))=>{const t=from.clone(),short=handAtWork(t,work,side,point,v(0,1.35,side?.19:-.19),arm,fwd,right);return {t,short};};
  // two hands on a bar overhead, either side of the point the world names
  const bar:Work={off:[[0,.2,0],[0,.2,0]],k:1,reach:.98};
  for(const side of [0,1] as const){const {t,short}=place(bar,side,[0,1.95,0]);assert(t.distanceTo(v(0,1.95,side?.2:-.2))<1e-9);assert.equal(short,0);}
  const high=place(bar,1,[0,2.4,0]);assert(Math.abs(high.t.distanceTo(v(0,1.35,.19))-.98*arm)<1e-9);assert(Math.abs(high.short-high.t.distanceTo(v(0,2.4,.2)))<1e-9&&high.short>.4);
  // a hand that lies by the work is on it, a little higher or lower than its pose; at work much higher it hangs; half the way at half
  const one:Work={off:[null,[0,0,.05]],k:1};
  for(const y of [.7,1])assert(Math.abs(place(one,0,[.4,y,0]).t.y-y-.05)<1e-9);assert(place(one,0,[.4,1.3,0]).t.distanceTo(v(.06,1.35-.96*arm,-.27))<1e-9);
  assert(place({...one,k:.5},1,[.4,1.25,.19]).t.distanceTo(v(.4,1.1,.095))<1e-9);
  for(let y=.6,last:number|undefined;y<1.5;y+=.001){const now=place(one,0,[.4,y,0]).t.y;if(last!==undefined)assert(Math.abs(now-last)<.02,`${y.toFixed(3)}: ${last} to ${now}`);last=now;}
  // the point goes away from the body in millimetres, ahead, up and down: the hand never goes further than it does by more than an arm would show
  for(const way of [v(1,0,0),v(.3,1,0),v(.05,1,0),v(.5,-1,.2)]){let last:THREE.Vector3|undefined;way.normalize();
    for(let d=.2;d<1.2;d+=.001){const {t}=place(one,1,v(0,1.3,.19).addScaledVector(way,d).toArray());if(last)assert(t.distanceTo(last)<.012,`${way.toArray()} at ${d.toFixed(3)}: ${t.distanceTo(last).toFixed(4)}`);last=t;}}
});
