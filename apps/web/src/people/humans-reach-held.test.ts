// #8439: a hand that holds the thing reaches from where it holds it. A put's reach starts at the carry point the holding
// hand is drawn at (CARRY_HAND), and a take's ends there, never at a hanging hand: the arm and the thing it holds do not
// drop to the side and jump back as the reach begins or ends. An empty hand reaches from hanging, as before.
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
  loader.register(() => ({name:'reach-held-test-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE];assert(wire);
  const mesh=await read(wire.mesh), clips=await read(wire.clips);
  mesh.animations=clips.animations;
  return templateFromGltf(name,mesh);
}

const Q=2**30;
const nativeHands={body:'native-body',kind:'souls:body@1',resources:[['souls:hand-left',2,1],['souls:hand-right',2,2]] as const};
/** A cup in the right hand (slot 2), as the world has it from a take's moment to a put's. */
const cup={nativeHands,heldEntries:{observedAt:1,entries:[{id:'cup',kind:'eden:cup@1',parent:'native-body',slot:2,pos:[0,0,0] as const,rot:[Q,0,0,0] as const}]}};
/** The counter's place the world names for the put, in front of the body and below its shoulder. */
const handAt:[number,number,number]=[1.35,.95,-1.45];

test('a holding hand starts its reach where it holds the thing, not hanging; an empty hand from hanging', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        const views=new HumanViews();views.setTemplates([source]);
        // the cup's own picture, a small box gripped at its middle (the page's layer gives the real one)
        views.setHeldPictureFactory(()=>{const object=new THREE.Mesh(new THREE.BoxGeometry(.08,.1,.08),new THREE.MeshBasicMaterial());return {object,grip:[0,0,0],bounds:{min:[-.04,-.05,-.04],max:[.04,.05,.04]},dispose(){object.geometry.dispose();}};});
        // the right palm after a few frames of `extra` at age `age`
        const palm=(id:string,extra:Partial<SampledHuman>)=>{
          for(let step=0;step<=6;step++){views.setFrame([{id,p:[1,0,-1],yaw:.4,walk:0,walkDist:0,baseActivity:'idle',restAge:10,activity:'idle',...extra}],40+step*.05);views.render(1);}
          return new THREE.Vector3(...(views.bones()[id].arms as {side:string;palm:number[]}[]).find(a=>a.side==='right')!.palm);
        };
        try {
          const holding=palm('held',{...cup});
          // a reach just begun (its envelope at 0): the holding hand is where it holds the cup; an empty one hangs
          const start=palm('held-reach',{...cup,activity:'reach',activityAge:0,handAt,gestureHand:'right'});
          const hanging=palm('empty',{}), emptyStart=palm('empty-reach',{activity:'reach',activityAge:0,handAt,gestureHand:'right'});
          t.diagnostic(JSON.stringify({name,holding:holding.toArray().map(x=>+x.toFixed(3)),start:start.toArray().map(x=>+x.toFixed(3)),hanging:hanging.toArray().map(x=>+x.toFixed(3))}));
          assert(holding.distanceTo(hanging)>.12,`the carry point is not the hanging hand (${holding.distanceTo(hanging).toFixed(3)} m)`);
          assert(start.distanceTo(holding)<.06,`the reach starts where the hand holds the cup: ${start.distanceTo(holding).toFixed(3)} m away`);
          assert(emptyStart.distanceTo(hanging)<emptyStart.distanceTo(holding)/2,`an empty hand still reaches from hanging: ${emptyStart.distanceTo(hanging).toFixed(3)} m from it, ${emptyStart.distanceTo(holding).toFixed(3)} m from the carry point`);
          // at full reach, holding or not, the palm is drawn at the same place: where the world says
          const out=palm('held-out',{...cup,activity:'reach',activityAge:.5,handAt,gestureHand:'right'}), emptyOut=palm('empty-out',{activity:'reach',activityAge:.5,handAt,gestureHand:'right'});
          assert(out.distanceTo(emptyOut)<.01,`at full reach the holding hand is where an empty one is: ${out.distanceTo(emptyOut).toFixed(3)} m apart`);
        } finally {views.clear();}
      });
    }
  } finally {setHumanGround(null);}
});

