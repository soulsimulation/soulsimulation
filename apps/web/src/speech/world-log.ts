/** The world's log: what the Souls do, as quiet lines among what they say (soul-chat.ts). Made of what the page is told as any visitor is
 *  (camera/happenings.ts): what several begin together, what one does to its end, who sits down, gives, falls asleep. What was said or done in
 *  private is not in it. In a busy minute the small things stay out first, so that the talk stays readable. Pure. */
import {knownPlace,looksLikeId} from '../places/place-names.ts';
import words from './deed-words.json' with {type:'json'};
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
 thing:(node:string)=>{name:string;kind:string;p:Point|null}|null;
 /** How the game at a thing stands, where its published state says so: who won (the side's name), or that it is over without one. */
 result:(node:string)=>{winner:string|null;over:boolean}|null;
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
/** One who has done nothing at a thing for this long is no longer at it; a game is told once two play, and its end when it went on for so long. */
const STAYS_S=120,GAME_S=45;
/** Lines in the last minute, talk included, up to which each kind is still told: seats, deeds, what several do. */
export const ROOM=[10,15,30] as const;
const MINUTE=60_000;

const plain=(kind:string)=>kind.split('@')[0]!.split(':').pop()!.replace(/_activity$/,'');
const article=(w:string)=>`${/^[aeiou]/i.test(w)?'an':'a'} ${w}`;
const spaced=(k:string)=>k.replace(/[-_]+/g,' ').trim();
const TABLE=words as {together:Record<string,string[]>;at:Record<string,{do:string;game?:boolean}>;acts:Record<string,string>};
const own=<T>(o:Record<string,T>,k:string):T|undefined=>Object.hasOwn(o,k)?o[k]:undefined;
/** Which side or end of a thing an act is for: `move_white` "white". Who did it is that side. */
const SIDE=/_([a-z]+|[a-z]|\d+)$/;
/** With these one goes from what one was at. */
const LEAVES=/^(leave|stop|get_off|step_out|lower_sail|resign|finish|give_back)/;

/** Words for one or several: `[s]` and `[es]` for one alone, `[is|are]` the one or the other. */
export const fill=(form:string,several:boolean):string=>form.replace(/\[([^\]|]*)(?:\|([^\]]*))?\]/g,(_,one:string,more?:string)=>several?more??'':one);
/** An act at a kind of thing, as words; '' : too small to tell; null: no words for it. */
export const actForm=(act:string,kind:string):string|null=>own(TABLE.acts,`${kind}.${act}`)??own(TABLE.acts,act)??null;
/** What goes on at a kind of thing as long as somebody is at it. */
export const atForm=(kind:string)=>own(TABLE.at,kind)??null;
/** What several do together, as words behind their names, and what it is called. `card`: the kind's line for people, which has its name where the page
 *  has no words for it. Null: too small to tell. */
