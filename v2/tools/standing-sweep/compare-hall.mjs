import {execFileSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {entriesIn} from './sweep.mjs';
import {applyPlans} from './plans.mjs';
import {plansIn} from '../../../tools/playtest/eden-showcase/showcase.mjs';
const entries = entriesIn(), base = JSON.parse(readFileSync('.local/import-eden/eden-2026.facts.json'));
const plans = plansIn().map(p=>({name:p.folder,batch:p.batch}));
import assert from 'node:assert/strict';
const data=[];
for(const name of ['original','prepared']){
 const list=structuredClone(plans);
 const ops=list.flatMap(p=>p.batch.ops);
 if(name==='original'){
   ops.find(o=>o.name==='showcase-band-stand').at=[.75,0,-.6];
   ops.find(o=>o.node==='int-music-room/hall-bench-1' && o.op==='move').at=[-1.15,0,.5];
 }
 const result=applyPlans(structuredClone(base),list,entries);
 writeFileSync('.local/applied-hall.json',JSON.stringify(result.facts));
 const report=JSON.parse(execFileSync('v2/target/release/standing-sweep',['.local/applied-hall.json','--name',name,'--kinds','content/kinds','--seats-in','int-music-room'],{maxBuffer:1<<27}));
 const rows=report.noneTake.concat(report.someTake);
 const band=rows.filter(r=>r[2]==='eden:band').map(r=>[r[3],r[5]]);
 console.log('HALL',name,report.declared,report.registered,JSON.stringify([report.classes,band,report.seats]));
 data.push({declared:report.declared,registered:report.registered,unplaced:report.unplaced,others:rows.filter(r=>r[2]!=='eden:band'),seats:report.seats,band});
}
const [{band:a,seats:sa,...before},{band:b,seats:sb,...after}]=data;
assert.equal(sa.length,sb.length);
for(const [i,row] of sa.entries()){
 assert.deepEqual(row.slice(0,4),sb[i].slice(0,4));
 row[4].forEach((v,j)=>{if(v==='rises') assert.equal(sb[i][4][j],v)});
}
assert.deepEqual(after,before);
for(const [slot,was] of a){
 const now=b.find(r=>r[0]===slot)?.[1];
 was.forEach((v,i)=>{if(v==='takes' && now) assert.equal(now[i],'takes')});
}
console.log('OTHERS unchanged',after.others.length,'seat rows without losses',sa.length);
