// The card of a thing or a sign a visitor clicked: what it is, what one can do with it, and its words in full. It stands
// where a Soul's card stands and looks like it (SoulCard.css); the words come from thing-facts.ts. React draws every one as
// plain text: nothing a person wrote is ever markup or a link here.
import { useEffect, useRef, useState } from 'react';
import type { KindCard } from '../v2-engine/kind-card.ts';
import { cutWords, kindCards, thingFacts, type ThingFacts } from '../v2-engine/thing-facts.ts';
import './ThingCard.css';

export function ThingCard({id,past=false,read=thingFacts}:{id:string;/** The picture is a look back: the words are those of now. */past?:boolean;read?:typeof thingFacts}){
 const [cards,setCards]=useState<Record<string,KindCard>>({}),[,look]=useState(0),last=useRef<ThingFacts|null>(null);
 useEffect(()=>{let live=true;void kindCards().then(c=>{if(live)setCards(c);});return()=>{live=false;};},[]);
 // a sign is written on and wiped while its card is open
 useEffect(()=>{const t=setInterval(()=>look(n=>n+1),1000);return()=>clearInterval(t);},[]);
 const now=read(id,cards);if(now)last.current=now;const f=now??last.current;
 if(!f)return null;
 return <article className="soul-card thing-card world-object-info" aria-labelledby="thing-card-name" data-thing={id}>
  <div className="soul-card-head"><h1 id="thing-card-name">{f.name}</h1></div>
  {f.card&&<Words text={f.card} className="soul-character"/>}
  {f.what&&<Words text={f.what} className="thing-what"/>}
  {f.words&&<div className="soul-box thing-words"><p className="soul-box-title">{past?'It says now':'It says'}</p><Words text={f.words}/></div>}
  {!now&&<p className="soul-dim" role="status">It is no longer here.</p>}
 </article>;
}
function Words({text,className}:{text:string;className?:string}){
 const [all,setAll]=useState(false),short=cutWords(text);
 return <><p className={className?`thing-text ${className}`:'thing-text'}>{all?text:short??text}</p>
  {short!==null&&<button type="button" className="soul-pill small" aria-expanded={all} onClick={()=>setAll(v=>!v)}>{all?'Less':'More'}</button>}</>;
}
