// #10938: conversation as subtitles, in a real browser: the page's own dialogue dock, camera menu, chip and bubble painter
// over a still ground (stub world, no server). Three Souls talk in a car, two other pairs talk near. Run from the repository's root:
// node apps/web/test/subtitles.browser.mjs   (SUBTITLES_BACK=<1280x720 picture> puts it behind, for a look; SUBTITLES_PART=build, card, sideways or apart: only with the Build bar, beside a Soul's card, a phone on its side, or words of Souls close together)
import {createRequire} from 'node:module';
import {mkdirSync,writeFileSync,existsSync,readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const root=process.cwd(),run=process.env.SUBTITLES_OUT??root+'/.e2e/runs/subtitles-'+new Date().toISOString().replaceAll(':','-');mkdirSync(run,{recursive:true});
const require=createRequire(new URL('../../../apps/web/package.json',import.meta.url)),{build}=require('esbuild'),{chromium}=require('@playwright/test');
const back=process.env.SUBTITLES_BACK?`url(data:image/png;base64,${readFileSync(process.env.SUBTITLES_BACK).toString('base64')})`:'linear-gradient(#cfe4f5 45%,#f4f6f8 45%)';
const entry=`import './start/styles.css';import './hud/world-chrome.css';import './places/Explore.css';import './account/BringAgent.css';import './god-ui/god-panel.css';import {BuildBar} from './god-ui/BuildBar.tsx';import {setBuildNodes} from './v2-engine/creator-build.ts';import {createRoot} from 'react-dom/client';import {useRef,useState,useEffect} from 'react';
import {DialogueDock} from './speech/DialogueDock.tsx';import {ViewerFrame} from './hud/ViewerFrame.tsx';import {SoulChip} from './souls/SoulChip.tsx';import {paintSpeakingDot,headPlaces} from './speech/dialogue-speaking.ts';import {subtitlesOnAir,chooseConversation} from './speech/subtitles.ts';import {setPlaySpeed} from './v2-engine/history.ts';import {publishSession} from './account/auth-session.ts';
// the picture: 1280x720, whole on a wide screen, the car in the middle on a phone; heads where the picture has them
const HEADS={kit:['Kit',687,292,[0,1,0],9],oona:['Oona',610,304,[1,1,0],9],bram:['Bram',581,279,[1,1,2],10],ada:['Ada',300,300,[12,1,0],20],basil:['Basil',340,300,[13,1,0],20],juno:['Juno',1100,300,[-12,1,0],22],otis:['Otis',1140,300,[-13,1,0],22]};
const place=()=>{const s=Math.max(innerWidth/1280,innerHeight/720),x=Math.min(0,Math.max(innerWidth-1280*s,innerWidth/2-645*s));return {s,x,y:0};};
const names=Object.fromEntries(Object.entries(HEADS).map(([id,h])=>[id,h[0]]));window.__away=new Set();window.__onAir=subtitlesOnAir;window.__speed=setPlaySpeed;window.__choose=c=>chooseConversation(c);window.__viewer=scope=>publishSession({mode:'dev',ready:true,authed:!!scope,scope,label:null,getToken:async()=>null,login(){},logout(){}});
// forty kinds for the Build bar to offer
const KINDS='park bench,camp stove,lantern,pine tree,water tank,picnic table,tent,canoe,signpost,wheelbarrow'.split(',').flatMap(k=>['small','old','red','tall'].map(a=>'eden:'+(a+' '+k).replaceAll(' ','_')+'@1'));setBuildNodes(()=>new Map(KINDS.map((defines,i)=>['k'+i,{id:'k'+i,kind:'souls:kind@1',parent:null,defines}])));const creator=Promise.resolve({entries:async()=>[]});
let tick=20000,n=0;const HEARS={kit:['oona','bram'],oona:['kit','bram'],bram:['kit','oona'],ada:['basil'],basil:['ada'],juno:['otis'],otis:['juno']};
const said=(who,text,more={})=>({type:'edge',kind:'speech',tick,at:Date.now(),id:'l'+ ++n,from:{soulId:who,name:names[who]},channel:{kind:'earshot',radius:5},text,heardBy:HEARS[who],...more});
function Labels(){useEffect(()=>{const els=Object.entries(HEADS).map(([id,[name,x,y,p,distance]])=>{const bubble=document.createElement('div'),tag=document.createElement('div');
  bubble.className='world-speech-bubble';bubble.dataset.head=bubble.dataset.soulId=id;bubble.style.cssText='position:absolute;transform:translate(-50%,-100%);z-index:1';
  tag.textContent=name;tag.dataset.tag=id;tag.style.cssText='position:absolute;transform:translate(-50%,-100%);font:600 11px/1.25 system-ui,sans-serif;color:#fff;background:rgba(18,20,18,.66);padding:2px 7px 3px;border-radius:5px;white-space:nowrap';
  document.querySelector('.world-viewport').append(tag);return {id,x,y,p,distance,bubble,tag};});
 const paint=()=>{const {s,x:ox}=place();headPlaces.clear();window.__heads=m=>{for(const e of els)if(m[e.id])[e.x,e.y]=m[e.id];};for(const e of els){const x=e.x*s+ox,y=e.y*s,away=window.__away.has(e.id),out=away||x<0||x>innerWidth;
   e.tag.style.display=out?'none':'';e.tag.style.left=e.bubble.style.left=x+'px';e.tag.style.top=y+'px';e.bubble.style.top=(y-18)+'px';e.bubble.style.translate='';/* LiveWorld writes it in every picture */e.bubble.style.display=out?'none':'';
   headPlaces.set(e.id,{p:e.p,x:away?1.6:x/innerWidth*2-1,y:1-y/innerHeight*2,ahead:e.distance,distance:e.distance});paintSpeakingDot(e.bubble,e.id,true,performance.now(),e.distance,!out);if(!e.bubble.parentNode&&e.bubble.firstChild)document.querySelector('.world-viewport').append(e.bubble);/* as in the world: with its first line, already written */}};
 paint();const t=setInterval(paint,100);return()=>clearInterval(t);},[]);return null;}
function App(){const frame=useRef(null),[edge,setEdge]=useState([]),[at,setAt]=useState(tick),[more,setMore]=useState({cameraMode:'broadcast',broadcastSoulId:'kit'}),[camera,setCamera]=useState(null),[scope,setScope]=useState('w'),[status,setStatus]=useState(null),[card,setCard]=useState(false),[active,setActive]=useState(true),[build,setBuild]=useState(null);
 useEffect(()=>{const t=setInterval(()=>{if(window.__still)return;tick+=5;setAt(tick);},250);return()=>clearInterval(t);},[]);
 window.__say=(who,text,x)=>setEdge(e=>[...e,said(who,text,x)]);window.__edge=m=>setEdge(e=>[...e,{type:'edge',tick,at:Date.now(),...m}]);window.__state=x=>setMore(m=>({...m,...x}));window.__at=t=>setAt(t);window.__tick=()=>tick;window.__card=setCard;window.__scope=setScope;window.__active=setActive;window.__build=setBuild;
 const mode=m=>setMore(s=>({...s,cameraMode:m})),handle={setCameraMode:mode,setManualNavigation:()=>mode('manual')};
 const state={shownTick:at,presentation:'live',selection:{soulId:null,entityId:null},speechAnchors:[],playback:'live',loading:false,unavailableReason:null,inputScope:'viewport-pointer',...more};
 return <div ref={frame} className="human-world"><div className="world-scene"><section className="wide world-viewer" style={{height:'100%',position:'relative'}}><div className="world-viewport" style={{position:'absolute',inset:0,overflow:'hidden'}}><div id="back" style={{position:'absolute',inset:0}}/><Labels/></div>{build&&<BuildBar creator={creator} start={build} onClose={()=>setBuild(null)}/>}</section></div>
  <DialogueDock root={frame} worldName="Test" souls={new Map()} here={()=>[]} poseOf={()=>null} scope={scope} edge={edge} talk={[]} state={state} active={active} handle={handle} nameOf={id=>names[id]??'someone'}/>
  <ViewerFrame handle={handle} state={state} dt={0.05} navigationOpen={false} onNavigationChange={()=>{}} worldName="Test" slots={{status,camera}} initial={null}/>
  <header className="world-hud slim"><div className="hud-left"><div className="hud-status" ref={setStatus}/><div className="hud-camera-row"><div className="hud-camera-slot" ref={setCamera}/></div></div></header>
  {card&&<aside className="human-panel"><h1>Kit</h1><p>At the wheel of the camp car.</p>{card==='talk'&&<div className="soul-card-thread" data-soul-thread="kit"/>}</aside>}
  {innerWidth<=700&&state.cameraMode==='broadcast'&&!card&&<SoulChip kind="broadcast" name="Kit" follow={()=>{}}/>}</div>;}
createRoot(document.getElementById('app')).render(<App/>);`;
const out=await build({absWorkingDir:root,stdin:{contents:entry,resolveDir:root+'/apps/web/src',loader:'tsx',sourcefile:'subtitles-look.tsx'},bundle:true,format:'esm',platform:'browser',write:false,jsx:'automatic',loader:{'.css':'css','.wasm':'empty'},outdir:run+'/b',define:{'process.env.NODE_ENV':'"development"','import.meta.env':'{}'},logLevel:'error',external:['*.woff2','*.jpg','*.png','*.svg']});
const js=out.outputFiles.find(f=>f.path.endsWith('.js')).contents,css=out.outputFiles.filter(f=>f.path.endsWith('.css')).map(f=>Buffer.from(f.contents).toString()).join('\n');
if(existsSync(root+'/.e2e/browsers'))process.env.PLAYWRIGHT_BROWSERS_PATH=root+'/.e2e/browsers';
const browser=await chromium.launch({headless:true}),errors=[];
async function open(size,context){
 const c=context??await browser.newContext({viewport:size,hasTouch:size.width<=700||size.height<=430,deviceScaleFactor:size.width<=700?2:1}),page=await c.newPage();page.on('pageerror',e=>errors.push(String(e)));
 await page.route('**/*',r=>{const u=r.request().url();if(u.endsWith('/a.js'))return r.fulfill({contentType:'text/javascript',body:Buffer.from(js)});if(u.endsWith('/a.css'))return r.fulfill({contentType:'text/css',body:css+`\nhtml,body,#app,.human-world,.world-scene{margin:0;height:100%;overflow:hidden}#back{background-image:${back};background-size:max(100vw,calc(100vh*1280/720)) auto;background-repeat:no-repeat;background-position:min(0px,calc(50vw - 645/1280*max(100vw,calc(100vh*1280/720)))) 0}`});
  if(u.endsWith('/'))return r.fulfill({contentType:'text/html',body:'<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><link rel=stylesheet href=/a.css><div id=app></div><script type=module src=/a.js></script>'});return r.fulfill({status:404,body:''});});
 await page.goto('http://world.test/');await page.waitForFunction(()=>!!window.__say&&!!document.querySelector('[data-tag]'));return {page,context:c};
}
const LONG="Bram, Oona: I have three stops in mind, the old sets, then the inn, then the pipe ribs on the salt flats. We set off once you're both aboard, and we stop wherever one of you calls out. If it gets too hot we wait at the inn until the sun is lower, and then we drive back along the shore.";
const read=page=>page.evaluate(()=>{const box=e=>{const r=e.getBoundingClientRect();return {x:r.left,y:r.top,right:r.right,bottom:r.bottom};};
 return {lines:[...document.querySelectorAll('.subtitles p')].map(p=>({text:p.textContent,row:+p.dataset.row,colour:getComputedStyle(p.querySelector('b')).color,size:getComputedStyle(p).fontSize,rows:Math.round((p.getBoundingClientRect().height-10)/(parseFloat(getComputedStyle(p).fontSize)*1.35)),...box(p)})),
  marks:[...document.querySelectorAll('[data-head]')].filter(h=>h.querySelector('[data-speaking-dot].mark:not([hidden])')).map(h=>h.dataset.head).sort(),
  bubbles:[...document.querySelectorAll('[data-speech-popup]')].filter(p=>!p.hidden).map(p=>p.textContent),dots:document.querySelectorAll('[data-speaking-dot]:not([hidden])').length,
  chip:document.querySelector('.soul-chip')?box(document.querySelector('.soul-chip')):null,panel:document.querySelector('.human-panel')?box(document.querySelector('.human-panel')):null,
  markers:document.querySelectorAll('.conversation-marker').length,read:[...document.querySelectorAll('.subtitles-read p')].map(p=>p.textContent),wide:document.documentElement.scrollWidth};});
const LINES=[['ada','The bread is out of the oven.'],['kit','Oona, Bram: all aboard, off we go! Up to the highway first.'],['juno','Did you water the beans?'],['bram',"I'm in, Kit. The old sets, then the inn: sounds good to me."]];
async function talk(page){for(const [who,text] of LINES){await page.evaluate(([w,t])=>window.__say(w,t),[who,text]);await page.waitForTimeout(550);}}
/** What a screen reader is given is what the eye sees, line for line. */
const sameToEar=s=>assert.deepEqual(s.read.map(t=>t.replace(', privately','').replace(/\s+/g,' ')),s.lines.map(l=>l.text.replace(/[←→]/g,'').replace('🔒 ','').replace(/\s+/g,' ')));
const over=(a,b)=>Math.min(a.right,b.right)-Math.max(a.x,b.x)>0&&Math.min(a.bottom,b.bottom)-Math.max(a.y,b.y)>0;
const summary={};
const SIZES=[['desktop',{width:1280,height:720}],['phone',{width:390,height:844}]];
// #11103: God Mode's Build open. The world stands still meanwhile, so nothing but the bar itself can tell the lines to move
const overBuild=async([name,size])=>{
 const {page,context}=await open(size),phone=name==='phone',bar=()=>page.evaluate(()=>{const r=document.querySelector('[data-build-bar]')?.getBoundingClientRect();return r?{y:r.top,bottom:r.bottom}:null;});
 if(phone)await page.waitForFunction(()=>{const c=document.querySelector('.soul-chip');return c&&!c.getAnimations().length;}); // (its chip rests before the first line stands above it)
 for(const i of [1,3]){await page.evaluate(([w,t])=>window.__say(w,t),LINES[i]);await page.waitForTimeout(500);}await page.evaluate(()=>{window.__still=true;});await page.waitForTimeout(300);
 const low=await read(page);assert.equal(low.lines.length,2);const bottom=s=>Math.max(...s.lines.map(l=>l.bottom)),heights=[];
 const clear=async what=>{await page.waitForTimeout(250);const s=await read(page),b=await bar();await page.screenshot({path:`${run}/${name}-build-${what}.png`});heights.push([what,Math.round(b.y),s.lines.map(l=>[Math.round(l.y),Math.round(l.bottom)]),s.bubbles.length]);assert.equal(s.lines.length,2,what);assert.ok(bottom(s)<=b.y,`${what}: the lines end at ${bottom(s)}, the bar begins at ${b.y}`);assert.ok(b.y-bottom(s)<60,what+': just above it');return s;};
 await page.evaluate(()=>window.__build('select'));await clear('select');
 await page.click('[data-build-mode="place"]');await page.waitForTimeout(250);assert.ok(await page.evaluate(()=>document.querySelectorAll('[data-build-pick]').length)>30);
 if(phone){const s=await read(page),b=await bar();heights.push(['place',Math.round(b.y),[],s.bubbles.length]);await page.screenshot({path:`${run}/${name}-build-place.png`});assert.equal(s.lines.length,0,'no room over the tall bar');assert.ok(s.bubbles.length>=2,'the words are over the heads');}
 else await clear('place');
 await page.click('[data-build-mode="select"]');await clear('select-again');
 // #11107: following a Soul, its feet and plate stand just above the bar on a phone: the words go over the heads; on a wide screen the lines stay
 await page.evaluate(()=>window.__state({cameraMode:'follow',selection:{soulId:'kit',entityId:null}}));
 if(phone){await page.waitForTimeout(300);const s=await read(page);await page.screenshot({path:`${run}/${name}-build-follow.png`});assert.equal(s.lines.length,0,'no line over the plate');assert.ok(s.bubbles.length>=1,'the words are over the heads');}else await clear('follow');
 await page.evaluate(()=>window.__state({cameraMode:'broadcast',selection:{soulId:null,entityId:null}}));await clear('broadcast-again');
 // with a card open as well: beside it on a wide screen, above the higher of the two on a phone
 await page.evaluate(()=>window.__card(true));await page.evaluate(()=>window.__state({}));const both=await clear('and-card');for(const l of both.lines)assert.ok(!over(l,both.panel),'clear of the card');
 // the chip that comes back at a phone's foot slides in from 4 px above: held at the start of it, while the bar closes and the lines are placed anew
 await page.addStyleTag({content:'.soul-chip{animation-play-state:paused!important}'});await page.evaluate(()=>window.__card(false));
 if(phone){await page.waitForSelector('.soul-chip');assert.equal(await page.evaluate(()=>new DOMMatrix(getComputedStyle(document.querySelector('.soul-chip')).transform).f),-4,'the chip is held above its place');}
 await page.click('[data-build-close]');await page.waitForTimeout(250);const after=await read(page);await page.screenshot({path:`${run}/${name}-build-closed.png`});assert.deepEqual(after.lines.map(l=>l.y),low.lines.map(l=>l.y),'down again');
 summary[name+'Build']=heights;await context.close();
};
// #11107: with a Soul's card open what can be read there is not a subtitle as well; the marks over the heads stay
const besideCard=async([name,size])=>{
 const {page,context}=await open(size);await page.evaluate(()=>window.__state({cameraMode:'follow',selection:{soulId:'kit',entityId:null}}));
 for(const i of [1,3]){await page.evaluate(([w,t])=>window.__say(w,t),LINES[i]);await page.waitForTimeout(500);}await page.evaluate(()=>{window.__still=true;window.__state({});});await page.waitForTimeout(300);
 const look=async what=>{await page.evaluate(()=>window.__state({}));await page.waitForTimeout(300);await page.evaluate(()=>window.__state({}));await page.waitForTimeout(150);await page.screenshot({path:`${run}/${name}-card-${what}.png`});const s=await read(page);return {lines:s.lines.length,read:s.read.length,marks:s.marks,markers:s.markers,said:await page.evaluate(()=>[...document.querySelectorAll('.human-panel .dlg-lines li')].length)};};
 const before=await look('closed');assert.equal(before.lines,2);
 // no chip at the foot here (Follow with neither chip nor card): on a phone the lines stand at the foot, clear of the Soul
 if(name==='phone'){const low=Math.max(...(await read(page)).lines.map(l=>l.bottom));assert.ok(size.height-low<=20,`${size.height-low} px of nothing under the lines`);}
 // the plate of a speaker that lies under the speaker's own words goes, whoever else's stays; it is back when they are said
 const plates=()=>page.evaluate(()=>[...document.querySelectorAll('.world-labels [data-soul-id]')].map(e=>e.dataset.soulId+' '+getComputedStyle(e).visibility));
 await page.evaluate(()=>{const r=document.querySelector('.subtitles p').getBoundingClientRect(),l=document.createElement('div');l.className='world-labels';for(const [id,y] of [['kit',r.top-10],['oona',r.top-10],['bram',100]]){const e=document.createElement('div');e.dataset.soulId=id;e.textContent=id;e.style.cssText=`position:absolute;left:${r.left+60}px;top:${y}px;visibility:visible`;l.append(e);}document.querySelector('.world-viewport').append(l);window.__state({});});
 await page.waitForTimeout(200);assert.deepEqual(await plates(),['kit hidden','oona visible','bram visible']);
 await page.evaluate(()=>window.__card('talk'));const both=await look('talk');assert.deepEqual([both.lines,both.read,both.said],[0,2,2],'once, in the card; a screen reader is still told');assert.deepEqual(both.marks,before.marks,'the marks over the speakers stay');
 // the talk folded, or out of the card's view: subtitles again
 await page.click('.human-panel [aria-label="Collapse conversation"]');assert.equal((await look('folded')).lines,2,'folded away');
 await page.evaluate(()=>window.__card(false));assert.equal((await look('closed-again')).lines,2,'closed');
 // another talk than the card's stays a subtitle (on the phone Ada stands outside the picture)
 await page.evaluate(()=>{window.__still=false;window.__state({cameraMode:'broadcast',broadcastSoulId:'ada'});});await page.waitForTimeout(6000);assert.deepEqual(await plates(),['kit visible','oona visible','bram visible'],'said: the plate is back');
 if(name==='desktop'){await page.evaluate(()=>window.__card('talk'));await page.evaluate(()=>window.__say('ada','The bread is out of the oven.'));await page.waitForTimeout(700);
  assert.deepEqual((await read(page)).lines.map(l=>l.text.slice(0,4)),['Ada:'],'what others say stays');}
 await context.close();
};
// #11039: a phone on its side, Build open: no words half behind the bar or its tray, neither under the picture nor over a head
const sideways=async()=>{
 const {page,context}=await open({width:844,height:390}),seen=[];for(const i of [1,3]){await page.evaluate(([w,t])=>window.__say(w,t),LINES[i]);await page.waitForTimeout(500);}await page.evaluate(()=>{window.__still=true;window.__build('select');});
 for(const what of ['select','place']){if(what==='place')await page.click('[data-build-mode="place"]');await page.waitForTimeout(400);await page.screenshot({path:`${run}/sideways-${what}.png`});
  const at=await page.evaluate(()=>{const box=e=>{const r=e.getBoundingClientRect();return {x:r.left,y:r.top,right:r.right,bottom:r.bottom,text:e.textContent.slice(0,30)};};return {bar:box(document.querySelector('[data-build-bar]')),lines:[...document.querySelectorAll('.subtitles p')].map(box),bubbles:[...document.querySelectorAll('[data-speech-popup]')].filter(p=>!p.hidden).map(box)};});seen.push({what,...at});}
 summary.sideways=seen;for(const {what,bar,lines,bubbles} of seen){assert.ok(lines.length+bubbles.length>=2,what);for(const l of [...lines,...bubbles])assert.ok(!over(l,bar)&&l.y>=0,`${what}: "${l.text}" is behind the bar`);}await context.close();
};
// words of Souls who stand close together: none over another, two lines and four, with the Build tray and without; no line moves when the heads go apart
const apart=async([name,size])=>{
 const {page,context}=await open(size),lines=()=>page.evaluate(()=>[...document.querySelectorAll('.world-speech-bubble:has(>.dialogue-popup:not([hidden]))')].map(e=>{const r=e.getBoundingClientRect();return {x:r.left,y:r.top,right:r.right,bottom:r.bottom,up:Math.abs(parseFloat(e.style.marginTop||0)),text:e.textContent};}));
 const y=name==='sideways'?340:400,all=name==='sideways'?2:4;/* a phone, upright or on its side, has room for two */await page.evaluate(y=>{window.__state({cameraMode:'manual'});window.__heads({kit:[640,y],oona:[668,y-8],bram:[610,y-3],ada:[655,y-14]});},y);
 const seen={},bad=[],ok=(yes,what)=>{if(!yes)bad.push(what);},clear=async(what,n)=>{await page.waitForTimeout(700);const at=await lines(),bar=await page.evaluate(()=>{const r=document.querySelector('[data-build-bar]')?.getBoundingClientRect();return r?{x:r.left,y:r.top,right:r.right,bottom:r.bottom}:null;});await page.screenshot({path:`${run}/apart-${name}-${what}.png`});seen[what]=at.map(l=>[l.text,Math.round(l.y),l.up]);
  assert.equal(at.length,n,what);for(const [i,a] of at.entries()){for(const b of at.slice(0,i))ok(!over(a,b),`${name}, ${what}: "${a.text}" and "${b.text}" lie over each other`);if(bar)ok(!over(a,bar),`${name}, ${what}: "${a.text}" is behind the bar`);}return at;};
 const say=async(w,t)=>{await page.evaluate(([w,t])=>window.__say(w,t),[w,t]);await page.waitForTimeout(150);};
 // every picture: how many lie over another
 await page.evaluate(()=>{window.__over=0;const look=()=>{const l=[...document.querySelectorAll('.world-speech-bubble:has(>.dialogue-popup:not([hidden]))')].map(e=>e.getBoundingClientRect());l.forEach((a,i)=>l.slice(0,i).forEach(b=>{if(Math.min(a.right,b.right)-Math.max(a.left,b.left)>6&&Math.min(a.bottom,b.bottom)-Math.max(a.top,b.top)>6)window.__over++;}));requestAnimationFrame(look);};look();});
 await say('kit','All aboard, off we go!');assert.deepEqual((await clear('one',1)).map(l=>l.up),[0]);
 await say('oona','Wait for me.');ok((await clear('two',2)).filter(l=>!l.up).length===1,'two: the lowest stays on its head');
 await page.evaluate(()=>{window.__still=true;window.__build('place');});await clear('two-tray',2);await page.click('[data-build-close]');await clear('two-again',2);
 await say('bram','I am in, Kit.');await say('ada','Fresh bread!');ok((await clear('four',all)).filter(l=>!l.up).length===1,'four: the lowest stays on its head');{const n=await page.evaluate(()=>window.__over);ok(!n,`${name}: a line lay over another in ${n} pictures before it was placed`);}
 await page.evaluate(()=>window.__build('place'));await clear('four-tray',all);
 await page.click('[data-build-close]');
 summary.bad=[...summary.bad??[],...bad];if(process.env.SUBTITLES_PART!=='apart')assert.deepEqual(bad,[]);
 const before=(await lines()).map(l=>l.up);await page.evaluate(()=>{window.__still=false;window.__heads({kit:[640,400],oona:[900,392],bram:[380,397],ada:[200,386]});});await page.waitForTimeout(600);{const now=await lines();assert.ok(now.length>=2);assert.deepEqual(now.map(l=>l.up),before.slice(-now.length),'the heads go apart: no line moves on its head');}
 await page.waitForFunction(()=>!document.querySelector('.world-speech-bubble>.dialogue-popup:not([hidden])'),null,{timeout:20000});for(const [w,t] of [['kit','All aboard!'],['oona','Wait for me.'],['bram','I am in.']])await say(w,t);await page.waitForTimeout(700);assert.deepEqual((await lines()).map(l=>l.up),[0,0,0].slice(0,all),'new lines: each on its head');
 await page.evaluate(()=>window.__heads({kit:[640,400],oona:[668,392]}));await page.evaluate(()=>window.__state({cameraMode:'broadcast'}));await page.waitForTimeout(700);assert.equal(await page.evaluate(()=>[...document.querySelectorAll('.world-speech-bubble')].filter(e=>e.style.marginTop).length),0,'nothing with subtitles');
 (summary.apart??={})[name]=seen;await context.close();
};
// the same with four short lines and the buttons of two conversations: they stand beside the words that went up, with the tray and without, and go back when the words have ended
const button=async()=>{
 const {page,context}=await open({width:844,height:390}),button=()=>page.evaluate(()=>[...document.querySelectorAll('.conversation-marker')].map(e=>{const r=e.getBoundingClientRect();return {x:r.left,y:r.top,right:r.right,bottom:r.bottom};}));
 for(const [who,text] of [['basil','Any bread?'],['ada','Fresh bread!'],['kit','All aboard!'],['oona','Wait for me.'],['bram','I am in.']]){await page.evaluate(([w,t])=>window.__say(w,t),[who,text]);await page.waitForTimeout(400);}
 await page.evaluate(()=>{window.__still=true;window.__state({cameraMode:'manual',speechAnchors:['kit','oona','bram','ada','basil'].map((soulId,i)=>({soulId,x:390+i%3*30,y:165,visible:true,distance:9}))});});
 // the buttons themselves: round, their sign in the middle; on a touch screen New Soul shows its sign and no cut word
 const drawn=await page.evaluate(()=>{const off=(a,b)=>Math.max(Math.abs(a.left+a.right-b.left-b.right),Math.abs(a.top+a.bottom-b.top-b.bottom))/2,signs=[...document.querySelectorAll('.conversation-marker')].map(e=>({off:off(e.getBoundingClientRect(),e.querySelector('svg').getBoundingClientRect()),round:getComputedStyle(e).borderRadius,wide:e.offsetWidth,high:e.offsetHeight}));
  document.querySelector('.hud-left').insertAdjacentHTML('beforeend','<a class="bring-agent-open" href="#join"><svg viewBox="0 0 20 20"></svg><span>New Soul</span></a>');const a=document.querySelector('.bring-agent-open'),b=a.getBoundingClientRect(),t=a.querySelector('span'),w=t.getBoundingClientRect(),r={signs,newSoul:{wide:b.width,word:w.width,off:off(b,a.querySelector('svg').getBoundingClientRect())}};a.remove();return r;});
 (summary.button??={}).drawn=drawn;assert.equal(drawn.signs.length,2);for(const s of drawn.signs){assert.ok(s.off<=1,`the button's sign is ${s.off} px off its middle`);assert.equal(s.round,'50%');assert.equal(s.wide,s.high);}assert.ok(drawn.newSoul.word<=1&&drawn.newSoul.off<=1,'New Soul: '+JSON.stringify(drawn.newSoul));
 // a line goes with its card: how long a card stands without words to read
 await page.evaluate(()=>{window.__bare=0;let was=performance.now();const look=()=>{const now=performance.now();if([...document.querySelectorAll('.dialogue-popup:not([hidden])')].some(p=>{const card=+getComputedStyle(p.parentElement).opacity,words=+getComputedStyle(p).opacity*card;return p.classList.contains('fading')&&card>.25&&words<.15;}))window.__bare+=now-was;was=now;requestAnimationFrame(look);};look();});
 const beside=async what=>{await page.waitForTimeout(700);await page.screenshot({path:`${run}/sideways-button-${what}.png`});
  const bar=await page.evaluate(()=>document.querySelector('[data-build-bar]')?.getBoundingClientRect().top??innerHeight),up=(await page.evaluate(()=>[...document.querySelectorAll('.world-speech-bubble')].filter(e=>e.style.marginTop).map(e=>{const r=e.getBoundingClientRect();return {x:r.left,y:r.top,right:r.right,bottom:r.bottom,text:e.textContent};}))),both=await button();
  (summary.button??={})[what]={both,bar,up};assert.equal(both.length,2);assert.ok(up.length>=(what==='tray'?2:1),`${what}: ${up.length} lines went up`);for(const b of both){for(const w of up)assert.ok(w.bottom<=bar&&!over(w,b),`${what}: "${w.text}" is behind the button`);assert.ok(b.x>=0&&b.bottom<=bar,what+': the button is seen');}assert.ok(!over(...both),what+': nor one button behind the other');};
 await beside('closed');await page.evaluate(()=>window.__build('place'));await beside('tray');await page.click('[data-build-close]');await beside('closed-again');
 await page.evaluate(()=>{window.__still=false;});await page.waitForFunction(()=>!document.querySelector('.world-speech-bubble>.dialogue-popup:not([hidden])'),null,{timeout:20000});await page.waitForTimeout(600);assert.equal(await page.evaluate(()=>[...document.querySelectorAll('.conversation-marker')].filter(e=>e.style.marginLeft).length),0,'the words have ended: the buttons are back');{const bare=Math.round(await page.evaluate(()=>window.__bare));summary.button.bare=bare;assert.ok(bare<=100,`a card stood ${bare} ms without its words`);}
 // two lines wide apart, each on its head, one of them under the button: it goes aside as well
 await page.evaluate(()=>{window.__heads({kit:[637,255],bram:[1100,255]});window.__say('kit','All aboard!');window.__say('bram','I am in.');});await page.waitForTimeout(900);await page.screenshot({path:`${run}/sideways-button-apart.png`});
 const alone=await page.evaluate(()=>[...document.querySelectorAll('.world-speech-bubble:has(>.dialogue-popup:not([hidden]))')].map(e=>{const r=e.getBoundingClientRect();return {x:r.left,y:r.top,right:r.right,bottom:r.bottom,text:e.textContent,up:e.style.marginTop};})),there=await button();
 summary.button.apart={alone,there};assert.deepEqual(alone.map(w=>w.up),['','']);assert.ok(there.length>0);for(const b of there)for(const w of alone)assert.ok(!over(w,b),`apart: "${w.text}" is behind the button`);await context.close();
};
const WIDE=[['desktop',{width:1280,height:720}],['sideways',{width:844,height:390}]];
if(process.env.SUBTITLES_PART==='sideways'){await sideways();await button();}
else if(process.env.SUBTITLES_PART==='apart'){for(const s of WIDE)await apart(s);assert.deepEqual(summary.bad,[]);}
else if(process.env.SUBTITLES_PART){const part={build:overBuild,card:besideCard}[process.env.SUBTITLES_PART];for(const s of SIZES)await part(s);}
else await Promise.all([sideways(),button(),...WIDE.map(apart),...SIZES.map(overBuild),...SIZES.map(besideCard),...SIZES.map(async([name,size])=>{
 const {page,context}=await open(size),phone=name==='phone';
 await page.evaluate(([w,t])=>window.__say(w,t),LINES[1]);await page.waitForTimeout(700);const one=await read(page);
 assert.equal(one.lines.length,1);await page.screenshot({path:`${run}/${name}-one-speaker.png`});
 for(const i of [0,2,3]){await page.evaluate(([w,t])=>window.__say(w,t),LINES[i]);await page.waitForTimeout(350);}
 await page.waitForTimeout(400);const two=summary[name]=await read(page);await page.screenshot({path:`${run}/${name}-subtitles.png`});
 assert.deepEqual(two.lines.map(l=>l.text.split(' ')[0]),['Kit:','Bram:'],'the car alone, the newest below, the pairs beside it left out');
 assert.deepEqual(two.bubbles,[]);assert.deepEqual(two.marks,['bram','kit'],'a mark over each speaker that is shown, none over the others');assert.equal(two.dots,2);
 assert.ok(!over(two.lines[0],two.lines[1]),'no line over another');assert.notEqual(two.lines[0].colour,two.lines[1].colour);
 assert.equal(two.lines[0].y,one.lines[0].y,'the first line does not move when the second comes');
 assert.equal(two.wide,size.width,'no sideways scroll');for(const l of two.lines){assert.ok(l.rows<=(phone?2:1),l.rows+' rows');assert.ok(l.x>=0&&l.right<=size.width);assert.ok(parseFloat(l.size)>=17);if(two.chip)assert.ok(!over(l,two.chip),'clear of the chip');}
 // the menu: the choice is there, is used at once and survives a reload
 await page.click('[aria-label="Camera modes and help"]');await page.waitForTimeout(250);await page.screenshot({path:`${run}/${name}-menu.png`});
 assert.equal(await page.inputValue('.conversation-choice select'),'automatic');
 await page.selectOption('.conversation-choice select','bubbles');await page.keyboard.press('Escape');await page.waitForTimeout(400);
 const bubbles=summary[name+'Bubbles']=await read(page);await page.screenshot({path:`${run}/${name}-bubbles.png`});assert.equal(bubbles.lines.length,0);assert.ok(bubbles.bubbles.length>=2);assert.equal(bubbles.marks.length,0);
 await page.close();const again=(await open(size,context)).page;await talk(again);await again.waitForTimeout(300);
 const after=await read(again);assert.equal(after.lines.length,0,'still bubbles after a reload');assert.ok(after.bubbles.length>=2);
 await again.evaluate(()=>window.__card(true));await again.click('[aria-label="Camera modes and help"]');await again.selectOption('.conversation-choice select','off');await again.keyboard.press('Escape');await again.waitForTimeout(400);
 const off=await read(again);assert.deepEqual([off.lines.length,off.bubbles.length,off.dots],[0,0,0],'off: nothing');
 // not the marker over a talking group either, which the other choices keep
 await again.evaluate(()=>window.__state({speechAnchors:['kit','oona','bram'].map((soulId,i)=>({soulId,x:500+i*40,y:300,visible:true,distance:9}))}));await again.waitForTimeout(300);assert.equal((await read(again)).markers,0,'off: no marker');
 // automatic again: the free camera has bubbles
 await again.click('[aria-label="Camera modes and help"]');await again.selectOption('.conversation-choice select','automatic');await again.keyboard.press('Escape');await again.evaluate(()=>window.__say('oona','Look at that sky.'));await again.waitForTimeout(700);
 const card=await read(again);assert.equal(card.markers,0,'no marker over the talk that stands as subtitles');await again.evaluate(()=>window.__state({speechAnchors:[]}));assert.ok(card.lines.length>=1);for(const l of card.lines)assert.ok(!over(l,card.panel),'clear of an open card '+JSON.stringify([l,card.panel]));await again.screenshot({path:`${run}/${name}-card.png`});
 await again.evaluate(()=>window.__state({cameraMode:'manual'}));await again.waitForTimeout(400);const free=await read(again);assert.equal(free.lines.length,0);assert.ok(free.bubbles.length>=1,'the free camera has bubbles');
 // the marker over a talking group: none over the one whose words are the subtitles, nor in its pauses; the others keep theirs, and with bubbles all do
 const over2=()=>again.evaluate(()=>[...document.querySelectorAll('.conversation-marker')].map(m=>m.getAttribute('aria-label').replace(/^.*with /,'')).sort());
 await again.evaluate(()=>window.__state({speechAnchors:['kit','oona','bram','ada','basil'].map((soulId,i)=>({soulId,x:40+i*60,y:300,visible:true,distance:9}))}));await again.evaluate(()=>{window.__say('ada','More bread, anyone?');window.__say('basil','Two slices, please.');});await again.waitForTimeout(400);
 const all=await over2();assert.equal(all.length,2,'bubbles: '+all);await again.evaluate(()=>window.__state({cameraMode:'broadcast'}));await again.evaluate(()=>window.__say('bram','I can see the inn from here.'));
 for(let i=0,gone=0;i<24;i++){await again.waitForTimeout(300);const s=await read(again),m=await over2();if(!s.lines.length)gone++;assert.deepEqual(m,all.filter(x=>/Ada/.test(x)),`subtitles, look ${i}, ${s.lines.length} lines`);if(i===23)assert.ok(gone>3,'a pause was seen');}
 // a third speaker: the line that stays moves up, and at no moment is a line over another
 await again.evaluate(()=>{window.__boxes=[];const look=()=>{window.__boxes?.push([...document.querySelectorAll('.subtitles p')].map(p=>{const r=p.getBoundingClientRect();return {key:p.dataset.line,y:r.top,bottom:r.bottom};}));if(window.__boxes)requestAnimationFrame(look);};look();});
 for(const [w,t] of [['kit','Bram, is that the highway there?'],['bram','It is. Turn right at the sign, then keep to your lane until the old sets.'],['oona','Slow down a little, I want to see the mountains from here.']]){await again.evaluate(([w,t])=>window.__say(w,t),[w,t]);await again.waitForTimeout(900);}
 await again.waitForTimeout(4000);const boxes=await again.evaluate(()=>{const b=window.__boxes;window.__boxes=null;return b;}),pairs=boxes.filter(b=>b.length===2);
 const worst=Math.max(...pairs.map(([a,b])=>Math.min(a.bottom,b.bottom)-Math.max(a.y,b.y)));assert.ok(pairs.length>30&&worst<=1,`${pairs.length} looks at two lines, ${worst} px over each other`);
 const ways=new Map();for(const b of boxes)for(const l of b)ways.set(l.key,(ways.get(l.key)??new Set()).add(Math.round(l.y)));assert.ok(Math.max(...[...ways.values()].map(w=>w.size))>3,'it glides');
 await again.evaluate(()=>window.__state({speechAnchors:[]}));
 // long lines in parts: never more than two rows a speaker (one on a wide screen), no word lost, read out once and whole
 await again.evaluate(()=>window.__state({cameraMode:'broadcast'}));await again.waitForTimeout(6000);const parts={kit:[],oona:[]};
 await again.evaluate(t=>window.__say('kit',t),LONG);await again.waitForTimeout(400);await again.evaluate(t=>window.__say('oona',t),LONG);
 for(let i=0;i<130;i++){await again.waitForTimeout(250);const s=await read(again);if(!s.lines.length&&i>20)break;assert.ok(s.lines.length<=2);sameToEar(s);if(s.lines.length===2)assert.ok(!over(...s.lines));
  for(const l of s.lines){assert.ok(l.rows<=(phone?2:1),`${l.rows} rows: ${l.text}`);const [,w,t]=l.text.match(/^(\w+): (.*)$/),p=parts[w.toLowerCase()];if(p.at(-1)!==t)p.push(t);}
  if(i===14)await again.screenshot({path:`${run}/${name}-long.png`});}
 assert.equal(parts.kit.join(' '),LONG);assert.equal(parts.oona.join(' '),LONG);assert.deepEqual((await read(again)).read,[],'nothing is left for a screen reader once the picture is empty');
 summary[name+'Parts']=parts.kit;
 // a speaker outside the picture has an arrow on its side; looking back with no words held shows nothing, not an empty box
 // (who leaves it while the line stands has it once that has been so for 1.5 s, and not at once: the camera moves, and it would flicker)
 await again.evaluate(()=>{window.__say('oona','Kit, I am back here, wait!');window.__say('kit','Oona, I see you. Come along!');});await again.waitForFunction(()=>/Oona: Kit/.test(document.querySelector('.subtitles')?.textContent??''),null,{timeout:5000,polling:50});
 const arrowAfter=await again.evaluate(()=>new Promise(done=>{const from=performance.now(),look=()=>{const after=performance.now()-from;if(/Oona→/.test(document.querySelector('.subtitles')?.textContent??'')||after>6000)done(after);else setTimeout(look,30);};window.__away.add('oona');look();}));
 assert.ok(arrowAfter>=1400&&arrowAfter<=6000,`the arrow comes once she has been outside for 1.5 s: after ${Math.round(arrowAfter)} ms`);
 const arrow=await read(again);assert.match(arrow.lines[0].text,/^Oona→: Kit/);assert.equal(arrow.lines.find(l=>l.text.startsWith('Kit')).text.includes('→'),false);await again.screenshot({path:`${run}/${name}-outside.png`});
 assert.deepEqual((await again.evaluate(()=>window.__onAir()))?.speaking.map(s=>s.soulId),['oona','kit'],'what Broadcast can ask');
 // a private line: gone for the ear as for the eye when its speaker leaves the picture, when another person signs in, in another world
 const sealed=(id,seq)=>again.evaluate(([id,seq])=>{window.__edge({kind:'conversation.start',conversation:id,private:true,from:{soulId:'kit',name:'Kit'},invited:[{soulId:'bram',name:'Bram'}]});window.__edge({kind:'conversation.turn',conversation:id,turn:{seq,from:{soulId:'kit',name:'Kit'},text:'Meet me at nine.',tick:window.__tick(),at:Date.now()}});},[id,seq]);
 const words=async why=>{const s=await read(again);assert.ok(!JSON.stringify([s.lines,s.read]).includes('nine'),why);};
 for(const [i,[why,leave,back]] of [['out of the picture',()=>window.__away.add('kit'),()=>window.__away.delete('kit')],['another person',()=>window.__viewer('b'),()=>{}],['another person while the dock is away',()=>{window.__active(false);setTimeout(()=>window.__viewer('b'),150);setTimeout(()=>window.__active(true),300);},()=>{}],['another world',()=>window.__scope('w2'),()=>window.__scope('w')]].entries()){
  await again.waitForTimeout(8000);await again.evaluate(()=>window.__viewer('a'));await again.waitForTimeout(600);await sealed('p'+i,i);await again.waitForTimeout(500);const s=await read(again);assert.deepEqual(s.read,['Kit, privately: Meet me at nine.'],why);sameToEar(s);
  await again.evaluate(leave);await again.waitForTimeout(500);await words(why);await again.evaluate(back);await again.waitForTimeout(500);if(i<3)await words(why+', and it does not come back');}
 // looking back: at the time a line was said; from speed 4 on nothing, rather than a flicker
 await again.waitForTimeout(4500);await again.evaluate(()=>{window.__away.clear();window.__scope('w');window.__say('bram','What a morning this is.');window.__then=window.__tick();window.__state({presentation:'history'});});
 await again.waitForTimeout(400);assert.equal((await read(again)).lines.length,1,'a public line in the past');
 // paused there: Off and on again, a moment of loading, the dock away: the line is back each time
 await again.evaluate(()=>{window.__still=true;});for(const [why,x,y] of [['off',()=>window.__choose('off'),()=>window.__choose('automatic')],['loading',()=>window.__state({loading:true}),()=>window.__state({loading:false})],['away',()=>window.__active(false),()=>window.__active(true)]]){
  await again.evaluate(x);await again.waitForTimeout(300);assert.equal((await read(again)).lines.length,0,why);await again.evaluate(y);await again.waitForTimeout(500);assert.equal((await read(again)).lines.length,1,why+', and back');}
 await again.evaluate(()=>{window.__still=false;});
 for(const [speed,n] of [[4,0],[8,0]]){await again.evaluate(x=>{window.__speed(x);},speed);await again.waitForTimeout(400);const s=await read(again);assert.deepEqual([s.lines.length,s.read.length,s.marks.length],[n,n,n],'speed '+speed);}
 await again.evaluate(()=>window.__speed(1));
 await again.evaluate(()=>{window.__still=true;window.__at(300);});await again.waitForTimeout(500);
 const past=await read(again);assert.equal(past.lines.length+past.marks.length+past.bubbles.length+past.read.length,0);assert.equal(await again.evaluate(()=>document.querySelector('.subtitles').getClientRects().length),0,'no empty box');
 await context.close();
})]);
assert.deepEqual(errors,[]);writeFileSync(run+'/summary.json',JSON.stringify(summary,null,2));console.log(JSON.stringify({run,summary}));await browser.close();
