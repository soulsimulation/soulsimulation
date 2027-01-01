// #6518: three short things an owner can ask its Soul, under an empty message box. They never name a thing, a seat or a
// place, so they can never name scenery or a taken seat (#6417): only another Soul's name is filled in, rendered as text.
import {local} from '../start/browser-storage.ts';
import {newest,readBody,type Body} from './soul-state.ts';

export const ASK_LOOK='Look around and tell me what you can do here.';
export const ASK_WALK='Walk somewhere new and tell me what you find.';
export const ASK_TRY='Find something you can use and try it.';
/** The asks show until the owner has sent this Soul this many messages in this page (typed or tapped). */
export const ASK_SENDS=3;
const nameOf=(v:unknown)=>typeof v==='string'?v.replace(/[\u0000-\u001f\u007f-\u009f]+/g,' ').replace(/\s{2,}/g,' ').trim().slice(0,80):''; // eslint-disable-line no-control-regex

/** `others`: the other awake Souls, nearest first (name only). `met`: this Soul has spoken to them already, so no greeting is asked for. */
export function soulAsks({others}:{others:readonly {name?:string;met?:boolean}[]}):string[]{
 const name=others.filter(o=>!o.met).map(o=>nameOf(o.name)).find(Boolean);
 return [ASK_LOOK,name?`Go and say hello to ${name}.`:ASK_WALK,ASK_TRY];
}

type Other={id:string;name?:string;body?:unknown;entityId?:string};
/** The other Souls that are awake (an idle body is awake; an unknown one is not counted), nearest to `self` first where
 *  both places are known, else in the list's own order. */
export function awakeOthers(selfId:string,souls:Iterable<Other>,bodies:ReadonlyMap<string,Body>,at:(s:Other)=>readonly number[]|null|undefined):Other[]{
 const list=[...souls],self=list.find(s=>s.id===selfId),here=self?at(self):null;
 const awake=list.filter(s=>{if(s.id===selfId)return false;const b=newest(readBody(s.body),bodies.get(s.id)??null);return b?.state==='awake'||b?.state==='idle';});
 if(!here)return awake;
 const d=(s:Other)=>{const p=at(s);return p?Math.hypot(p[0]-here[0],p[2]-here[2]):Infinity;};
 return awake.map((s,i)=>({s,i,d:d(s)})).sort((a,b)=>a.d-b.d||a.i-b.i).map(x=>x.s);
}

const spokenTo=new Map<string,Set<string>>();
const idOf=(v:unknown)=>typeof (v as {soulId?:unknown}|null|undefined)?.soulId==='string'?(v as {soulId:string}).soulId:'';
/** The Souls `selfId` has spoken to, as far as this page has seen: heard its words with nobody else by, or were named in
 *  them, or are in a conversation it said something in. Kept for the page, as the lines themselves roll away. */
export function metBy(selfId:string,lines:readonly unknown[],others:readonly {id:string;name?:string}[]):ReadonlySet<string>{
 let met=spokenTo.get(selfId);if(!met)spokenTo.set(selfId,met=new Set());
 const inside=new Map<string,Set<string>>(),said=new Set<string>();
 for(const l of lines as readonly Record<string,unknown>[]){
  if(l?.kind==='speech'&&idOf(l.from)===selfId){
   const heard=Array.isArray(l.heardBy)?l.heardBy as unknown[]:[],words=` ${typeof l.text==='string'?l.text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu,' '):''} `;
   for(const o of others){const name=nameOf(o.name).toLowerCase().replace(/[^\p{L}\p{N}]+/gu,' ').trim();if(heard.includes(o.id)&&(heard.length===1||(name&&words.includes(` ${name} `))))met.add(o.id);}
  }else if(typeof l?.conversation==='string'){   // its members and its turns come as lines of their own (take-talk.ts)
   if(l.kind==='conversation.member'&&l.change==='joined'){const ids=inside.get(l.conversation)??new Set<string>();ids.add(idOf(l.soul));inside.set(l.conversation,ids);}
   else if(idOf(l.kind==='conversation.talking'?l.from:l.kind==='conversation.turn'?(l.turn as {from?:unknown}|undefined)?.from:null)===selfId)said.add(l.conversation);
  }
 }
 for(const c of said)for(const id of inside.get(c)??[])if(id&&id!==selfId)met.add(id);
 return met;
}

// Sends this page made, per box (a remount keeps the count); the "×" per Soul in localStorage, or for the page only.
const sent=new Map<string,number>(),closedHere=new Set<string>(),asked=new Map<string,Set<string>>();
const KEY='sim.asks.closed.';
export const asksSent=(key:string)=>sent.get(key)??0;
export const countAskSend=(key:string)=>{const n=asksSent(key)+1;sent.set(key,n);return n;};
/** An ask the owner has sent goes away; the others stay. */
export const askSaid=(key:string,text:string)=>{const s=asked.get(key)??new Set<string>();s.add(text);asked.set(key,s);};
export const asksLeft=(key:string,asks:readonly string[])=>asks.filter(a=>!asked.get(key)?.has(a));
export function asksClosed(key:string):boolean{
 if(closedHere.has(key))return true;
 try{return local()?.getItem(KEY+key)==='1';}catch{return false;}
}
export function closeAsks(key:string){
 closedHere.add(key);
 try{local()?.setItem(KEY+key,'1');}catch{/* storage blocked or full: hidden for this page only (#6355) */}
}
