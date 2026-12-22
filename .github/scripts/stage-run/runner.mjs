import assert from 'node:assert/strict';
import {verifyPair,installPair,checkServedPair} from '../stage-page/pair.mjs';
import {examine} from './receipts.mjs';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, mkdirSync, readFileSync, realpathSync, writeFileSync, accessSync, constants } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { registerHooks } from 'node:module';
import {isIPv4} from 'node:net';

// Wrap errors at the command boundary. Keep untrusted exception text out of job output.
let phase='source';
async function run(){
const root=realpathSync(process.env.STAGE_CHECKOUT);
const soul=realpathSync(process.env.STAGE_CLIENT);
const engineCommit=process.env.STAGE_REVISION;
const clientCommit=process.env.STAGE_CLIENT_REVISION;
const plan='mars:deck_single';
const tools=root;
const mod=p=>pathToFileURL(join(tools,p)).href;
const read=p=>JSON.parse(readFileSync(p,'utf8'));
const hash=p=>createHash('sha256').update(readFileSync(p)).digest('hex');
const git=(cwd,...args)=>execFileSync('git',args,{cwd,encoding:'utf8'}).trim();
for (const [cwd,head] of [[root,engineCommit],[soul,clientCommit]]) {
  assert.match(head,/^[0-9a-f]{40}$/);
  assert.equal(git(cwd,'rev-parse','HEAD'),head);
  assert.equal(git(cwd,'status','--porcelain','--untracked-files=no'),'');
}
const tree=git(root,'rev-parse','HEAD^{tree}');
assert.equal(tree,'c9cd2e4cc7cb25368864bedbd15757cfe419413d');
assert.equal(git(soul,'rev-parse','HEAD^{tree}'),'df6de934d5baab6c04810d962c8ad30fdab6e323');
process.env.STAGE_TOOLS=tools;
process.env.STAGE_CHECKOUT=root;
process.env.STAGE_CLIENT=soul;
process.env.STAGE_REVISION=engineCommit;
process.chdir(root);
process.env.BRAIN_MODE='fake';
process.umask(0o077);
const release=join(soul,'.local/rack-client/release.json');
process.env.SOUL_CLIENT_RELEASE=release;
const siteModule=mod('tools/playtest/rack-bay/site.mjs');
// Same site program. Export the private harness to retain the local scratch,
// and check the served client before pairing the first seat.
let bound=false;
const hooks=registerHooks({load(url,ctx,next) {
  if(url!==siteModule) return next(url,ctx);
  const text=readFileSync(fileURLToPath(url),'utf8');
  const needle="const pair = async (label, creator) => {";
  assert.equal(text.split(needle).length,2);
  bound=true;
  return {format:'module',shortCircuit:true,source:text.replace(needle,'globalThis.checkServed(file);\n'+needle)+'\nexport {simulatedHarness, setupParts};\n'};
}});
const {simulatedHarness,rehearse,setupParts}=await import(siteModule);
hooks.deregister();
assert(bound);
const {why}=await import(mod('tools/playtest/rack-bay/nightly.mjs'));
const {answersOf}=await import(mod('tools/playtest/observer/new-engine/receipts.mjs'));
const list=setupParts(plan);
assert.equal(list.length,13);
const stockBytes=hash(join(tools,'tools/playtest/rack-bay/fixtures/single-bay-east-final-sheet.json'));
assert.equal(stockBytes,'e819b101f1643f745b58410aba02897f6fb96dfcf716209a58e871d4430df66e');
const layout=createHash('sha256').update(JSON.stringify(list)).digest('hex');
assert.equal(layout,'6e43121e04cae76980544eea11267da1064c0592aa4b9bf8b8f2f21459a6bd50');
phase='package';
const pair=verifyPair(root,soul,engineCommit,clientCommit,release);
const rel=read(release);
assert.equal(rel.version,'0.6.36');
assert.equal(rel.commit,clientCommit);
assert.equal(hash(join(dirname(release),'client/eden.mjs')),rel.clientSha256);
assert.equal(hash(join(dirname(release),'soul-client-'+rel.version+'.tar')),rel.sha256);
phase='prerequisites';
for(const name of ['worldd','gatewayd','directoryd','testworld','assets-check','register-world'])
  accessSync(join(process.env.V2_BIN,name),constants.X_OK);
for(const file of ['apps/web/dist/index.html','mars/viewer/dist/client/modular/humanoid/kit.json','v2/web/dist/index.html',
  join(process.env.SOULS_REPLICA_PKG,'replica.js'),join(process.env.SOULS_REPLICA_PKG,'replica_bg.wasm')]) accessSync(resolve(tools,file),constants.R_OK);
process.env.V2_REPLICA_PKG=process.env.SOULS_REPLICA_PKG;
execFileSync(process.env.CADDY||'caddy',['version'],{stdio:'ignore'});
phase='adapter';
const adapter=installPair(tools,pair);
await import(mod('tools/playtest/arena/new-engine/old-page.mjs'));
adapter.finish();
await import(mod('tools/playtest/rack-bay/staged.mjs'));
phase='observer';
const {filming,recorder}=await import('../stage-page/observer.mjs');
if(process.argv[2]==='--check') {
  await recorder();
  console.log({ready:true,layout,clientHash:rel.clientSha256,tree});
  return;
}
assert.deepEqual(process.argv.slice(2),['--start',process.argv[3]]);
assert(['1','2'].includes(process.argv[3]));
phase='scratch';
const local=join(root,'.local');

mkdirSync(local,{recursive:true,mode:0o700});
assert.equal(realpathSync(local),local);
const dir=join(local,'yard-'+process.argv[3]);

mkdirSync(dir,{mode:0o700});
const save=(name,obj)=>writeFileSync(join(dir,name+'.json'),JSON.stringify(obj,null,2)+'\n',{flag:'wx',mode:0o600});
function log(type,data={}) {
  const event={ms:Date.now(),type,...data};
  appendFileSync(join(dir,'events.jsonl'),JSON.stringify(event)+'\n',{mode:0o600});
  if(!['answer','occupancy'].includes(type)) console.log('Yard event '+type);
}
save('setup',{engineCommit,engineTree:tree,pair:pair.evidence,clientCommit,clientHash:rel.clientSha256,layout,stockBytes,plan,list});
globalThis.checkServed=file=>{
  const delivered=hash(file);
  assert.equal(delivered,rel.clientSha256);
  const served=read(join(dir,'stack/client/soul-client.json'));
  assert.equal(served.commit,clientCommit);
  assert.equal(served.sha256,delivered);
  assert.equal(served.version,rel.version);
  checkServedPair(join(dir,'stack/client'),pair);
  log('served',{delivered});
};
const control=new AbortController();
const signal=control.signal;
const abort=reason=>{
  if(signal.aborted)return;
  try {log('interrupted',{reason:typeof reason==='string' && /^SIG[A-Z]+$/.test(reason)?reason:'observer'});}
  finally {control.abort();}
};
for(const s of ['SIGINT','SIGHUP','SIGTERM']) process.on(s,()=>abort(s));
const actual=await simulatedHarness(dir,signal);
const camera=await filming(join(dir,'film'),{abort});
signal.addEventListener('abort',()=>{void camera.stop().catch(()=>{});},{once:true});
const names=['Foreman','Ada','Bo','Cy','Di'];
const people=[],calls=new Set(),seen=new Set();
let clip,staged;
const harness={
  async start(){
    const live=await actual.start();
    const page=new URL(live.page);
    assert(page.protocol==='http:' && isIPv4(page.hostname) && page.hostname.split('.')[0]==='127');
    // Retain a bounded view of the last observed placements without another read.
    const describe=live.god.run;
    let last;
    live.god.run=async(words,timeout)=>{
      const result=await describe(words,timeout);
      if(words[0]==='describe' && result.answer?.ok && staged){
        const slots=[];
        const id=value=>String(value).replace(/\.(\d+)$/,'-$1');
        for(const node of result.answer.nodes??[]){
          const stock=id(node.id);
          if(id(node.parent)===staged.planId && Number.isSafeInteger(node.slot) && Object.values(staged.stock).includes(stock)){
            slots.push([node.slot,stock]);
          }
        }
        slots.sort(([a],[b])=>a-b);
        const state=JSON.stringify(slots);
        if(state!==last){
          last=state;
          log('occupancy',{slots});
        }
      }
      return result;
    };
    return {...live,async addSeat(label){
      assert.equal(label,names[people.length]);
      signal.throwIfAborted();
      const seat=await live.addSeat(label);
      people.push({label,body:seat.body});
      log('paired',{label,body:seat.body});
      return {...seat,async run(words,timeout){
        signal.throwIfAborted();
        const op=words[0];
        if(['act','join','leave'].includes(op)){
          assert.equal(op==='act',label==='Foreman');
          const id=label+'/'+op;
          assert(!calls.has(id)); calls.add(id);
          log('send',{label,op,...(op==='act'?{}:{activity:words[1]})});
        }
        const result=await seat.run(words,timeout);
        if(op==='events') for(const {n,sequence,outcome,reason} of answersOf(result.answer)){
          const key=[label,n,sequence,outcome].join('/');
          if(!seen.has(key)){ seen.add(key);log('answer',{label,n,sequence,outcome,completed:reason==='completed'}); }
        }
        return result;
      }};
    }};
  },
  async close(){
    try {clip=await camera.stop();save('film',clip);}
    finally {
      try { log('closing'); }
      finally { await actual.close(); }
      log('closed');
    }
  }
};
const onReady=async ({page,site})=>{
  signal.throwIfAborted();
  staged=site;
  save('site',{...site,people});
  await camera.onReady({page,site});
  signal.throwIfAborted();
  log('ready');
};
phase='yard';
log('starting');
const report=await rehearse({dir,harness,plan,list,onReady,onError:err=>{
  log('error',{step:err.step??'local',code:/^[a-zA-Z0-9._-]+$/.test(err.code)?err.code:'unknown'});
}});
let receipts=false;
if(report.ok){
  try{
    const rows=readFileSync(join(dir,'events.jsonl'),'utf8').trim().split('\n').map(line=>JSON.parse(line));
    const terminals=examine(rows,report.activity);
    save('receipts',terminals);
    receipts=true;
  }catch{log('receipt-check-failed');}
}
const pass=receipts && !signal.aborted && clip?.ok===true && !why(report) && report.placed===13 && report.joints===24 &&
  report.left===4 && report.acts===5 && calls.size===9 && !Object.keys(report.refusals).length;
save('report',{...report,pass,receipts,interrupted:signal.aborted,film:clip?.ok===true,nightly:why(report)});
log('finished',{pass,places:report.placed,joints:report.joints,left:report.left,seconds:report.seconds,failed:report.failed});
if(!pass)process.exitCode=1;
}
run().catch(()=>{
  console.error('Yard failed at '+phase);
  process.exitCode=1;
});
