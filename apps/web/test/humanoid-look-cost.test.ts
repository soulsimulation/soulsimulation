// Preparing a look measures its arms and calves with less work (#9523); the numbers must be the same ones, to the last bit.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {HumanoidKit} from '../src/humanoid/compose.ts';
import {posedPoints,skinMatrices} from '../src/humanoid/arms.ts';
import {calfMissing} from '../src/humanoid/calves.ts';
import {createRig} from '../../../mars/viewer/app/engine-view/people.ts';
const kit=new HumanoidKit(new GLTFLoader(),'/modular/humanoid/',async url=>{const b=readFileSync(new URL('../../../mars/viewer/public'+url,import.meta.url));return b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength) as ArrayBuffer;});

test('posedPoints gives the places SkinnedMesh.getVertexPosition gives, bit for bit',async()=>{
  for(const look of [{frame:'masc',weight:1.6,hips:1.2},{frame:'fem',top:'tank',legs:'shorts',skirt:'midi'}]){
    const r=createRig(await kit.template(look));let mesh!:THREE.SkinnedMesh;r.model.traverse(o=>{if((o as THREE.SkinnedMesh).isSkinnedMesh)mesh=o as THREE.SkinnedMesh;});
    const all=Array.from({length:mesh.geometry.attributes.position.count},(_,i)=>i),at=posedPoints(mesh,all),v=new THREE.Vector3();let moved=0;
    for(const time of [0,.37]){
      r.mixer.stopAllAction();const a=r.mixer.clipAction(THREE.AnimationClip.findByName(r.template.gltf.animations,'Walk')!);a.reset().play();a.time=time;r.mixer.update(0);r.model.updateMatrixWorld(true);
      const p=at(skinMatrices(mesh));
      for(const i of all){mesh.getVertexPosition(i,v);if(!Object.is(p[i*3],v.x)||!Object.is(p[i*3+1],v.y)||!Object.is(p[i*3+2],v.z))assert.fail(`vertex ${i} at ${time} s`);if(v.distanceTo(new THREE.Vector3().fromBufferAttribute(mesh.geometry.attributes.position,i))>.01)moved++;}
    }
    assert.ok(moved>100,'the pose moved the body');
  }
});

/** The plain rule: at every height a face corner stands, and every centimetre, each of 16 directions meets a face within 14 cm. */
function missing(bottom:THREE.BufferGeometry,shoes:THREE.BufferGeometry,rig:{names:string[];joints:THREE.Vector3[]}){
  const tri:THREE.Vector3[][]=[];for(const g of [bottom,shoes])for(let k=0;k<g.index!.count;k+=3)tri.push([0,1,2].map(j=>new THREE.Vector3().fromBufferAttribute(g.attributes.position,g.index!.getX(k+j))));
  const hit=new THREE.Vector3(),ray=new THREE.Ray();
  for(const side of ['L','R']){const a=rig.joints[rig.names.indexOf('Foot'+side)],b=rig.joints[rig.names.indexOf('LowerLeg'+side)],lo=a.y+(b.y-a.y)*.1,hi=a.y+(b.y-a.y)*1.06,ys=new Set([lo,hi]);
    for(let y=lo;y<hi;y+=.01)ys.add(y);for(const t of tri)for(const p of t)if(p.y>lo&&p.y<hi)ys.add(p.y);const s=[...ys].sort((x,y)=>x-y);
    for(let i=1;i<s.length;i++){const y=(s[i-1]+s[i])/2,o=a.clone().lerp(b,(y-a.y)/(b.y-a.y));
      for(let n=0;n<16;n++){ray.set(o,new THREE.Vector3(Math.cos(n*Math.PI/8),0,Math.sin(n*Math.PI/8)));
        if(!tri.some(([p,q,r])=>{if(!ray.intersectTriangle(p,q,r,false,hit))return false;const d=hit.distanceTo(o);return d>.001&&d<.14;}))return true;}}}
  return false;
}
test('calfMissing answers as the plain rule does, for outfits with and without the gap',async()=>{
  const answers=new Set<boolean>();
  for(const frame of ['masc','fem'])for(const [b,s] of [['jeans','sneakers'],['beach','flats'],['ripped','boots'],['suit','flats'],['casual-hoodie','sneakers']]){
    const bottom=await kit.part('bottom',b,frame),shoes=await kit.part('shoes',s,frame),rig=await kit.rig(frame),got=calfMissing(bottom,shoes,rig);
    assert.equal(got,missing(bottom,shoes,rig),`${frame} ${b} ${s}`);answers.add(got);
  }
  assert.equal(answers.size,2,'both answers are met');
});
