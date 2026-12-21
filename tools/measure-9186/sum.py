import sys,glob,collections
def q(v,p): v=sorted(v); return v[min(len(v)-1,int(len(v)*p))] if v else 0
for f in sorted(glob.glob(sys.argv[1]+'.*')):
    g=collections.defaultdict(list); sp=collections.defaultdict(lambda: collections.defaultdict(list)); ph=collections.defaultdict(list); T=[]; W=[]
    for l in open(f):
        c=l.rstrip('\n').split('\t')
        if c[0]=='WEAR': W.append((int(c[1]),int(c[2]))); continue
        us=int(c[2]); k=c[4]; g[k].append(us); ph[k].append([int(x) for x in c[3].split(',')]); T.append((int(c[1]),us))
        for s in c[5].split() if len(c)>5 else []:
            n,v=s.split('='); a,b=v.split('/'); sp[k][n].append((int(a),int(b)))
    print('FILE',f.rsplit('/',1)[-1],'ticks',len(T))
    for k,v in g.items():
        if len(v)<5: continue
        print(f'  waits[{k}] n={len(v)} tick us p50={q(v,.5)} p99={q(v,.99)} max={max(v)} mean={sum(v)//len(v)} phases_p50={[q([p[i] for p in ph[k]],.5) for i in range(8)]}')
        for n,x in sorted(sp[k].items(), key=lambda t:-sum(b for a,b in t[1])):
            us=[b for a,b in x]
            print(f'      {n}: in {len(x)} of {len(v)} ticks, calls {sum(a for a,b in x)}, us p50={q(us,.5)} p99={q(us,.99)} max={max(us)} total_ms={sum(us)//1000}')
    for a,b in W:
        d=[(e,u) for e,u in T if e-u<b and e>a]; ends=[e for e,u in T if a-200000<e<b+200000]
        gaps=[y-x for x,y in zip(ends,ends[1:])]
        base=[u for e,u in T if not(e-u<b and e>a)]
        print(f'  WEARCHECK {(b-a)//1000} ms; ticks in it {len(d)}, longest {max([u for _,u in d] or [0])} us, longest gap between tick ends {max(gaps or [0])} us; other ticks p50={q(base,.5)} p99={q(base,.99)} max={max(base or [0])}')
