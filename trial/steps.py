# steps.py <runbook> <world> <file> <byte> <commit> [size=0]: the runbook's two blocks as written, the names filled in.
import re,sys
t=open(sys.argv[1]).read(); s=t[t.index('## Words that do not read'):]; s=s[:s.index('\n## ',5)]
a,b=re.findall(r'```sh\n(.*?)```',s,re.S)
for k,v in {'<world>':sys.argv[2],'<text or removed>':sys.argv[3],'<byte>':sys.argv[4],'<commit>':sys.argv[5]}.items():
    assert k in a,k; a=a.replace(k,v)
assert not re.search(r'<[a-z ]+>',a+b),a+b
print(a+(sys.argv[6]+'\n' if len(sys.argv)>6 else '')+b,end='')
