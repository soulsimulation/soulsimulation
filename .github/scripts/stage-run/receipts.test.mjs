import assert from 'node:assert/strict';
import {examine} from './receipts.mjs';
const builders=['Ada','Bo','Cy','Di'];
const activity='test';
const events=[...['Foreman',...builders].map((label,i)=>({type:'paired',label,body:i+1})),{type:'ready'}];
for(const [label,op] of [['Foreman','act'],...builders.map(b=>[b,'join']),...builders.map(b=>[b,'leave'])]){
  const sequence=op==='leave'?22:20;
  events.push({type:'send',label,op,activity});
  if(op!=='leave')events.push({type:'answer',label,sequence,outcome:'accepted'});
  events.push({type:'answer',label,sequence,outcome:op==='leave'?'receipt':'resolved',completed:true});
}
assert.equal(examine(events,activity).length,9);
const replace=(i,patch)=>events.map((e,j)=>j===i?{...e,...patch}:e);
for(const rows of [events.slice(0,-1),events.concat(events.at(-1)),replace(10,{sequence:78}),replace(11,{completed:false}),replace(9,{activity:'other'}),replace(9,{op:'leave'}),replace(3,{body:2}),replace(8,{outcome:'refused'}),replace(events.length-1,{sequence:20})]){
  assert.throws(()=>examine(rows,activity));
}
console.log('Exact synthetic receipt sequence and nine invalid controls verified');
