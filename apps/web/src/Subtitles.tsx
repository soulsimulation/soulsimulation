import {useEffect,useLayoutEffect,useMemo,useRef,useState,useSyncExternalStore,type CSSProperties,type RefObject} from 'react';
import type {WorldViewerState} from './WorldViewer.ts';
import type {DialogueThread} from './dialogue-threads.ts';
import {participants} from './dialogue-threads.ts';
import {coloursFor,soulColours} from './soul-colours.ts';
import {session,watchSession} from './auth-session.ts';
import {playSpeed} from './v2-engine/history.ts';
import {bubbleCould,headPlaces,POPUP_NEAR_M,showSpeech,speakingNow} from './dialogue-speaking.ts';
import {arrowOf,besideWords,CHOICE_WORDS,chooseConversation,CONVERSATION_CHOICES,conversationChoice,cutLine,liftOver,noRoomOver,onConversationChoice,RECENT_MS,rowsOf,setOnAir,speakersLately,speechLook,SubtitleStage,TOO_FAST,type ConversationChoice as Choice,type Place,type SpeechLook,type Spoken,type Up} from './subtitles.ts';
import {TICK_US} from './v2-engine/tick.ts';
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
/** Words over a head that would lie behind the Build bar or its tray stand above it, one over the other (#11039: a phone on its side, where the
 *  subtitles have no room and the tray covers half the picture). Raised by their margin: `translate` is LiveWorld's, in every picture. */
export function useWordsAboveBar(root:RefObject<HTMLDivElement|null>,build:number){
 const lifted=useRef(new Set<HTMLElement>());
 useEffect(()=>{
  const frame=root.current,bar=build>0?frame?.querySelector('[data-build-bar]')?.getBoundingClientRect():undefined;if(!frame||!bar&&!lifted.current.size)return;
  const words=bar?[...frame.querySelectorAll<HTMLElement>('.world-speech-bubble:has(>.dialogue-popup:not([hidden]))')].map(el=>{const r=el.getBoundingClientRect(),up=Number.parseFloat(getComputedStyle(el).marginTop)||0;return {el,at:{left:r.left,right:r.right,top:r.top-up,bottom:r.bottom-up,since:speakingNow.get(el.dataset.soulId??'')?.since}};}):[];
  const by=liftOver(bar,words.map(w=>w.at),frame.querySelector('.world-hud')?.getBoundingClientRect().bottom),up=new Set(words.filter((_,i)=>by[i]).map(w=>w.el));
  words.forEach(({el},i)=>{if(by[i])el.style.marginTop=`${-by[i]!}px`;});
  for(const el of lifted.current)if(!up.has(el))el.style.marginTop='';
  lifted.current=up;
  // a conversation's button that would cover them goes beside them, and beside another's that stands there
  const free=up.size?words.map(({at},i)=>({left:at.left,right:at.right,top:at.top-by[i]!,bottom:at.bottom-by[i]!})).filter(w=>w.bottom<=bar!.top):[];
  for(const el of frame.querySelectorAll<HTMLElement>('.conversation-marker')){const r=el.getBoundingClientRect(),was=Number.parseFloat(el.style.marginLeft)||0,at={left:r.left-was,right:r.right-was,top:r.top,bottom:r.bottom},by=besideWords(at,free);el.style.marginLeft=by?`${-by}px`:'';if(up.size)free.push({...at,left:at.left-by,right:at.right-by});}
 });
 useEffect(()=>()=>{for(const el of lifted.current)el.style.marginTop='';},[]);
}
/** How speech is shown now, and whose places in the picture the subtitles need. `noRoom`: subtitles have no place, bubbles do. */
export function useSpeechLook(state:WorldViewerState|null,threads:readonly DialogueThread[],held:boolean,noRoom:boolean):{look:SpeechLook;wanted:readonly string[]}{
 const choice=useSyncExternalStore(onConversationChoice,conversationChoice,()=>'automatic' as const),wish=speechLook(choice,state),look=noRoom&&wish==='subtitles'?'bubbles':wish;
 const talk=look==='subtitles'&&held?speakersLately(threads,state!.shownTick!*TICK_MS,TICK_MS,state!.presentation==='history').slice(0,24):NOBODY,lead=followedIn(state)??state?.broadcastSoulId;
 // the Soul the camera is on may only listen: what is said near it is said to it
 return {look,wanted:talk.length&&lead&&!talk.includes(lead)?[...talk,lead]:talk};
}

export const noRoomIn=(frame:HTMLElement|null,build:number,state:WorldViewerState|null)=>!!frame&&noRoomOver(build,frame.clientWidth,frame.clientHeight,!!followedIn(state));

/** How a line is cut on a screen `wide` pixels wide: a part takes one row of text on a wide screen, two on a narrower one, its speaker's
 *  name included. Measured in the very letters it is drawn with (Subtitles.css). */
