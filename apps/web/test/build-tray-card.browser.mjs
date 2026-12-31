// #11117: on a phone the card of the Soul in view steps aside for Build's tray, and comes back as it was. The page's own Build
// bar and styles over a still ground (stub world, no server). Run from the repository's root:
// node apps/web/test/build-tray-card.browser.mjs [--out <folder>]
import {createRequire} from 'node:module';
import {existsSync,mkdirSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const root=process.cwd(),i=process.argv.indexOf('--out'),run=i>0?process.argv[i+1]:root+'/.e2e/runs/build-tray-card';mkdirSync(run,{recursive:true});
const require=createRequire(new URL('../../../apps/web/package.json',import.meta.url)),{build}=require('esbuild'),{chromium}=require('@playwright/test');
const entry=`import './start/styles.css';import './hud/world-chrome.css';import './places/Explore.css';import './god-ui/god-panel.css';import './souls/SoulCard.css';import {BuildBar} from './god-ui/BuildBar.tsx';import {setBuildNodes} from './v2-engine/creator-build.ts';import {createRoot} from 'react-dom/client';import {useState} from 'react';
const KINDS='park bench,camp stove,lantern,pine tree,water tank,picnic table,tent,canoe,signpost,wheelbarrow'.split(',').flatMap(k=>['small','old','red','tall'].map(a=>'eden:'+(a+' '+k).replaceAll(' ','_')+'@1'));
setBuildNodes(()=>new Map(KINDS.map((defines,i)=>['k'+i,{id:'k'+i,kind:'souls:kind@1',parent:null,defines}])));const creator=Promise.resolve({entries:async()=>[]});
function App(){const [mode,setMode]=useState(null);window.__build=setMode;
 return <div className="human-world" style={{'--app-hud-bottom':'50px'}}><div className="world-scene"><section className="wide world-viewer" style={{height:'100%',position:'relative'}}><div className="world-viewport" style={{position:'absolute',inset:0}}/>{mode&&<BuildBar creator={creator} start={mode} onClose={()=>setMode(null)}/>}</section></div>
  <aside id="soul-panel" className="human-panel"><button className="panel-close" aria-label="Close panel">×</button><div className="soul-card"><div className="soul-card-head"><h1>Wren</h1></div>{Array.from({length:30},(_,n)=><p key={n}>Line {n+1} of what Wren has done today.</p>)}</div></aside><div className="soul-chip" data-follow-chip=""><div className="soul-chip-text"><span className="soul-chip-name">Wren</span></div><button className="soul-chip-action">Follow</button></div></div>;}
createRoot(document.getElementById('app')).render(<App/>);`;
const out=await build({absWorkingDir:root,stdin:{contents:entry,resolveDir:root+'/apps/web/src',loader:'tsx',sourcefile:'build-tray-card.tsx'},bundle:true,format:'esm',platform:'browser',write:false,jsx:'automatic',loader:{'.css':'css','.wasm':'empty'},outdir:run+'/b',define:{'process.env.NODE_ENV':'"development"','import.meta.env':'{}'},logLevel:'error',external:['*.woff2','*.jpg','*.png','*.svg']});
const js=Buffer.from(out.outputFiles.find(f=>f.path.endsWith('.js')).contents),css=out.outputFiles.filter(f=>f.path.endsWith('.css')).map(f=>Buffer.from(f.contents).toString()).join('\n')+'\nhtml,body,#app,.human-world,.world-scene{margin:0;height:100%;overflow:hidden}.world-viewport{background:linear-gradient(#cfe4f5 45%,#d9b27a 45%)}';
if(existsSync(root+'/.e2e/browsers'))process.env.PLAYWRIGHT_BROWSERS_PATH=root+'/.e2e/browsers';
const browser=await chromium.launch({headless:true}),errors=[],summary={};
const card=page=>page.evaluate(()=>{const e=document.querySelector('#soul-panel'),r=e.getBoundingClientRect();return {x:r.left,y:r.top,w:r.width,h:r.height,scrolled:e.scrollTop};});
/** The bar whole on the screen, and each thing in it that is pressed there under the finger. */
const tray=page=>page.evaluate(()=>{const bar=document.querySelector('[data-build-bar]'),r=bar.getBoundingClientRect(),list=bar.querySelector('[data-build-kinds]')?.getBoundingClientRect(),covered=[];let n=0;
 for(const e of bar.querySelectorAll('button,input,select')){const b=e.getBoundingClientRect(),x=b.left+b.width/2,y=b.top+b.height/2;if(!b.width||e.matches('[data-build-pick]')&&list&&(y<list.top||y>list.bottom))continue;n++;const on=document.elementFromPoint(x,y);if(!on||!(e===on||e.contains(on)||on.contains(e)&&bar.contains(on)))covered.push(e.getAttribute('aria-label')??e.textContent);}
 return {cut:bar.scrollHeight-bar.clientHeight,top:Math.round(r.top),bottom:Math.round(r.bottom),left:Math.round(r.left),right:Math.round(r.right),pressed:n,covered,wide:innerWidth,high:innerHeight};});
for(const [name,width,height,touch] of [['phone',390,844,true],['phone-on-its-side',844,390,true],['phone-on-its-side-in-a-browser',844,330,true],['tablet',768,1024,true],['computer',1280,720,false],['large-tablet',1180,820,true]]){
 const context=await browser.newContext({viewport:{width,height},hasTouch:touch,isMobile:touch}),page=await context.newPage();page.on('pageerror',e=>errors.push(String(e)));
 await page.route('**/*',r=>{const u=r.request().url();return u.endsWith('/a.js')?r.fulfill({contentType:'text/javascript',body:js}):u.endsWith('/a.css')?r.fulfill({contentType:'text/css',body:css}):u.endsWith('/')?r.fulfill({contentType:'text/html',body:'<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><link rel=stylesheet href=/a.css><div id=app></div><script type=module src=/a.js></script>'}):r.fulfill({status:404,body:''});});
 await page.goto('http://world.test/');await page.waitForFunction(()=>!!window.__build&&!!document.querySelector('#soul-panel'));
 await page.evaluate(()=>{document.querySelector('#soul-panel').scrollTop=120;});const was=await card(page),aside=width<=1120&&touch;assert.ok(was.w>0&&was.scrolled>0);
 for(const mode of ['place','select']){
  await page.evaluate(m=>window.__build(m),mode);await page.waitForSelector('[data-build-bar]');await page.waitForTimeout(150);await page.screenshot({path:`${run}/${name}-${mode}.png`});
  const t=await tray(page),c=await card(page);summary[`${name} ${mode}`]={tray:t,card:c};
  assert.deepEqual(t.covered,[],`${name}, ${mode}: covered`);assert.ok(t.pressed>=4&&t.cut<=1&&t.left>=0&&t.right<=t.wide&&t.top>=50&&t.bottom<=t.high,`${name}, ${mode}: whole under the bar at the top ${JSON.stringify(t)}`);
  if(aside)assert.equal(c.w,0,`${name}: the card steps aside`);else assert.deepEqual(c,was,`${name}: the card stays as it is`);
  await page.click('[data-build-close]');await page.waitForTimeout(100);assert.deepEqual(await card(page),was,`${name}, ${mode}: the card is back as it was`);
 }
 await context.close();
}
assert.deepEqual(errors,[]);writeFileSync(run+'/summary.json',JSON.stringify(summary,null,2));console.log(JSON.stringify({run,summary}));await browser.close();
