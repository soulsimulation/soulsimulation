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

  const page=await browser.newPage({viewport:{width:896,height:640}, serviceWorkers:'block'});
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

    const seconds=250,hz=2;
    async function look(position,target,fov=38) {
      const samples=Array.from({length:seconds*hz+1},(_,i)=>({t:i/hz,position,target,fov,key:'desired',cut:false,valid:true,readability:1}));
      shot={schema:'souls-shot/1',live:true,seconds,aspect:896/640,move:'still',track:{schema:'mars-camera-track/1',hz,duration:seconds,samples}};
      await page.goto(base+'/w/proof/?quality=phone&hour=14:00&camera-log=1&track=/__lv/shot.json&dpr=1',{waitUntil:'domcontentloaded'});
      await page.waitForFunction(()=>window.__soulsShot && document.querySelector('.viewer-history[data-viewer-ready="true"]')&&!document.querySelector('.viewer-arrival'),null,{timeout:70000});
      if(!await page.evaluate(()=>window.__soulsShot.play()))throw Error('shot failed');
      await page.waitForFunction(()=>document.querySelector('canvas[data-camera-shot="track:still"]')&&window.__soulsCameraLog,null,{timeout:15000});
      await page.waitForTimeout(3500);
    }
    mkdirSync('screens',{recursive:true});
    const grab=async(name)=>{
      const image=await page.evaluate(()=>document.querySelector('canvas[data-camera-shot="track:still"]').toDataURL('image/png').split(',')[1]);
      writeFileSync('screens/'+name+'.png',Buffer.from(image,'base64'));
    };
    const table=()=>look([-4.23,2.95,31.35],[-6,.87,31],34);
    await table();
    await grab('opening');
    const view=()=>page.evaluate(()=>window.__boardView?.());
    console.log('opening',JSON.stringify(await view()));
    await page.waitForFunction(()=>window.__boardView?.().rows.length===32,null,{timeout:12000});
    let cue=0,last=Date.now(),ix=0;
    const t0=last, states=[];
    while(Date.now()-t0<64000){
      const data=await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>{
        const c=document.querySelector('canvas[data-camera-shot="track:still"]');
        resolve({t:performance.now(),...window.__boardView(),data:c.toDataURL('image/jpeg',.97).split(',')[1]});
      })));
      const {data:bytes,...row}=data;
      states.push(row);
      writeFileSync('screens/'+String(ix++).padStart(5,'0')+'.jpg',Buffer.from(bytes,'base64'));
      const has=(i,v)=>row.rows.some(r=>r[0]===i&&r[1]===v);
      if(!row.moving && [has(12,1),has(28,1),has(35,9),has(35,1)&&row.rows.length===31][cue]){
        if(Date.now()-last>1100){
          if(cue===3)break;
          writeFileSync(root+'/ready'+cue,'');
          console.log('cue',cue,ix);
          cue++; last=Date.now();
        }
      } else last=Date.now();
    }
    writeFileSync('screens/motion.json',JSON.stringify(states));
    if(cue!==3 || states.at(-1).rows.length!==31)throw Error('capture missing');
    await look([-3.25,1.65,31.3],[-6,.87,31],39);
    await grab('side');
    await look([-5.65,2.32,30.67],[-6,.78,31],30);
    await grab('late');
    const after=await view();
    console.log('late',JSON.stringify(after));
    if(after.rows.length!==31||!after.rows.some(r=>r[0]===35&&r[1]===1))throw Error('late join failed');
    await look([4,1.02,33.2],[4,.55,31],34); await grab('television');
    await look([7.5,1.5,34.7],[7.5,1.02,31],37); await grab('board');
  }
} finally {await browser.close();}
