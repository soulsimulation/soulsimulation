/** #10938: conversation as subtitles, the rules alone (no page, no clock of its own; Subtitles.tsx draws them).
 *  Which conversation is shown, who speaks and until when are read from the lines the page already holds and from the
 *  world's time, live, paused and when looking back. */
import {local} from '../start/browser-storage.ts';
import {onAir} from '../start/on-air.ts';
import {addInExchange,BEHIND_MS,readMs,type Exchange} from './scene-lines.ts';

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
/** On air Automatic is Subtitles, in the free camera too: a stream shows words in one place. */
const first=(c:ConversationChoice):ConversationChoice=>c==='automatic'&&typeof location!=='undefined'&&onAir(location.search)?'subtitles':c;
export const conversationChoice=():ConversationChoice=>choice??=first(readChoice());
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

/** While God Mode's Build bar is open the lines stand above it. `up`: how far the bar reaches from the picture's bottom edge, px; `wide`
 *  and `high`: the picture. True where two full lines would then begin in the middle of a phone's picture, or in the upper third of a
 *  wide one (a phone on its side): there the words go over the heads until the bar is closed or lower. So they do on a phone that `follows` a Soul: its feet and its name
 *  plate stand just above the lowest bar, right where the lines would (#11107). */
export const noRoomOver=(up:number,wide:number,high:number,follows=false)=>up>0&&(follows&&wide<=700||high-up-(wide<=1000?130:90)<high*(wide<=700?.5:1/3));
type Box={left:number;right:number;top:number;bottom:number};
/** Words over a head: where they stand when they stand right on it, when they were said, and how far up they were put last, px (none: a new line). */
export type Words=Box&{since?:number;was?:number};
/** How far up, px, words over the heads have to go so that none is behind the Build bar (`bar`) nor behind any other: the lowest stays on
 *  its head, the others go over it. Where not all have room below `ceiling` (the page's own buttons), or they would stand more than `tall`
 *  high, the newest go up and the older stay where they are.
 *  Calm: a line that stands keeps its place until it ends, unless it would cover another or hang more than `stay` px too high; a new one goes over those that stand, `slack` px
 *  of overlap move nobody, and for want of `hold` px nobody is sent down, nor for `hold` px beside the bar. */
export function liftOver(bar:Box|undefined,words:readonly Words[],ceiling=0,tall=Infinity,gap=3,slack=6,hold=8,stay=150):number[]{
 type Stood=Box&{/** where the pile it stands in begins */foot:number;bar?:true};
 const by=words.map(()=>0),at=(w:Box,d:number):Box=>({left:w.left,right:w.right,top:w.top-d,bottom:w.bottom-d});
 /** How deep two lie in each other; below 0: how far apart they are. */
 const deep=(a:Box,b:Box)=>Math.min(a.right-b.left,b.right-a.left,a.bottom-b.top,b.bottom-a.top);
 const raise=(some:readonly number[],keep:boolean)=>{
  const stood:Stood[]=bar?[{...at(bar,0),foot:bar.top,bar:true}]:[],up=new Map<number,number>(),drawn=(i:number)=>words[i]!.bottom-(words[i]!.was??0);
  for(const i of [...some].sort((a,b)=>+(words[a]!.was===undefined)-+(words[b]!.was===undefined)||drawn(b)-drawn(a))){
   const w=words[i]!,was=w.was??0;let d=0,foot=0;
   for(let n=0;n<stood.length;n++){
    const free=(o:Stood)=>o.bar?!d&&was&&w.bottom-was<=o.top?-hold:-gap:d?0:slack,o=stood.filter(o=>o.top-gap<w.bottom-d&&deep(at(w,d),o)>free(o)).sort((a,b)=>b.top-a.top)[0];if(!o)break;
    foot=Math.max(foot,o.foot);d=Math.ceil(w.bottom-o.top+gap);
   }
   foot||=w.bottom;
   // who is up already is not sent down for a few pixels; to climb on it needs the whole room
   const fits=(d:number)=>{const more=was&&d<=was+2*hold?hold:0;return w.top-d>ceiling-1-more&&foot-(w.top-d)<=tall+2*more;};/* 1: `d` is rounded up */
   if(keep&&was&&was<=d+stay&&fits(was)&&!stood.some(o=>deep(at(w,was),o)>(o.bar?0:slack)))d=was;
   if(d&&!fits(d))return null;
   up.set(i,d);stood.push({...at(w,d),foot});
  }
  return up;
 };
 let all:number[]=[];
 for(const i of words.map((_,i)=>i).sort((a,b)=>(words[b]!.since??0)-(words[a]!.since??0))){const some=[...all,i],up=raise(some,true)??raise(some,false);/* without room to keep their heights: as low as they can */if(up){all=some;for(const [i,d] of up)by[i]=d;}}
 return by;
}
/** How far to the left, px, `button` has to go to stand beside the words it covers; 0 where there is no room for it. Calm as the words
 *  are: one that went aside last (`was`) stays there while it is clear of them and not far from where it would have to be. */
