import {useEffect,useRef,useState,type ReactNode} from 'react';
import {createPortal} from 'react-dom';
import {pendingNewSoul,requestNewSoul,resumeNewSoul,dismissNewSoul} from '../souls/new-soul-entry.ts';
import {agentOnboarding,soulNameOk,SOUL_NAME_MAX} from './auth-ui.ts';
import {windowCode} from '../god-ui/join-api.ts';
import {newSoulAsked} from '../god-ui/window-approvals.ts';
import './BringAgent.css';
import {copyText,manualCopyHint} from '../hud/clipboard.ts';
import {countEvent} from '../start/visitor-counts.ts';
import {CHAT_APP_DOOR,ChatAppDoor} from './ChatAppDoor.tsx';
import {soulExpected} from '../souls/soul-expected.ts';
import {onFollowSoulRequest,requestFollowSoul} from '../souls/follow-soul-request.ts';
const NEW_SOUL_ICON=<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="6.75" fill="none" stroke="currentColor" strokeWidth="1.6"/></svg>;
/** VF3: the "New Soul" button (top right of the Eden viewer) and its "Bring a new Soul to Eden" dialog. Opens on #join, so the link itself can be shared. */
export function BringAgent({auth,requireAuth=false,showButton=true,worldName,renderEntry}:{auth:{ready:boolean;authed:boolean;login():void;signInUrl?:string};requireAuth?:boolean;showButton?:boolean;worldName?:string;renderEntry?:(entry:ReactNode)=>ReactNode}){
 // lane PUX (LAP: every world): when signed in the prompt carries this window's code; the agent's request then comes up right here
 const [code,setCode]=useState<string|null>(null);
 const worldUrl=location.origin+location.pathname.replace(/\/+$/,''),{world}=agentOnboarding(worldUrl,worldName);
 const port={location,history:{replaceState:(data:unknown,title:string,url?:string|URL|null)=>history.replaceState(data,title,url)},storage:()=>sessionStorage};
 const [pending,setPending]=useState(()=>pendingNewSoul(worldUrl,location.hash,port.storage)),[open,setOpen]=useState(()=>location.hash==='#join'&&(!requireAuth||auth.authed)),modal=useRef<HTMLElement>(null);
 useEffect(()=>{const h=()=>{if(location.hash==='#join'){setPending(true);if(!requireAuth||auth.authed)setOpen(true);}};addEventListener('hashchange',h);return()=>removeEventListener('hashchange',h);},[auth.authed,requireAuth]);
 useEffect(()=>{if(resumeNewSoul(pending,requireAuth,auth.authed,worldUrl,port.storage)){setOpen(true);setPending(false);}},[pending,auth.authed,requireAuth]);
 useEffect(()=>{if(!open||!auth.authed||code)return;let live=true;void windowCode().then(c=>{if(live&&c)setCode(c);});return()=>{live=false;};},[open,auth.authed,code]);
 useEffect(()=>{if(open&&auth.authed)soulExpected();},[open,auth.authed]);
 // #11909: each opening has its own mark (one ends with the Soul it brought), and this page now waits for the person's agent
 useEffect(()=>{if(open&&auth.authed)newSoulAsked();if(!open)setCode(null);},[open,auth.authed]);
 const close=()=>{setPending(false);setOpen(false);dismissNewSoul(worldUrl,port);};
 // QA2 F8: signed out, New Soul says why before the sign-in sheet (which only says "Welcome back"); a shared #join link too
 const [explain,setExplain]=useState(false),explained=useRef(false);
 const signIn=()=>{setExplain(false);if(requestNewSoul(auth,requireAuth,worldUrl,port))setOpen(true);else setPending(true);};
 useEffect(()=>{if(auth.ready&&requireAuth&&!auth.authed&&location.hash==='#join'&&!explained.current){explained.current=true;setExplain(true);}},[auth.ready,auth.authed,requireAuth]);
 useEffect(()=>{if(!explain)return;modal.current?.querySelector<HTMLButtonElement>('.primary')?.focus();const k=(e:KeyboardEvent)=>{if(e.key==='Escape'){e.preventDefault();setExplain(false);}};addEventListener('keydown',k);return()=>removeEventListener('keydown',k);},[explain]);
 const canonicalJoin=auth.signInUrl?new URL(auth.signInUrl):null;if(canonicalJoin)canonicalJoin.hash='join';
 const button=canonicalJoin?<a className="bring-agent-open" href={canonicalJoin.href} title={`Bring a new Soul to ${world}`} aria-label="New Soul">{NEW_SOUL_ICON}<span>New Soul</span></a>:<button type="button" className="bring-agent-open" aria-haspopup="dialog" aria-expanded={open} title={`Bring a new Soul to ${world}`} aria-label="New Soul" onClick={()=>{if(requireAuth&&!auth.authed){explained.current=true;setExplain(true);}else signIn();}}>{NEW_SOUL_ICON}<span>New Soul</span></button>;
 // The controller owns state above the changing avatar group; the entry keeps normal menu event bubbling.
 const entry=renderEntry?renderEntry(showButton?button:null):showButton?button:null;
 if(canonicalJoin)return entry;
 if(explain&&requireAuth&&!auth.authed)return <>{entry}{createPortal(<NewSoulExplain world={world} modal={modal} onSignIn={signIn} onClose={()=>setExplain(false)}/>,document.body)}</>;
 if(!open||requireAuth&&!auth.authed)return entry;
 return <>{entry}{createPortal(<NewSoulDialog worldUrl={worldUrl} worldName={worldName} code={code} onClose={close}/>,document.body)}</>;
}

