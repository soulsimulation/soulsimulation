import assert from 'node:assert/strict';
import {test} from 'node:test';
import {WorldDirector,activityScore,candidates,landmarkPose,ACTING,BREATH_EVERY,OVER_HOLD,LANDMARK_HOLD,STILL_HOLD,HANDS_LINGER,MIN_HOLD,MAX_HOLD,MIN_CUT,LANDMARK_SCORE,type DirectorInput,type Landmark} from '../src/WorldDirector.ts';
import {WorldBroadcast,subjectFraction} from '../src/WorldBroadcast.ts';
import {fakeStage,loaded} from './broadcast-stage-fake.ts';
import {DRAWS} from '../src/v2-engine/draws.generated.ts';

const L:Landmark[]=[{id:'commons',label:'Commons',p:[35,20,35],target:[8,1,0]},{id:'market',label:'Market',p:[83,12,42],target:[70,1,29]}];
const body=(id:string,x:number,z:number,activity='idle',y=0)=>({id,p:[x,y,z],activity});
/** (#12191) the world says they do it together, whatever it is called */
const joined=(of:string,...bodies:ReturnType<typeof body>[])=>bodies.map(b=>({...b,together:of}));
const run=(d:WorldDirector,input:(t:number)=>DirectorInput,from:number,to:number)=>{const seen:string[]=[];for(let t=from;t<to;t+=.25){const c=d.choose(input(t));if(seen.at(-1)!==c?.key)seen.push(c?.key??'none');}return seen;};

test('VF1 director: opening establishing view, then the town when only walkers are about', () => {
  const d=new WorldDirector(),walkers=(t:number):DirectorInput=>({bodies:[body('a',10+t,0,'walk'),body('b',-20,5,'walk')],speaking:new Map(),now:t,landmarks:L});
  assert.equal(d.choose(walkers(0))?.key,'landmark:commons');
  const keys=run(d,walkers,0,60);
  assert.ok(keys.every(k=>k.startsWith('landmark:')||k.startsWith('soul:')),keys.join());
  assert.ok(keys.filter(k=>k.startsWith('landmark:')).length>=2,'tours the town: '+keys.join());
});

test('VF1 director: the opening waits for the town views (scenery after people)', () => {
  const d=new WorldDirector(),input=(t:number,l:Landmark[]):DirectorInput=>({bodies:[body('a',0,0,'walk')],speaking:new Map(),now:t,landmarks:l});
  d.choose(input(0,[]));d.choose(input(1,[]));
  assert.equal(d.choose(input(3,L))?.key,'landmark:commons');
  assert.equal(d.choose(input(8,L))?.key,'landmark:commons');
});

test('phone arrival: the opening view was shown under the lifted card, so the first choice is a busy Soul, once', () => {
  const input=(t:number):DirectorInput=>({bodies:[body('reader',70,-5,'read'),body('w',t*.1,10,'walk')],speaking:new Map(),now:t,landmarks:L});
  const plain=new WorldDirector(1);
  assert.equal(plain.choose(input(0))?.key,'landmark:commons','desktop: the establishing opening as before');
  const d=new WorldDirector(1);d.openingShown=true;
  assert.equal(d.choose(input(0))?.key,'soul:reader');
  assert.deepEqual(run(d,input,0,6),['soul:reader'],'no cut back to the opening view');
  d.reset();
  assert.equal(d.choose(input(100))?.key,'landmark:commons','one opening only: a later reset opens as before');
  const idle=new WorldDirector(1);idle.openingShown=true;
  assert.ok(idle.choose({bodies:[body('w',0,0,'walk')],speaking:new Map(),now:0,landmarks:L})?.key.startsWith('landmark:'),'only walkers: the town, as before');
});

test('VF1 director: a conversation wins over walkers, gets a two-shot and is held', () => {
  const d=new WorldDirector();
  const input=(t:number):DirectorInput=>({bodies:[body('a',0,0,'sit'),body('b',1.5,0,'sit'),body('w',30+t*2,0,'walk'),body('v',-30,t,'walk')],
    speaking:new Map(t>10?[['a',{thread:'c1',at:10}],['b',{thread:'c1',at:Math.floor(t/4)*4}]]:[]),now:t,landmarks:L});
  run(d,input,0,10.25);
  const c=d.choose(input(14));
  assert.equal(c?.key,'conversation:c1');assert.ok(c?.kind==='subjects'&&c.twoShot&&c.members.length===2);
  const keys=run(d,input,14,14+MIN_HOLD+4);
  assert.deepEqual(keys,['conversation:c1'],'no cutting away to whoever starts walking');
});

test('VF1 director: busy Souls beat walkers; holds, then tours; a speck is rejected', () => {
  const d=new WorldDirector();
  const input=(t:number):DirectorInput=>({bodies:[body('reader',70,-5,'read'),body('dancer',10,5,'dance'),body('w1',0,30+t,'walk'),body('w2',5,-30,'walk')],speaking:new Map(),now:t,landmarks:[]});
  const keys=run(d,input,0,80);
  assert.ok(keys.length>=2&&keys.every(k=>k==='soul:reader'||k==='soul:dancer'),keys.join());
  const first=d.choose(input(100))!;d.reject(first.key,100);
  assert.notEqual(d.choose(input(100.25))?.key,first.key);
  const swim=candidates({bodies:[body('s',-90,0,'swim'),body('w',0,0,'walk')],speaking:new Map(),now:0,landmarks:[]});
  assert.ok(swim[0].score<LANDMARK_SCORE,'a lone swimmer is not worth leaving the town for');
  const wet=candidates({bodies:[{...body('s',-50,0,'stretch',-3.2),inWater:true},body('w',0,0,'walk')],speaking:new Map(),now:0,landmarks:[]});
  assert.equal(wet[0].key,'soul:w','a busy Soul standing in the pond ranks below a walker');
  const d2=new WorldDirector();const only=(t:number):DirectorInput=>({bodies:[{...body('s',-50,0,'dance',-3.2),inWater:true}],speaking:new Map(),now:t,landmarks:L});
  assert.ok(run(d2,only,0,90).every(k=>k.startsWith('landmark:')),'with only a swimmer about, Broadcast stays on the town');
});

test('VF1 director: balloon riders and groups are candidates; landmark drift is gentle', () => {
  const c=candidates({bodies:[{...body('r',0,0,'idle',30),riding:true},body('g1',50,0,'eat'),body('g2',51,1,'sit'),body('g3',52,0,'idle'),body('g4',50.5,2,'paint')],speaking:new Map(),now:0,landmarks:[]});
  assert.equal(c[0].label,'riding');assert.ok(c.some(x=>x.label==='group'&&x.members.length===4));
  const a=landmarkPose(L[0],0),b=landmarkPose(L[0],14);
  assert.ok(Math.hypot(a.position[0]-b.position[0],a.position[1]-b.position[1],a.position[2]-b.position[2])<6);
  assert.deepEqual(a.target,[8,1,0]);
});

test('VF1: subject size in frame', () => {
  const pose={position:[0,1.6,8],target:[0,1,0],fov:45} as const;
  assert.ok(subjectFraction(pose as never,16/9,[0,0,0],1.75)>.15);
  assert.ok(subjectFraction(pose as never,16/9,[0,0,-300],1.75)<.045);
  assert.equal(subjectFraction(pose as never,16/9,[0,0,30],1.75),0);
});

test('VF1 director: one long-running scene alternates with a wide town view', () => {
  const d=new WorldDirector(),g=(t:number):DirectorInput=>({bodies:[body('a',0,0,'dance'),body('b',1,0,'sit'),body('c',2,1,'sit'),body('d',0,2,'idle')],speaking:new Map(),now:t,landmarks:L});
  const keys=run(d,g,0,120);
  const subjects=keys.filter(k=>!k.startsWith('landmark:')).length,towns=keys.filter(k=>k.startsWith('landmark:')).length;
  assert.ok(subjects>=2&&towns>=3,keys.join());
});

test('VF5 director: sleepers and idle crowds are not a show; the tour runs', () => {
  const d=new WorldDirector(),night=(t:number):DirectorInput=>({bodies:[body('a',0,0,'sleep'),body('b',1,0,'lie'),body('c',2,0,'sleep'),body('d',1,1,'idle'),body('e',0,1,'sit')],speaking:new Map(),now:t,landmarks:L});
  assert.ok(run(d,night,0,60).every(k=>k.startsWith('landmark:')),'only the town');
});

test('DIRECTOR2: games, paired gestures, rides and arrivals are events; a fresh one is framed within 10 s', () => {
  const c=candidates({bodies:[...joined('round',body('a',0,0,'play-game'),body('b',10,0,'play-game'),body('b2',5,5,'play-game')),...joined('hug',body('c',30,0,'hug'),body('d',30.5,0,'hug')),body('e',60,0,'sit',12),{id:'f',p:[80,0,0],activity:'idle',riding:true}],speaking:new Map(),now:0,landmarks:L});
  const key=(k:string)=>c.find(x=>x.key.startsWith(k));
  assert.deepEqual(key('game:round')?.members,['a','b','b2']);
  assert.ok(key('pair:hug')?.twoShot&&!key('soul:c')&&!key('soul:a'));
  assert.ok(key('ride:f'));
  // a long conversation is on; a hug starts at 60 s, a stranger arrives at 90 s: each is framed within 10 s
  const d=new WorldDirector(),sp=(t:number)=>new Map([['a',{thread:'t',at:t-1}],['b',{thread:'t',at:t-3}]]);
  const scene=(t:number):DirectorInput=>({bodies:[body('a',0,0),body('b',1,0),...(t>=60&&t<65?joined('hug',body('c',20,0,'hug'),body('d',20.5,0,'hug')):[body('c',20,0),body('d',25,0)]),...(t>=90?[body('z',40,0,'walk')]:[])],speaking:sp(t),now:t,landmarks:L});
  const at:Record<number,string>={};for(let t=0;t<120;t+=.25)at[t]=d.choose(scene(t))?.key??'';
  const within=(t0:number,p:string)=>Object.entries(at).some(([t,k])=>+t>=t0&&+t<=t0+10&&k.startsWith(p));
  assert.ok(within(60,'pair:hug'),'hug');assert.ok(within(90,'arrival:z'),'arrival');
});

test('DIRECTOR2: at most one cut per MIN_CUT seconds, and no town view while a conversation is the only thing on', () => {
  const d=new WorldDirector();let last=-Infinity,prev='';const towns:number[]=[];
  for(let t=0;t<300;t+=.25){
    const k=Math.floor(t/4)%4,acts=['hug','play-game','read','dance'],two=(j:number,...bs:ReturnType<typeof body>[])=>acts[j]==='read'?bs:joined(acts[j]+bs[0].id,...bs);
    const bodies=[...two(k,body('a',0,0,acts[k]),body('b',.5,0,acts[k])),...two((k+1)%4,body('c',30,0,acts[(k+1)%4]),body('d',30.5,0,acts[(k+1)%4])),...(Math.floor(t/7)%2?[body('n'+Math.floor(t/14),50,0,'walk')]:[])];
    const key=d.choose({bodies,speaking:new Map(),now:t,landmarks:L})?.key??'';
    if(key!==prev){if(prev)assert.ok(t-last>=MIN_CUT,`cut at ${t} after ${last}`);last=t;prev=key;}
  }
  const c=new WorldDirector(),conv=(t:number):DirectorInput=>({bodies:[body('a',0,0),body('b',1,0)],speaking:new Map([['a',{thread:'t',at:t}],['b',{thread:'t',at:t-2}]]),now:t,landmarks:L});
  for(let t=0;t<200;t+=.25){const key=c.choose(conv(t))?.key??'';if(t>20)towns.push(key.startsWith('landmark:')?1:0);}
  assert.equal(towns.reduce((a,b)=>a+b,0),0);
});

test('DIRECTOR2: two Souls who are talking high-five (2.5 s): the gesture gets its own shot at its start, held MIN_CUT', () => {
  const d=new WorldDirector(),sp=(t:number)=>new Map([['a',{thread:'t',at:t-1}],['b',{thread:'t',at:t-3}]]);
  const g=(t:number)=>t>=40&&t<42.5?'high-five':'idle';
  const scene=(t:number):DirectorInput=>({bodies:t>=40&&t<42.5?joined('five',body('a',0,0,g(t)),body('b',1,0,g(t))):[body('a',0,0),body('b',1,0)],speaking:sp(t),now:t,landmarks:L});
  const at:[number,string][]=[];for(let t=0;t<70;t+=.25)at.push([t,d.choose(scene(t))?.key??'']);
  const first=at.find(([t,k])=>t>=40&&k==='pair:five');
  assert.ok(first&&first[0]<=40.5,'framed on its start event');
  const cuts=at.filter(([,k],i)=>i&&k!==at[i-1][1]).map(([t])=>t);
  assert.ok(cuts.every((t,i)=>!i||t-cuts[i-1]>=MIN_CUT),'no cut pair under MIN_CUT: '+cuts.join(','));
});

test('DIRECTOR2: a paired gesture that starts just after a cut still gets its pair shot once the cut window opens, held MIN_CUT', () => {
  for (const [ga, gb, key, len] of [['high-five','high-five','pair:x',2.5],['hug','hug','pair:x',5],['own-act:3','own-act:3','pair:x',3.5],['give','take','pair:x',2.5]] as const) {
    const d=new WorldDirector();let gs=Infinity,prev='';
    const scene=(t:number):DirectorInput=>({bodies:[...(t>=gs&&t<gs+len?joined('x',body('a',0,0,ga),body('b',.8,0,gb)):[body('a',0,0),body('b',.8,0)]),body('c',30,0,'paint'),body('e',-30,10,'read')],speaking:new Map(),now:t,landmarks:L});
    const at:[number,string][]=[];
    for(let t=0;t<120;t+=.25){const k=d.choose(scene(t))?.key??'';if(t>=30&&gs===Infinity&&prev&&k!==prev)gs=t+1;prev=k;at.push([t,k]);}
    assert.ok(Number.isFinite(gs),'a cut after 30 s');
    const first=at.find(([t,k])=>t>=gs&&k===key);
    assert.ok(first&&first[0]-gs<=MIN_CUT,`${key} framed ${first?first[0]-gs:'never'} s after its start`);
    const cuts=at.filter(([,k],i)=>i&&k!==at[i-1][1]).map(([t])=>t);
    assert.ok(cuts.every((t,i)=>!i||t-cuts[i-1]>=MIN_CUT),'no cut pair under MIN_CUT: '+cuts.join(','));
  }
});

