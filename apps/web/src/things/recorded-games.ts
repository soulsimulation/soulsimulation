import type {SampledEntity} from '../replay/take/replay.ts';
import {FEET_ON} from '../people/foot-points.ts';
import {crankTurn,drawnWays,goneAt} from '../people/way-gone.ts';
import {STEERING_HANDS,type Round} from './round-thing.ts';
import {thrownHands} from '../people/thrown-hands.ts';
import {juggleBalls,juggleHand,type JuggleV1} from './items/juggle-pattern.ts';
export type RecordedGame={kind:'frisbee'|'petanque'|'volleyball';group:string;players:string[];flightPolicy?:'clear-v1';since?:number;joinedAt?:number;releaseTick?:number;releaseFrameTick?:number;releaseFrom?:number;waiting?:boolean;from?:string;to?:string|null;throwTick?:number;landTick?:number;turn?:number;end?:number;jack?:[number,number];at?:[number,number];boules?:{by:string;at:[number,number]}[]};
const obj=(v:unknown):v is Record<string,unknown>=>!!v&&typeof v==='object'&&!Array.isArray(v);
const finite=(v:unknown):v is number=>typeof v==='number'&&Number.isFinite(v);
const v2=(v:unknown):v is [number,number]=>Array.isArray(v)&&v.length===2&&v.every(finite);
/** Only sampled discrete state is authoritative. Never derive a game from nearby people. */
export function recordedGame(value:unknown):RecordedGame|null{
 if(!obj(value)||!['frisbee','petanque','volleyball'].includes(String(value.kind))||typeof value.group!=='string'||!value.group||!Array.isArray(value.players)||!value.players.every(p=>typeof p==='string')||value.players.length>50)return null;
 if(value.waiting!==true&&(!finite(value.throwTick)||!finite(value.landTick)||value.landTick<=value.throwTick||typeof value.from!=='string'||!value.players.includes(value.from)))return null;
 for(const key of ['since','joinedAt','releaseTick','releaseFrameTick','releaseFrom'])if(value[key]!==undefined&&!finite(value[key]))return null;
 if(value.flightPolicy!==undefined&&value.flightPolicy!=='clear-v1')return null;
 if(value.to!==undefined&&value.to!==null&&(typeof value.to!=='string'||!value.players.includes(value.to)))return null;
 for(const key of ['jack','at'])if(value[key]!==undefined&&!v2(value[key]))return null;
 if(value.boules!==undefined&&(!Array.isArray(value.boules)||value.boules.length>100||!value.boules.every(b=>obj(b)&&typeof b.by==='string'&&v2(b.at))))return null;
 return value as RecordedGame;
}
export type GameObject={key:string;kind:RecordedGame['kind']|'jack';p:[number,number,number];flight:boolean;progress:number};
/** Release/catch landmarks fit the shared1.34m shoulder/0.62m arm model. */
export function gameContact(kind:RecordedGame['kind']){return kind==='volleyball'?{forward:.2,height:1.85}:kind==='petanque'?{forward:.32,height:.92}:{forward:.43,height:1.05};}
export type JuggledBall={key:string;p:[number,number,number];color?:string};
/** #441: the balls of every juggling body, and the sets they stand in for (each set is drawn whole or as balls, never both). */
export function recordedJuggles(entities:Readonly<Record<string,SampledEntity>>,absoluteTick:number):{balls:JuggledBall[];sets:Set<string>}{
 const balls:JuggledBall[]=[],sets=new Set<string>();
 for(const [id,e] of Object.entries(entities)){const s=e.state.juggleV1 as JuggleV1|undefined;if(!s)continue;
  const at=juggleBalls(s,absoluteTick,e.p,e.yaw);if(!at)continue;sets.add(s.item);
  at.forEach((p,i)=>balls.push({key:id+':juggle:'+i,p,...(s.colors?{color:s.colors[i]}:{})}));}
 return {balls,sets};
}
/** #5064: a juggling body's two hand targets now (world m), from its recorded juggle and the clock alone, so a seek
 *  draws what playing through draws; null when it is not juggling. */
