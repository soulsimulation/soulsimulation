# TRIAL: per phase of the count, where a pick-up or a set-down spends its time.
import re
ph=[]
for l in open('/tmp/said.txt',errors='replace'):
    m=re.match(r'(\d+) #10384 ([^:]*): "ticks"',l)
    if m: ph.append((int(m[1]),m[2]))
B={};I={};O={};act=[];W=[];R=[];OO=[];H=[];F=[];edits=[]
def num(t):
    m=re.search(r'\d+',t); return int(m[0]) if m else None
for l in open('/tmp/line.txt',errors='replace'):
    p=l.split(); t=int(p[0]); k=p[1]
    if k=='B': B[num(p[2])]=t
    elif k=='I': I.setdefault(num(p[2]),t)
    elif k=='O':
        i=num(p[2]); O.setdefault(i,t); OO.append(t)
        if p[3]=='true': edits.append(t)
    elif k=='E':
        i=num(p[2])
        if i in B and i in I and i in O: act.append((B[i],I[i],O[i],t))
    elif k=='R': R.append(t)
    elif k=='W': W.append(t)
    elif k=='H': H.append(t)
    elif k=='F': F.append((t,int(p[2])))
med=lambda v: sorted(v)[len(v)//2] if v else -1
top=lambda v: max(v) if v else -1
was=min(B.values()) if B else 0
def held(a,b):
    # The longest run of ticks one after another in which an edit was held.
    most=run=0; last=None
    for t in H:
        if not a<=t<b: continue
        run=run+1 if last is not None and t-last<=75 else 1
        last=t; most=max(most,run)
    return most
for end,name in ph:
    a=[x for x in act if was<=x[0]<end]; f=[n for t,n in F if was<=t<end]; w=sum(was<=t<end for t in W); e=sum(was<=t<end for t in edits)
    s=(end-was)/1000 or 1
    n=[f.count(0),f.count(1),f.count(2),sum(3<=x<=5 for x in f),sum(6<=x<=10 for x in f),sum(x>10 for x in f)]
    print(f"TIMES {name:34s} {s:4.0f} s; {len(a)} with a map; before the line {med([x[1]-x[0] for x in a])}/{top([x[1]-x[0] for x in a])}, in it {med([x[2]-x[1] for x in a])}/{top([x[2]-x[1] for x in a])}, map to answer {med([x[3]-x[2] for x in a])}/{top([x[3]-x[2] for x in a])} ms; edits' maps {e}; ticks that waited {w} of {s*20:.0f}, an edit held {sum(was<=t<end for t in H)}, at most {held(was,end)} ticks on end; ways found {len(f)}, lost before 0/1/2/3-5/6-10/more {n} most {top(f)}")
    import bisect
    on=[];gap=[]
    for r in R:
        if not was<=r<end: continue
        i=bisect.bisect_right(OO,r)
        if i: on.append(r-OO[i-1])
        if i<len(OO): gap.append(OO[i]-r)
    print(f"TIMES   {name:32s} maps {len(on)}, {len(on)/s:.1f} a second; with the checker {med(on)}/{top(on)} ms, then until the next is sent {med(gap)}/{top(gap)} ms, sent at once {sum(g<=60 for g in gap)}")
    was=end
