import json,math,sys,os
src,out=sys.argv[1],sys.argv[2]; os.makedirs(out,exist_ok=True)
LOOSE={'sink-counter-lip','dry-goods-long-shelf','stored-stock-pot','fridge-top-electric-kettle'}
base=open(src).read()
def shifted(dx,dz):
    f=json.loads(base); T={t['id']:t for t in f['things']}
    ch=next(t for t in f['things'] if t['def'].startswith('mars-fidelity-chiba'))
    ki=next(t for t in f['things'] if t['def'].startswith('mars-fidelity-kitchen'))
    a=math.radians(ch['world'][3]/1000); X=round(dx*math.cos(a)+dz*math.sin(a)); Z=round(-dx*math.sin(a)+dz*math.cos(a))
    def under(t):
        while t:
            if t is ki: return True
            t=T.get(t.get('parent') or '')
        return False
    n=0
    for t in f['things']:
        loose=t.get('name') in LOOSE and not t.get('parent')
        if under(t) or loose or (t.get('parent') and T[t['parent']].get('name') in LOOSE):
            t['world'][0]+=X; t['world'][2]+=Z; n+=1
            if t is ki or loose: t['pose'][0]+=X; t['pose'][2]+=Z
    return f,n
for a in sys.argv[3:]:
    dx,dz=map(int,a.split(','))
    f,n=shifted(dx,dz); json.dump(f,open(f'{out}/{dx}_{dz}.json','w'),separators=(',',':')); print(a,n,'things moved')
