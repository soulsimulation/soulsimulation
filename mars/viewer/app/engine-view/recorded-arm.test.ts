// #10503: a move drawn with a one-armed animation is made by the hand the world recorded: a kettle held in the left hand was poured
// by the empty right one, the kettle sinking to the body's side.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, setHumanGround} from './humans.ts';
import {TakePeople} from './take-replay.ts';
import {MIRRORED, mirrorClip} from './mirror-clip.ts';
import {DRAWS} from '../../../../apps/web/src/v2-engine/draws.generated.ts';
import {gestureFrom} from '../../../../apps/web/src/v2-engine/take-gestures.ts';
import {chunkOf} from '../../../../apps/web/src/v2-engine/takes.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'held-through-test-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh=await read(wire.mesh);
  mesh.animations=(await read(wire.clips)).animations;
  return templateFromGltf(name,mesh);
}
const Q=2**30, kindHash='ab'.repeat(32), resources=[['souls:hand-left',2,1],['souls:hand-right',2,2]] as const;
type Slot=1|2;
/** What the world says the body `b` holds from `at` on: a thing in the left hand's place (1), the right one's (2), both or none. */
const holds=(slots:readonly Slot[],at=0)=>({observedAt:at,entries:slots.map(slot=>({id:'x'+slot,kind:'test:thing@1',parent:'b',slot,pos:[0,0,0] as const,rot:[Q,0,0,0] as const,fields:{}}))});
const picture=()=>{const object=new THREE.Mesh(new THREE.BoxGeometry(.2,.09,.2),new THREE.MeshBasicMaterial());return {object,grip:[-.09,0,0] as const,bounds:{min:[-.1,-.045,-.1] as const,max:[.1,.045,.1] as const},dispose(){object.geometry.dispose();}};};
type Side='left'|'right';
type Move={move:string;start:number;end:number;hand?:Side|'both';aimed?:boolean};
const side=(hand:Side)=>hand==='left'?0:1;
/** Both palms (left, right) at each frame from `from` to `to`, s, by the take path: the world's record of the moves and of what is held. */
function film(source:Awaited<ReturnType<typeof template>>,name:string,id:string,moves:readonly Move[],held:readonly ReturnType<typeof holds>[],[from,to,fps]:readonly [number,number,number],clock=40,feet=false,live=false){
  const gestures=moves.map(m=>{const g=gestureFrom({name:'souls:'+m.move,start:m.start*1e6,ends:[m.end*1e6],...(m.hand?{limbs:(m.hand==='both'?['left','right']:[m.hand]).map(l=>'souls:hand-'+l)}:{})});assert(g,m.move);if(m.aimed)g.target='other';return g;});
  const body={entity:id,node:id,soul:'s',name:'P',heading:0,samples:[{at:0,p:[0,0,0] as [number,number,number]}],held:[],heldEntries:held,gestures,look:{family:'humanoid',model:name,params:{},nativeBody:'b',nativeKindHash:kindHash,nativeResources:resources}};
  const other={...body,entity:'other',node:'other',samples:[{at:0,p:[1500,0,0]}],heldEntries:[holds([])],gestures:[],look:{...body.look,nativeBody:'c'}};
  // (live: the half-second takes the page gets, each read with those before it)
  type Read=ConstructorParameters<typeof TakePeople>[0];const long=live?10:140,takes=Array.from({length:live?Math.ceil(to*2)+1:1},(_,k)=>chunkOf([body,other] as unknown as Parameters<typeof chunkOf>[0],k*long,{rulesVersion:'held-through',datetime:null},long).take as unknown as Read);let now=0;
  const people=new TakePeople(takes[0],{heldPicture:picture});
  people.setTemplates([source]);people.setBodyTemplates(new Map([[name,source]]));
  const out:THREE.Vector3[][]=[];
  try {
    for(let at=from;at<to;at+=1/fps){
      if(live){const k=Math.floor(at*2);if(k!==now){people.setTake(takes[now=k]);people.setWaterHistory(takes.slice(0,k+1));}}
      people.show(at-now*long/20,clock+at);
      if(feet){const rig=(people as unknown as {humans:{views:Map<string,{rig:{holder:THREE.Object3D}}>}}).humans.views.get(id)!.rig.holder;rig.updateWorldMatrix(true,true);out.push(['FootL','FootR'].map(b=>new THREE.Vector3().setFromMatrixPosition(rig.getObjectByName(b)!.matrixWorld)));continue;}
      const arms=(people as unknown as {humans:HumanViews}).humans.bones()[id].arms as {side:Side;palm:number[]}[];out.push((['left','right'] as const).map(w=>new THREE.Vector3(...arms.find(a=>a.side===w)!.palm)));}
  } finally {people.dispose();}
  return out;
}
/** The longest way either palm goes in one frame, m. */
const furthest=(f:readonly THREE.Vector3[][])=>f.reduce((most,now,i)=>i?Math.max(most,...now.map((p,k)=>p.distanceTo(f[i-1][k]))):0,0);

