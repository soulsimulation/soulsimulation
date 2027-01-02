import {memo,useEffect,useLayoutEffect,useMemo,useRef,useState,useSyncExternalStore,type CSSProperties,type ReactNode} from 'react';
import {requestBroadcast} from '../souls/follow-soul-request.ts';
import {loadAlone} from '../start/quietly.ts';
import {buildNodes} from '../v2-engine/creator-build.ts';
import type {NodeRec} from '../v2-engine/source/source.ts';
import type {WorldViewerHandle} from '../world/WorldViewer.ts';
import {cameraNote,heldCamera,onChatCamera,toAutomatic,toLine,toPlace,toSoul,type Stage} from './chat-camera.ts';
import {chatView,onChatView,openChat,talkOnly,watchCalmly,type ChatView} from './chat-open.ts';
import {chatGroups,shortLine,type ChatGroup,type ChatRow,type SoulChatLog} from './soul-chat.ts';
import {soulAvatars,wantPortrait} from '../souls/SoulAvatars.ts';
import {subtitlesOnAir} from './subtitles.ts';
import {didWords,nameParts,restWords} from './world-log.ts';
import './SoulChat.css';

/** A line said longer ago than this is no longer looked up: its speaker has gone on. */
const HERE_MS=20_000;
/** So many of those who spoke last have their face beside their words; whoever was longer silent keeps the one drawn. */
const FACES=24;
/** With nobody at the camera this long, Broadcast goes on by itself (calm view). */
export const CAMERA_IDLE_MS=20_000;
/** The pointer that rests goes away (calm view). */
const POINTER_MS=2_500;
type Point=readonly[number,number,number];
type Places=(p:Point)=>string|null;
export type Here={id:string;name:string;doing:string;awake:boolean};

export const useChatView=():ChatView=>useSyncExternalStore(onChatView,chatView,chatView);
const clock=(at:number)=>new Date(at).toLocaleTimeString([],{hour:'numeric',minute:'2-digit'});

/** The bar's two: Soul chat, and Watch (the picture and the chat, nothing else). */
export function ChatButtons(){
 const v=useChatView();
 return <span className="chat-buttons">
  <button type="button" className="navbar-menu-trigger chat-open" aria-label="Soul chat" title={v.open?'Close Soul chat':'Soul chat: what everyone says aloud'} aria-pressed={v.open} onClick={()=>openChat(!v.open)}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 4.5h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-7.5L7 21v-3.5H5a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2Z" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round"/><path d="M7.5 9.2h9M7.5 12.7h5.5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round"/></svg></button>
  <button type="button" className="navbar-menu-trigger chat-watch" aria-label="Watch" title="Watch: only the world and its chat" onClick={()=>watchCalmly(true)}><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="5" width="18" height="14" rx="2.5" fill="none" stroke="currentColor" strokeWidth="1.6"/><path d="M10 9v6l5-3z" fill="currentColor"/></svg></button>
 </span>;
}

