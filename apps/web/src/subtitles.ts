/** #10938: conversation as subtitles, the rules alone (no page, no clock of its own; Subtitles.tsx draws them).
 *  Which conversation is shown, who speaks and until when are read from the lines the page already holds and from the
 *  world's time, so the same moment gives the same subtitles live, paused and when looking back. */
import {local} from './browser-storage.ts';

/** The choice in the Camera menu, kept in this browser. */
export const CONVERSATION_CHOICES=['automatic','subtitles','bubbles','off'] as const;
export type ConversationChoice=typeof CONVERSATION_CHOICES[number];
export const CHOICE_WORDS:Record<ConversationChoice,string>={automatic:'Automatic',subtitles:'Subtitles',bubbles:'Bubbles',off:'Off'};
export const CHOICE_KEY='sim.conversation';
type Store=Pick<Storage,'getItem'|'setItem'>|null;
export function readChoice(store:Store=local()):ConversationChoice{
 try{const v=store?.getItem(CHOICE_KEY);return CONVERSATION_CHOICES.find(c=>c===v)??'automatic';}catch{return 'automatic';}
}
let choice:ConversationChoice|null=null;const heard=new Set<()=>void>();
export const conversationChoice=():ConversationChoice=>choice??=readChoice();
export function chooseConversation(next:ConversationChoice,store:Store=local()){
 choice=next;try{store?.setItem(CHOICE_KEY,next);}catch{/* storage off or full: the choice holds for this page */}
 for(const f of heard)f();
}
export const onConversationChoice=(f:()=>void)=>{heard.add(f);return()=>{heard.delete(f);};};

/** How the page shows speech. Automatic: subtitles while Broadcast or Follow holds the camera (a flight to a Soul is Follow
 *  on its way), bubbles in the free camera. */
export type SpeechLook='subtitles'|'bubbles'|'off';
export const speechLook=(c:ConversationChoice,camera:{cameraMode?:string;flyingTo?:string|null}|null|undefined):SpeechLook=>
 c!=='automatic'?c:camera&&(camera.flyingTo||camera.cameraMode==='broadcast'||camera.cameraMode==='follow')?'subtitles':'bubbles';

/* ---- one line ---- */
/** The world's voice: letters a second, and the shortest line (v2/crates/replica/src/speech.rs RATE, SHORTEST). */
export const LETTERS_PER_S=15,VOICE_MIN_MS=500;
export const voiceMs=(text:string)=>Math.max(VOICE_MIN_MS,[...text].length/LETTERS_PER_S*1000);
/** A part of a line stands this long: 3 to 8 s by its length, always longer than it takes to say. */
export const PART_MIN_MS=3_000,PART_MAX_MS=8_000;
export const partMs=(text:string)=>Math.min(PART_MAX_MS,Math.max(PART_MIN_MS,1_000+voiceMs(text)));
/** The widest part, in letters (a wide letter counts two): never more than can be said, and read, in PART_MAX_MS. */
export const PART_WIDTH=84;
const WIDE=/[\u1100-\u115f\u2e80-\u303e\u3041-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6]|\p{Extended_Pictographic}/u;
export const textWidth=(text:string)=>{let n=0;for(const c of text)n+=WIDE.test(c)?2:1;return n;};
/** Where a text may be broken: at a space, and beside a letter of a script without spaces. */
const breaksAfter=(here:string,next:string|undefined)=>next===undefined||next===' '||(WIDE.test(here)||WIDE.test(next))&&!/[\p{P}\p{M}\u200d\ufe0f]/u.test(next);
/** How many rows `text` takes when no row is wider than `width`, by `measure`. */
export function rowsOf(text:string,width:number,measure:(text:string)=>number):number{
 const letters=[...text];let rows=1,row='',word='';
 for(let i=0;i<letters.length;i++){word+=letters[i];if(!breaksAfter(letters[i],letters[i+1]))continue;
  if(row&&measure((row+word).trimEnd())>width){rows++;row=word.trimStart();}else row+=word;word='';
  while(measure(row)>width&&row.length>1){rows++;row=row.slice(Math.max(1,Math.floor(row.length*width/measure(row))));}}
 return rows;
}
/** A long line cut into parts, never shrunk: after a sentence if one ends near, else after a clause, else between words, into parts of
 *  about one length, each of which `fits`. Only a word that doesn't fit by itself is cut inside. */