// #2202: the cut order is a seeded weighted shuffle by eventfulness and novelty.
const busy=(t:number):DirectorInput=>({bodies:[body('a',0,0,'read'),body('b',40,0,'paint'),body('c',80,0,'dance'),body('d',0,40,'eat'),body('e',40,40,'garden')],speaking:new Map(),now:t,landmarks:L});
const order=(seed:number,input:(t:number)=>DirectorInput,to=300)=>{const d=new WorldDirector(seed);const seen:[number,string][]=[];for(let t=0;t<to;t+=.25){const k=d.choose(input(t))?.key??'none';if(seen.at(-1)?.[1]!==k)seen.push([t,k]);}return seen;};

test('#2202 shuffle: the same world state gives different cut orders across page loads (seeds), the same order for one seed', () => {
  const subjects=(s:number)=>order(s,busy).map(([,k])=>k).filter(k=>!k.startsWith('landmark:')).join();
  assert.equal(subjects(7),subjects(7),'one seed is reproducible');
  const orders=new Set([1,2,3,4,5,6,7,8].map(subjects));
  assert.ok(orders.size>=5,`${orders.size} distinct orders of 8: ${[...orders].join(' | ')}`);
  const firsts=new Set([1,2,3,4,5,6,7,8].map(s=>subjects(s).split(',')[0]));
  assert.ok(firsts.size>=3,'the first subject varies too: '+[...firsts].join());
});

test('#2202 weights: a conversation and a fresh event still come first, whatever the seed', () => {
  const scene=(t:number):DirectorInput=>({...busy(t),bodies:[...busy(t).bodies,body('p',-40,0),body('q',-39,0)],speaking:new Map([['p',{thread:'t',at:t-1}],['q',{thread:'t',at:t-3}]])});
  for(let s=1;s<=20;s++){const first=order(s,scene,30).map(([,k])=>k).find(k=>!k.startsWith('landmark:'));assert.equal(first,'conversation:t',`seed ${s}`);}
  const d=new WorldDirector(3),c=candidates(busy(0)).find(x=>x.key==='soul:a')!;
  const speaking={...busy(0),speaking:new Map([['a',{thread:'x',at:-2}]])};
  assert.equal(d.eventfulness(c,speaking,6)-d.eventfulness(c,busy(0),6),2,'speech in the last 10 s adds 2');
  const crowd=(n:number):DirectorInput=>({bodies:Array.from({length:n},(_,i)=>body('g'+i,i,0,'sit')),speaking:new Map(),now:0,landmarks:[]});
  const g=(n:number)=>{const x=crowd(n),c=candidates(x).find(k=>k.label==='group')!;return d.eventfulness(c,x,c.score)-c.score;};
  assert.equal(g(5)-g(4),.5,'each active member beyond two adds 0.5');
});

test('#2202 recency: a subject, place and type just shown weigh less; no subject twice within 90 s while others are on', () => {
  const d=new WorldDirector(1),x=busy(0),c=candidates(x).find(k=>k.key==='soul:a')!;
  const fresh=d.priority(c,x,6);
  for(let t=0;t<30;t+=.25)d.choose(busy(t));
  const shown=d.current?.kind==='subjects'?d.current:null;assert.ok(shown,'a subject is on');
  const again=candidates(busy(30)).find(k=>k.key===shown!.key)!;
  assert.ok(d.priority(again,busy(30),6)<.45*fresh,'just shown: subject, place and type penalties');
  for(let s=1;s<=10;s++){
    const last=new Map<string,number>();
    for(const [t,k] of order(s,busy,400)){if(k.startsWith('landmark:'))continue;const p=last.get(k);assert.ok(p===undefined||t-p>=90,`seed ${s}: ${k} again after ${p===undefined?0:t-p} s`);last.set(k,t);}
  }
});

test('#2202 fallback: with nothing eventful on, the town views are a plain shuffle, never one of the last half again', () => {
  const many:Landmark[]=['a','b','c','d','e','f','g','h'].map((id,i)=>({id,label:id,p:[i*50,20,30],target:[i*50,1,0]}));
  const walkers=(t:number):DirectorInput=>({bodies:[body('w',500+t,500,'walk')],speaking:new Map(),now:t,landmarks:many});
  // (#7048: the walker is near no view, so the first choice is the walker; the shuffle is what follows)
  const views=(s:number)=>{const v=order(s,walkers,400).map(([,k])=>k);assert.equal(v[0],'soul:w');return v.slice(1);};
  const all=[1,2,3,4,5,6].map(views);
  for(const v of all){assert.ok(v.every(k=>k.startsWith('landmark:')),v.join());for(let i=1;i<v.length;i++)assert.ok(!v.slice(Math.max(0,i-4),i).includes(v[i]),'none of the last half again: '+v.join());}
  assert.ok(new Set(all.map(v=>v.join())).size>=5,'different orders per page load');
});

// Inferred circles have continuity only between adjacent decisions, never semantic thread authority.
const listeners=(ids:string[],x=0)=>ids.map((id,i)=>body(id,x+i%2,i>>1,'listen'));
const listenInput=(now:number,bodies:ReturnType<typeof body>[]):DirectorInput=>({now,bodies,speaking:new Map(),landmarks:[],arrivals:new Map()});
const talkState=(d:WorldDirector)=>d as unknown as {
  talkScenes:{id:string;rawKey:string;members:string[]}[]; talkRaw:Map<string,string>; nextTalkScene:number;
  talkBanned:Map<string,number>; talkCooling:Map<string,number>; banned:Map<string,number>; cooling:Map<string,number>;
  noise:Map<string,number>; heldTalk:{id:string;rawKey:string}|null; lastCut:number;
};

test('inferred circles: anchor departure, join, focus and membership update without a fresh shot age',()=>{
  const d=new WorldDirector(1),base=listeners(['a','b','c']);
  const first=d.choose(listenInput(0,base))!;
  d.choose(listenInput(8,listeners(['a','b','c','d'])));
  const c=d.choose(listenInput(12,listeners(['b','c','d'])))!;
  assert.equal(c.key,first.key);assert.equal(d.since,0);assert.equal(talkState(d).lastCut,0);
  assert.ok(c.kind==='subjects');assert.deepEqual(c.members,['b','c','d']);assert.equal(c.focus,'b');
  d.choose(listenInput(13,[...listeners(['b','c','d']),body('passer',.5,.5,'walk')]));
  assert.equal(d.current?.key,first.key);
  const explicit=new WorldDirector(1),thread=(t:number,ids:string[]):DirectorInput=>({...listenInput(t,listeners(ids)),speaking:new Map(ids.map(id=>[id,{thread:'real-thread',at:t}]))});
  explicit.choose(thread(0,['a','b','c','d']));assert.equal(explicit.choose(thread(12,['b','c','d']))?.key,'conversation:real-thread');assert.equal(explicit.since,0);
});

test('inferred circles: split, merge, one-member overlap and reused anchor cannot inherit ambiguous identity',()=>{
  const d=new WorldDirector(1);d.choose(listenInput(0,listeners(['a','b','c','d'])));const old=talkState(d).talkScenes[0].id;
  d.choose(listenInput(12,[...listeners(['a','b'],-10),...listeners(['c','d'],10)]));
  const children=talkState(d).talkScenes.map(s=>s.id);assert.equal(children.length,2);assert.ok(children.every(id=>id!==old));
  d.choose(listenInput(20,listeners(['a','b','c','d'])));assert.ok(!children.includes(talkState(d).talkScenes[0].id));
  const before=talkState(d).talkScenes[0].id;d.choose(listenInput(28,listeners(['d','e'])));assert.notEqual(talkState(d).talkScenes[0].id,before);
  const collision=new WorldDirector(1);collision.choose(listenInput(0,listeners(['a','b','c'])));const continued=collision.current!.key;
  collision.choose(listenInput(12,[...listeners(['a','x'],30),...listeners(['b','c'])]));
  const scenes=talkState(collision).talkScenes;
  assert.equal(scenes.find(s=>s.members.includes('b'))?.id,continued);
  assert.notEqual(scenes.find(s=>s.members.includes('a'))?.id,continued);
});

test('inferred circles: unselected identities and refusal/cooling survive reselect and retirement on unchanged deadlines',()=>{
  const d=new WorldDirector(1),bs=[...listeners(['a','b']),...listeners(['c','d'],30)];
  d.choose(listenInput(0,bs));const original=talkState(d).talkScenes.map(s=>s.id),selected=d.current!.key;
  d.reject(selected,1);d.choose(listenInput(1.25,bs));assert.notEqual(d.current?.key,selected);
  assert.deepEqual(talkState(d).talkScenes.map(s=>s.id),original);
  assert.equal(talkState(d).banned.get(selected),41);
  // Cooling follows the same policy clock, including an unselected present scene.
  talkState(d).cooling.set(selected,31);
  d.choose(listenInput(2,[]));assert.equal(talkState(d).talkBanned.get('talk:a'),selected===original[0]?41:undefined);
  const raw=selected===original[0]?'talk:a':'talk:c';assert.equal(talkState(d).talkBanned.get(raw),41);assert.equal(talkState(d).talkCooling.get(raw),31);
  d.choose(listenInput(3,bs));const reborn=talkState(d).talkScenes.find(s=>s.rawKey===raw)!;assert.notEqual(reborn.id,selected);assert.notEqual(d.current?.key,reborn.id);
  assert.equal(talkState(d).talkBanned.get(raw),41,'no deadline renewal');
  d.choose(listenInput(31,bs));assert.equal(talkState(d).talkCooling.size,0);assert.equal(talkState(d).talkBanned.get(raw),41);
  d.choose(listenInput(41,bs));assert.equal(talkState(d).talkBanned.size,0);
});

test('inferred circles: missing held choice can be rejected late; raw aliases never collide with opaque identities',()=>{
  const d=new WorldDirector(1);d.choose(listenInput(0,listeners(['a','b'])));const key=d.current!.key;
  d.choose(listenInput(.25,[]));assert.equal(d.current?.key,key);assert.equal(talkState(d).talkScenes.length,0);
  d.reject(key,.5);assert.equal(talkState(d).talkBanned.get('talk:a'),40.5);
  d.choose(listenInput(.75,listeners(['a','b'])));assert.notEqual(d.current?.key,talkState(d).talkScenes[0].id);
  assert.equal(talkState(d).talkBanned.get('talk:a'),40.5);
  d.choose(listenInput(40.5,listeners(['a','b'])));assert.equal(d.current?.key,talkState(d).talkScenes[0].id);
  const n=new WorldDirector(1);n.choose(listenInput(0,listeners(['a','b'])));const opaque=n.current!.key;
  n.reject(opaque,1);n.choose(listenInput(2,[]));
  // Raw talk:scene:1 is a different circle, not a refusal of opaque talk:scene:1.
  const c=n.choose(listenInput(8,listeners(['scene:1','z'])))!;assert.ok(c.key.startsWith('talk:'));assert.notEqual(c.key,opaque);
  assert.equal(talkState(n).talkBanned.has('talk:scene:1'),false);
  n.reset();assert.equal(talkState(n).talkScenes.length,0);assert.equal(talkState(n).talkBanned.size,0);assert.equal(talkState(n).talkCooling.size,0);assert.equal(talkState(n).heldTalk,null);assert.equal(talkState(n).nextTalkScene,0);
});

test('inferred circles: activity loss expires identity and retired noise; current state stays proportional to present circles',()=>{
  const d=new WorldDirector(1);d.choose(listenInput(0,listeners(['a','b'])));const first=d.current!.key;
  d.choose(listenInput(8,[body('a',0,0),body('b',1,0)]));assert.equal(talkState(d).talkScenes.length,0);assert.equal(talkState(d).noise.has(first),false);
  d.choose(listenInput(16,listeners(['a','b'])));assert.notEqual(d.current?.key,first);
  for(let i=0;i<200;i++){
    d.choose(listenInput(20+i*.25,[...listeners(['a','b']),...listeners(['x'+i,'y'+i],30)]));
    const s=talkState(d);assert.equal(s.talkScenes.length,2);assert.equal(s.talkRaw.size,2);
    assert.ok([...s.noise.keys()].filter(k=>k.startsWith('talk:')).every(k=>s.talkRaw.has(k)));
  }
});

test('inferred-circle continuity reaches the unchanged live Broadcast consumer',async()=>{
  const w=new WorldBroadcast(fakeStage());await loaded();const scene={bounds:[-100,-100,100,100],levels:[{id:0,y:0,label:'ground'}],surfaces:[],obstacles:[],links:[]};
  const state=w as unknown as {choice:{key:string;members:string[]};picker:WorldDirector};
  let key='';
  for(let i=0;i<=495;i++){
    const t=i/60,bs=listeners(t<8?['a','b','c']:['b','c']);
    const frame=Object.fromEntries(bs.map(b=>[b.id,{...b,yaw:0,state:{}}])),records=Object.fromEntries(bs.map(b=>[b.id,{id:b.id,kind:'human'}]));
    w.sample(frame as never,records as never,scene as never,i,1/60,390/844,t,1/60,[]);
    if(i===479)key=state.choice.key;
    if(i>=480){assert.equal(state.choice.key,key);assert.equal(state.picker.since,0);assert.deepEqual(state.choice.members,['b','c']);}
  }
  w.reset();assert.equal(talkState(state.picker).talkScenes.length,0,'existing seek/epoch reset also clears continuity');
});

