import re, sys
plans = []; orders = []; chose = []; waits = 0
for l in open(sys.argv[1], errors='replace'):
    if m := re.search(r'RD PLAN (\d+) us slot (\d+) alone (\w+) (\w+) (.*)', l): plans.append((int(m[1]), m[4], m[5], m[2], m[3]))
    elif m := re.search(r'RD ORDERS (\d+) us, the first (\d+) us, (\d+) asked, waits (\w+)', l): orders.append((int(m[1]), int(m[2]), int(m[3]), m[4]))
    elif 'RD CHOSE' in l: chose.append(l.strip()[:330])
if plans:
    t = sorted(p[0] for p in plans)
    print(f"PLANS {len(plans)}, found {sum(p[1]=='found' for p in plans)}, different crews {len(set(p[2] for p in plans))}, together {sum(t)/1000:.0f} ms, half under {t[len(t)//2]/1000:.1f} ms, longest {t[-1]/1000:.1f} ms")
if orders:
    print(f"ORDERS asked in {len(orders)} passes, {sum(o[3]=='true' for o in orders)} put off, most orders in one {max(o[2] for o in orders)}, longest pass {max(o[0] for o in orders)/1000:.1f} ms, together {sum(o[0] for o in orders)/1000:.0f} ms")
last = None
for c in chose:
    k = re.sub(r'at \d+ ', '', c)
    if k != last: print(c)
    last = k
print('chosen', len(chose), 'times')
