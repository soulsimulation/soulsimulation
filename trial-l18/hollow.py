# hollow.py <cutout> <thing id> <out prefix> <depth mm…>: that one building alone, in a made-up hollow so deep, and on level ground (0)
import json,sys,base64,struct
f=json.load(open(sys.argv[1])); i=sys.argv[2]; pre=sys.argv[3]
b=next(t for t in f['things'] if t['id']==i); kids=[t for t in f['things'] if t.get('parent')==i]
g=f['ground']; m=g['tileM']; n=len(base64.b64decode(g['tiles'][0]['heights']))//4; side=round(n**.5); step=m/(side-1)
x0,z0=b['pose'][0]/1000,b['pose'][2]/1000
for depth in map(int,sys.argv[4:]):
    t2=json.loads(json.dumps([b]+kids)); dy=-depth-t2[0]['pose'][1]
    t2[0]['pose'][1]+=dy
    for t in t2:
        if t.get('world'): t['world'][1]+=dy
    tiles=[]
    for t in g['tiles']:
        hs=[]
        for j in range(side):
            for k in range(side):
                x=t['tx']*m+k*step; z=t['tz']*m+j*step; out=max(abs(x-x0)-9,abs(z-z0)-9,0); hs.append(-int(max(depth-400*out,0)))
        tiles.append({**t,'heights':base64.b64encode(struct.pack('<%di'%len(hs),*hs)).decode(),'classes':base64.b64encode(bytes(len(base64.b64decode(t['classes'])))).decode()})
    r=26000; X,Z=int(x0*1000),int(z0*1000)
    o={**f,'things':t2,'doors':[d for d in f['doors'] if d.get('thing')==i],'places':[{"id":"p","name":"yard","kind":"zone","of":"area","polygon":[[X-r,Z-r],[X+r,Z-r],[X+r,Z+r],[X-r,Z+r]]}],'ground':{**g,'tiles':tiles}}
    json.dump(o,open(f'{pre}-{depth}.json','w')); print(pre,depth,len(t2),'things')
