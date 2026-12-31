import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WorldFollow } from '../src/WorldFollow.ts';
import { Builder, Materials } from '../../../mars/viewer/app/engine-view/content/assets/eden-regions/kit.ts';
import { SEAFRONT_HOTELS, HOTEL_Z, HOTEL_DEPTH, HOTEL_FH, HOTEL_WALL, hotelCoreLayout, hotelFlight, hotelFloorYs } from '../../../mars/viewer/app/engine-view/content/assets/eden-regions/hotel-core.ts';

// The walls, floors and stairs of old Eden's seafront hotels, by the numbers they were drawn from (hotel-core.ts): narrow rooms
// with one-sided walls, a door to each balcony, a stair well up through every floor.
// Seen in Chrome: following a Soul at hotel 2's Room 101 desk showed the hotel's flat outside wall, the Soul hidden.
function hotel(b:Builder,h:typeof SEAFRONT_HOTELS[number]){
  const c=hotelCoreLayout(h.w),d=HOTEL_DEPTH,t=HOTEL_WALL,H=h.floors*HOTEL_FH,ys=hotelFloorYs(h.floors),[x0,z0,x1,z1]=c.inner,[wx0,wz0,wx1,wz1]=c.well,wall='#eee',floor='#ccc';
  b.push(h.cx,0,HOTEL_Z,0);
  b.box('plaster',0,.35,-d/2+t/2,h.w,H-.35,t,wall);for(const side of [-1,1])b.box('plaster',side*(h.w/2-t/2),.35,0,t,H-.35,d-2*t,wall);
  // the front wall, cut by a door of 1.2 by 2.3 m to every balcony and the open doorway of the lobby
  const doors=[{x:0,y:0,h:c.doorHead},...ys.flatMap(y=>c.columns.map(x=>({x,y,h:2.3})))];
  for(const [k,y] of [0,...ys].entries()){const top=ys[k]??H,row=doors.filter(v=>v.y===y);let x=-h.w/2;
    for(const v of row){b.box('plaster',(x+v.x-.6)/2,y,d/2-t/2,v.x-.6-x,top-y,t,wall);b.box('plaster',v.x,y+v.h,d/2-t/2,1.2,top-y-v.h,t,wall);x=v.x+.6;}
    b.box('plaster',(x+h.w/2)/2,y,d/2-t/2,h.w/2-x,top-y,t,wall);}
  b.box('stone',0,-.1,0,x1-x0,.12,z1-z0,floor);b.box('roof',0,H,0,h.w,.3,d,floor);
  for(const y of ys){b.box('stone',0,y-.12,(z0+wz0)/2,x1-x0,.12,wz0-z0,floor);b.box('stone',0,y-.12,(wz1+z1)/2,x1-x0,.12,z1-wz1,floor);b.box('stone',(x0+wx0)/2,y-.12,(wz0+wz1)/2,wx0-x0,.12,wz1-wz0,floor);}
  for(const [f,top] of ys.entries()){const base=f?ys[f-1]:0,rise=(top-base)/16,steps=hotelFlight(c,base,top);
    for(const [k,[x,y,z]] of steps.entries())if(k!==8&&k!==9)b.box('stone',x,y-rise-.06,z,c.laneWidth+.1,rise+.06,.3,floor);
    b.box('stone',(wx0+wx1)/2,base+8*rise-.12,wz0+.3,wx1-wx0,.12,.6,floor);b.box('plaster',(wx0+wx1)/2,base,(wz0+wz1)/2,.08,8*rise-.12,wz1-wz0-.3,wall);}  // the landing where it turns; the wall between the lanes
  b.pop();
}
const regions={group:new THREE.Group()};{const b=new Builder('legacy');for(const h of SEAFRONT_HOTELS)hotel(b,h);b.emit(regions.group,new Materials(),'hotels',[]);}
const opaque:THREE.Mesh[]=[];
regions.group.updateWorldMatrix(true,true);
regions.group.traverse(o=>{let clear=false;for(let p:THREE.Object3D|null=o;p;p=p.parent)if(p.userData.cameraTransparent===true)clear=true;if((o as THREE.Mesh).isMesh&&!clear)opaque.push(o as THREE.Mesh);});
// What the camera draws between it and the Soul's torso (front faces only, like the renderer).
const seen=(target:THREE.Vector3,offset:THREE.Vector3)=>new THREE.Raycaster(target.clone().add(offset),offset.clone().negate().normalize(),0,offset.length()-.05).intersectObjects(opaque,false).length===0;

test('Follow at hotel 2 Room 101 desk, on hotel 1 stair and in its lobby: the camera comes inside and sees the Soul', () => {
  const h2=SEAFRONT_HOTELS[1],c2=hotelCoreLayout(h2.w),bx=h2.cx+c2.guestColumns[0];
  const h1=SEAFRONT_HOTELS[0],c1=hotelCoreLayout(h1.w);
  const cases=[
    // seated at the desk (pivot as recorded in Chrome), camera where Follow left it then: outside the west wall
    {name:'Room 101 desk',target:new THREE.Vector3(bx+1.05,4.12,HOTEL_Z-2),offset:new THREE.Vector3(-4.99,1.5,-.31),x:[bx-1.65,bx+1.65]},
    // up hotel 1's first flight: a tread in lane L, the turn landing, a tread in lane U (body pivot 1 m over the tread),
    // camera out over the sea front
    ...[3,8,12].map(i=>{const [x,y,z]=hotelFlight(c1,0,hotelFloorYs(h1.floors)[0])[i];
      return {name:`hotel 1 stair point ${i}`,target:new THREE.Vector3(h1.cx+x,y+1,HOTEL_Z+z),offset:new THREE.Vector3(2,3,7),x:[h1.cx+c1.inner[0],h1.cx+c1.inner[2]]};}),
    // standing in hotel 1's lobby by the reception
    {name:'hotel 1 lobby',target:new THREE.Vector3(h1.cx,1,HOTEL_Z-3),offset:new THREE.Vector3(0,3,9),x:[h1.cx+c1.inner[0],h1.cx+c1.inner[2]]},
  ];
  for(const k of cases){
    const follow=new WorldFollow();let offset=k.offset.clone();
    for(let i=0;i<180;i++)offset=follow.resolve(k.target,offset,[regions.group],1/60);
    const eye=k.target.clone().add(offset);
    assert.ok(seen(k.target,offset),`${k.name}: no drawn wall between camera ${eye.toArray().map(v=>v.toFixed(2))} and Soul`);
    assert.ok(eye.x>k.x[0]&&eye.x<k.x[1]&&eye.z>HOTEL_Z-5&&eye.z<HOTEL_Z+5,`${k.name}: camera ${eye.toArray().map(v=>v.toFixed(2))} inside`);
  }
});
