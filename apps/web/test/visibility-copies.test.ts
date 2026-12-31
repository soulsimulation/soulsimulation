// Rays at a large geometry drawn in copies, and `under`, the walk that the roof probe and the lamps' floors use: the same hits as
// three's own search, without going through every triangle.
import test from 'node:test';import assert from 'node:assert/strict';import * as THREE from 'three';
import {WorldVisibilityInstances} from '../src/drawing/WorldVisibilityInstances.ts';

const rng=(seed:number)=>(a:number,b:number)=>{seed=(Math.imul(seed,1103515245)+12345)>>>0;return a+(b-a)*seed/2**32;};
const dome=(r:number)=>new THREE.SphereGeometry(r,64,24,0,2*Math.PI,0,Math.PI/2);
/** Three copies of a dome, turned, one of them mirrored, in a turned and stretched mesh. */
function copies(material:THREE.Material|THREE.Material[]=new THREE.MeshBasicMaterial({side:THREE.DoubleSide})){
 const mesh=new THREE.InstancedMesh(dome(6),material,3),q=new THREE.Quaternion();
 [[0,0,0],[14,1,3],[-9,-2,11]].forEach(([x,y,z],i)=>mesh.setMatrixAt(i,new THREE.Matrix4().compose(new THREE.Vector3(x,y,z),q.setFromEuler(new THREE.Euler(.1*i,i,.05*i)),new THREE.Vector3(i===1?-1:1,1+.2*i,1))));
 mesh.position.set(2,1,-3);mesh.rotation.y=.4;mesh.scale.set(1.1,1,.9);return mesh;
}
const told=(hits:THREE.Intersection[])=>hits.map(h=>`${h.object.name}|${h.instanceId??''}|${h.point.toArray().join(',')}`).sort();
const counts=(o:THREE.Object3D)=>o.visible&&!o.userData.cameraTransparent;

test('every hit under a point or over it is the one three finds, at 3,000 rays: large meshes, copies, small ones, hidden ones, a ray kept from the children',()=>{
 const root=new THREE.Group(),many=copies(),two=copies([new THREE.MeshBasicMaterial({side:THREE.DoubleSide})]),big=new THREE.Mesh(dome(9),new THREE.MeshBasicMaterial({side:THREE.BackSide}));
 const small=new THREE.InstancedMesh(new THREE.BoxGeometry(2,2,2),new THREE.MeshBasicMaterial(),4);for(let i=0;i<4;i++)small.setMatrixAt(i,new THREE.Matrix4().makeTranslation(i*5-8,2+i,4));
 const hidden=copies(),glass=copies(),shut=new THREE.Group();hidden.visible=false;glass.userData.cameraTransparent=true;glass.position.x+=1;shut.raycast=()=>false as unknown as void;shut.add(copies());
 two.geometry.clearGroups();two.geometry.addGroup(0,900,0);two.position.set(-4,3,-6);many.add(new THREE.Mesh(new THREE.BoxGeometry(3,.2,3),new THREE.MeshBasicMaterial()));big.position.set(5,0,5);
 root.add(many,two,big,small,hidden,glass,shut);let n=0;root.traverse(o=>{o.name=`m${n++}`;});root.updateMatrixWorld(true);
 const next=rng(9),rays=new WorldVisibilityInstances(),caster=new THREE.Raycaster();let some=0;const met=new Set<string>();
 for(let i=0;i<3000;i++){
  caster.set(new THREE.Vector3(next(-14,20),next(-3,9),next(-14,14)),new THREE.Vector3(0,i%2?1:-1,0));caster.near=i%5?0:.4;caster.far=i%3?40:1.5;
  const want=told(caster.intersectObject(root,true).filter(h=>counts(h.object))),got:THREE.Intersection[]=[];
  assert.equal(rays.under([root],caster,counts,h=>{got.push(h);}),false);assert.deepEqual(told(got),want,`ray ${i}`);
  assert.equal(rays.meets([root],caster,counts),want.length>0);if(want.length)some++;for(const h of got)met.add(h.object.name);
 }
 assert.ok(some>400&&some<2600,`${some} rays meet something`);for(const o of[many,two,big,small])assert.ok(met.has(o.name),`${o.name} is met`);
});

test('a ray at copies of a large geometry reads no more of its triangles than its cells hold there, by the walk and by the cameras\' way',()=>{
 const many=copies(),root=new THREE.Group();root.add(many);root.updateMatrixWorld(true);many.computeBoundingSphere();many.geometry.computeBoundingSphere();
 const caster=new THREE.Raycaster(new THREE.Vector3(2.5,1.5,-3),new THREE.Vector3(0,1,0),0,40),rays=new WorldVisibilityInstances(),hits:THREE.Intersection[]=[];
 rays.meets([root],caster,counts);const index=many.geometry.index!,array=index.array;let reads=0;Object.defineProperty(index,'array',{get:()=>{reads++;return array;}});
 const want=told(caster.intersectObject(root,true));assert.ok(want.length>0&&reads>=index.count/2,'every triangle: three\'s own way');
 reads=0;assert.equal(rays.meets([root],caster,counts),true);assert.equal(reads,0,'the walk');
 rays.intersect(many,caster,hits);assert.equal(reads,0,'the cameras\' way');assert.deepEqual(told(hits),want);
});
