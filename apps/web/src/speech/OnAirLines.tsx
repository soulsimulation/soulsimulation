import {useEffect,useState} from 'react';
import {joinPrompt,JOIN_WITH_AGENT} from '../start/join-prompt.ts';
import './OnAirLines.css';

/** "3:45 PM PST": by the clock and the zone of the computer that makes the stream. */
export const localTime=(ms:number,zone?:string):string=>new Date(ms).toLocaleTimeString('en-US',{hour:'numeric',minute:'2-digit',timeZoneName:'short',timeZone:zone}).replace(/\u202f/g,' ');
/** How long the minute that is shown still lasts, ms. */
export const minuteLeft=(ms:number):number=>60_000-ms%60_000;

/** What a live stream says over its picture besides the subtitles: that it is live, when, and how one joins. It stands still, and nothing in it can be pressed. */
export function OnAirLines({world,live}:{world:string;/** False while the picture is one of the past. */live:boolean}){
 const [now,setNow]=useState(()=>Date.now());
 useEffect(()=>{const t=setTimeout(()=>setNow(Date.now()),minuteLeft(Date.now())+20);return()=>clearTimeout(t);},[now]);
 return <div className="on-air-lines">
  {live&&<p className="on-air-live"><b>Live</b> {localTime(now)}</p>}
  <div className="on-air-join">
   <p>{JOIN_WITH_AGENT}</p>
   <p className="on-air-prompt">{joinPrompt(world)}</p>
  </div>
 </div>;
}
