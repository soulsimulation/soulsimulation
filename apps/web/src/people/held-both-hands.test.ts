// A carried pot, table or crate was drawn as a hammer: a thing whose kind names more than one grip, or none, had no picture in
// the hand. It is drawn as itself: one with a grip on either side between both hands, a broad one that names none by its two
// sides, before the body and off the ground. Nothing else is ever drawn in its place.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';
import {holdOf, lentGrips, type HoldPoint} from './held-hold.ts';

const box=(w:number,h:number,d:number)=>({min:[-w/2,0,-d/2] as const,max:[w/2,h,d/2] as const});
const near=(got:readonly number[]|undefined,want:readonly number[],what='')=>assert(got&&got.length===want.length&&got.every((v,i)=>Math.abs(v-want[i])<1e-9),`${what}: ${got}, not ${want}`);

test('where hands hold a thing: its one grip, its two grips, else its middle or its two sides', () => {
  assert.deepEqual(holdOf([[0,.5,.1]],box(.5,.5,.5)),{grip:[0,.5,.1]},'one grip: that, turned as the hand has it');
  const pot=holdOf([[.19,.15,0],[-.19,.15,0]],box(.38,.3,.32));
  near(pot.grip,[0,.15,0],'the middle between them');near(pot.pair![0],[-.19,.15,0],'left');near(pot.pair![1],[.19,.15,0],'right');near([pot.turn!],[-Math.PI/2],'its front to its holder');
  // a long beam: of its grips the pair about its middle that arms span; where none is, the hands are closer together
  const beam=holdOf(([-1.2,-.65,-.25,.25,.65,1.2] as const).map((z):HoldPoint=>[0,.05,z]),box(.05,.1,2.7));
  near(beam.pair![0],[0,.05,-.25]);near(beam.pair![1],[0,.05,.25]);near([beam.turn!],[0],'across its holder');
  const rail=holdOf([[-1.2,.05,0],[0,.05,0],[1.2,.05,0]],box(2.7,.1,.05));
  near(rail.pair![0],[-.35,.05,0]);near(rail.pair![1],[.35,.05,0]);
  // no grip: a small one by its middle, a broad one by its sides near its holder, a very broad one by its near side
  const letter=holdOf([],box(.2,.01,.12));near(letter.grip,[0,.005,0]);assert.equal(letter.pair,undefined);
  const stool=holdOf([],box(.36,.6,.36));near(stool.pair![0],[-.18,.3,.03]);near(stool.pair![1],[.18,.3,.03]);
  const table=holdOf([],box(1.2,.75,.8));near(table.pair![0],[-.35,.375,.4]);near(table.pair![1],[.35,.375,.4]);
  // one grip above another (a post) is not a hand on either side; one far outside what is drawn is another picture's
  near(holdOf([[0,.6,0],[0,1.5,0]],box(1.2,2.4,.08)).pair![0],[-.35,1.05,.04]);
  near(holdOf([[0,1.5,0]],box(3.6,.08,1.2)).grip,[0,.04,.6]);
  near(holdOf([]).grip,[0,0,0],'nothing known of it yet');
});

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'both-hands-test-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE];assert(wire);
  const mesh=await read(wire.mesh), clips=await read(wire.clips);
  mesh.animations=clips.animations;
  return templateFromGltf(name,mesh);
}
const Q=2**30, at:[number,number,number]=[1,0,-1], yaw=.4;
const nativeHands={body:'native-body',kind:'souls:body@1',resources:[['souls:hand-left',2,1],['souls:hand-right',2,2]] as const};
const entry=(id:string,slot:number)=>({id,kind:`fixture:${id}@1`,parent:'native-body',slot,pos:[0,0,0] as const,rot:[Q,0,0,0] as const});
const holds=(...entries:ReturnType<typeof entry>[])=>({nativeHands,heldEntries:{observedAt:1,entries}});
/** Things by their size and grips, m. */
const THINGS:Record<string,{size:[number,number,number];grips:HoldPoint[]}>={
  pot:{size:[.38,.3,.32],grips:[[-.19,.15,0],[.19,.15,0]]},
  table:{size:[1.2,.75,.8],grips:[]},
  beam:{size:[.05,.1,2.7],grips:[[0,.05,-1.2],[0,.05,-.25],[0,.05,.25],[0,.05,1.2]]},
  cup:{size:[.08,.1,.08],grips:[[0,.05,0]]},
};

