// #11440: a floating body asleep on open ground sinks down and rests just over it, and rises as it wakes. When it sleeps comes from the
// same choice that sits those with legs down (asleep-ground.ts by way of bridge.ts sitDown); how high it is then, and how it gets there,
// from the take's `floatsDown` and the clock only (floaters.ts). The frames below go the page's way: the world's records through the
// bridge and its takes, sampled between ticks, put on their ground point, posed by the floater view.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import {groundPoses,recordedBody} from '../../../mars/viewer/app/engine-view/recorded-body.ts';
import {FloaterView,REST_CLEARANCE} from '../../../mars/viewer/app/engine-view/floaters.ts';
import {FLOATER_MODELS} from '../../../mars/viewer/engine/bodies/models.ts';
import {sampleTake} from '../../../mars/viewer/engine/take/replay.ts';
import type {Take} from '../../../mars/viewer/engine/take/types.ts';
import {V2Bridge} from '../src/v2-engine/bridge.ts';
import {catalogueOf} from '../src/v2-engine/take-bodies.ts';
import {TICK_US} from '../src/v2-engine/takes.ts';

const Q=2**30,T0=1_000_000_000_000,S=1e6,DT=TICK_US/1e6,HOVER=1.234,RADIUS=.35;
const base={slot:null,pos:[0,0,0],rot:[Q,0,0,0],at:null};
const world={...base,id:'w.0',kind:'souls:place@1',parent:null},ground={...base,id:'g.0',kind:'eden:ground@1',parent:'w.0'};
const hash=(i:number)=>(i+1).toString(16).padStart(64,'0');
/** The world's list of bodies: the Little Martians as it serves them. */
const rows=catalogueOf({format:'souls/bodies/1',bodies:FLOATER_MODELS.map((m,i)=>({preset:m.id.replaceAll('-','_'),hash:hash(i),size:'medium',height:557,hover:Math.round(HOVER*1000),entry:`b${i}.json`,entryHash:hash(i+100),
 legacy:[{family:'floater',type:'ceramic',model:m.id,modelUrl:`/world-assets/littlemartians/characters/${m.file}`,avatar:{kind:'body',modelUrl:`/world-assets/littlemartians/characters/${m.file}`,bodyType:'ceramic'},radius:RADIUS,hoverHeight:1.45,poseLift:HOVER}]})),legacyDefaults:[]})!;
/** Model `i`'s body at (x, z) with the ground under it at `y`, m: the world has it at its hover. */
const soul=(i:number,x=0,z=0,more:object={},y=0)=>({...base,id:`b.${i}`,kind:`body:${FLOATER_MODELS[i].id.replaceAll('-','_')}@1220${hash(i)}`,parent:'g.0',pos:[x*S,(y+HOVER)*S,z*S],at:T0,body:hash(i),soul:`soul-${i}`,name:`S${i}`,...more});
const slept=(at:number)=>({windDown:{at,word:'asleep' as const}});
const word=(at:number,name:string,node='b.0')=>({happened:[{node,at:T0+at*S,name}]});
function page(nodes:object[],parts:Record<number,object>={},{late=false,parts:many=32}={}){
 const b=new V2Bridge({rulesVersion:'test/1'});if(!late)b.looks(rows);
 b.receive({t:'snapshot',s:{nodes:[world,ground,...nodes],removed:[]} as never});
 for(let n=0;n<many;n++){if(late&&n===8)b.looks(rows);b.receive({t:'part',p:{number:n,from:T0+n*500_000,to:T0+(n+1)*500_000,nodes:[],removed:[],samples:[],...parts[n]} as never});}
 return b;
}
/** What the page draws of body `i` at world second `s`: how high its middle is over the ground point, by a view of its own or `v`. */
function draw(b:V2Bridge,i:number,s:number,v=view(i)){
 const chunks=b.view.takes.chunks as unknown as {fromTick:number;toTick:number;take:Take}[],tick=(T0+s*S)/TICK_US,c=chunks.find(c=>tick>=c.fromTick&&tick<c.toTick);
 assert.ok(c,`second ${s} is in a chunk`);
 const id=[...b.view.souls.values()].find(x=>x.name===`S${i}`)!.entityId,e=sampleTake(c.take,(tick-c.fromTick)*DT).entities[id]!,look=recordedBody(null,e.state);
 assert.equal(look?.family,'floater');
 const g=groundPoses({m:e},{m:{body:look}}).m!;v.setPose('m',g as never,tick,DT);
 return v.object('m')!.position.y-g.p[1];
}
const BODY=(i:number)=>recordedBody((rows[i] as unknown as {legacy:unknown[]}).legacy[0],{});
/** A view with body `i` and no model file yet: its stand-in's radius counts for its height. */
function view(i:number,scene?:THREE.Object3D){
 const v=new FloaterView(new THREE.Group(),{baseUrl:'/world-assets/littlemartians/characters',loader:{loadAsync:()=>scene?Promise.resolve({scene}):new Promise(()=>{})} as never});
 v.add('m',BODY(i) as never);return v;
}
const BOB=.046;
const near=(a:number,b:number,tol:number,what:string)=>assert.ok(Math.abs(a-b)<=tol,`${what}: ${a.toFixed(3)} m, not ${b.toFixed(3)}`);

