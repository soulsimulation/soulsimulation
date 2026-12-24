import assert from 'node:assert/strict';
import { test } from 'node:test';
import { existsSync } from 'node:fs';
import { spawn, spawnSync } from 'node:child_process';
import { mkdtemp, mkdir, writeFile, readFile, readdir, rename, rm, lstat } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { archiveRequest, asks, operator, heldFromRelease } from './archive-world.mjs';
import { PARTS } from './archive-data.mjs';
import { readWorldRoutes } from '../origin/world-routes.mjs';
import { updateWorldRoute } from './proxy/route-config.mjs';

const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const json=async(path,value)=>{await mkdir(resolve(path,'..'),{recursive:true});await writeFile(path,JSON.stringify(value));};
const cbor=value=>{const head=(m,n)=>Buffer.from(n<24?[m*32+n]:[m*32+24,n]);if(typeof value==='number')return head(0,value);if(Buffer.isBuffer(value))return Buffer.concat([head(2,value.length),value]);if(Array.isArray(value))return Buffer.concat([head(4,value.length),...value.map(cbor)]);return Buffer.concat([head(5,value.size),...[...value].flatMap(([k,v])=>[cbor(k),cbor(v)])]);};
async function fixture(){
  const base=resolve('.local');await mkdir(base,{recursive:true});const dir=await mkdtemp(join(base,'w17-archive-'));
  const lineage='1'.repeat(32),scope='2'.repeat(32),founder=`${'3'.repeat(32)}:0`,creator=`${'4'.repeat(32)}:0`,id=`${lineage}-${scope}-0`;
  const binary=Buffer.from('bounded hash-pinned fixture; never executed');const build=`1220${hash(binary)}`;
  const config={format:'souls/placement/1',build,worldsRoot:join(dir,'worlds'),templates:join(dir,'templates'),library:join(dir,'library'),placement:join(dir,'protected'),backup:join(dir,'backup'),worldRoutes:join(dir,'routes/worlds.json'),routesOut:join(dir,'route-output'),portFirst:7500,portLast:7502,directory:'http://localhost:7310',originUpstream:'http://localhost:7320'};
  const world=join(config.worldsRoot,'worlds',id);
  for(const path of [world,join(world,'checkpoints'),join(config.worldsRoot,'builds',build),...['archived','archives','requests'].map(p=>join(config.placement,p))])await mkdir(path,{recursive:true});
  await json(join(world,'world.json'),{name:id,creator:founder.replace(':','-')});await writeFile(join(world,'facts.json'),'public fixture facts');await writeFile(join(world,'log'),'canonical-source-placeholder; focused lifecycle test only');await writeFile(join(world,'checkpoints','ckpt-00000000000000000000'),'checkpoint-placeholder; never replayed');
  await writeFile(join(world,'tokens'),'owned hash fixture');await writeFile(join(config.worldsRoot,'builds',build,'worldd'),binary);
  await json(join(config.placement,'authority.json'),{format:'souls/world-authority/1',worldsRoot:config.worldsRoot,worlds:{garden:{instance:id,lineage,zone:`${scope}:0`,creator:founder,port:7500}}});
  const named=join(config.worldsRoot,'directory/world-name/garden');await mkdir(resolve(named,'..'),{recursive:true});await writeFile(named,cbor(new Map([[1,Buffer.from('garden')],[2,Buffer.from(lineage,'hex')],[3,[Buffer.from(scope,'hex'),0]],[4,[Buffer.from('3'.repeat(32),'hex'),0]],[5,Buffer.from('e'.repeat(32),'hex')]])));
  const route={gateway:'http://127.0.0.1:7500',stream:`/s/w/${id}/views/public/`,history:`/s/w/${id}/history/`,canonical:true};
  await json(config.worldRoutes,{schema:'souls/world-routes/1',worlds:{garden:route,'old-garden':route,other:{gateway:'http://127.0.0.1:7501',stream:'/s/other/',canonical:false}}});
  let phase={world:'garden',lineage,zone:`${scope}:0`,creator,creator_generation:1,generation:1,request:'a'.repeat(64),action:'archive',state:'archiving',build};
  const units=new Set([`worldd@${id}`,`souls-gateway@${id}`]),calls=[];let failProbe=false,failFinish=false,failAfterFinish=false,others=0,own=0,countAgain=null;const asked=[];
  const getState=async(_config,args)=>{
    if(args[0]==='list')return phase.state==='active'?[]:[{...phase}];
    if(args[0]==='request')return args[1]===phase.request?{...phase}:null;
    if(args[0]==='get')return {...phase};
    if(args[0]==='archive'){ // supervisor archive-state archive: a look, or the mark after a second count
      asked.push(args.slice(1));
      if(args[1]!==phase.world)return {refused:'world-missing',detail:'world not found'};
      if(args.length===2)return {phase:{...phase},...(phase.state==='active'?{souls:others+own,others}:{souls:null,others:null})};
      assert.equal(args[2],phase.world);
      if(phase.state==='active') {
        if(countAgain!==null){others=countAgain;countAgain=null;}const now=others+own;if(String(now)!==args[3])return {refused:'archive-souls-changed',detail:String(now)};
        phase={...phase,generation:phase.generation+1,request:hash(`archive ${phase.generation+1}`),action:'archive',state:'archiving'};
      }
      return {phase:{...phase},souls:null,others:null};
    }
    if(args[0]==='restore'){if(phase.state==='archived')phase={...phase,generation:phase.generation+1,request:'b'.repeat(64),action:'restore',state:'restoring'};return {...phase};}
    if(args[0]==='recover'){assert.equal(args[2],phase.request);phase={...phase,state:'restoring'};return {...phase};}
    assert.equal(args[0],'finish');assert.equal(args[2],phase.request);if(failFinish&&phase.action==='restore')throw Error('fixture-final-cas-offline');phase={...phase,state:phase.action==='archive'?'archived':'active'};if(failAfterFinish&&phase.action==='restore')throw Error('fixture-final-reply-lost');return {...phase};
  };
  const mirror=async()=>{const p=join(config.backup,'archives',id);await mkdir(resolve(p,'..'),{recursive:true});await writeFile(p,await readFile(join(config.placement,'archives',id)));};
  const probe=async()=>{assert.ok(units.has(`worldd@${id}`));assert.ok(units.has(`souls-gateway@${id}`));if(failProbe)throw Error('fixture-probe-offline');};
  // The log's own reader stands in here: a record is a line, so what follows the last line's end is a torn one.
  const asking=[];let unread=null,rehearsal=null,onStart=null,readable=true;
  const ask={
    logged:async()=>{if(!readable)throw Error('archive-data-deadline');const bytes=await readFile(join(world,'log')),end=bytes.lastIndexOf(10)+1;return {from:0,end,whole:true,sha256:hash(bytes.subarray(0,end))};},
    reads:async(_c,at,b,wrote)=>{assert.equal(at,id);asking.push(['reads',b,...wrote]);return unread;},
    rehearse:async(_c,at,b)=>{assert.equal(at,id);assert.equal(units.size,0);asking.push(['rehearse',b]);return rehearsal;},
    unhold:async(_c,at)=>{assert.equal(at,id);asking.push(['unhold']);},
  };
  const options={getState,mirror,probe,hold:async()=>async()=>{},alone:async()=>async()=>{},ask,run:async(program,args)=>{
    assert.equal(program,'/usr/bin/systemctl');calls.push([...args]);
    if(args[0]==='stop'){units.delete(args[1]);return;}
    if(args[0]==='show')return `ActiveState=${units.has(args[1])?'active':'inactive'}\nMainPID=${units.has(args[1])?'123':'0'}\n`;
    assert.equal(args[0],'start');
    if(args[1]==='souls-place.service'){await archiveRequest(config,phase.request,options);return;}
    if(args[1]==='souls-routes.service')return;
    assert.ok([`worldd@${id}`,`souls-gateway@${id}`].includes(args[1]));units.add(args[1]);if(args[1]===`worldd@${id}`&&onStart)await onStart();
  }};
  const immutable=Object.fromEntries(await Promise.all(['world.json','facts.json','log','tokens'].map(async name=>[name,hash(await readFile(join(world,name)))])));
  return {config,dir,world,id,options,calls,units,immutable,asked,asking,set unread(v){unread=v;},set rehearsal(v){rehearsal=v;},set onStart(v){onStart=v;},set readable(v){readable=v;},async pin(text){const bytes=Buffer.from(text),b=`1220${hash(bytes)}`;await mkdir(join(config.worldsRoot,'builds',b),{recursive:true});await writeFile(join(config.worldsRoot,'builds',b,'worldd'),bytes);phase={...phase,build:b};return b;},never(){phase={...phase,generation:0,request:'',action:'',state:'active'};},set others(value){others=value;},set own(value){own=value;},set countAgain(value){countAgain=value;},nextOwnerArchive(){phase={...phase,creator:`${'5'.repeat(32)}:0`,creator_generation:2,generation:1,request:'d'.repeat(64),action:'archive',state:'archiving'};},get phase(){return phase;},set failProbe(value){failProbe=value;},set failFinish(value){failFinish=value;},set failAfterFinish(value){failAfterFinish=value;}};
}
async function unchanged(f){for(const[name,expected]of Object.entries(f.immutable))assert.equal(hash(await readFile(join(f.world,name))),expected,name);}