/** Everything said aloud in the world, beside the picture; on a phone over its lower part. */
export function SoulChat({log,version,tick,colours,worldName,handle,poseOf,entityOf,here}:{log:SoulChatLog;version:number;/** The tick of the picture; null: none yet. */tick:number|null;colours:ReadonlyMap<string,string>;worldName:string;handle:WorldViewerHandle|null;entityOf:(soulId:string)=>string|null;poseOf:(soulId:string)=>Point|null;/** Who is in the world now, and what each does in the page's own words. */here:readonly Here[]}){
 const {calm,air,talk}=useChatView(),held=useSyncExternalStore(onChatCamera,heldCamera,heldCamera),note=useSyncExternalStore(onChatCamera,cameraNote,cameraNote);
 const [open,setOpen]=useState<ReadonlySet<string>>(new Set()),[full,setFull]=useState<ReadonlySet<string>>(new Set());
 const [places,setPlaces]=useState<{of:Places}|null>(null);
 useEffect(()=>{let on=true;void loadAlone(()=>import('../camera/scene-names.ts')).then(m=>{const reader=new m.SceneReader(id=>id);if(on)setPlaces({of:p=>{const nodes=buildNodes() as ReadonlyMap<string,NodeRec>|null,at=nodes?reader.placeAt(nodes,p,performance.now()):null;return at?at.near?`near ${at.place.replace(/^The /,'the ')}`:at.place:null;}});}).catch(()=>{/* without places */});return()=>{on=false;};},[]);
 // beside the picture, which takes the rest (SoulChat.css)
 useLayoutEffect(()=>{const c=document.documentElement.classList;c.add('soul-chat-open');return()=>c.remove('soul-chat-open');},[]);
 const upTo=tick===null?log.rows.length:log.rows.reduce((n,r)=>r.tick<=tick?n+1:n,0);
 const groups=useMemo(()=>{
  const now=Date.now();
  for(const r of log.rows){if(r.p!==undefined)continue;if(now-r.at>HERE_MS||r.replay){r.p=null;r.place=null;continue;}if(places){r.p=poseOf(r.soulId);r.place=r.p?places.of(r.p):null;}}
  return chatGroups(log.rows.filter(r=>(tick===null||r.tick<=tick)&&(!talk||r.kind!=='did')),open);
 },[log,version,upTo,open,places,talk]);// eslint-disable-line react-hooks/exhaustive-deps -- `upTo` says when the picture's tick changes what is shown
 // the faces of those who spoke last: the world draws one for each Soul and look while it is wanted, never one for each line (souls/SoulAvatars.ts)
 const speakers=[...new Set(groups.filter(g=>g.kind==='said').map(g=>g.soulId).reverse())].slice(0,FACES).sort().join('\n'),[,drawn]=useState(0);
 useEffect(()=>{const change=()=>drawn(n=>n+1);soulAvatars.events.addEventListener('change',change);return()=>soulAvatars.events.removeEventListener('change',change);},[]);
 useEffect(()=>{if(!speakers)return;const drop=speakers.split('\n').map(wantPortrait);return()=>{for(const f of drop)f();};},[speakers]);
 // the words the subtitles show now: their row is lit, so that the two are read as one
 const said=new Set((subtitlesOnAir()?.speaking??[]).map(s=>s.soulId)),lit=new Set<string>();
 if(said.size)for(let i=groups.length-1,left=new Set(said);i>=0&&left.size&&i>groups.length-40;i--){const g=groups[i]!;if(g.kind==='said'&&left.delete(g.soulId))lit.add(g.lines.at(-1)!.key);}

 const list=useRef<HTMLDivElement>(null),stick=useRef(true),seen=useRef(new Set<string>()),[unread,setUnread]=useState(0);
 const last=groups.at(-1)?.lines.at(-1)?.key;
 useLayoutEffect(()=>{
  const el=list.current;if(!el)return;const fresh=log.rows.filter(r=>!seen.current.has(r.key)&&(tick===null||r.tick<=tick));
  seen.current=new Set(log.rows.filter(r=>seen.current.has(r.key)||fresh.includes(r)).map(r=>r.key));
  if(stick.current){el.scrollTop=el.scrollHeight;setUnread(0);}else if(fresh.length)setUnread(u=>u+fresh.filter(r=>r.kind==='said').length);
 },[groups]);// eslint-disable-line react-hooks/exhaustive-deps
 useEffect(()=>{const el=list.current;if(!el)return;const size=new ResizeObserver(()=>{if(stick.current)el.scrollTop=el.scrollHeight;});size.observe(el);return()=>size.disconnect();},[]);
 // (a stream's chat that was scrolled back goes on by itself)
 const back=useRef<ReturnType<typeof setTimeout>>(undefined);useEffect(()=>()=>clearTimeout(back.current),[]);
 const onScroll=()=>{const el=list.current!;stick.current=el.scrollTop+el.clientHeight>=el.scrollHeight-24;if(stick.current)setUnread(0);clearTimeout(back.current);if(air&&!stick.current)back.current=setTimeout(jump,CAMERA_IDLE_MS);};
 const jump=()=>{const el=list.current;if(!el)return;stick.current=true;el.scrollTop=el.scrollHeight;setUnread(0);};
 const add=(set:ReadonlySet<string>,k:string)=>new Set([...set,k].slice(-50));
 const stage=useRef<Stage>({handle,poseOf,entityOf});stage.current={handle,poseOf,entityOf};
 const press=useMemo(()=>({follow:(id:string,name:string)=>toSoul(id,name,stage.current),look:(r:ChatRow)=>{void toLine(r,stage.current);},place:(p:Point|null|undefined)=>toPlace(p,stage.current),unfold:(k:string)=>setOpen(s=>add(s,k)),whole:(k:string)=>setFull(s=>add(s,k))}),[]);// eslint-disable-line react-hooks/exhaustive-deps -- `stage` has the latest
 // (a place is said where it changes from the line above)
 const before:(string|null)[]=[];for(let i=0,p:string|null=null;i<groups.length;i++){before.push(p);p=groups[i]!.place??p;}
 const now=Date.now();
 return <>
  {/* (a press of the mouse leaves no focus behind: a key after it would draw a frame round the words) */}
  <aside className={`soul-chat${air?' air':''}`} aria-label="Soul chat" onMouseDown={e=>{if((e.target as HTMLElement).closest('.chat-way,button'))e.preventDefault();}}>
   <header className="chat-head"><b>Soul chat</b><span>{worldName}</span>{!air&&<button type="button" className="chat-talk" aria-pressed={talk} title={talk?'Show what Souls do, too':'Only what is said'} onClick={()=>talkOnly(!talk)}>Talk only</button>}{!air&&<button type="button" className="chat-close" aria-label="Close Soul chat" title="Close" onClick={()=>{if(calm)watchCalmly(false);openChat(false);}}>×</button>}</header>
   <div className="chat-list" ref={list} onScroll={onScroll} tabIndex={air?undefined:0} role="log" aria-live="off" aria-label="Lines, newest last">
    <Roster here={here} colours={colours} press={press}/>
    <div className="chat-rows">{groups.length?groups.map((g,i)=><Group key={g.key} g={g} near={!!g.place&&g.place===before[i]} colour={(g.lines[0]!.who?[...g.lines[0]!.who,...(g.lines[0]!.to?[g.lines[0]!.to]:[])].map(w=>w.id):[g.soulId]).map(id=>colours.get(id)??'').join('|')} face={g.kind==='said'?soulAvatars.images.get(g.soulId):undefined} lit={g.lines.find(r=>lit.has(r.key))?.key??null} full={full} fresh={now-g.lines.at(-1)!.at<4_000} press={press}/>):<p className="chat-empty">Nobody is talking just now.</p>}</div>
   </div>
   {(held||note)&&<p className="chat-foot" role="status">{note&&<span>{note}</span>}{held&&<button type="button" onClick={()=>toAutomatic(handle)}>Back to automatic</button>}</p>}
   {unread>0&&!air&&<button type="button" className="chat-new" onClick={jump}>{unread} new line{unread===1?'':'s'} ↓</button>}
  </aside>
 </>;
}

