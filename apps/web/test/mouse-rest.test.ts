// #12300: a mouse that rests over people costs the page little: it looks now and then, each body's corners are worked out once, and a body the
// ray goes by not at all. What it finds stays what three's own search finds, also for who walks under it, and a click never goes by an old look.
import test from 'node:test';import assert from 'node:assert/strict';import * as THREE from 'three';
import {BodyRays} from '../src/drawing/body-rays.ts';import {WorldHover,type HoverTarget} from '../src/hud/WorldHover.ts';

const rng=(seed:number)=>(a:number,b:number)=>{seed=(Math.imul(seed,1103515245)+12345)>>>0;return a+(b-a)*seed/2**32;};
/** A body of five bones in a row, each corner held by up to four of them. */
function body(next:(a:number,b:number)=>number,detached=false){
 const g=new THREE.CapsuleGeometry(.3,1.4,8,16),p=g.attributes.position,bones=Array.from({length:5},()=>new THREE.Bone()),index:number[]=[],weight:number[]=[];
 bones.forEach((b,i)=>{b.position.y=i?.35:-.7;if(i)bones[i-1].add(b);});
 for(let i=0;i<p.count;i++){const at=(p.getY(i)+.7)/.35,w=[0,1,2,3].map(k=>Math.max(.0001,1.6-Math.abs(at-Math.min(4,Math.max(0,Math.floor(at)-1+k))))),sum=w.reduce((a,b)=>a+b);for(let k=0;k<4;k++){index.push(Math.min(4,Math.max(0,Math.floor(at)-1+k)));weight.push(w[k]/sum);}}
 g.setAttribute('skinIndex',new THREE.Uint16BufferAttribute(index,4));g.setAttribute('skinWeight',new THREE.Float32BufferAttribute(weight,4));
 const m=new THREE.SkinnedMesh(g,new THREE.MeshBasicMaterial({side:THREE.DoubleSide})),at=new THREE.Group();m.add(bones[0]);at.add(m);at.updateMatrixWorld(true);if(detached)m.bindMode=THREE.DetachedBindMode;m.bind(new THREE.Skeleton(bones));
 const pose=()=>{at.position.set(next(-2,2),next(0,1),next(-2,2));at.rotation.y=next(-3,3);at.scale.setScalar(next(.6,1.4));for(const b of bones){b.rotation.set(next(-.9,.9),next(-.9,.9),next(-.9,.9));b.scale.set(next(.8,1.2),next(.8,1.2),next(.8,1.2));}at.updateMatrixWorld(true);m.boundingSphere=null;};
 return {m,pose};
}
const told=(h:THREE.Intersection)=>[h.object.id,h.distance,...h.point.toArray(),h.faceIndex,h.uv?.x,h.uv?.y].join('|');

test('a ray meets a bent, turned and stretched body exactly where three\'s own search meets it, and what goes by is known from its bones',()=>{
 for(const detached of[false,true]){
  const next=rng(detached?5:3),{m,pose}=body(next,detached),rays=new BodyRays(),ray=new THREE.Raycaster();let met=0,by=0,ended=0;
  for(let i=0;i<1500;i++){if(i%10===0)pose();
   const from=new THREE.Vector3(next(-6,6),next(-1,4),next(-6,6)),at=m.parent!.position,to=i%4?new THREE.Vector3(at.x+next(-.8,.8),at.y+next(-1,1),at.z+next(-.8,.8)):new THREE.Vector3(next(-3,3),next(-1,3),next(-3,3));ray.set(from,to.sub(from).normalize());ray.far=i%3?Infinity:next(1,6);
   const want:THREE.Intersection[]=[],got:THREE.Intersection[]=[];m.raycast(ray,want);assert.ok(rays.takes(m));rays.over(m,ray,got);assert.deepEqual(got.map(told),want.map(told),`ray ${i}`);
   if(want.length)met++;if(rays.passes(m,ray)){by++;assert.equal(want.length,0);if(ray.far<Infinity)ended++;}}
  assert.ok(met>80,`${met} met it`);assert.ok(by>200&&ended>100,`${by} went by, ${ended} of the short ones`);
 }
});

test('a body whose weights do not make one whole is searched all the same; one with a search of its own is left to it',()=>{
 const next=rng(9),{m,pose}=body(next),rays=new BodyRays(),ray=new THREE.Raycaster();const w=m.geometry.attributes.skinWeight;for(let i=0;i<w.count;i++)w.setX(i,w.getX(i)*.5);pose();let met=0;
 for(let i=0;i<300;i++){const from=new THREE.Vector3(next(-6,6),2,next(-6,6));ray.set(from,new THREE.Vector3(m.parent!.position.x+next(-1,1),next(0,2),m.parent!.position.z).sub(from).normalize());const want:THREE.Intersection[]=[],got:THREE.Intersection[]=[];m.raycast(ray,want);rays.over(m,ray,got);assert.deepEqual(got.map(told),want.map(told));met+=want.length;}
 assert.ok(met>20);m.raycast=()=>{};assert.equal(rays.takes(m),false);assert.equal(rays.takes(new THREE.Mesh()),false);
});

