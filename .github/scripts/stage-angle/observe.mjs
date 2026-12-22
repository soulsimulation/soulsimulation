// A local observation only. Never start, repair, replay or publish a world.
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
const out={}
try{
 const run=process.argv[2]
 if(!['1','2'].includes(run)||!process.env.STAGE_CHECKOUT)throw Error()
 const root=process.env.STAGE_CHECKOUT
 const yard=join(process.env.STAGE_LOCAL||join(root,'.local'),'yard-'+run)
 const rows=[]
 for(const line of readFileSync(join(yard,'events.jsonl'),'utf8').split('\n')){
  if(!line.trim())continue
  try{rows.push(JSON.parse(line))}catch{out.partialEvents=true;break}
 }
 const {observations}=await import('./orders.mjs')
 out.controls=observations(rows).controls
 const {audit}=await import('./bay.mjs')
 const log=readFileSync(join(yard,'stack/world/world/log'))
 out.samples=audit(log,rows)
 out.incomplete=!!out.partialEvents||out.samples.orders.interruptionOrFailure||out.samples.summary.trailingBytes>0
}catch{
 out.incomplete=true
 out.missingOrUnparsed=true
}
console.log(JSON.stringify(out,(_,v)=>typeof v==='bigint'?v.toString():v))
