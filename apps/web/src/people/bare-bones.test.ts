// #8116: a drawn body's bones stay out of three's walks for a picture, and nothing that is drawn does.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {createRig,hideBareBones,templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';

const rigDir=process.env.HUMAN_RIG_DIR??fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/',import.meta.url));
const loader=new GLTFLoader();
loader.register(()=>({name:'bare-bones-test-material',loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
const read=async(file:string)=>{const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
const wire=CHARACTER_WIRE.woman,gltf=await read(wire.mesh);gltf.animations=(await read(wire.clips)).animations;
const woman=templateFromGltf('woman',gltf);

test('the bones are left out of the walks for a picture, the meshes are not, and the skin still follows them',()=>{
  const rig=createRig(woman),all:THREE.Object3D[]=[],walked:THREE.Object3D[]=[];
  rig.holder.traverse(o=>all.push(o));rig.holder.traverseVisible(o=>walked.push(o));
  const meshes=(l:THREE.Object3D[])=>l.filter(o=>(o as THREE.Mesh).isMesh).length;
  assert.equal(meshes(walked),meshes(all));assert(meshes(all)>0);
  assert.equal(walked.filter(o=>(o as THREE.Bone).isBone).length,0);assert(walked.length<all.length/2,`${walked.length} of ${all.length}`);
  // a point of the skin that hangs on the head moves with it
  const skins=all.filter(o=>(o as THREE.SkinnedMesh).isSkinnedMesh) as THREE.SkinnedMesh[],head=rig.model.getObjectByName('Head') as THREE.Bone;let skin=skins[0],k=-1;
  for(const s of skins){const of=s.skeleton.bones.indexOf(head),at=s.geometry.getAttribute('skinIndex'),much=s.geometry.getAttribute('skinWeight');
    for(let i=0;i<at.count&&k<0;i++)for(let j=0;j<4;j++)if(at.getComponent(i,j)===of&&much.getComponent(i,j)>.9){k=i;skin=s;}}
  assert(k>=0,'no point of this skin hangs on the head');
  const point=()=>{rig.holder.updateMatrixWorld(true);skin.skeleton.update();return skin.localToWorld(skin.getVertexPosition(k,new THREE.Vector3()));};
  const before=point();head.position.y+=.5*head.position.y+.1;assert(point().distanceTo(before)>.01,'the skin stays behind its bone');
});

test('a bone that carries a mesh stays in the walks, and so does the mesh',()=>{
  const root=new THREE.Group(),hips=new THREE.Bone(),arm=new THREE.Bone(),leg=new THREE.Bone(),foot=new THREE.Bone(),cup=new THREE.Mesh();
  root.add(hips);hips.add(arm,leg);arm.add(cup);leg.add(foot);hideBareBones(root);
  const walked:THREE.Object3D[]=[];root.traverseVisible(o=>walked.push(o));
  assert.deepEqual(walked,[root,hips,arm,cup]);
});
