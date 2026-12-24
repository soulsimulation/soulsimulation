// #10451: a thing a body holds is drawn, as itself, through whatever the body does, and the hand that holds stays with it: the
// rest of the body has the move. Before, a move aimed at another body took the picture away or put an old stand-in in its
// place, and a clip of the whole body threw the thing about (over the head in a stretch).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';
import {TakePeople} from './take-replay.ts';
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
const acts=[...new Set(Object.values(DRAWS).flatMap(d=>d.activity?[d.activity]:[]))];
/** What the whole body leaves the ground or lies down for: the hold goes with it. */
const OFF_ITS_FEET=new Set(['pushups','situps','stargaze','jump','yoga']);

test('#10451: a held thing is drawn as itself, its hand at it, through every move the page draws', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        for(const slot of [1,2] as const)for(const partner of [undefined,'other'])for(const activity of acts){
          const views=new HumanViews();views.setTemplates([source]);
          let shown:THREE.Object3D|null=null;
          views.setHeldPictureFactory(()=>{const p=picture();shown=p.object;return p;});
          const palm=(what:string,activityAge:number,extra:Partial<SampledHuman>={})=>{
            views.setFrame([{id:'one',p:[0,0,0],yaw:0,walk:0,walkDist:0,baseActivity:'idle',restAge:0,activity:what,activityAge,prop:'plate',nativeHands:{body:'b',kindHash,resources},heldArmKnown:true,heldEntries:holds([slot]),...extra}],40+activityAge);views.render(1);
            const arms=views.bones().one.arms as {side:string;palm:number[]}[];
            return new THREE.Vector3(...arms.find(a=>a.side===(slot===1?'left':'right'))!.palm);
          };
          try {
            const hold=palm('idle',1), why=`${activity}${partner?' at another body':''}, ${slot===1?'left':'right'}`;
            for(const age of [.6,1.5,2.6]){
              const at=palm(activity,age,partner?{partner}:{}),view=[...(views as unknown as {views:Map<string,{prop?:{obj:THREE.Object3D;kind:string}}>}).views.values()][0];
              assert(shown&&(shown as THREE.Object3D).parent,`${why}: the thing is gone`);
              assert(!view.prop?.obj.visible,`${why}: a stand-in (${view.prop?.kind}) is drawn`);
              if(!OFF_ITS_FEET.has(activity))assert(at.distanceTo(hold)<.3,`${why}: the hand is ${at.distanceTo(hold).toFixed(2)} m off its hold at ${age} s`);
            }
          } finally {views.clear();}
        }
      });
    }
  } finally {setHumanGround(null);}
});

test('#10451: the hand comes to its hold and leaves it without a jump: at the ends of a move, and as a thing is taken or put down in the middle of one', async t => {
  setHumanGround(()=>0);
  try {
    for(const [name,id] of [['casual','ab'],['woman','soul-7']] as const){
      const source=await template(name);
      for(const activity of ['listen','nod','cheer','clap','wave','stretch','bow'])for(const aimed of [false,true])await t.test(`${name} ${activity}${aimed?' at another body':''}`,()=>{
        const move=Object.entries(DRAWS).find(([,d])=>d.activity===activity)![0];
        /** The longest way either palm goes in one frame of the move (1 s to 4 s), made with `limbs`. */
        const step=(limbs:readonly ('left'|'right')[],held:readonly ReturnType<typeof holds>[])=>{
          const gesture=gestureFrom({name:'souls:'+move,start:1e6,ends:[4e6],limbs:limbs.map(l=>'souls:hand-'+l)});assert(gesture);if(aimed)gesture.target='other';
          const body={entity:id,node:id,soul:'s',name:'P',heading:0,samples:[{at:0,p:[0,0,0] as [number,number,number]}],held:[],heldEntries:held,gestures:[gesture],look:{family:'humanoid',model:name,params:{},nativeBody:'b',nativeKindHash:kindHash,nativeResources:resources}};
          const other={...body,entity:'other',node:'other',samples:[{at:0,p:[1500,0,0]}],heldEntries:[holds([])],gestures:[],look:{...body.look,nativeBody:'c'}};
          const people=new TakePeople(chunkOf([body,other] as unknown as Parameters<typeof chunkOf>[0],0,{rulesVersion:'held-through',datetime:null},140).take as unknown as ConstructorParameters<typeof TakePeople>[0],{heldPicture:picture});
          people.setTemplates([source]);people.setBodyTemplates(new Map([[name,source]]));
          let last:THREE.Vector3[]|null=null,most=0;
          try {
            for(let at=.8;at<6.6;at+=1/60){
              people.show(at,40+at);
              const now=((people as unknown as {humans:HumanViews}).humans.bones()[id].arms as {palm:number[]}[]).map(a=>new THREE.Vector3(...a.palm));
              if(last)now.forEach((p,i)=>{most=Math.max(most,p.distanceTo(last![i]));});last=now;
            }
          } finally {people.dispose();}
          return most;
        };
        const none=holds([]), most=Math.max(.13,step(['left'],[none])+.04);
        for(const [why,limbs,held] of [
          ['made with the free hand',['left'],[none,holds([2],1e5)]], ['made with the hand that holds',['right'],[none,holds([2],1e5)]], ['with both hands full',['left','right'],[none,holds([1,2],1e5)]],
          ['a thing taken in the middle',['left','right'],[none,holds([2],25e5)]], ['a thing put down in the middle',['left','right'],[none,holds([2],1e5),holds([],25e5)]],
        ] as const){const far=step(limbs,held);assert(far<most,`${why}: a hand goes ${far.toFixed(3)} m in one frame; with empty hands it is at most ${(most-.04).toFixed(3)}`);}
      });
    }
  } finally {setHumanGround(null);}
});
