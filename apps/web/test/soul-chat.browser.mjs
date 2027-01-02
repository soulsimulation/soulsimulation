// Soul chat in a real browser (#12300): the page's own dialogue dock over a still ground (stub world, no server). It opens from the bar, people speak and
// come, a click on a name takes the camera there and it stays until "Back to automatic"; a speaker has one colour in the chat and in the subtitles. Then
// the page of a live stream: two standing lines and no button, key C, key B. Run from the repository's root: node apps/web/test/soul-chat.browser.mjs
import {createRequire} from 'node:module';
import {mkdirSync,existsSync} from 'node:fs';
import assert from 'node:assert/strict';
const root=process.cwd(),run=process.env.SOUL_CHAT_OUT??root+'/.e2e/runs/soul-chat-'+new Date().toISOString().replaceAll(':','-');mkdirSync(run,{recursive:true});
const require=createRequire(new URL('../../../apps/web/package.json',import.meta.url)),{build}=require('esbuild'),{chromium}=require('@playwright/test');
const entry=`import './start/styles.css';import './hud/world-chrome.css';import {useEffect,useRef,useState} from 'react';import {createRoot} from 'react-dom/client';
import {DialogueDock} from './speech/DialogueDock.tsx';import {ChatButtons} from './speech/SoulChat.tsx';import {headPlaces} from './speech/dialogue-speaking.ts';import {soulAvatars} from './souls/SoulAvatars.ts';import {onFollowSoulRequest} from './souls/follow-soul-request.ts';
const ALL={s_kit:'Kit',s_oona:'Oona',s_ada:'Ada'};let tick=20000,n=0;window.__sent=[];window.__faces=()=>[...soulAvatars.wanted].sort();window.__draw=(id,url)=>{soulAvatars.images.set(id,url);soulAvatars.events.dispatchEvent(new Event('change'));};
const near=(id,x)=>headPlaces.set(id,{p:[x*4,1.6,0],x,y:0,ahead:9,distance:9});near('s_kit',-.2);near('s_oona',.2);
function App(){const root=useRef(null),[edge,setEdge]=useState([]),[at,setAt]=useState(tick),[here,setHere]=useState(['s_kit','s_oona']),[camera,setCamera]=useState({cameraMode:'broadcast',soulId:null});
 useEffect(()=>{const t=setInterval(()=>{tick+=5;setAt(tick);},250);return()=>clearInterval(t);},[]);
 useEffect(()=>onFollowSoulRequest(id=>{window.__sent.push('follow '+id);setCamera({cameraMode:'follow',soulId:id});}),[]);
 window.__say=(who,text,to)=>setEdge(e=>[...e,{type:'edge',kind:'speech',tick,at:Date.now(),id:'l'+ ++n,from:{soulId:who,name:ALL[who]},channel:{kind:'earshot',radius:5},text,heardBy:[to]}]);
 window.__card=id=>setCamera({cameraMode:'follow',soulId:id});
 window.__leaves=id=>setHere(h=>h.filter(x=>x!==id));
 window.__comes=id=>{near(id,0);setHere(h=>[...h,id]);};
 const handle={setCameraMode:m=>{window.__sent.push(m);setCamera({cameraMode:m,soulId:null});},setManualNavigation(){},flyToPoint:()=>{window.__sent.push('place');return true;}};
 const state={shownTick:at,presentation:'live',selection:{soulId:camera.soulId,entityId:null},cameraMode:camera.cameraMode,broadcastSoulId:'s_kit',speechAnchors:here.map((soulId,i)=>({soulId,entityId:soulId,visible:true,distance:9,x:400+i*120,y:200})),playback:'live',loading:false,unavailableReason:null,inputScope:'viewport-pointer'};
 return <div ref={root} className="human-world"><div className="world-scene"><section className="world-viewer"><div className="world-viewport"/></section></div>
  <header className="world-hud slim"><ChatButtons/></header>
  <DialogueDock root={root} scope="w" edge={edge} talk={[]} state={state} active handle={handle} worldName="Test garden" nameOf={id=>ALL[id]??'someone'} souls={new Map(here.map(id=>[id,{name:ALL[id]}]))}
   here={()=>here.map(id=>({id,name:ALL[id],doing:'Standing',awake:true}))} poseOf={id=>here.includes(id)?[0,0,0]:null} entityOf={id=>id} bodies={()=>[]} stateOf={()=>null}/></div>;}
createRoot(document.getElementById('app')).render(<App/>);`;
const out=await build({absWorkingDir:root,stdin:{contents:entry,resolveDir:root+'/apps/web/src',loader:'tsx',sourcefile:'soul-chat-look.tsx'},bundle:true,format:'esm',platform:'browser',write:false,jsx:'automatic',loader:{'.css':'css','.wasm':'empty'},outdir:run+'/b',define:{'process.env.NODE_ENV':'"development"','import.meta.env':'{}'},logLevel:'error',external:['*.woff2','*.jpg','*.png','*.svg']});
const js=out.outputFiles.find(f=>f.path.endsWith('.js')).contents,css=out.outputFiles.filter(f=>f.path.endsWith('.css')).map(f=>Buffer.from(f.contents).toString()).join('\n');
if(existsSync(root+'/.e2e/browsers'))process.env.PLAYWRIGHT_BROWSERS_PATH=root+'/.e2e/browsers';
const browser=await chromium.launch({headless:true}),errors=[];
async function open(search){
 const context=await browser.newContext({viewport:{width:960,height:540}}),page=await context.newPage();page.on('pageerror',e=>errors.push(String(e)));
 await page.route('**/*',r=>{const u=new URL(r.request().url()).pathname;if(u==='/a.js')return r.fulfill({contentType:'text/javascript',body:Buffer.from(js)});if(u==='/a.css')return r.fulfill({contentType:'text/css',body:css+'\nhtml,body,#app,.human-world,.world-scene,.world-viewer,.world-viewport{margin:0;height:100%;overflow:hidden;background:#7c9a6a}'});
  if(u==='/')return r.fulfill({contentType:'text/html',body:'<!doctype html><meta charset=utf-8><link rel=stylesheet href=/a.css><div id=app></div><script type=module src=/a.js></script>'});return r.fulfill({status:404,body:''});});
 await page.goto('http://world.test/'+search);await page.waitForFunction(()=>!!window.__say);return page;
}
const colour=(page,at)=>page.locator(at).first().evaluate(e=>getComputedStyle(e).color),chat='.soul-chat',back=page=>page.getByRole('button',{name:'Back to automatic'}),last=page=>page.evaluate(()=>window.__sent.at(-1));
try{
 const page=await open('');assert.equal(await page.locator(chat).count(),0,'closed until somebody opens it');
 await page.getByRole('button',{name:'Soul chat',exact:true}).click();await page.locator(chat).waitFor();
 assert.match(await page.locator(chat).innerText(),/Test garden[\s\S]*Here now[\s\S]*Kit[\s\S]*Oona/);
 await page.evaluate(()=>window.__say('s_kit','The bread is out of the oven.','s_oona'));
 await page.getByText('The bread is out of the oven.').first().waitFor();await page.locator('.subtitles p').waitFor();
 assert.equal(await colour(page,'.chat-group h3 bdi'),await colour(page,'.subtitles b'),'one colour for a speaker, beside the picture and on it');
 const names=()=>page.locator('.chat-here bdi').evaluateAll(all=>Object.fromEntries(all.map(e=>[e.textContent,getComputedStyle(e).color]))),first=await names();
 // who is there as the page opens is no news; who comes later, and stays, is
 await page.evaluate(()=>{const now=Date.now;Date.now=()=>now()+16_000;window.__comes('s_ada');});await page.locator('.chat-came').waitFor({timeout:30_000});
 assert.match(await page.locator('.chat-came').innerText(),/Ada came to the world/);assert.equal(await page.locator('.chat-came').count(),1);
 await page.evaluate(()=>{window.__say('s_ada','Is there butter as well?','s_kit');window.__say('s_oona','There is, and honey.','s_ada');});await page.locator('.chat-group',{hasText:'and honey'}).waitFor();
 const later=await names();for(const n in first)assert.equal(later[n],first[n],n+' keeps the colour they had');assert.equal(new Set(Object.values(later)).size,3,'and nobody shares one');
 await page.screenshot({path:run+'/1-chat.png'});
 await page.locator('.chat-group h3 button').first().click();assert.equal(await last(page),'follow s_kit');
 await back(page).waitFor();await page.waitForTimeout(1500);assert.equal(await last(page),'follow s_kit','it stays there');
 await back(page).click();assert.equal(await last(page),'broadcast');assert.equal(await back(page).count(),0);
 // a face for each speaker, not for what is done; without a world to draw it, the first letter
 assert.deepEqual(await page.locator('.chat-face').allInnerTexts(),['K','A','O']);assert.equal(await page.locator('.chat-came .chat-face').count(),0);
 await page.evaluate(()=>{window.__say('s_kit','Then sit down, all of you.','s_oona');});await page.locator('.chat-face').nth(3).waitFor();
 assert.deepEqual(await page.evaluate(()=>window.__faces()),[['s_ada',1],['s_kit',1],['s_oona',1]],'the world is asked for one face a Soul, not one a line');
 await page.evaluate(()=>window.__draw('s_kit','data:image/gif;base64,R0lGODlhAQABAAAAACwAAAAAAQABAAA='));await page.locator('.chat-face img').nth(1).waitFor();assert.equal(await page.locator('.chat-face img').count(),2,'in each of their lines');
 // who chose another Soul by its card stays there; who leaves the world holds the camera no longer
 const ada=async()=>{await page.getByRole('button',{name:'Follow Ada'}).first().click();await back(page).waitFor();await page.waitForTimeout(2200);};
 await ada();await page.evaluate(()=>window.__card('s_kit'));await back(page).waitFor({state:'detached'});assert.equal(await last(page),'follow s_ada','and nothing moved the camera');
 await ada();await page.evaluate(()=>window.__leaves('s_ada'));await back(page).waitFor({state:'detached',timeout:15_000});assert.equal(await last(page),'broadcast');
 await page.getByRole('button',{name:'Close Soul chat'}).first().click();assert.equal(await page.locator(chat).count(),0);
 assert.deepEqual(await page.evaluate(()=>window.__faces()),[],'and for none with the chat closed');await page.context().close();
 // on air: the picture, its subtitles and the two standing lines
 const air=await open('?onair=1');const lines=air.locator('.on-air-lines');await lines.waitFor();
 assert.match(await lines.innerText(),/^Live\s+\d+:\d\d [AP]M [\s\S]*To join this world with your agent, prompt this:\s+Go to soul\.game and create a Soul in the world Test garden$/);
 assert.equal(await air.locator('button:visible').count(),0,'no button');assert.equal(await air.locator(chat).count(),0);
 await air.evaluate(()=>window.__say('s_oona','Up to the highway first, then the inn, and then we drive back along the shore before the sun is down.','s_kit'));
 const said=air.locator('.subtitles p');await said.waitFor();
 const apart=async what=>{const a=await lines.boundingBox(),b=await said.boundingBox(),size=await said.evaluate(e=>parseFloat(getComputedStyle(e).fontSize)*1.28);assert.ok(a.y+a.height<b.y,what+': the lines and the subtitles are apart');assert.ok(b.height<=size*2+2,what+': two rows at most');assert.ok(a.x>=0&&a.x+a.width<=960);};
 await apart('alone');await air.keyboard.press('c');await air.locator(chat).waitFor();await apart('beside the chat');await air.screenshot({path:run+'/2-on-air.png'});
 await air.locator('.chat-group h3 button').first().click();assert.equal(await last(air),'follow s_oona');await back(air).waitFor();
 await air.keyboard.press('b');assert.equal(await last(air),'broadcast');assert.equal(await back(air).count(),0);
 await air.keyboard.press('c');assert.equal(await air.locator(chat).count(),0);
 assert.deepEqual(errors,[]);console.log('ok',run);
}finally{await browser.close();}
