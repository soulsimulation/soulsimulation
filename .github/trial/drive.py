import json,subprocess,time,pathlib,os,sys,re
D=pathlib.Path(sys.argv[1]); arm=sys.argv[2]
def P(*a): print(arm,*a,flush=True)
def soul(*a):
    p=subprocess.run([str(D/'souls/ada/soul'),*a],capture_output=True,timeout=300)
    try: return json.loads(p.stdout.decode().strip().split('\n')[-1])
    except Exception: return {'raw':(p.stdout+p.stderr).decode()[-400:]}
def car_at():
    try:
        r=json.loads(subprocess.run(['tail','-n','1',str(D/'pairs.jsonl')],capture_output=True).stdout)
        return [[round(v,1) for v in c['xyz']] for c in r['cars'] if c and c['xyz']]
    except Exception as e: return str(e)
def go(what,*a):
    t=time.time(); v=soul(*a,'--wait'); r=v.get('receipt') or {}; q=r.get('sequence')
    for _ in range(6):
        if v.get('phase')!='running' or q is None: break
        v=soul('receipt',str(q),'--wait'); r=v.get('receipt') or r
    said=[(x.get('answer'),x.get('reason',''),x.get('detail') or '') for x in r.get('answers',[])]
    P(what,'took',round(time.time()-t,1),'s',v.get('phase'),v.get('code',''),said or str(v.get('detail',v))[:900],'| car at',car_at(),'| load',round(os.getloadavg()[0])); return json.dumps(v)
P('start',json.dumps(soul('start'))[:80]); time.sleep(8)
rows=[]
for w in ('RedCar','red car','car'): rows+=soul('find',w).get('found',[])
red=[r for r in rows if r.get('name')=='RedCar'] or [r for r in rows if re.search(r'(^|[:_])(open_)?car$',r.get('kind','')) and 'cable' not in r.get('kind','')]
P('car',[(r.get('id'),r.get('kind'),r.get('name')) for r in red][:3]); car=red[0]['id']
go('walk','act','walk:'+car); go('ride','act','ride:'+car)
for place in ('place-eden-market-kiosks','place-eden-gardens','place-social-eden-fire-circle','place-eden-performance-stage','place-social-eden-dining'):
    for i in range(3):
        go('back to 63.5,0','act','drive:63.5,0'); time.sleep(3)
        v=go(f'ROUND {i+1} {place}','act','drive:'+place); time.sleep(3)
        m=re.findall(r'(?:it can come to|to the nearest place that has, if it can come to) \((-?[0-9.]+), (-?[0-9.]+)\) m',v)
        if m: go(f'  ON TO THE SPOT {m[-1]}','act','drive:%s,%s'%m[-1]); time.sleep(3)
go('rise','act','rise'); soul('quit')
