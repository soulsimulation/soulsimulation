"""Measure only the first seated part. All distances are micrometres."""
from collections import Counter, defaultdict
import json
import math
import os
from pathlib import Path

SRC=Path.cwd()
NAMES=['deck_beam','rack_upright_12ft','two_by_four','plywood_sheet']
GEOM={'mars:'+s:json.loads((SRC/'content/kinds/construction'/(s+'.json')).read_text())['geometry'] for s in NAMES}
COLS='tick load crew phase body assigned depthUm loadX loadY loadZ qw qx qy qz footX footY footZ footUpdatedTick'.split()
PHASES=['souls:'+s for s in 'lift carry set-in return supported-return released held raise lower'.split()]
R=280000
H=1750000
READ=1000

def div(n,d):
    return (1 if (n<0)==(d<0) else -1)*(abs(n)//abs(d))
def near(n,d):
    return div(n+(d//2 if n>=0 else -(d//2)),d)
def rotate(q,v):
    w,x,y,z=q
    a,b,c=v
    n=w*w+x*x+y*y+z*z
    u,j,k=y*c-z*b,z*a-x*c,x*b-y*a
    return (near(n*a+2*(w*u+y*k-z*j),n),near(n*b+2*(w*j+z*u-x*k),n),near(n*c+2*(w*k+x*j-y*u),n))
def plus(p,v):
    return tuple(a+b for a,b in zip(p,v))
def boxes(kind,pose):
    # Exact entry aliases only. The selected four kinds all have non-yawed solid rows.
    x,y,z=pose[:3]
    q=pose[3:]
    w,h,d=GEOM[kind]['bounds_mm']
    def corners(c,half):
        return [plus(c,rotate(q,tuple(-r if i&(1<<k) else r for k,r in enumerate(half)))) for i in range(8)]
    full=corners(plus((x,y,z),rotate(q,(0,h*500,0))),(w*500,h*500,d*500))
    rows=[]
    for cx,cz,hx,hz,yaw,y0,y1 in GEOM[kind].get('solids_mm',[[0,0,w//2,d//2,0,0,h]]):
        assert yaw==0
        pos=plus((x,y,z),rotate(q,(cx*1000,0,cz*1000)))
        rows.append([plus(pos,rotate(q,((hx if i&1 else -hx)*1000,(y1 if i&2 else y0)*1000,(hz if i&4 else -hz)*1000))) for i in range(8)])
    return full,rows

def cross(a,b,p):
    return (b[0]-a[0])*(p[1]-a[1])-(b[1]-a[1])*(p[0]-a[0])
def hull(points):
    p=sorted(set(points))
    if len(p)<=2:return p
    def side(seq):
        h=[]
        for a in seq:
            while len(h)>1 and cross(h[-2],h[-1],a)<=0:h.pop()
            h.append(a)
        return h[:-1]
    return side(p)+side(reversed(p))
def cut(c,y):
    pts=[]
    for i,(ax,ay,az) in enumerate(c):
        for bit in (1,2,4):
            if i&bit:continue
            bx,by,bz=c[i|bit]
            if y<min(ay,by) or y>max(ay,by):continue
            if ay==by:pts.extend([(ax,az),(bx,bz)])
            else:pts.append((ax+div((bx-ax)*(y-ay),by-ay),az+div((bz-az)*(y-ay),by-ay)))
    return hull(pts)
def outside(poly,p):
    # Signed side distance when the foot lies inside the cross section.
    sides=[]
    closest=[]
    for a,b in zip(poly,poly[1:]+poly[:1]):
        dx,dz=b[0]-a[0],b[1]-a[1]
        px,pz=p[0]-a[0],p[1]-a[1]
        l2=max(1,dx*dx+dz*dz)
        t=max(0,min(l2,px*dx+pz*dz))
        sides.append((cross(a,b,p),math.isqrt(l2)))
        closest.append(math.isqrt((px-div(dx*t,l2))**2+(pz-div(dz*t,l2))**2))
    if len(poly)>2 and (all(c>=0 for c,_ in sides) or all(c<=0 for c,_ in sides)):
        return -min(abs(c)//n for c,n in sides)
    return min(closest)
def depth(c,foot):
    # Sim carry::clear::depth convention, applied at the logged load pose.
    x,y,z=foot
    low=min(a[1] for a in c)
    high=max(a[1] for a in c)
    lo,hi=max(low,y),min(high,y+H)
    if hi<=lo:return 0
    if any(all((a[i]-foot[i])*s>=R for a in c) for i in (0,2) for s in (-1,1)):return 0
    level=all(min(a[1]-low,high-a[1])<=2 for a in c)
    n=0 if level else (hi-lo)//100000+1
    result=0
    for k in range(n+1):
        poly=cut(c,div(low+high,2) if level else lo+(hi-lo)*k//n)
        if poly:result=max(result,R-outside(poly,(x,z)))
    return result

def check_assignments(a):
    trace=a['trace']['rows']
    states={}
    problems=Counter()
    transitions=iter(a['transitions'])
    upcoming=next(transitions,None)
    for row in trace:
        tick,load,crew,phase,body,assigned=row[:6]
        while upcoming and upcoming['tick']<=tick:
            states[int(upcoming['crew'])]=upcoming
            upcoming=next(transitions,None)
        current=states.get(crew)
        if not current or current['phase']!=PHASES[phase] or int(current['load'])!=load:
            problems['phaseOrLoadMismatch']+=1
        elif (str(body) in current['holders'])!=bool(assigned):problems['assignmentMismatch']+=1
    return dict(problems)

def hand_distances(a):
    # Independent reconstruction from the retained two load-local contact
    # vectors, including non-authored pairs on a raising or lowering frame.
    tr=a['trace']
    rows=tr['rows']
    assigned={i for i,r in enumerate(rows) if r[5]}
    stats=Counter()
    by_phase={}
    for pair in tr.get('hands',[]):
        if len(pair)!=8 or any(type(x)!=int for x in pair):raise ValueError('hand row')
        i,both,*hands=pair
        if i not in assigned or both not in [0,1]:raise ValueError('contact linkage')
        assigned.remove(i)
        row=rows[i]
        phase=PHASES[row[3]]
        if phase in ['souls:raise','souls:lower'] and not both:raise ValueError('pivot contacts')
        p,q,foot=row[7:10],row[10:14],row[14:17]
        a0,a1=hands[:3],hands[3:]
        active=by_phase.setdefault(phase,Counter())
        active['samples']+=1
        checked=[a0,a1] if both else [[div(x+y,2) for x,y in zip(a0,a1)]]
        for h in checked:
            x,y,z=[u-v for u,v in zip(plus(p,rotate(q,h)),foot)]
            rr=x*x+z*z
            off=math.isqrt(rr)
            active['maxPlanUm']=max(active.get('maxPlanUm',0),off)
            active['minUpUm']=min(active.get('minUpUm',y),y)
            active['maxUpUm']=max(active.get('maxUpUm',y),y)
            if (rr>700000**2 if both else off>700000) or y<=-500000 or y>2060000:
                active['reachFlags']+=1
                stats['reachFlags']+=1
    stats['missingHandRows']=len(assigned)
    return dict(stats),dict(by_phase)

def stream(a):
    tr=a['trace']
    if tr['columns']!=COLS or tr['phases']!=PHASES:raise ValueError('different trace schema')
    kinds={int(v['load']):v['kind'] for v in a['initialStock']}
    releases=defaultdict(list)
    for e in a['releases']:
        releases[(int(e['load']),int(e['crew']))].append(e['tick'])
    groups=defaultdict(list)
    by_load=defaultdict(set)
    boxes_cache={}
    stats=Counter()
    bodyset=set()
    for values in tr['rows']:
        assert len(values)==len(COLS) and all(type(v)==int for v in values)
        t,load,crew,code,b,assigned,d=values[:7]
        assert 0<=code<len(PHASES) and assigned in [0,1] and 0<=d<=R
        key=load,crew,b
        if values[-1]>t:stats['futureFoot']+=1
        if b in by_load[t,load,crew]:stats['duplicateBodyRow']+=1
        by_load[t,load,crew].add(b)
        bodyset.add(b)
        pose=tuple(values[7:14])
        foot=tuple(values[14:17])
        kind=kinds[load]
        boxkey=kind,pose
        if boxkey not in boxes_cache:boxes_cache[boxkey]=boxes(kind,pose)
        full,rows=boxes_cache[boxkey]
        native=depth(full,foot)
        material=max(depth(r,foot) for r in rows)
        stats['depthRows']+=1
        stats['assigned' if assigned else 'other']+=1
        if d>0:stats['positiveEncoded']+=1
        if native>0:stats['positiveBounds']+=1
        if material>0:stats['positiveMaterial']+=1
        if abs(d-min(material,R))>READ:stats['projectionDisagreement']+=1
        if previous:=groups[key]:
            prev=previous[-1]
            assert t>=prev['tick']
            if t>prev['tick']+1:stats['nonconsecutiveReads']+=1
        groups[key].append(dict(tick=t,kind=kind,phase=PHASES[code],assigned=assigned,pose=pose,foot=foot,depth=d,bound=native,material=material,footTick=values[-1]))
    stats['missingBodySamples']=sum(len(bodyset-rows) for rows in by_load.values())
    stats['bodies']=len(bodyset)
    stats['loads']=len(set(l for l,_,_ in groups))
    stats['omitted']=tr['omitted']
    stats['recordedLoadTicks']=len(by_load)
    stats['activeSamples']=sum(v.get('n',0) for v in a['holderRows'].values())
    # Never compare across an actual release or newly taken grip as one hold.
    runs=[]
    for key,rows in groups.items():
        current=[]
        for r in rows:
            if current and (r['assigned']!=current[-1]['assigned'] or any(current[-1]['tick']<t<=r['tick'] for t in releases[key[:2]])):
                runs.append((key,current))
                current=[]
            current.append(r)
        if current:runs.append((key,current))
    return dict(stats),runs


def packed(r):
    q=r['pose'][3:]
    axis=rotate(q,(0,1829000,0))
    center=plus(r['pose'][:3],axis)
    return [r['tick'],r['foot'],center,axis,r['depth'],r['material'],r['bound']]

def summary(key,rows,whole=False):
    measures={}
    for name in ['depth','material','bound']:
        peak=max(rows,key=lambda r:r[name])
        low=rows[0]
        diff=0
        witness=None
        for r in rows:
            growth=r[name]-low[name]
            if growth>diff:
                diff=growth
                witness=[low['tick'],r['tick']]
            if r[name]<low[name]:low=r
        measures[name]=[rows[0][name],peak[name],peak['tick'],rows[-1][name],diff,witness]
    out=dict(crew=key[1],body=key[2],assigned=rows[0]['assigned'],phase='continuous' if whole else rows[0]['phase'],first=rows[0]['tick'],last=rows[-1]['tick'],samples=len(rows),depths=measures)
    pairs=[(a,b) for a,b in zip(rows,rows[1:]) if b['tick']==a['tick']+1]
    turns=[]
    for a,b in pairs:
        x,_,z=packed(a)[3]
        u,_,v=packed(b)[3]
        if a['phase'] not in ['souls:raise','souls:lower'] and b['phase'] not in ['souls:raise','souls:lower'] and (x*v!=u*z or x*u+z*v<0):
            turns.append((a,b))
    out['changedHeading']=len(turns)
    out['stillFootTurns']=sum(a['foot']==b['foot'] for a,b in turns)
    out['movingFootSteps']=sum(a['foot']!=b['foot'] for a,b in pairs)
    for label,s in [('growth',pairs),('turn',turns),('stoppedTurn',[(a,b) for a,b in turns if a['foot']==b['foot']])]:
        if not s:continue
        a,b=max(s,key=lambda ab:ab[1]['material']-ab[0]['material'])
        if b['material']-a['material']>READ or label=='stoppedTurn':
            out[label]=[packed(a),packed(b)]
    if rows[0]['assigned'] or any(r['material'] or r['bound'] for r in rows):
        print('Contact',json.dumps(out,separators=(',',':')))

def main():
    a=json.loads((Path(os.environ['FRAME_OUT'])/'samples').read_text())
    stats,runs=stream(a)
    handstats,phases=hand_distances(a)
    print('Coverage',stats,handstats,check_assignments(a))
    print('Reach',json.dumps(phases))
    print('Depth units um. Each series is initial, peak, peak tick, final, largest rise, rise interval.')
    print('Witness fields are tick, feet, center, half-axis, projected, material, bound.')
    for key,rows in runs:
        if len({r['phase'] for r in rows})>1 and rows[-1]['tick']-rows[0]['tick']+1==len(rows):
            summary(key,rows,True)
        batch=[]
        for r in rows:
            if batch and (r['phase']!=batch[-1]['phase'] or r['tick']!=batch[-1]['tick']+1):
                summary(key,batch)
                batch=[]
            batch.append(r)
        if batch:summary(key,batch)
    tr=a['trace']
    holders=defaultdict(list)
    for i,both,*hands in tr['hands']:
        r=tr['rows'][i]
        values=[]
        for p in [hands[:3],hands[3:]]:
            x,y,z=[v-f for v,f in zip(plus(r[7:10],rotate(r[10:14],p)),r[14:17])]
            values.append([math.isqrt(x*x+z*z),y])
        holders[(r[2],r[4],PHASES[r[3]],both)].append((r[0],values))
    print('Hands by crew, body, phase, both-checked flag. Each hand is maximum plan, tick, minimum up, maximum up.')
    for k,rows in sorted(holders.items()):
        hands=[]
        for j in range(2):
            peak=max(rows,key=lambda x:x[1][j][0])
            hands.append([peak[1][j][0],peak[0],min(v[j][1] for _,v in rows),max(v[j][1] for _,v in rows)])
        print('Hands',k,len(rows),hands)
    assert len({b for _,b,p,_ in holders if p=='souls:lift'})==2
    assert any(p=='souls:raise' and both for _,_,p,both in holders)
    assert stats['assigned']==stats['activeSamples'] and stats['assigned']>0
    assert stats['loads']==1 and not handstats.get('missingHandRows')
    assert handstats.get('reachFlags',0)==sum(o['n'] for o in a['outliers'].values())
    assert not stats.get('duplicateBodyRow') and not check_assignments(a)
    assert not a['problems'].get('missingMembership') and not a['problems'].get('noFootPose')
    assert stats['bodies']==5 and not stats['missingBodySamples']
    assert not a['problems'].get('customWearCheckRequired')

if __name__=='__main__':main()
