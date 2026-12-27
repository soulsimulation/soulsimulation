import {useEffect,useLayoutEffect,useMemo,useRef,type CSSProperties,type RefObject} from 'react';
import type {WorldViewerState} from './WorldViewer.ts';
import type {DialogueThread} from './dialogue-threads.ts';
import {participants} from './dialogue-threads.ts';
import {coloursFor,soulColours} from './soul-colours.ts';
import {playSpeed} from './v2-engine/history.ts';
import {bubbleCould,headPlaces,POPUP_NEAR_M,showSpeech} from './dialogue-speaking.ts';
import {followedIn,TICK_MS,type Screen} from './subtitles-dock.ts';
import {arrowOf,cutLine,rowsOf,setOnAir,stageOf,TOO_FAST,type Place,type SpeechLook,type Spoken,type Up} from './subtitles.ts';
import './Subtitles.css';

const NOBODY:string[]=[];
const media=(q:string)=>{try{return matchMedia(q).matches;}catch{return false;}};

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

/** Subtitles at the bottom of the picture: one conversation, at most two speakers, each with its name in its own colour. */
export function Subtitles({root,screen:s,state,threads,held,look,build,readInCard}:{root:RefObject<HTMLDivElement|null>;screen:Screen;state:WorldViewerState|null;threads:readonly DialogueThread[];held:boolean;look:SpeechLook;/** The Build bar's reach (useBuildBar). */build:number;/** The panel's thread whose newest line is seen in the open card: its words aren't drawn here as well. Its speakers keep their marks. */readInCard:string|null}){
 const cuts=useRef<{wide:number;cut:ReturnType<typeof cutter>}|null>(null),box=useRef<HTMLDivElement>(null),rows=useRef(new Map<string,{row:number;top:number}>()),foot=useRef<number|null>(null),plates=useRef(new Map<string,HTMLElement>());
 const past=state?.presentation==='history',on=held&&look==='subtitles'&&!(past&&playSpeed()>=TOO_FAST),tick=state?.shownTick??0,now=tick*TICK_MS;
 const {up,places,colours,speakers}=useMemo(()=>{
  const stage=stageOf(s);if(!on){stage.hide();return {up:[] as Up[],places:new Map<string,Place>(),colours:new Map<string,string>(),speakers:NOBODY};}
  const clock=performance.now(),places=new Map<string,Place>(),clear=new Set((state?.speechAnchors??[]).filter(a=>a.visible).map(a=>a.soulId));
  for(const [id,h] of headPlaces){const out=h.ahead<=0||Math.abs(h.x)>1||Math.abs(h.y)>1,near=h.distance<=POPUP_NEAR_M;
   places.set(id,{p:h.p,out,near,seen:!out&&near&&(clear.has(id)||bubbleCould(id,clock)),off:Math.hypot(h.x,h.y)+h.distance/POPUP_NEAR_M/2,side:h.x<0?-1:1});}
  const wide=root.current?.clientWidth||innerWidth;if(cuts.current?.wide!==wide)cuts.current={wide,cut:cutter(wide)};
  const shown=stage.at({threads,places,now,clock,tickMs:TICK_MS,past,followed:followedIn(state),subject:state?.broadcastSoulId,cut:cuts.current.cut}),up=shown?.up??[];
  // the panel's colour, unless two who talk here have one much alike there; it stays while the conversation is shown
  if(shown&&shown.id!==s.talk){s.talk=shown.id;s.threads.clear();s.colours=new Map([...s.colours].filter(([id])=>up.some(u=>u.soulId===id)));}
  for(const u of up)s.threads.set(u.thread,now);
  for(const id of s.colours.keys())if(shown&&!shown.speakers.includes(id))s.colours.delete(id);
  const wish=(id:string)=>{const t=threads.find(t=>t.id===up.find(u=>u.soulId===id)?.thread);return (t?soulColours.of(participants(t),t.id).get(id):undefined)??soulColours.liked(id);};
  const colours=coloursFor(up.map(u=>u.soulId),s.colours,wish);s.colours=new Map([...s.colours,...colours]);
  return {up,places,colours,speakers:shown?.speakers??NOBODY};
 },[on,s,s.viewer,threads,state]);// eslint-disable-line react-hooks/exhaustive-deps
 useEffect(()=>{showSpeech(look,new Map(up.map(u=>[u.soulId,{colour:colours.get(u.soulId)??'#fff',thread:u.thread}])));setOnAir(up.length?{speakers,speaking:up.map(u=>({soulId:u.soulId,from:u.from/TICK_MS,until:u.until/TICK_MS}))}:null);});
 useEffect(()=>()=>{s.of?.hide();showSpeech('bubbles');setOnAir(null);for(const el of plates.current.values())el.classList.remove('under-its-words');plates.current.clear();},[s]);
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
export {speakersLately} from './subtitles.ts';
