import { resolvePlaywright, launchArgs } from './lib/platform.mjs';
import { readFileSync, statSync, writeFileSync, existsSync, mkdirSync, appendFileSync } from 'node:fs';

const dist='apps/web/dist', mars='mars/viewer/public', pkg='v2/target/wasm-load/pkg';
const root=process.env.SCENES;
const meta=JSON.parse(readFileSync(root+'/views/world.json'));
const cfg={worldKey:'proof',worldPath:'/w/proof',authProvider:'none',worldEngine:true,worldId:'v2:proof',v2World:'proof',v2Stream:'/s/w/proof/'+meta.stream,v2Replica:'/pkg/replica.js',v2Views:false};
const html=readFileSync(dist+'/index.html','utf8').replace('<head>','<head><script>window.__simConfig='+JSON.stringify(cfg)+'</script>');
const {chromium}=resolvePlaywright({serverRoot:process.cwd()});
const browser=await chromium.launch({headless:true,args:launchArgs({gpu:'swiftshader'}).args});
const base='https://seats.invalid';
const misses=new Set(), problems=new Set();
try {

  const page=await browser.newPage({viewport:{width:864,height:584}, serviceWorkers:'block'});
  page.on('pageerror',e=>problems.add(e.message.slice(0,160)));
  page.on('console',m=>{if(['error','warning'].includes(m.type())&&!m.text().includes('Failed to load resource'))problems.add(m.text().slice(0,160))});
  // A frame can be read after presentation when the software renderer retains its drawing buffer.
  await page.addInitScript(()=>{
    const get=HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext=function(kind,opts){
      return get.call(this,kind,kind.startsWith('webgl')?{...opts,preserveDrawingBuffer:true}:opts);
    };
  });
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
  {
    const x=65,dx=6.8,dy=3.5,dz=4.4;
    const seconds=900,hz=2,position=[x+dx,dy,-21+dz],target=[x+.1,3,-21.6];
    const samples=Array.from({length:seconds*hz+1},(_,i)=>({t:i/hz,position,target,fov:44,key:'desired',cut:false,valid:true,readability:1}));
    shot={schema:'souls-shot/1',live:true,seconds,aspect:864/584,move:'still',track:{schema:'mars-camera-track/1',hz,duration:seconds,samples}};
    await page.goto(base+'/w/proof/?quality=phone&hour=14:00&camera-log=1&track=/__lv/shot.json&dpr=1',{waitUntil:'domcontentloaded'});

    mkdirSync('screens',{recursive:true});

    const canvas = page.locator('canvas[aria-label="Live 3D view of the world"]');
    try {
      await page.waitForFunction(()=>window.__soulsShot && document.querySelector('.viewer-history[data-viewer-ready="true"]')&&!document.querySelector('.viewer-arrival'),null,{timeout:80000});
      const cued=await page.evaluate(()=>window.__soulsShot.play());
      if(!cued)throw Error('History seek failed');
      await page.waitForFunction(()=>document.querySelector('canvas[data-camera-shot="track:still"]')&&window.__soulsCameraLog,null,{timeout:12000});
      await page.waitForTimeout(4200);
      const shown=await page.evaluate(()=>{
        const a=window.__soulsCameraLog.drain(), row=a.rows.at(-1)??[];
        const points=Array.from({length:row[a.frame.indexOf('n')]??0},(_,i)=>row.slice(a.frame.length+i*a.subject.length+1,a.frame.length+i*a.subject.length+6));
        return {points,eye:row.slice(3,6)};
      });
      console.log('showing',JSON.stringify(shown));
      if(shown.points.filter(([u,,v])=>Math.hypot(x-u,-21-v)<5).length < 1)throw Error('Walker missing');
      await canvas.waitFor({state:'visible'});

    } catch(e) {
      console.log('misses',Array.from(misses).slice(0,12),'errors',Array.from(problems).slice(0,9),await page.evaluate(()=>document.body.innerText.slice(125,420)));
      throw e;
    }

    writeFileSync(root+'/ready','');
    for(let i=0;i<900&&!existsSync(root+'/done');i++)await page.waitForTimeout(500);
    const [fromTick,toTick]=JSON.parse(readFileSync(root+'/done','utf8'));
    await page.waitForTimeout(5000);
    console.log('range',fromTick,toTick,await page.evaluate(()=>[...window.__trialLive.keys()].sort()));
    await page.waitForFunction(({fromTick,toTick})=>{
      const chunks=[...window.__trialLive.values()];
      return chunks.some(c=>c.fromTick<=fromTick&&c.toTick>fromTick)&&chunks.some(c=>c.fromTick<=toTick&&c.toTick>toTick);
    },{fromTick,toTick},{timeout:40000});
    const lines=[];
    const traces=[];
    for(let tick=fromTick;tick<=toTick;tick++){
      const result=await page.evaluate(async tick=>{
        window.__trialTick=tick;
        const canvas=document.querySelector('canvas[data-camera-shot="track:still"]');
        for(let i=0;i<10;i++){
          await new Promise(r=>requestAnimationFrame(r));
          const recent=window.__soulsCameraLog.drain(), row=recent.rows.at(-1);
          if(window.__trialDrawn?.tick===tick&&row?.[2]===tick&&row[recent.frame.indexOf('n')]>=1){
            const points=Array.from({length:row[recent.frame.indexOf('n')]},(_,i)=>row.slice(recent.frame.length+i*recent.subject.length+1,recent.frame.length+i*recent.subject.length+6));
            return {data:canvas.toDataURL('image/jpeg',.95).split(',')[1],points,trace:window.__trialDrawn};
          }
        }
        throw Error('Requested tick was not drawn '+tick);
      }, tick);
      traces.push(result.trace);
      const file='f'+String(tick).padStart(8,'0')+'.jpg';
      const jpeg=Buffer.from(result.data,'base64');
      if(jpeg.length<5500)throw Error('blank canvas');
      writeFileSync('screens/'+file,jpeg);
      lines.push('file '+file,'option framerate 20','duration 0.050');
      console.log('tick',tick,JSON.stringify(result.points));
    }
    writeFileSync('screens/trace.json',JSON.stringify(traces));
    if(!traces.some(t=>t.rows.some(r=>r[0][1]>4)))throw Error('Upper deck missing');
    const linesShown=traces.flatMap(t=>t.rows.map(r=>r[4]).filter(Boolean));
    console.log('public lines',linesShown.length,JSON.stringify(linesShown[0]));
    if(!linesShown.length) throw Error('Missing holds');
    writeFileSync('screens/take.txt',lines.join('\n')+'\n');
  }
} finally { await browser.close(); }
