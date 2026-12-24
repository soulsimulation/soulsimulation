import sys,time
f=open("/tmp/said.txt","w")
for l in sys.stdin:
    sys.stdout.write(l); sys.stdout.flush()
    f.write("%d %s"%(time.time()*1000,l[l.find("#10384"):] if "#10384" in l else l)); f.flush()