export function besideWords(button:Box,words:readonly Box[],was=0,gap=12,hold=8,stay=150):number{
 const wide=button.right-button.left,meets=(w:Box,left:number,more=0)=>w.top<button.bottom+more&&w.bottom>button.top-more&&w.left<left+wide+more&&w.right>left-more;let left=button.left;
 for(const w of [...words].sort((a,b)=>b.left-a.left))if(meets(w,left,was?hold:0))left=w.left-gap-wide;
 const by=left<3?0:button.left-left,at=button.left-was;
 return was&&at>=3&&was<=by+stay&&!words.some(w=>meets(w,at))?was:by;
}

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
export type Spoken={key:string;tick:number;soulId:string;name:string;text:string;private?:boolean;/** The panel's thread that holds it. */thread?:string};
export type Timed={line:Spoken;/** World time, ms. */from:number;until:number;row:0|1;/** From when it stands in the upper row, if it moves there. */rises:number|null;parts:{text:string;from:number}[];/** It has been on this screen. */seen?:boolean};
type Cut=(line:Spoken)=>readonly string[];
const whole:Cut=l=>cutLine(l.text);
/** A line waits at most this long for a place; after that it is left out (it is in the conversation's panel). */
export const WAIT_MS=6_000;
/** The earliest a line may leave for a newer one: it has been said, and its last part has stood PART_MIN_MS and as long as it takes to say. */
const least=(t:Timed)=>Math.min(t.until,Math.max(t.from+voiceMs(t.line.text),t.parts.at(-1)!.from+Math.max(PART_MIN_MS,voiceMs(t.parts.at(-1)!.text))));
export const partsFrom=(texts:readonly string[],from:number,until:number,ms=partMs)=>{const all=texts.reduce((n,x)=>n+ms(x),0);let t=from;return texts.map(text=>{const p={text,from:t};t+=ms(text)/all*(until-from);return p;});};
/** Finds `line` its time and place after the lines of `out`, which keep theirs (one may leave a little sooner, for this one). At most
 *  two speakers at once, the newest below, and one line a speaker. A line leaves early only for a newer one, and never before `least`:
 *  the newer one waits. The second line comes in under the first, so nothing moves then; a third moves the one that stays up a row.
 *  `since`: nothing begins before it (the moment last drawn), so what has been on the screen never changes afterwards. */
export function addLine(out:Timed[],line:Spoken,tickMs:number,cut:Cut=whole,since=-Infinity){
 const at=line.tick*tickMs;let from=Math.max(at,since,out.at(-1)?.from??-Infinity),up=out.filter(t=>t.until>from);
 const own=up.find(t=>t.line.soulId===line.soulId);if(own)from=Math.max(from,least(own));
 up=up.filter(t=>t!==own&&t.until>from);
 if(up.length>1)from=Math.max(from,Math.min(...up.map(least)));
 if(from-at>WAIT_MS)return;
 const texts=cut(line);if(!texts.length)return;
 const leaves=up.length>1?up.reduce((a,b)=>least(a)<=least(b)?a:b):null;
 if(own)own.until=Math.min(own.until,from);if(leaves)leaves.until=Math.min(leaves.until,from);
 const stays=up.find(t=>t!==leaves&&t.until>from);
 if(stays&&stays.row===1&&stays.rises===null)stays.rises=from;
 const until=from+texts.reduce((n,x)=>n+partMs(x),0);
 // alone after its own last line: it stays in that line's row
 const row=stays?1:own&&own.until===from&&own.row===1&&own.rises===null?1:0;
 out.push({line,from,until:Math.max(until,from+voiceMs(line.text)),row,rises:null,parts:partsFrom(texts,from,until)});
}
/** `lines`, in the order they were said, each with its time and place. */
export function timeLines(lines:readonly Spoken[],tickMs:number,cut:Cut=whole):Timed[]{const out:Timed[]=[];for(const l of lines)addLine(out,l,tickMs,cut);return out;}
export type Up={key:string;soulId:string;name:string;text:string;whole:string;part:number;row:0|1;from:number;until:number;private:boolean;thread:string};
/** What stands at world time `now` (ms), the upper row first. */
export const upAt=(timed:readonly Timed[],now:number):Up[]=>timed.filter(t=>t.from<=now&&now<t.until).map(t=>{
 const part=t.parts.filter(p=>p.from<=now).length-1;
 return {key:t.line.key,soulId:t.line.soulId,name:t.line.name,text:t.parts[part].text,whole:t.line.text,part,row:t.rises!==null&&now>=t.rises?0:t.row,from:t.from,until:t.until,private:!!t.line.private,thread:t.line.thread??''} as Up;
}).sort((a,b)=>a.row-b.row);