/** The moves whose drawing names an animation. */
const CLIPS=Object.entries(DRAWS).flatMap(([move,d])=>d.clip?[{move,clip:d.clip.clip}]:[]);
const mate=(n:string)=>n.endsWith('L')?n.slice(0,-1)+'R':n.endsWith('R')?n.slice(0,-1)+'L':n;

test('#10503: the mirrored copy of an animation has every bone where the mirror shows its mate, and is made once', async t => {
  assert(CLIPS.length>=3);
  for(const name of Object.keys(CHARACTER_WIRE)){
    const source=await template(name),scene=source.gltf.scene;
    await t.test(name,()=>{
      const pose=(clip:THREE.AnimationClip,at:number)=>{
        const mixer=new THREE.AnimationMixer(scene),action=mixer.clipAction(clip),out=new Map<string,THREE.Vector3>();action.play();action.time=at;mixer.update(0);scene.updateMatrixWorld(true);
        const back=scene.matrixWorld.clone().invert();scene.traverse(o=>{if((o as THREE.Bone).isBone)out.set(o.name,new THREE.Vector3().setFromMatrixPosition(o.matrixWorld).applyMatrix4(back));});
        mixer.stopAllAction();mixer.uncacheRoot(scene);return out;
      };
      for(const clipName of new Set(CLIPS.map(c=>c.clip))){
        const clip=THREE.AnimationClip.findByName(source.gltf.animations,clipName)!,idle=THREE.AnimationClip.findByName(source.gltf.animations,'Idle')!,copy=mirrorClip(clip,scene,idle);
        assert.equal(copy.name,clipName+MIRRORED);assert(mirrorClip(clip,scene,idle)===copy,'one copy for the model, whoever plays it');
        assert.equal(copy.duration,clip.duration);assert.equal(copy.tracks.length,clip.tracks.length);
        // the legs of one that stands as the idle does are left where they stand; from the chest upwards it is mirrored
        const stand=pose(idle,0),keeps=['FootL','FootR'].every(b=>pose(clip,0).get(b)!.distanceTo(stand.get(b)!)<.03),legs=/Leg|Foot|Hips|Body|Root|PT[LR]$/;
        assert.equal(keeps,clipName==='Interact',clipName);
        for(let at=0;at<clip.duration;at+=clip.duration/9){
          const own=pose(clip,at),seen=pose(copy,at),chest=own.get('Chest')!,moved=keeps?seen.get('Chest')!.clone().sub(new THREE.Vector3(-chest.x,chest.y,chest.z)):new THREE.Vector3();
          assert(moved.length()<.04,`${clipName}: the chest is ${moved.length().toFixed(3)} m beside its place`);
          for(const [bone,p] of own){
            if(keeps&&legs.test(bone)){assert(seen.get(bone)!.distanceTo(p)<.001,`${clipName} at ${at.toFixed(2)} s: ${bone} moved`);continue;}
            if(keeps&&/Abdomen|Torso/.test(bone))continue;
            const q=seen.get(mate(bone))!.clone().sub(moved),off=Math.hypot(p.x+q.x,p.y-q.y,p.z-q.z);assert(off<.004,`${clipName} at ${at.toFixed(2)} s: ${mate(bone)} is ${off.toFixed(3)} m off`);
          }
        }
      }
    });
  }
});