test('a put starts and a take ends without the holding arm dropping to the side: frame by frame, as the page draws them', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        const views=new HumanViews();views.setTemplates([source]);
        views.setHeldPictureFactory(()=>{const object=new THREE.Mesh(new THREE.BoxGeometry(.08,.1,.08),new THREE.MeshBasicMaterial());return {object,grip:[0,0,0],bounds:{min:[-.04,-.05,-.04],max:[.04,.05,.04]},dispose(){object.geometry.dispose();}};});
        // the right palm, each 20 Hz frame of a run of samples, as the page draws them one after another
        const run=(id:string,frames:Partial<SampledHuman>[])=>frames.map((extra,n)=>{
          views.setFrame([{id,p:[1,0,-1],yaw:.4,walk:0,walkDist:0,baseActivity:'idle',restAge:10,activity:'idle',heldArmKnown:true,...cup,...extra}],40+n*.05);views.render(1);
          return new THREE.Vector3(...(views.bones()[id].arms as {side:string;palm:number[]}[]).find(a=>a.side==='right')!.palm);
        });
        const reach=(age:number)=>({activity:'reach',activityAge:age,handAt,gestureHand:'right' as const});
        const largest=(palms:THREE.Vector3[])=>Math.max(...palms.slice(1).map((p,i)=>p.distanceTo(palms[i])));
        // a put: held at the carry point, then the reach out (the world's place of the thing it puts)
        const put=run('put',[...Array.from({length:10},()=>({})),...Array.from({length:8},(_,n)=>reach(n*.05))]);
        // a take's end: the reach back in, the thing in the hand, then held
        const take=run('take',[...Array.from({length:8},(_,n)=>reach(.85+n*.05)),...Array.from({length:12},()=>({}))]);
        // the hand goes between the carry point and the counter's place, both higher than a hanging hand: it never drops
        const floor=Math.min(put[0].y,handAt[1])-.05;
        t.diagnostic(JSON.stringify({name,floor:floor.toFixed(3),put:{lowest:Math.min(...put.map(p=>p.y)).toFixed(3),step:largest(put).toFixed(3)},take:{lowest:Math.min(...take.map(p=>p.y)).toFixed(3),step:largest(take).toFixed(3)}}));
        for(const [what,palms] of Object.entries({put,take}))palms.forEach((p,n)=>assert(p.y>=floor,`${what}, frame ${n}: the holding palm drops to ${p.y.toFixed(3)} m (it holds at ${put[0].y.toFixed(3)})`));
      } );
    }
  } finally {setHumanGround(null);}
});

test('#10373: a bite or a sip takes the thing to the mouth in the hand its record names, by its phases; the other hand does not', async t => {
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        const views=new HumanViews();views.setTemplates([source]);
        views.setHeldPictureFactory(()=>{const object=new THREE.Mesh(new THREE.BoxGeometry(.08,.1,.08),new THREE.MeshBasicMaterial());return {object,grip:[0,0,0],bounds:{min:[-.04,-.05,-.04],max:[.04,.05,.04]},dispose(){object.geometry.dispose();}};});
        // (each body sways about 1 cm of its own) both palms over 4 s, a thing in `hand`; the move begins at 1 s (0.8 s up, 1.2 s at the mouth, 0.6 s down)
        const run=(id:string,hand:'left'|'right',extra:Partial<SampledHuman>,move:object|null)=>{
          const slot=hand==='left'?1:2, held={nativeHands,heldEntries:{observedAt:1,entries:[{...cup.heldEntries.entries[0],slot}]}};
          views.setFrame([],0);views.render(1); // (the same figure each time, from new: how it sways goes by its name)
          return Array.from({length:80},(_,n)=>{const s=40+n*.05;
            views.setFrame([{id,p:[1,0,-1],yaw:.4,walk:0,walkDist:0,baseActivity:'idle',restAge:10,activity:'idle',heldArmKnown:true,...held,...extra,
              ...(move?{consumeMove:{name:'souls:consume@1',body:'native-body',target:'cup',start:41e6,ends:[41.8e6,43e6,43.6e6],limbs:[`souls:hand-${hand}`,'souls:voice'],...move}}:{})}],s);views.render(1);
            const b=views.bones()[id],arms=b.arms as {side:'left'|'right';palm:number[]}[],of=(side:string)=>new THREE.Vector3(...arms.find(a=>a.side===side)!.palm);
            return {s:s-40,hand:of(hand),other:of(hand==='left'?'right':'left')};});
        };
        const at=(frames:ReturnType<typeof run>,s:number)=>frames.find(f=>f.s>s-1e-6)!;
        try {
          for(const hand of ['left','right'] as const)for(const [pose,extra] of [['standing',{}],['seated',{activity:'sit',baseActivity:'sit',seatHeight:.46}],['on the ground',{activity:'sit-ground',baseActivity:'sit-ground'}]] as const){
            const say=`${name}, ${pose}, ${hand}`, rest=run(`${pose}-${hand}`,hand,extra,null), bite=run(`${pose}-${hand}`,hand,extra,{}), cut=run(`${pose}-${hand}`,hand,extra,{ended:{at:41.4e6,how:'cancelled'}});
            for(const s of [0,.9,3.8])assert(at(bite,s).hand.distanceTo(at(rest,s).hand)<.02,`${say}: before and after the move it holds the thing as it did (${s} s)`);
            for(const s of [1.9,2.4,2.95])assert(at(bite,s).hand.y-at(rest,s).hand.y>.15,`${say}: at the mouth at ${s} s: ${at(bite,s).hand.y.toFixed(2)} m, held at ${at(rest,s).hand.y.toFixed(2)} m`);
            assert(Math.max(...bite.map((f,i)=>f.other.distanceTo(rest[i].other)))<.02,`${say}: the other hand does nothing of it`);
            const step=Math.max(...bite.slice(1).map((f,i)=>f.hand.distanceTo(bite[i].hand)));
            assert(step<.1,`${say}: it goes there and back without a jump (${step.toFixed(3)} m in a frame)`);
            const high=Math.max(...cut.map((f,i)=>f.hand.y-rest[i].hand.y)),full=at(bite,2.4).hand.y-at(rest,2.4).hand.y;
            assert(high<full*.8&&at(cut,2.2).hand.distanceTo(at(rest,2.2).hand)<.02,`${say}: a move that is ended on the way up goes down from there (${high.toFixed(2)} of ${full.toFixed(2)} m; then ${at(cut,2.2).hand.distanceTo(at(rest,2.2).hand)} m off)`);
          }
          const none=run('none','left',{},{limbs:['souls:voice']}),rest=run('none-rest','left',{},null);
          assert(none.every((f,i)=>f.hand.distanceTo(rest[i].hand)<.02),`${name}: a record that names no hand moves none`);
        } finally {views.clear();}
      });
    }
  } finally {setHumanGround(null);}
});