test('each of the thirteen Little Martians that sleeps on open ground rests just over it on a page opened later; awake it hovers',()=>{
 const b=page([...FLOATER_MODELS.keys()].flatMap(i=>[soul(i,4*i,0,slept(T0-3600*S))])),up=page([...FLOATER_MODELS.keys()].map(i=>soul(i,4*i)));
 for(const i of FLOATER_MODELS.keys()){
  near(draw(b,i,6),RADIUS+REST_CLEARANCE,.02,`${FLOATER_MODELS[i].id} asleep`);
  near(draw(up,i,6),HOVER,BOB,`${FLOATER_MODELS[i].id} awake`);
 }
});

test('its lowest point is what rests there, whatever its shape: a flat model lies lower than a high one',async()=>{
 for(const [w,h,d] of [[.4,.4,.7],[.5,.7,.5]]){
  const v=view(0,new THREE.Mesh(new THREE.BoxGeometry(w,h,d)));await v.ready();
  const middle=draw(page([soul(0,0,0,slept(T0-3600*S))]),0,6,v),low=new THREE.Box3().setFromObject(v.object('m')!).min.y-v.object('m')!.position.y+middle;
  assert.ok(low>REST_CLEARANCE-.04&&low<REST_CLEARANCE+.04,`${h} m high: its lowest point is ${low.toFixed(3)} m over the ground`);
 }
});

test('it sinks as its label says asleep and rises as it wakes, smoothly at 60 pictures a second, also when it wakes at once',()=>{
 for(const wakes of [6.5,2.7,3.9]){
  const b=page([soul(0)],{4:word(2,'souls:asleep'),[Math.floor(wakes*2)]:word(wakes,'souls:awake')},{parts:22}),v=view(0),y:number[]=[],from=1.5;
  for(let k=0;k<=8*60;k++)y.push(draw(b,0,from+k/60,v));
  const at=(s:number)=>y[Math.round((s-from)*60)];
  let step=0,jolt=0;for(let k=2;k<y.length;k++){step=Math.max(step,Math.abs(y[k]-y[k-1]));jolt=Math.max(jolt,Math.abs(y[k]-2*y[k-1]+y[k-2]));}
  assert.ok(step<.015,`woken at ${wakes}: ${(step*1000).toFixed(1)} mm in one picture`);assert.ok(jolt<.0012,`woken at ${wakes}: its pace changes by ${(jolt*1000).toFixed(2)} mm from one picture to the next`);
  near(at(2),HOVER,BOB,'before');near(at(9),HOVER,BOB,'after');
  if(wakes===6.5)near(at(5.5),RADIUS+REST_CLEARANCE,.02,'asleep');else assert.ok(Math.min(...y)<HOVER-.05,'it had begun to sink');
  // a look back draws what watching it drew
  for(const s of [2.5,4,5,7])assert.ok(Math.abs(draw(b,0,s)-at(s))<1e-9);
 }
});

