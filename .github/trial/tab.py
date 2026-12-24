import re,collections
c=collections.defaultdict(collections.Counter); t=collections.defaultdict(list)
for l in open('/tmp/said.txt',errors='replace'):
    m=re.search(r'#10418 (\d+): (.*?), asked at \S+, after ([\d.]+)(ms|µs|s): Got \{ kind: (\d), reason: "([^"]*)"',l)
    if m: c[m[2]]['done' if m[5]=='1' else m[6]]+=1; t[m[2]].append(float(m[3])*{'s':1,'ms':1e-3,'µs':1e-6}[m[4]])
for w in c: v=sorted(t[w]); print(f'TRIAL   {w}: {dict(c[w])}, median {v[len(v)//2]:.2f} s, longest {v[-1]:.2f} s')
u=60-sum(c.get('a stool picked up',{}).values()); print(f'TRIAL   of 60 pick-ups never answered or never asked: {u}')
