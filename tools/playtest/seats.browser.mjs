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
    const x=-6,dx=3.1,dy=3.4,dz=2.4;
    const seconds=120,hz=2,position=[x+dx,dy,31+dz],target=[x,.88,31];
    const samples=Array.from({length:seconds*hz+1},(_,i)=>({t:i/hz,position,target,fov:38,key:'desired',cut:false,valid:true,readability:1}));
    shot={schema:'souls-shot/1',live:true,seconds,aspect:864/584,move:'still',track:{schema:'mars-camera-track/1',hz,duration:seconds,samples}};
    await page.goto(base+'/w/proof/?quality=phone&hour=14:00&camera-log=1&track=/__lv/shot.json&dpr=1',{waitUntil:'domcontentloaded'});

    mkdirSync('screens',{recursive:true});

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
      if(shown.points.filter(([u,,v])=>Math.hypot(x-u,31-v)<2).length < 3)throw Error('Seated group missing');
      await canvas.waitFor({state:'visible'});

    } catch(e) {
      console.log('misses',Array.from(misses).slice(0,12),'errors',Array.from(problems).slice(0,9),await page.evaluate(()=>document.body.innerText.slice(125,420)));
      throw e;
    }
    await page.exposeFunction('__started',()=>writeFileSync(root+'/ready',''));
    await page.exposeFunction('__done',()=>existsSync(root+'/done'));

    await page.exposeFunction('__still',(i,t,src)=>{
      writeFileSync('screens/f'+i+'-'+Math.round(t)+'.jpg',Buffer.from(src,'base64'));
    });
    const count=await page.evaluate(async()=>{
      const c=document.querySelector('canvas[aria-label="Live 3D view of the world"]');
      const copy=document.createElement('canvas');
      copy.width=c.width; copy.height=c.height;
      const draw=copy.getContext('2d',{alpha:false,willReadFrequently:true});
      let count=0,last=-1000;
      const start=performance.now();
      for(;;){
        await new Promise(resolve=>requestAnimationFrame(()=>{
          const t=performance.now()-start;
          if(t-last>=50){
            draw.drawImage(c,0,0);
            const pixels=draw.getImageData(0,0,copy.width,copy.height).data;
            let nonempty=false;
            for(let i=0;i<pixels.length;i+=808){ if(pixels[i]!==pixels[0]){nonempty=true;break;} }
            if(nonempty){
              last=t;
              const jpeg=copy.toDataURL('image/jpeg',0.95).split(',')[1];
              window.__still(count++,t,jpeg).then(resolve);
              return;
            }
          }
          resolve();
        }));
        if(count===1&&last>=0){await window.__started();last=-1000;}
        if(performance.now()-start>50000||await window.__done())break;
      }
      return count;
    });
    console.log('frames',count);
    if(count<10)throw Error('Insufficient nonempty frames');
    const ordered=(await import('node:fs')).readdirSync('screens').filter(f=>f.endsWith('.jpg')).sort((a,b)=>parseInt(a.slice(1))-parseInt(b.slice(1)));
    const time=f=>parseInt(f.split('-')[1]);
    const lines=ordered.flatMap((f,i)=>['file '+f,'option framerate 1000',...(i+1<ordered.length?['duration '+((time(ordered[i+1])-time(f))/1000)]:[])]);
    writeFileSync('screens/take.txt',lines.join('\n')+'\n');
  }
} finally { await browser.close(); }
