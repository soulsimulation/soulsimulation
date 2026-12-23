"""Cores each thread used, by ten-minute span."""
import json, sys
for f in sys.argv[1:]:
    rows = [json.loads(l) for l in open(f)]; print('==', f, len(rows), 'readings to minute', rows[-1]['min'])
    for prog in sorted({k for r in rows for k in r if k != 'min'}):
        rs = [r for r in rows if prog in r]
        for a, b in ((5, 15), (15, 25), (25, 35), (35, 45)):
            s = [r for r in rs if a <= r['min'] <= b]
            if len(s) < 5: continue
            dt = (s[-1]['min'] - s[0]['min']) * 60
            c = {t: (s[-1][prog]['threads'][t] - s[0][prog]['threads'].get(t, 0)) / dt for t in s[-1][prog]['threads']}
            top = sorted(c.items(), key=lambda x: -x[1])[:7]
            print(f"{prog} minutes {a}-{b}: {(s[-1][prog]['total'] - s[0][prog]['total']) / dt:.4f} cores; " + ', '.join(f'{t} {v:.4f}' for t, v in top))