test('W17 exact current-owner identity stops both units, retains aliases and repeats without deleting data',async()=>{
  const f=await fixture();try{
    const other=readWorldRoutes(f.config.worldRoutes).other;
    assert.equal(await archiveRequest(f.config,f.phase.request,f.options),true);assert.equal(f.phase.state,'archived');assert.equal(f.units.size,0);
    assert.equal((await lstat(join(f.config.placement,'archived',f.id))).mode&0o777,0o640);
    const routes=readWorldRoutes(f.config.worldRoutes);assert.equal(routes.garden.archived,true);assert.equal(routes['old-garden'].archived,true);assert.deepEqual(routes.other,other);
    assert.equal(await archiveRequest(f.config,f.phase.request,f.options),true);await unchanged(f);
    assert.deepEqual(JSON.parse(await readFile(join(f.config.backup,'archives',f.id))),JSON.parse(await readFile(join(f.config.placement,'archives',f.id))));
    const before=f.calls.length;assert.equal(await archiveRequest(f.config,'c'.repeat(64),f.options),false);assert.equal(f.calls.length,before,'stale inbox has no privileged action');
  }finally{await rm(f.dir,{recursive:true,force:true});}
});

test('#7507 a fenced world that is already down archives: a unit that failed and has no process counts as stopped',async()=>{
  const f=await fixture();try{
    await writeFile(join(f.config.placement,'archived',f.id),JSON.stringify({format:'souls/archive-fence/1',instance:f.id,request:f.phase.request,generation:1}));
    // Both units gave up starting (their fence refused them) and `stop` leaves a failed unit failed.
    f.units.clear();const run=f.options.run,shown=[];
    const options={...f.options,run:async(program,args)=>args[0]==='show'?(shown.push(args[1]),'ActiveState=failed\nMainPID=0\n'):run(program,args)};
    assert.equal(await archiveRequest(f.config,f.phase.request,options),true);assert.equal(f.phase.state,'archived');
    assert.deepEqual(shown,[`souls-gateway@${f.id}`,`worldd@${f.id}`]);assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,true);await unchanged(f);
  }finally{await rm(f.dir,{recursive:true,force:true});}
});

