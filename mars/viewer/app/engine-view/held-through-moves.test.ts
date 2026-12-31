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
import {TakePeople, strumReady} from './take-replay.ts';
import {DRAWS} from '../../../../apps/web/src/v2-engine/draws.generated.ts';
import {gestureFrom} from '../../../../apps/web/src/v2-engine/take-gestures.ts';
import {chunkOf} from '../../../../apps/web/src/v2-engine/takes.ts';

await strumReady();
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

type Side='left'|'right';
type Move={move:string;start:number;end:number;hand?:Side|'both';aimed?:boolean};
const side=(hand:Side)=>hand==='left'?0:1;
/** Both palms (left, right) at each frame from `from` to `to`, s, by the take path: the world's record of the moves and of what is held. */
function film(source:Awaited<ReturnType<typeof template>>,name:string,id:string,moves:readonly Move[],held:readonly ReturnType<typeof holds>[],[from,to,fps]:readonly [number,number,number],clock=40){
  const gestures=moves.map(m=>{const g=gestureFrom({name:'souls:'+m.move,start:m.start*1e6,ends:[m.end*1e6],...(m.hand?{limbs:(m.hand==='both'?['left','right']:[m.hand]).map(l=>'souls:hand-'+l)}:{})});assert(g,m.move);if(m.aimed)g.target='other';return g;});
  const body={entity:id,node:id,soul:'s',name:'P',heading:0,samples:[{at:0,p:[0,0,0] as [number,number,number]}],held:[],heldEntries:held,gestures,look:{family:'humanoid',model:name,params:{},nativeBody:'b',nativeKindHash:kindHash,nativeResources:resources}};
  const other={...body,entity:'other',node:'other',samples:[{at:0,p:[1500,0,0]}],heldEntries:[holds([])],gestures:[],look:{...body.look,nativeBody:'c'}};
  const people=new TakePeople(chunkOf([body,other] as unknown as Parameters<typeof chunkOf>[0],0,{rulesVersion:'held-through',datetime:null},140).take as unknown as ConstructorParameters<typeof TakePeople>[0],{heldPicture:picture});
  people.setTemplates([source]);people.setBodyTemplates(new Map([[name,source]]));
  const out:THREE.Vector3[][]=[];
  try {
    for(let at=from;at<to;at+=1/fps){people.show(at,clock+at);const arms=(people as unknown as {humans:HumanViews}).humans.bones()[id].arms as {side:Side;palm:number[]}[];out.push((['left','right'] as const).map(w=>new THREE.Vector3(...arms.find(a=>a.side===w)!.palm)));}
  } finally {people.dispose();}
  return out;
}
/** The longest way either palm goes in one frame, m. */
const furthest=(f:readonly THREE.Vector3[][])=>f.reduce((most,now,i)=>i?Math.max(most,...now.map((p,k)=>p.distanceTo(f[i-1][k]))):0,0);

test('#10451: the hand comes to its hold and leaves it without a jump: at the ends of a move, and as a thing is taken or put down in the middle of one', async t => {
  setHumanGround(()=>0);
  try {
    for(const [name,id] of [['casual','ab'],['woman','soul-7']] as const){
      const source=await template(name);
      for(const activity of ['listen','nod','cheer','clap','wave','stretch','bow'])for(const aimed of [false,true])await t.test(`${name} ${activity}${aimed?' at another body':''}`,()=>{
        const move=Object.entries(DRAWS).find(([,d])=>d.activity===activity)![0];
        const step=(limbs:readonly Side[],held:readonly ReturnType<typeof holds>[])=>furthest(film(source,name,id,[{move,start:1,end:4,hand:limbs.length>1?'both':limbs[0],aimed}],held,[.8,6.6,60]));
        const none=holds([]), most=Math.max(.13,step(['left'],[none])+.04);
        for(const [why,limbs,held] of [
          ['made with the free hand',['left'],[none,holds([2],1e5)]], ['made with the hand that holds',['right'],[none,holds([2],1e5)]], ['with both hands full',['left','right'],[none,holds([1,2],1e5)]],
          ['a thing taken in the middle',['left','right'],[none,holds([2],25e5)]], ['a thing put down in the middle',['left','right'],[none,holds([2],1e5),holds([],25e5)]],
        ] as const){const far=step(limbs,held);assert(far<most,`${why}: a hand goes ${far.toFixed(3)} m in one frame; with empty hands it is at most ${(most-.04).toFixed(3)}`);}
      });
    }
  } finally {setHumanGround(null);}
});

