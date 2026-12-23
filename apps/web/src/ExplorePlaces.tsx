import {useEffect,useLayoutEffect,useMemo,useRef,useState,type CSSProperties,type MutableRefObject} from 'react';
import type {WorldLocationPage} from './WorldLocations.ts';
import {entryPlaces,exploreEntries} from './place-order.ts';
// #9729: the places in an open Explore, a file of its own that the page fetches when Explore is first wanted
// (EdenTour.tsx). It imports nothing the page's first load has: what two chunks share moves into the shared chunk,
// and the first load gets no lighter.
/** #7967: a card's drawing until its place's picture comes, and for a place that has none: its initials (a set's count)
 *  on a colour of its own name, so every card in a row is one shape and none is a blank box. */
const hueOf=(label:string)=>{let h=0;for(const c of label)h=(h*31+c.codePointAt(0)!)>>>0;return h%360;};
const initialsOf=(label:string)=>label.split(/[\s,]+/).filter(w=>/^\p{L}/u.test(w)).slice(0,2).map(w=>[...w][0]!.toLocaleUpperCase()).join('')||'·';
function PlaceDrawing({label,mark}:{label:string;mark?:string}){
 return <span className="explore-drawing" style={{'--place-hue':String(hueOf(label))} as CSSProperties}>{mark??initialsOf(label)}</span>;
}
/** A place's picture once it has one (#7927); until then, and when it has none, its drawing (#7967). Asks when scrolled to. */
function PlacePicture({id,label,revision,preview}:{id:string;label:string;revision?:number|string;preview?:(id:string)=>Promise<string|null>}){
 const host=useRef<HTMLSpanElement>(null),[image,setImage]=useState<string|null|undefined>(undefined);
 useEffect(()=>{setImage(undefined);const el=host.current;if(!el||!preview){setImage(null);return;}let gone=false,started=false;
  const load=()=>{if(started)return;started=true;void preview(id).then(src=>{if(!gone)setImage(src);}).catch(()=>{if(!gone)setImage(null);});};
  const observer=new IntersectionObserver(entries=>{if(entries.some(e=>e.isIntersecting)){observer.disconnect();load();}},{root:el.closest('.explore-scroll'),rootMargin:'80px'});observer.observe(el);
  return()=>{gone=true;observer.disconnect();};
 },[id,revision,preview]);
 return <span ref={host} className="explore-picture" aria-hidden="true">{image?<img src={image} alt=""/>:<PlaceDrawing label={label}/>}</span>;
}
export type ExploreLocations=readonly{id:string;label:string;previewRevision?:number|string;aliases?:readonly string[];what?:string;doing?:readonly string[];souls?:number}[];
export type ExplorePlacesProps={locations:ExploreLocations|(()=>ExploreLocations);preview?:(id:string)=>Promise<string|null>;locationPage?:WorldLocationPage;onSearch?:(query:string)=>void;onMore?:()=>void};
/** `shown` is given the places listed now, in their order (Enter picks the first); `noSouls`: no Soul is listed above them. */
export function ExplorePlaces({query,onPick,shown,noSouls,openSets,setOpenSets,locations:listed,preview,locationPage,onSearch,onMore}:ExplorePlacesProps&{query:string;onPick:(id:string)=>void;shown:MutableRefObject<readonly{id:string}[]>;noSouls:boolean;openSets:ReadonlySet<string>;setOpenSets:(next:(s:ReadonlySet<string>)=>ReadonlySet<string>)=>void}){
 // the list is read from the world's whole copy: only while Explore is open (this is drawn only then), not on each render of the page (#8116)
 const locations=typeof listed==='function'?listed():listed;
 // accent- and case-blind: "cafe" finds "Café", "café" finds "Cafe"
 const locationsReady=!onSearch||!!locationPage&&!locationPage.loading&&locationPage.query===query.trim();
 const shownLocations=useMemo(()=>onSearch?(locationsReady?locations:[]):locations.filter(p=>[p.label,...(p.aliases??[]),p.what??'',...(p.doing??[])].some(w=>searchKey(w).includes(searchKey(query.trim())))),[query,locations,onSearch,locationsReady]);
 // #7967: landmarks and what is on first, numbered sets folded into one card each (place-order.ts)
 const entries=useMemo(()=>exploreEntries(shownLocations,query),[shownLocations,query]),orderedLocations=useMemo(()=>entryPlaces(entries),[entries]);
 const toggleSet=(id:string)=>setOpenSets(s=>{const next=new Set(s);if(!next.delete(id))next.add(id);return next;});
 useLayoutEffect(()=>{shown.current=orderedLocations;return()=>{shown.current=[];};},[orderedLocations]);
 const placeCard=(p:typeof locations[number])=><button type="button" key={p.id} onClick={()=>onPick(p.id)}><PlacePicture id={p.id} label={p.label} revision={p.previewRevision} preview={preview}/><span>{p.label}</span>{p.what&&<small className="explore-what" title={p.what}>{p.what}</small>}</button>;
 return <section aria-labelledby="explore-locations"><h3 id="explore-locations">Locations</h3>{locationPage&&<p className="dim" aria-live="polite">{locationsReady?locationCount(locations.length,locationPage.total):'Searching locations…'}</p>}<div className="explore-locations">{entries.flatMap(e=>{if('place' in e)return [placeCard(e.place)];const shut=!openSets.has(e.set);
     return [<button type="button" key={e.set} className="explore-set" aria-expanded={!shut} onClick={()=>toggleSet(e.set)}><span className="explore-picture" aria-hidden="true"><PlaceDrawing label={e.label} mark={String(e.members.length)}/></span><span>{e.label}, {e.members.length}</span><small className="explore-what">{shut?'Show each':'Hide them'}</small></button>,...(shut?[]:e.members.map(placeCard))];})}</div>{locationPage?.more&&<button type="button" onClick={onMore} disabled={!locationsReady}>Load more locations</button>}{locationPage?.error&&<p role="status" className="explore-note">{locationPage.error}</p>}{locationsReady&&!shownLocations.length&&noSouls&&<p className="dim">No matching locations or Souls.</p>}</section>;
}
/** Explore's location count: "12 of 340 locations" while more can load, "12 locations" when all are listed, nothing when none match (the empty note says so). */
export const locationCount=(shown:number,total:number)=>shown<total?`${shown} of ${total} locations`:shown===1?'1 location':shown?`${shown} locations`:'';
/** Lower-case, accents removed: what Explore's search compares. */
export const searchKey=(s:string)=>s.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLocaleLowerCase();