test('#11345: a sip takes a cup held by its handle to the face, not into it, with the hand beside the cup', async t => {
  setHumanGround(()=>0);
  const R=.042,H=.09;
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        for(const hand of ['left','right'] as const)for(const [pose,extra] of [['standing',{}],['seated',{activity:'sit',baseActivity:'sit',seatHeight:.46}]] as const){
          const views=new HumanViews();views.setTemplates([source]);const object=new THREE.Object3D(),yaw=.4,seen:{s:number;ahead:number;off:number;at:THREE.Vector3}[]=[];
          views.setHeldPictureFactory(()=>({object,grip:[.062,.048,0],bounds:{min:[-R,0,-R],max:[.072,H,R]},dispose(){}}));
          try {
            for(let n=0;n<80;n++){const s=40+n*.05;
              views.setFrame([{id:'sip',p:[1,0,-1],yaw,walk:0,walkDist:0,baseActivity:'idle',restAge:10,activity:'idle',heldArmKnown:true,nativeHands,heldEntries:{observedAt:1,entries:[{...cup.heldEntries.entries[0],slot:hand==='left'?1:2}]},...extra,
                consumeMove:{name:'souls:consume@1',body:'native-body',target:'cup',start:41e6,ends:[41.8e6,43e6,43.6e6],limbs:[`souls:hand-${hand}`,'souls:voice']}}],s);views.render(1);object.updateMatrixWorld(true);
              const head=(views as unknown as {views:Map<string,{spine:{head:THREE.Object3D}}>}).views.get('sip')!.spine.head.getWorldPosition(new THREE.Vector3()),rim=object.localToWorld(new THREE.Vector3(0,H,0));
              const palm=object.worldToLocal(new THREE.Vector3(...(views.bones().sip.arms as {side:string;palm:number[]}[]).find(a=>a.side===hand)!.palm));
              seen.push({s:s-40,at:rim,off:Math.hypot(palm.x,palm.z),ahead:rim.clone().sub(head).dot(new THREE.Vector3(Math.cos(yaw),0,Math.sin(yaw)))});
            }
            const say=`${name}, ${pose}, ${hand}`,near=Math.min(...seen.map(x=>x.ahead)),off=Math.min(...seen.map(x=>x.off)),step=Math.max(...seen.slice(1).map((x,i)=>x.at.distanceTo(seen[i].at)));
            t.diagnostic(`${say}: the middle of the rim ${(near*100).toFixed(1)} cm ahead of the head at the nearest, the palm ${(off*100).toFixed(1)} cm from the middle of the cup, ${(step*100).toFixed(1)} cm at most in a picture`);
            assert(near>.1,`${say}: the middle of the rim is ${(near*100).toFixed(1)} cm ahead of the head`);
            assert(off>.1,`${say}: the palm is ${(off*100).toFixed(1)} cm from the middle of the cup`);
            assert(step<.1,`${say}: there and back without a jump (${step.toFixed(3)} m in a picture)`);
          } finally {views.clear();}
        }
      });
    }
  } finally {setHumanGround(null);}
});

