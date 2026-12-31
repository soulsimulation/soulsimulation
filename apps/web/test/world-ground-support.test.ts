import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import {authoredBoundarySweepFraction} from '../../../mars/viewer/lib/authored-boundaries.ts';
import {Builder,Materials} from '../../../mars/viewer/app/engine-view/content/assets/eden-regions/kit.ts';
import {publishedGroundSampler} from '../src/WorldPublishedGround.ts';
import {WindPatches} from '../src/atmosphere/wind.ts';
import {decorationGround} from '../../../mars/viewer/app/engine-view/content/assets/eden-imports/assets.ts';

test('published native bed wins over clearance ground; upper floors and absent terrain do not grant ground',()=>{
 const info:any={scene:{surfaces:[{level:0,y:0,obb:{c:[1,1],half:[10,10],yaw:0}},{level:1,y:8,obb:{c:[1,1],half:[10,10],yaw:0}}]},shore:{metadata:{terrain:{originXZ:[0,0],spacingMetres:1,columns:2,rows:2,heightMetres:[[-2,-1],[-1,1]]}}}};
 const sample=publishedGroundSampler(info);assert.equal(sample(.5,.25),-1);assert.equal(sample(-2,-2),0);assert.equal(sample(50,50),null);
 assert.equal(decorationGround(()=>null,50,50),null);assert.equal(decorationGround(()=>null,50,50,-2.15),-2.15,'explicit water support remains authored');
});
test('the first Eden\'s three published soils answer 0 on each, nothing beyond them, and an upper floor never counts',()=>{
 const soil=(id:string,c:[number,number],half:[number,number],level=0,y=0)=>({id,level,y,obb:{c,half,yaw:0}});
 const info:any={scene:{surfaces:[soil('commons-ground',[0,0],[30,30]),soil('eden-east-ground',[67.5,27.5],[37.5,57.5]),soil('eden-north-ground',[5,-47.5],[25,17.5]),soil('roof',[0,0],[2,2],1,10)]}},before=JSON.stringify(info),sample=publishedGroundSampler(info);
 for(const [x,z]of[[0,0],[-29.9,29.9],[60,50],[-19,-52]])assert.equal(sample(x,z),0);
 for(const [x,z]of[[-31,0],[106,0],[-21,-52]])assert.equal(sample(x,z),null);
 assert.equal(sample(NaN,0),null);assert.equal(publishedGroundSampler(undefined)(0,0),null);assert.equal(JSON.stringify(info),before);
});
test('wind excludes unanchored world-space batches, and grass and crowns keep their own gust in one program',()=>{
 const root=new THREE.Group(),grass=new THREE.InstancedMesh(new THREE.BufferGeometry().setAttribute('position',new THREE.Float32BufferAttribute([-.1,0,0,.1,0,0,0,.2,0],3)),new THREE.MeshStandardMaterial(),1);grass.name='vegetation:blade:grass';grass.setMatrixAt(0,new THREE.Matrix4().makeTranslation(0,50,0));root.add(grass);
 const crown=new THREE.InstancedMesh(new THREE.IcosahedronGeometry(1,0),new THREE.MeshStandardMaterial(),1);crown.name='vegetation:ball:leaf';root.add(crown);
 const b=new Builder('legacy');b.box('bark',20,50,30,1,5,1,'#777');const mats=new Materials(),geos:THREE.BufferGeometry[]=[];b.emit(root,mats,'world-space grove',geos);
 const patches=new WindPatches();patches.scan(root,0);assert.equal(patches.count,2,'merged rootless grove is refused; only anchored instances sway');const gustOf=(o:THREE.InstancedMesh)=>{const s:any={vertexShader:'#include <begin_vertex>',fragmentShader:'#include <color_fragment>',uniforms:{}};(o.material as THREE.Material).onBeforeCompile(s,{} as any);return{value:s.uniforms.uEdenGust.value,text:s.vertexShader+s.fragmentShader};},g=gustOf(grass),c=gustOf(crown);assert.notEqual(g.value,c.value);assert.equal(g.text,c.text,'one key is right only while the text is one');assert.equal((grass.material as THREE.Material).customProgramCacheKey(),(crown.material as THREE.Material).customProgramCacheKey());
 const shader:any={vertexShader:'#include <begin_vertex>',fragmentShader:'#include <color_fragment>',uniforms:{}};(grass.material as THREE.Material).onBeforeCompile(shader,{} as any);assert.ok(shader.vertexShader.includes('min(edenHL,1.0)'));assert.ok(!shader.vertexShader.includes('edenHL+edenHO*.1'),'root flutter does not inherit absolute terrain altitude');assert.equal(shader.uniforms.uEdenWindP.value.y,0,'grass base has no origin-height bending term');patches.dispose();grass.geometry.dispose();crown.geometry.dispose();(grass.material as THREE.Material).dispose();(crown.material as THREE.Material).dispose();geos.forEach(g=>g.dispose());mats.dispose();
});
test('actual Builder prism records survive merged sectors; doorway and elevated bands use the same eye/body sweep',()=>{
 const b=new Builder(),sink=new Builder(),group=new THREE.Group(),mats=new Materials(),geos:THREE.BufferGeometry[]=[];b.push(10,4,20,.5);
 b.boundary('wall',-1,0,0,1,2.3,.18,'house','left');b.boundary('wall',1,0,0,1,2.3,.18,'house','right');b.boundary('guard',0,0,2,3,1.05,.08,'house','front');b.pop();b.drain(()=>sink);sink.emit(group,mats,'sector',geos);
 const boxes=group.userData.edenAuthoredBoundaries;assert.equal(boxes.length,3);const at=(x:number,y:number,z:number)=>new THREE.Vector3(x,y,z).applyMatrix4(new THREE.Matrix4().makeTranslation(10,4,20).multiply(new THREE.Matrix4().makeRotationY(.5))).toArray();
 assert.equal(authoredBoundarySweepFraction(boxes,at(0,.9,-1),at(0,.9,1),.2,.9,.9),1,'the actual doorway stays open');assert.ok(authoredBoundarySweepFraction(boxes,at(-1,.9,-1),at(-1,.9,1),.2,.9,.9)<1,'a body cannot cross the same wall');assert.ok(authoredBoundarySweepFraction(boxes,at(0,1.6,1.6),at(0,1.6,2.5),.08,1.65,.1)<1,'eye/feet cannot rise over a waist-high guard');assert.equal(authoredBoundarySweepFraction(boxes,[10,.9,19],[10,.9,22],.2,.9,.9),1,'upper bands are not extruded to ground');geos.forEach(g=>g.dispose());mats.dispose();
});
