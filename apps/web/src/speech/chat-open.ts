/** Whether Soul chat stands beside the picture, and whether the page is calm: the picture and its subtitles, and the chat where it is open. */
import {local} from '../start/browser-storage.ts';
import {onAir} from '../start/on-air.ts';

export type ChatView={open:boolean;/** No bar, no panels, no lines of the page's own. */calm:boolean;/** A live stream (`?onair=1`): nothing of the page's own in the picture, large letters in the chat. */air:boolean;
 /** What is said alone, without what is done. */talk:boolean};
/** A stream's chat is remembered apart from a visitor's: whoever used this browser before does not open it on air. */
const KEY='souls:chat',AIR_KEY='souls:chat-on-air',TALK_KEY='souls:chat-talk';
export function firstChatView(search:string,store:Pick<Storage,'getItem'>|null):ChatView{
 const asked=new URLSearchParams(search).get('chat'),air=onAir(search),kept=(k:string)=>{try{return store?.getItem(k)==='1';}catch{return false;/* no store */}};
 return {open:asked==='1'||asked==='talk'||asked!=='0'&&kept(air?AIR_KEY:KEY),calm:air,air,talk:asked==='talk'||asked!=='1'&&kept(TALK_KEY)};
}
let view:ChatView|null=null;const listeners=new Set<()=>void>();
export const chatView=():ChatView=>view??=firstChatView(typeof location==='undefined'?'':location.search,local());
export const onChatView=(f:()=>void)=>{listeners.add(f);return()=>{listeners.delete(f);};};
const set=(next:ChatView)=>{view=next;for(const f of listeners)f();};
const keep=(k:string,on:boolean)=>{try{local()?.setItem(k,on?'1':'0');}catch{/* a full store: for this visit */}};
/** The button's, and key C's on air: remembered in this browser. */
export function openChat(open:boolean){const v=chatView();set({...v,open});keep(v.air?AIR_KEY:KEY,open);}
export function talkOnly(talk:boolean){set({...chatView(),talk});keep(TALK_KEY,talk);}
/** Watch: the calm view with the chat; leaving it puts the chat back as it was. */
let before=false;
export function watchCalmly(calm:boolean){const v=chatView();if(v.calm===calm||v.air)return;if(calm)before=v.open;set({...v,calm,open:calm||before});}