test('inferred circles: reappeared raw refusal becomes identity policy before another anchor leaves',()=>{
  for(const policy of ['banned','cooling'] as const){
    const d=new WorldDirector(1);d.choose(listenInput(0,listeners(['a','b','c'])));const old=d.current!.key;
    if(policy==='banned')d.reject(old,1);else talkState(d).cooling.set(old,31);
    const deadline=policy==='banned'?41:31;
    d.choose(listenInput(2,[]));d.choose(listenInput(8,listeners(['a','b','c'])));
    const reborn=talkState(d).talkScenes[0].id;assert.notEqual(reborn,old);assert.equal(talkState(d)[policy].get(reborn),deadline);
    d.choose(listenInput(9,listeners(['b','c'])));assert.equal(talkState(d).talkScenes[0].id,reborn);assert.equal(talkState(d)[policy].get(reborn),deadline);
    if(policy==='banned')assert.notEqual(d.current?.key,reborn);
    d.choose(listenInput(deadline,listeners(['b','c'])));assert.equal(talkState(d)[policy].has(reborn),false);
  }
});


test('inferred circles: a raw name matching the NEXT opaque ID does not ban a different circle',()=>{
  const d=new WorldDirector(1);d.choose(listenInput(0,listeners(['scene:2','z'])));d.reject(d.current!.key,1);
  d.choose(listenInput(2,[]));assert.equal(talkState(d).talkBanned.get('talk:scene:2'),41);
  const c=d.choose(listenInput(8,listeners(['a','b'])))!;assert.equal(c.key,'talk:scene:2');
  assert.equal(talkState(d).banned.has(c.key),false,'raw alias is not an opaque key refusal');
});

test('inferred circles: same-decision replacement inherits retiring refusal before anchor churn',()=>{
  for(const policy of ['banned','cooling'] as const){
    const d=new WorldDirector(1);d.choose(listenInput(0,listeners(['a','b'])));const old=d.current!.key;
    if(policy==='banned')d.reject(old,1);else talkState(d).cooling.set(old,31);
    d.choose(listenInput(8,listeners(['a','c','d'])));const replacement=talkState(d).talkScenes[0].id;
    assert.notEqual(replacement,old);assert.equal(talkState(d)[policy].get(replacement),policy==='banned'?41:31);
    d.choose(listenInput(9,listeners(['c','d'])));assert.equal(talkState(d).talkScenes[0].id,replacement);
    assert.equal(talkState(d)[policy].get(replacement),policy==='banned'?41:31);
    if(policy==='banned')assert.notEqual(d.current?.key,replacement);
  }
});

test('inferred-circle policy transitions: split/merge inherit only matching raw deadlines, MAX never renews',()=>{
  for(const policy of ['banned','cooling'] as const){
    const d=new WorldDirector(1);d.choose(listenInput(0,listeners(['a','b','c','d'])));const old=d.current!.key;
    talkState(d)[policy].set(old,30);
    const aliases=policy==='banned'?talkState(d).talkBanned:talkState(d).talkCooling;aliases.set('talk:a',35);
    d.choose(listenInput(8,[...listeners(['a','b'],-10),...listeners(['c','d'],10)]));
    const split=talkState(d).talkScenes;assert.ok(split.every(s=>s.id!==old));
    assert.equal(talkState(d)[policy].get(split.find(s=>s.rawKey==='talk:a')!.id),35);
    assert.equal(talkState(d)[policy].has(split.find(s=>s.rawKey==='talk:c')!.id),false);
    d.choose(listenInput(16,listeners(['a','b','c','d'])));const merged=talkState(d).talkScenes[0];
    assert.ok(!split.some(s=>s.id===merged.id));assert.equal(talkState(d)[policy].get(merged.id),35);
    d.choose(listenInput(20,listeners(['b','c','d'])));assert.equal(talkState(d).talkScenes[0].id,merged.id);assert.equal(talkState(d)[policy].get(merged.id),35);
    d.choose(listenInput(35,listeners(['b','c','d'])));assert.equal(talkState(d)[policy].has(merged.id),false);assert.equal(aliases.size,0);
  }
});

// #5182: at night the first shot is the Souls or a view with a Soul near, never a dark empty view.
const L3:Landmark[]=[...L,{id:'pond',label:'Pond',p:[-40,15,-40],target:[-60,1,-60]}];
const nightTown=(daylight?:number|null)=>(t:number):DirectorInput=>({bodies:[body('m',72+t*.1,30,'walk'),body('w',-20,50+t,'walk')],speaking:new Map(),now:t,landmarks:L3,daylight});

test('#5182 A1: at night the first choice is a subject or the view with a Soul near, never an empty landmarks[0]', () => {
  for(let seed=1;seed<=20;seed++){
    const d=new WorldDirector(seed),first=d.choose(nightTown(.05)(0))?.key??'none';
    assert.ok(first==='landmark:market'||first.startsWith('soul:'),`seed ${seed}: ${first}`);
    const keys=run(d,nightTown(.05),0,60);
    assert.ok(!keys.includes('landmark:commons')&&!keys.includes('landmark:pond'),`seed ${seed}: at night only the view with a Soul near: ${keys.join()}`);
  }
  const busy=new WorldDirector(1),input=(t:number):DirectorInput=>({...nightTown(.1)(t),bodies:[body('m',72,30,'walk'),body('reader',-20,50,'read')]});
  assert.equal(busy.choose(input(0))?.key,'soul:reader','no opening hold at night: a busy Soul at once');
});

test('#5182 A2: at night with walkers only and no view near a Soul, the first choice is a subject, then the ordinary rules', () => {
  const far=(t:number):DirectorInput=>({bodies:[body('a',-20,50+t,'walk'),body('b',120,-90,'walk')],speaking:new Map(),now:t,landmarks:L3,daylight:.05});
  for(let seed=1;seed<=10;seed++){
    const d=new WorldDirector(seed);
    assert.ok(d.choose(far(0))?.key.startsWith('soul:'),`seed ${seed}`);
  }
  const d=new WorldDirector(1);d.choose(far(0));
  const keys=run(d,far,.25,60);
  assert.ok(keys.some(k=>k.startsWith('landmark:')),'the first choice only: after it the town tour runs as before: '+keys.join());
  const empty=new WorldDirector(1);
  assert.equal(empty.choose({bodies:[],speaking:new Map(),now:0,landmarks:L3,daylight:.05})?.key,'landmark:commons','a world with no Souls is unchanged');
  const none=new WorldDirector(1);
  assert.ok(none.choose({...far(0),landmarks:[]})?.key.startsWith('soul:'),'a world with no views is unchanged');
});

test('#5182 A3: by day, and with daylight not given, the opening is landmarks[0] for 7 s as before', () => {
  // (#7048: with an awake Soul near the opening view; with none near, the first choice is a Soul)
  const near=(daylight?:number|null)=>(t:number):DirectorInput=>({...nightTown(daylight)(t),bodies:[...nightTown(daylight)(t).bodies,body('c',10,5,'idle')]});
  for(const daylight of [.8,.2,null,undefined]){
    const d=new WorldDirector(1);
    assert.deepEqual(run(d,near(daylight),0,7),['landmark:commons'],`daylight ${daylight}`);
  }
});

// #7048: Eden opened Live, "1 Soul awake", on an empty town view: an idle Soul far from the opening view never took the camera.
test('#7048: by day, Souls awake and none near the opening view: the first choice is a Soul at once, idle included', () => {
  const lone=(t:number):DirectorInput=>({bodies:[body('s',-120,90,'idle')],speaking:new Map(),now:t,landmarks:L3,daylight:.8});
  for(let seed=1;seed<=10;seed++){
    const d=new WorldDirector(seed,{cast:true});
    assert.equal(d.choose(lone(0))?.key,'soul:s',`seed ${seed}: no empty opening view`);
    assert.deepEqual(run(d,lone,.25,MIN_HOLD),['soul:s'],`seed ${seed}: held, not cut back to the town`);
  }
  const phone=new WorldDirector(1);phone.openingShown=true;
  assert.equal(phone.choose(lone(0))?.key,'soul:s','the phone, whose card lifted over the opening view, the same');
  // (#11099: only sleepers used to open on the empty view; with nobody awake they are who there is, so one of them opens)
  const sleepers=new WorldDirector(1),asleep=(t:number):DirectorInput=>({...lone(t),bodies:[body('a',-120,90,'sleep'),body('b',-121,90,'sleep')],asleep:new Set(['a','b'])});
  assert.match(run(sleepers,asleep,0,7).join(),/^soul:[ab]$/,'only sleepers: one of them');
  const swimmer=new WorldDirector(1),swim=(t:number):DirectorInput=>({...lone(t),bodies:[body('s',-120,90,'swim',-2)]});
  assert.deepEqual(run(swimmer,swim,0,7),['landmark:commons'],'only a swimmer in the water: the opening as before');
  const by=new WorldDirector(1),near=(t:number):DirectorInput=>({...lone(t),bodies:[body('s',10,5,'idle')]});
  assert.deepEqual(run(by,near,0,7),['landmark:commons'],'an awake Soul near the opening view: the opening as before');
});

// #11377: a page that has stood on its world's heart with nobody awake goes on to other views before a sleeper has a turn.
test('#11377: after the opening on the heart, everybody asleep: two views first, then a sleeper now and then; somebody awake far off: them at once', () => {
  for(const daylight of [.8,.05])for(let seed=1;seed<=10;seed++){
    const all=[body('a',-120,90,'sleep'),body('b',-140,60,'sleep')],by=(bodies:DirectorInput['bodies'])=>(t:number):DirectorInput=>({bodies,speaking:new Map(),now:t,landmarks:L3,daylight,asleep:new Set(['a','b'])});
    const d=new WorldDirector(seed,{cast:true});d.openingShown=true;let slept=Infinity;for(let t=0;t<120;t+=.25)if(d.choose(by(all)(t))?.key.startsWith('soul:')){slept=t;break;}
    assert.ok(slept>=28&&slept<56,`seed ${seed}, daylight ${daylight}: a sleeper after ${slept} s`);
    const up=new WorldDirector(seed,{cast:true});up.openingShown=true;assert.equal(up.choose(by([...all,body('up',-60,130,'dance')])(0))?.key,'soul:up');
  }
});

// #12020: live, Broadcast opened on a Soul who stood there labelled "Asleep" while three others were awake.
test('#12020: while anybody is awake no Soul the world calls asleep is shown alone, also one who stands; a world with no view shows somebody all the same', () => {
  const stands=[body('z1',-160,60,'idle'),body('z2',200,-90,'idle'),body('z3',150,150,'idle')],up=body('up',-120,90,'idle'),asleep=new Set(['z1','z2','z3']);
  const by=(bodies:DirectorInput['bodies'],landmarks=L3,daylight=.8)=>(t:number):DirectorInput=>({bodies,speaking:new Map(),now:t,landmarks,daylight,asleep});
  for(const daylight of [.8,.05])for(const stories of [false,true])for(let seed=1;seed<=20;seed++){
    const say=`seed ${seed}, daylight ${daylight}, stories ${stories}`,keys=run(new WorldDirector(seed,{cast:true,stories}),t=>({...by([...stands,up],L3,daylight)(t),...(stories?{stories:[]}:{})}),0,120);
    assert.equal(keys[0],'soul:up',say);assert.ok(!keys.some(k=>/^soul:z/.test(k)),say+': '+keys);
  }
  // one asleep beside the first view is nobody to open an empty town for
  const beside=new WorldDirector(1,{cast:true});assert.equal(beside.choose(by([body('z1',10,5,'idle'),up])(0))?.key,'soul:up');
  // whoever falls asleep on screen is not cut away from before the shot's least time
  const d=new WorldDirector(1,{cast:true}),both=[up,body('z1',-60,130,'idle')],first=(t:number):DirectorInput=>({...by(both)(t),asleep:new Set()});const on=d.choose(first(0))!.key;
  for(let t=.25;t<MIN_HOLD;t+=.25)assert.equal(d.choose({...first(t),asleep:t<1?new Set():new Set([on.slice(5)])})?.key,on,`${t} s`);
  assert.ok(new WorldDirector(1).choose(by([...stands,up],[])(0)),'no view: somebody');
});

// #12020: 45 s and more into a shot of somebody at work, the view that came was only a wish: the tour showed an empty house instead.
test('#12020: every view that comes while somebody is at something is itself on screen, also one far from them', () => {
  let views=0;
  for(let seed=1;seed<=10;seed++){
    const d=new WorldDirector(seed,{cast:true});let last:unknown=null;
    for(let t=0;t<240;t+=.25){const c=d.choose({bodies:[body('w',-120,90,'cook'),body('i',-118,91,'idle')],speaking:new Map(),now:t,landmarks:L3,daylight:.8,asleep:new Set()});
      if(t>20&&c?.kind==='landmark'&&c!==last){views++;assert.equal(c.near,true,`seed ${seed}, ${t} s: ${c.key}`);}last=c;}
  }
  assert.ok(views>=10,'views looked at: '+views);
});