/* ---- which conversation ---- */
/** Where a speaker is, for this camera. */
export type Place={p:readonly[number,number,number];/** Drawn in the picture, near enough for a bubble. */seen:boolean;/** Outside the picture's edges. */out:boolean;/** As near as a bubble is drawn, in the picture or beside it. */near:boolean;
 /** How far from the middle of the picture and from the camera: 0 (in the middle, near) upward. */off:number;/** The side it is on, seen from the middle. */side:-1|1};
/** Who spoke within this time is in the conversation still (as Broadcast's CONVERSATION_RECENT). */
export const RECENT_MS=40_000;
/** Souls hear ordinary talk up to 5 m (v2/crates/sim/src/speech/mod.rs LEAVE): farther apart they are two conversations. Those who
 *  are in one stay in it up to APART_M, and in the middle of a line however far they are. */
export const TOGETHER_M=5.5,APART_M=7;
export type Threads=readonly {id:string;kind:string;sealed?:boolean;members?:readonly string[];hearers?:ReadonlyMap<string,number>;
 lines:readonly {key:string;tick:number;at?:number;soulId:string;name:string;text:string;replay:boolean}[]}[];
/** The lines subtitles may show. Live: what bubbles show (a new line; one brought back by a reload is not).
 *  Looking back: public lines only, since no bubble shows a private one then. */
const allowed=(sealed:boolean,replay:boolean,past:boolean)=>past?!sealed:!replay;
/** Everybody who spoke lately, the newest first: whose places the page must know. */
export function speakersLately(threads:Threads,now:number,tickMs:number,past:boolean):string[]{
 const last=new Map<string,number>();
 for(const t of threads)for(const l of t.lines){const age=now-l.tick*tickMs;if(l.tick>0&&age>=0&&age<RECENT_MS&&allowed(!!t.sealed,l.replay,past)&&(last.get(l.soulId)??-1)<l.tick)last.set(l.soulId,l.tick);}
 return [...last].sort((a,b)=>b[1]-a[1]).map(([id])=>id);
}

/** What is shown: one conversation's lines, the upper row first (none in a pause), and who has spoken in it lately. */
export type Shown={id:string;speakers:string[];up:Up[]};
/** The conversation shown is still the one to come back to after a pause this long. Words of another go before a pause. */
export const PAUSE_MS=5_000;
/** One that leaves the picture stays this long (a Soul walks behind a post). */
export const GONE_MS=700;
/** Another in the picture must be this much nearer its middle to take over; more in the middle of a line. */
export const NEARER=.35,NEARER_MID_LINE=.6;
/** A step back in time by more than this is another moment: everything is worked out anew. Less is the clock's own unevenness. */
const BACK_MS=1_000;
/** A line that would come up only for its last moment is left out. */
const GLIMPSE_MS=1_000;
/** The page finds the places of the speakers it asks for within this time. */
const PLACES_MS=1_000;
export type Look={threads:Threads;places:ReadonlyMap<string,Place>;/** World time, ms. */now:number;/** Page clock, ms. */clock:number;tickMs:number;/** Looking back. */past:boolean;
 followed?:string|null;subject?:string|null;/** The scene Broadcast follows: only its people's words, in one queue. */scene?:SceneOnAir|null;/** How this screen cuts a line. */cut?:Cut};
