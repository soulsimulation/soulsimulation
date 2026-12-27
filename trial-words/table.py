# table.py <folder>: each run's lost lines, and whether the store dropped each for another word under its id and moment. Exits 0.
import sys,glob,re,os
S=dict(red=0,lost=0,dropped=0,other=0,drops=0,twice=0,apart=0,met=0)
runs=sorted(glob.glob(sys.argv[1]+'/*.log'),key=lambda f:int(re.sub(r'\D','',os.path.basename(f))))
for f in runs:
    t=open(f,errors='replace').read(); ok='\nexit 0' in t; S['red']+=not ok
    back=re.search(r'(\d+) ms  the world listens\b',t); back=int(back[1]) if back else 0
    lost={m[1]:(int(m[2]),int(m[3])) for m in re.finditer(r'LOST "(Ada, line \d+)": sent (\d+) ms, answered (\d+) ms',t)}
    due={l:a for l,a in lost.items() if a[1]>=back}
    made={}; given={}; drops=[]; seen=set()
    d=f[:-4]+'.diag'
    for l in open(d,errors='replace') if os.path.exists(d) else []:
        m=re.match(r'(MADE|GIVEN|DROPPED) (\S+)(.*) text Some\("(.*)"\)',l)
        if not m: continue
        what,own,facts,text=m.groups()
        if what=='MADE': made[(own,text)]=facts
        elif what=='GIVEN': given.setdefault(own,[]); given[own]+=[text]; seen.add(text)
        elif given[own][0]!=text and (own,text) not in [(o,x) for o,x,_ in drops]: drops.append((own,text,given[own][0]))
    names={x for _,x,_ in drops}
    kept=[(o,x,g[0]) for o,g in given.items() for x in dict.fromkeys(g) if x!=g[0] and (o,x,g[0]) not in drops]
    S['apart']+=len(kept); S['met']+=bool(kept or drops)
    S['lost']+=len(due); S['dropped']+=len(set(due)&names); S['other']+=len(set(due)-names); S['drops']+=len(drops); S['twice']+='came twice' in t
    if ok and not drops and not kept: continue
    print(f"-- run {os.path.basename(f)} {'green' if ok else 'RED'}; the world listens at {back} ms; lost of the new world: {due}")
    for own,text,first in drops:
        print(f'   DROPPED "{text}":{made.get((own,text))}\n       FOR "{first}":{made.get((own,first))}')
    for own,text,first in kept: print(f'   KEPT APART "{text}":{made.get((own,text))}\n       FROM "{first}":{made.get((own,first))}')
    for l in set(due)-names: print(f'   LOST AND NOT DROPPED THERE: "{l}" {due[l]}; did it reach the store: {l in seen}')
    if not ok and not due: print('   '+' / '.join(re.findall(r"panicked at .*\n.*",t))[:500])
print(f"TABLE {len(runs)} runs, {S['red']} red; {S['lost']} lines of the new world lost: {S['dropped']} dropped in the store for another word under their id, {S['other']} NOT; {S['drops']} such drops in all; {S['apart']} words kept apart from one under their id and moment; {S['met']} runs met one; {S['twice']} runs with a line twice")