export function juggledHands(state:Readonly<Record<string,unknown>>,absoluteTick:number,p:readonly number[],yaw:number):{left:[number,number,number];right:[number,number,number]}|null{
 const s=state.juggleV1 as JuggleV1|null|undefined;if(!s||typeof s!=='object'||typeof s.item!=='string'||(s.hand!=='left'&&s.hand!=='right')||!Number.isFinite(s.startTick))return null;
 return {left:juggleHand(s,'left',absoluteTick,p,yaw) as [number,number,number],right:juggleHand(s,'right',absoluteTick,p,yaw) as [number,number,number]};
}
/** How long the hands take to it once the body sits, s. */
const HANDS_ON=.4;
/** #4932: the two hand targets (world m) of a body that steers a thing, on the grip the world's entry declares (`steersBy`: how
 *  far ahead of the body's ground point, how high, how far to its right), and how far they have come to it. #11076: where its entry draws a round thing there (`rounds`, left and
 *  right, in the same axes: a wheel's rim, a handlebar), each hand is on that, and which way it runs and how thick it is goes along. */
export function steeringHands(state:Readonly<Record<string,unknown>>,timeUs:number,p:readonly number[],yaw:number):{hands:{left?:[number,number,number];right:[number,number,number]};carryWeight:number;rounds?:{left:Round|null;right:Round|null};rider?:true}|null{
 const s=state.steersBy as {at?:unknown;since?:unknown;rounds?:unknown;rider?:unknown}|null|undefined;
 if(!s||!Array.isArray(s.at)||s.at.length!==3||!s.at.every(finite)||!finite(s.since))return thrownHands(state,timeUs,p,yaw); // #12206
 const [ahead,up,right]=s.at as [number,number,number],[c,n]=[Math.cos(yaw),Math.sin(yaw)];
 const at=(side:number):[number,number,number]=>{const r=right+side*STEERING_HANDS/2;return [p[0]+c*ahead-n*r,p[1]+up,p[2]+n*ahead+c*r];};
 const k=Math.min(1,Math.max(0,(timeUs/1e6-s.since/1e6)/HANDS_ON));
 const three=(v:unknown):v is [number,number,number]=>Array.isArray(v)&&v.length===3&&v.every(finite);
 const round=(v:unknown):Round|null=>{const q=v as Round|null;return q&&three(q.at)&&three(q.along)&&finite(q.r)?{at:[p[0]+c*q.at[0]-n*q.at[2],p[1]+q.at[1],p[2]+n*q.at[0]+c*q.at[2]],along:[c*q.along[0]-n*q.along[2],q.along[1],n*q.along[0]+c*q.along[2]],r:q.r}:null;};
 const [left,far]=Array.isArray(s.rounds)?[round(s.rounds[0]),round(s.rounds[1])]:[null,null];
 return {hands:{left:left?.at??at(-1),right:far?.at??at(1)},carryWeight:k*k*(3-2*k),...(left||far?{rounds:{left,right:far}}:{}),...(s.rider===true?{rider:true}:{})};
}
/** #10414: the two foot targets (world m) of a body that pedals a thing: the points of its pedals the world's entry declares
 *  (`pedals`, each as `steersBy` has its grip, and where the thing's own middle is: how far ahead, how far to the right),
 *  carried round by the turn its cranks are drawn with where the thing now is. A pedal stays level: its top is over its axle
 *  as far as it was built. #12076: feet that lie along a slope have no such middle (`of`), and stay where they are,
 *  over the `floor` they come to. */