/** Who is here now, at the chat's head: it fills a quiet chat, and the talk carries it up and out of sight. */
const ROSTER=12;
function Roster({here,colours,press}:{here:readonly Here[];/** Who sleeps and has not stood in the chat has none yet. */colours:ReadonlyMap<string,string>;press:Press}){
 if(!here.length)return null;
 const all=[...here].sort((a,b)=>Number(b.awake)-Number(a.awake)||a.name.localeCompare(b.name)),shown=all.slice(0,all.length>ROSTER+1?ROSTER:undefined);
 return <section className="chat-here" aria-label="Here now"><h3>Here now</h3><ul>{shown.map(s=><li key={s.id} data-rests={s.awake?undefined:''} style={{'--soul':colours.get(s.id)} as CSSProperties}><button type="button" aria-label={`Follow ${s.name}`} onClick={()=>press.follow(s.id,s.name)}><bdi>{s.name}</bdi></button><span>{s.doing}</span></li>)}</ul>{all.length>shown.length&&<p>and {all.length-shown.length} more</p>}</section>;
}

/** As one reads it: a letter with its marks, or a whole emoji. */
const firstLetter=(name:string)=>{const n=name.trim();return ((typeof Intl.Segmenter==='function'?[...new Intl.Segmenter().segment(n)][0]?.segment:[...n][0])??'').toUpperCase();};
type Press={follow:(id:string,name:string)=>void;look:(r:ChatRow)=>void;place:(p:Point|null|undefined)=>void;unfold:(key:string)=>void;whole:(key:string)=>void};
const sameGroup=(a:{g:ChatGroup;colour:string;face?:string;lit:string|null;full:ReadonlySet<string>;fresh:boolean;near:boolean;press:Press},b:typeof a)=>a.colour===b.colour&&a.face===b.face&&a.near===b.near&&a.lit===b.lit&&a.full===b.full&&a.fresh===b.fresh&&a.g.more===b.g.more&&a.g.place===b.g.place&&a.g.name===b.g.name&&a.g.lines.length===b.g.lines.length&&a.g.lines.at(-1)===b.g.lines.at(-1)&&a.g.size===b.g.size;
const Group=memo(function Group({g,colour,face,near,lit,full,press}:{g:ChatGroup;/** Of something done: one for each name in it. */colour:string;/** The speaker's portrait; none until the world has drawn it. */face?:string;/** From where the line above is: the place is not said again. */near:boolean;lit:string|null;full:ReadonlySet<string>;fresh:boolean;press:Press}){
 const style={'--soul':colour} as CSSProperties;
 if(g.kind==='came')return <p className="chat-came" style={style}><span><button type="button" onClick={()=>press.follow(g.soulId,g.name)}><bdi>{g.name}</bdi></button> came to the world</span><time>{clock(g.at)}</time></p>;
 if(g.kind==='did')return <Did r={g.lines[0]!} place={near?null:g.place} colours={colour.split('|')} press={press}/>;
 const line=(r:ChatRow)=>{const cut=full.has(r.key)?null:shortLine(r.text);
  return <p key={r.key} className={`chat-line${lit===r.key?' lit':''}`} dir="auto" onClick={()=>{if(!String(getSelection()??''))press.look(r);}} data-look="">{cut??r.text}{cut&&<button type="button" className="chat-more" onClick={e=>{e.stopPropagation();press.whole(r.key);}}>all of it</button>}</p>;};
 return <article className="chat-group" style={style}>
  <span className="chat-face" aria-hidden="true" onClick={()=>press.follow(g.soulId,g.name)}>{face?<img src={face} alt=""/>:firstLetter(g.name)}</span>
  <h3><button type="button" aria-label={`Follow ${g.name}`} onClick={()=>press.follow(g.soulId,g.name)}><bdi>{g.name}</bdi></button><span className="chat-meta">{g.place&&!near&&<button type="button" className="chat-place" onClick={()=>press.place(g.lines.find(r=>r.p)?.p)}>{g.place}</button>}<time>{clock(g.at)}</time></span></h3>
  {line(g.lines[0]!)}
  {g.more>0&&<button type="button" className="chat-more" onClick={()=>press.unfold(g.key)}>{g.more} more line{g.more===1?'':'s'}</button>}
  {g.lines.slice(1).map(line)}
 </article>;
},sameGroup);

