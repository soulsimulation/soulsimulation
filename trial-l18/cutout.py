# cutout.py <eden facts> <x> <z> <radius m> <out>: the public template's things, places and ground round one spot, as a small world of its own
import json,sys
src,x,z,r,out=sys.argv[1],float(sys.argv[2])*1000,float(sys.argv[3])*1000,float(sys.argv[4])*1000,sys.argv[5]
f=json.load(open(src)); near=lambda px,pz: abs(px-x)<=r and abs(pz-z)<=r
tops={t['id'] for t in f['things'] if not t.get('parent') and near((t.get('world') or t['pose'])[0],(t.get('world') or t['pose'])[2])}
keep=set(tops); grew=True
while grew:
    grew=False
    for t in f['things']:
        if t['id'] not in keep and t.get('parent') in keep: keep.add(t['id']); grew=True
f['things']=[t for t in f['things'] if t['id'] in keep]
f['doors']=[d for d in f['doors'] if d.get('door') in keep and d.get('thing') in keep]
def pts(p):
    for k in ('polygon','line','path'):
        if p.get(k): yield from p[k]
f['places']=[p for p in f['places'] if any(near(q[0],q[1]) for q in pts(p)) and p.get('of')!='thing']
g=f.get('ground')
if g:
    m=g['tileM']*1000
    f['ground']={**g,'tiles':[t for t in g['tiles'] if t['tx']*m<x+r and (t['tx']+1)*m>x-r and t['tz']*m<z+r and (t['tz']+1)*m>z-r]}
f['bake']={}; f['byRef']={}
json.dump(f,open(out,'w')); print(out,len(f['things']),'things',len(f['places']),'places',len(f['ground']['tiles']) if g else 0,'tiles',list(f)[:12])
print([ (t['id'],t['def'],(t.get('world') or t['pose'])) for t in f['things'] if t['def'].split('@')[0] in('core-cottage','core-shop')][:8])
