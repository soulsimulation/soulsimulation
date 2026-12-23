#!/usr/bin/env python3
"""Which allocation sites climb: jemalloc heap dumps over a run, a least-squares line through each site's live bytes.
   sites.py <binary> <dump>... ; the dumps' times are their files' times. addr2line names the frames."""
import json, math, os, re, subprocess, sys
from collections import defaultdict
binary, dumps = sys.argv[1], sorted(sys.argv[2:], key=os.path.getmtime)
t0 = os.path.getmtime(dumps[0]); series = defaultdict(dict); lo = hi = None; off = 0
for d in dumps:
    t = (os.path.getmtime(d) - t0) / 3600; stack = None; period = None
    for l in open(d, errors='replace'):
        if period is None:
            m = re.match(r'heap_v2/(\d+)', l)
            if m: period = int(m[1]); continue
        if l.startswith('@'): stack = tuple(int(a, 16) for a in l.split()[1:]); continue
        m = re.match(r'\s+t\*: (\d+): (\d+) ', l)
        if m and stack:
            n, b = int(m[1]), int(m[2])
            if n: series[stack][t] = series[stack].get(t, 0) + b / (1 - math.exp(-(b / n) / period))
            stack = None; continue
        if os.path.basename(binary) in l and lo is None:
            m = re.match(r'([0-9a-f]+)-([0-9a-f]+) \S+ ([0-9a-f]+) ', l)
            if m: lo, off = int(m[1], 16), int(m[3], 16)
        elif os.path.basename(binary) in l:
            m = re.match(r'([0-9a-f]+)-([0-9a-f]+)', l)
            if m: hi = int(m[2], 16)
ts = sorted((os.path.getmtime(d) - t0) / 3600 for d in dumps); mt = sum(ts) / len(ts); sxx = sum((t - mt) ** 2 for t in ts)
def line(s):
    ys = [s.get(t, 0) for t in ts]; my = sum(ys) / len(ys); k = sum((t - mt) * (y - my) for t, y in zip(ts, ys)) / sxx
    return k, math.sqrt(sum((y - my - k * (t - mt)) ** 2 for t, y in zip(ts, ys)) / max(1, len(ys) - 2) / sxx), ys
base = lo - off if lo else 0
addrs = sorted({a for s in series for a in s if lo and lo <= a <= (hi or lo)}); names = {}
KEPT = os.environ.get('SITES_NAMES')  # the frames' names, kept so a run's dumps can be read again without its binary
if KEPT and os.path.exists(KEPT): names = {int(a): [tuple(x) for x in v] for a, v in json.load(open(KEPT)).items()}
elif addrs:
    out = subprocess.run(['addr2line', '-e', binary, '-f', '-C', '-i', '-a'], input='\n'.join(hex(a - base - 1) for a in addrs), text=True, capture_output=True).stdout.splitlines()
    cur, i = None, 0
    while i < len(out):
        if out[i].startswith('0x'): cur = int(out[i], 16) + base + 1; names[cur] = []; i += 1; continue
        names[cur].append((out[i], out[i + 1].split(' ')[0].split('/crates/')[-1])); i += 2
if KEPT and not os.path.exists(KEPT): json.dump(names, open(KEPT, 'w'))
SKIP = re.compile(r'^(prof_|je_|malloc|calloc|realloc|operator new|do_rallocx|imalloc|ialloc|_?rjem|__libc|_start|\?\?|std::|void\* |posix_memalign|aligned_alloc|uv__malloc|uv_malloc|node::(Malloc|Realloc|Calloc|Unchecked))')
def frames(s): return [n[:110] for a in s for n, w in names.get(a, []) if not SKIP.match(n)]
def show(title, by, top=30):
    rows = sorted(((*line(s), k) for k, s in by.items()), key=lambda r: -r[0])
    print(f'== {title}'); print('MB/hour  +-   MB first..last eighth  site')
    for k, e, ys, name in rows[:top]:
        q = max(1, len(ys) // 8); print(f'{k/1e6:7.2f} {e/1e6:5.2f} {sum(ys[:q])/q/1e6:8.2f} {sum(ys[-q:])/q/1e6:8.2f}  {name}')
def group(key):
    by = defaultdict(lambda: defaultdict(float))
    for s, v in series.items():
        for k in key(frames(s)):
            for t, b in v.items(): by[k][t] += b
    return by
print(f'{len(dumps)} dumps over {ts[-1]*60:.0f} minutes, {len(series)} stacks')
show('all', group(lambda f: ['all']))
show('by the nearest frame of ours', group(lambda f: [f[0] if f else '(none of ours)']), 40)
show('by the nearest eight frames of ours', group(lambda f: [' < '.join(f[:8]) or '(none of ours)']), 25)
