// Exercise the real record reader. No client commands exist in this engine
// test. A one-frame prefix must fail the complete-yard coverage check.
import {readFileSync,writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {isDeepStrictEqual as equal} from 'node:util'
import {audit} from './bay.mjs'
import {missing} from './observe.mjs'
const root=process.env.FRAME_OUT
let stage='read',progress={}
const checks={}
try{
 const base=readFileSync(join(root,'before')),log=readFileSync(join(root,'after'))
 checks.basePrefix=log.subarray(0,base.length).equals(base)
 stage='setup'
 const setup=audit(base,[],progress)
 checks.original=setup.final.places===0&&setup.final.active===0&&!setup.summary.trailingBytes
 const translations=setup.initialStock.map(r=>r.at.map((v,i)=>v-r.expected.p[i]))
 checks.translated=translations.length===13&&translations.every(p=>equal(p,[61000000,0,-32500000]))
 checks.rotations=setup.initialStock.every(r=>equal(r.rotation,r.expected.q))
 console.log('Setup',JSON.stringify({stock:translations.length,shift:translations[0],frames:setup.initialStock.filter(s=>s.kind==='mars:rack_upright_12ft').map(s=>[s.at,s.rotation]),checks}))
 stage='reading'
 progress={}
 const a=audit(log,[],progress)
 stage='summary'
 const o=a.orders.recordedOutcomes
 checks.prefix=missing(a).includes('assembly')&&missing(a).includes('release')
 checks.sameStock=equal(a.initialStock,setup.initialStock)
 checks.complete=progress.code==='done'&&!a.summary.trailingBytes&&a.trace.omitted===0
 checks.joins=a.orders.admittedCount===4&&o.length===4&&o.every(r=>r.admitted&&r.actorMatches&&r.sequenceMatches&&r.ok&&r.op==='join')
 checks.assignment=equal(a.events,a.writes)&&!a.problems.eventMissingAssignmentWrite
 checks.seated=a.final.places===1&&a.placements.length===1&&a.placements[0].connected
 checks.pivot=a.frameMotion.length===1&&a.frameMotion.every(f=>f.samples['souls:raise']>0&&f.standing>0&&f.turns>0)
 console.log('Records',JSON.stringify({summary:a.summary,final:a.final,grips:a.events,frame:a.frameMotion,placements:a.placements,problems:Object.fromEntries(Object.entries(a.problems).map(([k,v])=>[k,v.count])),time:a.timeOnLoad,types:a.supportTypes,joins:o.map(r=>[r.inputTick,r.answerTick,r.ok,r.actorMatches]),checks}))
 // Only this disposable runner sees the numeric contact data, never upload it.
 writeFileSync(join(root,'samples'),JSON.stringify(a,(_,v)=>typeof v==='bigint'?v.toString():v))
 if(!Object.values(checks).every(Boolean))process.exitCode=1
}catch{
 const {partial,...position}=progress
 console.log('Observer stopped',JSON.stringify({stage,position}))
 process.exitCode=1
}
