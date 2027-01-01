/** The world's log: what the Souls do, as quiet lines among what they say (soul-chat.ts). Made of what the page is told as any visitor is
 *  (camera/happenings.ts): what several begin together, what one does to its end, who sits down, gives, falls asleep. What was said or done in
 *  private is not in it. In a busy minute the small things stay out first, so that the talk stays readable. Pure. */
import {activityWords,knownPlace,looksLikeId} from '../places/place-names.ts';
import type {Happenings} from '../camera/happenings.ts';
import type {ChatRow,SoulChatLog} from './soul-chat.ts';

type Point=readonly[number,number,number];
export type LogSoul={id:string;name:string};
export type LogView={
 /** The picture's moment: world µs, its tick, and the page's clock, ms. */
 t:number;tick:number;now:number;
 facts:Pick<Happenings,'now'|'over'|'done'>;
 /** The Soul whose body this node is; null: nobody's, or not in the world. */
 soul:(body:string)=>LogSoul|null;
 /** A thing by its node, as people call it, and where it is; null: the ground, or nothing that is there. */
 thing:(node:string)=>{name:string;p:Point|null}|null;
 /** Whether this body is in a private talk now: nothing it does is told then. */
 private:(body:string)=>boolean;
 /** The one line a kind has for people, "A dance for two to eight…"; null while not known. */
 card:(kind:string)=>string|null;
 /** A Soul's public name; null: not in the world. */
 name:(soulId:string)=>string|null;
 /** Who is asleep now, by Soul; absent: not in the world, or not told. */
 asleep:ReadonlyMap<string,boolean>;
};

const S=1e6;
/** One who joins this soon is named in the line that said it began; later, in a line of its own. */
const TOGETHER_S=60;
/** The end of something joint is told when it went on for this long; a seat when it is kept this long. */
const LONG_S=60,SITS_S=8;
/** The same Soul at the same thing is told of again after this long without it. */
const AGAIN_MS=5*60_000;
/** Others who do the same at the same thing come into its line this long. */
const ALSO_MS=45_000;
/** Lines in the last minute, talk included, up to which each kind is still told: small gestures, seats and leaves, deeds, what several do. */
export const ROOM=[6,10,15,30] as const;
const MINUTE=60_000;

const plain=(kind:string)=>kind.split('@')[0]!.split(':').pop()!.replace(/_activity$/,'');
const spaced=(k:string)=>k.replace(/[-_]+/g,' ').trim();
const third=(v:string)=>/(s|sh|ch|x|z|o)$/.test(v)?`${v}es`:/[^aeiou]y$/.test(v)?`${v.slice(0,-1)}ies`:`${v}s`;
const a=(w:string)=>`${/^[aeiou]/i.test(w)?'an':'a'} ${w}`;
/** Which side, end or place of a thing: for the one who does it, not for who reads it. */
const WHICH=/[-_](side|end|seat|slot|place)([-_]([a-z]|\d+))?$|[-_]\d+$/;
/** An act's name ends in such a word when what it is done to belongs behind it: "waves at Vida". */
const TO=/ (at|to|with)$/;

/** An act's public name as words of one who does it, or of several: `add_fuel` "adds fuel", "add fuel". Null: no words. */
export function actWords(act:string,several:boolean):string|null{
 const t=spaced(act.replace(WHICH,''));if(!/^[a-z][a-z ]{1,40}$/.test(t))return null;
 const [verb,...rest]=t.split(' ');return [several?verb:third(verb!),...rest].join(' ');
}
/** What several do together, as words behind their names, and as a thing with its article left out: `partner_dance` "started a partner dance",
 *  "partner dance". `card`: the kind's line for people, which tells a noun from a deed. */
export function jointWords(kind:string,card:string|null):{do:string;noun:string}{
 const k=plain(kind),bare=spaced(k).replace(/^play /,''),noun=bare.replace(/ (together|to each other)$/,'');
 if(/_(together|to_each_other)$/.test(k))return {do:bare,noun};
 const words=activityWords(k.replaceAll('_','-'));if(/^[A-Z][a-z-]+ing\b/.test(words))return {do:`are ${words[0]!.toLowerCase()}${words.slice(1)}`,noun};
 return {do:/ an? /.test(bare)?bare:new RegExp(`^an? ${bare}\\b`,'i').test(card??'')?`started ${a(bare)}`:`started: ${bare}`,noun};
}
/** A thing as people call it: the name its maker or the page has for it, else its kind's words. */
export function thingName(n:{kind:string;placeName?:string|null;name?:string|null}):string|null{
 const k=plain(n.kind);if(/^(ground|floor|world|root|level|room|storey|humanoid|body)$/.test(k))return null;
 const own=(s:string|null|undefined)=>{const t=s?.replace(/\s*\([^()]*\)\s*$/,'').trim();return !t?null:knownPlace(t)??(looksLikeId(t)||/^[a-z0-9]+$/.test(t)||/_|[0-9a-f]{8,}/.test(t)?null:t);};
 const w=spaced(k);return own(n.placeName)??own(n.name)??(w?w[0]!.toUpperCase()+w.slice(1):null);
}
/** Names in a row: "Ann", "Ann and Bo", "Ann, Bo and Cy"; from `most`+2 on the rest are counted. */
export function nameParts<T>(who:readonly T[],most=4):{who:T;before:string}[]{
 const shown=who.length>most+1?who.slice(0,most):who,more=who.length-shown.length;
 return shown.map((w,i)=>({who:w,before:i===0?'':i===shown.length-1&&!more?' and ':', '}));
}
export const restWords=(n:number,most=4)=>n>most+1?` and ${n-most} others`:'';

