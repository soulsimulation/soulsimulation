// #9523: openArms takes short cuts (points left out, places and parent turns worked out once). This is its rule written
// plainly, with none of them, over 20 looks: every key of every resting and moving clip must come out the same, bit for bit.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {HumanoidKit} from '../src/humanoid/compose.ts';
import {ARM_CLEAR,openArms,REST_CLIPS} from '../src/humanoid/arms.ts';
import {appearanceFromSeed} from '../src/humanoid/look-seeded.ts';
import {createRig,type Template} from '../../../mars/viewer/app/engine-view/people.ts';
const kit=new HumanoidKit(new GLTFLoader(),'/modular/humanoid/',async url=>{const b=readFileSync(new URL('../../../mars/viewer/public'+url,import.meta.url));return b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength) as ArrayBuffer;});
const HAND=/^(?:Wrist|Thumb\d|Index\d|Middle\d|Ring\d|Pinky\d)([LR])$/,SIDE=/^(Hips|Body|Abdomen|UpperLeg[LR]|LowerLeg[LR])$/,V=()=>new THREE.Vector3();

/** At ten moments of a clip, each hand is measured against the body beside it, and the arm turned out by what clears it, up to three times. */
function plain(t:Template){
  const r=createRig(t);let m!:THREE.SkinnedMesh;r.model.traverse(o=>{if((o as THREE.SkinnedMesh).isSkinnedMesh)m=o as THREE.SkinnedMesh;});
  const bones=m.skeleton.bones,{position:P,skinIndex:J,skinWeight:W}=m.geometry.attributes,bone=(n:string)=>bones.find(b=>b.name===n)!;
  r.model.updateMatrixWorld(true);const height=(n:string)=>m.worldToLocal(bone(n).getWorldPosition(V())).y,knee=height('LowerLegL'),waist=height('Hips')+.2;
  const hands={L:[] as number[],R:[] as number[]},body:number[]=[],seen=new Set<string>();
  for(let i=0;i<J.count;i++){
    const key=[P.getX(i),P.getY(i),P.getZ(i)].map(v=>v.toFixed(3)).join();if(seen.has(key))continue;seen.add(key);
    let b=0,most=-1;for(let k=0;k<4;k++)if(W.getComponent(i,k)>most){most=W.getComponent(i,k);b=J.getComponent(i,k);}
    const name=bones[b]?.name??'',h=HAND.exec(name);
    if(h)hands[h[1] as 'L'|'R'].push(i);else if(SIDE.test(name)&&Math.abs(P.getX(i))>.04&&!(P.getY(i)<knee-.05)&&!(P.getY(i)>waist))body.push(i);
  }
  const pose=(c:THREE.AnimationClip,time:number)=>{r.mixer.stopAllAction();const a=r.mixer.clipAction(c);a.reset().setEffectiveWeight(1).play();a.time=time;r.mixer.update(0);r.model.updateMatrixWorld(true);};
  const at=(i:number)=>m.getVertexPosition(i,V()),axis=new THREE.Vector3(0,0,1).applyQuaternion(m.getWorldQuaternion(new THREE.Quaternion())).normalize();
  for(const name of REST_CLIPS){
    const n=t.gltf.animations.findIndex(c=>c.name===name);if(n<0)continue;
    for(let turn=0;turn<3;turn++){
      const clip=t.gltf.animations[n],need={L:0,R:0},drop={L:0,R:0};
      for(let s=0;s<10;s++){pose(clip,clip.duration*s/10);const pts=body.map(at);
        for(const side of ['L','R'] as const){const sign=side==='L'?1:-1,shoulder=m.worldToLocal(bone('UpperArm'+side).getWorldPosition(V()));
          const hv=hands[side].map(at),low=Math.min(...hv.map(v=>v.y))-.04,high=Math.max(...hv.map(v=>v.y))+.04,beside=pts.filter(p=>p.x*sign>0&&p.y>low&&p.y<high);
          for(const v of hv){let edge=-Infinity;for(const p of beside)if(Math.abs(p.y-v.y)<.035&&Math.abs(p.z-v.z)<.07)edge=Math.max(edge,p.x*sign);
            const d=edge+ARM_CLEAR-v.x*sign;if(d>need[side]){need[side]=d;drop[side]=Math.max(.2,shoulder.y-v.y);}}}}
      if(need.L<=1e-4&&need.R<=1e-4)break;
      const tracks=clip.tracks.map(k=>/^UpperArm[LR]\.quaternion$/.test(k.name)?k.clone():k);
      for(const side of ['L','R'] as const){
        const k=tracks.find(k=>k.name===`UpperArm${side}.quaternion`);if(!k||need[side]<=1e-4)continue;
        const turned=new THREE.Quaternion().setFromAxisAngle(axis,Math.atan2(need[side],drop[side])*(side==='L'?1:-1));
        k.times.forEach((time,f)=>{pose(clip,time);const parent=bone('UpperArm'+side).parent!.getWorldQuaternion(new THREE.Quaternion());
          parent.clone().invert().multiply(turned).multiply(parent).multiply(new THREE.Quaternion().fromArray(k.values,f*4)).normalize().toArray(k.values as unknown as number[],f*4);});
      }
      t.gltf.animations[n]=new THREE.AnimationClip(clip.name,clip.duration,tracks);
    }
  }
}

