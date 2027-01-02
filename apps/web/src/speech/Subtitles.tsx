import {useEffect,useLayoutEffect,useMemo,useRef,useState,useSyncExternalStore,type CSSProperties,type RefObject} from 'react';
import type {WorldViewerState} from '../world/WorldViewer.ts';
import type {DialogueThread} from './dialogue-threads.ts';
import {participants} from './dialogue-threads.ts';
import {coloursFor,soulColours} from '../souls/soul-colours.ts';
import {session,watchSession} from '../account/auth-session.ts';
import {playSpeed} from '../v2-engine/history.ts';
import {bubbleCould,headPlaces,POPUP_NEAR_M,showSpeech,speakingNow} from './dialogue-speaking.ts';
import {arrowOf,arrowStands,type Arrow,besideWords,CHOICE_WORDS,chooseConversation,CONVERSATION_CHOICES,conversationChoice,cutLine,liftOver,noRoomOver,onConversationChoice,RECENT_MS,rowsOf,sceneOnAir,setOnAir,speakersLately,speechLook,SubtitleStage,TOO_FAST,type ConversationChoice as Choice,type Place,type SpeechLook,type Spoken,type Up} from './subtitles.ts';
import {TICK_US} from '../v2-engine/tick.ts';
import {onAir} from '../start/on-air.ts';
import './Subtitles.css';

const TICK_MS=TICK_US/1000,NOBODY:string[]=[];
/** Who looks at this page. */
const viewerNow=()=>{const v=session();return JSON.stringify([!!v?.authed,v?.scope??null]);};
const media=(q:string)=>{try{return matchMedia(q).matches;}catch{return false;}};

/** The Camera menu's choice: how conversation is shown (#10938). */
export function ConversationChoice(){
 const choice=useSyncExternalStore(onConversationChoice,conversationChoice,()=>'automatic' as const);
 return <label className="conversation-choice">Conversation<select value={choice} onChange={e=>chooseConversation(e.target.value as Choice)}>{CONVERSATION_CHOICES.map(c=><option key={c} value={c}>{CHOICE_WORDS[c]}</option>)}</select></label>;
}

/** Whom the camera follows, or flies to. */
const followedIn=(state:WorldViewerState|null)=>state?.flyingTo??(state?.cameraMode==='follow'?state.selection.soulId:null);
/** How far God Mode's Build bar reaches up from the picture's bottom edge, px; 0 while it is closed (#11103). The browser tells when
 *  the bar comes, goes or changes its height, also while the world is paused: nothing asks in between. */
export function useBuildBar(root:RefObject<HTMLDivElement|null>):number{
 const [up,setUp]=useState(0),watched=useRef<{home:Element|null;stop:()=>void}>({home:null,stop:()=>{}});
 useEffect(()=>{
  const frame=root.current,home=frame?.querySelector('.world-viewer')??null;if(!frame||watched.current.home===home)return;
  watched.current.stop();let bar:Element|null=null;
  const measure=()=>setUp(bar?.isConnected?Math.max(0,Math.ceil(frame.getBoundingClientRect().bottom-bar.getBoundingClientRect().top)):0);
  const size=new ResizeObserver(measure),look=()=>{const now=home?.querySelector(':scope>[data-build-bar]')??null;if(now===bar)return;size.disconnect();bar=now;if(bar)size.observe(bar);measure();};
  const come=new MutationObserver(look);if(home)come.observe(home,{childList:true});look();
  watched.current={home,stop:()=>{come.disconnect();size.disconnect();}};
 });
 useEffect(()=>()=>{watched.current.stop();watched.current={home:null,stop:()=>{}};},[]);
 return up;
}
/** Words over the heads of Souls who stand close together stand one over the other, and above the Build bar or its tray (#11039). Read a few
 *  times a second, when the dock is told of the world, and at once when a line begins; in between each line rides on its head. Raised by their margin, which glides
 *  (DialogueDock.css): `translate` is LiveWorld's, in every picture. A conversation's button stands beside them. Nothing is read with subtitles, or with one line on its head and no bar. */