type Talk={id:string;aloud:boolean;private:boolean;/** Who has spoken in it lately, and when (world ms). */spoke:Map<string,number>;out:Timed[];/** The leading Soul (followed, or else Broadcast's subject), if it hears it. */heardBy:string|null};

/**
 * The subtitles of one screen, from refresh to refresh. Every line gets its time once, when it is said: one that has begun keeps it
 * whatever the page forgets later, and one that has left the screen never returns.
 *
 * The one conversation shown has a speaker in the picture, or the followed Soul is in it. Of several: the followed Soul's own, then
 * one it hears, then that of Broadcast's subject, then the nearest to the middle; the one shown is kept unless another is clearly nearer.
 * For RECENT_MS (world time) after the followed Soul, or else Broadcast's subject, has said something this page may show, only its own
 * conversations and those it hears are shown: others would be cut off each time it speaks. What cannot be shown holds nobody back (a
 * private line of a speaker out of the picture, or from before another person came; a subject out of the picture), nor does a private
 * '…': it stands while nobody else says words. A private conversation shows nobody who is outside the picture.
 */
export class SubtitleStage{
 private talks:Talk[]=[];private placed=new Set<string>();private spoke=new Map<string,number>();private now=-Infinity;private past=false;private cut:Cut=whole;
 private shown:Talk|null=null;private onAir:Timed[]=[];private seenAt=-Infinity;private made=0;/** Whom the camera is on, and when it was last in the picture (page clock). */private lead:{id:string|null|undefined;at:number}={id:null,at:-Infinity};/** Page clock when the subtitles came back after hide(); 0: not yet. */private back:number|null=null;/** Private lines that are not for whoever looks now. */private closed:ReadonlySet<string>=new Set();

 /** Another world or another moment. */
 private reset(){this.talks=[];this.placed.clear();this.spoke.clear();this.now=-Infinity;this.shown=null;this.onAir=[];this.scene=null;}
 /** Nothing is drawn now (another way to show speech, a view that is loading): a line that still stands then comes back with it. */
 hide(){this.back??=0;}
 /** Another person looks at this page, or it shows another world: no private line among `threads`, all it holds, is shown from now on. */
 forget(threads:Threads){
  this.closed=new Set(threads.flatMap(t=>t.sealed?t.lines.map(l=>l.key):[]));
  for(const k of this.talks)k.out=k.out.filter(t=>!k.private&&!t.line.private);if(this.scene)this.scene.out=this.scene.out.filter(t=>!t.line.private);
 }