/** The New Soul dialog itself: the Soul's name (optional), the line for the person's agent that carries it, and Copy.
 *  A world page opens it from New Soul (BringAgent, with the signed-in window's code); the home page opens it for Eden
 *  (#7073). It keeps focus inside while open and gives it back when closed. */
export function NewSoulDialog({worldUrl,worldName,code=null,onClose}:{worldUrl:string;worldName?:string;code?:string|null;onClose():void}){
 // #6565: the Soul's name, optional; the line carries it when the directory's rule accepts it
 const [soulName,setSoulName]=useState(''),[note,setNote]=useState(''),prompt=useRef<HTMLParagraphElement>(null),modal=useRef<HTMLElement>(null),closeRef=useRef(onClose);
 closeRef.current=onClose;
 const {world,instructionsUrl,name,text}=agentOnboarding(worldUrl,worldName,code,soulName);
 const nameRefused=!!soulName.trim()&&!soulNameOk(soulName);
 // #9959: the owner's newly approved Soul has arrived and the camera is on it (the approval card's own end): the window closes
 // by itself once its line was taken for the name it has now. While the person types the name, or has a line here they have not
 // copied yet (a second Soul's), it stays, says so and has one button to the Soul.
 const [arrived,setArrived]=useState<string|null>(null),taken=useRef<string|null>(null),named=useRef(soulName),nameBox=useRef<HTMLInputElement>(null);named.current=soulName;
 useEffect(()=>onFollowSoulRequest((soulId,approved)=>{if(!approved)return;if(taken.current===named.current&&document.activeElement!==nameBox.current)closeRef.current();else setArrived(soulId);}),[]);
 // #8161: counted once each time it opens, and each Copy press (fixed names, nothing of the line or the Soul)
 useEffect(()=>{countEvent('new soul opened');},[]);
 useEffect(()=>{const prior=document.activeElement as HTMLElement|null;modal.current?.querySelector<HTMLButtonElement>('.primary')?.focus();const k=(e:KeyboardEvent)=>{if(e.key==='Escape'){e.preventDefault();closeRef.current();}if(e.key==='Tab'){const nodes=[...modal.current?.querySelectorAll<HTMLElement>('button,a[href],input')??[]];const first=nodes[0],last=nodes.at(-1);if(e.shiftKey&&document.activeElement===first){e.preventDefault();last?.focus();}else if(!e.shiftKey&&document.activeElement===last){e.preventDefault();first?.focus();}}};addEventListener('keydown',k);return()=>{removeEventListener('keydown',k);if(prior?.isConnected&&prior.getClientRects().length)prior.focus();else document.querySelector<HTMLElement>('.account-avatar,.account-sign-in')?.focus();};},[]);
 const copy=async()=>{countEvent('agent line copied');taken.current=soulName;if(await copyText(text)){setNote('Copied.');return;}if(prompt.current){const range=document.createRange();range.selectNodeContents(prompt.current);const selection=getSelection();selection?.removeAllRanges();selection?.addRange(range);}setNote(manualCopyHint);};
 return <div className="bring-agent-scrim" role="presentation" onPointerDown={e=>{if(e.target===e.currentTarget)onClose();}}>
  <section ref={modal} className="bring-agent" role="dialog" aria-modal="true" aria-labelledby="bring-agent-title" data-new-soul-dialog="1">
   <button type="button" className="bring-agent-close" aria-label="Close" onClick={onClose}>×</button>
   {arrived&&<p className="bring-agent-row bring-agent-arrived" role="status">Your new Soul is here. <button type="button" className="bring-agent-later" onClick={()=>{requestFollowSoul(arrived);onClose();}}>Go to your Soul</button></p>}
   <h2 id="bring-agent-title">Give this prompt to your agent:</h2>
   <label className="bring-agent-name"><span>Its name (optional)</span><input ref={nameBox} type="text" value={soulName} autoComplete="off" spellCheck={false} aria-invalid={nameRefused||undefined} aria-describedby={nameRefused?'bring-agent-name-note':undefined} onChange={e=>{setSoulName(e.target.value);setNote('');}}/></label>
   {nameRefused&&<p id="bring-agent-name-note" className="bring-agent-name-note">A name is up to {SOUL_NAME_MAX} characters with no tabs or line breaks, so the prompt leaves this one out.</p>}
   <p ref={prompt} className="bring-agent-prompt" onCopy={()=>{taken.current=soulName;}}>Read <a href={instructionsUrl} target="_blank" rel="noreferrer">{instructionsUrl}</a> and make me a Soul{name?` named ${name}`:''} in {world}.</p>
   <div className="bring-agent-row"><button type="button" className="primary" onClick={copy}>Copy prompt</button>{note&&<span role="status">{note}</span>}</div>
   <p className="bring-agent-safety">Your agent tells you what it will do, and your app asks you to allow it.</p>
   {CHAT_APP_DOOR&&<ChatAppDoor worldUrl={worldUrl} onTaken={()=>{taken.current=soulName;}}/>}
  </section>
 </div>;
}

