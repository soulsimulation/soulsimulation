#!/usr/bin/env node
// W17: existing finite placement lifecycle only. Root authenticates the operator; the Souls child owns Store/data.
//   archive-world.mjs list | restore <world>
//   archive-world.mjs archive <world> [--confirm <world> --souls <n>]   (#8083; without both it only looks and tells)
import { isMain } from './is-main.mjs';
import { lstat, mkdir, unlink, readdir, chown } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { createHash } from 'node:crypto';
import { spawn, execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { record, beneath, data, atomic, command, checkedConfig, ready, directoryStore, readStoreSettings, STORE_KEYS } from './place-created-world.mjs';
import { readWorldRoutes } from '../origin/world-routes.mjs';
import { updateWorldRoute } from './proxy/route-config.mjs';

const REQUEST=/^[a-f0-9]{64}$/, INSTANCE=/^[a-f0-9]{32}-[a-f0-9]{32}-[0-9]+$/, SLUG=/^[a-z0-9][a-z0-9-]{0,39}$/;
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
  if(!/^1220[a-f0-9]{64}$/.test(phase.build))fail('archive-pin-invalid');
  const binary=await beneath(config.worldsRoot,join(config.worldsRoot,'builds',phase.build,'worldd'));
  if(`1220${sha(await data(binary,256<<20))}`!==phase.build)fail('archive-build-mismatch');
  const checkpoints=await beneath(world,join(world,WORLD_PARTS.checkpoints));
  if(!(await readdir(checkpoints)).length)fail('archive-data-missing');
  const registry=JSON.parse(await data(await beneath(config.placement,join(config.placement,'authority.json'))));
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
async function checkSaved(config,phase,saved,store) {
  const actual=await identity(config,phase,store);
  if(saved.metadataHash!==actual.metadataHash||saved.factsHash!==actual.factsHash||saved.build!==actual.build)fail('archive-data-mismatch');
  if(saved.format!=='souls/world-archive/1'||saved.instance!==instance(phase)||saved.world!==phase.world
      ||saved.creator!==phase.creator||saved.creator_generation!==phase.creator_generation
      ||saved.generation!==(phase.action==='archive'?phase.generation:phase.generation-1)||!saved.routes?.[phase.world])fail('archive-receipt-mismatch');
  const expectedPrefix=`/s/w/${instance(phase)}/`;
  for(const [slug,row]of Object.entries(saved.routes))if(!SLUG.test(slug)||!row.stream.startsWith(expectedPrefix))fail('archive-address-mismatch');
}

async function retainedReceipt(config,phase,store) {
  const id=instance(phase);
  try{return await receipt(config,id);}catch(error){if(error.code!=='ENOENT')throw error;}
  const saved=JSON.parse(await data(await beneath(config.backup,join(config.backup,'archives',id))));
  await checkSaved(config,phase,saved,store);
  const current=readWorldRoutes(config.worldRoutes);
  for(const [name,row]of Object.entries(saved.routes)) {
    if(!current[name]||['gateway','stream','history','canonical'].some(key=>current[name][key]!==row[key]))fail('archive-address-occupied');
  }
  await protectedAtomic(join(config.placement,'archives',id),saved);return saved;
}

/** Same oneshot as creation, invoked only after its inbox item has been retained. */
export async function archiveRequest(config,request,{getState=state,run=system,probe=ready,mirror=mirrorReceipt,store,unitWait}={}) {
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
      await protectedAtomic(join(config.placement,'archives',id),saved);
    }
    await checkSaved(config,phase,saved,store);
    await routes(config,saved.routes,true);
    await run('/usr/bin/systemctl',['start','souls-routes.service']);
    if(!same(phase,await getState(config,['get',phase.world])))fail('archive-stale');
    await mirror(config,id);
    await getState(config,['finish',phase.world,phase.request]);return true;
  }
  let saved;
  try {
    const {world}=await identity(config,phase,store);
    saved=await retainedReceipt(config,phase,store);await checkSaved(config,phase,saved,store);
    // No world output is overwritten on restore; all data/address validation precedes the first start.
    await routes(config,saved.routes,true);
    if(!same(phase,await getState(config,['get',phase.world])))fail('archive-stale');
    const fencePath=await beneath(config.placement,join(config.placement,'archived',id),{missing:true});
    await unlink(fencePath).catch(error=>{if(error.code!=='ENOENT')throw error;});
    await run('/usr/bin/systemctl',['start',`worldd@${id}`]);
    await run('/usr/bin/systemctl',['start',`souls-gateway@${id}`]);
    const registry=JSON.parse(await data(join(config.placement,'authority.json')));
    await probe(config,world,registry.worlds[phase.world].port);
    await routes(config,saved.routes,false);
    await run('/usr/bin/systemctl',['start','souls-routes.service']);
    if(!same(phase,await getState(config,['get',phase.world])))fail('archive-stale');
    await mirror(config,id);
    await getState(config,['finish',phase.world,phase.request]);return true;
  } catch(error) {
    await fence(config,phase);
    try{await inactive(run,id);if(saved)await routes(config,saved.routes,true);await run('/usr/bin/systemctl',['start','souls-routes.service']);await getState(config,['recover',phase.world,phase.request]);}
    catch{fail('archive-containment-pending');}
    throw error;
  }
}