export function useWordsApart(root:RefObject<HTMLDivElement|null>,build:number,look:SpeechLook){
 const stood=useRef(new Map<HTMLElement,{line:string|undefined;up:number}>()),open=useRef(false),aside=useRef(false),placed=useRef(()=>{});
 useEffect(()=>{const place=placed.current=()=>{
  const frame=root.current,was=stood.current;if(!frame||look!=='bubbles'&&!was.size)return;
  const bar=build>0?frame.querySelector('[data-build-bar]')?.getBoundingClientRect():undefined,same=open.current===!!bar;open.current=!!bar;
  // the lines that stand, and how far up each was put; all are new when the bar comes or goes
  const lines=look==='bubbles'?[...frame.querySelectorAll<HTMLElement>('.world-speech-bubble>.dialogue-popup:not([hidden])')].map(p=>{const el=p.parentElement!,line=p.dataset.key,w=was.get(el);return {el,line,was:same&&w?.line===line?w?.up:undefined};}):[];
  const now=new Map(lines.map(l=>[l.el,{line:l.line,up:l.was??0}])),free:{left:number;right:number;top:number;bottom:number}[]=[];
  if(lines.length>(bar||lines[0]?.was?0:1)){
   const words=lines.map(l=>{const r=l.el.getBoundingClientRect(),up=Number.parseFloat(getComputedStyle(l.el).marginTop)||0;return {...l,left:r.left,right:r.right,top:r.top-up,bottom:r.bottom-up,since:speakingNow.get(l.el.dataset.soulId??'')?.since};}).filter(w=>w.right>w.left);
   liftOver(bar,words,frame.querySelector('.world-hud')?.getBoundingClientRect().bottom,frame.clientHeight/3).forEach((up,i)=>{const w=words[i]!;now.get(w.el)!.up=up;if(!bar||w.bottom-up<=bar.top||w.right<=bar.left||w.left>=bar.right)free.push({left:w.left,right:w.right,top:w.top-up,bottom:w.bottom-up});});
  }
  for(const el of new Set([...was.keys(),...now.keys()])){const up=now.get(el)?.up??0;if(up===(was.get(el)?.up??0))continue;const fresh=now.has(el)&&now.get(el)!.line!==was.get(el)?.line;/* begins in its place, only who stands glides */if(fresh)el.style.transition='none';el.style.marginTop=up?`${-up}px`:'';if(fresh){void el.offsetWidth;el.style.transition='';}}
  stood.current=now;
  // a conversation's button that would cover them goes beside them, and beside another's that stands there; back when they have ended
  const words=free.length;if(!words&&!aside.current)return;aside.current=false;
  const buttons=[...frame.querySelectorAll<HTMLElement>('.conversation-marker')].map(el=>{const r=el.getBoundingClientRect(),was=-Number.parseFloat(el.style.marginLeft)||0,by=-Number.parseFloat(getComputedStyle(el).marginLeft)||0;return {el,was,left:r.left+by,right:r.right+by,top:r.top,bottom:r.bottom};}).sort((a,b)=>b.left-a.left);
  for(const {el,was,...at} of buttons){const by=words?besideWords(at,free,was):0;if(by!==was)el.style.marginLeft=by?`${-by}px`:'';if(by)aside.current=true;free.push({...at,left:at.left-by,right:at.right-by});}
 };
  // once more when the world stands still: a line is painted a moment after the dock is told of it
  place();const again=look==='bubbles'?setTimeout(place,300):undefined;return()=>clearTimeout(again);
 });
 // a line that begins is placed before it is first drawn; a Soul's first one comes into the page with its bubble
 useEffect(()=>{const frame=root.current;if(!frame||look!=='bubbles')return;const seen=new MutationObserver(all=>{if(all.some(m=>m.type==='childList'?[...m.addedNodes].some(n=>n instanceof HTMLElement&&n.matches('.world-speech-bubble')):(m.target as Element).classList.contains('dialogue-popup')))placed.current();});seen.observe(frame,{subtree:true,childList:true,attributes:true,attributeFilter:['data-key','hidden']});return()=>seen.disconnect();},[look]);
 useEffect(()=>()=>{for(const el of stood.current.keys())el.style.marginTop='';},[]);
}
/** How speech is shown now, and whose places in the picture the subtitles need. `noRoom`: subtitles have no place, bubbles do. */
export function useSpeechLook(state:WorldViewerState|null,threads:readonly DialogueThread[],held:boolean,noRoom:boolean):{look:SpeechLook;wanted:readonly string[]}{
 const choice=useSyncExternalStore(onConversationChoice,conversationChoice,()=>'automatic' as const),wish=speechLook(choice,state),look=noRoom&&wish==='subtitles'?'bubbles':wish;
 const talk=look==='subtitles'&&held?speakersLately(threads,state!.shownTick!*TICK_MS,TICK_MS,state!.presentation==='history').slice(0,24):NOBODY,lead=followedIn(state)??state?.broadcastSoulId;
 // the Soul the camera is on may only listen: what is said near it is said to it
 return {look,wanted:talk.length&&lead&&!talk.includes(lead)?[...talk,lead]:talk};
}

