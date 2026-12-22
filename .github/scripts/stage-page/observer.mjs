// Local evidence only. This adapter leaves the page and engine unchanged.
import { verifyHeads } from './pair.mjs';
import { isIPv4 } from 'node:net';
import { execFileSync } from 'node:child_process';
import { mkdir, stat, writeFile } from 'node:fs/promises';
import { registerHooks } from 'node:module';
import { join, resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';

const checkout=resolve(process.env.STAGE_CHECKOUT);
const tools=checkout;
const revision=process.env.STAGE_REVISION;
const clientRevision=process.env.STAGE_CLIENT_REVISION;
function pins(){
  if(process.env.STAGE_TOOLS && resolve(process.env.STAGE_TOOLS)!==checkout)throw error('wrong-tools');
  if(process.env.CHROME_LEASE_MODULE)throw error('unexpected-lease');
  verifyHeads(checkout,process.env.STAGE_CLIENT,revision,clientRevision);
}
const camera = { fixed: { position:[16,7,24], target:[5,1,8], fov:50 } };
const source = file => pathToFileURL(join(tools,'tools/launch-video',file)).href;
const error = reason => Object.assign(new Error(reason), { reason });
const box = dir => ['take.mp4','take.webm','observer.json'].map(f=>join(dir,f));
export async function recorder(){
  pins();
  const mod = source('capture.mjs')+'?singleSilent';
  // Apply three local recorder options to the pinned launch-video source in memory.
  // Fail if source differs. No second browser launch and no game audio.
  const hook = registerHooks({load(url,ctx,next){
    const res=next(url,ctx);
    if(url!==mod)return res;
    let text=Buffer.from(res.source).toString();
    function replace(a,b){
      if(text.split(a).length!==2)throw error('recorder-source-changed');
      text=text.replace(a,b);
    }
    replace("chromium.launch({ channel: 'chromium', headless: !headed, args }).catch(() => chromium.launch({ headless: !headed, args }))",
      "chromium.launch({ channel:'chromium', headless: !headed, args })");
    replace('sound = window.__edenSound.tap()', 'sound = null');
    replace('sound: !step','sound: false');
    replace('await page.waitForFunction(worldArrived, null, { timeout: 180_000 });',
      `await page.waitForFunction(worldArrived, null, { timeout: 120_000 });
       await page.waitForFunction(()=>window.__soulsV2?.souls?.size>=4,null,{timeout:30_000});`);
    replace('window.__lvStop = r;', 'window.__lvStop = r; if(window.__stageStopping) r();');
    replace('window.__lvStop?.()', '(window.__stageStopping=true,window.__lvStop?.())');
    replace('const file = createWriteStream(raw);',`const file = createWriteStream(raw);
      await page.route(u=>/^https?:$/.test(u.protocol)&&u.origin!==new URL(url).origin,r=>r.abort());`);
    return {...res,source:text};
  }});
  try {
    const {capture}=await import(mod);
    const {cameraShot}=await import(source('scene.mjs'));
    return {capture,shot:cameraShot(camera,900,16/9)};
  }finally{hook.deregister();}
}
function probe(file){
  const args=['-v','error','-select_streams','v:0','-read_intervals','%+#8','-show_entries','frame=width,height','-of','json',file];
  const data=JSON.parse(execFileSync('ffprobe',args,{timeout:10000,stdio:['ignore','pipe','pipe']}));
  return data.frames?.filter(f=>f.width===1280 && f.height===720).length??0;
}
export async function filming(folder,{abort=()=>{}}={}){
  const dir=resolve(folder);
  if (!dir.startsWith(join(checkout,'.local')+sep)) throw error('outside-scratch');
  const [out,raw,meta]=box(dir);
  let start=null,ready=null,reason=null,finish=null,active=null,settled=null,watch=null,stopAt=null;
  let bytes=0,seen=0,live=false;
  const until=new Promise(done=>{finish=done;});
  function failed(tag){
    if(reason)return;
    reason=tag;
    finish();
    try{abort(error(tag));}catch{}
  }
  async function onReady({page}){
    if(active||settled)throw error('observer-used');
    try{
      const u=new URL(page);
      if(u.protocol!=='http:'||!isIPv4(u.hostname)||u.hostname.split('.')[0]!=='127'||!/^\/w\/[^/]+\/?$/.test(u.pathname)||u.search||u.hash||u.username||u.password)throw error('not-local-world');
      pins();
      await mkdir(dir,{recursive:true});
      await writeFile(join(dir,'recorder-start'),String(Date.now()),{flag:'wx'});
      for(const f of box(dir))if(await stat(f).catch(()=>null))throw error('recording-exists');
      const {capture,shot}=await recorder();
      active=capture({url:page,out,seconds:900,size:'1280x720',hour:'12:00',shot,fps:30,mbps:8,preset:'veryfast',until,
        onReady(){if(stopAt)throw error('stopped-before-play');},
        onPlay(){start=Date.now();seen=start;},
        log(){},
      }).then(sc=>{if(!stopAt)failed('recorder-ended-early');return sc;},()=>{failed('recorder-failed');return null;});
      const deadline=Date.now()+240000;
      let probed=0;
      async function progress(){
        const n=(await stat(raw).catch(()=>null))?.size??0;
        if(n>bytes){bytes=n;seen=Date.now();}
        if(start&&!stopAt&&Date.now()-seen>15000)failed('recorder-stalled');
      }
      while(!reason&&!stopAt&&Date.now()<deadline){
        await sleep(250);
        await progress();
        if(!reason&&!stopAt&&start&&Date.now()-start>=1600&&bytes>=32768){
          // A keyframe or an incomplete cluster can exceed the byte threshold.
          // Wait for new bytes in this recording, never relaunch the recorder.
          if(bytes===probed)continue;
          probed=bytes;
          let decoded=0;
          try{decoded=probe(raw);}catch(e){if(e.code==='ENOENT')throw error('no-probe');}
          if(decoded<2)continue;
          if(reason||stopAt)throw error(reason||'stopped');
          ready=Date.now();live=true;watch=setInterval(()=>void progress(),1000);
          await writeFile(join(dir,'ready.json'),JSON.stringify({revision,clientRevision,camera,start,ready,bytes}));
          return;
        }
      }
      throw error(reason||'observer-unavailable');
    }catch(e){failed(/^[-a-z]{1,40}$/.test(e.reason??'')?e.reason:'observer-start-failed');throw error(reason);}
  }
  function stop(){
    if(settled)return settled;
    stopAt=Date.now();clearInterval(watch);
    settled=(async()=>{
      if(!active)return {ok:false,started:false,frames:0,durationMs:0,reason:reason||'not-started'};
      if(live&&!reason)await sleep(2000);
      finish();
      const sc=await active;
      const v=sc?.streams?.find(s=>s.codec_type==='video');
      const frames=Number(v?.nb_frames)||0,durationMs=Math.round(1000*Number(v?.duration))||0;
      if(!reason&&(!sc.pacing?.frames||!sc.blackFrames?.frames||sc.blackFrames.frames!==frames))reason='frame-count-mismatch';
      if(!reason&&(!v||!frames||sc.streams.length!==1||sc.pacing.audio||sc.pacing.cameraShot!=='track:fixed'||
        sc.blackFrames?.black||sc.pageErrors?.length||v.width!==1280||v.height!==720||durationMs<stopAt-ready))reason='invalid-capture';
      const result={ok:live&&!reason,started:!!start,frames,durationMs,reason};
      await writeFile(meta,JSON.stringify({...result,revision,clientRevision,camera,start,ready,stopAt,drawn:sc?.pacing?.frames,heldBlack:sc?.pacing?.heldBlack,ms:sc?.pacing?.ms},null,2));
      return result;
    })();
    return settled;
  }
  return {onReady,stop};
}