 at(by:Look):Shown|null{
  const {threads,places,tickMs,past}=by,cut=by.cut??whole;
  if(by.now<this.now-BACK_MS||past!==this.past)this.reset();
  const since=this.now,now=this.now=Math.max(by.now,this.now);this.past=past;
  if(cut!==this.cut){this.cut=cut;for(const k of this.talks)for(const t of k.out)if(t.until>now){const texts=cut(t.line);if(texts.length)t.parts=partsFrom(texts,t.from,t.until);}
   if(this.scene)for(const t of this.scene.out)if(t.until>now){const texts=cut(t.line);if(texts.length)t.parts=partsFrom(texts,t.from,t.until,readMs);}}
  if(by.scene)return this.ofScene(by,by.scene,now,since);
  this.scene=null;
  const aloud:Spoken[]=[],heard=new Set<string>(),lead=by.followed??by.subject;let held=false;
  if(lead!==this.lead.id)this.lead={id:lead,at:-Infinity};if(lead&&places.get(lead)?.seen)this.lead.at=by.clock;
  const there=by.clock-this.lead.at<GONE_MS;
  for(const t of threads){
   const isAloud=t.kind==='aloud',sealed=!!t.sealed;let talk=isAloud?undefined:this.talks.find(k=>k.id===t.id);
   if(sealed&&past){if(talk)talk.out=[];continue;}
   if(talk)talk.private=sealed;
   const hears=lead?t.hearers?.get(lead):undefined,news:Spoken[]=[];
   for(const l of t.lines){
    const at=l.tick*tickMs,age=now-at;
    if(!(l.tick>0)||age<0||age>WAIT_MS+PART_MAX_MS+Math.max(RECENT_MS,l.text.length*200)||!allowed(sealed,l.replay,past))continue;
    if(age<RECENT_MS){
     if(!isAloud&&!talk)this.talks.push(talk={id:t.id,aloud:false,private:sealed,spoke:new Map(),out:[],heardBy:null});
     const spoke=talk?talk.spoke:this.spoke;if((spoke.get(l.soulId)??-Infinity)<at)spoke.set(l.soulId,at);
     if(l.soulId===lead&&(!sealed&&!!by.followed||there&&!(sealed&&(l.text==='…'||this.closed.has(l.key)))))held=true;
     if(hears!==undefined&&l.at===hears)heard.add(isAloud?l.soulId:t.id);
    }
    // whether it can still stand: only then is it worth cutting
    if(age>WAIT_MS+PART_MAX_MS+l.text.length*200||this.placed.has(l.key)||sealed&&this.closed.has(l.key))continue;
    news.push({key:l.key,tick:l.tick,soulId:l.soulId,name:l.name,text:l.text,thread:t.id,...(sealed?{private:true}:{})});
   }
   if(isAloud){aloud.push(...news);continue;}
   if(!talk){if(!news.length)continue;this.talks.push(talk={id:t.id,aloud:false,private:sealed,spoke:new Map(),out:[],heardBy:null});}
   talk.heardBy=lead&&!sealed&&(heard.has(t.id)||t.members?.includes(lead))?lead:null;
   for(const l of news.sort((a,b)=>a.tick-b.tick)){this.placed.add(l.key);addLine(talk.out,l,tickMs,cut,since);}
  }
  this.group(aloud,places,now);
  for(const l of aloud.sort((a,b)=>a.tick-b.tick)){this.placed.add(l.key);addLine(this.talks.find(k=>k.aloud&&k.spoke.has(l.soulId))!.out,l,tickMs,cut,since);}
  if(this.placed.size>4000)for(const k of this.placed){if(this.placed.size<=2000)break;this.placed.delete(k);}
  // back on the screen: the page looks for the speakers' places anew, which takes a moment
  if(this.back!==null){this.back||=by.clock;if(by.clock-this.back<PLACES_MS&&this.onAir.some(t=>t.until>now&&!places.has(t.line.soulId)))return null;this.back=null;}
  const best=this.choose(by,now,heard,held);
  // out of the screen is out for good
  const up=best?.lines??[];for(const t of this.onAir)if(!up.includes(t))t.until=Math.min(t.until,now);
  this.onAir=up;for(const t of up)t.seen=true;this.shown=best?.talk??null;
  for(const k of this.talks){k.out=k.out.filter(t=>t.until>now-PAUSE_MS);if(!k.aloud)for(const [id,at] of k.spoke)if(now-at>=RECENT_MS)k.spoke.delete(id);}
  this.talks=this.talks.filter(k=>k.out.length||k.spoke.size);
  return best&&{id:best.talk.id,speakers:best.speakers,up:upAt(up,now).map(u=>best.talk.private?{...u,private:true}:u)};
 }

 /** One queue for all that the scene's people say, in whatever conversation; gone with the scene. While it is left nothing new begins. */
 private scene:{id:string;out:Timed[];from:number;spoke:Map<string,number>;last:Exchange}|null=null;
 private ofScene(by:Look,scene:SceneOnAir,now:number,since:number):Shown{
  const {threads,places,tickMs,past}=by,cut=by.cut??whole;
  if(this.scene?.id!==scene.id){
   // (a line that stands goes on if its speaker is in this scene; one that had not begun yet finds its place anew)
   const were=this.scene?.out??this.talks.flatMap(k=>k.out.map(t=>k.private?{...t,line:{...t.line,private:true}}:t)),out:Timed[]=[];
   for(const t of were)if(t.until>now){if(t.from>now)this.placed.delete(t.line.key);else if(!out.length&&scene.has(t.line.soulId)&&(this.scene||this.onAir.some(x=>x.line.key===t.line.key)))out.push(t);}
   this.scene={id:scene.id,out,from:now,spoke:new Map(),last:new Map()};this.talks=[];this.onAir=[];this.shown=null;
  }
  const s=this.scene!,news:Spoken[]=[];
  for(const t of threads){
   const sealed=!!t.sealed;
   for(const l of t.lines){
    const at=l.tick*tickMs,age=now-at;
    if(!(l.tick>0)||age<0||age>=RECENT_MS||!scene.has(l.soulId)||!allowed(sealed,l.replay,past))continue;
    if((!sealed||places.get(l.soulId)?.seen)&&(s.spoke.get(l.soulId)??-Infinity)<at)s.spoke.set(l.soulId,at);
    if(age>BEHIND_MS||this.placed.has(l.key)||sealed&&(this.closed.has(l.key)||l.text==='…'||!places.get(l.soulId)?.seen))continue;
    this.placed.add(l.key);
    news.push({key:l.key,tick:l.tick,soulId:l.soulId,name:l.name,text:l.text,thread:t.id,...(sealed?{private:true}:{})});
   }
  }
  for(const l of news.sort((a,b)=>a.tick-b.tick))told(l,!scene.leaving&&addInExchange(s.last,s.out,l,tickMs,cut,since));
  if(scene.leaving)s.out=s.out.filter(t=>t.from<=now);
  s.out=s.out.filter(t=>t.until>now-PAUSE_MS);for(const [id,at] of s.spoke)if(now-at>=RECENT_MS)s.spoke.delete(id);
  const up=s.out.filter(t=>t.from<=now&&now<t.until&&(!t.line.private||places.get(t.line.soulId)?.seen));
  return {id:`scene:${scene.id}`,speakers:[...new Set([...s.spoke.keys(),...up.map(t=>t.line.soulId)])],up:upAt(up,now)};
 }