test('#10451: the hand that holds goes back to its hold without a jump as another move begins over its own, and as its own ends under that', async t => {
  setHumanGround(()=>0);
  try {
    for(const [name,id] of [['casual','ab'],['woman','soul-7']] as const){
      const source=await template(name);
      for(const own of ['raise_glass','wave','touch'])for(const over of ['listen','nod','shrug','wave'])for(const hand of ['left','right'] as const)if(own!==over)await t.test(`${name} ${own} with the ${hand} hand, ${over} over it`,()=>{
        const moves:Move[]=[{move:own,start:1,end:3,hand},{move:over,start:2.5,end:4.5,...(over==='wave'?{hand:hand==='left'?'right':'left'}:{})}];
        const far=furthest(film(source,name,id,moves,[holds([]),holds([hand==='left'?1:2],1e5)],[.8,7,60])),empty=furthest(film(source,name,id,moves,[holds([])],[.8,7,60]));
        assert(far<Math.max(.13,empty+.04),`a hand goes ${far.toFixed(3)} m in one frame; with empty hands ${empty.toFixed(3)}`);
      });
    }
  } finally {setHumanGround(null);}
});

/** Listening goes over into its other animation, made with neither. */
const NO_FREE_HAND=new Set(['listen']);
test('#10451: the free hand makes the move while the other one holds, as it does with both empty', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        /** How far each hand gets from where it hangs at the same moments without the move, m; the clock at a time when the idle body is quiet. */
        const reach=(move:string,hand:Side,held:readonly ReturnType<typeof holds>[])=>{
          const [f,still]=[[{move,start:1,end:4,hand}],[]].map(moves=>film(source,name,'ab',moves,held,[1.2,4,10],10));
          return [0,1].map(k=>Math.max(...f.map((p,i)=>p[k].distanceTo(still[i][k]))));
        };
        for(const [move,d] of Object.entries(DRAWS))if(d.activity&&!NO_FREE_HAND.has(d.activity))for(const free of ['left','right'] as const){
          const k=side(free),empty=reach(move,free,[holds([])]),far=reach(move,free,[holds([]),holds([free==='left'?2:1],1e5)])[k];
          assert(far>empty[k]*.8-.03,`${move}: the free ${free} hand goes ${far.toFixed(2)} m, and ${empty[k].toFixed(2)} with both empty`);
          assert(empty[1-k]<.4||far>.13,`${move}: only the other hand makes it (${empty[1-k].toFixed(2)} m), the free ${free} one goes ${far.toFixed(2)}`);
        }
      });
    }
  } finally {setHumanGround(null);}
});

test('a solo uses one real neck grip and moves the other hand only while the held state plays', async () => {
  const rig = await template('casual');
  for (const slot of [1, 2] as const) {
    const state = (music: string, observedAt: number) => ({ observedAt, entries: [
      { ...holds([slot]).entries[0], kind: 'fixture:instrument@1', state: { music } },
    ] });
    const body = { entity: 'one', node: 'b', soul: 's', name: 'P', heading: 0, samples: [{ at: 0, p: [0, 0, 0] }],
      held: [{ at: 0, prop: 'guitar' }], gestures: [], heldEntries: [state('silent', 0), state('calm', 1e6), state('silent', 3e6)],
      look: { family: 'humanoid', model: 'casual', params: {}, nativeBody: 'b', nativeKindHash: kindHash, nativeResources: resources } };
    const { take } = chunkOf([body] as unknown as Parameters<typeof chunkOf>[0], 0, { rulesVersion: 'solo', datetime: null }, 100);
    const visible = new Set<THREE.Group>(), grip = [0, .8, 0] as const;
    const people = new TakePeople(take as unknown as ConstructorParameters<typeof TakePeople>[0], { heldPicture: (_, mode) => {
      const object = new THREE.Group();
      if (mode !== 'probe') visible.add(object);
      return { object, grip, bounds: { min: [-.19, -.1, -.045], max: [.19, 1.07, .052] }, dispose: () => { visible.delete(object); } };
    } });
    people.setTemplates([rig]);
    people.setBodyTemplates(new Map([['casual', rig]]));
    const sample = (at: number) => {
      people.show(at, 10 + at);
      const arms = (people as unknown as { humans: HumanViews }).humans.bones().one.arms as { side: string; palm: number[] }[];
      const palm = (side: string) => new THREE.Vector3(...arms.find(a => a.side === side)!.palm);
      assert.equal(visible.size, 1);
      const [object] = visible;
      assert(object.localToWorld(new THREE.Vector3(...grip)).distanceTo(palm(slot === 1 ? 'left' : 'right')) < .001);
      return palm(slot === 1 ? 'right' : 'left').y;
    };
    const span = (start: number) => {
      const y = Array.from({ length: 32 }, (_, i) => sample(start + i / 30));
      return Math.max(...y) - Math.min(...y);
    };
    try {
      assert(span(1.5) > .09, 'the free hand crosses the strings');
      assert(span(3.6) < .04, 'the stroke ends when the instrument falls silent');
      assert(Math.abs(sample(.1) - sample(.8)) < .04, 'seeking back before the solo restores the carry');
      assert(span(1.5) > .09, 'the stroke returns on a seek');
    } finally { people.dispose(); }
  }
});
