import json,sys,glob,collections,statistics as st
R=collections.defaultdict(list)
for f in sorted(glob.glob(sys.argv[1]+'/*/table.json')):
    arm=f.split('/')[-2].rsplit('-',1)[0]; d=json.load(open(f))
    print(f.split('/')[-2],'floor',[(x['helpMs'],x['statusMs']) for x in d['floor']],'free',d.get('free'),'nodes',d.get('nodes'),'broke',d.get('broke'),d.get('failed'))
    for r in d['rows']:
        if r.get('way') and r.get('ok'): R[(arm,r['way'],r['name'])].append(r)
def m(rs,k):
    v=[r[k] for r in rs if r.get(k) is not None]
    return f"{st.median(v)/1000:.2f}" if v else '-'
for (a,w,n),rs in R.items():
    print(f"{a:22} {w:10} {n:11} n{len(rs)} answered {m(rs,'answeredMs')} world {m(rs,'worldMs')} box {m(rs,'boxMs')} first {m(rs,'firstMs')} rest {m(rs,'doneMs')}")
