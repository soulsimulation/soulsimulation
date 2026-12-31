// #11091: whoever is carried by something that goes is drawn in their place on every draw, also on those that don't pose them.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf,type Template} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews,setHumanGround,type SampledHuman} from './humans.ts';

const rigDir=process.env.HUMAN_RIG_DIR??fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/',import.meta.url));
async function template(name:'woman'):Promise<Template> {
  const loader=new GLTFLoader();
  loader.register(()=>({name:'carried-test-material',loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read=async(file:string)=>{const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name],mesh=await read(wire.mesh);mesh.animations=(await read(wire.clips)).animations;
  return templateFromGltf(name,mesh);
}
const woman=await template('woman');
const ground=(run:()=>void)=>()=>{setHumanGround(()=>0);try{run();}finally{setHumanGround(null);}};
/** An eye `far` metres away that sees everything. */
const eye=(far:number)=>({eye:new THREE.Vector3(0,2,far),frustum:new THREE.Frustum(...Array.from({length:6},()=>new THREE.Plane(new THREE.Vector3(1,0,0),1e6))),nearM:40,farM:90,sun:null});
const HZ=20;
/** On a round way of 30 m radius at 9 m/s, `off` metres out from its middle line, as a car's two seats are. */
const onWay=(k:number,off=0):Pick<SampledHuman,'p'|'yaw'>=>{const a=k*9/HZ/30,r=30+off;return {p:[Math.cos(a)*r,.4,Math.sin(a)*r],yaw:a+Math.PI/2};};
const body=(id:string,more:Partial<SampledHuman>):SampledHuman=>({id,p:[0,0,0],yaw:0,walk:0,walkDist:0,bodyModel:'woman',activity:'idle',baseActivity:'idle',...more});
const crowd=(far:number)=>{const views=new HumanViews();views.setBodyTemplates(new Map([['woman',woman]]));views.viewer=eye(far);return views;};
/** Every bone as one who goes along with the body's place sees them. */
const seenFrom=(views:HumanViews,id:string,{p,yaw}:Pick<SampledHuman,'p'|'yaw'>)=>{
  const h=views.bodyObject(id)!,back=new THREE.Matrix4().makeRotationY(-yaw).setPosition(p[0],p[1],p[2]).invert(),out:THREE.Vector3[]=[];
  h.updateMatrixWorld(true);h.traverse(o=>{if((o as THREE.Bone).isBone)out.push(new THREE.Vector3().setFromMatrixPosition(o.matrixWorld).applyMatrix4(back));});
  assert(out.length>=20,'bones: '+out.length);return out;
};

for(const far of [90,150])test(`seen from afar (${far} m), whoever rides stays in the seat on every draw`,ground(()=>{
  const views=crowd(far),near=crowd(1);let left=0,most=0;
  for(let k=0;k<200;k++){
    const riders=[body('sits',{...onWay(k,.4),activity:'sit',baseActivity:'sit',seatHeight:.45}),body('stands',onWay(k,-.4))];
    near.viewer!.eye.set(...riders[0].p);
    for(const v of [views,near]){v.setFrame(riders,1000+k/HZ);v.render(1);}
    for(const r of riders){
      if(!views.posedOnLastDraw(r.id))left++;
      assert(near.posedOnLastDraw(r.id));
      const a=seenFrom(views,r.id,r),b=seenFrom(near,r.id,r);most=Math.max(most,...a.map((p,i)=>p.distanceTo(b[i])));
    }
  }
  console.log(`#11091 ${far} m: ${left} of 400 not posed, at most ${most.toFixed(3)} m off`);
  assert(left>=190,`${left} of 400 not posed`);
  assert(most<.05,`${most.toFixed(3)} m from where a body posed on every draw has them (they breathe between two poses)`);
}));

test('nobody is posed more often for it, whoever walks or stands still is drawn as before',ground(()=>{
  const views=crowd(150),posed:Record<string,number>={};let waited=0,last:Record<string,THREE.Vector3>={};
  for(let k=0;k<200;k++){
    const all=[body('rides',{...onWay(k),activity:'sit',baseActivity:'sit',seatHeight:.45}),body('stays',{p:[3,0,0]}),body('walks',{p:[k*1.4/HZ,0,5],walk:1,walkDist:k*1.4/HZ,activity:'walk'})];
    views.setFrame(all,1000+k/HZ);views.render(1);
    for(const {id} of all){
      const at=views.bodyObject(id)!.position;
      if(views.posedOnLastDraw(id))posed[id]=(posed[id]??0)+1;
      else if(id!=='rides'){assert(at.equals(last[id]),id+' waits for its next pose');waited++;}
      last[id]=at.clone();
    }
  }
  assert(waited>250);
  for(const id of ['rides','stays','walks'])assert(posed[id]>=50&&posed[id]<=52,`${id}: ${posed[id]} of 200, one in four`);
}));
