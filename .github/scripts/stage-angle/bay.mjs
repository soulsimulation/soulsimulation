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
const id=v=>v[0].toString('hex')+'/'+v[1], tag=s=>String(s).split('/').at(-1)
const plus=(a,b)=>a.map((x,i)=>x+b[i]),minus=(a,b)=>a.map((x,i)=>x-b[i])
const mid=(a,b)=>plus(a,b).map(x=>Math.trunc(x/2))
const mm=a=>a.map(x=>x*1000)
const q0=[1073741824,0,0,0], origin={p:[0,0,0],q:q0}
const nearest=(a,b)=>a<0n?-Number((-a+b/2n)/b):Number((a+b/2n)/b)
function rot(q,v){
 if(q[0]===q0[0]&&!q[1]&&!q[2]&&!q[3])return v
 const [w,x,y,z]=q.map(BigInt),n=w*w+x*x+y*y+z*z,[a,b,c]=v.map(BigInt)
 const u=y*c-z*b,j=z*a-x*c,k=x*b-y*a
 return [nearest(n*a+2n*(w*u+y*k-z*j),n),nearest(n*b+2n*(w*j+z*u-x*k),n),nearest(n*c+2n*(w*k+x*j-y*u),n)]
}
const point=(t,v)=>plus(t.p,rot(t.q,v))
function mul(q,r){
 if(q.every((x,i)=>x===q0[i]))return r
 if(r.every((x,i)=>x===q0[i]))return q
 const [w,x,y,z]=q.map(BigInt),[a,b,c,d]=r.map(BigInt)
 return [w*a-x*b-y*c-z*d,w*b+x*a+y*d-z*c,w*c-x*d+y*a+z*b,w*d+x*c-y*b+z*a].map(n=>nearest(n,1n<<30n))
}
function compose(t,p,q){return {p:point(t,p),q:mul(t.q,q)}}
function yaw(m){const a=m*Math.PI/360000;return [Math.round(q0[0]*Math.cos(a)),0,Math.round(q0[0]*Math.sin(a)),0]}
function tally(o,k){o[k]=(o[k]??0)+1}
export function audit(log,events=[]){
 const orders=observations(events)
 // Localized observation only. Record the minimum distance over the load's
 // actual solid rows at each committed active sample and each recorded body.
 // Never use a sampled depth to grant motion or infer continuity across gaps.
 const trace={
  columns:['tick','load','crew','phase','body','assigned','depthUm','loadX','loadY','loadZ','qw','qx','qy','qz','footX','footY','footZ','footUpdatedTick'],
  phases:['souls:lift','souls:carry','souls:set-in','souls:return','souls:supported-return','souls:released','souls:held'],
  rows:[],omitted:0
 }
 function observeDepth(at,load,crew,phase,body,assigned,depth,pose,foot,updated){
  if(trace.rows.length>=65536){trace.omitted++;return}
  const row=[at,Number(tag(load)),Number(tag(crew)),trace.phases.indexOf(phase),Number(tag(body)),Number(assigned),Math.round(depth),...pose.p,...pose.q,...foot,updated]
  if(row.length!==trace.columns.length||!row.every(Number.isSafeInteger)){trace.omitted++;return}
  trace.rows.push(row)
 }
 const members=new Map(),pending=new Map(),previous=new Map(),nodes=new Map(), stock=new Map(), feet=new Map(), active=new Map(), links=new Map(),people=new Set(),allPoses=new Map()
 const report={placements:[],timeOnLoad:{},contacts:{},supportTypes:{},summary:{},events:{},writes:{},holderRows:{},problems:{},outliers:{},transitions:[],releases:[],initialStock:[],untested:[],final:{}}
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
   const row=(par?.f[15] instanceof Array?par.f[15]:par?.f[13])?.find?.(r=>r[0]===slot)
   if(!row)return
   rel=plus(mm(row.slice(1,4)),rel)
  }
  return compose(t,rel,pose[3])
 }
 function change(c){
  const type=c[1],key=id(type===7?c[2][1]:c[2])
  if(type===1){
   const kind=c[3].split('@')[0],node={kind,f:c[6]}
   nodes.set(key,node);allPoses.set(key,c[4])
   if(kind===deck){plan=key;ground=id(c[4][1][0])}
   else if(kinds.has(kind)){
    stock.set(key,node)
    const op=fixture[stock.size-1]?.op
    report.initialStock.push({load:tag(key),kind,at:c[4][2],matches:op?.kind===kind && id(c[4][1][0])===ground && c[4][1].length===1 && c[4][3].every((v,i)=>Math.abs(v-yaw(op?.yaw??0)[i])<32) && c[4][2].every((v,i)=>v===Math.round(op.at[i]*1e6)),yaw:op?.yaw,rotation:c[4][3]})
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
  const crew=id(g[1]),load=id(g[2]),phase=g[3],holders=g[6].map(h=>id(h[1]))
  assert(/^souls:(lift|carry|set-in|return|supported-return|released|held)$/.test(phase))
  assert(Number.isSafeInteger(g[4])&&(g[5]===undefined||Number.isSafeInteger(g[5])))
  const row={tick,since:g[4],until:g[5],crew:tag(crew),load:tag(load),phase,holders:holders.map(tag)}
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
    observeDepth(tick,k,id(g[1]),phase,who,holders.has(who),Math.max(0,280000-dist),t,body.p,row.tick)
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
   const probes=authored?[a,c]:[mid(a,c)]
   const category=kind+' '+phase
   const acc=report.holderRows[category]??={n:0,maxOff:0,minUp:Infinity,maxUp:-Infinity,maxHand:0,authored:0}
   acc.n++;acc.authored+=Number(Boolean(authored))
   for(const v of [a,c]){const [x,,z]=minus(point(t,v),body.p);acc.maxHand=Math.max(acc.maxHand,Math.hypot(x,z))}
   for(const v of probes){
    const hand=point(t,v),[x,up,z]=minus(hand,body.p),off=Math.hypot(x,z)
    acc.maxOff=Math.max(acc.maxOff,off);acc.minUp=Math.min(acc.minUp,up);acc.maxUp=Math.max(acc.maxUp,up)
    if((authored?off:Math.floor(off))>700000 || up<=-500000 || up>2060000){
     const out=report.outliers[category]??={n:0}
     out.n++;const sample={tick,...info,hand,foot:body.p,off,up,mode:authored?'authored':'middle',updatedAt:row.tick}
     out.first??=sample;out.last=sample
     if(!out.worst||off>out.worst.off)out.worst=sample
    }
   }
  }
 }
 for(const part of records(log,report.summary,orders.input)){
  tick=part[5]??tick
  orders.part(part)
  const releasedHere=new Set()
  for(const effect of part[2]){
   const transfer=effect[9]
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
      assert(/^souls:(lift|carry|set-in|return|supported-return|released|held)$/.test(e[2][3]))
      tally(report.events,e[2][3])
      if(!effect[7]?.some(c=>c[1]===4&&c[3]===6&&isDeepStrictEqual(c[4],e[2])))note('eventMissingAssignmentWrite')
      if(e[2][3]==='souls:released')releasedHere.add(id(e[2][2]))
    }
   }
  }
  for(const row of part[4]??[]){const key=id(row[0]);allPoses.set(key,row[1]);feet.set(key,{tick,row})}
  if(part[5]===undefined)continue
  if(prevActive && tick>last+1)note('gapInWrittenTicks',{previous:last})
  if(tick===last && prevActive)note('multiplePartsAtTick')
  last=tick;prevActive=active.size>0
  orders.sample(tick,stock,xf,active)
  for(const g of active.values())readHolds(g)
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
 }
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
 report.orders=orders.finish()
 report.trace=trace
 return report
}