// #11099: the page took most sleepers for awake; told the truth, Broadcast showed nobody by day in a world asleep.
test('#11099: by day, everybody asleep: a sleeper first and again now and then, never one in the water; somebody awake: as before', () => {
  const far=[body('a',-120,90,'sleep'),body('b',-140,60,'sleep'),body('c',-90,120,'lie')],floater={...body('f',-70,-70,'idle',-2),inWater:true},all=['a','b','c','f'];
  // (who sleeps is the world's word, not what the body does: one afloat is drawn "idle", one on a chair "sit", one awake in a bed "lie")
  const by=(bodies:DirectorInput['bodies'],asleep:string[]|null=all)=>(t:number):DirectorInput=>({bodies,speaking:new Map(),now:t,landmarks:L3,daylight:.8,...(asleep?{asleep:new Set(asleep)}:{})});
  for(const stories of [false,true])for(let seed=1;seed<=10;seed++){
    const say='seed '+seed+(stories?', stories':''),make=()=>new WorldDirector(seed,{cast:true,stories}),told=(f:(t:number)=>DirectorInput)=>stories?(t:number)=>({...f(t),stories:[]}):f;
    const keys=run(make(),told(by([...far,floater])),0,120),souls=keys.filter(k=>k.startsWith('soul:'));
    assert.ok(keys[0].startsWith('soul:'),say+': '+keys);assert.ok(souls.length>=2&&new Set(souls).size>=2,say+': again, and another: '+keys);
    assert.ok(!keys.includes('soul:f'),say+': none in the water: '+keys);assert.ok(keys.filter(k=>k.startsWith('landmark:')).length>=souls.length,say+': between the views: '+keys);
    // only one in the water: the views alone
    assert.ok(run(make(),told(by([floater])),0,120).every(k=>k.startsWith('landmark:')),say);
    // one awake among them: that one first, and no sleeper's turn
    const one=run(make(),told(by([...far,body('up',-60,130,'idle')])),0,120);assert.equal(one[0],'soul:up',say+': '+one);assert.ok(!one.some(k=>/^soul:[abc]$/.test(k)),say+': '+one);
  }
  const views=(keys:string[],say:string)=>assert.ok(keys.every(k=>k.startsWith('landmark:')),say+': '+keys);
  for(let seed=1;seed<=10;seed++){
    const of=(f:(t:number)=>DirectorInput,to=120)=>run(new WorldDirector(seed,{cast:true}),f,0,to);
    // one asleep on a chair counts, and has its turn as the others do
    const chair=of(by([body('s',-60,130,'sit'),far[0]],['s','a']));assert.match(chair[0],/^soul:/);assert.ok(chair.includes('soul:s')&&chair.includes('soul:a'),chair.join());
    // one lying awake in a bed among sleepers, and nobody's word known: somebody is awake, so the town as before
    views(of(by(far,['a','b'])),'c lies awake');views(of(by(far,null)),'no word');views(of(by(far,[])),'nobody named');
  }
  // one of them wakes, or one who slept unseen gets up, during a sleeper's turn: the camera goes to them as soon as a cut may come
  const d=new WorldDirector(1,{cast:true}),on=run(d,by(far),0,2)[0].slice(5),up=far.find(b=>b.id!==on)!,stirs=(t:number)=>by(far.map(b=>b===up?{...b,activity:'walk',p:[b.p[0]+t,0,b.p[2]]}:b),all.filter(k=>k!==up.id))(t);
  assert.deepEqual(run(d,stirs,2,MIN_CUT-.5),['soul:'+on],'not before a cut may come');assert.equal(run(d,stirs,MIN_CUT-.5,MIN_CUT+.5).at(-1),'soul:'+up.id);
  // the one on screen wakes: it stays on screen
  const e=new WorldDirector(1,{cast:true}),self=run(e,by(far),0,8)[0];assert.deepEqual(run(e,by(far.map(b=>'soul:'+b.id===self?{...b,activity:'idle'}:b),all.filter(k=>'soul:'+k!==self)),8,16),[self]);
});

// #12119: a quiet night: Broadcast went by turns between a sleeper and a dark view.
test('#12119: by night, everybody asleep: the lit sights, all of them; a sleeper seldom and briefly, never two in a row; somebody awake comes first', () => {
  const lit=Array.from({length:7},(_,k)=>({id:'lit'+k,label:'Lit place',p:[k*60,8,20] as const,target:[k*60,2,0] as const,rank:0})),dark=[{id:'dark',label:'Hall',p:[-100,8,20] as const,target:[-100,2,0] as const,rank:1}];
  const sleepers=[body('a',-120,90,'sleep'),body('b',-102,3,'sleep'),body('c',185,3,'sleep')],all=['a','b','c'];
  const by=(landmarks:DirectorInput['landmarks'],bodies=sleepers)=>(t:number):DirectorInput=>({bodies,speaking:new Map(),now:t,landmarks,daylight:.05,asleep:new Set(all)});
  for(let seed=1;seed<=20;seed++){
    const d=new WorldDirector(seed,{cast:true}),shots:{key:string;at:number}[]=[];let slept=0;
    for(let t=0;t<600;t+=.25){const c=d.choose(by([...dark,...lit])(t));if(c&&shots.at(-1)?.key!==c.key)shots.push({key:c.key,at:t});if(c?.key.startsWith('soul:'))slept+=.25;}
    const keys=shots.map(s=>s.key),say='seed '+seed+': '+keys.join(' ');
    assert.ok(slept>0&&slept<600*.15,slept+' s of sleepers, '+say);assert.ok(new Set(keys.filter(k=>k.startsWith('soul:'))).size>=2,say);
    shots.forEach((s,k)=>{if(s.key.startsWith('soul:'))assert.ok(!shots[k+1]?.key.startsWith('soul:')&&(shots[k+1]?.at??600)-s.at<=10,say);});
    assert.equal(new Set(keys.filter(k=>k.startsWith('landmark:lit'))).size,7,say);assert.ok(!keys.slice(1).includes('landmark:dark'),say);
    // somebody up, even one who stands idle in the dark: the camera is with them, no sleeper
    const up=run(new WorldDirector(seed,{cast:true}),by([...dark,...lit],[...sleepers,body('up',-104,-4,'read')]),0,120);assert.equal(up[0],'soul:up',up.join());assert.ok(!up.some(k=>/^soul:[abc]$/.test(k)),up.join());
  }
  // a few lit ones among dark ones: those first, then the others too, or it would be the same three for the whole night
  const few=run(new WorldDirector(5,{cast:true}),by([...dark,...lit.map((l,k)=>({...l,rank:k<3?0:1}))]),0,240).filter(k=>k.startsWith('landmark:'));
  assert.deepEqual(few.slice(few[0]==='landmark:dark'?1:0).slice(0,3).sort(),['landmark:lit0','landmark:lit1','landmark:lit2'],few.join());assert.ok(new Set(few).size>=7,few.join());
  // no light anywhere: the views there are, the same way; with too few of them as it was
  for(const [n,most] of [[5,.15],[1,1]] as const){let slept=0;const d=new WorldDirector(4,{cast:true}),views=lit.slice(0,n).map(l=>({...l,rank:1}));for(let t=0;t<600;t+=.25)if(d.choose(by([...dark,...views])(t))?.key.startsWith('soul:'))slept+=.25;assert.ok(slept>0&&slept<600*most&&(n>1||slept>150),n+' views, '+slept+' s of sleepers');}
  assert.ok(run(new WorldDirector(3,{cast:true}),by([...dark,lit[0]]),0,120).filter(k=>k.startsWith('soul:')).length>=3);
});

// #11098: a Soul filmed for its walk came to rest and the director chose nothing: the page kept a dead picture until somebody moved.
test('#11098: while somebody awake is there the director always has something to show, and holding on is no new cut', () => {
  const legs=(k:number,t:number,n:number)=>{const u=t%n<n*.4?t%n:n*.4;return [k*30+u,k*10] as const;};
  for(const stories of [false,true])for(const landmarks of [L,[]])for(let seed=1;seed<=20;seed++){
    const d=new WorldDirector(seed,{cast:true,stories}),say=`seed ${seed}, stories ${stories}, ${landmarks.length} views`;let empty=0,last:string|undefined;
    for(let t=0;t<240;t+=.25){
      const [ax,az]=legs(0,t,40),[bx,bz]=legs(1,t+13,54),c=d.choose({bodies:[body('a',ax,az,t%40<16?'walk':'sit'),body('b',bx,bz,(t+13)%54<21.6?'walk':'idle'),body('p',9,4,'play-piano')],speaking:new Map(),now:t,landmarks,daylight:.8,...(stories?{stories:[]}:{})});
      if(!c)empty++;last=c?.key??last;
    }
    assert.equal(empty,0,`${say}: ${empty*.25} s of nothing`);assert.ok(last);
  }
});

test('#11098: a walker alone whom the page refuses: a view for the 40 s, not the walker again; with no view the walker, some seconds on, not in each picture', () => {
  for(const stories of [false,true])for(let seed=1;seed<=10;seed++)for(const landmarks of [L3,[]]){
    const d=new WorldDirector(seed,{cast:true,stories}),say=`seed ${seed}, stories ${stories}, ${landmarks.length} views`,input=(t:number):DirectorInput=>({bodies:[body('w',t*1.2,0,'walk')],speaking:new Map(),now:t,landmarks,daylight:.8,...(stories?{stories:[]}:{})});
    let t=0,refusedAt=-1,offered:number[]=[],before:string|undefined;const after:(string|undefined)[]=[];
    for(;t<200&&refusedAt<0;t+=.25){const c=d.choose(input(t));if(c?.kind==='subjects'){d.reject(c.key,t,true);refusedAt=t;before=c.key;}}
    assert.ok(refusedAt>=0,say+': the walker is filmed at all');
    for(;t<refusedAt+30;t+=.25){const c=d.choose(input(t));after.push(c?.key);if(c?.kind==='subjects'){offered.push(t-refusedAt);d.reject(c.key,t,true);}}
    if(landmarks.length)assert.ok(after.every(k=>k?.startsWith('landmark:')),`${say}: after ${before}: ${[...new Set(after)]}`);
    else{assert.ok(offered.length>=3&&offered.length<=5,`${say}: tried again at ${offered}`);offered.forEach((x,i)=>assert.ok(x-(offered[i-1]??0)>=5.9,`${say}: ${offered}`));}
  }
});

test('#11098: whichever rule keeps the choice on screen, one the page has refused is left as soon as a cut may come, and not taken again for its 40 s', () => {
  for(let seed=1;seed<=10;seed++)for(const other of ['idle','asleep on a chair',null]){
    const o=other?[body('o',-40,20,other==='idle'?'idle':'sit')]:[],asleep=new Set(other==='asleep on a chair'?['o']:[]),seen=new Set<string>();
    const d=new WorldDirector(seed,{cast:true,stories:true}),say=`seed ${seed}, ${other??'alone'}`,input=(t:number):DirectorInput=>({bodies:[body('w',t*1.2,0,'walk'),...o],asleep,speaking:new Map(),now:t,landmarks:L3,daylight:.8,stories:[]});let t=0;
    for(;d.current?.key!=='cast:w'&&t<200;t+=.25)d.choose(input(t));
    for(const end=t+9;t<end;t+=.25)d.choose(input(t));
    assert.equal(d.current?.key,'cast:w',say);const kept=d.current!,at=t;d.reject('cast:w',t);(d as unknown as {decide:()=>unknown}).decide=()=>kept;
    for(;t<at+39;t+=.25){const c=d.choose(input(t));assert.ok(c&&c.key!=='cast:w'&&c.key!=='soul:w',`${say}: ${c?.key} after ${t-at} s`);seen.add(c.key);}
    assert.deepEqual(seen.has('soul:o'),other==='idle',`${say}: the other Soul if awake, idle or not, else a view: ${[...seen]}`);
  }
});

test('#11098: a Soul refused under one name is not taken again under another for its 40 s', () => {
  for(const kind of ['arrival','mine','ride'])for(let seed=1;seed<=10;seed++){
    const d=new WorldDirector(seed,{cast:true,stories:true}),say=`${kind}, seed ${seed}`,input=(t:number):DirectorInput=>({bodies:[{...body('w',t<20?t*1.2:24,0,t<20?'walk':'idle'),...(kind==='ride'&&t<20?{riding:true}:{})},body('o',-40,20,'idle')],speaking:new Map(),now:t,landmarks:[],daylight:.8,stories:[]}) as DirectorInput;
    let t=0;for(;t<10;t+=.25)d.choose(input(t));
    const kept={kind:'subjects',key:kind+':w',label:'',score:9,focus:'w',members:['w'],phase:'walking',twoShot:false,since:t};(d as unknown as {current:unknown}).current=kept;d.reject(kept.key,t);const at=t;
    for(;t<at+39;t+=.25){const c=d.choose(input(t));if(t>=at+6)assert.ok(c&&!(c.kind==='subjects'&&c.focus==='w'),`${say}: ${c?.key} after ${t-at} s`);}
  }
});

test('#11098: two Souls whose places both stay covered, and no view: no change to a refused one before 6 s', () => {
  for(let seed=1;seed<=10;seed++){
    const d=new WorldDirector(seed,{cast:true,stories:true}),heads:number[]=[];let key:string|undefined,since=0;
    for(let t=0;t<120;t+=.25){const c=d.choose({bodies:[body('a',0,0,'idle'),body('b',40,0,'idle')],speaking:new Map(),now:t,landmarks:[],daylight:.8,stories:[]});if(c&&c.key!==key){key=c.key;since=t;heads.push(t);}if(key&&t-since>=3)d.reject(key,t,true);}
    const gaps=heads.slice(2).map((x,i)=>x-heads[i+1]);assert.ok(heads.length>5&&gaps.every(g=>g>=6),`seed ${seed}: ${heads}`);
  }
});

// #10945: what Souls do counts. (greetings of two are their pair's: a hug without its other half is nothing to film)
test('every move the world can make counts as doing something, but for looking about and a greeting of two',()=>{
  const quiet=new Set(['look','look-around','shrug','slump','stargaze','hug','high-five','fist-bump','handshake']);
  const doing=new Set(Object.values(DRAWS).filter(d=>!d.hold&&d.activity).map(d=>d.activity!));
  assert.ok(doing.size>30);
  for(const a of doing)assert.equal(activityScore(a).score>=ACTING,!quiet.has(a),`${a}: ${activityScore(a).score}`);
  for(const a of ['climb-up','climb-down','reach','own-loop:3','own-once:0'])assert.ok(activityScore(a).score>=ACTING,a);
  for(const a of ['idle','walk','get-up','sleep','sit',''])assert.ok(activityScore(a).score<ACTING,a);
});

test('the camera goes to whoever pours or pushes, stays between two pushes, and leaves when they are done',()=>{
  for(const does of ['clip:pour','operate','row']){
    const d=new WorldDirector(2,{cast:true}),end=60;
    // three moves of 3 s with 3 s between them, over and over, until 60 s; the two others only stand there
    const input=(t:number):DirectorInput=>({bodies:[body('hands',30,0,t<end&&t%6<3?does:'idle'),body('b',0,0),body('c',-30,4)],speaking:new Map(),now:t,landmarks:L});
    const on:string[]=[];for(let t=0;t<end;t+=.25)on.push(d.choose(input(t))?.key??'none');
    const theirs=on.filter(k=>k==='soul:hands').length/on.length,runs=on.filter((k,i)=>k==='soul:hands'&&on[i-1]!==k).length;
    assert.ok(theirs>=.35,`${does}: ${theirs} of the time`);assert.ok(runs<=3,`${does}: ${runs} times, not once a push`);
    const after:string[]=[];for(let t=end+HANDS_LINGER+MIN_HOLD;t<end+60;t+=.25)after.push(d.choose(input(t))?.key??'none');
    assert.ok(!after.includes('soul:hands'),`${does}: ${[...new Set(after)].join()}`);
  }
});