function cutter(wide:number):(line:Spoken)=>readonly string[]{
 const phone=wide<=700,size=phone?17:20,rows=wide<=1000?2:1,width=Math.min(940,wide-(phone?16:48))-(phone?22:28)-4;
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

/** Subtitles at the bottom of the picture: one conversation, at most two speakers, each with its name in its own colour. */
export function Subtitles({root,screen:s,state,threads,held,look,build,readInCard}:{root:RefObject<HTMLDivElement|null>;screen:Screen;state:WorldViewerState|null;threads:readonly DialogueThread[];held:boolean;look:SpeechLook;/** The Build bar's reach (useBuildBar). */build:number;/** The panel's thread whose newest line is seen in the open card: its words aren't drawn here as well. Its speakers keep their marks. */readInCard:string|null}){
 const cuts=useRef<{wide:number;cut:ReturnType<typeof cutter>}|null>(null),box=useRef<HTMLDivElement>(null),rows=useRef(new Map<string,{row:number;top:number}>()),foot=useRef<number|null>(null),plates=useRef(new Map<string,HTMLElement>());
 const past=state?.presentation==='history',on=held&&look==='subtitles'&&!(past&&playSpeed()>=TOO_FAST),tick=state?.shownTick??0,now=tick*TICK_MS;
 const {up,places,colours,speakers}=useMemo(()=>{
  if(!on){s.of.hide();return {up:[] as Up[],places:new Map<string,Place>(),colours:new Map<string,string>(),speakers:NOBODY};}
  const clock=performance.now(),places=new Map<string,Place>(),clear=new Set((state?.speechAnchors??[]).filter(a=>a.visible).map(a=>a.soulId));
  for(const [id,h] of headPlaces){const out=h.ahead<=0||Math.abs(h.x)>1||Math.abs(h.y)>1,near=h.distance<=POPUP_NEAR_M;
   places.set(id,{p:h.p,out,near,seen:!out&&near&&(clear.has(id)||bubbleCould(id,clock)),off:Math.hypot(h.x,h.y)+h.distance/POPUP_NEAR_M/2,side:h.x<0?-1:1});}
  const wide=root.current?.clientWidth||innerWidth;if(cuts.current?.wide!==wide)cuts.current={wide,cut:cutter(wide)};
  const shown=s.of.at({threads,places,now,clock,tickMs:TICK_MS,past,followed:followedIn(state),subject:state?.broadcastSoulId,cut:cuts.current.cut}),up=shown?.up??[];
  // the panel's colour, unless two who talk here have one much alike there; it stays while the conversation is shown
  if(shown&&shown.id!==s.talk){s.talk=shown.id;s.threads.clear();s.colours=new Map([...s.colours].filter(([id])=>up.some(u=>u.soulId===id)));}
  for(const u of up)s.threads.set(u.thread,now);
  for(const id of s.colours.keys())if(shown&&!shown.speakers.includes(id))s.colours.delete(id);
  const wish=(id:string)=>{const t=threads.find(t=>t.id===up.find(u=>u.soulId===id)?.thread);return (t?soulColours.of(participants(t),t.id).get(id):undefined)??soulColours.liked(id);};
  const colours=coloursFor(up.map(u=>u.soulId),s.colours,wish);s.colours=new Map([...s.colours,...colours]);
  return {up,places,colours,speakers:shown?.speakers??NOBODY};
 },[on,s,s.viewer,threads,state]);// eslint-disable-line react-hooks/exhaustive-deps
 useEffect(()=>{showSpeech(look,new Map(up.map(u=>[u.soulId,{colour:colours.get(u.soulId)??'#fff',thread:u.thread}])));setOnAir(up.length?{speakers,speaking:up.map(u=>({soulId:u.soulId,from:u.from/TICK_MS,until:u.until/TICK_MS}))}:null);});
 useEffect(()=>()=>{s.of.hide();showSpeech('bubbles');setOnAir(null);for(const el of plates.current.values())el.classList.remove('under-its-words');plates.current.clear();},[s]);
 // clear of an open card: beside it on a wide screen, above it on a phone; and above the Build bar on both
 useLayoutEffect(()=>{
  const el=box.current,frame=root.current;if(!up.length)foot.current=null;if(!el||!frame||!up.length)return;
  const f=frame.getBoundingClientRect(),panel=frame.querySelector<HTMLElement>('.human-panel:not([hidden])')?.getBoundingClientRect(),dock=frame.querySelector<HTMLElement>('.dialogue-dock.contextual')?.getBoundingClientRect();
  const wide=!media('(max-width: 700px)'),set=(k:string,v:number)=>{const t=v>0?`${Math.ceil(v)}px`:'0px';if(el.style.getPropertyValue(k)!==t)el.style.setProperty(k,t);};
  set('--right',wide&&panel?.width?f.right-panel.left:0);set('--left',wide&&dock?.width?dock.right-f.left:0);set('--above',Math.max(build,!wide&&panel?.height?f.bottom-panel.top:0));
  // on a phone also above the chip at the foot, when there is one; lines that stand don't sink when it goes
  if(!wide)foot.current=Math.max(foot.current??0,...[...frame.querySelectorAll('.soul-chip')].map(e=>e.getBoundingClientRect()).filter(r=>r.height>0).map(r=>f.bottom-r.top));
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
 const drawn=up.filter(u=>u.thread!==readInCard);
 return <>
  <div className="subtitles" ref={box} aria-hidden="true" hidden={!drawn.length}>{drawn.map(u=>{const arrow=arrowOf(places.get(u.soulId));
   return <p key={u.key} data-line={u.key} data-row={u.row} data-older={u.row===0&&drawn.length>1?'':undefined} style={{'--soul':colours.get(u.soulId)} as CSSProperties}><span><b>{arrow==='left'&&<i>←</i>}{u.name}{arrow==='right'&&<i>→</i>}:</b> {u.private?'🔒 ':''}{u.text}</span></p>;})}</div>
  {/* read out once each, as it comes up: what the eye sees now, here or in the card, and nothing else */}
  <div className="subtitles-read" role="log" aria-live="polite" aria-relevant="additions" aria-label="Conversation">{up.map(u=><p key={`${u.key}/${u.part}`}>{u.name}{u.private?', privately':''}: {u.text}</p>)}</div>
 </>;
}