test('W17 failed restore re-fences and stops both; repeated operator restores exact identity from validated backup',async()=>{
  const f=await fixture();try{
    await archiveRequest(f.config,f.phase.request,f.options);
    await assert.rejects(operator(f.config,['restore','garden'],{...f.options,uid:501}),/root-only/);
    await rm(join(f.config.placement,'archives',f.id));f.failProbe=true;
    await assert.rejects(operator(f.config,['restore','garden'],{...f.options,uid:0}),/probe-offline/);
    assert.equal(f.phase.state,'restoring');assert.equal(f.units.size,0);assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,true);
    assert.ok((await lstat(join(f.config.placement,'archived',f.id))).isFile());await unchanged(f);
    f.failProbe=false;f.failFinish=true;
    await assert.rejects(operator(f.config,['restore','garden'],{...f.options,uid:0}),/final-cas-offline/);
    assert.equal(f.phase.state,'restoring');assert.equal(f.units.size,0);assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,true);
    f.failFinish=false;f.failAfterFinish=true;
    await assert.rejects(operator(f.config,['restore','garden'],{...f.options,uid:0}),/final-reply-lost/);
    assert.equal(f.phase.state,'restoring');assert.equal(f.units.size,0);assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,true);
    f.failAfterFinish=false;assert.deepEqual(await operator(f.config,['restore','garden'],{...f.options,uid:0}),{restored:true,world:'garden'});
    assert.equal(f.phase.state,'active');assert.equal(f.units.size,2);assert.equal(readWorldRoutes(f.config.worldRoutes)['old-garden'].archived,false);
    const calls=f.calls.length;assert.deepEqual(await operator(f.config,['restore','garden'],{...f.options,uid:0}),{restored:true,world:'garden'});assert.equal(f.calls.length,calls);
    await unchanged(f);
    const prior=JSON.parse(await readFile(join(f.config.placement,'archives',f.id)));
    f.nextOwnerArchive();assert.equal(f.phase.generation,prior.generation,'handoff removes the prior active row; operation generation restarts');
    assert.notEqual(f.phase.creator,prior.creator);
    await archiveRequest(f.config,f.phase.request,f.options);
    const current=JSON.parse(await readFile(join(f.config.placement,'archives',f.id)));
    assert.equal(current.creator,f.phase.creator);assert.equal(current.creator_generation,2);assert.equal(current.generation,1);
    assert.equal(f.phase.state,'archived');assert.equal(f.units.size,0);await unchanged(f);
  }finally{await rm(f.dir,{recursive:true,force:true});}
});

test('W17 missing data or occupied address refuses restore before CAS/start and preserves foreign route',async()=>{
  const f=await fixture();try{
    await archiveRequest(f.config,f.phase.request,f.options);const request=f.phase.request;
    await rm(join(f.world,'facts.json'));await assert.rejects(operator(f.config,['restore','garden'],{...f.options,uid:0}),{code:'ENOENT'});
    assert.equal(f.phase.state,'archived');assert.equal(f.phase.request,request);assert.equal(f.units.size,0);
    await writeFile(join(f.world,'facts.json'),'public fixture facts');
    await updateWorldRoute(f.config.worldRoutes,'old-garden',{gateway:'http://127.0.0.1:7502'});
    const foreign=readWorldRoutes(f.config.worldRoutes)['old-garden'];await assert.rejects(operator(f.config,['restore','garden'],{...f.options,uid:0}),/address-occupied/);
    assert.deepEqual(readWorldRoutes(f.config.worldRoutes)['old-garden'],foreign);assert.equal(f.phase.state,'archived');await unchanged(f);
  }finally{await rm(f.dir,{recursive:true,force:true});}
});

test('a routes lock left by a dead writer holds up neither archive nor restore; one that may be held leaves the world shut, and the next try ends it',async()=>{
  const f=await fixture();const lock=`${f.config.worldRoutes}.lock`;try{
    // the pid of a process that has ended, in the words a writer that was killed leaves
    const mine=()=>new Promise((ok,no)=>{const child=spawn(process.execPath,['--input-type=module','-e',`import {lstatSync} from 'node:fs';import {updateWorldRoute} from ${JSON.stringify(new URL('./proxy/route-config.mjs',import.meta.url).href)};
      const see=()=>{try{lstatSync(${JSON.stringify(lock)});process.kill(process.pid,'SIGKILL');}catch{}setImmediate(see);};see();await updateWorldRoute(${JSON.stringify(f.config.worldRoutes)},'other',{canonical:false});`]);child.once('error',no);child.once('close',ok);});
    await mine();assert.ok((await lstat(lock)).isSymbolicLink());
    await archiveRequest(f.config,f.phase.request,f.options);assert.equal(f.phase.state,'archived');assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,true);
    await mkdir(lock); // an older writer's folder: nobody can tell whose
    await assert.rejects(operator(f.config,['restore','garden'],{...f.options,uid:0}));
    assert.equal(f.units.size,0,'stopped');assert.equal((await lstat(join(f.config.placement,'archived',f.id))).isFile(),true,'and fenced against a start');
    assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,true,'and still archived by its row');
    await rm(lock,{recursive:true});await mine();
    await operator(f.config,['restore','garden'],{...f.options,uid:0});
    assert.equal(f.phase.state,'active');assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,false);await unchanged(f);
  }finally{await rm(f.dir,{recursive:true,force:true});}
});

test('#1960 B7: on a bucket the archive reads the name record there, never the folder',async()=>{
  const f=await fixture();try{
    const named=join(f.config.worldsRoot,'directory/world-name/garden'),bytes=await readFile(named);await rm(named);
    const keys=[],store={kind:'bucket',get:async key=>{keys.push(key);if(key==='world-name/garden')return bytes;throw Object.assign(Error('absent'),{code:'ENOENT'});}};
    assert.equal(await archiveRequest(f.config,f.phase.request,{...f.options,store}),true);assert.equal(f.phase.state,'archived');
    assert.ok(keys.length>0&&keys.every(k=>k==='world-name/garden'));
    await assert.rejects(archiveRequest(f.config,f.phase.request,f.options),{code:'ENOENT'},'the folder has no record: the folder is not read on a bucket');
  }finally{await rm(f.dir,{recursive:true,force:true});}
});

// #8083: the operator's archive. `said` is what it tells the operator; the row has never been archived.
async function operated(){const f=await fixture();f.never();const said=[];
  const ask=(args,more={})=>operator(f.config,['archive',...args],{...f.options,uid:0,say:line=>said.push(line),every:5,wait:2000,...more});
  const refusal=async(args,more)=>{try{await ask(args,more);}catch(error){return {refused:error.message,...error.more};}assert.fail(`archive ${args.join(' ')} was not refused`);};
  // Nothing happened: the row, both units, the addresses, no fence, no request, no systemd call.
  const nothing=async()=>{
    assert.equal(f.phase.state,'active');assert.equal(f.units.size,2);assert.deepEqual(f.calls,[]);assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,false);
    for(const folder of ['archived','archives','requests'])assert.deepEqual(await readdir(join(f.config.placement,folder)),[]);
    await unchanged(f);
  };
  return Object.assign(f,{said,ask,refusal,nothing,done:()=>rm(f.dir,{recursive:true,force:true})});
}
const UNDO='node /usr/local/lib/souls/ops/archive-world.mjs restore garden';

