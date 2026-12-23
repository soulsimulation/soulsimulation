// cost.ts <carriers>: 50 drawn bodies, <carriers> of them in crews of two that take, carry and let go again for 30 s;
// what a frame costs: the carry record read (page), and the bodies drawn (draw). ms per frame, second of two passes.
import {readFileSync} from 'node:fs';import * as THREE from 'three';import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {CarriedParts,bundledEntries} from '../src/v2-engine/take-parts.ts';import {carryPageAt,setCarryPage,setNativeBodyEntities} from '../src/v2-engine/carry-page.ts';import {chunkOf,TICK_US} from '../src/v2-engine/takes.ts';
import {TakePeople} from '../../../mars/viewer/app/engine-view/take-replay.ts';import {setHumanGround} from '../../../mars/viewer/app/engine-view/humans.ts';import {templateFromGltf} from '../../../mars/viewer/app/engine-view/people.ts';import {CHARACTER_WIRE} from '../../../mars/viewer/app/engine-view/character-wire.ts';
const root=new URL('../../../',import.meta.url).pathname,C=Number(process.argv[2]),N=50,Q=2**30,I=[Q,0,0,0] as any,S=Number(process.argv[3]??30);
const loader=new GLTFLoader();loader.register(()=>({name:'x',loadMaterial:async()=>new THREE.MeshStandardMaterial()}) as never);
const read=async(f:string)=>{const b=readFileSync(root+'mars/viewer/public/modular/environment/'+f);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength) as ArrayBuffer,'');};
const templates:any[]=[];for(const n of ['casual','punk','woman'] as const){const w=CHARACTER_WIRE[n],m=await read(w.mesh);m.animations=(await read(w.clips)).animations;templates.push(templateFromGltf(n,m));}
const n=(id:string,parent:string|null,extra:any={})=>({id,parent,kind:'fixture:part',slot:null,pos:[0,0,0],rot:I,at:null,...extra});
const crews=C/2,body=(i:number)=>'body'+i,member=(i:number)=>({body:body(i),role:'souls:side',soul:'s'+i,link:'l'+i,intent:'i'+i});
const fresh=()=>new CarriedParts({apply(){}} as never,bundledEntries({load:{kind:'fixture:part',points:{grip:{role:'grip',at_mm:[0,0,0]}},geometry:{bounds_mm:[300,300,1600]}}} as never));
// body 2c stands at x=-0.35 of crew c's load, body 2c+1 at +0.35, both turned to it; a crew each 3 m
const X=(i:number)=>(i%2?.35:-.35),Z=(i:number)=>(i>>1)*3,half=[Math.SQRT1_2*Q,0,Math.SQRT1_2*Q,0];
const nodes=[n('ground',null)];for(let c=0;c<crews;c++)nodes.push(n('load'+c,'ground',{pos:[0,5e4,Z(2*c)*1e6]}));for(let i=0;i<N;i++)nodes.push(n(body(i),'ground',{kind:'souls:body',soul:'s'+i,pos:[X(i)*1e6,0,Z(i)*1e6]}));
for(let c=0;c<crews;c++)nodes.push(n('crew'+c,'ground',{pos:[0,0,Z(2*c)*1e6]}));
const byBody=new Map(Array.from({length:N},(_,i)=>[body(i),'draw-'+body(i)]));
// every 5 s: hold from 1 s to 4 s (rising from the ground to 1 m in the first second, down in the last), then let go
const events:any[]=[],samples:any[]=[];
for(let c=0;c<crews;c++){const z=Z(2*c)*1e6,holds=[0,1].map(j=>({body:body(2*c+j),grip:'point:g'+j,gripUm:[0,0,0],handsUm:[[j?15e4:-15e4,0,-25e4],[j?15e4:-15e4,0,25e4]]})),off=Math.round(c*5e6/crews/5e4)*5e4;
 events.push({at:0,node:'crew'+c,members:[member(2*c),member(2*c+1)]});
 if(process.env.HOLD==='all'){events.push({at:5e4,node:'crew'+c,grips:{crew:'crew'+c,load:'load'+c,phase:'souls:carry',sinceUs:5e4,holds}});for(let t=0;t<=S*1e6;t+=1e6)samples.push(['load'+c,'ground',null,t,0,t/1e6%2?1e6:5e4,z,I]);continue;}
 for(let t=off+1e6;t+3.5e6<S*1e6;t+=5e6){events.push({at:t,node:'crew'+c,grips:{crew:'crew'+c,load:'load'+c,phase:'souls:carry',sinceUs:t,holds}},{at:t+3e6,node:'crew'+c,grips:{crew:'crew'+c,load:'load'+c,phase:'souls:released',sinceUs:t+3e6,holds}});
  for(const [d,y] of [[0,5e4],[1e6,1e6],[2e6,1e6],[3e6,5e4]])samples.push(['load'+c,'ground',null,t+d,0,y,z,I]);}}
