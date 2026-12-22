// Count admitted activity intents separately from command sends and receipts.
// Equal-sequence repeat deliveries can be answered from cache without a new log record.
import {cbor} from './records.mjs'
import {isDeepStrictEqual} from 'node:util'
const id=v=>v?.[0] instanceof Buffer?v[0].toString('hex')+'/'+v[1]:null
const via=s=>/^[0-9a-f]{32}[.-]\d+$/.test(s)?s.replace(/[.-]/,'/'):null
const verbs=new Set(['activity:join','activity:leave'])
export function observations(events){
 const paired=events.filter(e=>e.type==='paired').slice(1)
 const ids=paired.map(e=>via(e.body)),cmds=events.filter(e=>e.type==='send'&&['join','leave'].includes(e.op))
 const activity=via(cmds[0]?.activity)
 const cancelled=events.some(e=>['error','interrupted'].includes(e.type))
 const controls={interrupted:events.some(e=>e.type==='interrupted'),error:events.some(e=>e.type==='error'),closing:events.some(e=>e.type==='closing'),closed:events.some(e=>e.type==='closed'),finished:events.some(e=>e.type==='finished'),commands:cmds.length}
 let admittedCount=0
 const inputs=new Map(),results=[],membership=[],prev=new Map(),motions=[],bodies=new Map()
 let firstGrip=null
 function input(r){
  if(r[0]!=='souls:input'||!Number.isSafeInteger(r[1])||!Array.isArray(r[2]))throw RangeError()
  for(const v of r[2]){
   if(![1,2,3,4,5,6,7].includes(v[1]))throw RangeError()
   if(v[1]===4 && verbs.has(v[4])){admittedCount++;inputs.set(id(v[2]),{body:id(v[3]),verb:v[4],tick:r[1]})}
  }
 }
 function part(p){
  for(const row of p[3]??[]){
   const intent=Buffer.isBuffer(row[5])?cbor(row[5]):row[5]
   if(!verbs.has(intent?.[2]))continue
   const answer=cbor(row[4])[2],admitted=inputs.get(id(row[3]))
   const body=admitted?.body??id(intent[1]?.[2])
   const actorMatches=isDeepStrictEqual(cbor(row[1]),intent[1])&&isDeepStrictEqual(answer[1],intent[1])
   const ok=(answer[3]===1&&id(answer[4])===id(row[3]))||(answer[3]===4&&answer[4]==='completed')
   const op=intent[2].slice(9)
   const i=ids.indexOf(body)
   const label=paired[i]?.label
   const clientMatch=i>=0&&events.some(e=>e.type==='answer'&&e.label===label&&e.sequence===row[2]&&(e.outcome==='receipt'||(e.outcome==='resolved'&&e.completed)))
   results.push({op,builder:i+1,inputTick:admitted?.tick??null,answerTick:p[5],sequence:row[2],targetMatches:!!activity&&id(intent[3])===activity,admitted:admitted?.verb===intent[2],ok,actorMatches,sequenceMatches:intent[5]===row[2]&&answer[2]===row[2],clientMatch})
  }
  for(const e of p[2])for(const c of e[7]??[]){
   if(c[1]===5&&c[3].split('@')[0]==='souls:member'){
    const pair=c[4].map(id)
    if(activity&&pair.includes(activity)){
     const who=ids.indexOf(pair.find(k=>k!==activity))
     if(who!==-1){
      bodies.set(id(c[2]),who+1)
      membership.push({op:'join',builder:who+1,tick:p[5],at:e[2]})
     }
    }
   }
   if(c[1]===6&&bodies.has(id(c[2]))){
    membership.push({op:'leave',builder:bodies.get(id(c[2])),tick:p[5],at:e[2]})
    bodies.delete(id(c[2]))
   }
  }
 }
 function sample(tick,stock,xf,active){
  if(active.size)firstGrip??=tick
  for(const key of [...ids,...stock.keys()]){
   const pose=key&&xf(key)
   if(!pose)continue
   const old=prev.get(key)
   prev.set(key,pose)
   if(!old)continue
   const um=Math.hypot(...old.p.map((x,i)=>x-pose.p[i]))
   const isStock=stock.has(key)
   const rotated=isStock&&!isDeepStrictEqual(old.q,pose.q)
   if(um>0||rotated)motions.push({tick,builder:isStock?null:ids.indexOf(key)+1,um,rotated})
  }
 }
 function finish(){
  const unique=ids.length===4&&new Set(paired.map(e=>e.label)).size===4&&new Set(ids).size===4&&ids.every(Boolean)
  const exact=(rows,op)=>ids.every((_,i)=>rows.filter(r=>r.builder===i+1&&r.op===op).length===1)
  const pairedResults=unique&&results.length===8&&exact(results,'join')&&exact(results,'leave')&&results.every(r=>r.targetMatches&&r.admitted&&r.ok&&r.actorMatches&&r.sequenceMatches&&r.clientMatch)
  const single=unique&&cmds.length===8&&!!activity&&cmds.every(c=>via(c.activity)===activity)&&['join','leave'].every(op=>paired.every(b=>cmds.filter(c=>c.label===b.label&&c.op===op).length===1))
  const membershipExact=unique&&membership.length===8&&exact(membership,'join')&&exact(membership,'leave')&&
    membership.every((r,i)=>r.op===(i<4?'join':'leave')&&Number.isSafeInteger(r.at)&&Number.isSafeInteger(r.tick))&&bodies.size===0
  const fourth=membership.filter(r=>r.op==='join')[3]
  const firstJoin=membership.find(r=>r.op==='join')
  const when=(isStock,after,noise)=>motions.find(m=>m.tick>=after&&(m.builder===null)===isStock&&(m.um>noise||(!noise&&m.rotated)))
  const measure=m=>m&&fourth?{...m,ticksSinceFourth:m.tick-fourth.tick}:null
  const timing=fourth?{fourthMembership:fourth.tick,firstActiveGrip:firstGrip,firstStockAfterAnyJoin:measure(when(true,firstJoin.tick,0)),firstStockAfterFourth:measure(when(true,fourth.tick,0)),firstStockOver1mm:measure(when(true,fourth.tick,1000)),firstBuilderAfterFourth:measure(when(false,fourth.tick,0)),firstBuilderOver1mm:measure(when(false,fourth.tick,1000))}:null
  return {controls,single,unique,pairedResults,membershipExact,admittedCount,recordedOutcomes:results,membership,timing,interruptionOrFailure:cancelled||!controls.finished||!controls.closed}
 }
 return {input,part,sample,finish,controls}
}
