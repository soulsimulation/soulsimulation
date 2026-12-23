import{test}from'node:test';import assert from'node:assert/strict';
import{chunkOf}from'../../../../apps/web/src/v2-engine/takes.ts';
import{TakePeople}from'./take-replay.ts';import type{HumanViews,SampledHuman}from'./humans.ts';import type{Take}from'../../engine/take/types.ts';
import{heldArmBinding}from'./held-arm-origin.ts';
const Q=2**30,resources=[['souls:hand-left',2,7],['souls:hand-right',2,4]];
const held=(at:number,soup?:number)=>({observedAt:at,entries:soup===undefined?[]:[{id:'same',kind:'eden:soup_bowl@aa',parent:'native',slot:7,pos:[0,0,0] as const,rot:[Q,0,0,0] as const,fields:{28:soup}}]});
const body=(observations:ReturnType<typeof held>[])=>({entity:'person',soul:'soul',name:'Person',heading:0,samples:[{at:0,p:[0,0,0] as [number,number,number]}],held:[],heldEntries:observations,look:{family:'humanoid',nativeBody:'native',nativeKindHash:'ab'.repeat(32),nativeResources:resources}});
const take=(observations:ReturnType<typeof held>[],from=0,rulesVersion='held-arm')=>chunkOf([body(observations)],from,{rulesVersion,datetime:null},40).take as unknown as Take;
function reader(t:Take,history:Take[]=[]){const p=new TakePeople(t);if(history.length)p.setWaterHistory(history);let current:SampledHuman|undefined;(p as unknown as{humans:HumanViews}).humans.setFrame=f=>{current=f[0];};return{people:p,at(time:number){p.show(time,9000);return current!;},dispose:()=>p.dispose()};}
test('held binding ignores quantity but ambiguous occupants remain unknown',()=>{
 const hands={body:'native',kindHash:'ab'.repeat(32),resources:resources as [string,number,number][]};
 assert.equal(heldArmBinding({nativeHands:hands,heldEntries:held(0,2)}),heldArmBinding({nativeHands:hands,heldEntries:held(1,0)}));
 const same=held(0,2);assert.equal(heldArmBinding({nativeHands:hands,heldEntries:{...same,entries:[...same.entries,{...same.entries[0],id:'duplicate'}]}}),undefined);
});
test('actual replay forwards absolute entry/release/re-lift predecessors and quantity does not restart',()=>{
 const r=reader(take([held(0),held(100000,2),held(200000,1),held(250000),held(300000,2)]));try{
  const entry=r.at(.15);assert.equal(entry.heldArmKnown,true);assert(Math.abs(entry.heldArmOrigin!.at-.1)<1e-12);assert(Math.abs(entry.heldArmOrigin!.age-.05)<1e-12);assert.equal(entry.heldArmOrigin!.sample.heldEntries!.entries.length,0);
  const quantity=r.at(.225);assert.equal(quantity.heldArmOrigin!.at,.1);
  const release=r.at(.275);assert.equal(release.heldEntries!.entries.length,0);assert.equal(release.heldArmOrigin!.sample.heldEntries!.entries[0].fields![28],1);
  const relift=r.at(.325);assert(Math.abs(relift.heldArmOrigin!.at-.3)<1e-12);assert.equal(relift.heldArmOrigin!.history!.length,2);assert.deepEqual(relift.heldArmOrigin!.hands,['left']);
  assert.deepEqual(JSON.parse(JSON.stringify(r.at(.15).heldArmOrigin)),JSON.parse(JSON.stringify(entry.heldArmOrigin)),'backward seek reconstructs immutable same predecessor');
 }finally{r.dispose();}
});
test('first already-held observation has no invented empty predecessor',()=>{const r=reader(take([held(0,2)]));try{assert.equal(r.at(.2).heldArmKnown,false);assert.equal(r.at(.2).heldArmOrigin,undefined);}finally{r.dispose();}});
test('adjacent exact history carries a predecessor across cuts; real/foreign gaps do not',()=>{
 const records=[held(0),held(1900000,2),held(1950000),held(2050000,2)],a=take(records),b=take(records,40),r=reader(b,[a,b]);try{assert.equal(r.at(.1).heldArmKnown,true);assert(Math.abs(r.at(.1).heldArmOrigin!.at-2.05)<1e-12);assert.equal(r.at(.1).heldArmOrigin!.history!.length,2);}finally{r.dispose();}
 const foreign={...a,rulesVersion:'foreign'},gap=reader(b,[foreign,b]);try{assert.equal(gap.at(.1).heldArmOrigin!.history!.length,0,'known empty at current cut permits entry but foreign earlier chain is absent');}finally{gap.dispose();}
 const still=take([held(0),held(1900000,2)],40),unknown=reader(still,[foreign,still]);try{assert.equal(unknown.at(.1).heldArmKnown,false);}finally{unknown.dispose();}
});

test('partner-only contact boundaries invalidate free-arm origins without changing the activity',()=>{
 const t=take([held(0),held(100000,2)]);t.changes.push([4,'person','partner','other'],[6,'person','partner',null]);t.changes.sort((a,b)=>a[0]-b[0]);
 const r=reader(t);try{assert.equal(r.at(.15).heldArmKnown,true);assert.equal(r.at(.25).partner,'other');assert.equal(r.at(.25).heldArmKnown,false);assert.equal(r.at(.325).heldArmKnown,false,'ending an owner is not a fabricated free-arm predecessor');assert.equal(r.at(.325).heldArmOrigin,undefined);}finally{r.dispose();}
});

