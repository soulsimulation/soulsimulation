#!/usr/bin/env python3
"""sampler.py <out folder>: every 20 ms what each world's unit and each deploy hold, by control group and process.
now.json: by process, the most it held; series.jsonl: anonymous memory each 100 ms."""
import glob, json, os, sys, time

out = sys.argv[1]
seen, last_series, last_write = {}, 0.0, 0.0
series = open(os.path.join(out, "series.jsonl"), "a", buffering=1)


def read(path):
    try:
        with open(path) as f:
            return f.read()
    except OSError:
        return ""


def mb(n):
    return round(n / 1048576, 1)


while True:
    t = time.monotonic()
    groups = glob.glob("/sys/fs/cgroup/system.slice/system-worldd.slice/worldd@*.service")
    groups += glob.glob("/sys/fs/cgroup/system.slice/lbdeploy*.scope")
    for g in groups:
        stat = {}
        for line in read(g + "/memory.stat").splitlines():
            k, _, v = line.partition(" ")
            if k in ("anon", "kernel", "shmem", "file"):
                stat[k] = int(v)
        if "anon" not in stat:
            continue
        pids = read(g + "/cgroup.procs").split()
        world = "worldd@" in g
        # a unit's own process is its oldest; a deploy's group is one thing whatever it starts
        key = (min(pids, key=int) if pids else None) if world else os.path.basename(g)
        if key is None:
            continue
        s = seen.setdefault(key, {"group": "world" if world else key, "first": t, "anon": 0, "must": 0, "all": 0, "file": 0, "hwm": 0})
        must = stat["anon"] + stat.get("kernel", 0) + stat.get("shmem", 0)
        now = int(read(g + "/memory.current") or 0)
        if mb(must) > s["must"]:
            s["must"], s["must_at_s"] = mb(must), round(t - s["first"], 1)
        s["anon"] = max(s["anon"], mb(stat["anon"]))
        s["file"] = max(s["file"], mb(stat.get("file", 0)))
        s["all"] = max(s["all"], mb(now))
        s["peak"] = mb(int(read(g + "/memory.peak") or 0))
        s["rest"] = mb(must)
        if world:
            for line in read(f"/proc/{key}/status").splitlines():
                if line.startswith("VmHWM"):
                    s["hwm"] = round(int(line.split()[1]) / 1024, 1)
        for line in read(g + "/memory.events").splitlines():
            k, _, v = line.partition(" ")
            if k in ("max", "oom", "oom_kill"):
                s[k] = int(v)
        if t - last_series >= 0.1:
            series.write(json.dumps([round(t, 2), key, mb(stat["anon"]), mb(must), mb(now)]) + "\n")
    if t - last_series >= 0.1:
        last_series = t
    if t - last_write >= 0.5:
        last_write = t
        with open(os.path.join(out, "now.tmp"), "w") as f:
            json.dump(seen, f)
        os.replace(os.path.join(out, "now.tmp"), os.path.join(out, "now.json"))
    time.sleep(max(0.0, 0.02 - (time.monotonic() - t)))