const FIRST='node /usr/local/lib/souls/ops/archive-world.mjs archive garden --confirm garden --souls 3';
test('#8083 it always tells first: what will happen, to how many Souls, whom nobody tells, and how to undo it',async()=>{
  const f=await operated();try{
    f.others=2;f.own=1;
    // The exact name alone is not enough: the number comes from what it said.
    for(const args of [['garden'],['garden','--confirm','garden'],['garden','--souls','3'],['garden','--confirm','Garden','--souls','3'],['garden','--confirm','old-garden','--souls','3']]) {
      f.said.length=0;assert.deepEqual(await f.refusal(args),{refused:'archive-confirmation',world:'garden',next:FIRST});
      const text=f.said.join('\n');
      for(const part of ['garden, old-garden','goes offline','No Soul is retired','Souls that live there: 3, of other people 2, of its creator 1','Nobody gets a notice',`To undo it: ${UNDO}`,'needs a world that starts'])assert.ok(text.includes(part),part);
    }
    assert.ok(f.asked.every(args=>args.length===1),'only looks');await f.nothing();
    for(const args of [[],['Garden!'],['garden','--confirm'],['garden','--force','garden'],['garden','--souls','-1'],['garden','--souls','1','--souls','2']])assert.equal((await f.refusal(args)).refused,'archive-arguments-invalid');
    assert.equal((await f.refusal(['garden','--confirm','garden','--souls','3'],{uid:501})).refused,'archive-root-only');await f.nothing();
  }finally{await f.done();}
});

test('#8083 a number of Souls that is not true any more is refused with the new plan, also between the count and the mark',async()=>{
  const f=await operated();try{
    f.others=2;f.own=1;
    for(const told of ['0','2','4'])assert.deepEqual(await f.refusal(['garden','--confirm','garden','--souls',told]),{refused:'archive-souls-changed',world:'garden',souls:3,next:FIRST});
    f.countAgain=4;f.said.length=0;
    assert.deepEqual(await f.refusal(['garden','--confirm','garden','--souls','3']),{refused:'archive-souls-changed',world:'garden',souls:5,next:FIRST.replace('3','5')});
    assert.ok(f.said.at(-4).includes('Souls that live there: 5, of other people 4, of its creator 1'),f.said.join('\n'));
    await f.nothing();
    const unknown=async(config,args)=>args[0]==='archive'?{refused:'archive-souls-unknown',detail:'no answer'}:f.options.getState(config,args);
    assert.deepEqual(await f.refusal(['garden','--confirm','garden','--souls','5'],{getState:unknown}),{refused:'archive-souls-unknown',world:'garden',detail:'no answer'});await f.nothing();
    assert.deepEqual(await f.ask(['garden','--confirm','garden','--souls','5']),{archived:true,world:'garden',undo:UNDO});
  }finally{await f.done();}
});

test('#8083 the answer to the mark is lost: it says what stands, made or not, and the same command goes on',async()=>{
  const f=await operated();try{
    const args=['garden','--confirm','garden','--souls','0'],next=`node /usr/local/lib/souls/ops/archive-world.mjs archive ${args.join(' ')}`;
    const lost=made=>async(config,asked)=>{if(asked.length===4){if(made)await f.options.getState(config,asked);throw Error('archive-command-deadline');}return f.options.getState(config,asked);};
    const open=['fenced against a start','gateway stopped','world stopped','receipt kept','addresses say archived','receipt copied to the backup','archived on the world list'];
    const stands={refused:'archive-unfinished',world:'garden',detail:'archive-command-deadline',unseen:{},next};
    assert.deepEqual(await f.refusal(args,{getState:lost(false)}),{...stands,done:[],open:['marked on the world list',...open]});assert.equal(f.phase.state,'active');
    assert.deepEqual(await f.refusal(args,{getState:lost(true)}),{...stands,done:['marked on the world list'],open});assert.equal(f.phase.state,'archiving');
    const {request}=f.phase;assert.equal(f.units.size,2);
    assert.equal((await f.ask(args)).archived,true);assert.equal(f.phase.request,request);await unchanged(f);
  }finally{await f.done();}
});

test('#8083 one lock keeps a release and an archive apart: refused before the mark, held until its answer, then let go',async()=>{
  const f=await operated();try{
    const args=['garden','--confirm','garden','--souls','0'],flock=async(name,body)=>{const path=join(f.dir,name);await writeFile(path,`#!/bin/sh\n${body}\n`,{mode:0o755});return config=>heldFromRelease(config,path);};
    // Stand-ins for flock: a release has the lock, flock fails, there is none, and one that takes it.
    for(const [hold,refused]of [[await flock('busy','exit 1'),'archive-release-running'],[await flock('broken','exit 66'),'archive-release-unknown'],[config=>heldFromRelease(config,join(f.dir,'none')),'archive-release-unknown']]) {
      const said=await f.refusal(args,{hold});assert.equal(said.refused,refused);assert.ok(said.next.endsWith('--souls 0'));
      await assert.rejects(operator(f.config,['restore','garden'],{...f.options,uid:0,hold}),{message:refused});
    }
    const lock=join(f.config.worldsRoot,'release.lock'),taken=join(f.dir,'taken');
    const free=await flock('free',`[ "$1 $2 $3" = "-n -s ${lock}" ] || exit 9\nshift 3\necho x > ${taken}\n"$@"\nrm ${taken}`);
    // One that died in its pause of new worlds left its list: the way out is named, and the lock is let go.
    const list=join(f.config.library,'.placement.renaming');await json(list,0);
    const halted=await f.refusal(args,{hold:free});assert.equal(halted.refused,'archive-release-halted');assert.match(halted.detail,/release\.sh placement <sha> run/);assert.equal(existsSync(taken),false);await rm(list);
    await f.nothing();
    // Only a look holds nothing; the archive holds it from the mark to the end, and lets go of it after a refusal too.
    await f.refusal(['garden'],{hold:()=>assert.fail('a look takes no lock')});
    const held=[],getState=async(config,asked)=>{if(asked.length===4||asked[0]==='finish')held.push(existsSync(taken));return f.options.getState(config,asked);};
    f.countAgain=1;assert.equal((await f.refusal(args,{hold:free,getState})).refused,'archive-souls-changed');assert.equal(existsSync(taken),false);
    f.options.getState=(old=>async(config,asked)=>{if(asked[0]==='finish')held.push(existsSync(taken));return old(config,asked);})(f.options.getState);
    assert.equal((await f.ask(['garden','--confirm','garden','--souls','1'],{hold:free,getState})).archived,true);
    assert.deepEqual(held,[true,true,true]);assert.equal(existsSync(taken),false);await unchanged(f);
  }finally{await f.done();}
});

