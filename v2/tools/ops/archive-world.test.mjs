import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtemp, mkdir, writeFile, readFile, readdir, rename, rm, lstat } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { archiveRequest, operator } from './archive-world.mjs';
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
  const units=new Set([`worldd@${id}`,`souls-gateway@${id}`]),calls=[];let failProbe=false,failFinish=false,failAfterFinish=false,others=0,countAgain=null;const asked=[];
  const getState=async(_config,args)=>{
    if(args[0]==='list')return phase.state==='active'?[]:[{...phase}];
    if(args[0]==='request')return args[1]===phase.request?{...phase}:null;
    if(args[0]==='get')return {...phase};
    if(args[0]==='archive'){ // supervisor archive-state archive: a look, or the mark after a second count
      asked.push(args.slice(1));
      if(args[1]!==phase.world)return {refused:'world-missing',detail:'world not found'};
      if(args.length===2)return {phase:{...phase},souls:phase.state==='active'?others:null};
      assert.equal(args[2],phase.world);
      if(phase.state==='active') {
        const now=countAgain??others;if(String(now)!==args[3])return {refused:'archive-others-live-here',detail:String(now)};
        phase={...phase,generation:phase.generation+1,request:hash(`archive ${phase.generation+1}`),action:'archive',state:'archiving'};
      }
      return {phase:{...phase},souls:null};
    }
    if(args[0]==='restore'){if(phase.state==='archived')phase={...phase,generation:phase.generation+1,request:'b'.repeat(64),action:'restore',state:'restoring'};return {...phase};}
    if(args[0]==='recover'){assert.equal(args[2],phase.request);phase={...phase,state:'restoring'};return {...phase};}
    assert.equal(args[0],'finish');assert.equal(args[2],phase.request);if(failFinish&&phase.action==='restore')throw Error('fixture-final-cas-offline');phase={...phase,state:phase.action==='archive'?'archived':'active'};if(failAfterFinish&&phase.action==='restore')throw Error('fixture-final-reply-lost');return {...phase};
  };
  const mirror=async()=>{const p=join(config.backup,'archives',id);await mkdir(resolve(p,'..'),{recursive:true});await writeFile(p,await readFile(join(config.placement,'archives',id)));};
  const probe=async()=>{assert.ok(units.has(`worldd@${id}`));assert.ok(units.has(`souls-gateway@${id}`));if(failProbe)throw Error('fixture-probe-offline');};
  const options={getState,mirror,probe,run:async(program,args)=>{
    assert.equal(program,'/usr/bin/systemctl');calls.push([...args]);
    if(args[0]==='stop'){units.delete(args[1]);return;}
    if(args[0]==='show')return `ActiveState=${units.has(args[1])?'active':'inactive'}\nMainPID=${units.has(args[1])?'123':'0'}\n`;
    assert.equal(args[0],'start');
    if(args[1]==='souls-place.service'){await archiveRequest(config,phase.request,options);return;}
    if(args[1]==='souls-routes.service')return;
    assert.ok([`worldd@${id}`,`souls-gateway@${id}`].includes(args[1]));units.add(args[1]);
  }};
  const immutable=Object.fromEntries(await Promise.all(['world.json','facts.json','log','tokens'].map(async name=>[name,hash(await readFile(join(world,name)))])));
  return {config,dir,world,id,options,calls,units,immutable,asked,never(){phase={...phase,generation:0,request:'',action:'',state:'active'};},set others(value){others=value;},set countAgain(value){countAgain=value;},nextOwnerArchive(){phase={...phase,creator:`${'5'.repeat(32)}:0`,creator_generation:2,generation:1,request:'d'.repeat(64),action:'archive',state:'archiving'};},get phase(){return phase;},set failProbe(value){failProbe=value;},set failFinish(value){failFinish=value;},set failAfterFinish(value){failAfterFinish=value;}};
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

test('#8083 without the exact confirm it only says what will happen, to whose Souls, and how to undo it',async()=>{
  const f=await operated();try{
    f.others=2;const next='node /usr/local/lib/souls/ops/archive-world.mjs archive garden --confirm garden --souls 2';
    for(const args of [['garden'],['garden','--confirm','Garden'],['garden','--confirm','old-garden','--souls','2']]) {
      f.said.length=0;assert.deepEqual(await f.refusal(args),{refused:'archive-confirmation',world:'garden',next});
      const text=f.said.join('\n');
      for(const part of ['garden, old-garden','goes offline','No Soul is retired','Souls of other people who live there: 2',`To undo it: ${UNDO}`])assert.ok(text.includes(part),part);
    }
    assert.ok(f.asked.every(args=>args.length===1),'only looks');await f.nothing();
    for(const args of [[],['Garden!'],['garden','--confirm'],['garden','--force','garden'],['garden','--souls','-1'],['garden','--souls','1','--souls','2']])assert.equal((await f.refusal(args)).refused,'archive-arguments-invalid');
    assert.equal((await f.refusal(['garden','--confirm','garden'],{uid:501})).refused,'archive-root-only');await f.nothing();
  }finally{await f.done();}
});