export const noRoomIn=(frame:HTMLElement|null,build:number,state:WorldViewerState|null)=>!!frame&&noRoomOver(build,frame.clientWidth,frame.clientHeight,!!followedIn(state));

/** The letters of a stream, px: a share of the whole picture, so that they are as large on a phone that shows it small, and in any window it is made in.
 *  A line there is at most so many letters' heights wide, and there are never more than two rows (Subtitles.css, `.air`). */
const airSize=()=>Math.round(Math.max(20,Math.min(innerWidth*.0235,innerHeight*.0418))),AIR_EM=34;
/** How a line is cut on a screen `wide` pixels wide: a part takes one row of text on a wide screen, two on a narrower one, its speaker's
 *  name included. Measured in the very letters it is drawn with (Subtitles.css). */
function cutter(wide:number,air:number|null,onAirRows:number):(line:Spoken)=>readonly string[]{
 const phone=wide<=700,size=air??(phone?17:20),rows=air?onAirRows:wide<=1000?2:1,width=Math.min(air?air*AIR_EM:940,wide-(phone?16:48))-(phone?22:28)-4;
 const pen=document.createElement('canvas').getContext('2d');if(!pen)return l=>cutLine(l.text);
 const measure=(weight:number)=>(text:string)=>{pen.font=`${weight} ${size}px system-ui, sans-serif`;return pen.measureText(text).width;},words=measure(500);
 return l=>{const name=measure(800)(`${l.name}:`)+size*1.8,gap='\u00a0'.repeat(Math.ceil(name/words('\u00a0')));
  // the name stands before the first row: as wide a stretch that is not broken
  return cutLine(l.text,part=>rowsOf(gap+part,width,words)<=rows);};
}

/** The subtitles' memory, which the dialogue dock keeps while they are not drawn, so that a change of person or world in the meantime
 *  counts. `threads`: all the page holds. */
export type Screen={scope:string;viewer:string;of:SubtitleStage;talk:string;colours:Map<string,string>;/** The panel's threads of the conversation shown, and when a line of each last stood there (world ms). */threads:Map<string,number>};
/** `thread` is what the subtitles show, or showed last and not long ago: a marker over its speakers would say nothing new. */
export const underSubtitles=(screen:Screen,thread:string,tick:number)=>tick*TICK_MS-(screen.threads.get(thread)??-Infinity)<RECENT_MS;
export function useScreen(scope:string,threads:()=>Iterable<DialogueThread>):Screen{
 const screen=useRef<Screen|null>(null),viewer=useSyncExternalStore(watchSession,viewerNow,viewerNow),was=screen.current;
 if(was?.scope!==scope)screen.current={scope,viewer,of:new SubtitleStage(),talk:'',colours:new Map(),threads:new Map()};
 const now=screen.current!;if(was&&(was!==now||was.viewer!==viewer))now.of.forget([...threads()]);
 now.viewer=viewer;return now;
}