const partsRec:any[]=[];for(let a=0;a<S*1e6;a+=5e5)partsRec.push({t:'part',p:{number:a/5e5+1,from:a,to:a+5e5,nodes:[],removed:[],hash:true,samples:samples.filter(s=>s[3]>a-(a?0:1)&&s[3]<=a+5e5),carryChanges:events.filter(e=>e.at>a-(a?0:1)&&e.at<=a+5e5).sort((p,q)=>p.at-q.at)}});
setHumanGround(()=>0);setNativeBodyEntities(byBody);
const bodies=Array.from({length:N},(_,i)=>({entity:'draw-'+body(i),soul:'s'+i,name:'A'+i,heading:i%2?Math.PI:0,samples:Array.from({length:S+1},(_,k)=>({at:k*1e6,p:[X(i)*1000,0,Z(i)*1000] as any}))}));
const frame={rulesVersion:'cost/1',datetime:'2026-06-01T12:00:00.000Z'} as any,ticks=5e5/TICK_US;
const chunks=Array.from({length:S*2},(_,k)=>chunkOf(bodies as never,k*ticks,frame,ticks));
let people:any,held=0,ways=0,hands=0,on=0;const out:any={};
for(const pass of [1,2]){const page:number[]=[],draw:number[]=[];held=ways=0;const first:number[]=[],parts=fresh();parts.receive({t:'snapshot',s:{nodes,removed:[]}} as never);setCarryPage(parts);parts.receive(partsRec[0]);
 for(const [k,c] of chunks.entries()){if(!people){people=new TakePeople(c.take as any);const v=people.humans,f=v.setFrame.bind(v);v.setFrame=(s:any[],...m:any[])=>f(s.map(({bodyModel:_,...p})=>p),...m);people.setTemplates(templates);}else people.setTake(c.take,[]);
  if(partsRec[k+1])parts.receive(partsRec[k+1]); // as live: the page is a part ahead of what it draws
  for(let j=0;j<30;j++){const at=k*5e5+Math.round(j*1e6/60);
   const a=performance.now(),p=carryPageAt(at,byBody,parts)!;people.setNativeCarry(p.bodies,()=>false);const b=performance.now();people.show(j/60,at/1e6);const e=performance.now();
   if(j===15&&pass===1){const dg=people.contactDiagnostics();for(const [id,x] of Object.entries(p.bodies) as any)if(!x.preparing&&x.phase!=='souls:released')for(const arm of dg[id]?.arms??[]){hands++;if(arm.contact>0&&arm.err<.12)on++;}}page.push(b-a);if(!j)first.push(b-a);draw.push(e-b);held+=Object.values(p.bodies).filter((x:any)=>!x.preparing&&x.phase!=='souls:released').length;ways+=people.stoops?.size??0;if(pass===1&&p.errors.length&&!out.err)out.err=p.errors.slice(0,3);}}
 const st=(v:number[])=>{const s=[...v].sort((a,b)=>a-b);return{mean:+(v.reduce((a,b)=>a+b,0)/v.length).toFixed(3),median:+s[v.length>>1].toFixed(3),p95:+s[Math.floor(v.length*.95)].toFixed(3)};};
 out.page=st(page);out.pageAfterPart=st(first);out.draw=st(draw);out.sum=st(page.map((x,i)=>x+draw[i]));}
let gap=0;console.log(JSON.stringify({carriers:C,handsOn:hands?+(on/hands).toFixed(3):null,heldPerFrame:+(held/(S*60)).toFixed(1),waysPerFrame:+(ways/(S*60)).toFixed(1),...out}));

// the search for the posture alone: 50 bodies, their loads somewhere between the ground and over the head
{const P=await import('../../../mars/viewer/app/engine-view/posture.ts') as any,any0=[...people.humans.views.values()][0] as any,d=any0?.dims??any0?.rig?.dims??any0?.d;
 if(d){const f=(h:number)=>{const ts=[{f:.35,up:h,lat:-.25},{f:.35,up:h,lat:.25}];return P.loadPosture?P.loadPosture(d,ts,.86):P.solvePosture(d,ts,'stand',.8);};
  for(const [name,lo,hi] of [['groundToChest',.05,1.2],['overhead',1.7,2.2]] as const){let best=Infinity;for(let rep=0;rep<40;rep++){const a=performance.now();for(let i=0;i<20;i++)for(let b=0;b<50;b++)f(lo+(hi-lo)*b/50);best=Math.min(best,(performance.now()-a)/20);}console.log(JSON.stringify({searchFor50:name,ms:+best.toFixed(4)}));}}
 else console.log('no dims',Object.keys(any0??{}).join(' '));}