test('#8083 the real flock: a release\'s whole lock refuses it, and its own shared one refuses a release',{skip:!existsSync('/usr/bin/flock')},async()=>{
  const f=await operated();try{
    const lock=join(f.config.worldsRoot,'release.lock'),whole=(...then)=>spawnSync('/usr/bin/flock',['-n','-x',lock,...then],{encoding:'utf8'});
    const release=await heldFromRelease(f.config);assert.equal(whole('true').status,1);await release();assert.equal(whole('true').status,0);
    const inside=`import(${JSON.stringify(resolve(import.meta.dirname,'archive-world.mjs'))}).then(m=>m.heldFromRelease(${JSON.stringify(f.config)})).catch(e=>console.log(e.message))`;
    assert.equal(whole(process.execPath,'-e',inside).stdout.trim(),'archive-release-running');
  }finally{await f.done();}
});

test('#8083 a slug of no world, of several, of a world elsewhere or without its data is refused before anything changes',async()=>{
  const f=await operated();try{
    const args=['garden','--confirm','garden','--souls','0'];
    assert.equal((await f.refusal(['old-garden','--confirm','old-garden','--souls','0'])).refused,'world-missing');
    const several=async(config,args)=>args[0]==='archive'?{refused:'archive-name-several',detail:'more than one world has this name'}:f.options.getState(config,args);
    assert.equal((await f.refusal(args,{getState:several})).refused,'archive-name-several');
    const kept=await readFile(f.config.worldRoutes),map=JSON.parse(kept);
    await json(f.config.worldRoutes,{...map,worlds:{...map.worlds,garden:map.worlds.other}});
    assert.equal((await f.refusal(args)).refused,'archive-name-several','its address leads to another world');
    await writeFile(f.config.worldRoutes,kept);
    // A world that never got as far as its log cannot be checked on its way back, so it is not taken down this way.
    await rename(join(f.world,'log'),join(f.dir,'log'));
    assert.deepEqual(await f.refusal(args),{refused:'archive-data-missing',world:'garden',detail:'missing: log'});
    await rename(join(f.dir,'log'),join(f.world,'log'));
    await rename(f.world,join(f.dir,'away'));assert.equal((await f.refusal(args)).refused,'archive-not-here');await rename(join(f.dir,'away'),f.world);
    await f.nothing();
  }finally{await f.done();}
});

test('#8083 there and back: an operator\'s archive is restored by the same command as any other, with the same data',async()=>{
  const f=await operated();try{
    assert.deepEqual(await f.ask(['garden','--confirm','garden','--souls','0']),{archived:true,world:'garden',undo:UNDO});
    assert.equal(f.phase.state,'archived');assert.equal(f.units.size,0);assert.equal(readWorldRoutes(f.config.worldRoutes)['old-garden'].archived,true);
    const calls=f.calls.length;
    assert.deepEqual(await f.refusal(['garden','--confirm','garden','--souls','0']),{refused:'archive-already',world:'garden',undo:UNDO});assert.equal(f.calls.length,calls);
    assert.deepEqual(await operator(f.config,['restore','garden'],{...f.options,uid:0}),{restored:true,world:'garden'});
    assert.equal(f.phase.state,'active');assert.equal(f.units.size,2);assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,false);await unchanged(f);
    assert.equal((await f.ask(['garden','--confirm','garden','--souls','0'])).archived,true,'and again');await unchanged(f);
  }finally{await f.done();}
});

test('#8083 a crash-looping world that never answered is archived: its units are down once they are stopped',async()=>{
  const f=await operated();try{
    // systemd starts the world again and again until it is told to stop; its gateway was never started.
    const looping=new Set([`worldd@${f.id}`]),run=f.options.run;f.units.clear();
    f.options.run=async(program,args)=>{
      if(args[0]==='stop')looping.delete(args[1]);
      if(args[0]==='show'&&args[1]===`worldd@${f.id}`)return looping.has(args[1])?'ActiveState=activating\nMainPID=0\n':'ActiveState=failed\nMainPID=0\n';
      return run(program,args);
    };
    assert.equal((await f.ask(['garden','--confirm','garden','--souls','0'])).archived,true);assert.equal(looping.size,0);await unchanged(f);
  }finally{await f.done();}
});

test('#8083 stopped half way it names what is done, what is open and what it could not see; the same command goes on',async()=>{
  const f=await operated();try{
    // The world's unit gives no answer at all; as the real unit does, the oneshot ends without error and logs why.
    const run=f.options.run;let silent=true,logged;
    f.options.unitWait=30;
    f.options.run=async(program,args)=>{
      if(args[1]==='souls-place.service'){
        if(args[0]==='show')return 'ActiveState=inactive\nMainPID=0\n';
        await rm(join(f.config.placement,'requests',f.phase.request));
        try{await archiveRequest(f.config,f.phase.request,f.options);}catch(error){logged=error.message;}
        return;
      }
      if(silent&&args[0]==='show'&&args[1]===`worldd@${f.id}`)return new Promise(()=>{});
      return run(program,args);
    };
    const began=Date.now(),said=await f.refusal(['garden','--confirm','garden','--souls','0']);
    assert.ok(Date.now()-began<1500,'no wait without end');assert.equal(logged,'archive-command-deadline');
    assert.deepEqual(said,{refused:'archive-unfinished',world:'garden',done:['marked on the world list','fenced against a start','gateway stopped'],
      open:['receipt kept','addresses say archived','receipt copied to the backup','archived on the world list'],unseen:{'world stopped':'archive-command-deadline'},
      next:'node /usr/local/lib/souls/ops/archive-world.mjs archive garden --confirm garden --souls 0',log:'journalctl -u souls-place.service -n 20'});
    const {request}=f.phase;assert.equal(f.phase.state,'archiving');await unchanged(f);
    // Someone came in before the mark or not, the archive under way needs no new number.
    f.others=4;silent=false;f.said.length=0;
    assert.equal((await f.ask(['garden','--confirm','garden','--souls','0'])).archived,true);assert.equal(f.phase.request,request,'the same request');
    assert.match(f.said[0],/has begun and has not ended/);await unchanged(f);
  }finally{await f.done();}
});

