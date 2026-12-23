# TRIAL, never merged (#9252): each form against main's walk (0): who arrives, who no longer does, and the ticks.
import glob, re, sys, collections
runs = {}
for f in glob.glob(sys.argv[1] + '/w-*.txt'):
    v, s, p = map(int, re.search(r'w-(\d+)-(\d+)-(\d+)', f).groups())
    rows = {}
    for l in open(f):
        if l.startswith('W '):
            _, k, case, n, how, short, ticks, gap, near = l.split()
            rows[case, int(n)] = (how == 'Done', short == 'true', int(ticks), int(gap), int(near))
    runs[v, s, p] = rows
main = {(s, p): r for (v, s, p), r in runs.items() if v == 0}
for p in (0, 1):
    for v in sorted({k[0] for k in runs}):
        tot = collections.defaultdict(lambda: [0] * 6)
        lost, won = [], []
        near = 10**9
        for (s, q), m in sorted(main.items()):
            if q != p: continue
            r = runs.get((v, s, p), {})
            if len(r) != 750: print('INCOMPLETE', v, s, p, len(r))
            for k, x in r.items():
                y = m[k]
                t = tot[k[0]]
                t[0] += 1; t[1] += x[0]; t[2] += x[1]; t[3] += x[2]; t[4] += x[2] != y[2]; t[5] += x[2] > y[2] + 20
                near = min(near, x[4])
                if y[0] and not x[0]: lost.append((s,) + k)
                if x[0] and not y[0]: won.append((s,) + k)
        print(f'place {p} form {v:2}: nearest {near} mm;', '; '.join(f'{c}: {t[1]}/{t[0]} arrive, {t[2]} short, {t[3]} ticks, {t[4]} differ, {t[5]} later by 1 s' for c, t in tot.items()))
        print('   lost', lost, 'won', won)