export function cutLine(text:string,fits:(part:string)=>boolean=()=>true):string[]{
 const ok=(part:string)=>textWidth(part)<=PART_WIDTH&&fits(part),parts:string[]=[];let rest=text.replace(/\s+/g,' ').trim();
 while(rest&&!ok(rest)){
  const letters=[...rest],places:{end:number;width:number}[]=[];
  for(let i=0;i<letters.length;i++)if(breaksAfter(letters[i],letters[i+1])){const part=letters.slice(0,i+1).join('');if(!ok(part.trimEnd()))break;places.push({end:i+1,width:textWidth(part)});}
  let cut=1;
  if(places.length){
   const whole=textWidth(rest),full=places.at(-1)!.width,aim=whole/Math.ceil(whole/full);let worth=-Infinity;
   for(const {end,width} of places){const tail=letters.slice(0,end).join('').trimEnd(),v=(/[.!?…。！？]["'”’)]?$/u.test(tail)?full*.3:/[,;:–—、，]$/u.test(tail)?full*.15:0)-Math.abs(width-aim);if(v>=worth){worth=v;cut=end;}}
  }else while(cut<letters.length&&ok(letters.slice(0,cut+1).join('')))cut++;
  parts.push(letters.slice(0,cut).join('').trim());rest=letters.slice(cut).join('').trim();
 }
 if(rest)parts.push(rest);return parts;
}

/* ---- the lines of one conversation, in time ---- */
export type Spoken={key:string;tick:number;soulId:string;name:string;text:string;private?:boolean};
export type Timed={line:Spoken;/** World time, ms. */from:number;until:number;row:0|1;/** From when it stands in the upper row, if it moves there. */rises:number|null;parts:{text:string;from:number}[]};
/** A line waits at most this long for a place; after that it is left out (it is in the conversation's panel). */
export const WAIT_MS=6_000;
/** When each line stands, and where. At most two speakers at once, the newest below, and one line a speaker. A line leaves early
 *  only for a newer one, and never before it has been said and its last part has stood PART_MIN_MS: the newer one waits. The second
 *  line comes in under the first, so nothing moves then; a third moves the one that stays up a row. */
export function timeLines(lines:readonly Spoken[],tickMs:number,cut:(line:Spoken)=>readonly string[]=l=>cutLine(l.text)):Timed[]{
 const out:Timed[]=[];let last=-Infinity;
 for(const line of lines){
  const at=line.tick*tickMs,texts=cut(line);if(!texts.length)continue;
  const least=(t:Timed)=>Math.min(t.until,Math.max(t.from+voiceMs(t.line.text),t.parts.at(-1)!.from+PART_MIN_MS));
  let from=Math.max(at,last),up=out.filter(t=>t.until>from);
  const own=up.find(t=>t.line.soulId===line.soulId);if(own)from=Math.max(from,least(own));
  up=up.filter(t=>t!==own&&t.until>from);
  if(up.length>1)from=Math.max(from,Math.min(...up.map(least)));
  if(from-at>WAIT_MS)continue;
  const leaves=up.length>1?up.reduce((a,b)=>least(a)<=least(b)?a:b):null;
  if(own)own.until=Math.min(own.until,from);if(leaves)leaves.until=Math.min(leaves.until,from);
  const stays=up.find(t=>t!==leaves&&t.until>from);
  if(stays&&stays.row===1&&stays.rises===null)stays.rises=from;
  let t=from;const parts=texts.map(text=>{const p={text,from:t};t+=partMs(text);return p;});
  // alone after its own last line: it stays in that line's row
  const row=stays?1:own&&own.until===from&&own.row===1&&own.rises===null?1:0;
  out.push({line,from,until:Math.max(t,from+voiceMs(line.text)),row,rises:null,parts});last=from;
 }
 return out;
}
export type Up={key:string;soulId:string;name:string;text:string;whole:string;part:number;row:0|1;from:number;until:number;private:boolean};
/** What stands at world time `now` (ms), the upper row first. */
export const upAt=(timed:readonly Timed[],now:number):Up[]=>timed.filter(t=>t.from<=now&&now<t.until).map(t=>{
 const part=t.parts.filter(p=>p.from<=now).length-1;
 return {key:t.line.key,soulId:t.line.soulId,name:t.line.name,text:t.parts[part].text,whole:t.line.text,part,row:t.rises!==null&&now>=t.rises?0:t.row,from:t.from,until:t.until,private:!!t.line.private} as Up;
}).sort((a,b)=>a.row-b.row);

/* ---- which conversation ---- */
/** Where a speaker is, for this camera. */
export type Place={p:readonly[number,number,number];/** Drawn in the picture, near enough for a bubble. */seen:boolean;/** Outside the picture's edges. */out:boolean;
 /** How far from the middle of the picture and from the camera: 0 (in the middle, near) upward. */off:number;/** The side it is on, seen from the middle. */side:-1|1};
export type Conversation={/** Who has spoken in it lately. */speakers:string[];lines:Spoken[]};
/** Who spoke within this time is in the conversation still (as Broadcast's CONVERSATION_RECENT). */
export const RECENT_MS=40_000;
/** Souls hear ordinary talk up to 5 m (v2/crates/sim/src/speech/mod.rs LEAVE): farther apart they are two conversations. */
export const TOGETHER_M=5.5;
type Threads=readonly {id:string;kind:string;sealed?:boolean;lines:readonly {key:string;tick:number;soulId:string;name:string;text:string;replay:boolean}[]}[];
/** The lines subtitles may show at world time `now`. Live: what bubbles show (a new line; one brought back by a reload is not).
 *  Looking back: public lines only, since no bubble shows a private one then. */
const allowed=(sealed:boolean,replay:boolean,past:boolean)=>past?!sealed:!replay;
/** The conversations going on: a `converse` one as the world tells it; what is said aloud by who stands within earshot of whom. */
export function conversationsAt(threads:Threads,places:ReadonlyMap<string,Place>,now:number,tickMs:number,past:boolean):Conversation[]{
 const out:Conversation[]=[],aloud:Spoken[]=[];
 for(const t of threads){
  const lines=t.lines.filter(l=>l.tick>0&&l.tick*tickMs<=now&&now-l.tick*tickMs<300_000&&allowed(!!t.sealed,l.replay,past)).map(l=>({key:l.key,tick:l.tick,soulId:l.soulId,name:l.name,text:l.text,...(t.sealed?{private:true}:{})}));
  if(t.kind!=='aloud')out.push({speakers:lately(lines,now,tickMs),lines});else aloud.push(...lines);
 }
 aloud.sort((a,b)=>a.tick-b.tick);
 const left=new Set(lately(aloud,now,tickMs));
 for(const first of left){
  left.delete(first);const group=[first];
  for(const a of group){const pa=places.get(a)?.p;if(pa)for(const b of left){const pb=places.get(b)?.p;if(pb&&Math.hypot(pa[0]-pb[0],pa[1]-pb[1],pa[2]-pb[2])<=TOGETHER_M){left.delete(b);group.push(b);}}}
  out.push({speakers:group,lines:aloud.filter(l=>group.includes(l.soulId))});
 }
 return out.filter(c=>c.speakers.length);
}
const lately=(lines:readonly Spoken[],now:number,tickMs:number)=>[...new Set(lines.filter(l=>now-l.tick*tickMs<RECENT_MS).map(l=>l.soulId))];
/** Everybody who spoke lately, the newest first: whose places the page must know. */
export const speakersLately=(threads:Threads,now:number,tickMs:number,past:boolean)=>[...new Set(threads.flatMap(t=>t.lines.filter(l=>l.tick>0&&allowed(!!t.sealed,l.replay,past)&&now-l.tick*tickMs>=0&&now-l.tick*tickMs<RECENT_MS)).sort((a,b)=>b.tick-a.tick).map(l=>l.soulId))];

export type Shown={/** The Soul whose line was shown last: the conversation is known by it. */by:string;/** When a speaker of it was last in the picture (page clock, ms). */seenAt:number;conversation:Conversation;up:Up[]};
/** A conversation that is shown stays through a pause this long, though others talk near. */
export const PAUSE_MS=5_000;
/** One that leaves the picture stays this long (a Soul walks behind a post). */
export const GONE_MS=700;
/** Another in the picture must be this much nearer its middle to take over. */
export const NEARER=.35;
/**
 * The one conversation shown: one with a speaker in the picture, or that of the followed Soul. Of several: the followed Soul's,
 * then that of Broadcast's subject, then the nearest to the middle (one with words before a private one without); the one already shown is kept unless another is clearly nearer.
 */
export function showConversation(was:Shown|null,all:readonly Conversation[],places:ReadonlyMap<string,Place>,by:{followed?:string|null;subject?:string|null;now:number;clock:number;tickMs:number;/** How this screen cuts a line. */cut?:(line:Spoken)=>readonly string[]}):Shown|null{
 let best:Shown|null=null,worth=-Infinity;
 for(const c of all){
  const mine=!!was&&c.speakers.includes(was.by),seen=c.speakers.filter(id=>places.get(id)?.seen),followed=!!by.followed&&c.speakers.includes(by.followed);
  if(!seen.length&&!followed&&!(mine&&by.clock-was!.seenAt<GONE_MS))continue;
  const timed=timeLines(c.lines,by.tickMs,by.cut),up=upAt(timed,by.now);
  if(!up.length&&!(mine&&timed.some(t=>t.until<=by.now&&by.now-t.until<PAUSE_MS)))continue;
  const v=(followed?100:0)+(by.subject&&c.speakers.includes(by.subject)?10:0)+(mine?NEARER:0)-(up.length&&up.every(u=>u.whole==='…')?1.5:0)-Math.min(2,...seen.map(id=>places.get(id)!.off));
  if(v>worth){worth=v;best={by:up.at(-1)?.soulId??was!.by,seenAt:seen.length||followed?by.clock:was!.seenAt,conversation:c,up};}
 }
 return best;
}
/** An arrow at the name of a speaker who is outside the picture: the side it is on; null in the picture, or where nobody knows. */
export const arrowOf=(place:Place|undefined):'left'|'right'|null=>!place?.out?null:place.side<0?'left':'right';

/** For Broadcast: which conversation the subtitles show, who speaks in it and until when (world ticks); null while none shows. */
export type OnAir={speakers:string[];speaking:{soulId:string;from:number;until:number}[]};
let onAirNow:OnAir|null=null;
export const subtitlesOnAir=()=>onAirNow;
export const setOnAir=(v:OnAir|null)=>{onAirNow=v;};
