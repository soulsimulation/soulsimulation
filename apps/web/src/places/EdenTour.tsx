import {memo,useCallback,useEffect,useLayoutEffect,useMemo,useRef,useState,useSyncExternalStore,type CSSProperties,type KeyboardEvent as ReactKeyboardEvent} from 'react';
import type {WorldLocationPage} from './WorldLocations.ts';
import type {PublicSoul} from '@souls/protocol';
import {SoulAvatar} from '../souls/MySouls.tsx';
import {curatedExploreLocations} from './WorldPlaces.ts';
import './Explore.css';
import {exploreSoulRoster,exploreSoulState,truncateNow,type ExplorePresence} from './explore-data.ts';
import {bodyWord,type Body} from '../souls/soul-state.ts';
import {firstExploreResult} from './explore-control.ts';
import {entryPlaces,exploreEntries} from './place-order.ts';
import {rulesLine,subscribeWeatherRule,worldRules} from '../v2-engine/weather-rule.ts';
/** Explore selects a camera view; it never moves or controls a Soul. */
export type EdenTourPlace=string;
/** #7967: a card's drawing until its place's picture comes, and for a place that has none: its initials (a set's count)
 *  on a colour of its own name, so every card in a row is one shape and none is a blank box. */
const hueOf=(label:string)=>{let h=0;for(const c of label)h=(h*31+c.codePointAt(0)!)>>>0;return h%360;};
const initialsOf=(label:string)=>label.split(/[\s,]+/).filter(w=>/^\p{L}/u.test(w)).slice(0,2).map(w=>[...w][0]!.toLocaleUpperCase()).join('')||'·';
function PlaceDrawing({label,mark}:{label:string;mark?:string}){
 return <span className="explore-drawing" style={{'--place-hue':String(hueOf(label))} as CSSProperties}>{mark??initialsOf(label)}</span>;
}
/** A place's picture, asked for while its card shows: `wanted` says no once it is scrolled past or the window is closed. */
export type PlacePreview=(id:string,wanted?:()=>boolean)=>Promise<string|null>;
/** A place's picture once it has one (#7927); until then, and when it has none, its drawing (#7967). Asks while it is on the
 *  screen: a picture given up because its card was scrolled past is asked for again when the card comes back. */
