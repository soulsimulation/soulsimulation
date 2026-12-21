import {execFileSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {entriesIn} from './sweep.mjs';
import {applyPlans} from './plans.mjs';
import {plansIn} from '../../../tools/playtest/eden-showcase/showcase.mjs';
const entries = entriesIn(), base = JSON.parse(readFileSync('.local/import-eden/eden-2026.facts.json'));
const plans = plansIn().map(p=>({name:p.folder,batch:p.batch}));
const cases=[
 ['original',750,-600,-1150,500],['proposed',620,-380,-1180,950],['a',620,-380,-1180,850],
 ['b',600,-370,-1180,950],['c',650,-340,-1180,950],['d',650,-430,-1180,950],['e',700,-310,-1180,950],
 ['f',570,-420,-1180,950],['g',550,-400,-1180,950],['h',600,-370,-1180,1050],['i',630,-360,-1180,1050],
 ['j',600,-415,-1180,900],['k',590,-385,-1180,800],['l',640,-400,-1180,880]];
for(const [name,x,z,bx,bz] of cases){
 const list=structuredClone(plans);
 const ops=list.flatMap(p=>p.batch.ops);
 ops.find(o=>o.name==='showcase-band-stand').at=[x/1000,0,z/1000];
 ops.find(o=>o.node==='int-music-room/hall-bench-1' && o.op==='move').at=[bx/1000,0,bz/1000];
 const result=applyPlans(structuredClone(base),list,entries);
 writeFileSync('.local/applied-hall.json',JSON.stringify(result.facts));
 const report=JSON.parse(execFileSync('v2/target/release/standing-sweep',['.local/applied-hall.json','--name',name,'--kinds','content/kinds','--seats-in','int-music-room'],{maxBuffer:1<<27}));
 const failed=report.noneTake.concat(report.someTake);
 const band=failed.filter(r=>r[2]==='eden:band').map(r=>[r[3],r[5]]);
 console.log('HALL',name,x,z,bx,bz,JSON.stringify([Object.values(report.classes).map(r=>r.takes),band,report.seats?.map(r=>[r[1],r[3],r[4]])]));
 if(name==='original'||name==='proposed') console.log('OTHERS',name,JSON.stringify(failed.filter(r=>r[2]!=='eden:band').map(r=>[r[1],r[3],r[5]])));
}
