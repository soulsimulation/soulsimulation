import { resolvePlaywright, launchArgs } from './lib/platform.mjs';
import { readFileSync, statSync } from 'node:fs';

const dist='apps/web/dist', mars='mars/viewer/public', pkg='v2/target/wasm-load/pkg';
const root=process.env.SCENES+'/chess';
const meta=JSON.parse(readFileSync(root+'/views/world.json'));
const cfg={worldKey:'proof',worldPath:'/w/proof',authProvider:'none',worldEngine:true,worldId:'v2:proof',v2World:'proof',v2Stream:'/s/w/proof/'+meta.stream,v2Replica:'/pkg/replica.js',v2Views:false};
const html=readFileSync(dist+'/index.html','utf8').replace('<head>','<head><script>window.__simConfig='+JSON.stringify(cfg)+'</script>');
const {chromium}=resolvePlaywright({serverRoot:process.cwd()});
const browser=await chromium.launch({headless:true,args:launchArgs({gpu:'swiftshader'}).args});
const base='https://seats.invalid';
const misses=new Set(), problems=new Set();
try {
  const page=await browser.newPage({viewport:{width:1120,height:760}, serviceWorkers:'block'});
  page.on('pageerror',e=>problems.add(e.message.slice(0,160)));
  page.on('console',m=>{if(['error','warning'].includes(m.type())&&!m.text().includes('Failed to load resource'))problems.add(m.text().slice(0,160))});
  let shot;
  await page.route('**/*', async r=>{
    const url=new URL(r.request().url());
    const q=decodeURIComponent(url.pathname);
    if(url.origin!==base||q.includes('..'))return r.abort();
    if(q.endsWith('/v1/config'))return r.fulfill({json:cfg});
    if(q==='/__lv/shot.json')return r.fulfill({json:shot});
    if(q==='/w/proof/')return r.fulfill({contentType:'text/html',body:html});
    const candidates=q.startsWith('/s/w/proof/')?[root+q.slice('/s/w/proof'.length)]:q.startsWith('/pkg/')?[pkg+q.slice(4)]:[dist+q,mars+q,mars+q.replace(/^\/mars/,'')];
    const path=candidates.find(f=>statSync(f,{throwIfNoEntry:false})?.isFile());
    if(!path){misses.add(q);return r.fulfill({status:404});}
    const range=/^bytes=(\d+)-(\d*)$/.exec(r.request().headers().range||'');
    if(!range)return r.fulfill({path});
    const data=readFileSync(path), a=Number(range[1]), b=range[2]?Number(range[2]):data.length-1;
    return r.fulfill({status:206,headers:{'Content-Range':'bytes '+a+'-'+b+'/'+data.length},body:data.subarray(a,b+1)});
  });
  for(const [name,x,dx,dy,dz] of [['cards',-6,3.1,3.4,2.4],['chess',0,3.8,1.6,.4],['kit',6,2.8,2,2],['table',-6,-2,4.8,-2],['stools',0,-3.2,2.7,-1.2]]) {
    const seconds=120,hz=2,position=[x+dx,dy,31+dz],target=[x,.88,31];
    const samples=Array.from({length:seconds*hz+1},(_,i)=>({t:i/hz,position,target,fov:38,key:'desired',cut:false,valid:true,readability:1}));
    shot={schema:'souls-shot/1',live:true,seconds,aspect:1120/760,move:'still',track:{schema:'mars-camera-track/1',hz,duration:seconds,samples}};
    await page.goto(base+'/w/proof/?hour=14:00&camera-log=1&track=/__lv/shot.json&dpr=1',{waitUntil:'domcontentloaded'});

    const canvas = page.locator('canvas[aria-label="Live 3D view of the world"]');
    try {
      await page.waitForFunction(()=>window.__soulsShot && document.querySelector('.viewer-history[data-viewer-ready="true"]')&&!document.querySelector('.viewer-arrival'),null,{timeout:80000});
      await page.evaluate(()=>window.__soulsShot.play());
      await page.waitForFunction(()=>document.querySelector('canvas[data-camera-shot="track:still"]')&&window.__soulsCameraLog,null,{timeout:12000});
      await page.waitForTimeout(4200);
      const shown=await page.evaluate(()=>{
        const a=window.__soulsCameraLog.drain(), row=a.rows.at(-1)??[];
        const points=Array.from({length:row[a.frame.indexOf('n')]??0},(_,i)=>row.slice(a.frame.length+i*a.subject.length+1,a.frame.length+i*a.subject.length+6));
        return {points,eye:row.slice(3,6)};
      });
      console.log('showing',JSON.stringify(shown));
      if(shown.points.filter(([u,,v])=>Math.hypot(x-u,31-v)<2).length < (x===0?2:x<0?4:1))throw Error('Seated group missing');
      await canvas.waitFor({state:'visible'});
      await canvas.screenshot({path:'screens/'+name+'.png'});
    } catch(e) {
      console.log('misses',Array.from(misses).slice(0,12),'errors',Array.from(problems).slice(0,9),await page.evaluate(()=>document.body.innerText.slice(125,420)));
      throw e;
    }
    console.log([...misses].slice(0,12),[...problems].slice(0,8));
  }
} finally { await browser.close(); }