test('#8083 a oneshot that cannot be started, and a list that no longer answers, end the command with what it knows',async()=>{
  const f=await operated();try{
    let marked=false;const getState=async(config,args)=>{if(args[0]==='get'&&marked)throw Error('archive-command-deadline');const answer=await f.options.getState(config,args);marked||=args.length===4;return answer;};
    const run=async(program,args)=>{if(args[0]==='start')throw Error('placement-command-failed: systemctl start souls-place.service | no');return f.options.run(program,args);};
    const said=await f.refusal(['garden','--confirm','garden','--souls','0'],{getState,run});
    assert.equal(said.refused,'archive-unfinished');assert.match(said.detail,/^placement-command-failed/);assert.deepEqual(said.done,[]);
    assert.deepEqual(said.unseen,{'marked on the world list':'archive-command-deadline','archived on the world list':'archive-command-deadline'});
    assert.ok(said.open.includes('world stopped'));
    assert.equal((await f.ask(['garden','--confirm','garden','--souls','0'])).archived,true);await unchanged(f);
  }finally{await f.done();}
});

// #9704: a world restored on another build than the one it was archived with.
async function archivedWorld(){
  const f=await fixture(),old=f.phase.build;await writeFile(join(f.world,'log'),'one\ntwo\n');
  assert.equal(await archiveRequest(f.config,f.phase.request,f.options),true);
  const kept=async(where='placement')=>JSON.parse(await readFile(join(f.config[where],'archives',f.id)));
  const restore=async(...args)=>{try{return await operator(f.config,['restore','garden',...args],{...f.options,uid:0});}catch(error){return {refused:error.message,...error.more};}};
  // Refused before anything: the row, the units, the fence, the addresses and the receipt are as they were.
  const refused=async(name,...args)=>{
    const was=[f.phase,await kept(),f.calls.filter(c=>c[0]==='start').length],said=await restore(...args);
    assert.equal(said.refused,name,JSON.stringify(said));assert.deepEqual([f.phase,await kept(),f.calls.filter(c=>c[0]==='start').length],was);assert.equal(f.units.size,0);
    assert.ok((await lstat(join(f.config.placement,'archived',f.id))).isFile());return said;
  };
  const down=()=>{assert.equal(f.phase.state,'restoring');assert.equal(f.units.size,0);assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,true);};
  return Object.assign(f,{old,kept,restore,refused,down,log:text=>writeFile(join(f.world,'log'),text),done:()=>rm(f.dir,{recursive:true,force:true})});
}

test('#9704 a world is restored on the build root pinned, let through once by name, and its old pin is kept in the receipt',async()=>{
  const f=await archivedWorld();try{
    assert.deepEqual(Object.keys((await f.kept()).data.parts),['world.json','facts.json','checkpoints'],'the tokens are not in it');
    const now=await f.pin('another build');
    const plain=await f.refused('archive-data-mismatch');
    assert.deepEqual([plain.was,plain.now,plain.next],[f.old,now,`node /usr/local/lib/souls/ops/archive-world.mjs restore garden --build ${now}`]);
    assert.deepEqual(await f.restore('--build',now),{restored:true,world:'garden',was:f.old,now});
    assert.equal(f.phase.state,'active');assert.equal(f.units.size,2);assert.deepEqual(f.asking,[['rehearse',now],['unhold']]);
    for(const where of ['placement','backup']){const kept=await f.kept(where);assert.equal(kept.build,f.old);assert.ok(!('try' in kept)&&!('accepted' in kept));}
    await unchangedBut(f,'log');
  }finally{await f.done();}
});
async function unchangedBut(f,...names){for(const[name,expected]of Object.entries(f.immutable))if(!names.includes(name))assert.equal(hash(await readFile(join(f.world,name))),expected,name);}

test('#9704 each condition that does not hold is refused by its own name, with nothing changed',async()=>{
  const f=await archivedWorld();try{
    await f.refused('archive-build-unchanged','--build',f.old);
    const now=await f.pin('another build');
    await f.refused('archive-arguments-invalid','--build','1220ab');
    await f.refused('archive-build-unpinned','--build',f.old);
    for(const name of ['entries.next','entries.swapping']){await mkdir(join(f.world,name));assert.match((await f.refused('archive-entries-staged','--build',now)).detail,new RegExp(name));await rm(join(f.world,name),{recursive:true});}
    await f.log('one\nTWO\n');assert.match((await f.refused('archive-data-changed','--build',now)).detail,/: log$/);await f.log('one\ntwo\n');
    const ckpt=join(f.world,'checkpoints/ckpt-00000000000000000000'),was=await readFile(ckpt);
    await writeFile(ckpt,'other');assert.match((await f.refused('archive-data-changed','--build',now)).detail,/: checkpoints$/);await writeFile(ckpt,was);
    await mkdir(join(f.world,'hatches'));await writeFile(join(f.world,'hatches/a'),'');assert.match((await f.refused('archive-data-changed','--build',now)).detail,/: hatches$/);await rm(join(f.world,'hatches'),{recursive:true});
    f.rehearsal='rehearsal.not-serving: log-record-unknown';const said=await f.refused('archive-build-cannot-read','--build',now);
    assert.deepEqual([said.was,said.now,said.detail],[f.old,now,'rehearsal.not-serving: log-record-unknown']);f.rehearsal=null;
    const run=f.options.run;f.options.run=async(program,args)=>args[1]==='souls-place.service'&&args[0]==='show'?'ActiveState=activating\nMainPID=9\n':run(program,args);
    await f.refused('archive-restore-running','--build',now);f.options.run=run;
    const file=join(f.config.placement,'archives',f.id),kept=await f.kept();
    await json(file,{...kept,creator:`${'6'.repeat(32)}:0`});await f.refused('archive-receipt-mismatch','--build',now);await json(file,kept);
    // What the directory writes meanwhile, and a record that was being written when the world died, are no change.
    await writeFile(join(f.world,'tokens'),'a new one');await f.log('one\ntwo\nthr');
    assert.equal((await f.restore('--build',now)).restored,true);
  }finally{await f.done();}
});