// #10945: from one who only stands there the camera goes over to who does something, a ride's share used up or not
test('one stands and one rides: the standing one is never on for longer than twelve seconds while the ride goes on',()=>{
  for(const seed of [1,2,3]){
    const d=new WorldDirector(seed,{cast:true}),runs:[string,number][]=[];
    for(let t=0;t<300;t+=.25){
      const c=d.choose({bodies:[{...body('rider',20+t,0,'sit'),riding:true},body('stands',0,0)],speaking:new Map(),now:t,landmarks:[]}),k=c?.kind==='subjects'?c.focus:'none';
      if(runs.at(-1)?.[0]!==k)runs.push([k,0]);runs.at(-1)![1]+=.25;
    }
    const say=runs.map(([k,n])=>`${k} ${n}`).join(', '),stood=runs.slice(1).filter(r=>r[0]==='stands').map(r=>r[1]),rode=runs.slice(1,-1).filter(r=>r[0]==='rider').map(r=>r[1]);
    assert.ok(stood.length>5&&Math.max(...stood)<=STILL_HOLD+1,say);assert.ok(Math.min(...rode)>=MIN_HOLD&&Math.max(...rode)<=OVER_HOLD+1,say);
  }
  // with somebody dancing too a ride keeps its quarter
  const d=new WorldDirector(1,{cast:true});let ride=0,n=0;
  for(let t=0;t<600;t+=.25){const c=d.choose({bodies:[{...body('rider',20+t,0,'sit'),riding:true},body('stands',0,0),body('dances',-30,0,'dance')],speaking:new Map(),now:t,landmarks:L});n++;if(c?.kind==='subjects'&&c.focus==='rider')ride++;}
  assert.ok(ride/n<=.27&&ride>0,`${ride/n}`);
});

// #10945: a still scene changes soon, one where something goes on stays longer; a pair or a group is no exception
const beside=(quiet:(t:number)=>ReturnType<typeof body>[],busy:(t:number)=>ReturnType<typeof body>[],speaking:(t:number)=>DirectorInput['speaking']=()=>new Map())=>{
  const runs:[string,number][]=[];for(let seed=1;seed<=6;seed++){const d=new WorldDirector(seed,{cast:true});let last='';
    for(let t=0;t<300;t+=.25){const c=d.choose({bodies:[...quiet(t),...busy(t)],speaking:speaking(t),now:t,landmarks:L,daylight:.8}),k=c?.kind!=='subjects'?'view':'ab'.includes(c.focus)?'busy':'quiet';if(k!==last)runs.push([k,0]);runs.at(-1)![1]+=.25;last=k;}}
  const of=(k:string)=>runs.filter(r=>r[0]===k).map(r=>r[1]),air=(k:string)=>of(k).reduce((a,b)=>a+b,0)/1800;
  return{longest:Math.max(0,...of('quiet')),quiet:air('quiet'),busy:air('busy'),view:air('view')};
};
const seated=(...ids:string[])=>(_:number)=>ids.map((id,i)=>body(id,i,0,'sit')),pair=(a:string)=>(_:number)=>[body('a',40,0,a),body('b',41.5,0,a)];
test('#10945: several who sit together in silence are left after twelve seconds for somebody who does something, and not gone back to at once',()=>{
  for(const ids of [['p','q'],['p','q','r','s']]){const s=beside(seated(...ids),pair('operate'));assert.ok(s.longest<=STILL_HOLD+1&&s.quiet<=.3&&s.busy>=.6,`${ids}: ${JSON.stringify(s)}`);}
});
test('#10945: one of them who begins something just after being left is not kept waiting for it',()=>{
  const waits:number[]=[];for(let seed=1;seed<=12;seed++){const d=new WorldDirector(seed,{cast:true});let sat=false,left=-1,back=-1;
    for(let t=0;t<200&&back<0;t+=.25){const c=d.choose({bodies:[body('p',0,0,left>=0&&t>=left+2?'operate':'sit'),body('q',1,0,'sit'),...pair('operate')(t)],speaking:new Map(),now:t,landmarks:[],daylight:.8});
      const on=c?.kind==='subjects'&&'pq'.includes(c.focus);if(left<0){if(on)sat=true;else if(sat)left=t;}else if(on)back=t-left;}
    waits.push(back);}
  assert.ok(waits.every(w=>w>0&&w<=25),waits.join(' '));
});
// A recorded scene (120 s): eli and fay sit at a picnic table without a word; 55 m away ana fills a birdbath and ben tips it out, each with
// pauses of up to ten seconds. One line for each change: second, who, activity, x, z
const BIRDBATH:[number,string,string,number,number][]=[[0.0,"ana","idle",42.0,34.3],[0.0,"ben","idle",46.0,35.0],[0.0,"eli","sit",54.5,-21.8],[0.0,"fay","sit",55.5,-21.8],[1.38,"ben","walk",46.0,35.0],[1.56,"ben","walk",45.8,34.8],[1.75,"ben","walk",45.5,34.7],[1.93,"ben","walk",45.3,34.5],[2.12,"ben","walk",45.1,34.4],[2.31,"ben","walk",44.9,34.2],[2.49,"ben","walk",44.7,34.1],[2.68,"ben","walk",44.5,33.9],[2.87,"ben","operate",44.3,33.8],[3.98,"ben","idle",44.3,33.8],[6.58,"ana","walk",42.1,34.3],[6.77,"ana","walk",42.3,34.2],[6.95,"ana","walk",42.6,34.2],[7.14,"ana","walk",42.8,34.1],[7.32,"ana","walk",43.1,34.1],[7.51,"ana","walk",43.3,34.0],[7.69,"ana","walk",43.5,34.0],[8.06,"ana","clip:pour",43.7,33.9],[11.79,"ana","idle",43.7,33.9],[13.27,"ben","operate",44.3,33.8],[14.21,"ben","idle",44.3,33.8],[19.24,"ana","clip:pour",43.7,33.9],[22.94,"ana","idle",43.7,33.9],[23.13,"ben","operate",44.3,33.8],[24.24,"ben","idle",44.3,33.8],[24.8,"ana","clip:pour",43.7,33.9],[28.34,"ana","idle",43.7,33.9],[33.37,"ben","operate",44.3,33.8],[34.49,"ben","idle",44.3,33.8],[35.78,"ana","clip:pour",43.7,33.9],[39.5,"ana","idle",43.7,33.9],[43.59,"ben","operate",44.3,33.8],[44.71,"ben","idle",44.3,33.8],[46.75,"ana","clip:pour",43.7,33.9],[50.47,"ana","idle",43.7,33.9],[54.38,"ben","operate",44.3,33.8],[55.49,"ben","idle",44.3,33.8],[57.91,"ana","clip:pour",43.7,33.9],[61.64,"ana","idle",43.7,33.9],[64.81,"ben","operate",44.3,33.8],[65.73,"ben","idle",44.3,33.8],[68.89,"ana","clip:pour",43.7,33.9],[72.61,"ana","idle",43.7,33.9],[75.03,"ben","operate",44.3,33.8],[75.96,"ben","idle",44.3,33.8],[80.06,"ana","clip:pour",43.7,33.9],[83.78,"ana","idle",43.7,33.9],[85.07,"ben","operate",44.3,33.8],[86.18,"ben","idle",44.3,33.8],[91.77,"ana","clip:pour",43.7,33.9],[95.5,"ana","idle",43.7,33.9],[99.4,"ben","operate",44.3,33.8],[100.32,"ben","idle",44.3,33.8],[103.3,"ana","clip:pour",43.7,33.9],[106.84,"ana","idle",43.7,33.9],[109.81,"ben","operate",44.3,33.8],[110.74,"ben","idle",44.3,33.8],[114.47,"ana","clip:pour",43.7,33.9],[118.18,"ana","idle",43.7,33.9],[120.41,"ben","operate",44.3,33.8]];
/** The scene as Broadcast plays it: the director is told what was on screen, and at `refused` s that the one on screen can't be filmed; after `told` s
 *  from one side there is nothing new to show of a choice. */
const birdbath=(seed:number,refused=Infinity,views:Landmark[]=[],told=Infinity)=>{
  const d=new WorldDirector(seed,{cast:true}),shots:{who:string;from:number;to:number;stood:number}[]=[],now=new Map<string,ReturnType<typeof body>>();let i=0,open:{key:string;souls:string[];t0:number}|null=null,left=refused,side=0,turns=0,drawn=0;const scene=(w?:string)=>w==='ana'||w==='ben'?'work':w; // (`stood`: how long one picture stands; the two at work are in it together)
  for(let t=0;t<120;t+=.05){
    for(;i<BIRDBATH.length&&BIRDBATH[i][0]<=t;i++){const [,id,a,x,z]=BIRDBATH[i];now.set(id,body(id,x,z,a));}
    const c=d.choose({bodies:[...now.values()],speaking:new Map(),now:t,landmarks:views,daylight:.8}),key=c?.key??'none',who=c?.kind!=='subjects'?'view':'eli fay'.includes(c.focus)?'silent':c.focus;
    if(!open||open.key!==key||t-open.t0>=8){if(open)d.remember({key:open.key,souls:open.souls,t0:open.t0,t1:t,scale:'M',move:'still',view:open.souls.length?null:open.key,place:null,tier:null});if(open?.key!==key){d.noteCut(t);side=t;}open={key,souls:c?.kind==='subjects'?c.members:[],t0:t};}
    if(t>=left&&c?.kind==='subjects'&&c.members.length===1){d.reject(key,t);left=Infinity;}
    if(d.turns!==turns){turns=d.turns;side=t;if(d.anew)drawn=t;}
    if(scene(shots.at(-1)?.who)!==scene(who))drawn=t;
    if(c?.kind==='subjects'&&t-side>=told&&!d.goesOn(c,t))d.reject(key,t);
    if(shots.at(-1)?.who!==who)shots.push({who,from:t,to:t,stood:0});const on=shots.at(-1)!;on.to=t;on.stood=Math.max(on.stood,t-drawn);
  }
  return shots;
};
test('#10945: on a recorded scene the silent two are not gone back to within half a minute, though those at work pause and one of them can\'t be filmed for a while',()=>{
  for(const views of [[],L])for(const refused of [Infinity,24,29,31,55,64])for(let seed=1;seed<=4;seed++){
    const shots=birdbath(seed,refused,views),quiet=shots.filter(s=>s.who==='silent'),say=`refused ${refused}, ${views.length} views, seed ${seed}: ${shots.map(s=>`${s.from.toFixed(0)} ${s.who}`).join(', ')}`;
    for(let k=1;k<quiet.length;k++)assert.ok(quiet[k].from-quiet[k-1].to>=29,say);
    assert.ok(quiet.reduce((a,s)=>a+s.to-s.from,0)<=.25*120&&quiet.every(s=>s.to-s.from<=STILL_HOLD+1),say);
  }
});
test('#10945: on a recorded scene whoever is still at work is shown from another side, not barred for having been told, when only silence is left',()=>{
  for(const views of [[],L])for(const told of [8.5,11,12])for(let seed=1;seed<=4;seed++){
    const shots=birdbath(seed,Infinity,views,told),of=(who:string)=>shots.filter(s=>s.who===who),air=(l:typeof shots)=>l.reduce((a,s)=>a+s.to-s.from,0),say=`told ${told}, ${views.length} views, seed ${seed}: ${shots.map(s=>`${s.from.toFixed(0)} ${s.who}`).join(', ')}`;
    assert.ok(of('silent').every(s=>s.to-s.from<=STILL_HOLD+1)&&air(of('silent'))<=.3*120,say);
    assert.ok(air(of('ana'))+air(of('ben'))>=.55*120,say);
  }
});
test('#10945: on a recorded scene a look elsewhere between those at work is short, the next one no sooner than forty seconds after; the silent two keep a turn, nobody the camera for long',()=>{
  for(const told of [8.5,10,11,12,Infinity])for(let seed=1;seed<=4;seed++){
    const shots=birdbath(seed,Infinity,L,told),of=(who:string)=>shots.filter(s=>s.who===who),air=(who:string)=>of(who).reduce((a,s)=>a+s.to-s.from,0),say=`told ${told}, seed ${seed}: ${shots.map(s=>`${s.from.toFixed(0)} ${s.who}`).join(', ')}`;
    const looks=shots.slice(1).filter(s=>s.who==='view'||s.who==='silent');
    assert.ok(looks.length>=2&&looks.every((s,k)=>s.to-s.from<=MIN_CUT+.5&&(!k||s.from-looks[k-1].to>=BREATH_EVERY-.5)),say);
    assert.ok(air('silent')>=.1*120&&air('silent')<=.25*120&&air('ana')+air('ben')>=.6*120,say);
    assert.ok(shots.every(s=>s.to-s.from<=MAX_HOLD+1),say);
    // (side by side they are in one picture: over from one to the other is a new side, or it stands too long)
    if(told<Infinity)assert.ok(shots.every(s=>s.stood<=15),`${say}; stood ${shots.map(s=>s.stood.toFixed(0))}`);
  }
});
test('#10945: no look elsewhere while somebody there carries; it comes once the load is down, goes to the two who sit elsewhere, and back',()=>{
  for(let seed=1;seed<=4;seed++){
    const d=new WorldDirector(seed,{cast:true}),shots:{who:string;from:number;to:number}[]=[];
    for(let t=0;t<200;t+=.25){
      const on=t<44,bodies=[{...body('a',0,0,'operate'),carries:on},{...body('b',2,0,'operate'),carries:on},body('far',60,0,'sit'),body('too',61,0,'sit'),body('idle',-60,0,'idle')];
      const c=d.choose({bodies,speaking:new Map(),now:t,landmarks:[],daylight:.8}),who=c?.kind!=='subjects'?'none':'ab'.includes(c.focus)?'work':c.focus==='idle'?'idle':'far';
      if(shots.at(-1)?.who!==who)shots.push({who,from:t,to:t});shots.at(-1)!.to=t;
    }
    const say=`seed ${seed}: ${shots.map(s=>`${s.from} ${s.who}`).join(', ')}`,looks=shots.slice(1).filter(s=>s.who!=='work');
    assert.ok(looks.length>=2&&looks.every((s,k)=>s.from>=44&&s.to-s.from<=(k?MIN_CUT:STILL_HOLD)+.5)&&shots.at(-1)!.who==='work',say);
    assert.ok(shots.every(s=>s.who!=='idle'),say);
  }
});
test('#10945: a ride nobody can be seen in, chosen and refused at once, does not put the look elsewhere off',()=>{
  for(let seed=1;seed<=4;seed++){
    const d=new WorldDirector(seed,{cast:true}),looks:number[]=[];let rides=0,was='';
    for(let t=0;t<200;t+=.25){
      const c=d.choose({bodies:[body('a',0,0,'operate'),body('far',60,0,'sit'),body('too',61,0,'sit'),{...body('r',0,80,'sit',20),riding:true}],speaking:new Map(),now:t,landmarks:[],daylight:.8})!;
      if(c.kind!=='subjects')continue;
      if(c.key.startsWith('ride:')){rides++;d.reject(c.key,t);continue;}
      const who=c.focus==='a'?'a':'far';if(who!==was){d.noteCut(t);if(who==='far')looks.push(t);was=who;}
    }
    assert.ok(rides>=3&&looks.slice(1).every((t,k)=>t-looks[k]<=BREATH_EVERY+2*MIN_CUT+2),`seed ${seed}: ${rides} rides refused, looks at ${looks}`);
  }
});
test('#10945: a line said long ago does not put the short look elsewhere off, one said now does',()=>{
  const looks=(said:number,read?:number)=>{
    const d=new WorldDirector(1,{cast:true}),shots:{who:string;from:number;to:number}[]=[];
    for(let t=0;t<200;t+=.25){
      const c=d.choose({bodies:[body('a',0,0,'operate'),body('b',2,0,'operate'),body('far',60,0,'sit'),body('too',61,0,'sit')],speaking:new Map([['a',{at:Math.min(t,said),thread:'x',...(read?{until:read}:{})}]]),now:t,landmarks:[],daylight:.8});
      const who=c?.kind==='subjects'&&(c.focus==='far'||c.focus==='too')?'far':'work';
      if(shots.at(-1)?.who!==who)shots.push({who,from:t,to:t});shots.at(-1)!.to=t;
    }
    return shots.filter(s=>s.who==='far'&&s.to<199&&s.to-s.from<=MIN_CUT).length;
  };
  assert.deepEqual([looks(0),looks(Infinity),looks(0,300)],[3,0,0],'and none while a long line can still be read');
});
test('#10945: beside one who plays and no picture can be had of, the neighbours take turns, not always the first by name',()=>{
  const at=(x:number,z:number):Landmark=>({id:`v${x}`,label:'V',p:[x+10,20,z+10],target:[x,1,z]}),views=[at(20,20),at(-30,20),at(0,-40)];
  for(let seed=1;seed<=4;seed++){
    const d=new WorldDirector(seed,{cast:true}),air:Record<string,number>={};let key='',since=0;
    for(let t=0;t<400;t+=.25){
      const c=d.choose({bodies:[body('p',0,0,'operate'),body('q',2,0),body('r',-2,0),body('s',0,2)],speaking:new Map(),now:t,landmarks:views,daylight:.8})!;
      if(c.key!==key){d.noteCut(t);key=c.key;since=t;}
      if(c.kind!=='subjects')continue;
      if(c.focus==='p')d.reject(c.key,t);else{air[c.focus]=(air[c.focus]??0)+1;if(t-since>=8)d.reject(c.key,t);}
    }
    const a=['q','r','s'].map(x=>air[x]??0);assert.ok(Math.max(...a)<=2.2*Math.min(...a),`seed ${seed}: ${a}`);
  }
});
test('#10945: with nobody else, or others as silent as they are, those who sit together are shown as long as before',()=>{
  const alone=beside(seated('p','q'),()=>[]),both=beside(seated('p','q'),pair('sit'));
  assert.ok(alone.longest>=20&&alone.quiet>.5,JSON.stringify(alone));assert.ok(both.longest>=20&&Math.abs(both.quiet-both.busy)<.2,JSON.stringify(both));
});
test('#10945: a slow game, a meal, music and a talk with long pauses are no silence: nobody goes over from them after twelve seconds',()=>{
  const moves=(what:string,every:number,lasts=2)=>(t:number)=>[body('p',0,0,t%every<lasts?what:'sit'),body('q',1,0,(t+every/2)%every<lasts?what:'sit')];
  const cases:[string,(t:number)=>ReturnType<typeof body>[],((t:number)=>DirectorInput['speaking'])?][]=[
    ['a move every 30 s',moves('operate',60)],['a clip of a move every 30 s',moves('clip:move-piece',60)],['a meal, a bite every 20 s',moves('eat',40)],
    ['one plays, three listen',()=>[body('m',0,0,'play-guitar'),...seated('p','q','r')(0).map(b=>({...b,p:[b.p[0]+1.5,0,1]}))]],
    ['a word every 25 s',seated('p','q'),t=>new Map([['p',{thread:'x',at:Math.floor(t/25)*25}]])]];
  for(const [name,quiet,speaking] of cases){const s=beside(quiet,pair('operate'),speaking);assert.ok(s.longest>=20,`${name}: ${JSON.stringify(s)}`);}
});

