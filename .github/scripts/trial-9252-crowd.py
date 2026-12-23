# TRIAL, never merged (#9252): the crowd gate's figures over 18 seeds, main's beside the change's.
import json, os
for scene in ("mingle-24", "event-60", "indoors-12", "gather-50"):
    rows = {}
    for v in "01":
        by = {}
        what = {}
        for f in (0, 9):
            p = f"out/c-{v}-{scene}-{f}/crowd-gate.json"
            if not os.path.exists(p):
                print("MISSING", p); continue
            s = json.load(open(p))["scenes"][0]
            what = {b["bar"]: (b["what"], b["limit"]) for b in s["bars"]}
            print(f"{scene} form {v} from {f}: faults {s['faults']} panicked {s['panicked']}; {s['reported'][:300]}")
            for r in s["by_seed"]:
                by[r["seed"]] = r["figures"]
        rows[v] = (by, what)
    a, b = rows["0"][0], rows["1"][0]
    what = rows["0"][1]
    names = list(what)
    for i, bar in enumerate(names):
        def col(d): return [d[s][i] for s in sorted(d) if i < len(d[s])]
        ca, cb = col(a), col(b)
        n = max([len(x) for x in ca + cb] or [0])
        for j in range(n):
            xa, xb = [x[j] for x in ca if j < len(x)], [x[j] for x in cb if j < len(x)]
            print(f"{scene} bar {bar}.{j} main sum {sum(xa):.2f} max {max(xa or [0]):.2f} over {len(xa)} | now sum {sum(xb):.2f} max {max(xb or [0]):.2f} over {len(xb)} | {what[bar]}")
