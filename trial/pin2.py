import re, sys
from collections import Counter, defaultdict
def load(p):
    d = defaultdict(list)
    for l in open(p):
        l = l.rstrip("\n"); k, what, rest = l.split(" ", 2)
        d[int(k), what].append(rest)
    return d
q = re.compile(r"orientation: Quat *\{[^}]*\}")
idr = re.compile(r"counter: (\d+)")
off, on = load(sys.argv[1]), load(sys.argv[2])
c, extra, ex, bodies = Counter(), Counter(), [], set()
last = {}
for key in sorted(set(off) | set(on)):
    a, b = off.get(key, []), on.get(key, [])
    if key[1] == "row":
        pa, pb = ({idr.search(r).group(1): r for r in x} for x in (a, b))
        for i in sorted(set(pa) | set(pb), key=int):
            x, y = pa.get(i), pb.get(i)
            if x and y and x != y: c["row, only the turn" if q.sub("", x) == q.sub("", y) else "row, MORE than the turn"] += 1; bodies.add(i)
            if not x:
                same = i in last and q.sub("", last[i]) == q.sub("", y)
                extra["row only with the rule on, " + ("where it last stood, turned" if same else "ELSEWHERE")] += 1; ex.append((key[0], i))
            if not y: extra["row only with the rule OFF"] += 1; ex.append((key[0], i, "off only"))
            if y: last[i] = y
        continue
    if len(a) != len(b): c[key[1] + ", ANOTHER NUMBER"] += 1; continue
    for x, y in zip(a, b):
        if x == y: continue
        more = q.sub("", x) != q.sub("", y)
        c[key[1] + (", MORE than the turn" if more else ", only the turn")] += 1
        if more and c[key[1] + ", MORE than the turn"] <= 5:
            i = next((n for n, (s, t) in enumerate(zip(x, y)) if s != t), 0)
            print("PIN2 more:", key, "\n  ", x[:120], "...", x[max(0, i - 160):i + 200], "\n  ", y[max(0, i - 160):i + 200])
print("PIN2", dict(c)); print("PIN2 rows", dict(extra), ex[:12], "bodies", len(bodies))