test('a thing with two grips, or a broad one with none, is held before the body in both hands, as itself', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        const views=new HumanViews();views.setTemplates([source]);
        const drawn=new Map<string,THREE.Object3D>();
        views.setHeldPictureFactory(e=>{
          const thing=THINGS[e.id];if(!thing)return null;
          const {min,max}=box(...thing.size),object=new THREE.Group();drawn.set(e.id,object);
          return {object,...holdOf(thing.grips,{min,max}),bounds:{min,max},dispose(){object.removeFromParent();}};
        });
        const pose=(id:string,frames:number,extra:(n:number)=>Partial<SampledHuman>)=>Array.from({length:frames},(_,n)=>{
          views.setFrame([{id,p:at,yaw,walk:0,walkDist:0,baseActivity:'idle',restAge:10,activity:'idle',...extra(n)}],40+n*.05);views.render(1);
          const palms=Object.fromEntries((views.bones()[id].arms as {side:string;palm:number[]}[]).map(a=>[a.side,new THREE.Vector3(...a.palm)]));
          const held=drawn.get(Object.keys(THINGS).find(k=>drawn.has(k)&&k!=='cup')??'');held?.updateMatrixWorld(true);
          return {left:palms.left,right:palms.right,held:held?.matrixWorld.clone()};
        });
        const ahead=new THREE.Vector3(Math.cos(yaw),0,Math.sin(yaw)),side=new THREE.Vector3(-Math.sin(yaw),0,Math.cos(yaw)),feet=new THREE.Vector3(...at);
        try {
          for(const [thing,slot] of [['pot',2],['pot',1],['table',2],['beam',1]] as const){
            drawn.clear();
            const last=pose(`${thing}-${slot}`,40,()=>holds(entry(thing,slot))).at(-1)!,{pair}=holdOf(THINGS[thing].grips,box(...THINGS[thing].size)),what=`${thing}, slot ${slot}`;
            const ends=pair!.map(p=>new THREE.Vector3(...p).applyMatrix4(last.held!));
            t.diagnostic(JSON.stringify({name,what,off:[last.left.distanceTo(ends[0]),last.right.distanceTo(ends[1])].map(v=>+v.toFixed(3)),ends:ends.map(e=>e.toArray().map(v=>+v.toFixed(2)))}));
            assert(last.left.distanceTo(ends[0])<.03,`${what}: the left palm is ${last.left.distanceTo(ends[0]).toFixed(3)} m from its side`);
            assert(last.right.distanceTo(ends[1])<.03,`${what}: the right palm is ${last.right.distanceTo(ends[1]).toFixed(3)} m from its side`);
            const middle=ends[0].clone().add(ends[1]).multiplyScalar(.5).sub(feet);
            assert(Math.abs(middle.dot(side))<.08,`${what}: ${middle.dot(side).toFixed(3)} m beside the middle of the body`);
            assert(middle.dot(ahead)>.15,`${what}: ${middle.dot(ahead).toFixed(3)} m ahead`);
            const low=new THREE.Vector3().applyMatrix4(last.held!).y;assert(low>0,`${what}: its foot is at ${low.toFixed(3)} m`);
          }
          // the other hand has a thing of its own, or the world gives it another place: it keeps that
          drawn.clear();const two=pose('two',40,()=>holds(entry('pot',2),entry('cup',1))).at(-1)!;
          const other=new THREE.Vector3(-.19,.15,0).applyMatrix4(two.held!);
          assert(two.left.distanceTo(other)>.05,'a hand with a cup in it does not go to the pot');
          // it comes to its side as the pot is taken in, and goes from it as the pot is laid down (0.4 s into the reach, 1.2 s in all)
          const handAt:[number,number,number]=[1+.5*Math.cos(yaw),.9,-1+.5*Math.sin(yaw)],reach=(age:number)=>({activity:'reach',activityAge:age,handAt,gestureHand:'right' as const});
          drawn.clear();const taken=pose('take',50,n=>({...holds(...n>=8?[entry('pot',2)]:[]),...n>=8?{takenAt:{right:{at:handAt,age:(n-8)*.05}}}:{},heldArmKnown:true,...n<24?reach(n*.05):{}}));
          drawn.clear();const laid=pose('put',54,n=>({...holds(...n<38?[entry('pot',2)]:[]),heldArmKnown:true,...n>=30?reach((n-30)*.05):{}}));
          for(const [what,run] of Object.entries({taken,laid})){
            const step=run.slice(1).map((p,n)=>p.left.distanceTo(run[n].left)),most=Math.max(...step);
            t.diagnostic(JSON.stringify({name,what,most:+most.toFixed(3),at:step.indexOf(most)}));
            assert(most<.2,`${what}: the other hand jumps ${most.toFixed(3)} m at frame ${step.indexOf(most)}`);
          }
        } finally {views.clear();}
      });
    }
  } finally {setHumanGround(null);}
});

