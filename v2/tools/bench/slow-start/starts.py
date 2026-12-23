"""#8398: starts of one built `worldd` on a disk made slow, and starts killed at each write.
   python3 -I starts.py <worldd> <templates> <slowdisk.so> <checkout> <scratch> table|kill <name>"""
import collections, hashlib, json, os, shutil, signal, statistics, subprocess, sys, threading, time
WORLDD, TEMPLATES, SO, REPO, SCRATCH, WHAT, NAME = sys.argv[1:8]
S = os.path.join(SCRATCH, NAME)
shutil.rmtree(S, ignore_errors=True)
os.makedirs(S)
FILES = ["kind-bindings.json", "world.kinds", "activities.json", "no-reach.json", "slides.json", "place-classes.json", "history/live"]

def run(*a):
    r = subprocess.run(a, capture_output=True, text=True)
    if r.returncode: raise SystemExit(f"{a[:2]}: {r.returncode}\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
    return r.stdout

def seed(to, facts):
    run(WORLDD, "seed", "--facts", facts, "--dir", to, "--entries", f"{REPO}/content/kinds", "--souls", "0", "--at", "0,0")

def fork(to, facts):
    sup, out = f"{S}/support", f"{S}/out"
    seed(sup, facts)
    run(TEMPLATES, facts, out, "--name", "yard", "--support", sup)
    t = f"{out}/yard"
    run(WORLDD, "fork", "--from", f"{t}/ckpt", "--template", t, "--to", to, "--through", "ab" * 16 + ":1", "--scope", "cd" * 16)

def start(d, env=None, log=None, wait=300):
    """One start: ms from launch to `listening`, its stamps, its exit code when it ended first, what it said."""
    e = dict(os.environ, **(env or {}))
    if env is not None: e["LD_PRELOAD"] = SO
    if log: e["SD_LOG"] = log
    for k in ("SOULS_BACKUP_URL", "SOULS_BACKUP_KEY_FILE"): e.pop(k, None)
    t0 = time.monotonic()
    p = subprocess.Popen([WORLDD, "serve", "--dir", d, "--socket", f"{S}/s"], env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    said, listened = [], None
    timer = threading.Timer(wait, p.kill)
    timer.start()
    for l in p.stdout:
        said.append(l.rstrip())
        if l.startswith("listening "):
            listened = (time.monotonic() - t0) * 1000
            break
    timer.cancel()
    if listened is not None and p.poll() is None:
        time.sleep(0.2)
    p.kill()
    code = p.wait()
    return listened, t0 * 1e6, said, code

def calls(log):
    out = []
    for l in open(log):
        pid, tid, a, b, op, path = l.rstrip("\n").split(" ", 5)
        out.append((int(pid), int(tid), int(a), int(b), op, path))
    return out

def load(): return "%.0f %.0f" % os.getloadavg()[:2]

def digest(d):
    out = {}
    for f in FILES:
        try: out[f] = hashlib.sha256(open(f"{d}/{f}", "rb").read()).hexdigest()[:12]
        except FileNotFoundError: out[f] = "none"
    return out

FACTS = f"{REPO}/worlds/templates/pond-village/facts.json"

def table():
    arms = [("no delay", {}),
            ("slow", dict(SD_SYNC_MS="1400", SD_RENAME_MS="700")),
            ("slow, one at a time", dict(SD_SYNC_MS="1400", SD_RENAME_MS="700", SD_ONE=f"{S}/one"))]
    seed(f"{S}/seeded", FACTS)
    fork(f"{S}/forked", FACTS)
    totals = []
    for world in ("seeded", "forked"):
        for arm, env in arms:
            for rep in (1, 2):
                d = f"{S}/w"
                shutil.rmtree(d, ignore_errors=True)
                shutil.copytree(f"{S}/{world}", d)
                for which in ("first start", "restart"):
                    log = f"{S}/log"
                    if os.path.exists(log): os.remove(log)
                    was = load()
                    ms, t0, said, code = start(d, env, log)
                    print(f"\n== {world}, {which}, {arm}, repeat {rep}: listening {ms and round(ms)} ms; load {was}")
                    if ms is None:
                        print(code, "\n".join(said[-5:])); continue
                    cs = calls(log)
                    main = cs[0][0] if cs else 0
                    end = next((c[2] for c in cs if c[4] == "bind" and not c[5].endswith((".views", ".clock"))), None)
                    waited = 0
                    for pid, tid, a, b, op, path in cs:
                        if a > end or op == "bind": continue
                        who = "main" if tid == pid else "beside"
                        if tid == pid: waited += b - a
                        print(f"   {(a - t0) / 1000:8.0f} ms  {(b - a) / 1000:7.1f} ms  {who:6} {op:9} {path.replace(d, '<world>')}")
                    span = [c for c in cs if any(c[5].rstrip().endswith(x) or c[5].endswith(x + '.tmp') for x in FILES) and c[2] <= end]
                    six = (max(c[3] for c in span) - min(c[2] for c in span)) / 1000 if span else 0
                    totals.append((world, which, arm, rep, round(ms), round(waited / 1000), round(six)))
                    for l in said:
                        if l.startswith("start-up:") and any(k in l for k in ("placed", "listening", "launch")): print("   ", l)
    print("\nworld | start | disk | repeat | listening ms | main thread in its own writes ms | the seven files, first call to last ms")
    for t in totals: print(" | ".join(map(str, t)))

def kill():
    """Killed at each write, as a power cut leaves the disk, then started again: does it start, with the same files?"""
    seed(f"{S}/seeded", FACTS)
    fork(f"{S}/forked", FACTS)
    # A fork whose pinned revision only its own `world.kinds` still holds: one of its entries read otherwise since.
    shutil.copytree(f"{S}/forked", f"{S}/kept")
    ms, _, said, _ = start(f"{S}/kept", {})
    assert ms, said[-5:]
    kept = open(f"{S}/kept/world.kinds").read()
    changed, tried = None, 0
    for root, _, fs in os.walk(f"{S}/kept/entries"):
        for f in sorted(fs):
            t = json.load(open(f"{root}/{f}"))
            if changed is None and t.get("format") == "souls-entry/1" and t.get("slots") and t.get("kind", "").split(":")[-1] in kept:
                try_dir = f"{S}/try"
                shutil.rmtree(try_dir, ignore_errors=True); shutil.copytree(f"{S}/kept", try_dir)
                p = os.path.join(root.replace(f"{S}/kept", try_dir), f)
                s = t["slots"]
                at = next((x["at_mm"] for x in (s if isinstance(s, list) else s.values()) if isinstance(x, dict) and "at_mm" in x), None)
                if at is None or tried > 15: continue
                tried += 1
                at[0] += 5
                json.dump(t, open(p, "w"))
                ms, _, said, _ = start(try_dir, {})
                pins = [l for l in said if "pinned revisions the fork keeps" in l]
                if not ms: print("  ", t["kind"], "changed: refused:", said[-1][:200])
                if ms and pins:
                    changed = f
                    print("the fork that keeps a pin:", t["kind"], pins[0])
    worlds = ["seeded", "forked"]
    if changed:
        shutil.rmtree(f"{S}/kept"); shutil.move(f"{S}/try", f"{S}/kept"); worlds.append("kept")
    else: print("no entry change left a kept pin; the kept arm is not run")
    points = [f"{w}:rename:/{f}" for f in FILES for w in ("before", "after")] + ["after:bind:listening"]
    for world in worlds:
        for cut in (False, True):
            for point in points:
                d = f"{S}/w"
                shutil.rmtree(d, ignore_errors=True); shutil.copytree(f"{S}/{world}", d)
                ms, _, said, _ = start(d, {})
                if not ms: print(world, "does not start", said[-3:]); break
                clean = digest(d)
                env = dict(SD_KILL=point, SD_SYNC_MS="40", SD_RENAME_MS="20")
                if cut: env["SD_CUT"] = "1"
                ms1, _, said1, code = start(d, env)
                left = digest(d)
                torn = [f for f in FILES if left[f] != clean[f]]
                ms2, _, said2, _ = start(d, {})
                now = digest(d)
                ok = ms2 is not None and now == clean
                why = "" if ms2 else " | " + (said2[-1] if said2 else "")
                print(f"{world:7} {'power cut' if cut else 'killed   '} {point:38} ended {code} listened {'yes' if ms1 else 'no '}; left wrong: {','.join(torn) or 'none'}; started again: {'yes, same files' if ok else 'NO' if ms2 is None else 'yes, files differ'}{why}", flush=True)
    # The control: what each file emptied (a power cut with no sync before its rename) does to the next start.
    for world in worlds:
        for f in FILES:
            d = f"{S}/w"
            shutil.rmtree(d, ignore_errors=True); shutil.copytree(f"{S}/{world}", d)
            start(d, {})
            clean = digest(d)
            open(f"{d}/{f}", "w").close()
            ms, _, said, _ = start(d, {})
            print(f"{world:7} emptied {f:20} started again: {'yes' if ms else 'NO'}{', same files' if digest(d) == clean else ', FILES DIFFER'}{'' if ms else ' | ' + said[-1]}", flush=True)

def pointer():
    """When a page's first file, `views/world.json`, is there, beside when the world listens; from launch, ms."""
    seed(f"{S}/seeded", FACTS)
    print("start | disk | repeat | listening | views/world.json there | after listening | load")
    for arm, env in (("no delay", {}), ("slow", dict(SD_SYNC_MS="1400", SD_RENAME_MS="700"))):
        for rep in (1, 2, 3):
            d = f"{S}/w"
            shutil.rmtree(d, ignore_errors=True)
            shutil.copytree(f"{S}/seeded", d)
            for which in ("first start", "start with its views lost"):
                shutil.rmtree(f"{d}/views", ignore_errors=True)
                p = subprocess.Popen([WORLDD, "serve", "--dir", d, "--socket", f"{S}/s"], env=dict(os.environ, LD_PRELOAD=SO, **env), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
                t0, at = time.monotonic(), {}
                def read():
                    for l in p.stdout:
                        if l.startswith("listening "): at.setdefault("l", (time.monotonic() - t0) * 1000)
                threading.Thread(target=read, daemon=True).start()
                while time.monotonic() - t0 < 180 and len(at) < 2 and p.poll() is None:
                    if "p" not in at and os.path.exists(f"{d}/views/world.json"): at["p"] = (time.monotonic() - t0) * 1000
                    time.sleep(0.002)
                time.sleep(1); p.kill(); p.wait()
                l, v = at.get("l"), at.get("p")
                print(f"{which} | {arm} | {rep} | {l and round(l)} | {v and round(v)} | {l and v and round(v - l)} | {load()}", flush=True)

{"table": table, "kill": kill, "pointer": pointer}[WHAT]()
