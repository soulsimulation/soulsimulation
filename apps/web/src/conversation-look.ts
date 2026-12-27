/** #10938: how the page shows speech, the visitor's choice and where there is room: what the page asks at every moment. What the subtitles
 *  say, and how they are drawn, is a part of its own (subtitles.ts, Subtitles.tsx), which comes later (#11039). */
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

/** While God Mode's Build bar is open the lines stand above it. `up`: how far the bar reaches from the picture's bottom edge, px; `wide`
 *  and `high`: the picture. True where two full lines would then begin in the middle of a phone's picture, or in the upper third of a
 *  wide one (a phone on its side): there the words go over the heads until the bar is closed or lower. So they do on a phone that `follows` a Soul: its feet and its name
 *  plate stand just above the lowest bar, right where the lines would (#11107). */
export const noRoomOver=(up:number,wide:number,high:number,follows=false)=>up>0&&(follows&&wide<=700||high-up-(wide<=1000?130:90)<high*(wide<=700?.5:1/3));
/** Who spoke within this time is in the conversation still (as Broadcast's CONVERSATION_RECENT). */
export const RECENT_MS=40_000;
