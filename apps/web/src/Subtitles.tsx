import {useEffect,useLayoutEffect,useMemo,useRef,useSyncExternalStore,type CSSProperties,type RefObject} from 'react';
import type {WorldViewerState} from './WorldViewer.ts';
import type {DialogueThread} from './dialogue-threads.ts';
import {soulColours} from './soul-colours.ts';
import {bubbleCould,headPlaces,POPUP_NEAR_M,showSpeech} from './dialogue-speaking.ts';
import {arrowOf,CHOICE_WORDS,chooseConversation,CONVERSATION_CHOICES,conversationChoice,conversationsAt,cutLine,onConversationChoice,rowsOf,setOnAir,showConversation,speakersLately,speechLook,type ConversationChoice as Choice,type Place,type Shown,type SpeechLook,type Spoken,type Up} from './subtitles.ts';
import {TICK_US} from './v2-engine/tick.ts';
import './Subtitles.css';

const TICK_MS=TICK_US/1000,NOBODY:string[]=[];
const media=(q:string)=>{try{return matchMedia(q).matches;}catch{return false;}};

/** The Camera menu's choice: how conversation is shown (#10938). */
export function ConversationChoice(){
 const choice=useSyncExternalStore(onConversationChoice,conversationChoice,()=>'automatic' as const);
 return <label className="conversation-choice">Conversation<select value={choice} onChange={e=>chooseConversation(e.target.value as Choice)}>{CONVERSATION_CHOICES.map(c=><option key={c} value={c}>{CHOICE_WORDS[c]}</option>)}</select></label>;
}

/** How speech is shown now, and whose places in the picture the subtitles need. */
export function useSpeechLook(state:WorldViewerState|null,threads:readonly DialogueThread[],held:boolean):{look:SpeechLook;wanted:readonly string[]}{
 const choice=useSyncExternalStore(onConversationChoice,conversationChoice,()=>'automatic' as const),look=speechLook(choice,state);
 const wanted=look==='subtitles'&&held?speakersLately(threads,state!.shownTick!*TICK_MS,TICK_MS,state!.presentation==='history').slice(0,24):NOBODY;
 return {look,wanted};
}

/** How a line is cut on a screen `wide` pixels wide: a part takes one row of text on a wide screen, two on a narrower one, its speaker's
 *  name included. Measured in the very letters it is drawn with (Subtitles.css). */
function cutter(wide:number):(line:Spoken)=>readonly string[]{
 const phone=wide<=700,size=phone?17:20,rows=wide<=1000?2:1,width=Math.min(940,wide-(phone?16:48))-(phone?22:28)-4,cut=new Map<string,readonly string[]>();
 const pen=document.createElement('canvas').getContext('2d');if(!pen)return l=>cutLine(l.text);
 const measure=(weight:number)=>(text:string)=>{pen.font=`${weight} ${size}px system-ui, sans-serif`;return pen.measureText(text).width;},words=measure(500);
 return l=>{let parts=cut.get(l.key);
  if(!parts){const name=measure(800)(`${l.name}:`)+size*1.8,gap='\u00a0'.repeat(Math.ceil(name/words('\u00a0')));
   // the name stands before the first row: as wide a stretch that is not broken
   parts=cutLine(l.text,part=>rowsOf(gap+part,width,words)<=rows);cut.set(l.key,parts);if(cut.size>400)cut.delete(cut.keys().next().value!);}
  return parts;};
}

