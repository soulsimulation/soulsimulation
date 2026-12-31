import {AUTHORED_CAMERA_CONTACT_PRECISION} from '../src/WorldAuthoredBoundaries.ts';
import assert from 'node:assert/strict';
import {test} from 'node:test';
import * as THREE from 'three';
import {Builder,Materials} from '../../../mars/viewer/app/engine-view/content/assets/eden-regions/kit.ts';
import {authoredBoundarySweepFraction} from '../../../mars/viewer/lib/authored-boundaries.ts';
// A front wall of 10 by 9.3 m with a door of 1.2 by 2.3 m to each balcony: every wall and guard is drawn and registered from the same numbers.
type Balcony={x:number;floorY:number;width:number;depth:number;index:string};
const plan:Balcony[]=[{x:-2,floorY:3.12,width:2.6,depth:1.2,index:'1:0'},{x:1.3,floorY:3.12,width:2.6,depth:1.2,index:'1:1'},{x:-2,floorY:6.22,width:2.6,depth:1.2,index:'2:0'}];
const FACADE=5;
function balcony(b:Builder,v:Balcony,buildingId:string){
 b.box('stone',v.x,v.floorY-.12,FACADE+v.depth/2,v.width,.12,v.depth,'#ddd',true);
 const guard=(x:number,z:number,w:number,d:number,id:string)=>{b.box('metal',x,v.floorY,z,w,1.05,d,'#d3d9d5');b.boundary('guard',x,v.floorY,z,w,1.05,d,buildingId,'balcony:'+v.index+':'+id);};
 guard(v.x,FACADE+v.depth-.04,v.width,.08,'front');for(const side of[-1,1])guard(v.x+side*(v.width/2-.04),FACADE+v.depth/2,.08,v.depth,'side:'+side);
}
const make=()=>{const b=new Builder('legacy');
 for(const y of new Set(plan.map(v=>v.floorY)))b.box('stone',0,y-.12,0,9.64,.12,9.64,'#ddd',true);
 const xs=[...new Set([-5,5,...plan.flatMap(v=>[v.x-.6,v.x+.6])])].sort((a,c)=>a-c),ys=[...new Set([.35,9.3,...plan.flatMap(v=>[v.floorY,v.floorY+2.3])])].sort((a,c)=>a-c);
 for(let i=0;i<xs.length-1;i++)for(let j=0;j<ys.length-1;j++){const x=(xs[i]+xs[i+1])/2,y=(ys[j]+ys[j+1])/2;if(plan.some(v=>Math.abs(x-v.x)<.6&&y>v.floorY&&y<v.floorY+2.3))continue;
  const at=[x,ys[j],FACADE-.09,xs[i+1]-xs[i],ys[j+1]-ys[j],.18] as const;b.box('plaster',...at,'#fff');b.boundary('wall',...at,'front-wall','front:'+i+':'+j);}
 for(const v of plan)balcony(b,v,'front-wall');
 const root=new THREE.Group(),materials=new Materials(),geos:THREE.BufferGeometry[]=[];b.emit(root,materials,'fixture',geos);root.updateMatrixWorld(true);return{b,root,dispose(){for(const g of geos)g.dispose();materials.dispose();root.clear();}};};
