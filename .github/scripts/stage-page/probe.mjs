// Check the same browser and capture surface before a yard exists.
import {createRequire} from 'node:module';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
const root=process.env.STAGE_CHECKOUT;
const {chromium}=createRequire(join(root,'apps/web/package.json'))('@playwright/test');
const {chromeLease}=await import(pathToFileURL(join(root,'tools/god-skill/lib/chrome-lease.mjs')).href);
const done=await chromeLease('staged-bay');
let browser;
try{
  browser=await chromium.launch({channel:'chromium',headless:true,args:['--ignore-gpu-blocklist','--autoplay-policy=no-user-gesture-required',...process.env.LV_CHROME_ARGS.split(' ')]});
  const page=await browser.newPage();
  const ok=await page.evaluate(()=>!!document.createElement('canvas').getContext('webgl2')&&typeof MediaRecorder==='function'&&typeof HTMLCanvasElement.prototype.captureStream==='function');
  if(!ok)throw Error();
  console.log('Recording surface ready');
}catch{
  console.error('Browser check failed before setup');
  process.exitCode=1;
}finally{
  await browser?.close();
  done();
}