test('#10503: the hand the world recorded makes the move, with a thing in it, with one in the other hand, and with none', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        for(const {move} of CLIPS)for(const what of ['nothing held','held in it','held in the other'] as const){
          /** How far the recorded hand goes, and the other one, m. */
          const way=(hand:Side)=>{const k=side(hand),slot=(what==='held in it'?k+1:2-k) as Slot,h=what==='nothing held'?[holds([])]:[holds([]),holds([slot],1e5)],f=film(source,name,'ab',[{move,start:1,end:4,hand}],h,[1.2,4,10],10),still=film(source,name,'ab',[],h,[1.2,4,10],10);return [k,1-k].map(j=>Math.max(...f.map((p,i)=>p[j].distanceTo(still[i][j]))));};
          const left=way('left'),right=way('right');
          assert(right[0]>.25,`${move}, ${what}: the right hand goes ${right[0].toFixed(2)} m`);
          assert(Math.abs(left[0]-right[0])<.2,`${move}, ${what}: recorded on the left, that hand goes ${left[0].toFixed(2)} m; the right one ${right[0].toFixed(2)}`);
          assert(left[1]<.25,`${move}, ${what}: the other hand goes ${left[1].toFixed(2)} m along`); // (the body at rest does not hang its two arms alike)
        }
      });
    }
  } finally {setHumanGround(null);}
});

test('#10503: a move made with two arms, or with no hand recorded, is drawn as it was', async () => {
  setHumanGround(()=>0);
  try {
    const source=await template('casual'),drawn=(move:string,hand?:Side)=>film(source,'casual','ab',[{move,start:1,end:4,hand}],[holds([])],[.8,6,10]).map(p=>p.map(q=>q.toArray()));
    for(const move of ['cheer','stretch','dance','jump'])assert.deepEqual(drawn(move,'left'),drawn(move,'right'),move);
    for(const {move} of CLIPS)assert.deepEqual(drawn(move),drawn(move,'right'),move);
  } finally {setHumanGround(null);}
});

test('#10503: no hand jumps as such a move begins, ends or goes over into another', async t => {
  setHumanGround(()=>0);
  try {
    for(const [name,id] of [['casual','ab'],['woman','soul-7']] as const){
      const source=await template(name);
      for(const {move} of CLIPS)await t.test(`${name} ${move}`,()=>{
        const next:readonly (readonly [string,Move[]])[]=[['alone',[]],['then a nod',[{move:'nod',start:3,end:4}]],['then a wave with the other hand',[{move:'wave',start:3,end:5,hand:'right'}]],['then another with the other hand',[{move:move==='pour'?'fill':'pour',start:3,end:5,hand:'right'}]],['a nod in the middle',[{move:'nod',start:2,end:2.4}]]];
        const swap=(m:Move):Move=>m.hand==='right'?{...m,hand:'left'}:m;
        for(const [what,more] of next)for(const slots of [[],[1],[2]] as Slot[][]){
          const run=(hand:Side,rest:Move[],held:Slot[],when:readonly [number,number,number])=>film(source,name,id,[{move,start:1,end:3,hand},...rest],[holds([]),holds(held,1e5)],when,10); // (the clock at a time when the idle body is quiet)
          const far=furthest(run('left',more,slots,[.8,5.5,60])),asRight=furthest(run('right',more.map(swap),slots.map(x=>x===1?2:1),[.8,5.5,60]));
          assert(far<Math.max(.13,asRight+.04),`${what}, ${slots.length?'held in '+slots.join('+'):'nothing held'}: a hand goes ${far.toFixed(3)} m in one frame; made with the right hand ${asRight.toFixed(3)}`);
          // looked into in the middle of a fade, the body is as it is when watched up to there
          for(const at of [1.1,3.1]){const [opened]=run('left',more,slots,[at,at+.01,60]),watched=run('left',more,slots,[at-.5,at+.01,20]).at(-1)!;opened.forEach((p,k)=>assert(p.distanceTo(watched[k])<.02,`${what}, at ${at} s: opened there, a hand is ${p.distanceTo(watched[k]).toFixed(3)} m from where it is`));}
        }
      });
    }
  } finally {setHumanGround(null);}
});