void test('a body walks through each 1.2×2.3m door between the wall boxes, two adjacent doors included, and nowhere else',()=>{
 const owner=make();try{for(const door of plan){const y=door.floorY+1.65;
  assert.equal(authoredBoundarySweepFraction(owner.b.boundaries,[door.x,y,5.55],[door.x,y,4.2],.28,1.65,.1),1,'the walls leave the whole body its way in');
  assert.ok(authoredBoundarySweepFraction(owner.b.boundaries,[door.x+.6,y,5.55],[door.x+.6,y,4.2],.28,1.65,.1)<1,'the wall beside the door stops it');}
 }finally{owner.dispose();}
});
void test('three actual continuous guard faces stop body/eye sweeps while entry, lower underpass and flight above stay clear',()=>{
 const owner=make();try{assert.equal(owner.b.boundaries.filter(b=>b.kind==='guard').length,9);for(const door of plan){const guards=owner.b.boundaries.filter(b=>b.id.includes('balcony:'+door.index+':'));assert.equal(guards.length,3);
  for(const[from,to]of[[[door.x,door.floorY+1.65,5.6],[door.x,door.floorY+1.65,7]],[[door.x,door.floorY+1.65,5.6],[door.x-2,door.floorY+1.65,5.6]],[[door.x,door.floorY+1.65,5.6],[door.x+2,door.floorY+1.65,5.6]]]){assert.ok(authoredBoundarySweepFraction(guards,from,to,.08,1.65,.1)<1);assert.ok(authoredBoundarySweepFraction(guards,from,to,.28,1.75,0)<1);}
  assert.equal(authoredBoundarySweepFraction(guards,[door.x,1.65,5.6],[door.x,1.65,7],.08,1.65,.1),1);assert.equal(authoredBoundarySweepFraction(guards,[door.x,door.floorY+3,5.6],[door.x,door.floorY+3,7],.08,1.65,.1),1);
  for(const g of guards){assert.ok(Math.abs(g.c[1]-g.half[1]-door.floorY)<1e-8);assert.ok(Math.abs(g.c[1]+g.half[1]-door.floorY-1.05)<1e-8);}
 } }finally{owner.dispose();}
});
void test('the eye capsule standing on the Float32 floor that is drawn passes the door that stands on it',()=>{
 const owner=make();try{for(const door of plan)for(const z of[5.5,4.5,0]){const ray=new THREE.Raycaster(new THREE.Vector3(door.x,door.floorY+.1,z),new THREE.Vector3(0,-1,0),0,.2),hit=ray.intersectObject(owner.root,true)[0];assert.ok(hit);assert.ok(Math.abs(hit.point.y-door.floorY)<1e-6);if(z===5.5)assert.equal(authoredBoundarySweepFraction(owner.b.boundaries,[door.x,hit.point.y+1.65,5.5],[door.x,hit.point.y+1.65,4.5],.08,1.65,.1,AUTHORED_CAMERA_CONTACT_PRECISION),1,'actual Float32 rendered floor permits eye capsule through the matching door');}
 }finally{owner.dispose();}
});
void test('balcony metadata transforms match the actually emitted guard mesh under rotated placement',()=>{
 const b=new Builder('legacy');b.push(140,2,121,Math.PI/3);balcony(b,plan[0],'rotated');b.pop();assert.equal(b.boundaries.length,3);
 const materials=new Materials(),geos:THREE.BufferGeometry[]=[],root=new THREE.Group();b.emit(root,materials,'rotated',geos);root.updateMatrixWorld(true);
 try{for(const guard of b.boundaries){const start=new THREE.Vector3(guard.c[0],guard.c[1],guard.c[2]);const direction=new THREE.Vector3(Math.cos(guard.yaw),0,Math.sin(guard.yaw));const ray=new THREE.Raycaster(start.addScaledVector(direction,-4),direction,0,8);assert.ok(ray.intersectObject(root,true).length>0,'shared prism is at the actual visible panel');assert.ok(authoredBoundarySweepFraction([guard],start.toArray(),start.clone().addScaledVector(direction,8).toArray(),.08)<1);}}
 finally{for(const g of geos)g.dispose();materials.dispose();root.clear();}
});
void test('a solid registered wall is the same box that is drawn and stops a body',()=>{
 const b=new Builder('legacy');b.authoredBox('plaster',0,.35,0,8,5.45,6,'#fff','plain','body');assert.equal(b.boundaries.length,1);const box=b.boundaries[0];assert.equal(box.collision,'solid');assert.equal(box.kind,'wall');assert.deepEqual(box.half,[4,5.45/2,3]);assert.ok(authoredBoundarySweepFraction(b.boundaries,[0,1.65,5],[0,1.65,0],.28,1.65,.1)<1);
});