function PlacePicture({id,label,revision,preview}:{id:string;label:string;revision?:number|string;preview?:PlacePreview}){
 const host=useRef<HTMLSpanElement>(null),[image,setImage]=useState<string|null|undefined>(undefined);
 useEffect(()=>{setImage(undefined);const el=host.current;if(!el||!preview){setImage(null);return;}let gone=false,seen=false,asked=false,left=false;
  const ask=()=>{if(asked||gone||!seen)return;asked=true;left=false;void preview(id,()=>seen&&!gone).catch(()=>null).then(src=>{if(gone)return;if(!src&&left){asked=false;ask();return;}observer.disconnect();setImage(src);});};
  const observer=new IntersectionObserver(entries=>{seen=entries[entries.length-1]!.isIntersecting;if(seen)ask();else left=true;},{root:el.closest('.explore-scroll'),rootMargin:'80px'});observer.observe(el);
  return()=>{gone=true;observer.disconnect();};
 },[id,revision,preview]);
 return <span ref={host} className="explore-picture" aria-hidden="true">{image?<img src={image} alt=""/>:<PlaceDrawing label={label}/>}</span>;
}
type ExplorePlace=ExploreLocations[number];
/** One place's card. Drawn again only when its place says something else: the page's HUD renders five times a second. */
const PlaceCard=memo(function PlaceCard({place:p,pick,preview}:{place:ExplorePlace;pick:(id:string)=>void;preview?:PlacePreview}){
 return <button type="button" onClick={()=>pick(p.id)}><PlacePicture id={p.id} label={p.label} revision={p.previewRevision} preview={preview}/><span>{p.label}</span>{p.what&&<small className="explore-what" title={p.what}>{p.what}</small>}</button>;
});
type ExploreLocations=readonly{id:string;label:string;previewRevision?:number|string;aliases?:readonly string[];what?:string;doing?:readonly string[];souls?:number}[];
const NO_LOCATIONS:ExploreLocations=[];
/** How many cards (or sets) the open window adds in one frame. */
const CARDS_A_FRAME=60;
export function EdenTour({onView,souls=new Map(),present=new Set(),onSoul,preview,onOpen,onClose,locationPage,onSearch,onMore,presence=new Map(),room,worldName='Eden',locations:listed=curatedExploreLocations,bodies}:{bodies?:ReadonlyMap<string,Body>;worldName?:string;locations?:ExploreLocations|(()=>ExploreLocations);onView:(place:EdenTourPlace)=>boolean;souls?:ReadonlyMap<string,PublicSoul>;present?:ReadonlySet<string>;onSoul?:(id:string)=>boolean;preview?:PlacePreview;onOpen?:()=>void;onClose?:()=>void;locationPage?:WorldLocationPage;onSearch?:(query:string)=>void;onMore?:()=>void;presence?:ReadonlyMap<string,ExplorePresence>;room?:{name:string;soulIds:readonly string[]}|null}){
 const [open,setOpen]=useState(false),[query,setQuery]=useState(''),[unavailable,setUnavailable]=useState(''),[openSets,setOpenSets]=useState<ReadonlySet<string>>(new Set());
 const dialog=useRef<HTMLDialogElement>(null),search=useRef<HTMLInputElement>(null),trigger=useRef<HTMLButtonElement>(null),openReader=useRef(onOpen);openReader.current=onOpen;
 const searchReader=useRef(onSearch),closeReader=useRef(onClose),lastSent=useRef('');searchReader.current=onSearch;closeReader.current=onClose;
 useEffect(()=>{if(!open||!searchReader.current||query===lastSent.current)return;const timer=setTimeout(()=>{lastSent.current=query;searchReader.current?.(query);},180);return()=>clearTimeout(timer);},[query,open]);
 const close=()=>{setOpen(false);setUnavailable('');};
 const rules=rulesLine(useSyncExternalStore(subscribeWeatherRule,worldRules,worldRules));
 useEffect(()=>{const key=(e:KeyboardEvent)=>{if(!(e.metaKey||e.ctrlKey)||e.key.toLowerCase()!=='k'||e.altKey||e.shiftKey)return;if(document.querySelector('dialog[open], [role="dialog"][aria-modal="true"]')&&!dialog.current?.open)return;e.preventDefault();setOpen(o=>!o);};addEventListener('keydown',key);return()=>removeEventListener('keydown',key);},[]);
 useLayoutEffect(()=>{if(!open)return;const node=dialog.current,button=trigger.current;openReader.current?.();setQuery('');lastSent.current='';searchReader.current?.('');node?.showModal();search.current?.focus();const backdrop=(e:PointerEvent)=>{if(e.target!==node||!node)return;const b=node.getBoundingClientRect();if(e.clientX<b.left||e.clientX>b.right||e.clientY<b.top||e.clientY>b.bottom){setOpen(false);setUnavailable('');}};node?.addEventListener('pointerdown',backdrop);return()=>{node?.removeEventListener('pointerdown',backdrop);node?.close();closeReader.current?.();button?.focus();};},[open]);
 // the list is read from the world's whole copy: only while Explore is open, not on each render of the page (#8116)
 const locations=typeof listed!=='function'?listed:open?listed():NO_LOCATIONS;
 // accent- and case-blind: "cafe" finds "Café", "café" finds "Cafe"
 const locationsReady=!onSearch||!!locationPage&&!locationPage.loading&&locationPage.query===query.trim();
 const shownLocations=useMemo(()=>onSearch?(locationsReady?locations:[]):locations.filter(p=>[p.label,...(p.aliases??[]),p.what??'',...(p.doing??[])].some(w=>searchKey(w).includes(searchKey(query.trim())))),[query,locations,!!onSearch,locationsReady]);
 // #7967: landmarks and what is on first, numbered sets folded into one card each (place-order.ts)
 const entries=useMemo(()=>exploreEntries(shownLocations,query),[shownLocations,query]),orderedLocations=useMemo(()=>entryPlaces(entries),[entries]);
 // a large world's 600 cards come over several frames, the first screens at once: together they kept a slow page over 0.1 s
 const [drawnCards,setDrawnCards]=useState(CARDS_A_FRAME),more=open&&drawnCards<entries.length;
 useEffect(()=>{if(!open){setDrawnCards(CARDS_A_FRAME);return;}if(!more)return;const t=requestAnimationFrame(()=>setDrawnCards(n=>n+CARDS_A_FRAME));return()=>cancelAnimationFrame(t);},[open,more,drawnCards]);
 const toggleSet=(id:string)=>setOpenSets(s=>{const next=new Set(s);if(!next.delete(id))next.add(id);return next;});
 const picker=useRef<(id:string)=>void>(()=>{}),pick=useCallback((id:string)=>picker.current(id),[]);
 const placeCard=(p:ExplorePlace)=><PlaceCard key={p.id} place={p} pick={pick} preview={preview}/>;
 const roster=exploreSoulRoster(souls,presence,query,room,bodies),shownSouls=roster.souls;
 const pickSoul=(s:PublicSoul)=>{if(present.has(s.id)&&onSoul?.(s.id))close();else setUnavailable(`${s.name} is away from this world.`);};
 const pickPlace=(id:string)=>{if(onView(id))close();else setUnavailable('This view is unavailable right now.');};picker.current=pickPlace;
 // V1: Enter in the search box picks the first shown result, as a click on it would.
 const enter=(e:ReactKeyboardEvent<HTMLInputElement>)=>{if(e.key!=='Enter'||e.nativeEvent.isComposing)return;const first=firstExploreResult(query,shownSouls,orderedLocations);if(!first)return;e.preventDefault();if(first.kind==='soul')pickSoul(first.soul);else pickPlace(first.id);};
 return <span className="eden-tour explore-control"><button ref={trigger} type="button" className="explore-open" aria-label={`Explore ${worldName}`} data-tooltip={`Explore ${worldName} (⌘K / Ctrl+K)`} aria-haspopup="dialog" aria-expanded={open} title={`Explore ${worldName} (⌘K / Ctrl+K)`} onClick={()=>setOpen(true)}><svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="8.5" cy="8.5" r="5.5" fill="none" stroke="currentColor" strokeWidth="1.6"/><path d="m12.5 12.5 4 4" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round"/></svg></button>
  {open&&<dialog ref={dialog} aria-modal="true" className="frosted-modal explore-modal" aria-labelledby="explore-title" onCancel={e=>{e.preventDefault();close();}}>
   <header className="explore-heading"><h2 id="explore-title">Explore {worldName}</h2><button type="button" aria-label="Close Explore" onClick={close}>×</button></header>
   <input ref={search} className="explore-search" type="search" aria-label="Search locations and Souls" placeholder="Find a location or Soul…" value={query} onChange={e=>setQuery(e.target.value)} onKeyDown={enter}/>
   <div className="explore-scroll">
    {rules&&!query.trim()&&<p className="explore-rules" data-world-rules="">{rules}</p>}
    {!!shownSouls.length&&<section aria-labelledby="explore-souls"><h3 id="explore-souls">Souls in {worldName}</h3>{room&&<p className="dim">{room.name}: {roster.inRoom.size} {roster.inRoom.size===1?'Soul':'Souls'} here</p>}<div className="explore-souls">{shownSouls.map(s=>{const st=exploreSoulState(s,bodies),word=bodyWord(st.body),fade=presence.get(s.id)==='active'?'Active':presence.get(s.id)==='fading'?'Fading':presence.get(s.id)==='departed'?'Away':'',label=word??fade,
     line=[label,st.now?`“${truncateNow(st.now.text)}”`:'',roster.inRoom.has(s.id)?(label?'in this room':'In this room'):''].filter(Boolean).join(' · ');
     return <button type="button" key={s.id} className={'explore-soul '+(st.body?`body-${st.body.state}`:(presence.get(s.id)??'unknown'))} title={st.now?.text} onClick={()=>pickSoul(s)}><SoulAvatar soul={s}/><span><b title={s.name}>{s.name}</b><small><i/><span className="explore-line">{line}</span></small></span></button>;})}</div></section>}
    <section aria-labelledby="explore-locations"><h3 id="explore-locations">Locations</h3>{locationPage&&<p className="dim" aria-live="polite">{locationsReady?locationCount(locations.length,locationPage.total):'Searching locations…'}</p>}<div className="explore-locations">{entries.slice(0,drawnCards).flatMap(e=>{if('place' in e)return [placeCard(e.place)];const shut=!openSets.has(e.set);
     return [<button type="button" key={e.set} className="explore-set" aria-expanded={!shut} onClick={()=>toggleSet(e.set)}><span className="explore-picture" aria-hidden="true"><PlaceDrawing label={e.label} mark={String(e.members.length)}/></span><span>{e.label}, {e.members.length}</span><small className="explore-what">{shut?'Show each':'Hide them'}</small></button>,...(shut?[]:e.members.map(placeCard))];})}</div>{locationPage?.more&&<button type="button" onClick={onMore} disabled={!locationsReady}>Load more locations</button>}{locationPage?.error&&<p role="status" className="explore-note">{locationPage.error}</p>}{locationsReady&&!shownLocations.length&&!shownSouls.length&&<p className="dim">No matching locations or Souls.</p>}</section>
   </div>{unavailable&&<p role="status" className="explore-note">{unavailable}</p>}
  </dialog>}
 </span>;
}
/** Lower-case, accents removed: what Explore's search compares. */
/** Explore's location count: "12 of 340 locations" while more can load, "12 locations" when all are listed, nothing when none match (the empty note says so). */
export const locationCount=(shown:number,total:number)=>shown<total?`${shown} of ${total} locations`:shown===1?'1 location':shown?`${shown} locations`:'';
export const searchKey=(s:string)=>s.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLocaleLowerCase();