test('#10945: who has a load in hand counts as at work, on foot too, and is not left in the middle of it; while somebody does something neither a Soul asleep alone nor a view with nobody there is shown', () => {
  // the rack in Mars College: two carry a part every 35 s, four wait by it, three sleep far out, and the only view is of an empty house
  const far: Landmark[] = [{ id: 'house', label: 'House', p: [130, 20, 130], target: [120, 1, 120] }];
  const crew = (t: number, works: boolean): DirectorInput => { const on = works && t % 35 < 18, x = on ? (t % 35) * .8 : 0;
    return { bodies: [{ ...body('a', x, 0, on ? 'walk' : 'idle'), carries: on }, { ...body('b', x + 2, 0, on ? 'walk' : 'idle'), carries: on }, body('c', 5, 4, 'idle'), body('d', 6, 4, 'idle'), body('e', 7, 4, 'idle'), body('f', -3, 3, 'idle'),
      body('x', -110, 15, 'sleep'), body('y', -30, 87, 'sleep'), body('z', 60, 130, 'sleep')], speaking: new Map(), now: t, landmarks: far, daylight: .1 }; };
  const film = (seed: number, works: (t: number) => boolean, to: number) => { const d = new WorldDirector(seed, { cast: true }), out: { t: number; k: string; carried: boolean }[] = []; let anew = false;
    // (a shot asked for anew is a cut on the page, which says so)
    for (let t = 0; t < to; t += .25) { const i = crew(t, works(t)), c = d.choose(i); if (d.anew && !anew) d.noteCut(t); anew = d.anew; out.push({ t, k: c?.kind === 'subjects' ? c.focus : 'view', carried: c?.kind === 'subjects' && !!i.bodies.find(b => b.id === c.focus)?.carries }); } return out; };
  for (let seed = 1; seed <= 10; seed++) {
    const shot = film(seed, () => true, 200), air = (f: (k: string) => boolean) => shot.filter(s => f(s.k)).length / shot.length;
    assert.equal(air(k => 'xyz'.includes(k) || k === 'view'), 0, `seed ${seed}: sleepers and the empty house`);
    assert.ok(air(k => k === 'a' || k === 'b') > .5, `seed ${seed}: the two who carry have ${air(k => k === 'a' || k === 'b')} of it`);
    shot.forEach((s, i) => { if (i && shot[i - 1].carried && shot[i - 1].k !== s.k) assert.ok(s.t % 35 >= 18 || s.t % 35 === 0, `seed ${seed}: left at ${s.t} s, while it carries`); });
    // when the work is long over, all is as it was: the sleepers and the view have their turns again
    assert.ok(film(seed, t => t < 30, 400).some(s => s.t > 100 && s.k === 'view'), `seed ${seed}: the view comes back`);
  }
  const c = candidates(crew(5, true)).find(x => x.focus === 'a')!;
  assert.equal(c.score, 6); assert.equal(c.phase, 'walking', 'the camera goes along with one who walks with a load');
});

test('#11994: a load handed on takes the camera along: who only stands by one who holds something is no scene that keeps it', () => {
  // two carry a part and hand it up to two of the three who wait near them; those lift it for ten seconds, the first two stand
  const at = (t: number): DirectorInput => { const below = t < 20, above = t >= 19 && t < 32;
    return { bodies: [{ ...body('a', 0, 0, 'idle'), carries: below }, { ...body('b', 2, 0, 'idle'), carries: below }, { ...body('c', 1, 3, 'idle'), carries: above }, { ...body('d', 2, 3, 'idle'), carries: above }, body('e', 3, 3, 'idle')],
      speaking: new Map(), now: t, landmarks: [], daylight: 1 }; };
  for (let seed = 1; seed <= 20; seed++) {
    const d = new WorldDirector(seed, { cast: true }); const late: string[] = [];
    // (a shot begun just before keeps its shortest hold)
    for (let t = 0; t < 32; t += .25) { const c = d.choose(at(t)), on = c?.kind === 'subjects' ? c.focus : 'view'; if (t > 20 + MIN_HOLD && !'cd'.includes(on)) late.push(`${t} s: ${on}`); }
    assert.deepEqual(late, [], `seed ${seed}: it still films who only stands there`);
  }
  const of = (id: string) => candidates(at(25)).find(c => c.focus === id)!;
  assert.equal(of('c').score, 6); assert.ok(of('a').score <= ACTING, `${of('a').key} ${of('a').score}`); assert.ok(of('a').score > 2.5, 'still a scene when the two who lift cannot be shown');
});

test('#11994: who takes a load up is filmed, also when they were on screen a moment ago and somebody who does nothing is now', () => {
  // two carry one part after another, resting twelve seconds between two; two others, twenty metres off, climb while they rest, and then stand about
  const at = (t: number): DirectorInput => { const u = t % 30, on = u < 18;
    return { bodies: [{ ...body('a', 0, 0, 'idle'), carries: on }, { ...body('b', 2, 0, 'idle'), carries: on }, body('c', 20, 0, u >= 23 && u < 26 ? 'climb-up' : 'idle'), body('d', 21, 0, u >= 25 && u < 27 ? 'climb-up' : 'idle')],
      speaking: new Map(), now: t, landmarks: [], daylight: 1 }; };
  for (let seed = 1; seed <= 20; seed++) {
    const d = new WorldDirector(seed, { cast: true }), late: string[] = []; let shot = { key: '', souls: [] as string[], t0: 0 };
    // (the page tells it each shot once it is over)
    const told = (c: ReturnType<typeof d.choose>, t: number) => { const key = c?.key ?? ''; if (key === shot.key) return; if (shot.key) d.remember({ key: shot.key, souls: shot.souls, t0: shot.t0, t1: t, scale: 'M', move: 'still', view: null, place: null, tier: null }); shot = { key, souls: c?.kind === 'subjects' ? [c.focus] : [], t0: t }; };
    for (let t = 0; t < 180; t += .25) { const c = d.choose(at(t)), on = c?.kind === 'subjects' ? c.focus : 'view', u = t % 30; told(c, t); if (t > 30 && u > MIN_HOLD + HANDS_LINGER && u < 18 && !'ab'.includes(on)) late.push(`${t} s: ${on}`); }
    assert.deepEqual(late, [], `seed ${seed}: they carry, and it films who does nothing`);
  }
});

test('#11994: a walker\'s turn ends when somebody takes a load up, however lately they were on screen', () => {
  // two carry for eighteen of every forty seconds; another, twenty metres off, walks from six seconds before that until ten seconds into it
  const at = (t: number): DirectorInput => { const u = t % 40, k = (u + 6) % 40, on = u < 18, walks = k < 16;
    return { bodies: [{ ...body('a', 0, 0, 'idle'), carries: on }, { ...body('b', 2, 0, 'idle'), carries: on }, body('c', walks ? 20 + k : 20, 0, walks ? 'walk' : 'idle'), body('d', 30, 20, 'idle')], speaking: new Map(), now: t, daylight: 1,
      landmarks: [1, 2, 3].map(i => ({ id: 'v' + i, label: 'view', p: [60 * i, 5, 60] as [number, number, number], target: [0, 0, 0] as [number, number, number] })) }; };
  for (let seed = 1; seed <= 20; seed++) {
    const d = new WorldDirector(seed, { cast: true }), late: string[] = []; let shot = { key: '', souls: [] as string[], t0: 0 };
    for (let t = 0; t < 300; t += .25) { const c = d.choose(at(t)), key = c?.key ?? '', f = c?.kind === 'subjects' ? c.focus : 'view', u = t % 40;
      if (key !== shot.key) { if (shot.key) d.remember({ key: shot.key, souls: shot.souls, t0: shot.t0, t1: t, scale: shot.souls.length ? 'M' : 'W', move: 'still', view: shot.souls.length ? null : shot.key, place: null, tier: null }); shot = { key, souls: f === 'view' ? [] : [f], t0: t }; }
      if (t > 40 && u > 4 && u < 18 && !'ab'.includes(f)) late.push(`${t} s: ${key}`); }
    assert.deepEqual(late, [], `seed ${seed}: they carry, and it films who walks or stands`);
  }
});

test('#10945, #11098: one reads where no shot of it is good and both views are far off: a view is shown, never nothing', () => {
  const far: Landmark[] = [{ id: 'v', label: 'V', p: [130, 20, 130], target: [120, 1, 120] }, { id: 'w', label: 'W', p: [-130, 20, 90], target: [-120, 1, 80] }];
  for (const daylight of [.8, 0]) for (let seed = 1; seed <= 8; seed++) {
    const d = new WorldDirector(seed, { cast: true }); let none = 0, view = 0, n = 0;
    for (let t = 0; t < 240; t += .25) { const c = d.choose({ bodies: [body('reader', 0, 0, 'read'), body('idles', 118, 118)], speaking: new Map(), now: t, landmarks: far, daylight }); n++; if (!c) none++; else if (c.kind === 'landmark') view++; else d.reject(c.key, t); }
    assert.equal(none, 0, `seed ${seed}: nothing for ${none / 4} s`); assert.ok(view / n > .9, `seed ${seed}: a view for ${view / 4} s`);
  }
});