/** Words that lead somewhere, within a line: they wrap as words do, which a button's cannot. */
function Way({className,label,style,go,children}:{className:string;label?:string;style?:CSSProperties;go:()=>void;children:ReactNode}){
 return <span role="button" tabIndex={0} className={`chat-way ${className}`} aria-label={label} style={style} onClick={go} onKeyDown={e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();go();}}}>{children}</span>;
}
/** Something done: quiet, in a line of its own. The names, the words and the place each lead there. */
function Did({r,place,colours,press}:{r:ChatRow;place:string|null;colours:readonly string[];press:Press}){
 const who=r.who??[],where=r.thing?{name:r.thing.name,p:r.thing.p??r.p}:place?{name:place,p:r.p}:null;
 const name=(s:{id:string;name:string},i:number)=><Way className="chat-did-who" label={`Follow ${s.name}`} style={{'--soul':colours[i]} as CSSProperties} go={()=>press.follow(s.id,s.name)}><bdi>{s.name}</bdi></Way>;
 return <p className="chat-did" dir="auto">{!r.over&&<>{nameParts(who).map(({who:s,before},i)=><span key={s.id}>{before}{name(s,i)}</span>)}{restWords(who.length)} </>}
  <Way className="chat-did-what" go={()=>press.look(r)}>{didWords(r)}</Way>{r.to&&<> {name(r.to,who.length)}</>}{where&&<span className="chat-did-where">{'\u00a0· '}<Way className="" go={()=>press.place(where.p)}>{where.name}</Way></span>}</p>;
}

