"""#8398: slices of `edit_served` run at once on a disk made slow at each start, for one built `worldd`.
   python3 -I suites.py <test binary> <crate folder> <slowdisk.so> <scratch> <arm> <repeat> [copies] [every]"""
import collections, os, re, shutil, statistics, subprocess, sys, time
BIN, CRATE, SO, SCRATCH, ARM, REP = sys.argv[1:7]
COPIES, EVERY = int(sys.argv[7]) if len(sys.argv) > 7 else 5, int(sys.argv[8]) if len(sys.argv) > 8 else 25
names = [l[:-6] for l in subprocess.run([BIN, "--list", "--format", "terse"], cwd=CRATE, capture_output=True, text=True).stdout.splitlines() if l.endswith(": test")]
ignored = {l[:-6] for l in subprocess.run([BIN, "--list", "--ignored", "--format", "terse"], cwd=CRATE, capture_output=True, text=True).stdout.splitlines() if l.endswith(": test")}
names = [n for n in names if n not in ignored]
runs, t0 = [], time.time()
for i in range(COPIES):
    mine = names[i * EVERY // COPIES::EVERY]
    tmp = f"/tmp/s8-{REP}-{i}"  # the same in both arms, so their stalls are too
    os.mkdir(tmp)
    log, calls = f"{SCRATCH}/{ARM}-{REP}-{i}.txt", f"{SCRATCH}/{ARM}-{REP}-{i}.calls"
    env = dict(os.environ, LD_PRELOAD=SO, SD_SYNC_MS="1400", SD_RENAME_MS="700", SD_TAIL=f"{REP}-{i}", SD_START_UNTIL="1", SD_LOG=calls, TMPDIR=tmp)
    runs.append((mine, tmp, log, calls, subprocess.Popen([BIN, "--exact", *mine], cwd=CRATE, env=env, stdout=open(log, "w"), stderr=subprocess.STDOUT)))
loads = []
while any(r[4].poll() is None for r in runs):
    loads.append(os.getloadavg()[0]); time.sleep(5)
ran = failed = unlistened = 0
starts, never = [], 0
why = collections.Counter()
for mine, tmp, log, calls, p in runs:
    text = open(log, errors="replace").read()
    ran += len(mine); failed += len(re.findall(r"\.\.\. FAILED$", text, re.M)); unlistened += len(re.findall(r'no line "listening', text))
    if not re.search(r"^test result", text, re.M): print("a copy gave no result line, exit", p.returncode)
    for m in re.finditer(r"panicked at .*\n(.*)", text): why[m.group(1)[:140]] += 1
    began = {}
    for l in open(calls) if os.path.exists(calls) else []:
        pid, _, a, _, op, path = l.rstrip("\n").split(" ", 5)
        if op == "launch": began[pid] = int(a)
        elif op == "bind" and not path.endswith((".views", ".clock")) and pid in began: starts.append((int(a) - began.pop(pid)) / 1e6)
    never += len(began)
    shutil.rmtree(tmp, ignore_errors=True)
starts.sort()
q = lambda f: starts[min(len(starts) - 1, int(f * len(starts)))]
print(f"{ARM} repeat {REP}: {COPIES} at once, {ran} tests, {failed} failed, {unlistened} for want of listening; load mean {statistics.mean(loads):.0f}, most {max(loads):.0f}; {time.time() - t0:.0f} s")
print(f"   {len(starts)} starts listened, {never} ended first; launch to listening s: median {q(.5):.1f}, 9 in 10 {q(.9):.1f}, 99 in 100 {q(.99):.1f}, most {starts[-1]:.1f}; over 5 s {sum(s > 5 for s in starts)}, over 60 s {sum(s > 60 for s in starts)}")
for w, n in why.most_common(8): print("  ", n, w)