test('#10503: the feet stay where they stand while the left hand makes a move that is made standing as the body idles', async () => {
  setHumanGround(()=>0);
  try {
    for(const [name,id] of [['casual','ab'],['woman','soul-7']] as const){
      const source=await template(name);
      for(const {move,clip} of CLIPS){
        const way=(hand:Side)=>{const f=film(source,name,id,[{move,start:1,end:3,hand}],[holds([])],[.8,4.5,30],10,true);return Math.max(...f.flatMap(p=>p.map((q,k)=>q.distanceTo(f[0][k]))));};
        const left=way('left'),right=way('right');
        if(clip==='Interact')assert(left<.01,`${name}, ${move}: a foot goes ${left.toFixed(3)} m`);else assert(left<=right+.01,`${name}, ${move}: a foot goes ${left.toFixed(3)} m, with the right hand ${right.toFixed(3)}`);
      }
    }
  } finally {setHumanGround(null);}
});

test('#10503: such a move goes out on the arm that made it: the other hand does not stir as it ends', async () => {
  setHumanGround(()=>0);
  try {
    const source=await template('casual');
    for(const {move} of CLIPS)for(const end of [2.8,3.2])for(const before of [[],[{move:move==='pour'?'fill':'pour',start:.5,end:1,hand:'left' as const}]]){
      const f=film(source,'casual','ab',[...before,{move,start:1,end,hand:'left'},{move:'shrug',start:end,end:end+1.5}],[holds([])],[end,end+.11,20],10),off=f.at(-1)![1].distanceTo(f[0][1]);
      assert(off<.05,`${move} until ${end} s${before.length?', after another of the same hand':''}: 0.1 s later the right hand is ${off.toFixed(3)} m from where it was`);
    }
  } finally {setHumanGround(null);}
});

test('#10503: a one-armed move that follows one of the other hand leaves that hand to go back by itself', async t => {
  setHumanGround(()=>0);
  try {
    for(const [name,id] of [['casual','ab'],['woman','soul-7']] as const){
      const source=await template(name),from=['handshake','knock','touch','raise_glass'];
      await t.test(name,()=>{
        for(const before of from)for(const then of [...from,'high_five'])if(then!==before)for(const hand of ['left','right'] as const){
          const far=furthest(film(source,name,id,[{move:before,start:1,end:3,hand},{move:then,start:3,end:5,hand:hand==='left'?'right':'left'}],[holds([])],[2.8,3.6,60],10));
          assert(far<.2,`${before} with the ${hand} hand, then ${then} with the other: a hand goes ${far.toFixed(2)} m in one frame`);
        }
      });
    }
  } finally {setHumanGround(null);}
});

test('#10503: cut into the half-second takes the page gets, a hand that let go on the cut is not taken for the hand of the move after it', async t => {
  setHumanGround(()=>0);
  try {
    for(const [name,id] of [['casual','ab'],['woman','soul-7']] as const){
      const source=await template(name);
      await t.test(name,()=>{
        for(const before of ['touch','knock','pour'])for(const ends of [2,1.8])for(const between of ['craft','cheer']){
          const moves:Move[]=[{move:before,start:1,end:ends,hand:'left'},{move:between,start:ends,end:3,hand:'both'},{move:'handshake',start:3,end:5,hand:'right'}];
          const [whole,cut]=[false,true].map(live=>film(source,name,id,moves,[holds([])],[1.6,3.6,60],10,false,live));
          const off=Math.max(...whole.flatMap((p,i)=>p.map((q,k)=>q.distanceTo(cut[i][k]))));
          assert(off<.02,`${before} until ${ends} s, ${between} with both hands, a handshake: a hand is ${off.toFixed(2)} m from where one long take has it`);
        }
      });
    }
  } finally {setHumanGround(null);}
});
