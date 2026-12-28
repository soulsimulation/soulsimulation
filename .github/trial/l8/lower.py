# TRIAL, never merged. lower.py <measured.json> <repository>: the total becomes the measured one, a chunk's line only goes down, lines of files that are gone leave
import json,sys,re
now=json.JSONDecoder().raw_decode(open(sys.argv[1]).read())[0];f=sys.argv[2]+'/tools/test-harness/bundle-budget/baseline.json';t=open(f).read();b=json.loads(t)
assert now['total']['gzip']<b['total']['gzip'] and now['total']['bytes']<b['total']['bytes'],'the total would rise'
out=[];low=gone=0
for l in t.split('\n'):
    m=re.match(r'  ("(?:[^"]+)"): (\{.*\})(,?)$',l)
    if m:
        k=json.loads(m[1]);o=json.loads(m[2]);n=now['chunks'].get(k)
        if n is None: gone+=1;print('gone',k);continue
        if k!='assets/materials.js' and n['gzip']<=o['gzip'] and n['bytes']<=o['bytes'] and n!=o: low+=1;l='  %s: %s%s'%(m[1],json.dumps(n,separators=(',',':')),m[3])
    out.append(l)
s='\n'.join(out);s=re.sub(r'("total": \{\n  "files": )\d+(,\n  "bytes": )\d+(,\n  "gzip": )\d+',lambda m:f"{m[1]}{now['total']['files']}{m[2]}{now['total']['bytes']}{m[3]}{now['total']['gzip']}",s)
s=re.sub(r',(\n \}\n\})',r'\1',s);c=json.loads(s)
for k,v in c['chunks'].items(): assert v['gzip']<=b['chunks'][k]['gzip'] and v['bytes']<=b['chunks'][k]['bytes'],k
open(f,'w').write(s);print('total',b['total'],'->',c['total'],'lines lowered',low,'gone',gone,'free packed',int(c['total']['gzip']*.1))
