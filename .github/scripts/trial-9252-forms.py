# TRIAL, never merged (#9252): judges a form of the walk beside main's. Ends 1 when any of the bar is missed.
import json, os, re, sys
N = sys.argv[1]
bad = []
def text(p):
    try: return open("out/" + p, errors="replace").read()
    except OSError: bad.append("missing " + p); return ""
def table(v):
    return {m[1]: (None if m[2] == "never" else int(m[2]), m[3], int(m[4])) for m in re.finditer(r"T (place=\S+ bodies=\S+ at=\S+ back=\S+) took=(\S+) how=(\S*) nearest=(\S+)", text(f"t-{v}.txt"))}
a, f, b = table("0"), table("5"), table(N)
print("== past bodies side by side, seconds: main | form 5 | this form")
s = lambda x: "never" if x is None else f"{x / 20:.2f}"
if len(a) != 20 or len(b) != 20: bad.append(f"table: {len(a)} and {len(b)} rows of 20")
for k in a:
    if k not in b or k not in f: bad.append("no row " + k); continue
    x, y = a[k][0], b[k][0]
    worse = y is None and x is not None or None not in (x, y) and y > x + 10
    if worse: bad.append(f"slower: {k}: main {s(x)}, this {s(y)}")
    print(f"{k}: {s(x)} | {s(f[k][0])} | {s(y)}{'  SLOWER' if worse else ''}   ends {a[k][1]} | {b[k][1]}, nearest {a[k][2]} | {b[k][2]}")
def walks(v, p, l):
    out = {}
    for q in range(4):
        for m in re.finditer(r"^\.*W (\d+) (\w+) (\d+) (\S+) (\w+) (\d+) (-?\d+) (-?\d+)", text(f"w-{v}-{q}-{p}-{l}.txt"), re.M):
            out[(q, m[2], int(m[3]))] = (m[4].startswith("Done"), m[5] == "true", int(m[6]))
    return out
print("== walks among still bodies")
for l in (0, 1):
    for p in (0, 1):
        x, y = walks("0", p, l), walks(N, p, l)
        if len(x) != 3000 or len(y) != 3000: bad.append(f"walks place {p} ladder {l}: {len(x)}, {len(y)} of 3000"); continue
        for c in ("corner", "goal", "strip"):
            ks = [k for k in x if k[1] == c]
            hx, hy = (sum(d[k][0] and not d[k][1] for k in ks) for d in (x, y))
            tx, ty = (sum(d[k][2] for k in ks) / 20 / len(ks) for d in (x, y))
            print(f"place {p} ladder {l} {c}: at their goal {hx} -> {hy} of {len(ks)}; mean {tx:.2f} -> {ty:.2f} s; over 1 s sooner {sum(y[k][2] < x[k][2] - 20 for k in ks)}, later {sum(y[k][2] > x[k][2] + 20 for k in ks)}")
            if hy < hx: bad.append(f"walks {c} place {p} ladder {l}: {hx} -> {hy} at their goal")
            if ty > tx * 1.02: bad.append(f"walks {c} place {p} ladder {l}: mean {tx:.2f} -> {ty:.2f} s")
print("== meetings, landings, a hundred seeds")
for w in ("meet", "land", "hundred"):
    x, y = text(f"{w}-0.txt"), text(f"{w}-{N}.txt")
    pick = lambda t: [q[:200] for q in t.splitlines() if re.search(r"CLOSE|test result|hundred|panicked", q)]
    strip = lambda t: re.sub(r"finished in .*", "", t)
    print(w, "the same line by line" if strip(x) == strip(y) else "differs", pick(x), "|", pick(y))
    if "test result: ok" in x and "test result: ok" not in y: bad.append(w + " fails, main's does not")