type Told={row:ChatRow|null;began:number;who:Set<string>;words:{do:string;noun:string}|null};
export class WorldLog{
 private joint=new Map<string,Told>();private sat=new Set<string>();private again=new Map<string,number>();
 private last:number|null=null;private n=0;private sleeps=new Map<string,boolean>();private turning=new Map<string,number>();private firstAt=0;
 private readonly log:SoulChatLog;
 constructor(log:SoulChatLog){this.log=log;}

 /** What has come since the last look goes into the chat. True: something did. */
 look(v:LogView):boolean{
  const before=this.log.version,from=this.last??v.t;
  // (the picture went back, or was away: what lies between is not told)
  if(this.last===null)this.firstAt=v.now;
  this.last=v.t;const since=v.t-from<0||v.t-from>30*S?v.t:from;
  this.together(v);this.deeds(v,since);this.seats(v);this.gifts(v,since);this.sleep(v);
  for(const [k,at] of this.again)if(v.now-at>AGAIN_MS)this.again.delete(k);
  return this.log.version!==before;
 }

 private souls(v:LogView,bodies:readonly string[]):LogSoul[]|null{
  if(bodies.some(b=>v.private(b)))return null;
  return bodies.map(b=>v.soul(b)).filter((s):s is LogSoul=>!!s?.name);
 }
 /** Whether a line of this weight still has room in this minute. */
 private room(v:LogView,weight:0|1|2|3):boolean{
  let n=0;for(let i=this.log.rows.length-1;i>=0;i--){const r=this.log.rows[i]!;if(v.now-r.at>MINUTE)break;if(!r.replay)n++;}
  return n<ROOM[weight];
 }
 private tell(v:LogView,who:readonly LogSoul[],text:string,more:Partial<ChatRow>={},at=v.t):ChatRow{
  const row:ChatRow={key:`did:${++this.n}:${Math.round(at)}`,kind:'did',tick:v.tick,at:v.now-Math.max(0,(v.t-at)/1000),soulId:who[0]!.id,name:who[0]!.name,text,who:[...who],replay:false,...more};
  this.log.add(row);return row;
 }
 private changed(row:ChatRow,who:readonly LogSoul[]){row.who=[...row.who!,...who];this.log.version++;}

 private together(v:LogView){
  const on=new Set<string>();
  for(const h of v.facts.now(v.t)){
   if(h.what!=='activity'||!h.name)continue;
   on.add(h.id);
   const was=this.joint.get(h.id);if(!was&&(h.begun===null&&h.since!==null||h.begun!==null&&h.begun>v.t))continue;
   const who=this.souls(v,h.who);if(!who||!was&&who.length<2)continue;
   if(!was){
    const words=jointWords(h.name,v.card(h.name)),began=h.begun??v.t,t:Told={row:null,began,who:new Set(who.map(s=>s.id)),words};
    this.joint.set(h.id,t);
    // (the same few who begin the same again, soon after, are told of once)
    const k=`joint|${words.noun}|${[...t.who].sort().join()}`;if(this.seen(v,k)||!this.room(v,3))continue;
    t.row=this.tell(v,who,words.do,{},Math.max(began,v.t-5*S));continue;
   }
   const more=who.filter(s=>!was.who.has(s.id));if(!more.length)continue;for(const s of more)was.who.add(s.id);
   if(was.row&&v.t-was.began<TOGETHER_S*S){this.changed(was.row,more);continue;}
   if(this.room(v,2)&&!more.every(s=>this.seen(v,`join|${h.id}|${s.id}`)))was.row=this.tell(v,more,`joined the ${was.words!.noun}`,{with:who.filter(s=>!more.includes(s))});
  }
  for(const [id,t] of this.joint){
   if(on.has(id))continue;this.joint.delete(id);
   // it is over, for those who were in it last
   const long=v.t-t.began>=LONG_S*S,who=t.row?[...t.row.who!,...(t.row.with??[])]:[];
   if(long&&who.length>1&&this.room(v,1))this.tell(v,who,`The ${t.words!.noun} is over`,{over:true});
  }
 }