test('#8083 other people\'s Souls: only with their exact number, and one that comes in after the count is refused',async()=>{
  const f=await operated();try{
    f.others=2;
    for(const args of [[],['--souls','1'],['--souls','3']]) {
      const said=await f.refusal(['garden','--confirm','garden',...args]);assert.equal(said.refused,'archive-others-live-here');assert.equal(said.souls,2);
    }
    f.countAgain=3;assert.deepEqual(await f.refusal(['garden','--confirm','garden','--souls','2']),{refused:'archive-others-live-here',world:'garden',souls:3});
    await f.nothing();
    const unknown=async(config,args)=>args[0]==='archive'?{refused:'archive-souls-unknown',detail:'no answer'}:f.options.getState(config,args);
    assert.deepEqual(await f.refusal(['garden','--confirm','garden'],{getState:unknown}),{refused:'archive-souls-unknown',world:'garden',detail:'no answer'});await f.nothing();
    f.countAgain=null;assert.deepEqual(await f.ask(['garden','--confirm','garden','--souls','2']),{archived:true,world:'garden',undo:UNDO});
  }finally{await f.done();}
});

test('#8083 a slug of no world, of several, of a world elsewhere or without its data is refused before anything changes',async()=>{
  const f=await operated();try{
    const args=['garden','--confirm','garden'];
    assert.equal((await f.refusal(['old-garden','--confirm','old-garden'])).refused,'world-missing');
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
    assert.deepEqual(await f.ask(['garden','--confirm','garden']),{archived:true,world:'garden',undo:UNDO});
    assert.equal(f.phase.state,'archived');assert.equal(f.units.size,0);assert.equal(readWorldRoutes(f.config.worldRoutes)['old-garden'].archived,true);
    const calls=f.calls.length;
    assert.deepEqual(await f.refusal(['garden','--confirm','garden']),{refused:'archive-already',world:'garden',undo:UNDO});assert.equal(f.calls.length,calls);
    assert.deepEqual(await operator(f.config,['restore','garden'],{...f.options,uid:0}),{restored:true,world:'garden'});
    assert.equal(f.phase.state,'active');assert.equal(f.units.size,2);assert.equal(readWorldRoutes(f.config.worldRoutes).garden.archived,false);await unchanged(f);
    assert.equal((await f.ask(['garden','--confirm','garden'])).archived,true,'and again');await unchanged(f);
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
    assert.equal((await f.ask(['garden','--confirm','garden'])).archived,true);assert.equal(looping.size,0);await unchanged(f);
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
    const began=Date.now(),said=await f.refusal(['garden','--confirm','garden']);
    assert.ok(Date.now()-began<1500,'no wait without end');assert.equal(logged,'archive-command-deadline');
    assert.deepEqual(said,{refused:'archive-unfinished',world:'garden',done:['marked on the world list','fenced against a start','gateway stopped'],
      open:['receipt kept','addresses say archived','receipt copied to the backup','archived on the world list'],unseen:{'world stopped':'archive-command-deadline'},
      next:'node /usr/local/lib/souls/ops/archive-world.mjs archive garden --confirm garden',log:'journalctl -u souls-place.service -n 20'});
    const {request}=f.phase;assert.equal(f.phase.state,'archiving');await unchanged(f);
    // Someone came in before the mark or not, the archive under way needs no new number.
    f.others=4;silent=false;f.said.length=0;
    assert.equal((await f.ask(['garden','--confirm','garden'])).archived,true);assert.equal(f.phase.request,request,'the same request');
    assert.match(f.said[0],/has begun and has not ended/);await unchanged(f);
  }finally{await f.done();}
});

test('#8083 a oneshot that cannot be started, and a list that no longer answers, end the command with what it knows',async()=>{
  const f=await operated();try{
    let marked=false;const getState=async(config,args)=>{if(args[0]==='get'&&marked)throw Error('archive-command-deadline');const answer=await f.options.getState(config,args);marked||=args.length===4;return answer;};
    const run=async(program,args)=>{if(args[0]==='start')throw Error('placement-command-failed: systemctl start souls-place.service | no');return f.options.run(program,args);};
    const said=await f.refusal(['garden','--confirm','garden'],{getState,run});
    assert.equal(said.refused,'archive-unfinished');assert.match(said.detail,/^placement-command-failed/);assert.deepEqual(said.done,[]);
    assert.deepEqual(said.unseen,{'marked on the world list':'archive-command-deadline','archived on the world list':'archive-command-deadline'});
    assert.ok(said.open.includes('world stopped'));
    assert.equal((await f.ask(['garden','--confirm','garden'])).archived,true);await unchanged(f);
  }finally{await f.done();}
});
