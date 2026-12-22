// Read only the selected synthetic yard. Emit only measurements and safe
// diagnostics. Exit nonzero on incomplete evidence, after writing the report.
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {pathToFileURL} from 'node:url'
import {isDeepStrictEqual} from 'node:util'

export function missing(a){
 const gaps=[]
 const require=(yes,code)=>{if(!yes)gaps.push(code)}
 const s=a.summary,t=a.trace,f=a.final,o=a.orders
 require(s.parts>0&&s.inputs>0&&!s.trailingBytes,'log')
 require(o.single&&o.unique&&o.pairedResults&&o.membershipExact&&o.admittedCount===8,'orders')
 require(o.timing?.firstBuilderAfterFourth&&o.timing?.firstStockAfterFourth,'timing')
 require(a.initialStock.length===13&&a.initialStock.every(e=>e.matches),'setup')
 require(f.places===13&&f.stock===13&&f.joints===24&&!f.expectedMissing&&
   new Set(a.placements.map(p=>p.load)).size===13&&a.placements.every(p=>p.connected),'assembly')
 require(!f.active&&f.distinctReleased===13&&f.assignedBodies===4,'release')
 require(a.frameMotion.length===2&&a.frameMotion.every(c=>c.samples['souls:raise']&&c.standing&&c.turns),'raise')
 require(isDeepStrictEqual(a.writes,a.events)&&a.transitions.length>0,'events')
 const loads=new Set(),bodies=new Set(),samples=new Map(),assigned=new Set()
 let duplicate=false
 for(const [i,r] of t.rows.entries()){
  const [tick,load,crew,phase,body,on]=r
  loads.add(load);bodies.add(body)
  const k=tick+'/'+load+'/'+crew
  if(!samples.has(k))samples.set(k,new Set())
  const sample=samples.get(k)
  if(sample.has(body))duplicate=true
  sample.add(body)
  if(on)assigned.add(i)
 }
 require(t.rows.length&&!t.omitted&&loads.size===13&&bodies.size===5&&!duplicate&&
   [...samples.values()].every(set=>set.size===5),'motion')
 require(assigned.size>0&&assigned.size===Object.values(a.holderRows).reduce((s,r)=>s+r.n,0)&&
   t.hands.every(([i])=>assigned.delete(i))&&assigned.size===0,'hands')
 require(!['eventMissingAssignmentWrite','missingMembership','missingRider','emptyAssignment','noLoadPose',
  'noSolidRow','noFootPose','noStandingFrame','unresolvedStockPosition','duplicateHolder','removedWithAssignment',
  'nonStandingAssignment','sampleIdentityCollision'].some(key=>a.problems[key]),'assignment')
 return gaps
}
export async function observe(events,log,progress={},out={}){
 try{
  progress.code='events'
  const rows=[]
  for(const line of events().split('\n')){
   if(!line.trim())continue
   try{rows.push(JSON.parse(line))}catch{out.partialEvents=true;break}
  }
  progress.code='orders-module'
  const {observations}=await import('./orders.mjs')
  out.controls=observations(rows).controls
  progress.code='bay-module'
  const {audit}=await import('./bay.mjs')
  progress.code='read-log'
  const data=log()
  out.samples=audit(data,rows,progress)
  if(progress.code==='done'){
   progress.code='coverage'
   out.gaps=missing(out.samples)
   if(out.partialEvents)out.gaps.push('partial-events')
   if(out.samples.orders.interruptionOrFailure)out.gaps.push('interruption')
   if(!out.gaps.length)progress.code='done'
  }
 }catch{
  out.missingOrUnparsed=true
  // Keep only the complete prefix for row-based analysis. The failure
  // record can have partial effects, so its aggregates are diagnostic.
  out.samples=progress.partial
 }
 const {partial,...where}=progress
 out.progress=where
 out.incomplete=!!out.missingOrUnparsed||where.code!=='done'
 return out
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href){
 let out={incomplete:true,progress:{code:'selection'}}
 const run=process.argv[2],root=process.env.STAGE_CHECKOUT
 if(['1','2'].includes(run)&&root){
  const d=join(process.env.STAGE_LOCAL||join(root,'.local'),'yard-'+run)
  out=await observe(()=>readFileSync(join(d,'events.jsonl'),'utf8'),
    ()=>readFileSync(join(d,'stack/world/world/log')))
 }
 console.log(JSON.stringify(out,(_,v)=>typeof v==='bigint'?v.toString():v))
 if(out.incomplete)process.exitCode=1
}
