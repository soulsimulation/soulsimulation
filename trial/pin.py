import re, sys
from collections import Counter
off, on = ([l.rstrip("\n") for l in open(p)] for p in sys.argv[1:3])
print("DIFF lines", len(off), len(on))
q = re.compile(r"orientation: Quat *(\{[^}]*\}|\([^)]*\))")
kinds, left, recs, n = Counter(), 0, set(), 0
for a, b in zip(off, on):
    if a == b: continue
    what = " ".join(a.split()[1:4])
    kinds[a.split()[1]] += 1; recs.add(a.split()[0])
    if q.sub("", a) != q.sub("", b):
        left += 1
        if left <= 6: print("DIFF more than the turn:\n  ", a[:600], "\n  ", b[:600])
    elif n < 3:
        n += 1; print("DIFF only the turn:\n  ", a[:500], "\n  ", b[:500])
print("DIFF by sort", dict(kinds), "in", len(recs), "records;", left, "differ in more than the turn")