test('#9704 an archive with no measure of its data is not opened by another build, and the refusal names the way out',async()=>{
  const f=await fixture();try{
    f.readable=false;assert.equal(await archiveRequest(f.config,f.phase.request,f.options),true,'the archive ends without it');f.readable=true;
    const path=join(f.config.placement,'archives',f.id),kept=JSON.parse(await readFile(path));assert.ok(!('data' in kept));assert.equal(kept.unmeasured,'archive-data-deadline');
    const now=await f.pin('another build'),ask=args=>operator(f.config,['restore','garden',...args],{...f.options,uid:0});
    await assert.rejects(ask(['--build',now]),e=>e.message==='archive-data-unrecorded'&&/archive-data-deadline.*way out: pin the old build, restore garden plainly and archive it again/.test(e.more.detail));
    const {unmeasured:_,...before}=kept;await json(path,before);
    await assert.rejects(ask(['--build',now]),e=>/it is from before this was kept/.test(e.more.detail));
    // The plain one works as it did, and makes no measure up when it fails.
    await f.pin('bounded hash-pinned fixture; never executed');f.failProbe=true;await assert.rejects(ask([]),/probe-offline/);
    assert.ok(!('data' in JSON.parse(await readFile(path))));f.failProbe=false;assert.equal((await ask([])).restored,true);
  }finally{await rm(f.dir,{recursive:true,force:true});}
});

test('#9704 a try that failed leaves the world archived, says both builds, and may be made again though it wrote',async()=>{
  const f=await archivedWorld();try{
    const now=await f.pin('another build');let text='one\ntwo\n';
    f.onStart=()=>f.log(text+='more\n');f.failProbe=true;
    const said=await f.restore('--build',now);
    assert.deepEqual([said.refused,said.was,said.now],['fixture-probe-offline',f.old,now]);assert.match(said.detail,/its pin is still the new build/);f.down();
    for(const where of ['placement','backup']){const kept=await f.kept(where);assert.deepEqual([kept.build,kept.wrote,kept.data.log.end],[f.old,[now],text.length]);assert.ok(!('try' in kept)&&!('accepted' in kept));}
    await f.refused('archive-data-mismatch');
    // Now a third build after the second one's records: it must read what the second wrote.
    const third=await f.pin('a third build');f.unread='refused: rollback.schema-unread: x';
    await f.refused('rollback.schema-unread','--build',third);assert.deepEqual(f.asking.at(-1),['reads',third,now]);f.unread=null;
    await f.restore('--build',third);f.down();assert.deepEqual((await f.kept()).wrote,[now,third],'each that wrote, not the last alone');
    // The old pin back: the plain restore asks the same.
    await f.pin('bounded hash-pinned fixture; never executed');f.unread='refused: rollback.schema-unread: x';
    await f.refused('rollback.schema-unread');assert.deepEqual(f.asking.at(-1),['reads',f.old,now,third]);
    f.unread=null;f.failProbe=false;assert.equal((await f.restore()).restored,true);
  }finally{await f.done();}
});

test('#9704 a try that was killed is ended by the next command: stopped, measured, and then begun again',async()=>{
  const f=await archivedWorld();try{
    const now=await f.pin('another build'),run=f.options.run;
    // The oneshot dies once the world runs: nothing after the start happens, and the unit goes on writing.
    f.options.run=async(program,args)=>{
      if(args[1]==='souls-place.service'&&args[0]==='start'){f.options.probe=()=>new Promise(()=>{});void archiveRequest(f.config,f.phase.request,f.options).catch(()=>{});while(f.units.size<2)await new Promise(ok=>setTimeout(ok,5));throw Error('killed');}
      return run(program,args);
    };
    assert.equal((await f.restore('--build',now)).refused,'killed');assert.equal(f.units.size,2);
    assert.deepEqual((await f.kept()).try,{build:now,request:f.phase.request,held:true});await f.log('one\ntwo\nthree\n');
    f.options.run=run;f.options.probe=async()=>{};
    const before=f.calls.length;assert.equal((await f.restore('--build',now)).restored,true);
    const calls=f.calls.slice(before).map(c=>c.join(' ')),stop=calls.indexOf(`stop worldd@${f.id}`);
    assert.ok(stop>=0&&stop<calls.indexOf(`start worldd@${f.id}`),'stopped first');assert.equal(f.phase.state,'active');
  }finally{await f.done();}
});

test('#9704 what is changed while a killed try left its mark never becomes the measure; what a start writes does',async()=>{
  const f=await archivedWorld();try{
    const now=await f.pin('another build'),path=join(f.config.placement,'archives',f.id),mark=async()=>json(path,{...await f.kept(),try:{build:now,request:f.phase.request,held:true}});
    const put=(name,text)=>writeFile(join(f.world,name),text);
    // The start wrote these, and somebody put a file there after it.
    await mark();await f.log('one\ntwo\nthree\n');await put('checkpoints/ckpt-00000000000000000003','new');await put('world.kinds','kinds');await put('header','made');await put('bodies.json','{}');
    assert.match((await f.restore('--build',now)).detail,/: bodies\.json$/);
    let {data,try:tried}=await f.kept();assert.equal(tried,undefined);assert.deepEqual([data.log.end,'bodies.json'in data.parts,'header'in data.parts],[14,false,true]);
    // A header it has is not made again, and the log's old bytes stay as they were.
    await rm(join(f.world,'bodies.json'));await mark();await put('header','other');
    assert.match((await f.restore('--build',now)).detail,/: header$/);await put('header','made');
    await mark();await f.log('one\nTWO\nthree\nfour\n');
    assert.match((await f.restore('--build',now)).detail,/: log$/);assert.equal((await f.kept()).data.log.end,14);
    // Put back, it has the try's record too: the mark was kept for that, over other pins and a plain try between.
    assert.deepEqual([(await f.kept()).try.closed,(await f.kept()).wrote],[true,[now]]);
    const third=await f.pin('a third build');await f.log('one\ntwo\n');assert.match((await f.restore('--build',third)).detail,/: log$/,'records are gone');
    assert.deepEqual((await f.kept()).wrote,[now],'a build that was never started wrote nothing');
    await f.pin('bounded hash-pinned fixture; never executed');f.failProbe=true;assert.equal((await f.restore()).refused,'fixture-probe-offline');f.failProbe=false;
    await f.pin('another build');await f.log('one\ntwo\nthree\nfour\n');assert.equal((await f.restore('--build',now)).restored,true);
    assert.ok(!('try'in await f.kept()));
  }finally{await f.done();}
});

