// Copy the synthetic observations alone, including a partial run's observations.
// Media and the independent physical audit have separate checks.
import assert from 'node:assert/strict';
import {examine} from './receipts.mjs';
import { existsSync, lstatSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

async function gather(){
  const [yard,output]=process.argv.slice(2);
  assert(['1','2'].includes(yard));
  const root=realpathSync(process.env.STAGE_CHECKOUT);
  const src=join(root,'.local','yard-'+yard);
  const out=resolve(output);
  assert(!existsSync(out));
  mkdirSync(out,{mode:0o700,recursive:true});
  assert.equal(realpathSync(out),out);
  const {assertPublishable}=await import(pathToFileURL(join(root,'tools/proof/publication.mjs')).href);
  const files=['setup.json','site.json','events.jsonl','receipts.json','report.json','film.json'];
  const records={};
  const failed=[];
  for(const name of files){
    const p=join(src,name);
    if(!existsSync(p))continue;
    try{
      const meta=lstatSync(p);
      assert(meta.isFile() && meta.size<=1_048_576 && realpathSync(p)===p);
      const data=readFileSync(p,'utf8');
      const lines=name.endsWith('.jsonl');
      const record=lines?data.trim().split('\n').filter(Boolean).map(row=>JSON.parse(row)):JSON.parse(data);
      assertPublishable(record);
      const text=lines?record.map(r=>JSON.stringify(r)).join('\n'):JSON.stringify(record,null,2);
      writeFileSync(join(out,name),text+'\n',{flag:'wx',mode:0o600});
      records[name]=record;
    }catch{failed.push(name);}
  }
  const events=records['events.jsonl']||[];
  const time=key=>events.find(r=>r.type===key)?.ms;
  const segment=(start,end)=>Number.isFinite(end-start)?end-start:null;
  const report=records['report.json'];
  let valid=false;
  if(report?.pass && report.ok && report.receipts && report.acts===5 &&
     report.left===4 && report.placed===13 && report.joints===24 &&
     !report.interrupted && !time('interrupted') && time('closed') && records['film.json']?.ok){
    try{
      assert.deepEqual(examine(events,report.activity),records['receipts.json']);
      valid=true;
    }catch{ /* keep partial observations */ }
  }
  const row={
    yard:Number(yard),pass:valid && !failed.length && files.every(f=>records[f]),
    observed:Object.keys(records),omitted:failed,interrupted:!!time('interrupted'),
    setupMs:segment(time('starting'),time('ready')),
    lastEventMs:events.at(-1)?.ms??null,
    joins:events.filter(e=>e.type==='send' && e.op==='join').length,
    leaves:events.filter(e=>e.type==='send' && e.op==='leave').length,
    closed:!!time('closed')
  };
  assertPublishable(row);
  writeFileSync(join(out,'index.json'),JSON.stringify(row,null,2)+'\n',{flag:'wx',mode:0o600});
  console.log(JSON.stringify(row));
  if(!row.pass)process.exitCode=1;
}
gather().catch(()=>{
  console.error('Could not verify rehearsal evidence');
  process.exitCode=1;
});
