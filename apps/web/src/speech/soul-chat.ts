/** Soul chat: every line said aloud anywhere in the world, whoever the camera is on, and between them what the Souls do (world-log.ts), newest last. The dialogue store (dialogue-threads.ts)
 *  fills it from the page's one feed with public `speech` alone: a private or sealed conversation never comes here. Pure. */
export type ChatRow={key:string;kind:'said'|'came'|'did';tick:number;at:number;soulId:string;name:string;text:string;
 /** Said before the page looked (the server's replay, or this tab's kept lines). */
 replay:boolean;
 /** Where it was said, metres, and the name of that place; undefined: not looked up yet, null: not known. */
 p?:readonly[number,number,number]|null;place?:string|null;
 /** Something done (`text`: the words behind the names): who did it, who was in it already, its words for one or several (`fill`), whom or what it was done to. `over`: the
  *  words stand alone, `who` were in it. */
 who?:{id:string;name:string}[];with?:{id:string;name:string}[];form?:string;to?:{id:string;name:string};thing?:{id:string;name:string;p:readonly[number,number,number]|null};over?:boolean};
/** What is kept, however long the page runs. */
export const CHAT_ROWS=300;
type Channel={kind?:unknown;private?:unknown;base?:unknown}|null|undefined;
/** Whether a line may come into the chat: only what is known to be public (said to whoever is near, or to an audience in the open). Anything else,
 *  a channel nobody has heard of too, stays out. */
export function saidAloud(m:{readonly[k:string]:unknown}):boolean{
 const ch=m.channel as Channel,open=(c:Channel)=>c?.kind==='earshot'&&!c.private;
 return !m.private&&!m.sealed&&(open(ch)||ch?.kind==='audience'&&!ch.private&&open(ch.base as Channel));
}
/** Lines of one Soul shown in a row; more of them are folded. */
export const CHAT_RUN=5;
const GROUP_GAP_MS=5*60_000,SETTLE_MS=15_000,STAYS_MS=3_000;

export class SoulChatLog{
 rows:ChatRow[]=[];version=0;
 private known=new Set<string>();private coming=new Map<string,number>();private settled:number|null=null;
 add(row:ChatRow){
  let i=this.rows.length;while(i>0&&(this.rows[i-1]!.at>row.at||this.rows[i-1]!.at===row.at&&this.rows[i-1]!.tick>row.tick))i--;
  this.rows.splice(i,0,row);if(this.rows.length>CHAT_ROWS)this.drop();this.version++;
 }
 /** One goes: the oldest, but while one Soul has more than a third of the chat its oldest, so that nobody talks the others out of it. */
 private drop(){
  const n=new Map<string,number>();for(const r of this.rows)n.set(r.soulId,(n.get(r.soulId)??0)+1);
  const [most,count]=[...n].reduce((a,b)=>b[1]>a[1]?b:a);this.rows.splice(count>CHAT_ROWS/3?this.rows.findIndex(r=>r.soulId===most):0,1);
 }
 /** Who is in the world now (id, public name). Those there as the page opens, or as it comes back from sleep (`settle`), are known without a word;
  *  who comes later has come to the world, once. Nobody is said to have left: a body the page isn't told of may still be there. */
 present(souls:Iterable<readonly[string,string]>,tick:number,now:number){
  const here=new Map(souls);if(!here.size)return;
  this.settled??=now+SETTLE_MS;
  for(const id of this.coming.keys())if(!here.has(id))this.coming.delete(id);
  for(const [id,name] of here){
   if(this.known.has(id))continue;if(now<this.settled){this.known.add(id);continue;}
   const since=this.coming.get(id);if(since===undefined){this.coming.set(id,now);continue;}
   if(now-since<STAYS_MS)continue;
   this.coming.delete(id);this.known.add(id);this.add({key:'came:'+id,kind:'came',tick,at:since,soulId:id,name,text:'',replay:false,p:null,place:null});
  }
 }
 settle(now:number){if(this.settled!==null)this.settled=now+SETTLE_MS;}
}

export type ChatGroup={key:string;kind:ChatRow['kind'];soulId:string;name:string;at:number;place:string|null;
 /** `more` lines are folded after the first. */
 lines:ChatRow[];more:number;/** How many are in it, of something done: it grows. */size?:number};
/** Lines of one Soul in a row are one group. `open`: the groups (by key) somebody unfolded. */
export function chatGroups(rows:readonly ChatRow[],open:ReadonlySet<string>=new Set()):ChatGroup[]{
 const out:ChatGroup[]=[];
 for(const r of rows){
  const g=out.at(-1),last=g?.lines.at(-1);
  const same=!!g&&r.kind==='said'&&g.kind==='said'&&g.soulId===r.soulId&&r.at-last!.at<GROUP_GAP_MS&&(g.lines.length>=CHAT_RUN||!r.place||!g.place||r.place===g.place);
  if(same){g.lines.push(r);g.place??=r.place??null;}else out.push({key:r.key,kind:r.kind,soulId:r.soulId,name:r.name,at:r.at,place:r.place??null,lines:[r],more:0,size:r.who?.length});
 }
 for(const g of out)if(g.lines.length>CHAT_RUN+1&&!open.has(g.key)){g.more=g.lines.length-CHAT_RUN;g.lines=[g.lines[0]!,...g.lines.slice(1-CHAT_RUN)];}
 return out;
}

/** A very long line is cut, at a word where there is one. */
export const LONG_LINE=420;
export const shortLine=(t:string):string|null=>{if(t.length<=LONG_LINE+40)return null;const cut=t.slice(0,LONG_LINE),w=cut.lastIndexOf(' ');return (w>LONG_LINE*.6?cut.slice(0,w):cut)+'…';};
