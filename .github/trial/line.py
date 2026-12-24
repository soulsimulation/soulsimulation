# TRIAL: per phase, the length of the line and what had changed when a map was not written.
import re,collections
ph=[]
for l in open('/tmp/said.txt',errors='replace'):
    m=re.match(r'(\d+) #10384 ([^:]*): "ticks"',l)
    if m: ph.append((int(m[1]),m[2]))
L=[];C=collections.defaultdict(list);O=[];W=0
for l in open('/tmp/line.txt',errors='replace'):
    p=l.rstrip('\n').split(' ',2); t=int(p[0]); k=p[1]
    if k=='L': L.append((t,int(p[2])))
    elif k in 'SD': C[k].append((t,p[2]))
    elif k=='O': O.append(t)
was=ph[0][0]
for end,name in ph[1:]:
    each=[]
    a=was
    while a+19000<end:
        v=[n for t,n in L if a<=t<a+20000]
        each.append(f"{sum(v)/len(v):.1f}/{max(v)}" if v else "-"); a+=20000
    sent=sum(was<=t<end for t in O)
    print(f"LINE {name}: maps sent {sent}, {sent*60000/(end-was):.0f} a minute; length, mean/most, each 20 s: {' '.join(each)}")
    for k,w in (('S','not written'),('D','a body')):
        c=collections.Counter(re.sub(r' of \d+$','',x) for t,x in C[k] if was<=t<end)
        print(f"LINE   {w}: {sum(c.values())}: "+", ".join(f"{x} {n}" for x,n in c.most_common(12)))
    was=end
