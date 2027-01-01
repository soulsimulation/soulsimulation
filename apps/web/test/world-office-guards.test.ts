import assert from 'node:assert/strict';
import {test} from 'node:test';
import * as THREE from 'three';
import {officeStairGuardBoxes,officeGuardSweepFraction} from '../../../packages/engine-contract/src/office-stair-guards.ts';
import {applyWorldRealism,buildingPaletteOf,disposeBuildingIdentity} from '../src/ground/WorldEdenRealism.ts';

const guards=officeStairGuardBoxes();
test('adding guards before the original office leaves its assigned palette and actual finish unchanged',()=>{
 const finish=(withGuards:boolean)=>{
  // Three houses, then the public quarter with its rail before its office: a rail that counted as a building would take a finish first.
  disposeBuildingIdentity();const root=new THREE.Group(),geometry=new THREE.BoxGeometry(6,3,6),wall=new THREE.MeshStandardMaterial({color:'#d8cbb1'}),quarter=new THREE.Group();quarter.name='Eden public quarter';
  const place=(parent:THREE.Object3D,name:string,x:number)=>{const g=new THREE.Group(),mesh=new THREE.Mesh(geometry,wall);g.name=name;mesh.name='plaster';g.position.set(x,1.5,15);g.add(mesh);parent.add(g);return g;};
  for(const i of [1,2,3])place(root,'eden-house-'+i,i*12);root.add(quarter);
  if(withGuards)place(quarter,'eden-office-1:stair-guards',88.6).userData.skipBuildingIdentity=true;
  const office=place(quarter,'eden-office-1',92);
  try{
   applyWorldRealism(root,{buildings:true});
   const mesh=office.children[0] as THREE.Mesh;
   const material=mesh.material as THREE.MeshStandardMaterial;
   const shader={vertexShader:THREE.ShaderLib.standard.vertexShader,fragmentShader:THREE.ShaderLib.standard.fragmentShader,uniforms:{}} as THREE.WebGLProgramParametersWithUniforms;
   material.onBeforeCompile(shader,{} as THREE.WebGLRenderer);
   return {palette:buildingPaletteOf('eden-office-1'),style:shader.uniforms.edenStyle.value.toArray(),paint:shader.uniforms.edenPaint.value.toArray(),trim:shader.uniforms.edenTrim.value.toArray(),guardPalette:buildingPaletteOf('eden-office-1:stair-guards')};
  }finally{disposeBuildingIdentity();geometry.dispose();wall.dispose();}
 };
 const original=finish(false),guarded=finish(true);assert.notEqual(original.palette,null);
 assert.deepEqual(guarded,original,'guards must not consume a neighbouring building finish before the office');
 assert.equal(guarded.guardPalette,null,'a rail assembly is not a second building');
});
test('south stair mouth, ground-floor underpass and deliberate flight above the rail remain clear',()=>{
 for(const[from,to]of[
  [[88.6,4.75,17],[88.6,4.75,16.28]],
  [[86.7,1.75,15],[89.7,1.75,15]],
  [[88.6,1.75,17],[88.6,1.75,15.8]],
  [[86.7,9,15],[88,9,15]]]){
  assert.equal(officeGuardSweepFraction(guards,from,to,.08,1.65,.1),1);
 }
});
test('each actual switchback flight and northern landing clears guard bands for a full standing body',()=>{
 const path=[...Array.from({length:8},(_,i)=>[87.6,.1+(i+1)*.2,16.34-(i+.5)*.28]),
  [87.6,1.7,13.8],[88.6,1.7,13.8],...Array.from({length:7},(_,i)=>[88.6,1.7+(i+1)*.2,14.1+(i+.5)*.28]),[88.6,3.1,16.28],[88.6,3.1,16.8]];
 for(const offset of[0,3])for(let i=1;i<path.length;i++){
  const from=path[i-1].map((v,j)=>j===1?v+offset:v),to=path[i].map((v,j)=>j===1?v+offset:v);
  assert.equal(officeGuardSweepFraction(guards,from,to,.28,0,1.75),1,`flight${offset/3} segment${i}`);
 }
});