test('a bite or a sip has the point its record names at the lips: a mug its rim, a loaf its bite; a thing without that point is held as before', async t => {
  setHumanGround(()=>0);
  type P=[number,number,number];
  const things:Record<string,{grip:P;bounds:{min:P;max:P};contacts:Record<string,P>}>={
    mug:{grip:[.062,.048,0],bounds:{min:[-.042,0,-.042],max:[.072,.09,.042]},contacts:{rim:[-.04,.09,0]}},
    tall:{grip:[.05,.09,0],bounds:{min:[-.035,0,-.035],max:[.055,.16,.035]},contacts:{rim:[-.033,.16,0]}},
    loaf:{grip:[0,.07,0],bounds:{min:[-.17,0,-.1],max:[.17,.14,.1]},contacts:{bite:[.17,.07,0]}}};
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const source=await template(name);
      await t.test(name,()=>{
        const yaw=.4,ahead=new THREE.Vector3(Math.cos(yaw),0,Math.sin(yaw)),right=new THREE.Vector3(-Math.sin(yaw),0,Math.cos(yaw));
        // each picture: where the thing is, and its named point and near side as the lips see them ([ahead, up, right] m)
        const run=(thing:(typeof things)[string],contacts:Record<string,P>|undefined,contact:string|undefined,hand:'left'|'right',extra:object)=>{
          const views=new HumanViews();views.setTemplates([source]);const object=new THREE.Object3D(),{grip,bounds}=thing,point=Object.values(thing.contacts)[0];
          views.setHeldPictureFactory(()=>({object,grip,bounds,...(contacts?{contacts}:{}),dispose(){}}));
          try {
            return Array.from({length:80},(_,n)=>{const s=40+n*.05;
              views.setFrame([{id:'eats',p:[1,0,-1],yaw,walk:0,walkDist:0,baseActivity:'idle',restAge:10,activity:'idle',heldArmKnown:true,nativeHands,heldEntries:{observedAt:1,entries:[{...cup.heldEntries.entries[0],slot:hand==='left'?1:2}]},...extra,
                consumeMove:{name:'souls:consume@1',body:'native-body',target:'cup',start:41e6,ends:[41.8e6,43e6,43.6e6],limbs:[`souls:hand-${hand}`,'souls:voice'],...(contact?{contact}:{})}}],s);views.render(1);object.updateMatrixWorld(true);
              const lips=(views as unknown as {views:Map<string,{spine:{head:THREE.Object3D}}>}).views.get('eats')!.spine.head.getWorldPosition(new THREE.Vector3()).addScaledVector(ahead,.1);lips.y+=.02;
              const seen=(...p:P)=>{const d=object.localToWorld(new THREE.Vector3(...p)).sub(lips);return [d.dot(ahead),d.y,d.dot(right)];};
              const near=Math.min(...[bounds.min[0],bounds.max[0]].flatMap(x=>[bounds.min[2],bounds.max[2]].map(z=>seen(x,point[1],z)[0])));
              return {s:s-40,at:object.getWorldPosition(new THREE.Vector3()),up:seen(...point)[1],near,across:seen(0,point[1],0)[2]};});
          } finally {views.clear();}
        };
        for(const [what,thing] of Object.entries(things))for(const hand of ['left','right'] as const)for(const [pose,extra] of [['standing',{}],['seated',{activity:'sit',baseActivity:'sit',seatHeight:.46}],['on the ground',{activity:'sit-ground',baseActivity:'sit-ground'}]] as const){
          const say=`${name}, ${what}, ${pose}, ${hand}`,point=Object.keys(thing.contacts)[0],own=run(thing,thing.contacts,point,hand,extra),before=run(thing,undefined,point,hand,extra);
          for(const f of own.filter(f=>f.s>1.85&&f.s<2.95))for(const [axis,off] of Object.entries({up:f.up,near:f.near,across:f.across}))assert(Math.abs(off)<.008,`${say}: at ${f.s.toFixed(2)} s its ${point} is ${(off*1000).toFixed(0)} mm off the lips (${axis})`);
          const step=Math.max(...own.slice(1).map((f,i)=>f.at.distanceTo(own[i].at)));assert(step<.12,`${say}: there and back without a jump (${step.toFixed(3)} m in a picture)`);
          own.forEach((f,i)=>{if(f.s<.95||f.s>3.65)assert(f.at.distanceTo(before[i].at)<1e-9,`${say}: before and after the move it is held as it was (${f.s.toFixed(2)} s)`);});
          // a record that names no point, or one its kind has not: the palm's own place at the mouth, as before
          for(const [contacts,contact] of [[thing.contacts,undefined],[{other:[0,0,0] as P},point]] as const)run(thing,contacts,contact,hand,extra).forEach((f,i)=>assert(f.at.distanceTo(before[i].at)<1e-9,`${say}: no such point, nothing changes (${f.s.toFixed(2)} s)`));
        }
      });
    }
  } finally {setHumanGround(null);}
});
