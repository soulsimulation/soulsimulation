# Trial only: Eden's facts with three copies of every childless solid thing on its open ground, each set 1.3 m further.
import json
at = '.local/import-eden/eden-2026.facts.json'
d = json.load(open(at))
things = d['things']
kids = {t.get('parent') for t in things}
ground = [t for t in things if t.get('parent') is None and t.get('solids') and t['id'] not in kids and 'course' not in t]
print('on the open ground', sum(1 for t in things if t.get('parent') is None), 'in all', len(things), 'copied', len(ground))
more = []
for k in (1, 2, 3):
    for t in ground:
        c = json.loads(json.dumps(t))
        c['id'] = f"{t['id']}-c{k}"
        c['name'] = f"{t.get('name', t['id'])}-c{k}"
        for key in ('pose', 'world'):
            c[key][0] += 1300 * k
            c[key][2] += 900 * k
        more.append(c)
things.extend(more)
json.dump(d, open('.local/import-eden/eden-plus.facts.json', 'w'))
