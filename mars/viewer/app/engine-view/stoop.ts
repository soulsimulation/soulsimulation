// #6499: the ways of a body down to a load it is about to hold and up from one it let go. It needs longer for them than the
// 0.3 s its hands have (carry-page.ts), by how far down it is. Read from the carry record behind the carriers a page draws.
import { carriersFrom } from '../../../../apps/web/src/v2-engine/carry-page.ts';
import { worldPoint, type RecordedCarry } from '../../../../apps/web/src/v2-engine/recorded-carry.ts';
import type { CarryGrips } from '../../../../apps/web/src/v2-engine/source/carry-record.ts';
import type { Hands } from './humans.ts';
import { NEUTRAL, downTime, loadPosture, type Dims, type Posture, type Target } from './posture.ts';
import { clamp01, smooth } from './rig.ts';

type Vec3 = [number, number, number];
/** #6499: the ways of a body down to a load it takes hold of `before` s from now (known for `known` s by then) and up
 *  from one it let go of `after` s ago: its hands on the load and where it stands at that moment. */
export type Stoop = Partial<Record<'down' | 'up', { hands: Hands; at: { p: Vec3; yaw: number }; before?: number; known?: number; after?: number }>>;
/** The share of its arms' length a body with both hands on a load is planned for: less than they reach, for the gait's sway.
 *  The nearer to all of it, the more upright it walks with a beam before its chest: at 0.86 the crew of a recorded rack bay
 *  walked a low beam in bent 35 degrees on average, at this 28; at 0.94 the sway took a hand 35 mm off the beam, here 22. */
export const LOAD_REACH = 0.92;
/** #6499: the crouch of a body before it takes hold of a load and after it lets go: its hips go down no faster than they
 *  would fall (`downTime`), or, where the page learns of the hold later than that, over the time that is left. */
export function stoopPosture(d: Dims, { down, up }: Stoop): Posture {
  const part = (w: Stoop['down'], share: (depth: number) => number): Posture => {
    if (!w) return NEUTRAL;
    const c = Math.cos(w.at.yaw), s = Math.sin(w.at.yaw), [x, y, z] = w.at.p, ts: Target[] = [];
    for (const [q, sign] of [[w.hands.left, -1], [w.hands.right, 1]] as const) if (q) {
      const rx = q[0] - x, rz = q[2] - z;
      ts.push({ f: rx * c + rz * s, up: q[1] - y, lat: sign * Math.max(0.01, sign * (-rx * s + rz * c)) });
    }
    const p = loadPosture(d, ts, LOAD_REACH), k = smooth(clamp01(share(p.drop)));
    return { drop: p.drop * k, bend: p.bend * k, rise: p.rise * k, kneel: 0 };
  };
  const from = part(up, (depth) => 1 - up!.after! / downTime(depth));
  const to = part(down, (depth) => 1 - down!.before! / Math.max(0.05, Math.min(downTime(depth), down!.known ?? Infinity)));
  return { drop: Math.max(from.drop, to.drop), bend: Math.max(from.bend, to.bend), rise: Math.max(from.rise, to.rise), kneel: 0 };
}

/** How long before a hold and after it the page looks for a way down or up, µs. */
const STOOP=700000;
/** A body took hold at `at`; the page has known of it since `known` (drawn time, -Infinity: all along). */
type HoldStart={at:number;known:number;grips:CarryGrips};
const startsOf=new WeakMap<object,Map<string,HoldStart[]>>();
function starts(records:RecordedCarry){
 const{record,crews,known}=records.holdsOnRecord(),old=startsOf.get(record);if(old)return old;
 const all=new Map<string,HoldStart[]>();startsOf.set(record,all);
 for(const h of crews){let before=new Set<string>();for(const{at,value}of h){
  const now=new Set(value.phase==='souls:released'?[]:value.holds.map(p=>p.body));
  // The first tick of a hold is dated one tick after it began (`sinceUs`).
  for(const body of now)if(!before.has(body)){const list=all.get(body)??[];all.set(body,list);
   list.push({at:value.sinceUs<at&&at-value.sinceUs<=100000?value.sinceUs:at,known:known.get(value)??-Infinity,grips:value});}
  before=now;}}
 return all;
}
/** The ways of the bodies drawn with `carriers` (a page's `bodies`), by the entity each is drawn as. */
export function stoopsOf(carriers:object):Map<string,Stoop>{
 const out=new Map<string,Stoop>(),from=carriersFrom(carriers);if(!from)return out;
 const{bodies,records,at,byBody,unsure}=from,began=starts(records);
 for(const[body,entity]of byBody){const drawn=bodies[entity];if(unsure.has(entity)||drawn&&!drawn.preparing&&drawn.phase!=='souls:released')continue;
  /** The hands of hold `g` on its load as that lies at `loadAt`, and where the body stands at `when`. */
  const way=(g:CarryGrips,when:number,loadAt:number)=>{if(records.keptAt(g.load,at))return;
   const pose=records.pose(g.load,loadAt),person=records.pose(body,when),order=records.anatomical(g,body)??[0,1],hold=g.holds.find(h=>h.body===body);if(!pose||!person||!hold)return;
   const points=hold.handsUm.map(p=>worldPoint(pose,p)),hands={left:points[order[0]],right:points[order[1]]};
   return{hands,at:{p:person.p,yaw:-2*Math.atan2(person.q[2],person.q[0])}};};
  const next=(began.get(body)??[]).reduce<HoldStart|null>((a,s)=>s.at>at&&s.at-at<=STOOP&&(!a||s.at<a.at)?s:a,null),end=records.releaseBefore(body,at);
  const down=next&&way(next.grips,next.at,at),up=end&&at-end.sinceUs<STOOP&&way(end,end.sinceUs,end.sinceUs);
  if(down||up)out.set(entity,{...(down?{down:{...down,before:(next.at-at)/1e6,known:(next.at-next.known)/1e6}}:{}),...(up?{up:{...up,after:(at-end.sinceUs)/1e6}}:{})});
 }
 return out;
}
