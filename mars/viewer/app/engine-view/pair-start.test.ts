// A handshake, a high five, a fist bump or a hug begins from the pose the body stood in: folded arms, a hand at the hair, a thing at the belt.
// The arms go over into it, as into every other move, and are where it wants them by the time the two bodies touch. A high five's record ends
// with the hand still up: it comes down, it does not drop.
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
import {gestureFrom} from '../../../../apps/web/src/v2-engine/take-gestures.ts';
import {chunkOf} from '../../../../apps/web/src/v2-engine/takes.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'pair-start-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh=await read(wire.mesh);
  mesh.animations=(await read(wire.clips)).animations;
  return templateFromGltf(name,mesh);
}
const Q=2**30, START=3, kindHash='ab'.repeat(32), resources=[['souls:hand-left',2,1],['souls:hand-right',2,2]] as const;
const picture=()=>{const object=new THREE.Mesh(new THREE.BoxGeometry(.2,.09,.2),new THREE.MeshBasicMaterial());return {object,grip:[-.09,0,0] as const,bounds:{min:[-.1,-.045,-.1] as const,max:[.1,.045,.1] as const},dispose(){object.geometry.dispose();}};};
/** Each move with its phases' ends (content/moves), s after its start, the hands its record names and how far the other body stands, m. */
const MOVES:[move:string,ends:number[],limbs:readonly ('left'|'right')[],gap:number][]=[
  ['handshake',[.6,1.8,2.3],['right'],.85],['handshake',[.6,1.8,2.3],['left'],.85],['high_five',[.4,.8],['right'],.75],['high_five',[.4,.8],['left'],.75],
  ['fist_bump',[.4,.8],['right'],.8],['fist_bump',[.4,.8],['left'],.8],['hug',[.7,2.2,2.8],['left','right'],.52],
];
/** Moments of the idle turns: none, a hand at the hair, folded arms. */
const PHASES=[0,46,69];

test('a move made with another body begins without a jump of either hand, empty, one full or both, has its hands in place when they touch, and a high five ends without one', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        for(const [move,ends,limbs,gap] of MOVES)for(const slots of [[],[1],[2],[1,2]]){
          const why=`${move} with the ${limbs.join(' and ')}, ${['empty hands','the left full','the right full','both full'][slots.reduce((a,b)=>a+b,0)]}`, there:THREE.Vector3[][]=[];
          for(const phase of PHASES){
            const gesture=gestureFrom({name:'souls:'+move,start:START*1e6,ends:ends.map(e=>(START+e)*1e6),limbs:limbs.map(l=>'souls:hand-'+l)});assert(gesture);gesture.target='other';
            const body={entity:'one',node:'one',soul:'s',name:'P',heading:0,samples:[{at:0,p:[0,0,0]}],held:[],heldEntries:[{observedAt:0,entries:slots.map(slot=>({id:'x'+slot,kind:'test:thing@1',parent:'b',slot,pos:[0,0,0],rot:[Q,0,0,0],fields:{}}))}],
              gestures:[gesture],look:{family:'humanoid',model:name,params:{},nativeBody:'b',nativeKindHash:kindHash,nativeResources:resources}};
            const other={...body,entity:'other',node:'other',samples:[{at:0,p:[gap*1000,0,0]}],heldEntries:[{observedAt:0,entries:[]}],gestures:[],look:{...body.look,nativeBody:'c'}};
            const people=new TakePeople(chunkOf([body,other] as unknown as Parameters<typeof chunkOf>[0],0,{rulesVersion:'pair-start',datetime:null},120).take as unknown as ConstructorParameters<typeof TakePeople>[0],{heldPicture:picture});
            people.setTemplates([source]);people.setBodyTemplates(new Map([[name,source]]));
            try {
              let last:THREE.Vector3[]|null=null,touch:THREE.Vector3[]=[];
              for(let k=-6;k<=(move==='high_five'?90:24);k++){
                const at=START+k/60;people.show(at,40+phase+at);
                const now=((people as unknown as {humans:HumanViews}).humans.bones().one.arms as {palm:number[]}[]).map(a=>new THREE.Vector3(...a.palm));
                if(last)now.forEach((p,i)=>{const far=p.distanceTo(last![i]);assert(far<=.12,`${why}, ${phase} s: a hand goes ${far.toFixed(2)} m in one frame, ${(k/60).toFixed(2)} s after it began`);});
                last=now;if(k===24)touch=now;
              }
              there.push(touch);
            } finally {people.dispose();}
          }
          // 0.4 s in, the first contact of the shortest of them, whatever the arms came from (a hand that hangs beside the move sways as it likes)
          for(const hands of there)hands.forEach((p,i)=>{const off=p.distanceTo(there[0][i]);assert(off<.02||p.y<.8,`${why}: a hand is ${off.toFixed(3)} m elsewhere when they touch`);});
        }
      });
    }
  } finally {setHumanGround(null);}
});
