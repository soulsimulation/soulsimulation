/** #10938, #11039: what the dialogue dock keeps of the subtitles from the first moment on: whether they are the way speech is shown, whether
 *  they have room, and their memory. The subtitles themselves (Subtitles.tsx) come in a quiet moment; until then the words stand over the heads. */
import {useEffect,useRef,useState,useSyncExternalStore,type RefObject} from 'react';
import type {WorldViewerState} from './WorldViewer.ts';
import type {DialogueThread} from './dialogue-threads.ts';
import type {SubtitleStage} from './subtitles.ts';
import {session,watchSession} from './auth-session.ts';
import {conversationChoice,liftOver,noRoomOver,onConversationChoice,RECENT_MS,speechLook,type SpeechLook} from './conversation-look.ts';
import {showSpeech} from './dialogue-speaking.ts';
import {quietly} from './quietly.ts';
import {loadSubtitles,subtitlesPiece,SUBTITLES_AGAIN_MS,type SubtitlesPiece} from './subtitles-load.ts';
import {TICK_US} from './v2-engine/tick.ts';

/** Milliseconds of world time in a tick. */
export const TICK_MS=TICK_US/1000;
const NOBODY:string[]=[];
/** Who looks at this page. */
const viewerNow=()=>{const v=session();return JSON.stringify([!!v?.authed,v?.scope??null]);};

/** The subtitles' part, once it is here. `due`: a live picture is on screen, and words belong under it. One that did not come is asked for again. */
export function useSubtitles(due:boolean):SubtitlesPiece|null{
 const [piece,setPiece]=useState(subtitlesPiece),wanted=due&&!piece;
 useEffect(()=>{
  if(!wanted)return;let here=true,again:ReturnType<typeof setTimeout>|undefined,off=()=>{};
  const ask=()=>{off=quietly(()=>{void loadSubtitles().then(m=>{if(!here)return;if(m)setPiece(m);else again=setTimeout(ask,SUBTITLES_AGAIN_MS);});});};
  ask();return()=>{here=false;off();clearTimeout(again);};
 },[wanted]);
 return piece;
}
/** Until the part is here nobody else tells the bubbles how speech is shown: over the heads, unless the visitor wants none. */
export function useBubblesFirst(piece:SubtitlesPiece|null,look:SpeechLook){
 useEffect(()=>{if(!piece)showSpeech(look==='off'?'off':'bubbles');},[piece,look]);
}

/** Whom the camera follows, or flies to. */
export const followedIn=(state:WorldViewerState|null)=>state?.flyingTo??(state?.cameraMode==='follow'?state.selection.soulId:null);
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
 *  subtitles have no room and the tray covers half the picture). */
export function useWordsAboveBar(root:RefObject<HTMLDivElement|null>,build:number){
 const lifted=useRef(new Set<HTMLElement>());
 useEffect(()=>{
  const frame=root.current,bar=build>0?frame?.querySelector('[data-build-bar]')?.getBoundingClientRect():undefined;if(!frame||!bar&&!lifted.current.size)return;
  const words=bar?[...frame.querySelectorAll<HTMLElement>('.world-speech-bubble:has(>.dialogue-popup:not([hidden]))')].map(el=>{const r=el.getBoundingClientRect(),up=Number.parseFloat(getComputedStyle(el).translate.split(' ')[1]??'0')||0;return {el,at:{left:r.left,right:r.right,top:r.top-up,bottom:r.bottom-up}};}):[],by=liftOver(bar,words.map(w=>w.at));
  const up=new Set(words.filter((_,i)=>by[i]).map(w=>w.el));
  words.forEach(({el},i)=>{if(by[i])el.style.translate=`0 ${-by[i]!}px`;});
  for(const el of lifted.current)if(!up.has(el))el.style.translate='';
  lifted.current=up;
 });
}
/** How speech is shown now, and whose places in the picture the subtitles need. `noRoom`: subtitles have no place, bubbles do. `piece`: null until it has loaded. */
export function useSpeechLook(state:WorldViewerState|null,threads:readonly DialogueThread[],held:boolean,noRoom:boolean,piece:SubtitlesPiece|null):{look:SpeechLook;wanted:readonly string[]}{
 const choice=useSyncExternalStore(onConversationChoice,conversationChoice,()=>'automatic' as const),wish=speechLook(choice,state),look=noRoom&&wish==='subtitles'?'bubbles':wish;
 const talk=look==='subtitles'&&held&&piece?piece.speakersLately(threads,state!.shownTick!*TICK_MS,TICK_MS,state!.presentation==='history').slice(0,24):NOBODY,lead=followedIn(state)??state?.broadcastSoulId;
 // the Soul the camera is on may only listen: what is said near it is said to it
 return {look,wanted:talk.length&&lead&&!talk.includes(lead)?[...talk,lead]:talk};
}

export const noRoomIn=(frame:HTMLElement|null,build:number,state:WorldViewerState|null)=>!!frame&&noRoomOver(build,frame.clientWidth,frame.clientHeight,!!followedIn(state));

/** The subtitles' memory, which the dialogue dock keeps while they are not drawn, so that a change of person or world in the meantime
 *  counts. `threads`: all the page holds. */
export type Screen={scope:string;viewer:string;/** Made once their part has loaded (stageOf). */of:SubtitleStage|null;/** All the page held when somebody else came to look, before that. */gone:readonly DialogueThread[]|null;talk:string;colours:Map<string,string>;/** The panel's threads of the conversation shown, and when a line of each last stood there (world ms). */threads:Map<string,number>};
/** `thread` is what the subtitles show, or showed last and not long ago: a marker over its speakers would say nothing new. */
export const underSubtitles=(screen:Screen,thread:string,tick:number)=>tick*TICK_MS-(screen.threads.get(thread)??-Infinity)<RECENT_MS;
export function useScreen(scope:string,threads:()=>Iterable<DialogueThread>):Screen{
 const screen=useRef<Screen|null>(null),viewer=useSyncExternalStore(watchSession,viewerNow,viewerNow),was=screen.current;
 if(was?.scope!==scope)screen.current={scope,viewer,of:null,gone:null,talk:'',colours:new Map(),threads:new Map()};
 const now=screen.current!;if(was&&(was!==now||was.viewer!==viewer)){const all=[...threads()];if(now.of)now.of.forget(all);else now.gone=all;}
 now.viewer=viewer;return now;
}

