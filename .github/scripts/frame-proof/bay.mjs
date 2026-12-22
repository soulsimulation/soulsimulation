import {isDeepStrictEqual} from 'node:util'
import {projection} from './contact.mjs'
import {records} from './records.mjs'
import {readFileSync as read} from 'node:fs'
import assert from 'node:assert/strict'
import {observations} from './orders.mjs'
const source=process.env.STAGE_CHECKOUT+'/'
const fixture=JSON.parse(read(source+'tools/playtest/rack-bay/fixtures/single-bay-east-final-sheet.json'))
const kinds=new Map([...new Set(['mars:deck_single',...fixture.map(r=>r.op.kind)])].map(k=>[k,JSON.parse(read(source+'content/kinds/construction/'+k.slice(5)+'.json'))]))
const deck='mars:deck_single', slots=kinds.get(deck).slots, names=Object.keys(slots)
function id(v){
 assert(Array.isArray(v)&&v.length===2&&Buffer.isBuffer(v[0])&&v[0].length===16&&
    (typeof v[1]==='bigint'||Number.isSafeInteger(v[1])))
 return v[0].toString('hex')+'/'+v[1]
}
const tag=s=>String(s).split('/').at(-1)
const plus=(a,b)=>a.map((x,i)=>x+b[i]),minus=(a,b)=>a.map((x,i)=>x-b[i])
const mid=(a,b)=>plus(a,b).map(x=>Math.trunc(x/2))
const mm=a=>a.map(x=>x*1000)
import {q0,rot,mul,yaw,root} from './rotation.mjs'
const origin={p:[0,0,0],q:q0}
const point=(t,v)=>plus(t.p,rot(t.q,v))
function compose(t,p,q){return {p:point(t,p),q:mul(t.q,q)}}
// Only this staged stock family has a foot and is placed loose on its side.
// See buildsafe::rest_as_kinds and carry::Load::resting (axis 1).
export function expected(op){
 const q=yaw(op.yaw??0),p=op.at.map(x=>Math.round(x*1e6))
 if(op.kind!=='mars:rack_upright_12ft')return {p,q}
 const [,height,depth]=kinds.get(op.kind).geometry.bounds_mm
 const u=1<<29,r=mul(q,[u,-u,-u,-u])
 return {p:minus(plus(p,[0,depth*500,0]),rot(r,[0,height*500,0])),q:r}
}
function tally(o,k){o[k]=(o[k]??0)+1}
export function audit(log,events=[],progress={}){
 const orders=observations(events)
 // Localized observation only. Record the minimum distance over the load's
 // actual solid rows at each committed active sample and each recorded body.
 // Never use a sampled depth to grant motion or infer continuity across gaps.
 const trace={
  columns:['tick','load','crew','phase','body','assigned','depthUm','loadX','loadY','loadZ','qw','qx','qy','qz','footX','footY','footZ','footUpdatedTick'],
  phases:['souls:lift','souls:carry','souls:set-in','souls:return','souls:supported-return','souls:released','souls:held','souls:raise','souls:lower'],
  rows:[],omitted:0,
  handColumns:['row','both','ax','ay','az','bx','by','bz'],hands:[]
 }
 const counters=new Map()
 function observeDepth(at,load,crew,phase,body,assigned,depth,pose,foot,updated){
  for(const [role,key] of [['load',load],['crew',crew],['body',body]]){
   const k=role+tag(key)
   if(counters.has(k)&&counters.get(k)!==key)note('sampleIdentityCollision')
   counters.set(k,key)
  }
  if(trace.rows.length>=65536){trace.omitted++;return}
  const row=[at,Number(tag(load)),Number(tag(crew)),trace.phases.indexOf(phase),Number(tag(body)),Number(assigned),Math.round(depth),...pose.p,...pose.q,...foot,updated]
  if(row.length!==trace.columns.length||!row.every(Number.isSafeInteger)){trace.omitted++;return}
  return trace.rows.push(row)-1
 }
 const members=new Map(),pending=new Map(),previous=new Map(),nodes=new Map(), stock=new Map(), feet=new Map(), active=new Map(), links=new Map(),people=new Set(),allPoses=new Map()
 const report={placements:[],timeOnLoad:{},contacts:{},supportTypes:{},summary:{},events:{},writes:{},holderRows:{},problems:{},outliers:{},transitions:[],releases:[],initialStock:[],untested:[],final:{}}
 report.trace=trace
 Object.assign(progress,{code:'begin',tick:0,completeRows:0,completeHands:0,completeTransitions:0,completePlacements:0,parts:0})
 const frameCoverage=new Map()
 report.frameMotion=[]
 function markFrame(t,k,phase){
  if(stock.get(k)?.kind!=='mars:rack_upright_12ft')return
  let c=frameCoverage.get(k)
  if(!c){
   c={load:tag(k),start:tick,samples:{},motion:0,turns:0,standing:0}
   frameCoverage.set(k,c);report.frameMotion.push(c)
  }
  const old=c.last
  c.end=tick;c.last=t;c.first??=t;tally(c.samples,phase)
  if(old&&!isDeepStrictEqual(old,t))c.motion++
  if(old&&!isDeepStrictEqual(old.q,t.q))c.turns++
  if(!t.q[1]&&!t.q[3])c.standing++
 }
 let plan,ground,tick=0,last=-1,prevActive=false
 function note(key,detail={}){
  let v=report.problems[key]??={count:0,first:{tick,...detail}};v.count++;v.last={tick,...detail}
 }
 function xf(key,d=0){
  if(key===ground)return origin
  const pose=allPoses.get(key)
  if(!pose||d>6)return
  const [parent,slot]=pose[1],pkey=id(parent)
  let t=xf(pkey,d+1),rel=pose[2]
  if(!t)return
  if(slot!==undefined){
   const par=nodes.get(pkey)
   const row=par?.f[13]?.find?.(r=>r[0]===slot)??par?.f[15]?.find?.(r=>r[0]===slot)
   if(!row||row.length<4)return
   rel=plus(mm(row.slice(1,4)),rel)
  }
  return compose(t,rel,pose[3])
 }
 function change(c){
  progress.code='change'
  const type=c[1];assert([1,2,3,4,5,6,7,8].includes(type))
  const key=id(type===7?c[2][1]:c[2])
  if(type===1){
   const kind=c[3].split('@')[0],node={kind,f:c[6]}
   nodes.set(key,node);allPoses.set(key,c[4])
   if(kind===deck){plan=key;ground=id(c[4][1][0])}
   else if(kinds.has(kind)){
    stock.set(key,node)
    const op=fixture[stock.size-1]?.op
    const want=op&&expected(op)
    const matches=op?.kind===kind && id(c[4][1][0])===ground && c[4][1].length===1 &&
      isDeepStrictEqual(c[4][3],want.q) && isDeepStrictEqual(c[4][2],want.p)
    report.initialStock.push({load:tag(key),kind,at:c[4][2],matches,yaw:op?.yaw,rotation:c[4][3],expected:want})
   }
  }else if(type===2){
   if(active.has(key))note('removedWithAssignment',{crew:tag(key)})
   nodes.delete(key);allPoses.delete(key);active.delete(key);feet.delete(key)
  }else if(type===3)allPoses.set(key,c[4])
  else if(type===7)allPoses.set(key,c[2][5])
  else if(type===5&&c[3].split('@')[0]==='mars:joint')links.set(key,c[4].map(id))
  else if(type===5&&c[3].split('@')[0]==='souls:member')members.set(key,c[4].map(id))
  else if(type===6){links.delete(key);members.delete(key)}
  else if(type===4){
   const node=nodes.get(key);if(node)node.f[c[3]]=c[4]
   if(c[3]===6 && typeof c[4]?.[3]==='string' && Array.isArray(c[4]?.[6]))grips(c[4])
  }
 }
 function grips(g){
  progress.code='grip'
  const crew=id(g[1]),load=id(g[2]),phase=g[3],holders=g[6].map(h=>id(h[1]))
  progress.code='grip-phase'
  assert(trace.phases.includes(phase))
  progress.code='grip'
  assert(Number.isSafeInteger(g[4])&&(g[5]===undefined||Number.isSafeInteger(g[5])))
  const row={tick,part:report.summary.parts,since:g[4],until:g[5],crew:tag(crew),load:tag(load),phase,holders:holders.map(tag)}
  if(new Set(holders).size!==holders.length)note('duplicateHolder',row)
  holders.forEach(k=>people.add(k))
  report.transitions.push(row);tally(report.writes,phase)
  if(phase==='souls:released'){active.delete(crew);report.releases.push(row)}
  else {active.set(crew,g);if(!holders.length)note('emptyAssignment',row)}
 }
 function readHolds(g){
  const k=id(g[2]),t=xf(k),kind=stock.get(k)?.kind
  const phase=g[3],detail={load:tag(k),kind,phase}
  if(!t||!kind){note('noLoadPose',detail);return}
  markFrame(t,k,phase)
  const index=new Map()
  const solids=stock.get(k)?.f[12], holders=new Set(g[6].map(h=>id(h[1])))
  if(!Array.isArray(solids)||!solids.length)note('noSolidRow',detail)
  else {
   const boxes=solids.map(([cx,cz,hx,hz,angle,y0,y1])=>{
    const local=compose(t,mm([cx,0,cz]),yaw(angle))
    return Array.from({length:8},(_,i)=>point(local,mm([i&1?hx:-hx,i&2?y1:y0,i&4?hz:-hz])))
   })
   for(const [who,row] of feet){
    const body=xf(who)
    if(!body){note('noStandingFrame',{body:tag(who)});continue}
    const dist=Math.min(...boxes.map(box=>projection(box,body.p)))
    const key=[kind,phase,holders.has(who)?'assigned':'other'].join(' ')
    const rec=report.contacts[key]??={tested:0,positive:0}
    rec.tested++
    const n=observeDepth(tick,k,id(g[1]),phase,who,holders.has(who),Math.max(0,280000-dist),t,body.p,row.tick)
    if(n!==undefined)index.set(who,n)
    if(dist>=280000)continue
    const ex={tick,body:tag(who),load:tag(k),at:t.p,foot:body.p,overlapUm:280000-dist}
    rec.positive++;rec.first??=ex;rec.last=ex
    if(!rec.worst||rec.worst.overlapUm<ex.overlapUm)rec.worst=ex
   }
  }
  for(const h of g[6]){
   const b=id(h[1]),row=feet.get(b),body=xf(b),grip=h[2].slice(6)
   const info={...detail,body:tag(b),grip:kinds.get(kind)?.points?.[grip] ? grip : 'other'}
   const crew=id(g[1])
   const member=[...members.values()].some(pair=>pair.includes(crew)&&pair.includes(b))
   const carrier=allPoses.get(crew),load=allPoses.get(k)
   const rider=carrier&&load&&(id(carrier[1][0])===k || (id(load[1][0])===crew&&load[1][1]===1))
   if(!member)note('missingMembership',info)
   if(!rider)note('missingRider',info)
   tally(report.timeOnLoad,member&&rider?'linked':'unverified')
   if(!body||!row){note('noFootPose',info);continue}
   tally(report.supportTypes, String(row.row[1][4][1]))
   if(nodes.get(b)?.f[32]!==undefined)note('customWearCheckRequired',info)
   const [a,c]=h[4],offsets=kinds.get(kind)?.points?.[grip]?.hand_offsets_mm
   const authored=offsets && [1,-1].some(s=>minus(a,c).every((v,i)=>v===s*(offsets[0][i]-offsets[1][i])*1000))
   // Raising::carriers and finish_step check both sliding hands, even
   // though they do not have the authored spacing of ordinary pickup.
   const pivot=phase==='souls:raise'||phase==='souls:lower'
   const both=pivot||!!authored
   const probes=both?[a,c]:[mid(a,c)]
   if(index.has(b)&&trace.hands.length<65536){
    assert(a.length===3&&c.length===3&&[...a,...c].every(Number.isSafeInteger))
    trace.hands.push([index.get(b),Number(both),...a,...c])
   }
   if(Array.isArray(row.row[2])||[1,2].includes(row.row[2]))note('nonStandingAssignment',info)
   const category=kind+' '+phase
   const acc=report.holderRows[category]??={n:0,maxOff:0,minUp:Infinity,maxUp:-Infinity,maxHand:0,authored:0,both:0}
   acc.n++;acc.both+=Number(both);acc.authored+=Number(Boolean(authored))
   for(const v of [a,c]){const [x,,z]=minus(point(t,v),body.p);acc.maxHand=Math.max(acc.maxHand,Math.hypot(x,z))}
   for(const v of probes){
    const hand=point(t,v),[x,up,z]=minus(hand,body.p),off=Math.hypot(x,z)
    acc.maxOff=Math.max(acc.maxOff,off);acc.minUp=Math.min(acc.minUp,up);acc.maxUp=Math.max(acc.maxUp,up)
    const squared=BigInt(x)**2n+BigInt(z)**2n
    if((both?squared>700000n**2n:root(squared)>700000n) || up<=-500000 || up>2060000){
     const out=report.outliers[category]??={n:0}
     out.n++;const sample={tick,...info,hand,foot:body.p,off,up,mode:pivot?'pivot':authored?'authored':'middle',updatedAt:row.tick}
     out.first??=sample;out.last=sample
     if(!out.worst||off>out.worst.off)out.worst=sample
    }
   }
  }
 }
 try{
 for(const part of records(log,report.summary,orders.input,progress)){
  progress.code='orders'
  tick=part[5]??tick
  progress.tick=tick
  orders.part(part)
  progress.code='effect'
  const releasedHere=new Set()
  for(const effect of part[2]){
   progress.code='effect'
   const transfer=effect[9]
   if(transfer)assert([1,2,3,4].includes(transfer[1]))
   if(transfer?.[1]===1)pending.set(id(transfer[2]),[id(transfer[3]),transfer[6]])
   if(transfer?.[1]===2){
    const pair=pending.get(id(transfer[2]))
    for(const c of transfer[3]??[])change(c)
    if(pair)allPoses.set(...pair)
    else note('externalTransfer')
    pending.delete(id(transfer[2]))
   }
   for(const c of effect[7]??[])change(c)
   for(const e of effect[8]??[]){
    if(e[1]==='souls:carry-grips'){
      progress.code='event-phase'
      assert(trace.phases.includes(e[2][3]))
      progress.code='event'
      tally(report.events,e[2][3])
      if(!effect[7]?.some(c=>c[1]===4&&c[3]===6&&isDeepStrictEqual(c[2],e[2][1])&&isDeepStrictEqual(c[4],e[2])))note('eventMissingAssignmentWrite')
      if(e[2][3]==='souls:released')releasedHere.add(id(e[2][2]))
    }
   }
  }
  progress.code='bodies'
  for(const row of part[4]??[]){const key=id(row[0]);allPoses.set(key,row[1]);feet.set(key,{tick,row})}
  if(part[5]===undefined)continue
  assert(Number.isSafeInteger(tick)&&tick>=0)
  if(prevActive && tick>last+1)note('gapInWrittenTicks',{previous:last})
  if(tick===last && prevActive)note('multiplePartsAtTick')
  last=tick;prevActive=active.size>0
  progress.code='motion'
  orders.sample(tick,stock,xf,active)
  progress.code='contacts'
  for(const g of active.values())readHolds(g)
  progress.code='placement'
  const held=new Set([...active.values()].map(g=>id(g[2])))
  const seated=new Map()
  for(const [k] of stock){
   const pose=allPoses.get(k)
   if(pose && id(pose[1][0])===plan&&pose[1][1]!==undefined)seated.set(names[pose[1][1]-1],k)
  }
  for(const [k,n] of stock){
   const loc=xf(k),lastLoc=previous.get(k)
   if(!loc){note('unresolvedStockPosition',{load:tag(k)});continue}
   const pose=allPoses.get(k),slot=id(pose[1][0])===plan?pose[1][1]:undefined
   const assigned=held.has(k)
   if(slot!==undefined){
    const place=names[slot-1],targets=slots[place]?.joins??[]
    const required=targets.map(j=>seated.get(j.to))
    const connected=required.every(target=>target&&[...links.values()].some(pair=>pair.includes(target)&&pair.includes(k)))
    if(!connected)note('missingSupportLink',{load:tag(k),place,assigned})
    if(lastLoc?.slot!==slot)report.placements.push({tick,load:tag(k),place,position:loc.p,assigned,release:releasedHere.has(k),joints:[...links.values()].filter(pair=>pair.includes(k)).length,required:required.length,connected})
   }
   if(lastLoc && !lastLoc.assigned && !assigned && !releasedHere.has(k) && !isDeepStrictEqual(lastLoc.loc,loc))note('poseChangeOutsideAssignment',{load:tag(k),kind:n.kind,position:loc.p})
   previous.set(k,{loc,slot,assigned})
  }
  Object.assign(progress,{lastCompleteTick:tick,completeRows:trace.rows.length,
    completeHands:trace.hands.length,completeTransitions:report.transitions.length,
    completePlacements:report.placements.length,parts:report.summary.parts})
 }
 progress.code='final'
 const places=new Map(),ends=new Set()
 for(const k of stock.keys()){
  const pose=allPoses.get(k);if(!pose||id(pose[1][0])!==plan||pose[1][1]===undefined)continue
  const name=names[pose[1][1]-1]
  if(!slots[name]?.kinds.includes(stock.get(k).kind)||places.has(name))note('slotMismatch',{load:tag(k),name})
  places.set(name,k)
 }
 for(const [name,s] of Object.entries(slots))for(const {to} of s.joins??[])if(places.has(name)&&places.has(to))ends.add([places.get(name),places.get(to)].sort().join('|'))
 for(const pair of links.values())if(!ends.delete([...pair].sort().join('|')))note('unexpectedJoint')
 report.final={tick,places:places.size,stock:stock.size,joints:links.size,expectedMissing:ends.size,active:active.size,assignedBodies:people.size,distinctReleased:new Set(report.releases.map(r=>r.load)).size}
 if(report.summary.trailingBytes)progress.code='trailing-record'
 else progress.code='done'
 }finally{
  report.orders=orders.finish()
  progress.partial=report
 }
 return report
}
