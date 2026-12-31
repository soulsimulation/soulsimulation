// #6028: a one-hand gesture is drawn on the arm the world's record names, as a point is. A wave or a touch recorded on
// one hand raises that arm and leaves the other down; one whose take names no hand is drawn as it always was.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';
import {WAVE_CLIP_HAND} from './activity-poses.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'gesture-hand-test-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE];assert(wire);
  const mesh=await read(wire.mesh), clips=await read(wire.clips);
  mesh.animations=clips.animations;
  return {template:templateFromGltf(name,mesh),waveClip:!!THREE.AnimationClip.findByName(mesh.animations,'Wave')};
}

type Arm = {side:'left'|'right';palm:number[];shoulder:number[]};
test('a wave and a touch recorded on one hand are drawn on that arm; with no hand named, as before',async t=>{
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const {template:source,waveClip}=await template(name);
      // #10451: a handshake and a high five too: the world names the left hand while the right one holds something.
      for(const activity of ['handshake','high-five'])await t.test(`${name} ${activity} on the recorded arm`,()=>{
        const views=new HumanViews();views.setTemplates([source]);
        const draw=(extra:Partial<SampledHuman>)=>{
          for(let step=0;step<=10;step++){views.setFrame([{id:'x',p:[1,0,-1],yaw:.4,walk:0,walkDist:0,activity,baseActivity:'idle',activityAge:step*.05,...extra}],40+step*.05);views.render(1);}
          return Object.fromEntries((views.bones().x.arms as Arm[]).map(a=>[a.side,[...a.palm]]));
        };
        try {const none=draw({}),left=draw({gestureHand:'left'});assert.deepEqual(draw({gestureHand:'right'}),none);assert(left.left[1]>left.right[1]+.08&&none.right[1]>none.left[1]+.08,`${activity}: the named arm is the one raised`);} finally {views.clear();}
      });
      for(const activity of ['wave','touch'])for(const seated of [false,true])await t.test(`${name} ${activity}${seated?' seated':''}`,()=>{
        const views=new HumanViews();views.setTemplates([source]);
        const id=`hand-${name}-${activity}-${seated}`;
        // The palm's height above its shoulder, each arm: a wave at full weight (it eases in over 2 s), a touch at its reach.
        const draw=(extra:Partial<SampledHuman>,doing:string=activity)=>{
          for(let step=0;step<=(activity==='wave'?60:10);step++){
            views.setFrame([{id,p:[1,0,-1],yaw:.4,walk:0,walkDist:0,activity:doing,baseActivity:seated?'sit':'idle',activityAge:step*.05,
              ...(seated?{seatHeight:.45}:{}),...extra}],40+step*.05);views.render(1);
          }
          const arms=views.bones()[id].arms as Arm[];
          return Object.fromEntries(arms.map(a=>[a.side,{lift:a.palm[1]-a.shoulder[1],palm:[...a.palm]}])) as Record<'left'|'right',{lift:number;palm:number[]}>;
        };
        try {
          const drawn={left:draw({gestureHand:'left'}),right:draw({gestureHand:'right'}),none:draw({})};
          const rests=draw({},seated?'sit':'idle');
          t.diagnostic(JSON.stringify(Object.fromEntries(Object.entries(drawn).map(([k,v])=>[k,[v.left.lift.toFixed(3),v.right.lift.toFixed(3)]]))));
          for(const hand of ['left','right'] as const){
            const other=hand==='left'?'right':'left';
            // (#11395: a touch is about as high as a lap: seated, the palm of the arm that touches has left the place where it rests without the gesture; the other goes only with the lean, 3 cm)
            if(activity==='touch'&&seated){const gone=(side:'left'|'right')=>Math.hypot(...drawn[hand][side].palm.map((v,k)=>v-rests[side].palm[k]));assert(gone(hand)>.08&&gone(other)<.05,`${hand}: the ${hand} palm is ${gone(hand)} m from where it rests, the other ${gone(other)} m`);}
            else assert(drawn[hand][hand].lift>drawn[hand][other].lift+.08,`${hand}: the ${hand} arm is the one raised (${drawn[hand][hand].lift} vs ${drawn[hand][other].lift})`);
          }
          // The same gesture either side: the raised palm about as high on the left as on the right (a standing left wave
          // is the rig's own Wave clip, a little lower than the pose).
          assert(Math.abs(drawn.left.left.lift-drawn.right.right.lift)<.12,'one gesture on either arm');
          // No hand named: the rig's Wave clip where it plays (standing), else the right-handed pose, as before.
          const before=activity==='wave'&&waveClip&&!seated?WAVE_CLIP_HAND:'right';
          for(const side of ['left','right'] as const)
            assert.deepEqual(drawn.none[side].palm,drawn[before][side].palm,`no hand named draws as the ${before} hand (${side} palm)`);
        } finally {views.clear();}
      });
    }
  } finally {setHumanGround(null);}
});

// #10373: eating is drawn on the hand the record names: at the bowl the world says it touches, then at the mouth; the other rests.
test('eating recorded on one hand is drawn on that hand, on the other as its mirror; with no hand named, as before',async()=>{
  setHumanGround(()=>0);
  try {
    for(const name of Object.keys(CHARACTER_WIRE)){
      const {template:source}=await template(name),bowl:[number,number,number]=[.45,.8,0];
      const run=(extra:Partial<SampledHuman>)=>{
        const views=new HumanViews();views.setTemplates([source]);const out:Record<'left'|'right',number[]>[]=[];
        for(let step=0;step<=160;step++){const s=step*.05;
          views.setFrame([{id:'x',p:[0,0,0],yaw:0,walk:0,walkDist:0,activity:'eat',baseActivity:'sit',seatHeight:.46,activityAge:s+2,handAt:bowl,...extra}],40+s);views.render(1);
          out.push(Object.fromEntries((views.bones().x.arms as Arm[]).map(a=>[a.side,[...a.palm]])) as Record<'left'|'right',number[]>);}
        views.clear();return out;
      };
      const left=run({loopHand:'left'}),right=run({loopHand:'right'}),none=run({});assert.deepEqual(right,none,`${name}: no hand named is the right one, as before`);
      const high=(way:Record<'left'|'right',number[]>[],side:'left'|'right')=>Math.max(...way.map(p=>p[side][1])),near=(way:Record<'left'|'right',number[]>[],side:'left'|'right')=>Math.min(...way.map(p=>Math.hypot(p[side][0]-bowl[0],p[side][2]-bowl[2])));
      for(const [way,hand,other] of [[left,'left','right'],[right,'right','left']] as const){
        assert(high(way,hand)>high(way,other)+.15,`${name}: the ${hand} hand goes to the mouth (${high(way,hand)}, the other ${high(way,other)})`);
        assert(near(way,hand)<.03,`${name}: the ${hand} hand comes to its bowl (${near(way,hand)} m)`);
      }
      assert(Math.abs(high(left,'left')-high(right,'right'))<.03,`${name}: as high on either side`);
    }
  } finally {setHumanGround(null);}
});