async function mirrorReceipt(config,id) {
  await capture(process.execPath,[fileURLToPath(import.meta.url),'--as-souls','mirror',id],{PATH:'/usr/bin:/bin',BRAIN_MODE:'fake'});
}
/** Holds the lock that keeps a release and this command apart, and gives what lets go of it. A release takes
 *  `release.lock` whole for its move, its placement (the pause of new worlds), its rollback and a reseed; this takes it
 *  shared, so a release that starts meanwhile is refused at once. The lock is a child's, whose input ends with this
 *  process: it is never left behind. Where nobody can say whether a release runs, it is refused too. */
export async function heldFromRelease(config,flock='/usr/bin/flock') {
  const child=spawn(flock,['-n','-s',join(config.worldsRoot,'release.lock'),'/bin/sh','-c','echo held && exec cat'],{stdio:['pipe','pipe','ignore'],env:{PATH:'/usr/bin:/bin'}});
  child.stdin.on('error',()=>{});
  const ended=new Promise(ok=>{child.once('error',error=>ok(error.code));child.once('close',code=>ok(code));});
  const late=setTimeout(()=>child.kill('SIGKILL'),10_000);
  const got=await Promise.race([new Promise(ok=>child.stdout.once('data',()=>ok('held'))),ended]);
  clearTimeout(late);
  if(got===1)refuse('archive-release-running',{detail:'a release moves worlds or pauses new ones: run this again when it has ended'});
  if(got!=='held')refuse('archive-release-unknown',{detail:`whether a release runs could not be asked (${flock}: ${got})`});
  const release=async()=>{child.stdin.end();await ended;};
  try{await lstat(join(config.library,'.placement.renaming'));}catch(error){if(error.code==='ENOENT')return release;await release();throw error;}
  await release();
  refuse('archive-release-halted',{detail:'a release stopped while it paused new worlds: end it first with release.sh placement <sha> run'});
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
    '  It needs a world that starts: one that does not start on the build it has now stays archived, its data kept.',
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
    const rested=async()=>{
      try{await lstat(join(config.placement,'requests',mark.request));return false;}catch(error){if(error.code!=='ENOENT')return false;}
      return stopped(run,'souls-place.service',unitWait??UNIT_WAIT).catch(()=>false);
    };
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
  const {getState=state,run=system,uid=process.getuid?.(),store,hold=heldFromRelease}=options;
  if(uid!==0)fail('archive-root-only');
  if(args.length===1&&args[0]==='list')return getState(config,['list']);
  if(args[0]==='archive')return operatorArchive(config,args,{...options,getState,run,store,hold});
  if(args.length!==2||args[0]!=='restore'||!SLUG.test(args[1]))fail('archive-arguments-invalid');
  const release=await hold(config);
  try{return await operatorRestore(config,args[1],{getState,run,store});}finally{await release();}
}

async function operatorRestore(config,world,{getState,run,store}) {
  let phase=await getState(config,['get',world]);
  if(phase.action==='restore'&&phase.state==='active') {
    const path=await beneath(config.placement,join(config.placement,'archived',instance(phase)),{missing:true});
    let kept;try{kept=JSON.parse(await data(path));}catch(error){if(error.code!=='ENOENT')throw error;}
    if(!kept)return {restored:true,world:phase.world};
    if(kept.format!=='souls/archive-fence/1'||kept.instance!==instance(phase)||kept.request!==phase.request||kept.generation!==phase.generation)fail('archive-fence-invalid');
    phase=await getState(config,['recover',phase.world,phase.request]);
  }
  await identity(config,phase,store);
  // The saved archive generation is still current until the restore CAS below.
  const prior=await retainedReceipt(config,phase,store);await checkSaved(config,phase,prior,store);await addresses(config,prior.routes);
  phase=await getState(config,['restore',phase.world]);
  await queue(config,phase,run);
  const until=Date.now()+90_000;
  while(Date.now()<until) {
    const current=await getState(config,['get',phase.world]);
    if(!same(phase,current))fail('archive-stale');
    if(current.state==='active')return {restored:true,world:phase.world};
    await new Promise(ok=>setTimeout(ok,200));
  }
  fail('archive-restore-pending');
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
      if(args[0]==='mirror'&&args.length===2&&INSTANCE.test(args[1])) {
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
