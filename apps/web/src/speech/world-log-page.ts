/** The world's log on the page (world-log.ts): twice a second it reads what the page is told anyway (camera/follow-page.ts) at the picture's moment. It
 *  asks the world for nothing. */
import {loadAlone} from '../start/quietly.ts';
import {buildNodes} from '../v2-engine/creator-build.ts';
import {kindCards} from '../v2-engine/thing-facts.ts';
import type {NodeRec} from '../v2-engine/source/source.ts';
import {TICK_US} from '../v2-engine/tick.ts';
import {placedOf} from '../v2-engine/world-state.ts';
import type {SoulChatLog} from './soul-chat.ts';
import {WorldLog,thingName,type LogSoul} from './world-log.ts';

export type LogBody=LogSoul&{entity:string;/** Undefined: not told. */asleep?:boolean};
const LOOK_MS=500,WHISPERS_US=60e6;
/** `read`: the picture's tick and who is in the world; null while there is no picture of the present. */
export function keepWorldLog(log:SoulChatLog,read:()=>{tick:number;bodies:readonly LogBody[]}|null,came:()=>void):()=>void{
 const own=new WorldLog(log);let page:typeof import('../camera/follow-page.ts')|null=null,cards:Awaited<ReturnType<typeof kindCards>>={},off=false;
 void loadAlone(()=>import('../camera/follow-page.ts')).then(m=>{page=m;},()=>{});void kindCards().then(c=>{cards=c;});
 const byKind=new Map<string,string|null>(),card=(kind:string)=>{let c=byKind.get(kind);if(c===undefined){const k=kind.replace(/_activity$/,''),key=Object.keys(cards).find(x=>x.slice(x.indexOf(':')+1)===k);c=key?cards[key]![0]:null;if(Object.keys(cards).length)byKind.set(kind,c);}return c;};
 const timer=setInterval(()=>{
  const now=read(),w=page?.world(),nodes=buildNodes() as ReadonlyMap<string,NodeRec>|null;if(off||!now||!w||!nodes||document.hidden)return;
  const t=now.tick*TICK_US,souls=new Map<string,LogSoul>(),asleep=new Map<string,boolean>();
  for(const b of now.bodies){const n=page!.nodeFor(w,b.entity);if(n)souls.set(n,{id:b.id,name:b.name});if(b.asleep!==undefined)asleep.set(b.id,b.asleep);}
  const names=new Map(now.bodies.map(b=>[b.id,b.name] as const));
  if(own.look({t,tick:now.tick,now:Date.now(),facts:w.facts.happenings,soul:id=>souls.get(id)??null,name:id=>names.get(id)??null,asleep,card,
   thing:id=>{const n=nodes.get(id),name=n&&thingName(n);return name?{name,p:placedOf(nodes,id)?.p??null}:null;},
   private:id=>{const c=w.facts.of(id)?.conversation;return !!c&&Math.abs(t-c.at)<WHISPERS_US;}}))came();
 },LOOK_MS);
 return()=>{off=true;clearInterval(timer);};
}