const wide={shoulders:1.06,chest:1.2,hips:1.2,weight:1.6,build:1.1},slim={shoulders:.95,chest:.93,hips:.94,weight:.86,build:.94};
const looks:[string,Record<string,unknown>][]=[
  ['a wide masc body',{frame:'masc',...wide}],['a wide fem body',{frame:'fem',...wide}],['a slim masc body',{frame:'masc',...slim}],['a slim fem body',{frame:'fem',...slim}],
  ['a maxi skirt',{frame:'fem',legs:'shorts',skirt:'maxi'}],['a wide body in a midi skirt',{frame:'fem',legs:'shorts',skirt:'midi',...wide}],['a tunic',{frame:'masc',hem:'tunic',hips:1.2}],
  ['wide trousers',{frame:'masc',legFit:'wide'}],['gloves and a satchel',{frame:'fem',gloves:'gloves',bag:'satchel'}],['an open overshirt',{frame:'masc',overshirt:'open',...wide}],
  ...Array.from({length:10},(_,i)=>[`seeded look ${i}`,appearanceFromSeed(i*7919+3) as unknown as Record<string,unknown>] as [string,Record<string,unknown>])];
const bytes=(t:Template)=>new Map(t.gltf.animations.flatMap(c=>c.tracks.map(k=>[`${c.name} ${k.name}`,Buffer.from(k.values.buffer,k.values.byteOffset,k.values.byteLength)] as const)));

test('openArms gives what its rule written plainly gives, for 20 looks, bit for bit',async()=>{
  let opened=0;
  for(const [name,look] of looks){
    const made=await kit.template(look),before=(await kit.rig(look.frame as string)).clips;
    // the look as it was before its arms were opened: those clips with the kit's own upper arms
    const closed=():Template=>({...made,gltf:{...made.gltf,animations:made.gltf.animations.map(c=>(REST_CLIPS as readonly string[]).includes(c.name)?new THREE.AnimationClip(c.name,c.duration,c.tracks.map(k=>/^UpperArm[LR]\.quaternion$/.test(k.name)?before.find(b=>b.name===c.name)!.tracks.find(b=>b.name===k.name)!.clone():k)):c)}});
    const slow=closed(),fast=closed(),from=bytes(fast);plain(slow);openArms(fast);
    const a=bytes(slow),b=bytes(fast),page=bytes(made);assert.equal(a.size,b.size);
    for(const [k,v] of a){if(!v.equals(b.get(k)!))assert.fail(`${name}: ${k} differs from the plain rule`);if(!v.equals(page.get(k)!))assert.fail(`${name}: ${k} is not what the page's look has`);if(!v.equals(from.get(k)!))opened++;}
  }
  assert.ok(opened>40,`${opened} arm tracks opened`);
});