test('sleep-pose owners invalidate history and known-empty observations suppress stale held props',()=>{
 const t=take([held(0),held(100000,2),held(400000)]);t.changes.push([0,'person','prop','plate'],[4,'person','sleepPose',{owner:'native'}],[6,'person','sleepPose',null]);t.changes.sort((a,b)=>a[0]-b[0]);
 const r=reader(t);try{assert.equal(r.at(.25).heldArmKnown,false);assert.equal(r.at(.325).heldArmKnown,false);assert.equal(r.at(.45).prop,undefined,'known empty clears stale public legacy held prop');}finally{r.dispose();}
});
test('#8116: long after the last change the answer is kept and not worked out again, and is the one a fresh reader gives',()=>{
  const t=take([held(0),held(100000,2),held(700000),held(1200000,3)]),r=reader(t);
  const inner=r.people as unknown as {heldSample(...a:unknown[]):unknown},was=inner.heldSample.bind(r.people);let samples=0;inner.heldSample=(...a)=>{samples++;return was(...a);};
  try{
    // forward, back and forward again: before the entry, in each ease, and long after each change
    for(const at of [.05,.15,.2,.55,.6,.65,.75,.85,1.15,1.25,1.65,1.7,1.9,.65,.15,1.9,.55,1.15]){
      const fresh=reader(t);try{const a=r.at(at),b=fresh.at(at);assert.equal(a.heldArmKnown,b.heldArmKnown,String(at));assert.equal(a.heldArmOrigin?.at,b.heldArmOrigin?.at,String(at));assert.deepEqual(a.heldArmOrigin?.hands,b.heldArmOrigin?.hands,String(at));}finally{fresh.dispose();}
    }
    r.at(1.7);samples=0;for(let k=0;k<20;k++)r.at(1.7+k*.01);
    assert.equal(samples,0,'twenty frames with nothing new read no past pose');
  }finally{r.dispose();}
});
test('#8116: a past pose read for one window is not read again for the next',()=>{
  const seen=[held(0),held(300000,2),held(900000),held(1300000,3),held(1700000)],windows=[0,40,80,120].map(from=>take(seen,from)),p=new TakePeople(windows[1]);
  const past=(p as unknown as {past:WeakMap<Take,Map<string,unknown>>}).past;
  try{
    p.setWaterHistory(windows.slice(0,2));p.show(1,9000);const first=past.get(windows[0])?.size??0;assert.ok(first>0,'the first window is read for the second');
    for(const k of [2,3]){p.setTake(windows[k]);p.setWaterHistory(windows.slice(0,k+1));p.show(1,9000);}
    assert.equal(past.get(windows[0])!.size,first,'its moments are the same ones');
  }finally{p.dispose();}
});
test('#8116: in the midst of a fade only the poses it starts from are worked out in each frame, however many changes came before',()=>{
  // a thing taken and laid down again and again, 0.5 s apart: the last fade starts from one pose
  const often=(n:number)=>Array.from({length:n},(_,i)=>held(i*500000,i%2?2:undefined)),frames=(records:ReturnType<typeof held>[],last:number)=>{
    const windows=[take(records),take(records,40)],r=reader(windows[1],windows);
    const inner=r.people as unknown as {heldSample(...a:unknown[]):unknown},was=inner.heldSample.bind(r.people);let samples=0;inner.heldSample=(...a)=>{samples++;return was(...a);};
    try{r.at(last+.01);samples=0;const out=[];for(let k=2;k<22;k++){const p=r.at(last+k*.01);out.push([p.heldArmKnown,p.heldArmOrigin!.at,p.heldArmOrigin!.hands]);}return {samples,out};}finally{r.dispose();}
  };
  const many=frames(often(8),1.5),fresh=reader(take(often(8),40),[take(often(8)),take(often(8),40)]);
  try{assert.equal(many.samples,20,'one pose a frame');const p=fresh.at(1.71);assert.deepEqual(many.out.at(-1),[p.heldArmKnown,p.heldArmOrigin!.at,p.heldArmOrigin!.hands]);}finally{fresh.dispose();}
});
test('#8116: what a change said in one window is not taken for the change at the same place of the next',()=>{
  // in the first window the thing is taken 0.5 s in, in the second it is laid down there
  const records=[held(0),held(500000,2),held(2500000),held(4500000,3)],windows=[0,40,80].map(from=>take(records,from)),r=reader(windows[0],windows.slice(0,1));
  try{for(const [k,window] of windows.entries()){
    if(k){r.people.setTake(window);r.people.setWaterHistory(windows.slice(0,k+1));}
    const fresh=reader(window,windows.slice(0,k+1));try{for(const at of [.45,.6,.8,1.2]){const a=r.at(at),b=fresh.at(at);assert.deepEqual(JSON.parse(JSON.stringify(a)),JSON.parse(JSON.stringify(b)),`${k} ${at}`);}}finally{fresh.dispose();}
  }}finally{r.dispose();}
});
