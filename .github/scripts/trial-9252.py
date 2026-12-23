# TRIAL, never merged (#9252): the walks among still bodies, main's beside the change's.
import re, sys
A, B = (sys.argv + ["", "0", "1"])[1:3] if len(sys.argv) > 2 else ("0", "1")
def read(v, s, p, l):
    out = {}
    for line in open(f"out/w-{v}-{s}-{p}-{l}.txt", errors="replace"):
        m = re.match(r"W (\d+) (\w+) (\d+) (\S+) (\w+) (\d+) (-?\d+) (-?\d+)", line)
        if m:
            out[(s, m[2], int(m[3]))] = (m[4], m[5] == "true", int(m[6]), int(m[7]), int(m[8]))
    return out
for l in (0, 1):
    for p in (0, 1):
        a, b = {}, {}
        for s in range(4):
            a.update(read(A, s, p, l)); b.update(read(B, s, p, l))
        for case in ("corner", "goal", "strip"):
            ks = [k for k in a if k[1] == case]
            def home(d): return sum(d[k][0].startswith("Done") and not d[k][1] for k in ks)
            def done(d): return sum(d[k][0].startswith("Done") for k in ks)
            print(f"ladder {l} place {p} {case}: {len(ks)} walks; ended main {done(a)} now {done(b)}; at their goal main {home(a)} now {home(b)}; "
                  f"ticks main {sum(a[k][2] for k in ks)} now {sum(b[k][2] for k in ks)}; over 1 s sooner {sum(b[k][2] < a[k][2] - 20 for k in ks)}, "
                  f"later {sum(b[k][2] > a[k][2] + 20 for k in ks)}; over 4 s sooner {sum(b[k][2] < a[k][2] - 80 for k in ks)}, later {sum(b[k][2] > a[k][2] + 80 for k in ks)}; "
                  f"nearest main {min(a[k][4] for k in ks)} now {min(b[k][4] for k in ks)} mm")
        lost = [k for k in a if a[k][0].startswith("Done") and not b[k][0].startswith("Done")]
        won = [k for k in a if b[k][0].startswith("Done") and not a[k][0].startswith("Done")]
        print("   lost", len(lost), lost[:8], "won", len(won), won[:8])