test('#9704 a log that was changed under a closed mark and takes longer to read than the oneshot has never stops a plain restore',async()=>{
  const f=await archivedWorld();try{
    const now=await f.pin('another build'),path=join(f.config.placement,'archives',f.id);
    await json(path,{...await f.kept(),try:{build:now,request:f.phase.request,held:true,closed:true}});await f.log('one\nTWO\nthree\n');
    await f.pin('bounded hash-pinned fixture; never executed');
    const {logged}=f.options.ask;f.options.ask.logged=async(config,id,ms)=>{if(ms<=45_000)throw Error('archive-data-deadline');return logged(config,id,ms);};
    assert.equal((await f.restore()).restored,true);assert.ok(!('try'in await f.kept()));
  }finally{await f.done();}
});

test('#9704 a plain restore that failed under a closed mark leaves the way to the other build open, once the log is put back',async()=>{
  const f=await archivedWorld();try{
    const now=await f.pin('another build'),path=join(f.config.placement,'archives',f.id),{logged}=f.options.ask;
    await json(path,{...await f.kept(),try:{build:now,request:f.phase.request,held:true,closed:true}});await f.log('one\nTWO\nthree\n');
    await f.pin('bounded hash-pinned fixture; never executed');
    f.options.ask.logged=async(config,id,ms)=>{if(ms<=45_000)throw Error('archive-data-deadline');return logged(config,id,ms);};
    f.failProbe=true;assert.equal((await f.restore()).refused,'fixture-probe-offline');f.failProbe=false;
    f.options.ask.logged=logged;await f.log('one\ntwo\nthree\n');await f.pin('another build');
    assert.equal((await f.restore('--build',now)).restored,true);
  }finally{await f.done();}
});

test('#9704 a build is let through only by a program that said so, and a world is called archived only when it was seen down',async()=>{
  const f=await archivedWorld();try{
    const library=join(f.dir,'library');await mkdir(library,{recursive:true});
    await writeFile(join(library,'deploy'),'#!/bin/sh\nkill -9 $$\n',{mode:0o755});
    assert.equal(await asks.reads(f.config,f.id,f.old,[f.old]),'it ended with null');
    const now=await f.pin('another build'),run=f.options.run;let going=true;
    f.options.run=async(program,args)=>{
      if(args[1]==='souls-place.service'&&args[0]==='start')throw Error('late');
      if(args[1]==='souls-place.service'&&args[0]==='show'&&going&&f.phase.state==='restoring')return 'ActiveState=activating\nMainPID=9\n';
      return run(program,args);
    };
    const said=await f.restore('--build',now);assert.equal(said.refused,'late');assert.match(said.detail,/^it was not seen to be down/);
    going=false;assert.match((await f.restore('--build',now)).detail,/^it stays archived/);
  }finally{await f.done();}
});

test('#9704 a mark left by a restore that succeeded never stops the world that is served',async()=>{
  const f=await archivedWorld();try{
    assert.equal((await f.restore()).restored,true);
    const path=join(f.config.placement,'archives',f.id);await json(path,{...await f.kept(),try:{build:f.old,request:f.phase.request,held:true}});
    const calls=f.calls.length;assert.deepEqual(await f.restore(),{restored:true,world:'garden'});
    assert.equal(f.calls.length,calls,'no unit was asked anything');assert.equal(f.units.size,2);assert.ok(!('try' in await f.kept()));
  }finally{await f.done();}
});

test('#9704 a plain restore that failed: its own records are taken into the measure, what somebody changed is not',async()=>{
  const f=await archivedWorld();try{
    // Changed after the archive: the plain restore starts all the same and fails; the measure stays the archive's.
    await f.log('one\nXXX\n');f.failProbe=true;const was=(await f.kept()).data;
    assert.equal((await f.restore()).refused,'fixture-probe-offline');f.down();assert.deepEqual((await f.kept()).data,was);
    const now=await f.pin('another build');assert.match((await f.refused('archive-data-changed','--build',now)).detail,/log/);
    // As archived again: a plain try that fails after it wrote does not shut `--build` out.
    await f.log('one\ntwo\n');await f.pin('bounded hash-pinned fixture; never executed');f.onStart=()=>f.log('one\ntwo\nthree\n');
    assert.equal((await f.restore()).refused,'fixture-probe-offline');assert.notDeepEqual((await f.kept()).data,was);
    await f.pin('another build');f.onStart=null;f.failProbe=false;
    assert.equal((await f.restore('--build',now)).restored,true);
  }finally{await f.done();}
});

test('#9704 a measure that runs out of time leaves the mark for the next command, and never a receipt without its data',async()=>{
  const f=await archivedWorld();try{
    const now=await f.pin('another build');f.failProbe=true;f.onStart=()=>{f.readable=false;};
    assert.equal((await f.restore('--build',now)).refused,'fixture-probe-offline');f.down();
    let kept=await f.kept();assert.ok(kept.data&&kept.try);
    assert.equal((await f.restore('--build',now)).refused,'archive-data-deadline');kept=await f.kept();assert.ok(kept.data&&kept.try);f.down();
    f.readable=true;f.onStart=null;f.failProbe=false;assert.equal((await f.restore('--build',now)).restored,true);
  }finally{await f.done();}
});

test('#9704 the parts measured are all that a backup, a rehearsal and a restore copy',async()=>{
  const [restore,backup]=await Promise.all(['./src/world_restore.rs','../../crates/directoryd/src/backup.rs'].map(f=>readFile(new URL(f,import.meta.url),'utf8')));
  // A name, or a constant of the directory's that holds one.
  const named=word=>word.startsWith('"')?word.slice(1,-1):new RegExp(`const ${word}: &str = "([^"]+)"`).exec(backup)[1];
  const list=(source,name)=>new RegExp(`const ${name}[^=]*= \\[([^\\]]*)\\]`).exec(source)[1].replace(/\/\/.*/g,'').split(',').map(w=>w.trim().split('::').at(-1)).filter(Boolean).map(named);
  assert.ok(list(restore,'SUPPORT').includes('entries.held'));
  // A restore copies what a backup ships, and the two files that are stores of their own (#7797); neither has a name more.
  const restored=[...list(restore,'SUPPORT'),...list(restore,'SUPPORT_DIRS')].sort();
  assert.deepEqual(restored,[...list(backup,'SUPPORT'),'world.json','facts.json'].sort());
  for(const name of [...list(restore,'SUPPORT'),...list(restore,'SUPPORT_DIRS'),...list(backup,'SUPPORT')])assert.ok(PARTS.includes(name),name);
});
