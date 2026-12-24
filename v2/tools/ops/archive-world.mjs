#!/usr/bin/env node
// W17: existing finite placement lifecycle only. Root authenticates the operator; the Souls child owns Store/data.
//   archive-world.mjs list
//   archive-world.mjs restore <world> [--build <hash>]   (#9704: on another build than the one it was archived with)
//   archive-world.mjs archive <world> [--confirm <world> --souls <n>]   (#8083; without both it only looks and tells)
import { isMain } from './is-main.mjs';
import { lstat, mkdir, unlink, readdir, chown } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { createHash } from 'node:crypto';
import { spawn, execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { record, beneath, data, atomic, command, checkedConfig, ready, directoryStore, readStoreSettings, readAuthority, STORE_KEYS } from './place-created-world.mjs';
import { readWorldRoutes } from '../origin/world-routes.mjs';
import { updateWorldRoute } from './proxy/route-config.mjs';
import { measure, different, grown, tool, STAGED } from './archive-data.mjs';

const REQUEST=/^[a-f0-9]{64}$/, INSTANCE=/^[a-f0-9]{32}-[a-f0-9]{32}-[0-9]+$/, BUILD=/^1220[a-f0-9]{64}$/, SLUG=/^[a-z0-9][a-z0-9-]{0,39}$/;
const CONFIG='/etc/souls/placement.json';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const fail=name=>{throw Error(name);};
const refuse=(name,more)=>{throw Object.assign(Error(name),{more});};
const COMMAND='node /usr/local/lib/souls/ops/archive-world.mjs';
const same=(a,b)=>['world','lineage','zone','creator','creator_generation','generation','request','action'].every(k=>a?.[k]===b?.[k]);
const instance=phase=>`${phase.lineage}-${phase.zone.replace(':','-')}`;
/** What a made world's folder holds that its archive reads, by the names worldd gives them: `fork` renames the
 *  template's `ckpt` to `checkpoints` and `serve` writes `checkpoints/ckpt-<record>`. Only a template has `ckpt`: read
 *  there, every archive of a made world was refused `request-failed-enoent` (#7582). The log comes with the first serve. */
export const WORLD_PARTS=Object.freeze({metadata:'world.json',facts:'facts.json',log:'log',checkpoints:'checkpoints'});

async function boundedExit(child, ms) {
  let timer; const terminal=new Promise((ok,no)=>{child.once('error',no);child.once('exit',code=>ok(code));});
  try {
    const code=await Promise.race([terminal,new Promise((_,no)=>{timer=setTimeout(()=>no(Error('archive-command-deadline')),ms);})]);
    if(code!==0)fail('archive-command-refused');
  } catch(error) {
    if(child.exitCode===null&&child.signalCode===null)child.kill('SIGTERM');
    await Promise.race([terminal.catch(()=>{}),new Promise(ok=>setTimeout(ok,500))]);
    if(child.exitCode===null&&child.signalCode===null)child.kill('SIGKILL');
    await Promise.race([terminal.catch(()=>{}),new Promise(ok=>setTimeout(ok,500))]);
    throw error;
  } finally {clearTimeout(timer);}
}

async function capture(program,args,env) {
  const child=spawn(program,args,{env,stdio:['ignore','pipe','pipe']});let output='',overflow=false;child.stderr.resume();
  child.stdout.on('data',chunk=>{output+=chunk;if(output.length>1<<20){overflow=true;child.kill('SIGTERM');}});
  await boundedExit(child,15_000);if(overflow)fail('archive-command-output-invalid');return JSON.parse(output);
}
// The Souls child's supervisor reads the directory's store with the directory's settings (#1960 B7), as directoryd and
// worldd@ (both the souls user) already hold them.
export const state=async(config,args)=>capture(process.execPath,[fileURLToPath(import.meta.url),'--as-souls',...args],{PATH:'/usr/bin:/bin',BRAIN_MODE:'fake',...await readStoreSettings()});

async function identity(config,phase,store) {
  checkedConfig(config);
  if (!phase || !SLUG.test(phase.world) || !REQUEST.test(phase.request) || !INSTANCE.test(instance(phase)) || !['archive','restore'].includes(phase.action)
      || !Number.isSafeInteger(phase.generation) || phase.generation<1) fail('archive-state-invalid');
  const id=instance(phase),world=await beneath(config.worldsRoot,join(config.worldsRoot,'worlds',id));
  const metadata=JSON.parse(await data(join(world,WORLD_PARTS.metadata)));
  if(metadata.name!==id)fail('archive-data-mismatch');
  const log=await lstat(await beneath(world,join(world,WORLD_PARTS.log)));
  if(!log.isFile()||!log.size)fail('archive-data-missing');
  const metadataHash=sha(await data(join(world,WORLD_PARTS.metadata))),factsHash=sha(await data(await beneath(world,join(world,WORLD_PARTS.facts)),256<<20));
  if(!BUILD.test(phase.build))fail('archive-pin-invalid');
  const binary=await beneath(config.worldsRoot,join(config.worldsRoot,'builds',phase.build,'worldd'));
  if(`1220${sha(await data(binary,256<<20))}`!==phase.build)fail('archive-build-mismatch');
  const checkpoints=await beneath(world,join(world,WORLD_PARTS.checkpoints));
  if(!(await readdir(checkpoints)).length)fail('archive-data-missing');
  await beneath(config.placement,join(config.placement,'authority.json'),{missing:true});
  const {registry}=await readAuthority(config);
  const authority=registry.worlds?.[phase.world];
  if(registry.format!=='souls/world-authority/1'||registry.worldsRoot!==config.worldsRoot||authority?.instance!==id
      ||authority.lineage!==phase.lineage||authority.zone!==phase.zone)fail('archive-authority-mismatch');
  store??=directoryStore(config,await readStoreSettings());
  const named=record(await store.get(`world-name/${phase.world}`));
  if(!(named instanceof Map)||named.get(1)?.toString('utf8')!==phase.world||named.get(2)?.toString('hex')!==phase.lineage
      ||`${named.get(3)?.[0]?.toString('hex')}:${named.get(3)?.[1]}`!==phase.zone
      ||`${named.get(4)?.[0]?.toString('hex')}:${named.get(4)?.[1]}`!==authority.creator)fail('archive-authority-mismatch');
  // Keep exact existing addresses; an alias is explicit route metadata pointing into this instance, never a guess.
  return {id,world,authority,metadataHash,factsHash,build:phase.build};
}
// A manually invoked root operator may have another primary group than the oneshot. Retain the
// protected installed directory's service group so only root writes and the Souls child can read.
async function protectedAtomic(path,value,mode=0o640) {
  const parent=await lstat(dirname(path));
  if(!parent.isDirectory()||parent.isSymbolicLink())fail('archive-protected-path-invalid');
  await atomic(path,value,mode);await chown(path,parent.uid,parent.gid);
}
async function receipt(config,id) {
  return JSON.parse(await data(await beneath(config.placement,join(config.placement,'archives',id))));
}
async function fence(config,phase) {
  const id=instance(phase),path=await beneath(config.placement,join(config.placement,'archived',id),{missing:true});
  await protectedAtomic(path,{format:'souls/archive-fence/1',instance:id,request:phase.request,generation:phase.generation},0o640);
}
const UNIT_WAIT=12_000;
/** One unit as systemd shows it: whether it is stopped. An answer that does not come within `ms` is a refusal, never a
 *  wait without end and never "stopped"; `system`'s own deadline (10 s) comes first. */
async function stopped(run,unit,ms) {
  let timer;const late=new Promise((_,no)=>{timer=setTimeout(()=>no(Error('archive-command-deadline')),ms);});
  let text;try{text=await Promise.race([run('/usr/bin/systemctl',['show',unit,'--property=ActiveState','--property=MainPID']),late]);}finally{clearTimeout(timer);}
  const status=typeof text==='string'?Object.fromEntries(text.trim().split('\n').map(line=>line.split('='))):{};
  if(!status.ActiveState||status.MainPID===undefined)fail('archive-unit-unseen');
  // A unit that failed (it gave up restarting, or ran out of starts) and has no process is as stopped as an inactive
  // one, and `stop` leaves it `failed`: a world already down is no obstacle to its own archive (#7507).
  return ['inactive','failed'].includes(status.ActiveState)&&status.MainPID==='0';
}
async function inactive(run,id,ms=UNIT_WAIT) {
  // systemctl is-active returns nonzero for inactive, so use explicit property output, never treat command failure as stopped.
  for(const unit of [`souls-gateway@${id}`,`worldd@${id}`]) {
    await run('/usr/bin/systemctl',['stop',unit]);
    if(!await stopped(run,unit,ms))fail('archive-stop-pending');
  }
}
async function system(program,args) {
  if(program==='/usr/bin/systemctl'&&args[0]==='show') {
    const child=spawn(program,args,{stdio:['ignore','pipe','pipe']});let text='';child.stdout.on('data',d=>text+=d);child.stderr.resume();
    await boundedExit(child,10_000);return text;
  }
  return command(program,args);
}
async function addresses(config,saved) {
  const current=readWorldRoutes(config.worldRoutes);
  // Validate every address before publishing any patch, and validate again inside each existing route lock.
  for(const [slug,expected]of Object.entries(saved)) {
    const row=current[slug];
    if(!row||['gateway','stream','history','canonical'].some(k=>row[k]!==expected[k]))fail('archive-address-occupied');
  }
  return current;
}
async function routes(config,saved,archived) {
  const current=await addresses(config,saved);
  for(const [slug,expected]of Object.entries(saved))await updateWorldRoute(config.worldRoutes,slug,{archived},{expected:{...expected,archived:current[slug].archived}});
}
/** The build this request may start: the one the world was archived with, or the one `restore --build` was let through
 *  with, for that request alone. */
const starts=(phase,saved)=>saved.accepted?.request===phase.request?saved.accepted.build:saved.build;
async function checkSaved(config,phase,saved,store,build) {
  const actual=await identity(config,phase,store);
  if(saved.metadataHash!==actual.metadataHash||saved.factsHash!==actual.factsHash)fail('archive-data-mismatch');
  if(build&&build!==actual.build)refuse('archive-build-unpinned',{world:phase.world,was:saved.build,now:actual.build,
    detail:'the build named is not the one the world is pinned to: root pins it first (supervisor pin)'});
  if(!build&&starts(phase,saved)!==actual.build)refuse('archive-data-mismatch',{world:phase.world,was:saved.build,now:actual.build,
    detail:'its build was changed since the archive',next:`${COMMAND} restore ${phase.world} --build ${actual.build}`});
  if(saved.format!=='souls/world-archive/1'||saved.instance!==instance(phase)||saved.world!==phase.world
      ||saved.creator!==phase.creator||saved.creator_generation!==phase.creator_generation
      ||saved.generation!==(phase.action==='archive'?phase.generation:phase.generation-1)||!saved.routes?.[phase.world])fail('archive-receipt-mismatch');
  const expectedPrefix=`/s/w/${instance(phase)}/`;
  for(const [slug,row]of Object.entries(saved.routes))if(!SLUG.test(slug)||!row.stream.startsWith(expectedPrefix))fail('archive-address-mismatch');
}

async function retainedReceipt(config,phase,store,build) {
  const id=instance(phase);
  try{return await receipt(config,id);}catch(error){if(error.code!=='ENOENT')throw error;}
  const saved=JSON.parse(await data(await beneath(config.backup,join(config.backup,'archives',id))));
  await checkSaved(config,phase,saved,store,build);
  const current=readWorldRoutes(config.worldRoutes);
  for(const [name,row]of Object.entries(saved.routes)) {
    if(!current[name]||['gateway','stream','history','canonical'].some(key=>current[name][key]!==row[key]))fail('archive-address-occupied');
  }
  await protectedAtomic(join(config.placement,'archives',id),saved);return saved;
}

// What a restore asks of the world's data and of a build (#9704). The programs are the release's own: `deploy`, and
// `supervisor` as the souls user. A test puts others here.
const deploy=(config,args,ms)=>tool(join(config.library,'deploy'),args,ms,{WORLDS_ROOT:config.worldsRoot});
export const asks={
  logged:async(config,id,ms)=>{const {code,text}=await deploy(config,['logged',id],ms);if(code!==0)fail('archive-log-unread');return JSON.parse(text);},
  /** Whether `build` reads every schema the builds `wrote` write, by the rule a rollback goes by. */
  reads:async(config,id,build,wrote)=>{const {code,text}=await deploy(config,['reads',id,build,'--wrote',wrote.join(',')],60_000);return code===0?null:text||`it ended with ${code}`;},
  /** The new build starts on a scratch copy of the world, reads its log to the end and answers a probe: a release's own
   *  rehearsal, under the memory limit the world has (with room for the log, which `deploy` holds meanwhile). → why not. */
  rehearse:async(config,id,build,log)=>{
    const shown=await tool('/usr/bin/systemctl',['show',`worldd@${id}`,'--property=MemoryMax','--value'],10_000);
    const most=/^\d+$/.test(shown.text)?['-p',`MemoryMax=${Number(shown.text)+3*(log.end-log.from)}`,'-p','MemorySwapMax=0']:[];
    const {code,text}=await tool('/usr/bin/systemd-run',['--quiet','--wait','--pipe','--collect','--slice=souls.slice','-p','RuntimeMaxSec=900',...most,`--setenv=WORLDS_ROOT=${config.worldsRoot}`,
      join(config.library,'deploy'),id,build,'--rehearse-only','--records','0'],930_000);
    return code===0?null:text.split('\n').slice(-6).join('\n')||`it ended with ${code}`;
  },
  unhold:async(_config,id)=>{const {code}=await tool(process.execPath,[fileURLToPath(import.meta.url),'--as-souls','unhold',id],15_000,{BRAIN_MODE:'fake'});if(code!==0)fail('archive-unhold-refused');},
};
const folder=(config,id)=>join(config.worldsRoot,'worlds',id);
const measured=(config,id,ask,ms)=>measure(folder(config,id),left=>ask.logged(config,id,left),ms);
/** How long the data may take to measure: inside the oneshot, which has 300 s for all it does, and in root's command. */
const IN_ONESHOT=45_000, IN_COMMAND=600_000;
const keep=async(config,id,saved)=>{await protectedAtomic(join(config.placement,'archives',id),saved);return saved;};
/** Ends a try that did not succeed, whoever began it and however it ended: the world is fenced and seen stopped, then the
 *  receipt says what lies there now and which builds may have written it, and the mark goes. What a start writes is
 *  measured again (`grown`), and only where the data was the archive's when the try began (`held`): the world may have
 *  lain stopped under its mark since. A log that does not go on from its old bytes keeps the mark (`closed`): put back, it
 *  still has the try's records, and the next command measures it. So does a deadline. */
async function closeTry(config,phase,saved,{run,unitWait,ask,mirror},ms) {
  const id=instance(phase),{try:tried,accepted:_ended,...kept}=saved;
  await fence(config,phase);await inactive(run,id,unitWait);
  const wrote=new Set(kept.wrote);
  if(!kept.data)wrote.add(tried.build);
  else {
    const now=await measured(config,id,ask,ms);
    // After a kill its unit may have gone on, on the build pinned by then.
    if(['end','sha256'].some(k=>now.log[k]!==kept.data.log[k])){wrote.add(tried.build);if(!tried.closed)wrote.add(phase.build);}
    if(tried.held){const data=await grown(folder(config,id),kept.data,now,ms);if(data)kept.data=data;else kept.try={...tried,closed:true};}
  }
  if(wrote.size)kept.wrote=[...wrote];
  await keep(config,id,kept);
  await mirror(config,id).catch(()=>{}); // the root receipt is the one read; a later restore copies it again
  return kept;
}
/** A restore that succeeded leaves no mark. Never a reason to stop the world it started. */
async function endTry(config,id,mirror) {
  const {try:tried,accepted,...kept}=await receipt(config,id);
  if(tried||accepted){await keep(config,id,kept);await mirror(config,id);}
}

/** Same oneshot as creation, invoked only after its inbox item has been retained. */
export async function archiveRequest(config,request,{getState=state,run=system,probe=ready,mirror=mirrorReceipt,store,unitWait,ask=asks}={}) {
  const phase=await getState(config,['request',request]);
  if(!phase)return false;
  if(!same(phase,await getState(config,['get',phase.world])))fail('archive-stale');
  if(phase.state==='active')return true;
  const id=instance(phase);if(!INSTANCE.test(id)||!REQUEST.test(phase.request))fail('archive-state-invalid');
  if(phase.action==='archive') {
    const {metadataHash,factsHash,build}=await identity(config,phase,store);
    let saved;try{saved=await receipt(config,id);}catch(e){if(e.code!=='ENOENT')throw e;}
    await fence(config,phase);
    await inactive(run,id,unitWait);
    if(saved&&(saved.format!=='souls/world-archive/1'||saved.world!==phase.world||saved.instance!==id))fail('archive-receipt-mismatch');
    if(!saved||saved.generation!==phase.generation||saved.creator!==phase.creator||saved.creator_generation!==phase.creator_generation) {
      const map=readWorldRoutes(config.worldRoutes),prefix=`/s/w/${id}/`;
      const entries=Object.fromEntries(Object.entries(map).filter(([,row])=>row.stream.startsWith(prefix)));
      if(!entries[phase.world])fail('archive-address-missing');
      saved={format:'souls/world-archive/1',world:phase.world,instance:id,creator:phase.creator,creator_generation:phase.creator_generation,
        generation:phase.generation,metadataHash,factsHash,build,routes:entries};
      // Nobody waits for this but the operator: the world is stopped. The archive ends without it all the same.
      try{saved.data=await measured(config,id,ask,IN_ONESHOT);}catch(error){saved.unmeasured=error.message;}
      await protectedAtomic(join(config.placement,'archives',id),saved);
    }
    await checkSaved(config,phase,saved,store);
    await routes(config,saved.routes,true);
    await run('/usr/bin/systemctl',['start','souls-routes.service']);
    if(!same(phase,await getState(config,['get',phase.world])))fail('archive-stale');
    await mirror(config,id);
    await getState(config,['finish',phase.world,phase.request]);return true;
  }
  let saved,marked=false;
  const closing={run,unitWait,ask,mirror};
  try {
    const {world,build}=await identity(config,phase,store);
    saved=await retainedReceipt(config,phase,store);
    // Killed: nothing took its mark away. One that is closed already is the command's to measure, which has the time.
    if(saved.try&&!saved.try.closed)saved=await closeTry(config,phase,saved,closing,IN_ONESHOT);
    await checkSaved(config,phase,saved,store);
    const accepted=saved.accepted?.request===phase.request;
    let held=!!saved.try?.held; // a closed mark's, when the measure below runs out of time
    if(saved.data)try{const part=different(saved.data,await measured(config,id,ask,IN_ONESHOT));if(part&&accepted)refuse('archive-data-changed',{detail:part});held=!part||!!saved.try?.held;}
    catch(error){if(accepted)throw error;} // a plain restore needs no proof, and leaves the old measure
    // No world output is overwritten on restore; all data/address validation precedes the first start.
    await routes(config,saved.routes,true);
    if(!same(phase,await getState(config,['get',phase.world])))fail('archive-stale');
    saved=await keep(config,id,{...saved,try:{build,request:phase.request,held}});marked=true;
    const fencePath=await beneath(config.placement,join(config.placement,'archived',id),{missing:true});
    await unlink(fencePath).catch(error=>{if(error.code!=='ENOENT')throw error;});
    if(accepted)await ask.unhold(config,id); // held for memory on the old build: that says nothing of this one
    await run('/usr/bin/systemctl',['start',`worldd@${id}`]);
    await run('/usr/bin/systemctl',['start',`souls-gateway@${id}`]);
    const {registry}=await readAuthority(config);
    await probe(config,world,registry.worlds[phase.world].port);
    await routes(config,saved.routes,false);
    await run('/usr/bin/systemctl',['start','souls-routes.service']);
    if(!same(phase,await getState(config,['get',phase.world])))fail('archive-stale');
    await mirror(config,id);
    await getState(config,['finish',phase.world,phase.request]);
  } catch(error) {
    await fence(config,phase);
    try{await inactive(run,id);if(saved)await routes(config,saved.routes,true);await run('/usr/bin/systemctl',['start','souls-routes.service']);await getState(config,['recover',phase.world,phase.request]);}
    catch{fail('archive-containment-pending');}
    if(marked)await closeTry(config,phase,saved,closing,IN_ONESHOT).catch(()=>{}); // left marked, the next command does it
    throw error;
  }
  await endTry(config,id,mirror).catch(()=>{}); // it is served: a mark left behind is taken by the next command
  return true;
}

async function mirrorReceipt(config,id) {
  await capture(process.execPath,[fileURLToPath(import.meta.url),'--as-souls','mirror',id],{PATH:'/usr/bin:/bin',BRAIN_MODE:'fake'});
}
// A lock another program takes too. It is a child's, whose input ends with this process: it is never left behind.
async function lock(flock,mode,file) {
  const child=spawn(flock,['-n',mode,file,'/bin/sh','-c','echo held && exec cat'],{stdio:['pipe','pipe','ignore'],env:{PATH:'/usr/bin:/bin'}});
  child.stdin.on('error',()=>{});
  const ended=new Promise(ok=>{child.once('error',error=>ok(error.code));child.once('close',code=>ok(code));});
  const late=setTimeout(()=>child.kill('SIGKILL'),10_000);
  const got=await Promise.race([new Promise(ok=>child.stdout.once('data',()=>ok('held'))),ended]);
  clearTimeout(late);
  return {got,release:async()=>{child.stdin.end();await ended;}};
}
/** Holds the lock that keeps a release and this command apart, and gives what lets go of it. A release takes
 *  `release.lock` whole for its move, its placement (the pause of new worlds), its rollback and a reseed; this takes it
 *  shared, so a release that starts meanwhile is refused at once. Where nobody can
 *  say whether a release runs, it is refused too. */
export async function heldFromRelease(config,flock='/usr/bin/flock') {
  const {got,release}=await lock(flock,'-s',join(config.worldsRoot,'release.lock'));
  if(got===1)refuse('archive-release-running',{detail:'a release moves worlds or pauses new ones: run this again when it has ended'});
  if(got!=='held')refuse('archive-release-unknown',{detail:`whether a release runs could not be asked (${flock}: ${got})`});
  try{await lstat(join(config.library,'.placement.renaming'));}catch(error){if(error.code==='ENOENT')return release;await release();throw error;}
  await release();
  refuse('archive-release-halted',{detail:'a release stopped while it paused new worlds: end it first with release.sh placement <sha> run'});
}
/** One restore at a time on this machine: a second would take the first one's try for a killed one. */
export async function aloneRestoring(config,flock='/usr/bin/flock') {
  const {got,release}=await lock(flock,'-x',join(config.placement,'restore.lock'));
  if(got===1)refuse('archive-restore-running',{detail:'another restore runs on this machine: run this again when it has ended'});
  if(got!=='held')refuse('archive-restore-unknown',{detail:`whether another restore runs could not be asked (${flock}: ${got})`});
  return release;
}
// The operator's request into the placement's existing inbox, and the one oneshot that takes it.
async function queue(config,phase,run) {
  await mkdir(join(config.placement,'requests'),{recursive:false}).catch(error=>{if(error.code!=='EEXIST')throw error;});
  const {open}=await import('node:fs/promises');
  const inbox=await beneath(config.placement,join(config.placement,'requests'));
  try {const request=await open(join(inbox,phase.request),'wx',0o640);await request.sync();await request.close();}
  catch(error){if(error.code!=='EEXIST')throw error;const entry=await lstat(join(inbox,phase.request));if(!entry.isFile()||entry.isSymbolicLink())fail('archive-request-invalid');}
  await run('/usr/bin/systemctl',['start','souls-place.service']);
}
/** Whether the oneshot has taken this request and is at rest: what it has not done by then it will not do. */
async function taken(config,phase,run,unitWait=UNIT_WAIT) {
  try{await lstat(join(config.placement,'requests',phase.request));return false;}catch(error){if(error.code!=='ENOENT')return false;}
  return stopped(run,'souls-place.service',unitWait).catch(()=>false);
}

function archiveArguments(args) {
  const [,world,...rest]=args,given={};
  if(!SLUG.test(world??'')||rest.length%2)fail('archive-arguments-invalid');
  for(let i=0;i<rest.length;i+=2) {
    const [flag,value]=[rest[i],rest[i+1]];
    if(!['--confirm','--souls'].includes(flag)||flag in given||(flag==='--souls'&&!/^(?:0|[1-9][0-9]{0,8})$/.test(value)))fail('archive-arguments-invalid');
    given[flag]=value;
  }
  return {world,confirm:given['--confirm'],told:given['--souls']===undefined?undefined:Number(given['--souls'])};
}
/** What an archive that has not ended has done, step by step in its order, read from where each step leaves its mark:
 *  `done`, `open`, and `unseen` with why for one that could not be looked at. It changes nothing. */
async function steps(config,phase,{getState,run,unitWait=UNIT_WAIT}) {
  const id=instance(phase),kept=async(...path)=>JSON.parse(await data(await beneath(path[0],join(...path))));
  const mine=saved=>saved.instance===id&&saved.generation===phase.generation&&saved.creator===phase.creator;
  const row=getState(config,['get',phase.world]);row.catch(()=>{});
  const looks=[
    ['marked on the world list',async()=>same(phase,await row)],
    ['fenced against a start',async()=>(await kept(config.placement,'archived',id)).request===phase.request],
    ['gateway stopped',()=>stopped(run,`souls-gateway@${id}`,unitWait)],
    ['world stopped',()=>stopped(run,`worldd@${id}`,unitWait)],
    ['receipt kept',async()=>mine(await kept(config.placement,'archives',id))],
    ['addresses say archived',async()=>{const own=ownAddresses(config,phase);return own.length>0&&own.every(([,r])=>r.archived===true);}],
    ['receipt copied to the backup',async()=>mine(await kept(config.backup,'archives',id))],
    ['archived on the world list',async()=>(await row).state==='archived'],
  ];
  const out={done:[],open:[],unseen:{}};
  for(const [name,look]of looks) {
    try{(await look()?out.done:out.open).push(name);}
    catch(error){if(error.code==='ENOENT')out.open.push(name);else out.unseen[name]=error.message;}
  }
  return out;
}
const ownAddresses=(config,phase)=>Object.entries(readWorldRoutes(config.worldRoutes)).filter(([,row])=>row.stream.startsWith(`/s/w/${instance(phase)}/`));

/** What an archive will do, in the operator's words, before anything is done. */
function plan({world,names,souls,others,begun}) {
  return [
    begun?`An archive of ${world} has begun and has not ended; this goes on with it.`:`Archiving ${world} on this machine:`,
    `- The world leaves the world list, and nobody can enter it. Its addresses (${names.join(', ')}) stay reserved and say it is archived.`,
    '- The world and its gateway stop. Every Soul in it goes offline where it is, whoever it belongs to.',
    '- No Soul is retired, and nothing of the world or its Souls is deleted.',
    ...(begun?[]:[`- Souls that live there: ${souls}, of other people ${others}, of its creator ${Math.max(0,souls-others)} (the operator's test Souls are not counted).`]),
    '- Nobody gets a notice, neither the creator nor any owner: their agents only see a lost connection. Write to them yourself.',
    `- To undo it: ${COMMAND} restore ${world}`,
    '  It needs a world that starts. One that does not start on the build it has now stays archived, its data kept, until a build that starts it is pinned: restore --build.',
  ];
}

// #8083: the archive the creator's button begins, begun by root: the same mark on the same row, the same request, run by
// the same oneshot. Everything that can be refused is refused before the mark.
async function operatorArchive(config,args,{getState,run,store,unitWait,hold,say=line=>console.error(line),wait=90_000,every=1000}) {
  const {world,confirm,told}=archiveArguments(args),undo=`${COMMAND} restore ${world}`;
  const answered=answer=>{if(answer.refused)refuse(answer.refused,{world,detail:answer.detail});return answer;};
  const {phase,souls,others}=answered(await getState(config,['archive',world]));
  if(phase.state==='archived')refuse('archive-already',{world,undo});
  if(!['active','archiving'].includes(phase.state))refuse('archive-pending',{world,detail:'a restore has not ended',next:undo});
  const begun=phase.state==='archiving',id=instance(phase);
  try{await lstat(join(config.worldsRoot,'worlds',id));}catch(error){if(error.code!=='ENOENT')throw error;refuse('archive-not-here',{world,detail:'its folder is not on this machine'});}
  // An active row may never have had a request; identity asks for the shape of one.
  try{await identity(config,begun?phase:{...phase,action:'archive',generation:1,request:'0'.repeat(64)},store);}
  catch(error){if(error.code!=='ENOENT')throw error;refuse('archive-data-missing',{world,detail:`missing: ${String(error.path??'').split('/').pop()}`});}
  const row=readWorldRoutes(config.worldRoutes)[world],own=ownAddresses(config,phase).map(([name])=>name);
  if(!row)refuse('archive-address-missing',{world});
  if(!own.includes(world))refuse('archive-name-several',{world,detail:'its address leads to another world'});
  // Told first: the command that begins it carries the number of Souls this plan gives.
  const tell=(souls,others)=>{for(const line of plan({world,names:own,souls,others,begun}))say(line);return `${COMMAND} archive ${world} --confirm ${world}${begun?'':` --souls ${souls}`}`;};
  const next=tell(souls,others);
  if(confirm!==world||(!begun&&told===undefined))refuse('archive-confirmation',{world,next});
  if(!begun&&souls!==told)refuse('archive-souls-changed',{world,souls,next});
  // Held from here to this command's answer, whatever it is; nothing below waits for a person.
  let release;try{release=await hold(config);}catch(error){refuse(error.message,{world,...error.more,next});}
  try{return await work();}finally{await release();}
  async function work() {
    // The supervisor counts again right before it marks the row (directoryd's archive::operator).
    let mark;
    try{mark=await getState(config,['archive',world,confirm,String(told??0)]);}
    catch(error) {
      // Its answer is lost, not always its mark: what stands is read, and the same command goes on from there.
      const now=await getState(config,['get',world]).catch(()=>null);
      const stands=now&&now.state!=='active'?now:{...phase,action:'archive',generation:phase.generation+1,request:null};
      refuse('archive-unfinished',{world,detail:error.message,...await steps(config,stands,{getState,run,unitWait}),next});
    }
    if(mark.refused==='archive-souls-changed') {
      const again=answered(await getState(config,['archive',world]));
      if(again.phase.state==='active')refuse('archive-souls-changed',{world,souls:again.souls,next:tell(again.souls,again.others)});
      refuse('archive-pending',{world,detail:'it changed meanwhile: look again',next:`${COMMAND} archive ${world}`});
    }
    mark=answered(mark).phase;
    let why;try{await queue(config,mark,run);}catch(error){why=error.message;}
    // It ends when the row says archived, or when the oneshot has taken the request and is at rest without that.
    const rested=()=>taken(config,mark,run,unitWait);
    const until=Date.now()+wait;
    for(let last=false;;) {
      const now=await getState(config,['get',world]).catch(()=>null);
      if(now&&!same(mark,now))fail('archive-stale');
      if(now?.state==='archived')return {archived:true,world,undo};
      if(last)break;
      last=why!==undefined||Date.now()>=until||await rested();
      if(!last)await new Promise(ok=>setTimeout(ok,every));
    }
    refuse('archive-unfinished',{world,...(why===undefined?{}:{detail:why}),...await steps(config,mark,{getState,run,unitWait}),next,log:'journalctl -u souls-place.service -n 20'});
  }
}

export async function operator(config,args,options={}) {
  const {getState=state,run=system,uid=process.getuid?.(),store,hold=heldFromRelease,alone=aloneRestoring}=options;
  if(uid!==0)fail('archive-root-only');
  if(args.length===1&&args[0]==='list')return getState(config,['list']);
  if(args[0]==='archive')return operatorArchive(config,args,{...options,getState,run,store,hold});
  if(args[0]!=='restore'||!SLUG.test(args[1]??'')||!(args.length===2||(args.length===4&&args[2]==='--build'&&BUILD.test(args[3]))))fail('archive-arguments-invalid');
  const release=await hold(config);
  try{const done=await alone(config);try{return await operatorRestore(config,args[1],args[3],{...options,getState,run,store});}finally{await done();}}finally{await release();}
}

async function operatorRestore(config,world,build,{getState,run,store,unitWait,ask=asks,mirror=mirrorReceipt}) {
  let phase=await getState(config,['get',world]);const id=instance(phase);
  if(phase.action==='restore'&&phase.state==='active') {
    const path=await beneath(config.placement,join(config.placement,'archived',id),{missing:true});
    let kept;try{kept=JSON.parse(await data(path));}catch(error){if(error.code!=='ENOENT')throw error;}
    if(!kept){await endTry(config,id,mirror).catch(()=>{});return {restored:true,world:phase.world};}
    if(kept.format!=='souls/archive-fence/1'||kept.instance!==id||kept.request!==phase.request||kept.generation!==phase.generation)fail('archive-fence-invalid');
    phase=await getState(config,['recover',phase.world,phase.request]);
  }
  await identity(config,phase,store);
  const busy=!await stopped(run,'souls-place.service',unitWait??UNIT_WAIT);
  if(busy&&build)refuse('archive-restore-running',{world,detail:'a restore or a new world is under way: run this again when it has ended'});
  // The saved archive generation is still current until the restore CAS below.
  let prior=await retainedReceipt(config,phase,store,build);
  if(!busy) {
    if(prior.try)prior=await closeTry(config,phase,prior,{run,unitWait,ask,mirror},IN_COMMAND);
    else if(prior.accepted){const {accepted:_unused,...kept}=prior;prior=await keep(config,id,kept);} // each command says it again
  }
  await checkSaved(config,phase,prior,store,build);await addresses(config,prior.routes);
  if(build)await mayStart(config,phase,prior,build,ask);
  // Code goes back, data never: a build whose records are in the log binds every build after it.
  const others=(prior.wrote??[]).filter(b=>b!==phase.build);
  if(others.length){const why=await ask.reads(config,id,phase.build,others);if(why)refuse('rollback.schema-unread',{world,detail:why});}
  if(build){const why=await ask.rehearse(config,id,build,prior.data.log);if(why)refuse('archive-build-cannot-read',{world,was:prior.build,now:build,detail:why});}
  phase=await getState(config,['restore',phase.world]);
  if(build)await keep(config,id,{...prior,accepted:{build,request:phase.request}});
  try {
    await queue(config,phase,run);
    const until=Date.now()+90_000;
    for(let last=false;;) {
      const current=await getState(config,['get',phase.world]);
      if(!same(phase,current))fail('archive-stale');
      if(current.state==='active')return {restored:true,world:phase.world,...(build?{was:prior.build,now:build}:{})};
      if(last)break;
      last=Date.now()>=until||await taken(config,phase,run,unitWait); // read once more after it is at rest
      if(!last)await new Promise(ok=>setTimeout(ok,200));
    }
    fail('archive-restore-pending');
  } catch(error) {
    if(!build)throw error;
    // Said only when it was seen: past a deadline of `systemctl` the oneshot may go on, and killed it leaves its units.
    const down=await Promise.all(['souls-place.service',`souls-gateway@${id}`,`worldd@${id}`].map(u=>stopped(run,u,unitWait??UNIT_WAIT))).then(all=>all.every(Boolean),()=>false);
    refuse(error.message,{world,was:prior.build,now:build,detail:`${down?'it stays archived':'it was not seen to be down: its restore may still be under way, and `list` says how it ends'}, and its pin is still the new build: this command never moves it`,...error.more,
      next:`${COMMAND} restore ${world} --build ${build}`,log:'journalctl -u souls-place.service -n 20'});
  }
}
/** The conditions of `restore --build` that change nothing, each with its own name. */
async function mayStart(config,phase,saved,build,ask) {
  const {world}=phase,id=instance(phase),both={world,was:saved.build,now:phase.build};
  if(saved.build===build)refuse('archive-build-unchanged',{...both,detail:'it was archived with this build',next:`${COMMAND} restore ${world}`});
  if(!saved.data)refuse('archive-data-unrecorded',{...both,detail:`the archive kept no measure of its data (${saved.unmeasured??'it is from before this was kept'}). The way out: pin the old build, restore ${world} plainly and archive it again. If the old build cannot start it there is none.`});
  for(const name of STAGED){let there=true;try{await lstat(join(folder(config,id),name));}catch(error){if(error.code!=='ENOENT')throw error;there=false;}
    if(there)refuse('archive-entries-staged',{...both,detail:`${name} is in its folder, left by a release`});}
  const part=different(saved.data,await measured(config,id,ask,IN_COMMAND));
  if(part)refuse('archive-data-changed',{...both,detail:`its data is not what was archived: ${part}`});
}

if(isMain(import.meta.url)) {
  try {
    if(process.getuid?.()!==0)fail('archive-root-only');
    const stat=await lstat(CONFIG);if(!stat.isFile()||stat.isSymbolicLink()||stat.uid!==0||(stat.mode&0o022))fail('archive-config-untrusted');
    const config=JSON.parse(await data(CONFIG));checkedConfig(config);
    if(config.placement!=='/etc/souls/placement-data'||config.worldRoutes!=='/var/lib/souls/routes/worlds.json')fail('archive-config-untrusted');
    if(process.argv[2]==='--as-souls') {
      const args=process.argv.slice(3);
      const uid=Number(execFileSync('/usr/bin/id',['-u','souls'],{encoding:'utf8'}).trim()),gid=Number(execFileSync('/usr/bin/id',['-g','souls'],{encoding:'utf8'}).trim());
      if(!Number.isInteger(uid)||uid<=0||!Number.isInteger(gid)||gid<=0)fail('archive-account-invalid');
      process.setgroups([gid]);process.setgid(gid);process.setuid(uid);
      if(args[0]==='unhold'&&args.length===2&&INSTANCE.test(args[1])) {
        await boundedExit(spawn(join(config.library,'supervisor'),['unhold',args[1]],{env:{PATH:'/usr/bin:/bin',WORLDS_ROOT:config.worldsRoot},stdio:'inherit'}),10_000);
      } else if(args[0]==='mirror'&&args.length===2&&INSTANCE.test(args[1])) {
        const kept=await receipt(config,args[1]);
        await atomic(join(config.backup,'archives',args[1]),kept);console.log('{}');
      } else {
        const sizes={list:[1],request:[2],get:[2],restore:[2],finish:[3],recover:[3],archive:[2,4]}[args[0]];
        if(!sizes?.includes(args.length))fail('archive-arguments-invalid');
        const child=spawn(join(config.library,'supervisor'),['archive-state',...args],{env:{PATH:'/usr/bin:/bin',WORLDS_ROOT:config.worldsRoot,SOULS_DIRECTORY:config.directory,...Object.fromEntries(STORE_KEYS.filter(k=>k in process.env).map(k=>[k,process.env[k]]))},stdio:'inherit'});
        await boundedExit(child,10_000);
      }
    } else console.log(JSON.stringify(await operator(config,process.argv.slice(2))));
  } catch(error){console.error(JSON.stringify({refused:error.message,...error.more},null,error.more?2:0));process.exitCode=1;}
}
