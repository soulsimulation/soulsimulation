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

    const seconds=1200,hz=2;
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
    const table=()=>look([-4.55,3.32,31.04],[-6,.88,31],29);
    await table();
    await grab('opening');
    const view=()=>page.evaluate(()=>window.__boardView?.());
    console.log('opening',JSON.stringify(await view()));
    await page.waitForFunction(()=>window.__boardView?.().rows.length===32,null,{timeout:12000});

    await page.evaluate(()=>{
      const key=rows=>JSON.stringify(rows.map(({cell,value})=>cell*128+value).sort((a,b)=>a-b));
      const original=window.__boardView().rows.map(([cell,value])=>({cell,value}));
      const q=window.__queue=[];
      let last=key(original), dispatch=false;
      window.__boardFeed=(id,rows,apply)=>{
        if(dispatch)return false;
        if(key(rows)!==last) {
          last=key(rows);
          q.push({received:performance.now(),rows,apply});
        }
        return true;
      };
      let read=0;
      window.__sample=(t)=>{
        window.__frameMs=t;
        dispatch=true;
        while(read<q.length&&q[read].time<=t) {
          q[read].apply(q[read].time);
          ++read;
        }
        dispatch=false;
      };
    });
    writeFileSync(root+'/ready0','');
    await page.waitForFunction(()=>window.__queue.length>=3,null,{timeout:35000});
    const times=await page.evaluate(()=>{
      const queue=window.__queue;
      for(const x of queue)x.time=750+x.received-queue[0].received;
      return queue.map(({time,rows})=>({time,rows}));
    });
    console.log('timing',times.map(x=>[x.time,x.rows.length]));
    writeFileSync('screens/feed.json',JSON.stringify(times));
    if(times.length!==3 || times.some((x,i)=>i&&x.time-times[i-1].time<700))throw Error('stream did not show each move separately');
    const states=[];
    for(let ix=0;ix*50<=times[2].time+1500;ix++){
      await page.evaluate(t=>window.__sample(t),ix*50);
      const data=await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>{
        const c=document.querySelector('canvas[data-camera-shot="track:still"]');
        resolve({t:window.__frameMs,real:performance.now(),...window.__boardView(),data:c.toDataURL('image/jpeg',.97).split(',')[1]});
      }))));
      const {data:bytes,...row}=data;
      states.push(row);
      writeFileSync('screens/'+String(ix).padStart(5,'0')+'.jpg',Buffer.from(bytes,'base64'));
    }
    writeFileSync('screens/motion.json',JSON.stringify(states));
    if(states.at(-1).rows.length!==31 || states.at(-1).moving)throw Error('capture missing');
    await look([-3.25,1.65,31.3],[-6,.87,31],39);
    await grab('side');
    await look([-5.65,2.32,30.67],[-6,.78,31],30);
    await grab('late');
    const after=await view();
    console.log('late',JSON.stringify(after));
    if(after.rows.length!==31||!after.rows.some(r=>r[0]===35&&r[1]===1))throw Error('late join failed');
    for(const winner of ['black','white']){
      writeFileSync(root+'/winner-'+winner,'');
      for(let i=0;i<100&&!existsSync(root+'/won-'+winner);i++)await page.waitForTimeout(200);
      if(!existsSync(root+'/won-'+winner))throw Error('no winner');
      await page.waitForTimeout(4300);
      await table();
      await grab('winner-'+winner);
    }
    await look([4,1.02,33.2],[4,.55,31],34); await grab('television');
    await look([7.5,1.5,35],[7.5,1.1,31],39); await grab('board');
  }
} finally {await browser.close();}