test('where those with legs stay standing it stays up: a road, water, a table under it; beside a wall it sinks, and on a rise of the ground',()=>{
 const at=(more:object[],x=0,z=0,y=0)=>draw(page([...more,soul(0,x,z,slept(T0-S*60),y)]),0,6);
 const down=RADIUS+REST_CLEARANCE,thing=(kind:string,more:object)=>({...base,id:'t.0',kind,parent:'g.0',...more});
 near(at([]),down,.02,'open ground');
 near(at([thing('eden:road@1',{line:[[-50000,0],[50000,0]],lineWidth:6000})]),HOVER,BOB,'on a road');
 near(at([thing('eden:pond@1',{waterLevel:-400,outline:[[-3000,-3000],[3000,-3000],[3000,3000],[-3000,3000]]})]),HOVER,BOB,'over water');
 // 76 cm high: under a floater that hovers, in the way of one that sinks
 const table={...base,id:'d.0',kind:'souls:kind@1',parent:'w.0',defines:'eden:table@1',entry:new TextEncoder().encode(JSON.stringify({geometry:{bounds_mm:[1600,760,800]}}))};
 near(at([table,thing('eden:table@1',{pos:[.9*S,0,0]})]),HOVER,BOB,'over the edge of a table');near(at([table,thing('eden:table@1',{pos:[1.4*S,0,0]})]),down,.02,'beside it');
 const wall=(x:number)=>thing('eden:wall@1',{line:[[x,-5000],[x,5000]]});
 // the wall reaches 15 cm to each side of its line, and the world keeps a floater its radius from it: it sinks there, where somebody sitting would have no room
 near(at([wall(500),{...wall(-500),id:'t.1'}]),down,.02,'between two walls');
 near(at([],0,0,7.5),down,.02,'on a rise of the ground');
});

test('somebody with legs who falls asleep close beside a floater stays standing, whether it hovers over the ground or is at a place on it',()=>{
 const mat={...base,id:'t.0',kind:'eden:mat@1',parent:'g.0'},legs=(x:number)=>({...base,id:'b.legs',kind:`body:person@1220${hash(99)}`,parent:'g.0',pos:[x*S,0,0],at:T0,body:hash(99),soul:'soul-legs',name:'Legs',...slept(T0-60*S)});
 const sits=(floater:object[],x:number)=>[...(page([...floater,legs(x)]) as unknown as {rests:Map<string,{sits:boolean}>}).rests.values()].map(r=>r.sits);
 const here={at:T0-3600*S},over=[soul(0,0,0,here)],at=[mat,{...soul(0,0,0,here),parent:'t.0',slot:0,pos:[0,0,0]}];
 for(const beside of [over,at]){assert.deepEqual(sits(beside,.4),[false]);assert.deepEqual(sits(beside,2),[true]);}
});

test('in a seat or at a place it is drawn as before, whether it sleeps there or not; and a page that learns late which body it is lets it sink then',()=>{
 const bench={...base,id:'t.0',kind:'eden:bench@1',parent:'g.0'},sits=(more:object)=>draw(page([bench,{...soul(0,0,0,more),parent:'t.0',slot:0,pos:[0,.45*S,0]}]),0,6);
 assert.equal(sits(slept(T0-60*S)),sits({}));
 const wall={...base,id:'t.0',kind:'eden:wall@1',parent:'g.0',line:[[500,-5000],[500,5000]]},b=page([wall,{...wall,id:'t.1',line:[[-500,-5000],[-500,5000]]},soul(0,0,0,slept(T0-60*S))],{},{late:true});
 near(draw(b,0,12),RADIUS+REST_CLEARANCE,.02,'known late');
});