test('#10945: in a world with views nobody holds the camera: a ride makes room when its share is used up, and no one, whatever they do, is on screen over 60 s without a cut while anything else can be shown', () => {
  const at = (x: number, z: number): Landmark => ({ id: `v${x}`, label: 'V', p: [x + 10, 20, z + 10], target: [x, 1, z] }), views = [at(20, 20), at(-80, 20), at(0, -120)];
  const rests: [string, DirectorInput['bodies']][] = [['three stand', [body('a', 0, 0), body('b', 30, 5), body('c', -20, 9)]], ['one sleeps', [body('a', 0, 0, 'sleep')]], ['nobody else', []]];
  // (with stories, #6513, no view comes while Souls act, and a fresh picture of the same ones is the planner's: a ride has none)
  for (const stories of [false, true]) for (const what of stories ? ['ride'] : ['ride', 'carry', 'dance', 'read', 'operate', 'talk']) for (const [rest, others] of stories ? rests.slice(0, 1) : rests) for (const [cx, r] of [[300, 60], [0, 90], [20, 15]]) for (let seed = 1; seed <= 3; seed++) {
    const d = new WorldDirector(seed, { cast: true, stories }); let key = '', since = 0, longest = 0, on = 0, n = 0, anew = false;
    for (let t = 0; t < 600; t += .25) {
      const a = t * 2 / r, still = what === 'read' || what === 'dance' || what === 'talk' ? 0 : a, me = { ...body('r', cx + r * Math.cos(still), r * Math.sin(still), what === 'ride' ? 'sit' : what === 'carry' ? 'walk' : what === 'talk' ? 'idle' : what), ...(what === 'ride' ? { riding: true } : {}), ...(what === 'carry' ? { carries: 'x' } : {}) };
      const c = d.choose({ bodies: [me, ...others] as DirectorInput['bodies'], speaking: what === 'talk' ? new Map([['r', { thread: 'x', at: Math.floor(t / 4) * 4 }]]) as never : new Map(), now: t, landmarks: views, daylight: .8, stories: [] }), mine = c?.kind === 'subjects' && c.focus === 'r'; n++;
      if (mine) on++; if ((c?.key ?? '-') !== key || d.anew && !anew) { d.noteCut(t); key = c?.key ?? '-'; since = t; } else if (mine) longest = Math.max(longest, t - since); anew = d.anew;
    }
    const say = `${stories ? 'stories, ' : ''}${what}, ${rest}, round ${cx} at ${r} m, seed ${seed}: at most ${longest} s, ${Math.round(100 * on / n)} % of the time`;
    assert.ok(longest <= 60, say); if (what === 'ride') assert.ok(longest <= 30 && on / n < .75, say); else assert.ok(on / n > .4, `shown for what it does: ${say}`);
  }
});

test('#10945: one who is busy stays available: with nothing new to show of them another side, refused twice only a few seconds away, and a view meanwhile is a short look', () => {
  const at = (x: number, z: number): Landmark => ({ id: `v${x}`, label: 'V', p: [x + 10, 20, z + 10], target: [x, 1, z] }), views = [at(20, 20), at(-30, 20), at(0, -40)];
  for (const what of ['operate', 'dance', 'read']) for (let seed = 1; seed <= 5; seed++) {
    const d = new WorldDirector(seed, { cast: true }), say = `${what}, seed ${seed}`; let key = '', since = 0, left = -Infinity, away = 0, on = 0, n = 0, sides = 0;
    for (let t = 0; t < 300; t += .25) {
      const c = d.choose({ bodies: [body('b', 0, 0, what), body('s', 6, 4, 'sleep')], speaking: new Map(), now: t, landmarks: views, daylight: .8, asleep: new Set(['s']) });
      if (t < 20) continue; n++;
      const mine = c?.kind === 'subjects' && c.focus === 'b'; assert.ok(c?.kind !== 'subjects' || mine, `${say}: ${c?.key} at ${t}`);
      if (c!.key !== key) { d.noteCut(t); key = c!.key; since = t; if (!mine) left = t; else if (left > -Infinity) away = Math.max(away, t - left); }
      if (mine) { on++; if (t - since >= 10 && (t - since) % 10 === 0) if (d.goesOn(c, t)) sides++; else d.reject(c.key, t); }
    }
    assert.ok(sides > 0, `${say}: another side ${sides} times`); assert.ok(on / n >= .6, `${say}: on screen ${Math.round(100 * on / n)} % of the time`); assert.ok(away <= 9, `${say}: away ${away} s`);
  }
});

test('#10945: one who is busy, refused once where there is no view, is there again after six seconds', () => {
  const d = new WorldDirector(1, { cast: true }), at = (t: number): DirectorInput => ({ bodies: [body('b', 0, 0, 'operate')], speaking: new Map(), now: t, landmarks: [] });
  run(d, at, 0, 20); d.reject(d.choose(at(20))!.key, 20); for (let t = 20.25; t < 26; t += .25) assert.equal(d.choose(at(t)), null, `at ${t} s`); assert.deepEqual(run(d, at, 26, 60), ['soul:b']);
});

test('#10945: back from a view, one who is busy stays at least as long as before it while nobody else is', () => {
  const at = (x: number, z: number): Landmark => ({ id: `v${x}`, label: 'V', p: [x + 10, 20, z + 10], target: [x, 1, z] }), views = [at(20, 20), at(-30, 20), at(0, -40)];
  for (let seed = 1; seed <= 5; seed++) {
    const d = new WorldDirector(seed, { cast: true }), on: number[] = []; let key = '', since = 0;
    for (let t = 0; t < 300; t += .25) { const c = d.choose({ bodies: [body('b', 0, 0, 'operate')], speaking: new Map(), now: t, landmarks: views, daylight: .8 }); if (c!.key !== key) { if (key.startsWith('soul:')) on.push(t - since); d.noteCut(t); key = c!.key; since = t; } }
    assert.ok(on.length > 2 && on.every((s) => s >= MAX_HOLD - .5), `seed ${seed}: ${on}`);
  }
});

test('#10945: of two who are busy one with nothing new makes room for the other', () => {
  const d = new WorldDirector(3, { cast: true }), at = (t: number): DirectorInput => ({ bodies: [body('a', 0, 0, 'operate'), body('b', 3, 0, 'operate')], speaking: new Map(), now: t, landmarks: [] });
  run(d, at, 0, 20); const c = d.choose(at(20))!, was = (c as { focus: string }).focus;
  assert.equal(d.goesOn(c, 20), false); d.reject(c.key, 20); run(d, at, 20.25, 27); assert.notEqual((d.choose(at(27)) as { focus: string }).focus, was);
});

test('#10945: one passed over while they did nothing is shown as soon as they begin something, not forty seconds later', () => {
  const at = (x: number, z: number): Landmark => ({ id: `v${x}`, label: 'V', p: [x + 10, 20, z + 10], target: [x, 1, z] }), views = [at(20, 20), at(-30, 20), at(0, -40)];
  for (let seed = 1; seed <= 8; seed++) {
    const d = new WorldDirector(seed, { cast: true }); let refused = NaN, back = NaN;
    for (let t = 0; t < 120 && Number.isNaN(back); t += .25) {
      const c = d.choose({ bodies: [body('b', 0, 0, t >= refused + 7 ? 'operate' : 'sit')], speaking: new Map(), now: t, landmarks: views, daylight: 0 }), mine = c?.kind === 'subjects' && c.focus === 'b';
      if (mine && Number.isNaN(refused)) { d.reject(c.key, t); refused = t; } else if (mine && t >= refused + 7) back = t;
    }
    assert.ok(back - refused <= 7 + 6.5, `seed ${seed}: refused at ${refused} s, begins 7 s later, shown ${back - refused - 7} s after that`);
  }
});

test('#10945: while one plays and somebody stands with them, no second town view within thirty seconds: whoever is beside them is shown, and with them the one who plays', () => {
  const at = (x: number, z: number): Landmark => ({ id: `v${x}`, label: 'V', p: [x + 10, 20, z + 10], target: [x, 1, z] }), views = [at(20, 20), at(-30, 20), at(0, -40)];
  for (let seed = 1; seed <= 6; seed++) {
    const d = new WorldDirector(seed, { cast: true }), starts: number[] = []; let key = '', since = 0;
    for (let t = 0; t < 300; t += .25) {
      const c = d.choose({ bodies: [body('p', 0, 0, 'operate'), body('q', 1, 0, 'idle'), body('far', 60, 0, 'idle')], speaking: new Map(), now: t, landmarks: views, daylight: .8 })!;
      if (c.key !== key) { d.noteCut(t); key = c.key; since = t; if (c.kind === 'landmark' && t > 20) starts.push(t); }
      if (c.kind === 'subjects' && t - since >= 8) { d.reject(c.key, t); since = t; }
    }
    assert.ok(starts.length && starts.every((t, i) => !i || t - starts[i - 1] >= 30), `seed ${seed}: views at ${starts}`);
  }
});

test('#10945: a rider no picture shows is no choice while anybody else is there, nor somebody to go over to',()=>{
  const at=(shut:boolean,others:boolean)=>(t:number):DirectorInput=>({bodies:[{...body('r',60,0,'sit',20),riding:true},...(others?[body('b',0,0)]:[])],speaking:new Map(),now:t,landmarks:[],...(shut?{shut:new Set(['r'])}:{})});
  const d=()=>new WorldDirector(3,{cast:true});
  assert.ok(run(d(),at(false,true),0,90).includes('ride:r'),'one who is seen has turns');
  assert.ok(!run(d(),at(true,true),0,90).includes('ride:r'),'one who is not has none');
  assert.deepEqual(run(d(),at(true,false),0,30),['ride:r'],'with nobody else there, still that one');
});

test('#12035: who is at an act the camera has no name for is somebody who does something, also between two of them', () => {
  for (const seed of [1, 2, 3]) {
    const d = new WorldDirector(seed, { cast: true }), on = { juggler: 0, stands: 0 };
    // juggles for 20 s, 3 s to take the balls up again
    for (let t = 0; t < 240; t += .25) { const c = d.choose({ bodies: [{ ...body('juggler', 0, 0), acts: t % 23 < 20 }, body('stands', 40, 0)], speaking: new Map(), now: t, landmarks: [] }); if (c?.kind === 'subjects') on[c.focus as 'juggler' | 'stands'] += .25; }
    assert.ok(on.juggler >= 3 * on.stands, `${seed}: ${JSON.stringify(on)}`);
  }
});

test('#12035: of several at acts with nothing new each is on screen as long as a still scene, one that is new as long as an eventful one', () => {
  for (const does of ['eat', 'idle']) for (const seed of [1, 2, 3]) {
    const d = new WorldDirector(seed, { cast: true }), runs: [string, number, number][] = [], turn = (t: number) => t >= 400;
    // three at a table each, for ever; from 400 s on each begins something else every 20 s
    for (let t = 0; t < 800; t += .25) {
      const bodies = ['p', 'q', 'r'].map((id, i) => ({ ...body(id, i * 30, 0, turn(t) && Math.floor((t + i * 7) / 20) % 2 ? 'read' : does), acts: true }));
      const c = d.choose({ bodies, speaking: new Map(), now: t, landmarks: [] }), k = c?.kind === 'subjects' ? c.focus : 'none'; if (runs.at(-1)?.[0] !== k) runs.push([k, 0, t]); runs.at(-1)![1] += .25;
    }
    const longest = (from: number, to: number) => Math.max(...runs.filter(r => r[2] >= from && r[2] + r[1] <= to).map(r => r[1])), say = `${does} ${seed}: ${runs.map(r => `${r[0]} ${r[1]}`).join(', ')}`;
    assert.ok(longest(60, 400) <= LANDMARK_HOLD + .5, say); assert.ok(longest(400, 800) >= 20, say);
  }
});

test('#12035: the only one at an act stays on screen, from other sides, with a short look elsewhere now and then; who begins something is gone to at once', () => {
  const views: Landmark[] = Array.from({ length: 6 }, (_, i) => ({ id: 'v' + i, label: 'v' + i, p: [i * 60 - 150, 20, 80], target: [i * 60 - 150, 0, 0] }));
  for (const [does, night] of [['stargaze', true], ['stargaze', false], ['eat', false], ['play-music', false], ['idle', false]] as const) for (const seed of [1, 2, 3, 4, 5]) {
    const d = new WorldDirector(seed, { cast: true }), from = 700 + 3 * seed, runs: [string, number, number][] = [], others = ['s', 't'].map((id, i) => body(id, 60 + 30 * i, 0, night ? 'sleep' : 'idle')); let to = -1;
    for (let t = 0; t < 900; t += .25) {
      const w = body('w', 80, 20, t >= from && t < from + 60 ? 'operate' : night ? 'sleep' : 'idle');
      const c = d.choose({ bodies: [{ ...body('one', 0, 0, does), acts: true }, ...others, w], speaking: new Map(), now: t, landmarks: views, daylight: night ? 0 : .8, asleep: new Set(night ? ['s', 't', ...(t < 690 ? ['w'] : [])] : []) });
      const k = c?.kind !== 'subjects' ? 'view' : c.focus === 'one' ? 'one ' + d.turns : c.focus; if (runs.at(-1)?.[0] !== k) runs.push([k, 0, t]); runs.at(-1)![1] += .25; if (k === 'w' && to < 0) to = t - from;
    }
    const lone = runs.filter(r => r[2] + r[1] <= 700), share = lone.filter(r => r[0].startsWith('one')).reduce((a, r) => a + r[1], 0) / 700, say = `${does} ${seed}: ${runs.map(r => `${r[0]} ${r[1]}`).join(', ')}`;
    assert.ok(share >= .7, say); assert.ok(Math.max(...lone.map(r => r[1])) <= MAX_HOLD + .5, say); assert.ok(Math.max(...lone.filter(r => r[2] >= 60).map(r => r[1])) <= STILL_HOLD + .5, say);
    lone.forEach((r, i) => { if (r[0] === 'view' && r[2] > 60) { assert.ok(r[1] <= MIN_CUT + .5, say); assert.ok(lone[i - 1][0] !== 'view' && lone[i - 2][0] !== 'view', say); } });
    assert.ok(lone.some(r => r[0] === 'view'), say); assert.ok(to >= 0 && to <= MIN_CUT, `${to} s, ${say}`);
  }
});

