# TRIAL: of one phase's stacks, the clock thread's time by function (a function counts once a stack).
import sys,re,collections
for f in sys.argv[1:]:
    inc=collections.Counter(); own=collections.Counter(); n=0; other=collections.Counter()
    for l in open(f,errors='replace'):
        l,c=l.rstrip('\n').rsplit(' ',1); c=int(c); p=l.split(';')
        if p[0]!='clock': other[p[0]]+=c; continue
        n+=c; fr=[re.sub(r'::h[0-9a-f]{16}$','',x) for x in p[1:]]
        for x in set(fr): inc[x]+=c
        if fr: own[fr[-1]]+=c
    print(f"== {f}: clock {n} samples; others {dict(other.most_common(6))}")
    if not n: continue
    ours=[(x,c) for x,c in inc.most_common(400) if re.search(r'worldd|sim::|replica|skills|bodies',x)]
    for x,c in ours[:46]: print(f"  {100*c/n:5.1f}%  {x[:150]}")
    print('  own:', '; '.join(f"{100*c/n:.1f}% {x[:80]}" for x,c in own.most_common(14)))
