import test from 'node:test';
import assert from 'node:assert/strict';
import {humanIds,waterTransitions} from './water-transition.ts';
import type {Take} from '../../engine/take/types.ts';
type T=Record<string,{kind?:unknown}|undefined>;
// #1569: the expression humanIds replaced (it built the whole merged table for every take)
const old=(a:T,b?:T)=>Object.entries({...a,...b}).filter(([,e])=>e!.kind==='human').map(([id])=>id);
const H={kind:'human'},F={kind:'fixture'};
test('humanIds: same ids, same order as the merged table, overrides by the second table',()=>{
 const cases:[T,T|undefined][]=[
  [{a:H,b:F,c:H},{b:H,c:F,d:H}],            // override both ways, a key only in the second
  [{z:H,'10':H,y:F,'2':H},{'1':H,x:H,'10':F}],  // integer-like keys come first, ascending, from either table
  [{a:H,'4294967295':H,'4294967294':H,'01':H},{'3':H}],   // not array indexes: 2^32-1 and a leading zero keep insertion order
  [{a:H,b:H},undefined],                     // no entities0
  [{},{a:H}],
 ];
 for(const [a,b] of cases)assert.deepEqual(humanIds(a,b),old(a,b),JSON.stringify([a,b]));
});
test('humanIds: a 4,900-entity table',()=>{
 const a:T={},b:T={};
 for(let i=0;i<4900;i++){const id=i%7===0?String(i):`e-${(i*7919)%4900}`;a[id]=i%5===0?H:F;if(i%3===0)b[id]=i%2?H:F;}
 for(let i=0;i<40;i++)b[`late-${i}`]=H;
 const got=humanIds(a,b);assert.deepEqual(got,old(a,b));assert.ok(got.length>500);
});

// #8116: a crowd: one body swims and treads, one wades, the rest walk and stop, over two adjacent windows
const contact=(mode:'bed'|'buoyant',deep=1.2)=>({contract:'shore-contact/1',terrainId:'t',waterId:'w',mode,bedY:-1,datumY:0,depthMetres:deep,submergedHeightMetres:deep,normal:[0,1,0]});
const crowd=(dry:number,seed=1):Take[]=>{
 let r=seed;const rnd=(n:number)=>{r=(r*48271)%2147483647;return r%n;};
 const ids=['swimmer','wader',...Array.from({length:dry},(_,i)=>`dry-${i}`)],entities=Object.fromEntries(ids.map(id=>[id,{kind:'human'}]));
 return [0,20].map((start,k)=>{
  const changes:[number,string,string,unknown][]=[];
  for(const id of ids){
   changes.push([0,id,'present',true],[0,id,'activity',id==='swimmer'&&k?'swim':'idle'],[0,id,'shore',id==='swimmer'&&k?contact('buoyant'):undefined]);
   for(let t=1;t<20;t++)if(rnd(5)===0){
    const a=id==='swimmer'?['swim','tread','wade','idle'][rnd(4)]:id==='wader'?['wade','walk'][rnd(2)]:['walk','idle','wave'][rnd(3)];
    changes.push([t,id,'activity',a],[t,id,'shore',a==='swim'||a==='tread'?contact(rnd(3)?'buoyant':'bed'):a==='wade'?contact('bed',.4):undefined]);
   }
  }
  changes.sort((a,b)=>a[0]-b[0]);
  const track=[[0,0,0,0,0,0,0],[20,1000,0,0,0,0,0]];
  return {id:`w${k}`,dt:.05,ticks:20,startTick:start,rulesVersion:'r',baselineStateHash:`h${k}`,finalStateHash:`h${k+1}`,finalState:{entities},entities0:entities,tracks:Object.fromEntries(ids.map(id=>[id,track])),changes} as unknown as Take;
 });
};
test('#8116: only bodies that swim are read, however many are dry, and a dry body has the plain answer',()=>{
 for(let seed=1;seed<8;seed++){
  const many=crowd(60,seed),at=waterTransitions(many[1],many);
  // the same swimmer alone in the water: nobody else's moves change the answer it is given
  const alone=many.map(t=>({...t,changes:t.changes.filter(c=>c[1]==='swimmer')})) as Take[],only=waterTransitions(alone[1],alone);
  let eased=0;
  for(let t=0;t<=1;t+=.025){
   const a=at('swimmer',t);assert.deepEqual(a,only('swimmer',t),`seed ${seed} at ${t}`);if(a.weight<1)eased++;
   for(const id of ['wader','dry-0','dry-59','nobody'])assert.deepEqual(at(id,t),{weight:1,from:null,origins:[]});
  }
  assert.ok(eased>0,'the swimmer eases between its moves');
 }
});