test('#12035: while an act goes on, to begin something calls the camera, to stop does not; it goes to who began, and not to and fro', () => {
  for (const seed of [1, 2, 3]) {
    const run = (bodies: (t: number) => DirectorInput['bodies'], to = 900) => { const d = new WorldDirector(seed, { cast: true }), on: string[] = [];
      for (let t = 0; t < to; t += .25) { const c = d.choose({ bodies: bodies(t), speaking: new Map(), now: t, landmarks: L, daylight: .8 }); on.push(c?.kind === 'subjects' ? c.focus : 'view'); } return on; };
    const eats = (n: number) => Array.from({ length: n }, (_, i) => ({ ...body('e' + i, i * 40, 0, 'eat'), acts: true }));
    // fourteen at a meal, one far off who works sixty seconds of every hundred: gone to as they begin, not as they stop
    const many = run(t => [...eats(14), body('w', 700, 0, t % 100 < 60 ? 'operate' : 'idle')]), first = (from: number, to: number) => many.slice(from * 4, to * 4).findIndex((k, i, a) => k === 'w' && a[i - 1] !== 'w') / 4;
    for (const t of [200, 300, 400, 500, 600, 700, 800]) { const at = many.slice(t * 4, (t + 7) * 4).includes('w'), stop = first(t + 60, t + 75); assert.ok(at, `${seed}: at ${t} s not gone to`); assert.ok(stop < 0, `${seed}: ${stop} s after they stopped at ${t + 60} s`); }
    let turn = 0, most = 0; many.forEach((k, i) => { turn = i && k === many[i - 1] ? turn + .25 : .25; if (i > 280) most = Math.max(most, turn); }); assert.ok(most <= STILL_HOLD + .5, `${seed}: one for ${most} s`);
    // one at a meal, one who touches something every twelve seconds
    const two = run(t => [...eats(1), body('w', 80, 0, t % 12 < 1.5 ? 'touch' : 'idle')]), cuts = two.slice(400).filter((k, i, a) => i && k !== a[i - 1]).length / (two.length - 400) * 240; assert.ok(cuts <= 5, `${seed}: ${cuts} times a minute to and fro`);
  }
});

test('#12035: no picture of the same long act stands on screen for more than about 25 s, whoever in it is meant and whatever the page finds', () => {
  // the page: `sides`: a turn brings a cut; without, only a view or somebody outside the picture does (two who juggle side by side are in one picture)
  for (const sides of [true, false]) for (const n of [1, 2]) for (const seed of [1, 2, 3]) {
    const d = new WorldDirector(seed, { cast: true }); let shown = '', turns = 0, cut = 0, most = 0, soul = 0, all = 0;
    for (let t = 0; t < 600; t += .25) {
      const c = d.choose({ bodies: Array.from({ length: n }, (_, i) => ({ ...body('j' + i, i * 2, 0, 'juggle'), acts: true })), speaking: new Map(), now: t, landmarks: L, daylight: .8 }), on = c?.kind === 'subjects' ? 'them' : c?.key ?? '';
      if (on !== shown || sides && d.turns > turns) { d.noteCut(t); cut = t; } shown = on; turns = d.turns;
      if (t > 60) { all++; if (on === 'them') { soul++; most = Math.max(most, t - cut); } }
    }
    assert.ok(most <= 26, `${sides} ${n} ${seed}: ${most} s`); assert.ok(soul / all >= .7, `${sides} ${n} ${seed}: only ${soul / all} of the time them`);
  }
});

test('#12035: a page that is slow to cut and refuses every view still gets to another side of the act', () => {
  for (const slow of [0, 1.5, 2.5, 4]) for (const seed of [1, 2, 3]) {
    const d = new WorldDirector(seed, { cast: true }); let want = '', due = -1, cut = 0, most = 0, asked = 0;
    for (let t = 0; t < 900; t += .25) {
      const c = d.choose({ bodies: [{ ...body('j0', 0, 0, 'juggle'), acts: true }], speaking: new Map(), now: t, landmarks: L, daylight: .8 });
      if (c?.kind === 'landmark' && t > 10) { asked++; d.reject(c.key, t); want = ''; due = -1; continue; } // (and what it was about to cut to is off)
      const on = `${c?.key} ${d.turns}`; if (on !== want) { want = on; due = t + slow; }
      if (due >= 0 && t >= due) { d.noteCut(t); cut = t; due = -1; }
      if (t > 60) most = Math.max(most, t - cut);
    }
    assert.ok(most <= 32, `${slow} ${seed}: one picture for ${most} s`); assert.ok(asked <= 90, `${slow} ${seed}: ${asked} views asked for`);
  }
});

test('#12191: who does something together by the world\'s word is one choice, whatever it is called, and only while somebody is at it', () => {
  const at=(bodies:DirectorInput['bodies'],more:Partial<DirectorInput>={})=>candidates({bodies,speaking:new Map(),now:0,landmarks:L,...more}).map(c=>[c.key,c.kind==='subjects'?c.members.join(''):''].join('=')).sort();
  const act=(id:string,x:number,together?:string,activity='own-loop:3')=>({...body(id,x,0,activity),acts:activity!=='idle'&&activity!=='walk'&&activity!=='sit',...(together?{together}:{})});
  // four at one dance, .7 m apart: the pairs are the partners, not the neighbours
  assert.deepEqual(at([act('a',0,'x#0'),act('b',.7,'x#1'),act('c',1.4,'x#0'),act('d',2.1,'x#1')]),['pair:x#0=ac','pair:x#1=bd']);
  // a band is all who play; a teller has the nearest listeners in the picture
  assert.deepEqual(at([act('a',0,'band'),act('b',2,'band'),act('c',4,'band'),act('d',5,'band','sit')]).filter(k=>/^(pair|game|soul:[abc]):?/.test(k)),['game:band=abc']);
  assert.deepEqual(at([act('a',0,'x'),act('b',2,'x','sit'),act('c',4,'x','sit')]),['game:x=abc']);
  // two carry a load while they walk
  assert.deepEqual(at([{...act('a',0,'x','walk'),carries:true},{...act('b',2,'x','walk'),carries:true}]),['pair:x=ab']);
  // side by side is not together, nor is an act in which nobody does anything, nor one whose Souls are far apart
  assert.ok(!at([act('a',0,undefined,'sit'),act('b',1,undefined,'sit')]).some(k=>/^(pair|game):/.test(k)));
  assert.ok(!at([act('a',0,'x','walk'),act('b',1,'x','walk')]).some(k=>/^(pair|game):/.test(k)));
  assert.ok(!at([act('a',0,'x'),act('b',90,'x')]).some(k=>/^(pair|game):/.test(k)));
});

test('#12191: among ten busy Souls two who do something together get three times a reader\'s time, and nobody here is passed over for ten minutes', () => {
  const acts=['read','eat','garden','write','play-game'];let both=0,read=0;
  for(let seed=0;seed<12;seed++){
    const d=new WorldDirector(seed,{cast:true}),shown=new Set<string>(),ids=new Set<string>();
    for(let t=0;t<600;t+=.25){
      const bodies=[...Array.from({length:10},(_,i)=>({...body('n'+i,-90+i*18,30,acts[(i+Math.floor((t+i*13)/60))%5]),acts:true})),{...body('reader',40,-40,'read'),acts:true},body('walker',-60+(t*1.3)%100,-60,'walk'),body('sitter',90,-30,'sit'),
        ...joined('x',body('a',0,0,'own-loop:3'),body('b',1,0,'own-loop:3')).map(b=>({...b,acts:true}))];
      const c=d.choose({bodies,speaking:new Map(),now:1000+t,landmarks:L}),m=c?.kind==='subjects'?c.members:[];
      for(const b of bodies)ids.add(b.id);for(const id of m)shown.add(id);
      if(m.includes('a')&&m.includes('b'))both++;if(c?.kind==='subjects'&&c.focus==='reader')read++;
    }
    assert.deepEqual([...ids].filter(id=>!shown.has(id)),[],`seed ${seed}: never on screen`);
  }
  assert.ok(both>=3*read&&read>0,`${both} against ${read}`);
});

test('#12191: a turn counts once it is on screen, not while a line is heard out; and who is in a crowd has one too', () => {
  const busy=[body('reader',60,0,'read'),body('writer',-60,30,'write'),body('gardener',0,80,'garden')].map(b=>({...b,acts:true})),longest=(idle:ReturnType<typeof body>[],lines:boolean)=>{
    const d=new WorldDirector(3,{cast:true}),last=new Map<string,number>();let worst=0;
    for(let t=0;t<1800;t+=.25){const c=d.choose({bodies:[...busy,...idle],speaking:new Map(),now:1000+t,landmarks:L,...(lines?{saying:new Map(busy.map(b=>[b.id,1000+Math.floor(t/12)*12] as const))}:{})} as DirectorInput);
      for(const b of idle){if(c?.kind==='subjects'&&c.members.includes(b.id))last.set(b.id,t);worst=Math.max(worst,t-(last.get(b.id)??0));}}
    return worst;};
  assert.ok(longest([0,1,2,3].map(i=>body('i'+i,-90+i*20,-60)),true)<=600,'lines all the time');
  assert.ok(longest([0,1,2,3].map(i=>body('i'+i,-90+i,-60)),false)<=600,'in a crowd');
});

test('#12191: more than fit are at one act: every shot has those not seen for longest, a speaker always; one key while they take turns at it', () => {
  const others=[body('reader',60,0,'read'),body('writer',-60,30,'write')].map(b=>({...b,acts:true}));
  const film=(n:number,at:(i:number,t:number)=>boolean)=>{const d=new WorldDirector(2,{cast:true}),seen=new Map<string,number>(),keys=new Set<string>();let shot='',same=0,changed=0,with0=0,shots=0;
    for(let t=0;t<900;t+=.25){const c=d.choose({bodies:[...others,...joined('x',...Array.from({length:n},(_,i)=>body('p'+i,i%5,Math.floor(i/5),at(i,t)?'own-loop:3':'sit')))].map(b=>({...b,acts:b.activity!=='sit'})),speaking:new Map(),now:1000+t,landmarks:L});
      if(c?.kind!=='subjects'||!/^(pair|game):/.test(c.key)){shot='';continue;}
      keys.add(c.key);for(const m of c.members)seen.set(m,t);const now=c.members.join();if(!shot)shots++,with0+=+c.members.includes('p0');else shot===now?same++:changed++;shot=now;}
    return {seen:seen.size,keys:[...keys],same,changed,with0,shots};};
  const dance=film(20,()=>true),lecture=film(20,i=>i===0),meal=film(12,(i,t)=>(t+i*17)%60<10);
  assert.equal(dance.seen,20);assert.equal(dance.changed,0,'nobody is exchanged while they are on screen');
  assert.equal(lecture.seen,20);assert.equal(lecture.with0,lecture.shots);assert.deepEqual(meal.keys,['game:x']);
});
test('#12191: Souls together get half the time at most and 50 s at a stretch as long as anybody else is at something, one or ten of them, however many new pictures there are; with nobody else, or one who only stands there or walks by, the camera stays', () => {
  const run = (activity: string, others: string[]) => { let share = 0, longest = 0, from = 0; const d = new WorldDirector(1, { cast: true });
    for (let t = 0; t < 1200; t += .25) {
      const bodies = [...[0, 1, 2].map((k) => ({ id: 'abc'[k]!, p: [97 + k * 1.5, 0, 58], activity, acts: true, together: 'one' })), ...others.map((a, i) => ({ id: 'other' + i, p: [20 + i * 25 + (a === 'walk' ? (t * 1.2) % 60 : 0), 0, 0], activity: a, ...(a === 'walk' || a === 'idle' ? {} : { acts: true }) }))];
      const c = d.choose({ bodies, speaking: new Map(), now: 1000 + t, landmarks: [{ id: 'v', label: 'v', p: [0, 20, 90], target: [0, 0, 60] }] } as unknown as Parameters<WorldDirector['choose']>[0]);
      if (c?.kind === 'subjects' && c.members.includes('a')) { share += .25 / 1200; longest = Math.max(longest, t - from); if ((t - from) % 9 === 0) d.noteFresh(1000 + t); } else from = t; }
    return { share, longest }; };
  const some = ['read', 'paint', 'build', 'garden', 'write'];
  for (const activity of ['dance', 'play-music', 'own-loop:3']) {
    for (const others of [['read'], ['read', 'paint'], [...some, ...some]]) { const r = run(activity, others); assert.ok(r.share > .35 && r.share < .53 && r.longest <= 56, `${activity}, ${others.length} others: ${JSON.stringify(r)}`); }
    for (const others of [[], ['idle'], ['walk']]) { const r = run(activity, others); assert.ok(r.longest > 900, `${activity}, nobody else: ${JSON.stringify(r)}`); } }
});
test('#12191: an act shown for ten minutes while nobody else was at anything rests no longer than any other once somebody is', () => {
  const d = new WorldDirector(1, { cast: true }), on: number[] = [];
  for (let t = 0; t < 900; t += .25) {
    const bodies = [...[0, 1, 2].map((k) => ({ id: 'abc'[k]!, p: [97 + k * 1.5, 0, 58], activity: 'dance', acts: true, together: 'one' })), { id: 'other', p: [20, 0, 0], ...(t < 600 ? { activity: 'idle' } : { activity: 'read', acts: true }) }];
    const c = d.choose({ bodies, speaking: new Map(), now: 1000 + t, landmarks: [{ id: 'v', label: 'v', p: [0, 20, 90], target: [0, 0, 60] }] } as unknown as Parameters<WorldDirector['choose']>[0]);
    if (c?.kind === 'subjects' && c.members.includes('a')) { on.push(t); if (t % 9 === 0) d.noteFresh(1000 + t); } }
  const late = on.filter((t) => t >= 600), gaps = late.slice(1).map((t, i) => t - late[i]!); assert.ok(on.filter((t) => t < 600).length / 2400 > .95);
  assert.ok(Math.max(...gaps) > 40 && Math.max(...gaps) < 75, `away for ${Math.max(...gaps)} s`); assert.ok(late.length / 1200 > .35, `share ${late.length / 1200}`);
});
