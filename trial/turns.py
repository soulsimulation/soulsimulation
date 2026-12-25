# Trial only: how often the rule turned a body, and whether any body was turned again and again.
import sys, re, collections
for f in sys.argv[1:]:
    by = collections.defaultdict(list)
    try: lines = open(f).read().splitlines()
    except FileNotFoundError: print(f, "no turns"); continue
    last, worlds = {}, collections.Counter()
    for l in lines:
        m = re.match(r"(\d+) (ThreadId\(\d+\)) (.*) (-?\d+) (-?\d+) (-?\d+) (-?\d+) (-?\d+)$", l)
        if not m: print("odd line", l[:120]); continue
        # The time running back in one thread is the next world of that test.
        k, at = m.group(1, 2), int(m.group(4))
        if at < last.get(k, 0): worlds[k] += 1
        last[k] = at
        by[(*m.group(1, 2, 3), worlds[k])].append(tuple(int(x) for x in m.group(4, 5, 6, 7, 8)))
    n = sum(map(len, by.values())); again = 0; worst = (0, None); small = 0
    for k, v in by.items():
        v.sort()
        for a, b in zip(v, v[1:]):
            if b[0] - a[0] < 2_000_000: again += 1
        for i in range(len(v)):
            c = sum(1 for x in v[i:] if x[0] - v[i][0] <= 10_000_000)
            if c > worst[0]: worst = (c, [x for x in v[i:] if x[0] - v[i][0] <= 10_000_000][:8])
        small += sum(1 for x in v if abs((x[2] - x[1] + 180) % 360 - 180) < 5)
    print(f"TURNS {f}: {n} turns of {len(by)} bodies; {again} came under 2 s after the one before; {small} under 5 degrees; most in 10 s for one body {worst[0]}: {worst[1]}")
