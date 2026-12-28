/** #10938: the colours of Souls' names, one rule for the conversation panel, the subtitles and the mark over a speaker's head.
 *  A Soul has one colour (at first threadSoulColours') wherever it can. In one conversation no two share one, nor have two much alike
 *  while there is another left: who comes later steps aside, and keeps that colour as long as the conversation lasts, and in the next. */
import {participants,threadSoulColours,type DialogueThread} from './dialogue-threads.ts';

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
/** The colours of those whose lines are `up` as subtitles: the panel's, unless two of them have one much alike. The dock hands it to the
 *  subtitles: what their late part imports itself moves into the script all late parts share (#11039). */
export const coloursUp=(up:readonly {soulId:string;thread:string}[],kept:ReadonlyMap<string,string>,threads:readonly DialogueThread[])=>coloursFor(up.map(u=>u.soulId),kept,id=>{
 const t=threads.find(t=>t.id===up.find(u=>u.soulId===id)?.thread);return (t?soulColours.of(participants(t),t.id).get(id):undefined)??soulColours.liked(id);});
