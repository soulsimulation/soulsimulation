"""Trial only: of the output $1, each stretch between two marks: how many ticks, their average and their worst, us."""
import re, sys
now, rows, order = None, {}, []
for l in open(sys.argv[1], errors='replace'):
    if 'TRIAL' not in l: continue
    l = l[l.index('TRIAL'):].strip()
    if l.startswith('TRIAL mark'):
        now = l[11:]; order.append(now) if now not in order else None; rows.setdefault(now, [])
    elif l.startswith('TRIAL ticks'):
        m = re.match(r'TRIAL ticks 20 sum (\d+) max (\d+) kept (\d+) us (\d+) phases (.*)', l); rows.setdefault(now, []).append((int(m[1]), int(m[2]), m[5], int(m[3]), int(m[4])))
    elif l.startswith('TRIAL why'):
        whys = globals().setdefault('whys', []); whys.append(l)
    else: print(l[:330])
for k in order:
    v = rows[k][1:] if len(rows[k]) > 5 else rows[k]   # the first may have begun before the mark
    if v:
        w = max(v, key=lambda r: r[1]); over = sum(1 for r in v if r[1] > 50000)
        print(f"SUM {k}: {20 * len(v)} ticks, average {sum(r[0] for r in v) / 20 / len(v):.0f} us, worst {w[1]} us {w[2]}, seconds with one over 50 ms: {over}; loads judged {sum(r[3] for r in v) / len(v):.1f} a second, {sum(r[4] for r in v) / max(1, sum(r[3] for r in v)):.0f} us each, {sum(r[4] for r in v) / 1e4 / len(v):.1f} % of a core")

w = globals().get('whys', [])
print(len(w), 'judgings told')
for l in w[:4] + w[20:22] + w[-2:]: print(l[:1100])