export function pedallingFeet(state:Readonly<Record<string,unknown>>,timeUs:number,p:readonly number[],yaw:number,ways:ReadonlyMap<string,Parameters<typeof goneAt>[0]>=drawnWays):{left:[number,number,number];right:[number,number,number];weight:number}|null{
 const s=state.pedals as {at?:unknown;of?:unknown;floor?:unknown;since?:unknown;until?:unknown}|null|undefined,three=(a:unknown):a is [number,number,number]=>Array.isArray(a)&&a.length===3&&a.every(finite);
 if(!s||!Array.isArray(s.at)||s.at.length!==2||!s.at.every(three)||s.of!==undefined&&(!Array.isArray(s.of)||!s.of.every(finite))||!finite(s.since))return null;
 const [a,b]=s.at as [[number,number,number],[number,number,number]],[ahead,right]=(s.of??[0,0]) as [number,number],[c,n]=[Math.cos(yaw),Math.sin(yaw)];
 const way=s.of&&typeof state.seatIn==='string'?ways.get(state.seatIn):undefined,turn=way?crankTurn(goneAt(way,p[0]+c*ahead-n*right,p[2]+n*ahead+c*right,c,n)):0;
 const least=finite(s.floor)?s.floor:-Infinity,mid=[(a[0]+b[0])/2,(a[1]+b[1])/2],[ct,st]=[Math.cos(turn),Math.sin(turn)];
 const at=(q:readonly number[]):[number,number,number]=>{const f=q[0]-mid[0],u=q[1]-mid[1],fwd=mid[0]+u*st+f*ct,up=mid[1]+u*ct-f*st;return [p[0]+c*fwd-n*q[2],Math.max(least,p[1]+up),p[2]+n*fwd+c*q[2]];};
 const ease=(us:number)=>{const k=Math.min(1,Math.max(0,us/1e6/FEET_ON));return k*k*(3-2*k);};
 const [left,far]=a[2]<b[2]?[a,b]:[b,a];
 return {left:at(left),right:at(far),weight:finite(s.until)?1-ease(timeUs-s.until):ease(timeUs-s.since)};
}
/** Pooled game props are a replay-stable depiction of logged turns; no collision/score simulation. */
export function recordedGameObjects(entities:Readonly<Record<string,SampledEntity>>,absoluteTick:number):GameObject[]{
 const groups=new Map<string,RecordedGame>();
 for(const e of Object.values(entities)){const g=recordedGame(e.state.game);if(g&&g.releaseTick===undefined&&!groups.has(g.group))groups.set(g.group,g);}
 const out:GameObject[]=[];
 for(const g of groups.values()){
  const a=g.from?entities[g.from]:null,b=g.to?entities[g.to]:null;
  // Courts on a platform follow the recorded player's feet; no global y=0 assumption.
  const floor=a?.p[1]??entities[g.players[0]]?.p[1]??0;
  if(g.kind==='petanque'){
   if(g.jack)out.push({key:g.group+':jack',kind:'jack',p:[g.jack[0],floor+.025,g.jack[1]],flight:false,progress:1});
   g.boules?.forEach((boule,i)=>out.push({key:g.group+':boule:'+i,kind:'petanque',p:[boule.at[0],floor+.045,boule.at[1]],flight:false,progress:1}));
  }
  if(g.waiting||!a||g.throwTick===undefined||g.landTick===undefined||absoluteTick<g.throwTick||absoluteTick>=g.landTick)continue;
  const u=(absoluteTick-g.throwTick)/(g.landTick-g.throwTick),{forward,height}=gameContact(g.kind);
  const from:[number,number,number]=[a.p[0]+Math.cos(a.yaw)*forward,a.p[1]+height,a.p[2]+Math.sin(a.yaw)*forward];
  const to:[number,number,number]|null=g.kind==='petanque'&&g.at?[g.at[0],floor+.045,g.at[1]]:b?[b.p[0]+Math.cos(b.yaw)*forward,b.p[1]+height,b.p[2]+Math.sin(b.yaw)*forward]:null;
  if(!to)continue;const arc=g.kind==='volleyball'?2.6:g.kind==='petanque'?1.1:.35;
  const p=from.map((v,i)=>v+(to[i]-v)*u) as [number,number,number];p[1]+=4*arc*u*(1-u);
  out.push({key:g.group+':flight',kind:g.kind,p,flight:true,progress:u});
 }
 return out;
}
