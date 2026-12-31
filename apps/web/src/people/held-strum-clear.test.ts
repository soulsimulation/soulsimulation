// #11483: who strums a held instrument has the arm over its rim and the hand on its strings, not through the wood.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';
import {strumReady} from '../replay/take-replay.ts';
await strumReady();

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'strum-test-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh=await read(wire.mesh);
  mesh.animations=(await read(wire.clips)).animations;
  return templateFromGltf(name,mesh);
}
const Q=2**30, kindHash='ab'.repeat(32), resources=[['souls:hand-left',2,1],['souls:hand-right',2,2]] as const;
/** The instrument's body, two rounds one over the other: how high, how wide, and half its depth, m. */
const ROUNDS=[[.09,.19],[.33,.145]] as const, HALF=.045, ARM=.03;
type Limb={upper:THREE.Object3D;lower:THREE.Object3D;hand:THREE.Object3D};

test('#11483: the strumming arm goes over the rim of a held instrument, its palm before the face', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        for(const slot of [1,2] as const)for(const base of ['idle','sit'] as const){
          const views=new HumanViews();views.setTemplates([source]);
          const thing=new THREE.Group();
          views.setHeldPictureFactory(()=>({object:thing,grip:[0,.8,0],bounds:{min:[-.19,-.1,-HALF],max:[.19,1.07,.052]},dispose(){}}) as never);
          try {
            for(const age of [1.5,1.8,2.1,2.4]){
              views.setFrame([{id:'one',p:[0,base==='sit'?.45:0,0],yaw:0,walk:0,walkDist:0,baseActivity:base,restAge:age,activity:base,activityAge:age,prop:'guitar',nativeHands:{body:'b',kindHash,resources},heldArmKnown:true,
                strum:{id:'x',hand:slot===1?'left':'right',weight:1,seconds:age},heldEntries:{observedAt:0,entries:[{id:'x',kind:'test:strings@1',parent:'b',slot,pos:[0,0,0],rot:[Q,0,0,0],fields:{}}]}} as unknown as SampledHuman],40+age);
              views.render(1);
              const arms=views.bones().one.arms, i=arms.findIndex(a=>a.side===(slot===1?'right':'left')), why=`${base}, neck in the ${slot===1?'left':'right'} hand, ${age} s`;
              const arm=[...(views as unknown as {views:Map<string,{arms:Limb[]}>}).views.values()][0].arms[i];
              thing.updateWorldMatrix(true,true);
              const from=arm.upper.getWorldPosition(new THREE.Vector3()), at=arm.lower.getWorldPosition(new THREE.Vector3()).sub(from);
              assert(at.x<.08&&at.y<0&&Math.abs(at.z)>.1,`${why}: the elbow is not beside the player but ${at.toArray().map(q=>q.toFixed(2))} from the shoulder`);
              const own=(o:THREE.Object3D)=>thing.worldToLocal(o.getWorldPosition(new THREE.Vector3())), elbow=own(arm.lower), wrist=own(arm.hand);
              const palm=thing.worldToLocal(new THREE.Vector3(...arms[i].palm as [number,number,number]));
              assert(palm.z>HALF,`${why}: the palm is ${palm.z.toFixed(3)} m before the middle, inside the wood`);
              assert(palm.z<HALF+.1&&palm.y<.5,`${why}: the palm is not at the strings`);
              for(let k=0;k<=10;k++){const p=elbow.clone().lerp(wrist,k/10);
                for(const [y,r] of ROUNDS){const deep=Math.min(r+ARM-Math.hypot(p.x,p.y-y),HALF+ARM-Math.abs(p.z));assert(deep<.01,`${why}: the forearm is ${deep.toFixed(3)} m in the wood`);}}
            }
          } finally {views.clear();}
        }
      });
    }
  } finally {setHumanGround(()=>0);}
});

test('#11483: the strumming elbow goes to its place and back evenly, with no jump at the first or the last picture', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        for(const slot of [1,2] as const)for(const base of ['idle','sit'] as const){
          let last:THREE.Vector3|undefined;
          for(const weight of [0,.001,.1,.2,.3,.4,.5,.6,.7,.8,.9,1]){
            const views=new HumanViews();views.setTemplates([source]);
            const thing=new THREE.Group();
            views.setHeldPictureFactory(()=>({object:thing,grip:[0,.8,0],bounds:{min:[-.19,-.1,-HALF],max:[.19,1.07,.052]},dispose(){}}) as never);
            try {
              views.setFrame([{id:'one',p:[0,base==='sit'?.45:0,0],yaw:0,walk:0,walkDist:0,baseActivity:base,restAge:1.5,activity:base,activityAge:1.5,prop:'guitar',nativeHands:{body:'b',kindHash,resources},heldArmKnown:true,
                ...(weight?{strum:{id:'x',hand:slot===1?'left':'right',weight,seconds:1.5}}:{}),heldEntries:{observedAt:0,entries:[{id:'x',kind:'test:strings@1',parent:'b',slot,pos:[0,0,0],rot:[Q,0,0,0],fields:{}}]}} as unknown as SampledHuman],41.5);
              views.render(1);
              const i=views.bones().one.arms.findIndex(a=>a.side===(slot===1?'right':'left'));
              const elbow=[...(views as unknown as {views:Map<string,{arms:Limb[]}>}).views.values()][0].arms[i].lower.getWorldPosition(new THREE.Vector3());
              if(last)assert(elbow.distanceTo(last)<(weight===.001?.01:.07),`${base}, neck in the ${slot===1?'left':'right'} hand, share ${weight}: the elbow goes ${(elbow.distanceTo(last)*100).toFixed(1)} cm at once`);
              last=elbow;
            } finally {views.clear();}
          }
        }
      });
    }
  } finally {setHumanGround(()=>0);}
});
