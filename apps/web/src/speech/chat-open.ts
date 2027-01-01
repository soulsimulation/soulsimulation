/** Whether Soul chat stands beside the picture, and whether the page is calm: the picture and the chat, nothing else. */
import {local} from '../start/browser-storage.ts';
import {onAir} from '../start/on-air.ts';

export type ChatView={open:boolean;/** No bar, no panels, no lines of the page's own. */calm:boolean;/** A live stream (`?onair=1&chat=1`): large letters, nothing to press. */air:boolean};
const KEY='souls:chat';
export function firstChatView(search:string,store:Pick<Storage,'getItem'>|null):ChatView{
 const asked=new URLSearchParams(search).get('chat'),air=onAir(search)&&asked==='1';
 if(onAir(search))return {open:air,calm:air,air};
 let kept:string|null=null;try{kept=store?.getItem(KEY)??null;}catch{/* no store: closed */}
 return {open:asked==='1'||asked!=='0'&&kept==='1',calm:false,air:false};
}
let view:ChatView|null=null;const listeners=new Set<()=>void>();
export const chatView=():ChatView=>view??=firstChatView(typeof location==='undefined'?'':location.search,local());
export const onChatView=(f:()=>void)=>{listeners.add(f);return()=>{listeners.delete(f);};};
const set=(next:ChatView)=>{view=next;for(const f of listeners)f();};
/** The button's: remembered in this browser. */
export function openChat(open:boolean){set({...chatView(),open});try{local()?.setItem(KEY,open?'1':'0');}catch{/* a full store: for this visit */}}
/** Watch: the calm view with the chat; leaving it puts the chat back as it was. */
let before=false;
export function watchCalmly(calm:boolean){const v=chatView();if(v.calm===calm||v.air)return;if(calm)before=v.open;set({...v,calm,open:calm||before});}