/** Subtitles at the bottom of the picture: one conversation, at most two speakers, each with its name in its own colour. */
export function Subtitles({root,state,threads,held,look}:{root:RefObject<HTMLDivElement|null>;state:WorldViewerState|null;threads:readonly DialogueThread[];held:boolean;look:SpeechLook}){
 const was=useRef<Shown|null>(null),met=useRef<string[]>([]),cuts=useRef<{wide:number;cut:ReturnType<typeof cutter>}|null>(null),box=useRef<HTMLDivElement>(null),rows=useRef(new Map<string,{row:number;top:number}>());
 const said=useRef<{seen:Set<string>;lines:{key:string;text:string}[]}>({seen:new Set(),lines:[]});
 const on=held&&look==='subtitles',tick=state?.shownTick??0,now=tick*TICK_MS;
 const {up,places,colours}=useMemo(()=>{
  if(!on){was.current=null;return {up:[] as Up[],places:new Map<string,Place>(),colours:new Map<string,string>()};}
  const clock=performance.now(),places=new Map<string,Place>(),clear=new Set((state?.speechAnchors??[]).filter(a=>a.visible).map(a=>a.soulId));
  for(const [id,h] of headPlaces){const out=h.ahead<=0||Math.abs(h.x)>1||Math.abs(h.y)>1;
   places.set(id,{p:h.p,out,seen:!out&&h.distance<=POPUP_NEAR_M&&(clear.has(id)||bubbleCould(id,clock)),off:Math.hypot(h.x,h.y)+h.distance/POPUP_NEAR_M/2,side:h.x<0?-1:1});}
  const wide=root.current?.clientWidth||innerWidth;if(cuts.current?.wide!==wide)cuts.current={wide,cut:cutter(wide)};
  const follows=state?.flyingTo??(state?.cameraMode==='follow'?state.selection.soulId:null);
  const shown=was.current=showConversation(was.current,conversationsAt(threads,places,now,TICK_MS,state?.presentation==='history'),places,
   {followed:follows,subject:state?.broadcastSoulId,now,clock,tickMs:TICK_MS,cut:cuts.current.cut});
  const up=shown?.up??[];for(const u of up)if(!met.current.includes(u.soulId))met.current.push(u.soulId);
  const people=met.current.filter(id=>shown?.conversation.speakers.includes(id));
  return {up,places,colours:soulColours.of(people)};
 },[on,threads,state]);// eslint-disable-line react-hooks/exhaustive-deps
 const threadOf=(u:Up)=>threads.find(t=>t.lines.some(l=>l.key===u.key))?.id??'';
 useEffect(()=>{showSpeech(look,new Map(up.map(u=>[u.soulId,{colour:colours.get(u.soulId)??'#fff',thread:threadOf(u)}])));setOnAir(up.length?{speakers:was.current!.conversation.speakers,speaking:up.map(u=>({soulId:u.soulId,from:u.from/TICK_MS,until:u.until/TICK_MS}))}:null);});
 useEffect(()=>()=>{showSpeech('bubbles');setOnAir(null);},[]);
 // clear of an open card: beside it on a wide screen, above it on a phone
 useLayoutEffect(()=>{
  const el=box.current,frame=root.current;if(!el||!frame||!up.length)return;
  const f=frame.getBoundingClientRect(),panel=frame.querySelector<HTMLElement>('.human-panel:not([hidden])')?.getBoundingClientRect(),dock=frame.querySelector<HTMLElement>('.dialogue-dock.contextual')?.getBoundingClientRect();
  const wide=!media('(max-width: 700px)'),set=(k:string,v:number)=>{const t=v>0?`${Math.ceil(v)}px`:'0px';if(el.style.getPropertyValue(k)!==t)el.style.setProperty(k,t);};
  set('--right',wide&&panel?.width?f.right-panel.left:0);set('--left',wide&&dock?.width?dock.right-f.left:0);set('--above',!wide&&panel?.height?f.bottom-panel.top:0);
 });
 // a third speaker moves the line that stays up one row: it glides there
 useLayoutEffect(()=>{
  const next=new Map<string,{row:number;top:number}>();
  for(const el of box.current?.querySelectorAll<HTMLElement>('[data-line]')??[]){
   const key=el.dataset.line!,row=Number(el.dataset.row),top=el.offsetTop,old=rows.current.get(key);next.set(key,{row,top});
   if(old&&old.row!==row&&!media('(prefers-reduced-motion: reduce)'))el.animate?.([{transform:`translateY(${old.top-top}px)`},{transform:'none'}],{duration:180,easing:'ease-out'});
  }
  rows.current=next;
 });
 // read out once each, whole, when it first comes up: the parts and the rows are for the eye only
 for(const u of up)if(!said.current.seen.has(u.key)){said.current.seen.add(u.key);if(said.current.seen.size>400)said.current.seen.delete(said.current.seen.values().next().value!);said.current.lines=[...said.current.lines,{key:u.key,text:`${u.name}${u.private?', privately':''}: ${u.whole}`}].slice(-6);}
 if(look!=='subtitles')return null;
 return <>
  <div className="subtitles" ref={box} aria-hidden="true" hidden={!up.length}>{up.map(u=>{const arrow=arrowOf(places.get(u.soulId));
   return <p key={u.key} data-line={u.key} data-row={u.row} data-older={u.row===0&&up.length>1?'':undefined} style={{'--soul':colours.get(u.soulId)} as CSSProperties}><span><b>{arrow==='left'&&<i>←</i>}{u.name}{arrow==='right'&&<i>→</i>}:</b> {u.private?'🔒 ':''}{u.text}</span></p>;})}</div>
  <div className="subtitles-read" role="log" aria-live="polite" aria-relevant="additions" aria-label="Conversation">{said.current.lines.map(l=><p key={l.key}>{l.text}</p>)}</div>
 </>;
}