test('a thing the page cannot draw yet is in the hand as nothing, not as another thing; a body with unknown hands keeps its stand-in', async () => {
  const source=await template(Object.keys(CHARACTER_WIRE)[0]);
  const meshes=(prop:string,known:boolean)=>{
    const views=new HumanViews();views.setTemplates([source]);views.setHeldPictureFactory(()=>null);
    try {
      const {nativeHands:hands,heldEntries}=holds(entry('chair',2));
      for(let n=0;n<8;n++){views.setFrame([{id:'b',p:at,yaw,walk:0,walkDist:0,baseActivity:'idle',restAge:10,activity:'idle',prop,heldEntries,...known?{nativeHands:hands}:{}}],40+n*.05);views.render(1);}
      const {prop:drawn}=(views as unknown as {views:Map<string,{prop?:{obj:THREE.Object3D}}>}).views.get('b')!;
      let count=0;if(drawn?.obj.visible)drawn.obj.traverse(o=>{if((o as THREE.Mesh).isMesh)count++;});
      return count;
    } finally {views.clear();}
  };
  assert.equal(meshes('cup',true),0,'its hands are known: the thing itself, or nothing');
  assert(meshes('cup',false)>0,'its hands are not known (its catalogue entry has not come): the stand-in, as before');
  assert.equal(meshes('thing',false),0,'one with no stand-in is not drawn as a hammer');
});

test('a borrowed grip holds for the borrower too, but for one at the rim of a broad kind (#11542)', () => {
  const lent = (w: number, h: number, d: number, grip: [number, number, number]) => lentGrips([grip], { min: [-w / 2, 0, -d / 2], max: [w / 2, h, d / 2] });
  for (const [what, w, h, d, grip] of [['a cup', 0.09, 0.09, 0.084, [0.062, 0.048, 0]], ['a kettle with its spout and handle', 0.56, 0.26, 0.2, [-0.135, 0.15, 0]],
    ['a lamp by its pole', 0.44, 1.7, 0.44, [0, 0.9, 0]]] as const) assert.deepEqual(lent(w, h, d, [...grip]), [grip], what);
  assert.deepEqual(lent(0.44, 0.915, 0.418, [0, 0.765, -0.2]), [], 'not a chair by its back');
  assert.deepEqual(lentGrips([[0, 0.765, -0.2]]), [[0, 0.765, -0.2]], 'nothing known of its size: as it is');
});

test('one alone has a broad thing with a grip at each end, for two, as if it named neither (#12181)', () => {
  const box = (w: number, h: number, d: number) => ({ min: [-w / 2, 0, -d / 2] as const, max: [w / 2, h, d / 2] as const });
  const ends = (x: number): HoldPoint[] => [[-x, 0.44, 0], [x, 0.44, 0]], bench = box(1.37, 0.45, 0.31), sofa = box(2.1, 0.895, 0.88);
  assert.deepEqual(holdOf(ends(0.665), bench), holdOf([], bench), 'a bench: by its near side, not from its middle');
  assert.deepEqual(holdOf([[0, 0.7, -0.33], ...ends(1.035)], sofa), { grip: [0, 0.7, -0.33] }, 'a sofa: by its back');
  for (const k of [0.5, 0.85]) { // drawn smaller, its ends may lie within one's arms: still held as at its own size
    const at = (p: HoldPoint): HoldPoint => [p[0] * k, p[1] * k, p[2] * k], sized = (b: typeof bench) => ({ min: at(b.min), max: at(b.max) });
    for (const [what, x, own] of [['bench', 0.665, bench], ['table', 0.575, box(1.17, 0.735, 0.77)]] as const)
      assert.deepEqual(holdOf(ends(x).map(at), sized(own), k), holdOf([], sized(own), k), `a ${what} at ${k} of its size`);
    assert.deepEqual(holdOf([[0, 0.7, -0.33], ...ends(1.035)].map((p) => at(p as HoldPoint)), sized(sofa), k), { grip: at([0, 0.7, -0.33]) }, `a sofa at ${k} of its size`);
  }
  const thin = holdOf([[-0.86, 0.044, 0], [0.86, 0.044, 0]], box(1.829, 0.089, 0.038)); // a plank: from above, its hands nearer together
  assert.deepEqual(thin.pair?.map((p) => p.map((v) => +v.toFixed(3) + 0)), [[-0.35, 0.044, 0], [0.35, 0.044, 0]]);
  const handles = holdOf([[-0.3, 0.5, 0], [0.3, 0.5, 0]], box(0.7, 0.6, 0.4)); // within one's arms: held by both
  assert.deepEqual(handles.pair, [[-0.3, 0.5, 0], [0.3, 0.5, 0]]);
});
