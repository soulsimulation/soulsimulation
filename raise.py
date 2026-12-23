p='crates/worldd/src/engine/raise.rs'; L=open(p).read().split('\n')
print([i for i,l in enumerate(L) if 'debug_assertions' in l])
out=[]
for i,l in enumerate(L):
    if 'cfg(debug_assertions)' in l and '#[' in l and any(w in '\n'.join(L[i:i+8]) for w in ('RAISE_FAILS_BELOW_MM','test_fails_below')): continue
    out.append(l)
open(p,'w').write('\n'.join(out))