/** The calm view: the page's own things are gone (SoulChat.css), the pointer too while it rests. Whoever drags, scrolls or presses a key has the
 *  camera at once; when nobody has touched it for a while, Broadcast goes on, unless the camera was sent somewhere from the chat (chat-camera.ts): then
 *  it stays until key B. Key C opens and closes the chat on air, where no button stands. */
export function Calm({cameraMode,handle}:{cameraMode:string|undefined;handle:WorldViewerHandle|null}){
 const {air}=useChatView(),touched=useRef(performance.now()),now=useRef({cameraMode,handle});now.current={cameraMode,handle};
 const [awake,setAwake]=useState(false);
 useLayoutEffect(()=>{const c=document.documentElement.classList;c.add('calm-view');c.toggle('on-air',air);return()=>c.remove('calm-view','calm-rests','on-air');},[air]);
 useEffect(()=>{
  const c=document.documentElement.classList;let rest:ReturnType<typeof setTimeout>|undefined;
  const moved=(e:Event)=>{if(!(e instanceof PointerEvent)||e.type==='pointerdown'||e.buttons)touched.current=performance.now();c.remove('calm-rests');setAwake(true);clearTimeout(rest);rest=setTimeout(()=>{c.add('calm-rests');setAwake(false);},POINTER_MS);};
  const key=(e:KeyboardEvent)=>{
   if(e.key==='Escape'&&!air)watchCalmly(false);
   if(e.ctrlKey||e.metaKey||e.altKey||e.repeat||e.target instanceof HTMLElement&&e.target.closest('input,textarea,select,[contenteditable]'))return;
   const k=e.key.toLowerCase();if(k==='b')toAutomatic(now.current.handle);else if(k==='c'&&air)openChat(!chatView().open);
  };
  const kinds=['pointerdown','pointermove','wheel','keydown'] as const;for(const k of kinds)addEventListener(k,moved,{capture:true,passive:true});addEventListener('keydown',key);
  rest=setTimeout(()=>c.add('calm-rests'),POINTER_MS);
  const idle=setInterval(()=>{const {cameraMode,handle}=now.current;if(!handle||!cameraMode||cameraMode==='broadcast'||heldCamera()||performance.now()-touched.current<CAMERA_IDLE_MS)return;requestBroadcast();handle.setCameraMode('broadcast');},1000);
  return()=>{for(const k of kinds)removeEventListener(k,moved,{capture:true});removeEventListener('keydown',key);clearTimeout(rest);clearInterval(idle);};
 },[air]);
 return air?null:<button type="button" className="calm-leave" hidden={!awake} onClick={()=>watchCalmly(false)}>Show controls</button>;
}