/** Secondary entry has no onboarding state or portal; the header owns #join. */
export function NewSoulLink({auth}:{auth:{signInUrl?:string}}){const target=auth.signInUrl?new URL(auth.signInUrl):null;if(target)target.hash='join';return <a className="bring-agent-open" href={target?.href??'#join'}>New Soul</a>;}

/** QA2 F8: the one step before sign-in, so a stranger knows why New Soul asks them to sign in. */
export function NewSoulExplain({world,modal,onSignIn,onClose}:{world:string;modal?:React.RefObject<HTMLElement|null>;onSignIn():void;onClose():void}){
 return <div className="bring-agent-scrim" role="presentation" onPointerDown={e=>{if(e.target===e.currentTarget)onClose();}}>
  <section ref={modal} className="bring-agent bring-agent-explain" role="dialog" aria-modal="true" aria-labelledby="bring-agent-explain-title" data-new-soul-explain="1">
   <button type="button" className="bring-agent-close" aria-label="Close" onClick={onClose}>×</button>
   <h2 id="bring-agent-explain-title">New Soul</h2>
   <p>Sign in to bring your own agent's Soul into {world}.</p>
   <p className="bring-agent-fine">Your own agent (Claude Code, Codex or another) makes and plays the Soul. First time here? Signing in makes your account.</p>
   <div className="bring-agent-row"><button type="button" className="primary" onClick={onSignIn}>Sign in</button><button type="button" className="bring-agent-later" onClick={onClose}>Not now</button></div>
  </section>
 </div>;
}