 /** What is said aloud belongs to who stands within earshot of whom. `news` gains the lines of a conversation that joins another before
  *  anybody saw them: they find their time there. */
 private group(news:Spoken[],places:ReadonlyMap<string,Place>,now:number){
  const was=this.talks.filter(k=>k.aloud),busy=new Set<string>(),of=new Map<string,Talk>();
  for(const [id,at] of this.spoke)if(now-at>=RECENT_MS)this.spoke.delete(id);
  for(const k of was){for(const id of k.spoke.keys())of.set(id,k);for(const t of k.out)if(t.until>now)busy.add(t.line.soulId);}
  const ids=[...new Set([...this.spoke.keys(),...busy,...news.map(l=>l.soulId)])],at=ids.map(id=>places.get(id)?.p),home=ids.map(id=>of.get(id)),top=ids.map((_,i)=>i);
  const find=(i:number):number=>{while(top[i]!==i)i=top[i];return i;},join=(i:number,j:number)=>{const a=find(i),b=find(j);if(a!==b)top[Math.max(a,b)]=Math.min(a,b);};
  for(let i=0;i<ids.length;i++)for(let j=0;j<i;j++){
   const same=!!home[i]&&home[i]===home[j],p=at[i],q=at[j];
   if(same&&busy.has(ids[i])&&busy.has(ids[j])||(p&&q?Math.hypot(p[0]-q[0],p[1]-q[1],p[2]-q[2])<=(same?APART_M:TOGETHER_M):same))join(i,j);
  }
  // in the middle of a line nobody leaves: whoever is busy stays with most of the others
  for(let i=0;i<ids.length;i++)if(home[i]&&busy.has(ids[i])&&!ids.some((_,j)=>j!==i&&home[j]===home[i]&&find(j)===find(i))){const j=ids.findIndex((_,j)=>j!==i&&home[j]===home[i]);if(j>=0)join(i,j);}
  const groups=new Map<number,{ids:string[];talk:Talk|null}>();ids.forEach((id,i)=>{const g=groups.get(find(i));if(g)g.ids.push(id);else groups.set(find(i),{ids:[id],talk:null});});
  const gone=new Set<Talk>();
  for(const k of was.sort((a,b)=>Number(b===this.shown)-Number(a===this.shown))){
   let heir:{ids:string[];talk:Talk|null}|null=null,most=0;
   for(const g of groups.values()){const n=g.ids.reduce((n,id)=>n+(of.get(id)===k?busy.has(id)?100:1:0),0);if(n>most){most=n;heir=g;}}
   if(heir&&!heir.talk){heir.talk=k;continue;}
   gone.add(k);if(heir)for(const t of k.out)if(!t.seen&&t.until>now)news.push(t.line);
  }
  this.talks=this.talks.filter(k=>!gone.has(k));
  for(const g of groups.values()){
   if(!g.talk)this.talks.push(g.talk={id:`aloud:${++this.made}`,aloud:true,private:false,spoke:new Map(),out:[],heardBy:null});
   g.talk.spoke=new Map(g.ids.map(id=>[id,this.spoke.get(id)??-Infinity]));
  }
 }

