set +e
L=crates/worldd/tests/acts/lying_room.rs; R=crates/skills/src/route.rs
for a in 20 50; do test "$(grep -cF "walk(Counts::Middle, $a)," $L)" = 1 || exit 1; sed -i "s/walk(Counts::Middle, $a),/first.clone(),/" $L; done
build() {
  touch $R; cargo test --locked -p worldd --test acts --no-run > $RUNNER_TEMP/err-$1 2>&1; b=$?
  x=$(sed -n 's/.*Executable.*(\(.*\)).*/\1/p' $RUNNER_TEMP/err-$1 | tail -1); case "$x" in /*) ;; *) x="$PWD/$x";; esac
  test $b = 0 -a -f "$x" || { echo "EXITS build-$1=$b"; tail -40 $RUNNER_TEMP/err-$1; exit 1; }
  cp "$x" $RUNNER_TEMP/bin-$1; echo "BUILT $1 $(sha256sum $RUNNER_TEMP/bin-$1 | cut -c1-12) $(date -u +%T)"; }
cp $R $RUNNER_TEMP/route-mine.rs; build mine
git show "$BASE:v2/$R" > $R; build base
cd crates/worldd; export RUNNER_TEMP
for a in mine base; do
  for k in bend niche camp two straight one does; do echo "$a $k 900"; done | xargs -P 4 -L 1 bash -c 'LYING_CASES=1060 LYING_KIND=$1 timeout $2 $RUNNER_TEMP/bin-$0 i10258_heads_and_feet_lose --nocapture --test-threads=1 2>&1 | grep "SWEEP\|^#10258\|panicked\|result:" > $RUNNER_TEMP/out-$0-$1; true'
  echo "SWEPT $a $(date -u +%T)"; grep -h '^#10258\|result:' $RUNNER_TEMP/out-$a-*
done
python3 - "$RUNNER_TEMP" <<'P'
import re,sys,collections,os
T=sys.argv[1]; W=r'\((?:Ok\((\d+)\)|Err\("(.*?)"\)), (\d+), (\d+)\)'
def read(a,k):
    out={}
    p=f"{T}/out-{a}-{k}"
    if not os.path.exists(p): return out
    for l in open(p):
        i=l.find("SWEEP")
        if i<0: continue
        h=l[i:].split()[:4]; w=[(int(m[0]) if m[0] else None,m[1],int(m[2]),int(m[3])) for m in re.findall(W,l[i:])]
        if len(w)==4: out[int(h[2]),h[3]]=w
    return out
kinds="one two camp does straight niche bend".split()
def okf(key): 
    lim=60 if key[1]=="Order" else 300
    return lambda x: x[0] is not None and x[2]<=lim
for a in ("base","mine"):
    for k in kinds:
        got=read(a,k); c=collections.Counter(); bad=[]
        for key,w in got.items():
            ok=okf(key); c["walks"]+=1
            c["lost_middle"]+=not ok(w[0]); c["lost_now"]+=not ok(w[3])
            if ok(w[0]):
                c["first_ok"]+=1; c["LOST_now"]+=not ok(w[3]); c["over2_now"]+=ok(w[3]) and w[3][0]-w[0][0]>2000
                if not ok(w[3]): bad.append((key,w[0],w[3]))
        print("SUM",a,k,dict(c)); print("LOST",a,k,bad[:12])
for a,b in (("base","mine"),):
    for k in kinds:
        A,B=read(a,k),read(b,k)
        for i,n in ((0,"middle"),(3,"now")):
            c=collections.Counter(); d=[]; worse=[]; won=[]
            for key in A.keys()&B.keys():
                ok=okf(key); x,y=A[key][i],B[key][i]
                c["both"]+=1; c["same"]+=x==y
                if ok(x) and not ok(y): c["lost"]+=1; worse.append((key,x,y))
                elif ok(y) and not ok(x): c["won"]+=1; won.append((key,x,y))
                elif ok(x) and ok(y) and x!=y:
                    d.append(y[0]-x[0]); c["over2_longer"]+=y[0]-x[0]>2000; c["over2_shorter"]+=x[0]-y[0]>2000
                    if y[0]-x[0]>2000: worse.append((key,x,y))
            d.sort()
            print("PAIR",b,"against",a,k,n,dict(c),"differ",len(d),"mean",sum(d)//max(1,len(d)),"least",d[0] if d else None,"most",d[-1] if d else None)
            print("WORSE",b,"against",a,k,n,worse[:14]); print("WON",b,"against",a,k,n,won[:6])
P
