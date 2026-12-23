"""Processor time of each named program under a run, by thread, every 60 s, until the run ends. cpu.py <run's pid> <out>"""
import json, os, sys, time
root, out = int(sys.argv[1]), sys.argv[2]; HZ = os.sysconf('SC_CLK_TCK'); t0 = time.time()
def stat(p):
    s = open(p).read(); a, b = s.index('('), s.rindex(')'); f = s[b + 2:].split(); return s[a + 1:b], (int(f[11]) + int(f[12])) / HZ
while os.path.exists(f'/proc/{root}'):
    row = {'min': round((time.time() - t0) / 60, 2)}
    for pid in filter(str.isdigit, os.listdir('/proc')):
        try:
            name, total = stat(f'/proc/{pid}/stat')
            if name not in ('worldd', 'gatewayd'): continue
            th = {}
            for t in os.listdir(f'/proc/{pid}/task'):
                n, c = stat(f'/proc/{pid}/task/{t}/stat'); th[n] = round(th.get(n, 0) + c, 2)
            row[f'{name}.{pid}'] = {'total': total, 'threads': th}
        except (OSError, ValueError): pass
    open(out, 'a').write(json.dumps(row) + '\n'); time.sleep(60)
