// #10946: Broadcast's scene line in a real browser: the page's own line, list, camera menu, help and chip over a still picture
// (stub world, no server; the scenes are told to it as Broadcast tells them). Run from the repository's root:
// node apps/web/test/scene-line.browser.mjs   (SCENES_BACK=<folder of pictures> puts them behind, for a look)
import {createRequire} from 'node:module';
import {mkdirSync,writeFileSync,existsSync,readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const root=process.cwd(),run=process.env.SCENES_OUT??root+'/.e2e/runs/scene-line-'+new Date().toISOString().replaceAll(':','-');mkdirSync(run,{recursive:true});
const require=createRequire(new URL('../../../apps/web/package.json',import.meta.url)),{build}=require('esbuild'),{chromium}=require('@playwright/test');
const back=(name)=>{const f=`${process.env.SCENES_BACK}/${name}.jpeg`;return process.env.SCENES_BACK&&existsSync(f)?`url(data:image/jpeg;base64,${readFileSync(f).toString('base64')})`:'linear-gradient(#cfe4f5 45%,#d8cfa8 45%)';};
const entry=`import './start/styles.css';import './hud/world-chrome.css';import {createRoot} from 'react-dom/client';import {useRef,useState,useEffect} from 'react';
import {ViewerFrame,useViewerInsets} from './hud/ViewerFrame.tsx';import {SoulChip} from './souls/SoulChip.tsx';import {HudMenu} from './hud/HudMenu.tsx';import {channels} from './camera/scene-channels.ts';import {onSceneKeys} from './camera/scene-press.ts';import {setBuildClicks} from './v2-engine/creator-build.ts';
window.__channels=channels;window.__build=setBuildClicks;window.__taken=[];addEventListener('keydown',e=>{if(/^Arrow|^Key/.test(e.code))window.__taken.push(e.code);});
window.__scenes=(list,lit)=>{window.__live=list.map((s,i)=>({id:String(s[4]??i+1),name:s[0],detail:s[1],mine:!!s[2],idle:!!s[3],ended:false}));window.__lit=lit??window.__live[0]?.id??null;channels.hear(window.__live,window.__lit);};
setInterval(()=>{if(window.__live)channels.hear(window.__live,window.__lit);},200);
function App(){const frame=useRef(null),[more,setMore]=useState({cameraMode:'broadcast',broadcastSoulId:'a'}),[camera,setCamera]=useState(null),[status,setStatus]=useState(null),[x,setX]=useState({}),[help,setHelp]=useState(false);
 window.__state=y=>setMore(m=>({...m,...y}));window.__show=y=>setX(m=>({...m,...y}));
 const mode=m=>setMore(s=>({...s,cameraMode:m})),handle={setCameraMode:mode,setManualNavigation:()=>mode('manual')};window.__mode=mode;
 const state={shownTick:20000,presentation:'live',selection:{soulId:null,entityId:null},speechAnchors:[],playback:'live',loading:false,unavailableReason:null,inputScope:'viewport-pointer',...more};
 useViewerInsets(frame,false,JSON.stringify(x));
 return <div ref={frame} className="human-world"><div className="world-scene"><div className="world-viewport" style={{position:'absolute',inset:0,overflow:'hidden'}}><canvas id="back" tabIndex={-1} style={{position:'absolute',inset:0,width:'100%',height:'100%',touchAction:'none'}}/></div></div>
  <ViewerFrame handle={handle} state={state} dt={0.05} navigationOpen={help} onNavigationChange={setHelp} worldName="Test" slots={{status,camera}} initial={null}/>
  <header className="world-hud slim"><div className="hud-left">{x.phoneMenu&&<HudMenu/>}<span className="hud-mark" style={{width:38,height:38,borderRadius:'50%',background:'#000'}}/><div className="hud-status" ref={setStatus}/><div className="hud-camera-row"><div className="hud-camera-slot" ref={setCamera}/></div>{(x.owner??[]).map(t=><button key={t} className="hud-camera" style={{width:'auto',padding:'0 14px',borderRadius:20}}>{t}</button>)}</div></header>
  {x.dock&&<section className="dialogue-dock open contextual" style={{top:'calc(var(--app-hud-bottom,50px) + 10px)',left:16,width:340,position:'absolute',padding:14,maxHeight:300}}><b>Cass, Bo</b><p>You're fashionably timed for the bread!</p></section>}
  {x.subs&&<div id="subs">{['<b style="color:#90be6d">Cass</b> Dov, you are not late at all, we are glad you are here.','<b style="color:#4cc9f0">Bo</b> You are fashionably timed for the bread!'].map(t=><p key={t} dangerouslySetInnerHTML={{__html:t}}/>)}</div>}
  {x.slider&&<input id="slider" type="range" style={{position:'absolute',bottom:4,left:4}}/>}{x.field&&<input id="field" style={{position:'absolute',bottom:4,left:4}}/>}
  {x.chip&&<SoulChip kind="broadcast" name={x.chip} follow={()=>{}}/>}</div>;}
createRoot(document.getElementById('app')).render(<App/>);`;
const out=await build({absWorkingDir:root,stdin:{contents:entry,resolveDir:root+'/apps/web/src',loader:'tsx',sourcefile:'scene-line-look.tsx'},bundle:true,format:'esm',platform:'browser',write:false,jsx:'automatic',loader:{'.css':'css','.wasm':'empty'},outdir:run+'/b',define:{'process.env.NODE_ENV':'"development"','import.meta.env':'{}'},external:['node:*'],logLevel:'error'});
const js=out.outputFiles.find(f=>f.path.endsWith('.js')).contents,css=out.outputFiles.filter(f=>f.path.endsWith('.css')).map(f=>Buffer.from(f.contents).toString()).join('\n');
if(existsSync(root+'/.e2e/browsers'))process.env.PLAYWRIGHT_BROWSERS_PATH=root+'/.e2e/browsers';
const browser=await chromium.launch({headless:true}),errors=[];
const FIVE=[['Chess table','Ada, Basil and Dion'],['Supper table','Talking · Bo, Cass and Mira'],['Taking down a rack','Kit, Oona, Bram and Finn'],['Juno and Otis talking','By the oak',1],['Wren, standing','On the lawn',0,1]];
const TWELVE=[['Dance at the lake pavilion','Ravi, Tamsin and 5 others'],['Carrying the ridge beam for the workshop','Kit, Oona, Bram and Finn'],['Supper table','Talking · Bo, Cass and Mira'],['Balloon ride','Lena and Hugo'],['Juno and Otis talking','By the oak',1],['Chess table','Ada, Basil and Dion'],['Story circle','Pia, Noor, Sam and 2 others'],['Marguerite painting','Greenhouse of the northern gardens'],['Eli running','Round the lake'],['Wren, standing','On the lawn',0,1],['Cleo, sitting','North bench',0,1],['Theo, standing','At the gate',0,1]];
const THIRTY=[...TWELVE,...Array.from({length:18},(_,i)=>[`Soul ${String.fromCharCode(65+i)}lo, standing`,'On the lawn',0,1])];
async function open(size,{dark=false,hinted=true,still=false}={}){
 const phone=size.width<=700,c=await browser.newContext({viewport:size,hasTouch:phone,isMobile:phone,deviceScaleFactor:phone?2:1,colorScheme:dark?'dark':'light',reducedMotion:still?'reduce':'no-preference'}),page=await c.newPage();page.on('pageerror',e=>errors.push(String(e)));
 if(hinted)await page.addInitScript(()=>{try{localStorage.setItem('souls:scenes-hint','1');}catch{}});
 await page.route('**/*',r=>{const u=r.request().url();if(u.endsWith('/a.js'))return r.fulfill({contentType:'text/javascript',body:Buffer.from(js)});if(u.endsWith('/a.css'))return r.fulfill({contentType:'text/css',body:css+'\nhtml,body,#app,.human-world,.world-scene{margin:0;height:100%;overflow:hidden}#back{background-size:cover;background-position:center}#subs{position:absolute;left:50%;transform:translateX(-50%);bottom:28px;width:max-content;max-width:min(680px,calc(100% - 16px));box-sizing:border-box;padding:8px 14px 9px;border-radius:10px;background:rgba(16,18,16,.8);color:#f4f4ee;font:17px/1.4 system-ui}#subs p{margin:0}@media(max-width:700px){#subs{bottom:86px;font-size:16px}}'});
  if(u.endsWith('/'))return r.fulfill({contentType:'text/html',body:`<!doctype html><html data-ui="${dark?'dark':'light'}"><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><link rel=stylesheet href=/a.css><div id=app></div><script type=module src=/a.js></script>`});return r.fulfill({status:404,body:''});});
 await page.goto('http://world.test/');await page.waitForFunction(()=>!!window.__show&&!!document.querySelector('.camera-split'));
 if(phone)await page.evaluate(()=>window.__show({phoneMenu:true,chip:'Ada'}));
 await picture(page,'chess');await scenes(page,FIVE,'1');await page.waitForSelector('.scene-row',{timeout:20000});return page;
}
const picture=(page,name)=>page.evaluate(b=>{document.getElementById('back').style.backgroundImage=b;},back(name+(page.viewportSize().width<=700?'_p':'_d')));
const scenes=(page,list,lit)=>page.evaluate(([l,x])=>window.__scenes(l,x),[list,lit]);
const read=page=>page.evaluate(()=>{const box=e=>{if(!e||!e.getClientRects().length)return null;const r=e.getBoundingClientRect();return {x:r.left,y:r.top,right:r.right,bottom:r.bottom,h:r.height};},q=s=>document.querySelector(s),t=e=>e?.textContent??null;
 return {label:t(q('.scene-label')),count:t(q('.scene-count')),auto:t(q('.scene-auto')),line:box(q('.scene-row')),pill:box(q('.scene-pill')),list:box(q('.scene-list')),chip:box(q('.soul-chip')),camera:box(q('.camera-split')),hud:box(q('.world-hud')),dock:box(q('.dialogue-dock')),nobody:t(q('.scene-nobody')),hint:t(q('.scene-hint')),
  rows:[...document.querySelectorAll('.scene-list li button')].map(b=>({text:b.querySelector('.scene-what').textContent,lit:b.getAttribute('aria-current')==='true',off:b.disabled,yours:!!b.querySelector('.scene-yours')})),told:[...document.querySelectorAll('.scene-told')].map(e=>e.textContent).join(''),
  arrows:[...document.querySelectorAll('.scene-arrow')].map(b=>({say:b.getAttribute('aria-label'),off:b.disabled,h:b.getBoundingClientRect().height})),focus:document.activeElement?.className+'|'+document.activeElement?.textContent,wide:document.documentElement.scrollWidth,seen:q('.scene-line')?getComputedStyle(q('.scene-line')).visibility:null,taken:window.__taken.length,mode:q('.camera-split').dataset.camera};});
const shot=(page,name)=>page.screenshot({path:`${run}/${name}.png`}),key=(page,k)=>page.keyboard.press(k),wait=(page,ms)=>page.waitForTimeout(ms);
/** A sideways flick over the picture, as a finger makes it. */
const swipe=async(page,dx,ms=120,dy=0,at=[195,420])=>{const c=await page.context().newCDPSession(page),t0=Date.now()/1000,send=(type,i)=>c.send('Input.dispatchTouchEvent',{type,timestamp:t0+ms/1000*i/4,touchPoints:type==='touchEnd'?[]:[{x:at[0]+dx*i/4,y:at[1]+dy*i/4}]});await send('touchStart',0);for(let i=1;i<=4;i++)await send('touchMove',i);await send('touchEnd',4);};
/** A tap on the name. Chromium makes no click of a tap that begins within some 0.3 s of a flick (its own guard); a person takes longer. */
const tapName=async page=>{await wait(page,600);await page.tap('.scene-name');};
const SIZE={desktop:{width:1280,height:720},phone:{width:390,height:844}},summary={},only=process.env.SCENES_ONLY;
// (side by side, each in a window of its own: most of it is waiting for the line's own clocks)
const looks=Promise.all(['desktop','phone'].flatMap(name=>[false,true].map(dark=>[name,dark])).map(async([name,dark])=>{
 const page=await open(SIZE[name],{dark}),phone=name==='phone',tag=`${name}${dark?'-dark':''}`,go=()=>phone?swipe(page,-140):key(page,'ArrowRight');
 // Broadcast chooses: how many scenes there are
 await scenes(page,FIVE,'1');await wait(page,300);let s=await read(page);await shot(page,tag+'-1-automatic');
 assert.equal(s.label,'5 scenes');assert.equal(s.auto,null);assert.equal(s.list,null);assert.equal(s.wide,SIZE[name].width);
 if(!phone){assert.ok(Math.abs(s.line.x-s.camera.x)<1,'under the camera button');assert.equal(s.line.y,s.hud.bottom+8);}else assert.ok(s.line.x>=52&&s.line.right<=390);
 for(const a of s.arrows)assert.ok(a.h>=(phone?42:36));assert.equal(s.pill.h,phone?44:38);assert.equal(s.arrows[1].say,'Next scene: Supper table');
 // one press: the next scene, and stay; the list for a moment
 await go();await picture(page,phone?'supper2':'supper1');await wait(page,250);s=await read(page);assert.equal(s.label,'Supper table');assert.equal(s.count,'2 of 5');assert.equal(s.mode,'broadcast','the camera stays Broadcast\'s');assert.equal(s.auto,phone?'Automatic':'Back to automatic');
 if(phone){assert.equal(s.list,null,'a swipe changes only the line');await tapName(page);await wait(page,250);s=await read(page);}else assert.equal(s.taken,0,'no camera hears the key');
 assert.equal(s.rows.length,5);assert.deepEqual(s.rows.filter(r=>r.lit).map(r=>r.text),['Supper table']);assert.ok(s.rows[3].yours);await shot(page,tag+'-2-list');
 if(phone){await page.touchscreen.tap(195,700);await wait(page,200);}else await wait(page,3300);
 s=await read(page);assert.equal(s.list,null,'the list is gone');assert.equal(s.label,'Supper table','and one stays');assert.match(s.told,/^Supper table, scene 2 of 5\. Talking\. Bo, Cass and Mira\.$/);
 await page.evaluate(()=>window.__show({subs:true}));await picture(page,phone?'supper3':'supper2');await wait(page,200);await shot(page,tag+'-3-staying');await page.evaluate(()=>window.__show({subs:false}));
 if(only==='three'){await page.context().close();return;}
 // it ends: said once, a count back, then automatic
 await picture(page,'empty');await scenes(page,FIVE.filter((_,i)=>i!==1).map((x,i)=>[...x.slice(0,2),x[2]??0,x[3]??0,[1,3,4,5][i]]),'2');await wait(page,2300);s=await read(page);await shot(page,tag+'-4-ended');
 assert.equal(s.label,'Supper table');assert.equal(s.count,'has ended');assert.match(s.auto,/ in [56] s$/);assert.match(s.told,/^Supper table has ended\. Back to automatic in 8 seconds\.$/);
 await wait(page,6600);s=await read(page);assert.equal(s.label,'4 scenes','automatic again');
 // one scene, twelve, thirty, nobody
 await picture(page,'chess');await scenes(page,FIVE.slice(0,1),'1');await wait(page,250);assert.equal((await read(page)).line,null,'no line for one scene');await go();await wait(page,250);s=await read(page);assert.equal(s.count,'the only scene');assert.equal(s.list,null,'nothing to choose from');assert.ok(s.arrows.every(a=>a.off));await shot(page,tag+'-6-one');
 await wait(page,500);assert.match((await read(page)).told,/the only scene/);await page.click('.scene-auto');await wait(page,700);assert.equal((await read(page)).told,'Broadcast chooses the scenes again','the way back is said');await scenes(page,TWELVE,'2');await wait(page,200);await go();await wait(page,100);if(phone)await tapName(page);await wait(page,300);s=await read(page);assert.equal(s.rows.length,12);await shot(page,tag+'-5-twelve');assert.ok(s.list.bottom<SIZE[name].height-(phone?100:0));
 await scenes(page,THIRTY,'2');await wait(page,250);s=await read(page);assert.equal(s.rows.length,30);assert.ok(s.list.bottom<SIZE[name].height);
 if(!phone)await page.keyboard.press('ArrowLeft');else{await page.touchscreen.tap(195,800);await swipe(page,140);}await wait(page,250);s=await read(page);assert.equal(s.label,TWELVE[1][0]);assert.ok(s.line.right<=SIZE[name].width-7,'a long name leaves the button in the picture '+JSON.stringify(s.line));await shot(page,tag+'-7-long');
 await page.click('.scene-auto');await scenes(page,[],null);await wait(page,3400);await go();await wait(page,250);s=await read(page);assert.equal(s.nobody,'Nobody is here right now');await shot(page,tag+'-8-nobody');await wait(page,3100);assert.equal((await read(page)).nobody,null);
 summary[tag]=s.told;await page.context().close();
}));
if(!only){
 // the keys: only where they are Broadcast's
 const page=await open(SIZE.desktop);await scenes(page,FIVE,'1');await wait(page,200);const at=async()=>(await read(page)).label,press=async k=>{await key(page,k);await wait(page,80);return at();};
 assert.equal(await press('ArrowUp'),'5 scenes');assert.equal((await read(page)).taken,1,'up is the camera\'s');
 for(const [what,on,off] of [['a text field',{field:true},{field:false}],['a slider',{slider:true},{slider:false}]]){await page.evaluate(x=>window.__show(x),on);await page.focus('#'+Object.keys(on)[0]);assert.equal(await press('ArrowRight'),'5 scenes',what);await page.evaluate(()=>document.activeElement.blur());await page.evaluate(x=>window.__show(x),off);}
 await page.evaluate(()=>window.__build(true));assert.equal(await press('ArrowRight'),'5 scenes','Build');await page.evaluate(()=>window.__build(false));
 await page.click('[aria-label="Camera modes and help"]');await wait(page,150);assert.equal(await press('ArrowRight'),'5 scenes','the camera menu');assert.equal((await read(page)).seen,'hidden','the menu is over the line');await key(page,'Escape');
 await key(page,'Shift+ArrowRight');assert.equal(await at(),'5 scenes');await page.evaluate(()=>window.__mode('manual'));await wait(page,100);const n=(await read(page)).taken;await key(page,'ArrowRight');assert.equal((await read(page)).taken,n+1,'the free camera has its arrows');assert.equal((await read(page)).line,null);await page.evaluate(()=>window.__mode('broadcast'));await scenes(page,FIVE,'1');await wait(page,100);
 await page.evaluate(()=>document.activeElement?.blur());assert.equal(await press('ArrowLeft'),'Wren, standing');assert.equal(await press('ArrowRight'),'Chess table');
 // Broadcast in the camera menu is a way back too
 await wait(page,3200);await page.click('[aria-label="Camera modes and help"]');await page.click('.navbar-popover:not([hidden]) button:has-text("Broadcast")');await wait(page,150);assert.equal(await at(),'5 scenes');
 // the list by hand: the focus goes in, up and down move, Enter goes there, Escape gives it back
 await page.focus('.scene-name');await key(page,'Enter');await wait(page,150);assert.match((await read(page)).focus,/Chess table/);await key(page,'ArrowDown');await key(page,'ArrowDown');assert.match((await read(page)).focus,/Taking down a rack/);await key(page,'Enter');await wait(page,150);let s=await read(page);assert.equal(s.label,'Taking down a rack');assert.equal(s.list,null);assert.match(s.focus,/^scene-name/);
 await key(page,'Enter');await wait(page,150);await key(page,'Escape');await wait(page,100);s=await read(page);assert.equal(s.list,null);assert.match(s.focus,/^scene-name/);
 // the pointer on the list keeps it open; W takes the camera
 await key(page,'ArrowRight');await wait(page,150);await page.hover('.scene-list li:nth-child(2) button');await wait(page,3500);assert.ok((await read(page)).list,'looked at');await page.mouse.move(900,600);await wait(page,3400);assert.equal((await read(page)).list,null);
 // a bar in two rows, and the conversation panel
 await page.setViewportSize({width:760,height:700});await page.evaluate(()=>window.__show({owner:['My Souls','God mode','Shared worlds','New Soul','Explore the world'],dock:true}));await wait(page,300);s=await read(page);assert.ok(s.hud.h>60,'the bar wraps');assert.ok(s.line.y>=s.hud.bottom,'under both rows');assert.ok(s.line.right<=760);assert.ok(s.dock.y>=s.line.bottom,'the panel begins under the line '+JSON.stringify([s.dock,s.line]));await shot(page,'desktop-9-wrapped');
 await page.click('[aria-label="Camera modes and help"]');await page.click('.navbar-popover:not([hidden]) button:has-text("Camera controls")');await wait(page,250);await shot(page,'desktop-10-help');assert.ok(await page.evaluate(()=>/the scene before · the next scene/.test(document.querySelector('.camera-help').textContent)));await page.context().close();
 // a phone: a slow drag and an upright one stay the camera's, a quick flick does not reach it
 const p=await open(SIZE.phone);await scenes(p,FIVE,'1');await wait(p,200);await p.evaluate(()=>{window.__moves=0;document.getElementById('back').addEventListener('pointermove',()=>window.__moves++);});
 await swipe(p,-140);assert.equal(await p.evaluate(()=>window.__moves),0);assert.equal((await read(p)).label,'Supper table');await swipe(p,-140,900);assert.ok(await p.evaluate(()=>window.__moves)>0);assert.equal((await read(p)).label,'Supper table');await p.evaluate(()=>{window.__moves=0;});await swipe(p,10,120,160);assert.ok(await p.evaluate(()=>window.__moves)>0);assert.equal((await read(p)).label,'Supper table');
 // a drag to the right over the open list is not the browser's way back: the page is the same one, its list still there
 await tapName(p);await wait(p,250);const open_=(await read(p)).list;assert.ok(open_);await swipe(p,150,200,0,[open_.x+40,open_.y+60]);await wait(p,300);assert.ok(await p.evaluate(()=>window.__moves>=0));assert.ok((await read(p)).list);assert.deepEqual(await p.evaluate(()=>['.scene-row','.scene-list','.scene-list ul'].map(s=>getComputedStyle(document.querySelector(s)).touchAction)),['pan-y','pan-y','pan-y']);await p.touchscreen.tap(195,700);await wait(p,200);
 await p.evaluate(()=>window.__mode('follow'));await wait(p,100);await p.evaluate(()=>{window.__moves=0;});await swipe(p,-140);assert.ok(await p.evaluate(()=>window.__moves)>0,'in Follow a flick is Follow\'s');await p.context().close();
 // the newcomer's hint, once; no slide where motion is reduced
 for(const name of ['desktop','phone']){const h=await open(SIZE[name],{hinted:false,still:true});await scenes(h,FIVE,'1');await wait(h,2400);const a=await read(h);assert.match(a.hint,name==='phone'?/^Swipe sideways/:/press ← → to choose/);await shot(h,name+'-1b-newcomer');await h.reload();await h.waitForFunction(()=>!!window.__show);await scenes(h,FIVE,'1');await h.waitForSelector('.scene-row',{timeout:20000});await wait(h,2600);assert.equal((await read(h)).hint,null,'once');assert.equal(await h.evaluate(()=>getComputedStyle(document.querySelector('.scene-label')).animationName),'none');await h.context().close();}
}
await looks;assert.deepEqual(errors,[]);writeFileSync(run+'/summary.json',JSON.stringify(summary,null,2));console.log(JSON.stringify({run,summary}));await browser.close();
