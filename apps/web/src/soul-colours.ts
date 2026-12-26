/** #10938: one colour a Soul on the whole page, for its name in the conversation panel, in the subtitles and for the mark over its head.
 *  It is the Soul's own (threadSoulColours), unless somebody it talks with, met earlier on this page, has it or one much like it:
 *  then the next free one, and that is its colour everywhere. */
import {threadSoulColours,type DialogueThread} from './dialogue-threads.ts';

const panelColours=(ids:string[])=>[...threadSoulColours({members:ids,lines:[]} as unknown as DialogueThread).values()];
/** All the colours there are, in the panel's order. */
export const COLOURS:readonly string[]=panelColours([...'abcdefgh']);
const rgb=(c:string)=>[1,3,5].map(i=>parseInt(c.slice(i,i+2),16));
export const alike=(a:string,b:string)=>Math.hypot(...rgb(a).map((v,i)=>v-rgb(b)[i]))<100;

export class SoulColours{
 private colours=new Map<string,string>();private with=new Map<string,Set<string>>();
 /** The colours of `ids`, who are in one conversation. The first asked for keep theirs when others join. */
 of(ids:readonly string[]):Map<string,string>{
  let news=false;
  for(const id of ids){if(!this.with.has(id)){this.with.set(id,new Set());news=true;}const w=this.with.get(id)!;for(const o of ids)if(o!==id&&!w.has(o)){w.add(o);news=true;}}
  if(news){
   const done=new Map<string,string>();
   for(const [id,others] of this.with){   // in the order met: a later one steps aside for an earlier one, never the other way
    const own=panelColours([id])[0],from=COLOURS.indexOf(own),next=[own,...COLOURS.slice(from+1),...COLOURS.slice(0,from)],used=[...others].flatMap(o=>done.get(o)??[]);
    done.set(id,next.find(c=>!used.some(u=>alike(u,c)))??next.find(c=>!used.includes(c))??own);
   }
   this.colours=done;
  }
  return new Map(ids.map(id=>[id,this.colours.get(id)!]));
 }
}
export const soulColours=new SoulColours();