/** A page with one Soul, who stands before the camera until moved. */
function page(t:{after(f:()=>void):void}){
 const before=(globalThis as {document?:unknown}).document,part=()=>({setAttribute(){},addEventListener(){},removeEventListener(){},append(){},remove(){},style:{} as Record<string,string>,hidden:true,className:''});
 (globalThis as {document?:unknown}).document={createElement:part};t.after(()=>{(globalThis as {document?:unknown}).document=before;});
 const root=new THREE.Scene(),{m}=body(rng(1)),soul=new THREE.Group();soul.name='e_soul';soul.add(m.parent!);root.add(soul);const walk=(x:number)=>{soul.position.x=x;root.updateMatrixWorld(true);};walk(0);
 const heard=new Map<string,(e:unknown)=>void>(),canvas={...part(),addEventListener:(n:string,f:(e:unknown)=>void)=>{heard.set(n,f);},parentElement:part(),getBoundingClientRect:()=>({left:0,top:0,width:1000,height:1000})} as unknown as HTMLCanvasElement;
 const camera=new THREE.PerspectiveCamera(50,1,.1,100);camera.position.set(0,0,6);camera.updateMatrixWorld(true);let looks=0;const asked:HoverTarget[]=[];
 const hover=new WorldHover(canvas,camera,{scene:()=>root,roots:()=>{looks++;return [root,soul];},places:()=>[],available:()=>true,inspect:x=>{asked.push(x);},entity:id=>id==='e_soul'?{kind:'soul',id:'s_soul',name:'Soul',point:soul.position.clone()}:null});
 const move=(x:number,y:number)=>heard.get('pointermove')!({clientX:x,clientY:y,buttons:0});
 return {hover,move,walk,soul,asked,looks:()=>{const n=looks;looks=0;return n;}};
}

test('a mouse that rests looks four times a second, one that moves thirty times at most; what it came to rest on shows within 0.3 s',t=>{
 const p=page(t);let now=1000;const go=(ms:number,each?:()=>void)=>{for(const end=now+ms;now<end;now+=1000/60){each?.();p.hover.update(now);}};
 p.move(900,100);go(1000);p.looks();go(2000);const rested=p.looks();assert.ok(rested>=6&&rested<=8,`${rested} looks in 2 s`);
 let x=100;go(2000,()=>p.move(x++,100));const moving=p.looks();assert.ok(moving>20&&moving<=60,`${moving} looks in 2 s`);assert.equal(p.hover.hoveredSoul,null);
 p.move(500,500);go(300);assert.equal(p.hover.hoveredSoul,'s_soul');assert.ok(p.hover.marker.visible);
});

test('where a look takes long, the looks are further apart, and what the mouse came to rest on still shows within 0.3 s',t=>{
 const p=page(t),clock=performance.now.bind(performance);let now=1000,late=0;performance.now=()=>clock()+late;t.after(()=>{performance.now=clock;});
 const roots=(p.hover as unknown as {o:{roots:()=>unknown}}).o,had=roots.roots;roots.roots=()=>{late+=60;return had();};
 p.looks();for(const end=now+2000;now<end;now+=1000/60){p.move(100+now%50,100);p.hover.update(now);}const n=p.looks();assert.ok(n>=7&&n<=9,`${n} looks in 2 s`);
 p.move(500,500);for(const end=now+300;now<end;now+=1000/60)p.hover.update(now);assert.equal(p.hover.hoveredSoul,'s_soul');
});

test('a Soul walks under a mouse that rests: the ring goes with it in every picture, it is let go within 0.3 s, and a click asks for where it is now',t=>{
 const p=page(t);let now=1000;const picture=()=>{now+=1000/60;p.hover.update(now);};
 p.move(500,500);picture();assert.equal(p.hover.hoveredSoul,'s_soul');for(let i=0;i<5;i++){p.walk(i*.01);picture();assert.equal(p.hover.marker.position.x,p.soul.position.x);}
 p.walk(2.5);assert.equal(p.hover.pick(500,500),null,'nobody is there any more: the click says so at once');
 const at=new THREE.Vector3(2.5,0,0).project((p.hover as unknown as {camera:THREE.Camera}).camera),there=p.hover.pick((at.x+1)*500,(1-at.y)*500);assert.equal(there?.id,'s_soul','and finds it where it walked to, the mouse having rested elsewhere');p.hover.click(there!);assert.deepEqual(p.asked.map(x=>x.id),['s_soul']);
 for(let i=0;i<18;i++)picture();assert.equal(p.hover.hoveredSoul,null);p.walk(0);for(let i=0;i<18;i++)picture();assert.equal(p.hover.hoveredSoul,'s_soul','and is found again, the mouse never having moved');
});
