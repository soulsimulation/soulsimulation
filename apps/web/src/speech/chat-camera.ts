/** Where somebody sent the camera from Soul chat: to a Soul, to a place, or to what was done, with those who did it. It stays there until they go back
 *  to automatic, however long that is. What is gone is said, and the camera stays where it was. */
import {loadScenes} from '../camera/scenes-load.ts';
import {cameraOnSoul,onBroadcastChosen,requestBroadcast,requestFollowSoul} from '../souls/follow-soul-request.ts';
import type {WorldViewerHandle} from '../world/WorldViewer.ts';
import type {ChatRow} from './soul-chat.ts';

type Point=readonly[number,number,number];
export type Held={kind:'soul'|'place'|'scene';id:string};
let held:Held|null=null,note:string|null=null,noteTimer:ReturnType<typeof setTimeout>|undefined,sent=0;
const listeners=new Set<()=>void>(),tell=()=>{for(const f of listeners)f();};
export const onChatCamera=(f:()=>void)=>{listeners.add(f);return()=>{listeners.delete(f);};};
export const heldCamera=():Held|null=>held;
export const cameraNote=():string|null=>note;
const hold=(h:Held|null)=>{held=h;tell();};
function say(text:string){note=text;tell();clearTimeout(noteTimer);noteTimer=setTimeout(()=>{note=null;tell();},4_000);}
if(typeof window!=='undefined')onBroadcastChosen(()=>{if(held)hold(null);});

export type Stage={handle:WorldViewerHandle|null;/** Where a Soul's body is, metres; null: not in the world. */poseOf:(soulId:string)=>Point|null;/** The page's id of a Soul's body. */entityOf:(soulId:string)=>string|null};

/** They are still with it: within this of where it was, m. */
const WITH_M=15;
/** How far off a place is looked at from, m. */
const PLACE_M=20;
/** Those of a line who are still where it was. `at`: that place; null: not known, then whoever is in the world. */
export const stillThere=(ids:readonly string[],at:Point|null,poseOf:(id:string)=>Point|null):string[]=>ids.filter(id=>{const p=poseOf(id);return !!p&&(!at||Math.hypot(p[0]-at[0],p[2]-at[2])<=WITH_M);});

export function toSoul(id:string,name:string,s:Stage):void{
 if(!s.poseOf(id)){say(`${name} is not here now`);return;}
 sent++;void loadScenes().then(m=>m?.channels.automatic());
 if(requestFollowSoul(id))hold({kind:'soul',id});
}
export function toPlace(p:Point|null|undefined,s:Stage):void{
 if(!p||!s.handle?.flyToPoint){say('That place is not known any more');return;}
 sent++;if(s.handle.flyToPoint([p[0],p[1]+1,p[2]],PLACE_M))hold({kind:'place',id:p.join()});
}
/** To a line: the scene of those who did or said it, as Broadcast shows it; where Broadcast has none, the first of them; when they have gone on, the place. */
export async function toLine(r:ChatRow,s:Stage):Promise<void>{
 const ids=[...new Set([...(r.who??[]).map(w=>w.id),...(r.with??[]).map(w=>w.id),...(r.to?[r.to.id]:[]),r.soulId])],at=r.thing?.p??r.p??null,here=stillThere(ids,at,s.poseOf);
 if(!here.length){if(at){say('They have gone on: this is where it was');toPlace(at,s);}else say('That is over');return;}
 const mine=++sent,bodies=here.map(s.entityOf).filter((b):b is string=>!!b),scenes=await loadScenes();if(mine!==sent)return;
 requestBroadcast();s.handle?.setCameraMode('broadcast');hold({kind:'scene',id:r.key});
 // (Broadcast works its scenes out a moment after it has the camera)
 for(let i=0;i<8;i++){if(scenes?.channels.goTo(bodies))return;await new Promise(f=>setTimeout(f,250));if(mine!==sent)return;}
 if(requestFollowSoul(here[0]!))hold({kind:'soul',id:here[0]!});
}
/** How long a Soul the camera is held on may be out of the world that goes on, ms, before the hold ends. */
export const GONE_MS=5_000;
/** Of the Soul held: whether the camera came to it, whether it still followed when the Soul was last in the world, and since then how long the world has gone on without it. */
let watched:{id:string;came:boolean;followed:boolean;missing:{tick:number;ms:number;at:number}|null}|null=null;
/** Looked at every second while the camera is held on a Soul. `there`: in the world, with a body the camera can follow. Whoever chose another Soul by any other way holds it no longer. Once the Soul has left the
 *  world the camera goes back to automatic, if it still followed them; where somebody moved it by hand, it is theirs and only the hold ends. Whoever is back
 *  in time is followed again. `tick`: of the picture; null while the page has no world (the line is lost, the picture is made anew): that time does not
 *  count, nor does one in which the picture stands. `camera`: the viewer's state. */
export function mindHeld(w:{there:(soulId:string)=>boolean;tick:number|null;now:number;camera:Parameters<typeof cameraOnSoul>[0];handle:WorldViewerHandle|null}):void{
 if(held?.kind!=='soul'){watched=null;return;}
 const id=held.id;if(watched?.id!==id)watched={id,came:false,followed:false,missing:null};
 const s=watched,chosen=w.camera?.flyingTo??w.camera?.selection?.soulId;
 // (right after the click the page may still have the Soul from before)
 if(s.came&&chosen&&chosen!==id){hold(null);return;}
 if(w.tick===null){if(s.missing)s.missing.at=w.now;return;}
 if(w.there(id)){if(s.missing&&s.followed)requestFollowSoul(id);else{s.followed=cameraOnSoul(w.camera,id)==='following';s.came||=s.followed;}s.missing=null;return;}
 const m=s.missing??={tick:w.tick,ms:0,at:w.now};
 if(w.tick!==m.tick)m.ms+=w.now-m.at;
 m.tick=w.tick;m.at=w.now;
 if(m.ms>=GONE_MS){if(s.followed)toAutomatic(w.handle);else hold(null);}
}
export function toAutomatic(handle:WorldViewerHandle|null):void{
 sent++;void loadScenes().then(m=>m?.channels.automatic());requestBroadcast();handle?.setCameraMode('broadcast');hold(null);
}