own = text("own.txt"); print("own tests:", re.findall(r"^test .*|test result.*", own, re.M))
if "test result: ok" not in own: bad.append("own tests of walk_host")
got = text("served")
for k, n in (("corner-new", 3), ("deck", 12)):
    ok = len(re.findall(rf"^SERVED {k}-\d+ \S+ ok$", got, re.M)); print(f"served {k}: {ok} of {n}")
    if ok != n: bad.append(f"served {k}: {ok} of {n}")
for k, n in (("side-new", 10), ("side-old", 0)):
    rows = re.findall(rf"^SERVED {k}-\d+ \S+ (\S+)(.*)$", got, re.M); ok = sum(r[0] == "ok" for r in rows)
    print(f"served {k}: {ok} of {len(rows)}", {r[1][:330] for r in rows if r[1].strip()})
    if ok != n or len(rows) != (10 if n else 3): bad.append(f"served {k}: {ok} of {len(rows)}, wanted {n}")
if "test result: ok" not in text("engine.txt"): bad.append("worldd engine::")
print("served corner on main:", re.findall(r"^SERVED corner-main.*", got, re.M))
bays = dict(re.findall(r"^BAY (\S+) (\S+)", got, re.M)); print("the bay:", re.findall(r"^BAY .*", got, re.M))
if bays.get(N) != "ok": bad.append(f"the bay: {bays}")
print("== the other crowd scenes: seed, exit and stuck orders, main | this form")
run = {(m[1], m[2], m[3]): (int(m[4]), int(m[5])) for m in re.finditer(r"^CROWD (\S+) (\S+) (\d+) exit (\d+) stuck (\d+)", got, re.M)}
if len(run) != 18: bad.append(f"other scenes: {len(run)} runs of 18")
for (v, c, q), x in sorted(run.items()):
    if v != "0": continue
    y = run.get((N, c, q)); print(f"{c} {q}: {x} | {y}")
    if y and y[0] and not x[0]: bad.append(f"{c} seed {q}: fails, main's does not")
tot = [sum(x[1] for (v, _, _), x in run.items() if v == w) for w in ("0", N)]
if tot[1] > tot[0]: bad.append(f"other scenes: stuck {tot[0]} -> {tot[1]}")
print("== the narrow passage (indoors-12)")
figs = {"0": {}, N: {}}; stuck = {"0": [], N: []}; what = []
for v in figs:
    for d in sorted(os.listdir("out")):
        m = re.fullmatch(rf"i-{v}-(\d+)", d)
        if not m: continue
        try: sc = json.load(open(f"out/{d}/crowd-gate.json"))["scenes"][0]
        except Exception as e: bad.append(f"passage {d}: {e}"); continue
        what = [(q["bar"], q["what"]) for q in sc["bars"]]
        for r in sc["by_seed"]: figs[v][r["seed"]] = r["figures"]
        stuck[v] += re.findall(r"STUCK seed.*", text(d + ".log"))
for v in figs: print(f"form {v}: {len(figs[v])} seeds, stuck orders {len(stuck[v])}"); [print("   ", q) for q in stuck[v]]
if set(figs["0"]) != set(figs[N]) or len(figs["0"]) != 24: bad.append(f"passage: {len(figs['0'])} and {len(figs[N])} seeds of 24")
if len(stuck[N]) > len(stuck["0"]): bad.append(f"passage: stuck {len(stuck['0'])} -> {len(stuck[N])}")
for i, (bar, w) in enumerate(what):
    cols = [[figs[v][q][i] for q in sorted(figs[v]) if i < len(figs[v][q])] for v in ("0", N)]
    for j in range(max([len(x) for c in cols for x in c] or [0])):
        x, y = ([r[j] for r in c if j < len(r)] for c in cols)
        print(f"bar {bar}.{j}: sum {sum(x):.2f} -> {sum(y):.2f}, most {max(x or [0]):.2f} -> {max(y or [0]):.2f} | {w}")
print("== VERDICT:", "the bar is met" if not bad else f"{len(bad)} missed"); [print("  MISSED", q) for q in bad]
sys.exit(bool(bad))
