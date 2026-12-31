// #10436: a gesture made with both arms (folded arms) is drawn only while both hands are free. With a thing in one hand its
// other half was drawn alone: a forearm across the chest, the hand at the other shoulder. Empty hands still fold, and a
// thing that comes into a hand or leaves it makes no jump of the free one.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'half-gesture-test-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh=await read(wire.mesh);
  mesh.animations=(await read(wire.clips)).animations;
  return templateFromGltf(name,mesh);
}
const Q=2**30, nativeHands={body:'b',kind:'souls:body@1',resources:[['souls:hand-left',2,1],['souls:hand-right',2,2]] as const};
/** What the world records as held: a thing in slot 1 (left) or 2 (right), or nothing. */
const holds=(slot:0|1|2)=>({nativeHands,heldArmKnown:true,heldEntries:{observedAt:1,entries:slot?[{id:'x',kind:'test:thing@1',parent:'b',slot,pos:[0,0,0] as const,rot:[Q,0,0,0] as const}]:[]}});

test('#10436: folded arms are not half drawn beside a held thing, and empty hands still fold', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        const views=new HumanViews();views.setTemplates([source]);
        views.setHeldPictureFactory(()=>{const object=new THREE.Mesh(new THREE.BoxGeometry(.1,.1,.1),new THREE.MeshBasicMaterial());return {object,grip:[0,0,0],bounds:{min:[-.05,-.05,-.05],max:[.05,.05,.05]},dispose(){object.geometry.dispose();}};});
        const body=(at:number,extra:Partial<SampledHuman>)=>{
          views.setFrame([{id:'one',p:[0,0,0],yaw:0,walk:0,walkDist:0,baseActivity:'idle',restAge:20,activity:'idle',...extra}],at);views.render(1);
          const arms=views.bones().one.arms as {side:string;palm:number[]}[];
          return Object.fromEntries(arms.map(a=>[a.side,new THREE.Vector3(...a.palm)])) as Record<'left'|'right',THREE.Vector3>;
        };
        try {
          // when this body folds its arms: both hands above its waist and past its middle, the left one to the right
          const crossed=(p:Record<'left'|'right',THREE.Vector3>)=>p.left.y>1.1&&p.right.y>1.1&&p.left.z>.1&&p.right.z<-.1, times:number[]=[];
          for(let at=40;at<114;at+=.25)if(crossed(body(at,holds(0))))times.push(at);
          assert(times.length>20,`empty hands fold for some seconds of each round: ${times.length} frames`);
          for(const [slot,free] of [[1,'right'],[2,'left']] as const)for(const at of times){
            const p=body(at,holds(slot))[free],mid=free==='left'?p.z:-p.z;
            assert(p.y<1&&mid<0,`the ${free} hand beside a thing in the other: ${p.toArray().map(x=>x.toFixed(2))} at ${at}`);
          }
          // a thing comes into the right hand while the arms are folded, and leaves it: the left arm goes down and up at the
          // pace a held arm is eased at, with no step
          const from=times[4], sample=(slot:0|2)=>({id:'one',p:[0,0,0],yaw:0,walk:0,walkDist:0,baseActivity:'idle',restAge:20,activity:'idle',...holds(slot)}) as SampledHuman;
          for(const [was,now] of [[0,2],[2,0]] as const){
            let last=body(from-.02,holds(was)).left,most=0,first=last;
            for(let age=0;age<.6;age+=.02){
              const p=body(from+age,{...holds(now),...(age<.4?{heldArmOrigin:{at:from,age,hands:['right'],sample:sample(was),history:[]}}:{})}).left;
              most=Math.max(most,p.distanceTo(last));last=p;
            }
            assert(first.distanceTo(last)>.4&&most<.1,`${was?'left':'taken'}: ${first.distanceTo(last).toFixed(2)} m in all, at most ${most.toFixed(3)} m in 20 ms`);
          }
          // put down again before the arm is there: it turns back from where it is
          const taken={at:from,hands:['right'] as const,sample:sample(0)}, away=.15;
          const before=body(from+away,{...holds(2),heldArmOrigin:{...taken,age:away,history:[]}}).left;
          const after=body(from+away,{...holds(0),heldArmOrigin:{at:from+away,age:0,hands:['right'],sample:sample(2),history:[{offset:away,...taken,age:away}]}}).left;
          assert(before.distanceTo(after)<1e-3,`taken and put down within ${away} s: the other hand jumps ${before.distanceTo(after).toFixed(3)} m`);
        } finally {views.clear();}
      });
    }
  } finally {setHumanGround(null);}
});
