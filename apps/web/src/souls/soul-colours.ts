/** #10938: the colours of Souls' names, one rule for the conversation panel, the subtitles and the mark over a speaker's head.
 *  A Soul has one colour (at first threadSoulColours') wherever it can. In one conversation no two share one, nor have two much alike
 *  while there is another left: who comes later steps aside, and keeps that colour as long as the conversation lasts, and in the next. */
import {threadSoulColours,type DialogueThread} from '../speech/dialogue-threads.ts';

const panelColours=(ids:string[])=>[...threadSoulColours({members:ids,lines:[]} as unknown as DialogueThread).values()];
/** All the colours there are, in the panel's order. */
export const COLOURS:readonly string[]=panelColours([...'abcdefgh']);
const rgb=(c:string)=>[1,3,5].map(i=>parseInt(c.slice(i,i+2),16));
export const alike=(a:string,b:string)=>Math.hypot(...rgb(a).map((v,i)=>v-rgb(b)[i]))<100;
const ownColour=(id:string)=>panelColours([id])[0];

/** `ids`, who are in one conversation, each with its colour. `kept`: those who have one there already; it is theirs still. `wish`: the
 *  colour one would have (its own by default). More than eight in one conversation: the ninth shares one. */
export function coloursFor(ids:readonly string[],kept:ReadonlyMap<string,string>=new Map(),wish:(id:string)=>string=ownColour):Map<string,string>{
 const out=new Map<string,string>();
 for(const id of ids){const c=kept.get(id);if(c&&![...out.values()].includes(c))out.set(id,c);}
 // those who may come back count too, while there is a colour left
 const gone=[...kept].filter(([id])=>!out.has(id)).map(([,c])=>c);
 for(const id of ids)if(!out.has(id)){const own=wish(id),from=COLOURS.indexOf(own),next=[own,...COLOURS.slice(from+1),...COLOURS.slice(0,from)],here=[...out.values()],used=[...here,...gone];
  out.set(id,next.find(c=>!used.some(u=>alike(u,c)))??next.find(c=>!used.includes(c))??next.find(c=>!here.some(u=>alike(u,c)))??next.find(c=>!here.includes(c))??own);}
 return out;
}
/** The colours in each conversation, kept while the page holds it. */
export class SoulColours{
 private talks=new Map<string,Map<string,string>>();private last=new Map<string,string>();
 /** The colour `id` had in the newest conversation it came into, or its own. */
 liked=(id:string)=>this.last.get(id)??ownColour(id);
 of(ids:readonly string[],talk=[...ids].sort().join()):Map<string,string>{
  const was=this.talks.get(talk),now=coloursFor(ids,was,this.liked);for(const [id,c] of now)if(was?.get(id)!==c)this.last.set(id,c);this.talks.delete(talk);this.talks.set(talk,new Map([...was??[],...now]));
  if(this.talks.size>200)this.talks.delete(this.talks.keys().next().value!);
  return now;
 }
}
export const soulColours=new SoulColours();

/** Soul chat and the subtitles of its page: the colour a name first stands there in is its colour as long as the page lives. Who comes new
 *  takes a colour nobody has, its own where it can; when all are given, the one whose holders stand farthest from it in the chat. */
export class KeptColours{
 private given=new Map<string,string>();
 get used(){return this.given.size>0;}
 /** `ids`: as they stand in the chat, newest first. */
 of(ids:readonly string[]):ReadonlyMap<string,string>{
  ids.forEach((id,i)=>{if(this.given.has(id))return;
   const at=new Map(ids.map((o,k)=>[o,k])),away=new Map<string,number>();for(const [o,c] of this.given)away.set(c,Math.min(away.get(c)??Infinity,Math.abs((at.get(o)??ids.length+COLOURS.length)-i)));
   const far=(c:string)=>away.get(c)??Infinity,most=Math.max(...COLOURS.map(far)),from=COLOURS.indexOf(soulColours.liked(id)),free=[...COLOURS.slice(from),...COLOURS.slice(0,from)].filter(c=>far(c)===most);
   this.given.set(id,free.find(c=>![...away.keys()].some(u=>u!==c&&alike(u,c)))??free[0]);});
  return new Map(ids.map(id=>[id,this.given.get(id)!]));
 }
}
export const chatNames=new KeptColours();