/** Subtitles at the bottom of the picture: one conversation, at most two speakers, each with its name in its own colour; in the scene Broadcast follows one line at a time. */
export function Subtitles({root,screen:s,state,threads,held,look,build,readInCard,chatColour}:{root:RefObject<HTMLDivElement|null>;screen:Screen;state:WorldViewerState|null;threads:readonly DialogueThread[];held:boolean;look:SpeechLook;/** The Build bar's reach (useBuildBar). */build:number;/** The panel's thread whose newest line is seen in the open card: its words aren't drawn here as well. Its speakers keep their marks. */readInCard:string|null;/** With Soul chat open: each Soul's colour there, which its subtitles take too. */chatColour?:ReadonlyMap<string,string>}){
 const cuts=useRef<{for:string;cut:ReturnType<typeof cutter>}|null>(null),box=useRef<HTMLDivElement>(null),rows=useRef(new Map<string,{row:number;top:number}>()),foot=useRef<number|null>(null),plates=useRef(new Map<string,HTMLElement>()),arrows=useRef(new Map<string,Arrow>());
 const past=state?.presentation==='history',on=held&&look==='subtitles'&&!(past&&playSpeed()>=TOO_FAST),tick=state?.shownTick??0,now=tick*TICK_MS;
 // (in the scene Broadcast follows one speaks at a time, and has both rows of a stream; else two may, a row each)
 const inScene=state?.cameraMode==='broadcast'&&!state.flyingTo,air=onAir(location.search)?airSize():null;
 const {up,places,colours,speakers}=useMemo(()=>{
  if(!on){s.of.hide();return {up:[] as Up[],places:new Map<string,Place>(),colours:new Map<string,string>(),speakers:NOBODY};}
  const clock=performance.now(),places=new Map<string,Place>(),clear=new Set((state?.speechAnchors??[]).filter(a=>a.visible).map(a=>a.soulId));
  for(const [id,h] of headPlaces){const out=h.ahead<=0||Math.abs(h.x)>1||Math.abs(h.y)>1,near=h.distance<=POPUP_NEAR_M;
   places.set(id,{p:h.p,out,near,seen:!out&&near&&(clear.has(id)||bubbleCould(id,clock)),off:Math.hypot(h.x,h.y)+h.distance/POPUP_NEAR_M/2,side:h.x<0?-1:1});}
  const wide=root.current?.clientWidth||innerWidth;// (a stream's lines are cut as if its chat were open, so that none grows a row when it opens: SoulChat.css, 25vw)
  const room=air?Math.min(wide,innerWidth*.75):wide,size=`${room}/${air}/${inScene}`;if(cuts.current?.for!==size)cuts.current={for:size,cut:cutter(room,air,inScene?2:1)};
  const shown=s.of.at({threads,places,now,clock,tickMs:TICK_MS,past,followed:followedIn(state),subject:state?.broadcastSoulId,scene:inScene?sceneOnAir():null,cut:cuts.current.cut}),up=shown?.up??[];
  // the panel's colour, unless two who talk here have one much alike there; it stays while the conversation is shown
  if(shown&&shown.id!==s.talk){s.talk=shown.id;s.threads.clear();s.colours=new Map([...s.colours].filter(([id])=>up.some(u=>u.soulId===id)));}
  for(const u of up)s.threads.set(u.thread,now);
  for(const id of s.colours.keys())if(shown&&!shown.speakers.includes(id))s.colours.delete(id);
  const wish=(id:string)=>{const t=threads.find(t=>t.id===up.find(u=>u.soulId===id)?.thread);return (t?soulColours.of(participants(t),t.id).get(id):undefined)??soulColours.liked(id);};
  const colours=coloursFor(up.map(u=>u.soulId),s.colours,wish);for(const u of up){const c=chatColour?.get(u.soulId);if(c)colours.set(u.soulId,c);}s.colours=new Map([...s.colours,...colours]);
  return {up,places,colours,speakers:shown?.speakers??NOBODY};
 },[on,s,s.viewer,threads,state,chatColour]);// eslint-disable-line react-hooks/exhaustive-deps
 useEffect(()=>{showSpeech(look,new Map(up.map(u=>[u.soulId,{colour:colours.get(u.soulId)??'#fff',thread:u.thread}])));setOnAir(up.length?{speakers,speaking:up.map(u=>({soulId:u.soulId,from:u.from/TICK_MS,until:u.until/TICK_MS}))}:null);});
 useEffect(()=>()=>{s.of.hide();showSpeech('bubbles');setOnAir(null);for(const el of plates.current.values())el.classList.remove('under-its-words');plates.current.clear();},[s]);
 // clear of an open card: beside it on a wide screen, above it on a phone; and above the Build bar on both
 useLayoutEffect(()=>{
  const el=box.current,frame=root.current;if(!up.length)foot.current=null;if(!el||!frame||!up.length)return;
  const f=frame.getBoundingClientRect(),panel=frame.querySelector<HTMLElement>('.human-panel:not([hidden])')?.getBoundingClientRect(),dock=frame.querySelector<HTMLElement>('.dialogue-dock.contextual')?.getBoundingClientRect();
  const wide=!media('(max-width: 700px)'),set=(k:string,v:number)=>{const t=v>0?`${Math.ceil(v)}px`:'0px';if(el.style.getPropertyValue(k)!==t)el.style.setProperty(k,t);};
  set('--right',wide&&panel?.width?f.right-panel.left:0);set('--left',wide&&dock?.width?dock.right-f.left:0);set('--above',Math.max(build,!wide&&panel?.height?f.bottom-panel.top:0));
  // on a phone also above the chip at the foot, when there is one; lines that stand don't sink when it goes. Where the chip rests, not where it is
  // while it slides in from above: the highest is kept
  if(!wide)foot.current=Math.max(foot.current??0,...[...frame.querySelectorAll<HTMLElement>('.soul-chip')].filter(e=>e.offsetParent&&e.offsetHeight>0).map(e=>{const p=e.offsetParent!;return f.bottom-p.getBoundingClientRect().top-p.clientTop-e.offsetTop;}));
  set('--foot',wide?0:foot.current!);
  // a plate that lies under its own Soul's words goes until they are said: the name is at their front
  const words=[...el.querySelectorAll('p')].map(p=>p.getBoundingClientRect());
  for(const u of up)if(!plates.current.has(u.soulId)){
   const plate=frame.querySelector<HTMLElement>(`.world-labels [data-soul-id="${CSS.escape(u.soulId)}"]:not(.world-speech-bubble)`),r=plate?.getBoundingClientRect();
   if(plate&&r&&words.some(w=>Math.min(w.right,r.right)>Math.max(w.left,r.left)&&Math.min(w.bottom,r.bottom)>Math.max(w.top,r.top))){plate.classList.add('under-its-words');plates.current.set(u.soulId,plate);}
  }
 });
 useEffect(()=>{for(const [id,el] of plates.current)if(!up.some(u=>u.soulId===id&&u.thread!==readInCard)){el.classList.remove('under-its-words');plates.current.delete(id);}});
 // a third speaker moves the line that stays up one row: it glides there, and the new one comes in below it at the same pace, never over it
 useLayoutEffect(()=>{
  const next=new Map<string,{row:number;top:number}>(),come:HTMLElement[]=[];let by=0;
  for(const el of box.current?.querySelectorAll<HTMLElement>('[data-line]')??[]){
   const key=el.dataset.line!,row=Number(el.dataset.row),top=el.offsetTop,old=rows.current.get(key);next.set(key,{row,top});
   if(!old)come.push(el);else if(old.row!==row){by=old.top-top;come.push(el);}
  }
  if(by&&!media('(prefers-reduced-motion: reduce)'))for(const el of come)el.animate?.([{transform:`translateY(${by}px)`},{transform:'none'}],{duration:180,easing:'ease-out'});
  rows.current=next;
 });
 if(look!=='subtitles')return null;
 const drawn=up.filter(u=>u.thread!==readInCard);arrows.current=new Map(drawn.map(u=>[u.key,arrowStands(arrows.current.get(u.key),arrowOf(places.get(u.soulId)),now)]));
 return <>
  <div className={air?`subtitles air${inScene?' scene':''}`:'subtitles'} ref={box} style={air?{fontSize:air}:undefined} aria-hidden="true" hidden={!drawn.length}>{drawn.map(u=>{const arrow=arrows.current.get(u.key)?.shown;
   return <p key={u.key} data-line={u.key} data-row={u.row} data-older={u.row===0&&drawn.length>1?'':undefined} style={{'--soul':colours.get(u.soulId)} as CSSProperties}><span><b>{arrow==='left'&&<i>←</i>}{u.name}{arrow==='right'&&<i>→</i>}:</b> {u.private?'🔒 ':''}{u.text}</span></p>;})}</div>
  {/* read out once each, as it comes up: what the eye sees now, here or in the card, and nothing else */}
  <div className="subtitles-read" role="log" aria-live="polite" aria-relevant="additions" aria-label="Conversation">{up.map(u=><p key={`${u.key}/${u.part}`}>{u.name}{u.private?', privately':''}: {u.text}</p>)}</div>
 </>;
}