export function jointWords(kind:string,card:string|null):{do:string;noun:string}|null{
 const k=plain(kind),known=own(TABLE.together,k);if(known)return known[0]?{do:known[0],noun:known[1]!}:null;
 const bare=spaced(k).replace(/^play /,''),noun=bare.replace(/ (together|to each other)$/,'');
 if(/_(together|to_each_other)$/.test(k))return {do:bare,noun};
 return {do:new RegExp(`^an? ${bare}\\b`,'i').test(card??'')?`started ${/^[aeiou]/.test(bare)?'an':'a'} ${bare}`:`started “${bare}”`,noun};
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

type Told={row:ChatRow|null;began:number;who:Set<string>;words:{do:string;noun:string}};
/** What goes on at one thing: who is at it, since when, when each was last busy there, and which side each plays. */
type Going={row:ChatRow|null;kind:string;thing:{id:string;name:string;p:Point|null};began:number;who:Map<string,{soul:LogSoul;last:number}>;sides:Map<string,LogSoul>;over:boolean};
export class WorldLog{
 private joint=new Map<string,Told>();private sat=new Set<string>();private going=new Map<string,Going>();private again=new Map<string,number>();
 private last:number|null=null;private n=0;private sleeps=new Map<string,boolean>();private turning=new Map<string,number>();private firstAt=0;
 private readonly log:SoulChatLog;
 constructor(log:SoulChatLog){this.log=log;}

 /** What has come since the last look goes into the chat. True: something did. */
 look(v:LogView):boolean{
  const before=this.log.version,from=this.last??v.t;
  // (the picture went back, or was away: what lies between is not told)
  if(this.last===null)this.firstAt=v.now;
  this.last=v.t;const since=v.t-from<0||v.t-from>30*S?v.t:from;
  this.together(v);this.deeds(v,since);this.seats(v);this.games(v);this.gifts(v,since);this.sleep(v);
  for(const [k,at] of this.again)if(v.now-at>AGAIN_MS)this.again.delete(k);
  return this.log.version!==before;
 }

 private souls(v:LogView,bodies:readonly string[]):LogSoul[]|null{
  if(bodies.some(b=>v.private(b)))return null;
  return bodies.map(b=>v.soul(b)).filter((s):s is LogSoul=>!!s?.name);
 }
 /** Whether a line of this weight still has room in this minute. */
 private room(v:LogView,weight:0|1|2):boolean{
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
   const words=was?.words??jointWords(h.name,v.card(h.name));if(!words)continue;
   if(!was){
    const began=h.begun??v.t,t:Told={row:null,began,who:new Set(who.map(s=>s.id)),words};
    this.joint.set(h.id,t);
    // (the same few who begin the same again, soon after, are told of once)
    const k=`joint|${words.noun}|${[...t.who].sort().join()}`;if(this.seen(v,k)||!this.room(v,2))continue;
    t.row=this.tell(v,who,words.do,{},Math.max(began,v.t-5*S));continue;
   }
   const more=who.filter(s=>!was.who.has(s.id));if(!more.length)continue;for(const s of more)was.who.add(s.id);
   if(was.row&&v.t-was.began<TOGETHER_S*S){this.changed(was.row,more);continue;}
   if(this.room(v,1)&&!more.every(s=>this.seen(v,`join|${h.id}|${s.id}`)))was.row=this.tell(v,more,`joined the ${was.words.noun}`,{with:who.filter(s=>!more.includes(s))});
  }
  for(const [id,t] of this.joint){
   if(on.has(id))continue;this.joint.delete(id);
   // it is over, for those who were in it last
   const long=v.t-t.began>=LONG_S*S,who=t.row?[...t.row.who!,...(t.row.with??[])]:[];
   if(long&&who.length>1&&this.room(v,0))this.tell(v,who,`The ${t.words.noun} is over`,{over:true});
  }
 }

 /** True when this was seen a short while ago; each time puts it off. */
 private seen(v:LogView,key:string):boolean{const at=this.again.get(key);this.again.set(key,v.now);return at!==undefined&&v.now-at<AGAIN_MS;}

 private deeds(v:LogView,since:number){
  for(const d of v.facts.done(since,v.t)){
   // (a nod, a wave, a look: too small; what is done at a thing counts)
   const who=this.souls(v,[d.body])?.[0],thing=who&&d.to&&!v.soul(d.to)?v.thing(d.to):null;if(!who||!thing)continue;
   if(atForm(thing.kind)){this.at(v,d.to!,thing,who,d.act);continue;}
   const form=actForm(d.act,thing.kind)??'[is|are] busy';
   if(!form)continue;
   // (whoever does something at a thing is known to be there: its seat is no news)
   this.again.set(`at|${who.id}|${d.to}`,v.now);this.deed(v,who,form,d.to!,thing,d.at,1);
  }
 }
 private deed(v:LogView,who:LogSoul,form:string,id:string,thing:{name:string;p:Point|null},at:number,weight:0|1){
  if(this.seen(v,`did|${who.id}|${form}|${id}`))return;
  // another who did the same at the same thing a moment ago: one line for both
  for(let i=this.log.rows.length-1;i>=0&&v.now-this.log.rows[i]!.at<ALSO_MS;i--){const r=this.log.rows[i]!;if(r.form===form&&r.thing?.id===id){if(!r.who!.some(s=>s.id===who.id))this.changed(r,[who]);return;}}
  if(this.room(v,weight))this.tell(v,[who],fill(form,false),{form,thing:{id,name:thing.name,p:thing.p}},at);
 }
 private seats(v:LogView){
  const on=new Set<string>();
  for(const h of v.facts.now(v.t)){
   if(h.what!=='seat'||!h.target)continue;on.add(h.id);
   const first=!this.sat.has(h.id),thing=v.thing(h.target),at=thing&&atForm(thing.kind);
   if(at){const who=h.begun!==null&&h.begun<=v.t?this.souls(v,h.who)?.[0]:null;if(who)this.at(v,h.target,thing,who,'');continue;}
   if(!first||h.since===null){this.sat.add(h.id);continue;}
   if(h.begun===null||v.t-h.begun<SITS_S*S)continue;this.sat.add(h.id);
   const who=this.souls(v,h.who)?.[0];if(!who||!thing)continue;
   const k=`at|${who.id}|${h.target}`,known=this.again.has(k)&&v.now-this.again.get(k)!<AGAIN_MS;this.again.set(k,v.now);
   const form=actForm(h.name==='lie'?'lie':'sit',thing.kind);if(!known&&form)this.deed(v,who,form,h.target,thing,h.begun,0);
  }
  for(const id of this.sat)if(!on.has(id))this.sat.delete(id);
 }

 /** Somebody is busy at a thing where something goes on for a while: one line says it, for all who come to it. */
 private at(v:LogView,id:string,thing:{name:string;kind:string;p:Point|null},who:LogSoul,act:string){
  let g=this.going.get(id);
  if(LEAVES.test(act)){const side=SIDE.exec(act)?.[1];if(side&&g)g.sides.set(side,who);const e=g?.who.get(who.id);if(e)e.last=Math.min(e.last,v.t-(STAYS_S-3)*S);return;}
  if(!g)this.going.set(id,g={row:null,kind:thing.kind,thing:{id,name:thing.name,p:thing.p},began:v.t,who:new Map(),sides:new Map(),over:false});
  const side=SIDE.exec(act)?.[1];if(side)g.sides.set(side,who);
  const e=g.who.get(who.id);if(e){e.last=v.t;return;}
  g.who.set(who.id,{soul:who,last:v.t});
 }
 private games(v:LogView){
  for(const [id,g] of this.going){
   const at=atForm(g.kind)!,form=`[is|are] ${at.do}`;
   for(const [k,e] of g.who)if(v.t-e.last>STAYS_S*S||!v.name(k))g.who.delete(k);
   const who=[...g.who.values()].map(e=>e.soul),told=g.row?.who??[],end=at.game?v.result(id):null;
   if(!g.row&&!g.over&&who.length>=(at.game?2:1)&&!end?.over){
    if(this.seen(v,`at|${id}|${who.map(s=>s.id).sort().join()}`)&&!at.game)g.over=true;
    else if(this.room(v,at.game?2:1)){g.row=this.tell(v,who,fill(form,who.length>1),{form,thing:g.thing});g.began=v.t;}
    continue;
   }
   const more=g.row?who.filter(s=>!told.some(t=>t.id===s.id)):[];
   if(g.row&&more.length){if(v.now-g.row.at<2*MINUTE)this.changed(g.row,more);else if(!more.every(s=>this.seen(v,`at|${id}|${s.id}`))&&this.room(v,1))g.row=this.tell(v,more,fill(form,more.length>1),{form,with:[...told],thing:g.thing});}
   // the end of a game, with what came of it where the world publishes it
   if(g.row&&at.game&&(end?.over||!who.length)){
    const all=[...(g.row.with??[]),...g.row.who!].filter((s,i,l)=>l.findIndex(x=>x.id===s.id)===i),won=end?.winner?g.sides.get(end.winner):undefined,what=at.do.replace(/^playing /,''),lost=won&&all.length===2?all.find(s=>s.id!==won.id):undefined;
    if(won&&this.room(v,2))this.tell(v,[won],lost?`wins at ${what} against`:`wins at ${what}`,{...(lost?{to:lost}:{}),thing:g.thing});
    else if(!won&&all.length>1&&v.t-g.began>GAME_S*S&&this.room(v,1)){const f=end?.over?`[ends|end] the game of ${what} without a winner`:`[stops|stop] ${at.do}`;this.tell(v,all,fill(f,true),{form:f,thing:g.thing});}
    g.row=null;g.over=true;g.who.clear();
   }
   if(g.over&&!end?.over){if(who.length)g.over=!at.game;}
   if(!g.who.size&&!end?.over)this.going.delete(id);
  }
 }
 private gifts(v:LogView,since:number){
  for(const {happening:h,at} of v.facts.over(since,v.t)){
   if(h.what!=='give')continue;const both=this.souls(v,h.who),thing=h.target?v.thing(h.target):null;
   if(both?.length!==2||!this.room(v,1))continue;
   const w=thing?.name,what=!w?'something':/^[A-Z][^A-Z]*$/.test(w)?article(w.toLowerCase()):w;
   this.tell(v,[both[0]!],`gives ${what} to`,{to:both[1]!},at);
  }
 }
 /** Who was here awake and sleeps now, and the other way; told once it has held a little. */
 private sleep(v:LogView){
  for(const [id,now] of v.asleep){
   const was=this.sleeps.get(id);if(was===undefined){this.sleeps.set(id,now);continue;}if(was===now){this.turning.delete(id);continue;}
   const at=this.turning.get(id);if(at===undefined){this.turning.set(id,v.now);continue;}if(v.now-at<4000)continue;
   this.turning.delete(id);this.sleeps.set(id,now);if(v.now-this.firstAt<15_000)continue;
   const name=v.name(id);if(name&&!this.seen(v,`sleep|${id}|${now}`)&&this.room(v,1))this.tell(v,[{id,name}],now?'falls asleep':'wakes up');
  }
  for(const id of this.sleeps.keys())if(!v.asleep.has(id)){this.sleeps.delete(id);this.turning.delete(id);}
 }
}

/** A line's words as they stand now, for one or for several. */
export const didWords=(r:ChatRow):string=>r.form?fill(r.form,(r.who?.length??1)>1):r.text;