 private choose(by:Look,now:number,heard:ReadonlySet<string>,held:boolean){
  const {places,clock,followed}=by,lead=followed??by.subject;let best:{talk:Talk;lines:Timed[];speakers:string[]}|null=null,worth=-Infinity,seenAt=this.seenAt;
  for(const k of this.talks){
   const lines=k.out.filter(t=>t.from<=now&&now<t.until&&(t.seen||t.until-now>=GLIMPSE_MS)&&(!k.private||places.get(t.line.soulId)?.seen)),mine=k===this.shown;
   const speakers=[...new Set([...k.spoke.keys(),...lines.map(t=>t.line.soulId)])].filter(id=>!k.private||places.get(id)?.seen),seen=speakers.filter(id=>places.get(id)?.seen);
   const own=!!lead&&k.spoke.has(lead);
   if(k.aloud){const p=lead?places.get(lead)?.p:undefined,far=k.heardBy===lead?APART_M:TOGETHER_M;
    k.heardBy=lead&&(speakers.some(id=>{const q=places.get(id)?.p;return heard.has(id)||!!p&&!!q&&Math.hypot(p[0]-q[0],p[1]-q[1],p[2]-q[2])<=far;})||k.heardBy===lead&&mine&&lines.length>0)?lead:null;}
   if(held&&!own&&!k.heardBy)continue;
   const mind=!followed?0:own?100:k.heardBy?50:0,words=lines.some(t=>t.line.text!=='…');
   if(!seen.length&&!mind&&!(mine&&clock-this.seenAt<GONE_MS))continue;
   if(!lines.length&&!(mine&&k.out.some(t=>t.until<=now&&now-t.until<PAUSE_MS)))continue;
   const v=(words?0:lines.length?-500:-1000)+mind+(own&&!followed?10:0)+(!mine?0:lines.some(t=>now<least(t))?NEARER_MID_LINE:NEARER)
    -Math.min(2,...seen.map(id=>places.get(id)!.off));
   if(v>worth){worth=v;best={talk:k,lines,speakers};seenAt=seen.length||mind?clock:this.seenAt;}
  }
  this.seenAt=seenAt;return best;
 }
}
/** An arrow at the name of a speaker who is outside the picture, as near as a bubble is drawn: the side it is on; else null. */
export const arrowOf=(place:Place|undefined):'left'|'right'|null=>!place?.out||!place.near?null:place.side<0?'left':'right';
/** #12300: the arrow of a line that stands: it comes, turns or goes only once that has been so for ARROW_MS (the camera moves, and it would flicker). */
export const ARROW_MS=1_500;
export type Arrow={shown:'left'|'right'|null;wish:'left'|'right'|null;since:number};
export const arrowStands=(was:Arrow|undefined,wish:Arrow['wish'],now:number):Arrow=>!was||now<was.since?{shown:wish,wish,since:now}:wish!==was.wish?{...was,wish,since:now}:now-was.since>=ARROW_MS?{...was,shown:wish}:was;
/** Looking back this many times faster than the world, a line would stand under a second: no subtitles then. */
export const TOO_FAST=4;

/** The scene Broadcast follows (camera/one-scene.ts): whose words belong to the picture; `leaving`: it goes elsewhere once the line that stands is read. */
export type SceneOnAir={id:string;leaving:boolean;has(soulId:string):boolean};
let sceneNow:SceneOnAir|null=null;
export const sceneOnAir=()=>sceneNow;
export const setSceneOnAir=(v:SceneOnAir|null)=>{sceneNow=v;};
/** For a page's record (`__soulsSubtitles`): each line of the scenes followed, and whether it was shown. */
const told=(l:Spoken,shown:boolean)=>{if(l.private)return;const all=((globalThis as {__soulsSubtitles?:{tick:number;who:string;text:string;shown:boolean}[]}).__soulsSubtitles??=[]);all.push({tick:l.tick,who:l.name,text:l.text,shown});if(all.length>2000)all.shift();};

/** For Broadcast: which conversation the subtitles show, who speaks in it and until when (world ticks); null while none shows. */
export type OnAir={speakers:string[];speaking:{soulId:string;from:number;until:number}[]};
let onAirNow:OnAir|null=null;
export const subtitlesOnAir=()=>onAirNow;
export const setOnAir=(v:OnAir|null)=>{onAirNow=v;};