 /** True when this was seen a short while ago; each time puts it off. */
 private seen(v:LogView,key:string):boolean{const at=this.again.get(key);this.again.set(key,v.now);return at!==undefined&&v.now-at<AGAIN_MS;}

 private deeds(v:LogView,since:number){
  for(const d of v.facts.done(since,v.t)){
   const who=this.souls(v,[d.body])?.[0];if(!who)continue;
   const other=d.to?v.soul(d.to):null,thing=d.to&&!other?v.thing(d.to):null,words=actWords(d.act,false);
   if(!words||d.to&&v.private(d.to))continue;
   // (whoever does something at a thing is known to be there: its seat is no news)
   if(d.to)this.again.set(`at|${who.id}|${d.to}`,v.now);
   if(this.seen(v,`did|${who.id}|${d.act.replace(WHICH,'')}|${d.to??''}`))continue;
   // a gesture is a small thing; what ends, smaller than what begins
   const weight=!thing?0:/^(leave|stop|get|rise|look|sit|stand)/.test(d.act)?1:2;
   const like=thing&&this.like(v,d.act,d.to!);if(like&&!like.who!.some(s=>s.id===who.id)){this.changed(like,[who]);continue;}
   if(!this.room(v,weight))continue;
   const behind=TO.test(words);if(behind&&!other&&!thing)continue;
   this.tell(v,[who],words,{act:d.act,...(other?{to:other}:{}),...(thing?{thing:{id:d.to!,...thing}}:{})},d.at);
  }
 }
 /** The line of another who did the same at the same thing a moment ago. */
 private like(v:LogView,act:string,thing:string):ChatRow|null{
  const same=act.replace(WHICH,'');
  for(let i=this.log.rows.length-1;i>=0&&v.now-this.log.rows[i]!.at<ALSO_MS;i--){const r=this.log.rows[i]!;if(r.kind==='did'&&r.thing?.id===thing&&r.act?.replace(WHICH,'')===same)return r;}
  return null;
 }
 private seats(v:LogView){
  const on=new Set<string>();
  for(const h of v.facts.now(v.t)){
   if(h.what!=='seat'||!h.target)continue;on.add(h.id);
   if(this.sat.has(h.id)||h.since===null){this.sat.add(h.id);continue;}
   if(h.begun===null||v.t-h.begun<SITS_S*S)continue;this.sat.add(h.id);
   const who=this.souls(v,h.who)?.[0],thing=v.thing(h.target);if(!who||!thing)continue;
   const k=`at|${who.id}|${h.target}`,known=this.again.has(k)&&v.now-this.again.get(k)!<AGAIN_MS;this.again.set(k,v.now);if(known)continue;
   const act=h.name==='lie'?'lie_down':'sit_down',like=this.like(v,act,h.target);if(like){this.changed(like,[who]);continue;}
   if(this.room(v,1))this.tell(v,[who],actWords(act,false)!,{act,thing:{id:h.target,...thing}},h.begun);
  }
  for(const id of this.sat)if(!on.has(id))this.sat.delete(id);
 }
 private gifts(v:LogView,since:number){
  for(const {happening:h,at} of v.facts.over(since,v.t)){
   if(h.what!=='give')continue;const both=this.souls(v,h.who),thing=h.target?v.thing(h.target):null;
   if(both?.length!==2||!this.room(v,3))continue;
   const w=thing?.name,what=!w?'something':/^[A-Z][^A-Z]*$/.test(w)?a(w.toLowerCase()):w;
   this.tell(v,[both[0]!],`gives ${what} to`,{to:both[1]!},at);
  }
 }
 /** Who was here awake and sleeps now, and the other way; told once it has held a little. */
 private sleep(v:LogView){
  for(const [id,now] of v.asleep){
   const was=this.sleeps.get(id);if(was===undefined){this.sleeps.set(id,now);continue;}if(was===now){this.turning.delete(id);continue;}
   const at=this.turning.get(id);if(at===undefined){this.turning.set(id,v.now);continue;}if(v.now-at<4000)continue;
   this.turning.delete(id);this.sleeps.set(id,now);if(v.now-this.firstAt<15_000)continue;
   const name=v.name(id);if(name&&!this.seen(v,`sleep|${id}|${now}`)&&this.room(v,2))this.tell(v,[{id,name}],now?'falls asleep':'wakes up');
  }
  for(const id of this.sleeps.keys())if(!v.asleep.has(id)){this.sleeps.delete(id);this.turning.delete(id);}
 }
}

/** A line's words as they stand now: with one name "adds fuel", with several "add fuel". */
export function didWords(r:ChatRow):string{return r.act&&(r.who?.length??1)>1?actWords(r.act,true)??r.text:r.text;}
