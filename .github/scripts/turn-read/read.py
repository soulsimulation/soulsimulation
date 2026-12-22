"""Keep only bounded numeric observations. No world, input or raw log leaves the job."""
import json
import math
import re
from pathlib import Path

tags = dict(setup=10, pose=12, foot=15, solidcount=1, solid=7, reply=2, sent=1,
            grant=13, active=7, basis=8, steer=8, path=15, accepted=6, detached=1, end=2)
rows = {tag: [] for tag in tags}
for line in Path('.local/t/test').read_text(errors='replace').splitlines():
    m = re.search(r'PROOF ([a-z]+) (\[[0-9, -]{1,550}\])$', line)
    if not m or m[1] not in tags:
        continue
    tag = m[1]
    row = json.loads(m[2])
    assert len(row) == tags[tag] and all(type(n) is int for n in row)
    assert len(rows[tag]) < 1000
    rows[tag].append(row)

print('Observed', {k: len(v) for k, v in rows.items()}, flush=True)
for tag in ('setup','solidcount','solid','sent','grant','reply','detached','end'):
    print(tag, rows[tag][:6])
sent = rows['sent'][0][0]
poses = {p[0]:p for p in rows['pose']}
feet = {(p[0],p[1]):p for p in rows['foot']}
ids = rows['setup'][0][4:6]
turned = next((t for t in sorted(poses) if t > sent and poses[t][4:7] != poses[sent][4:7]), None)
print('First changed axis', turned)
for tag in ('active','basis','steer'):
    for row in rows[tag][:7]:
        print(tag, row)
if rows['grant']:
    start = rows['grant'][0][0]
    for tag in ('path','accepted'):
        for row in rows[tag]:
            if start-100000 <= row[0] <= start+350000:
                print(tag,row)
for t in sorted(poses):
    p = poses[t]
    x,y,z,u,v,w = p[1:7]
    assert abs(v) <= 2 and max(abs(p[7]), abs(p[8]-44500), abs(p[9])) <= 2
    length = math.hypot(u,w)
    assert 914490 <= length <= 914510
    pair = [feet[t,i] for i in ids]
    span = math.hypot(pair[0][3]-pair[1][3],pair[0][5]-pair[1][5])
    if t <= (turned or sent)+4 or t == max(poses):
        print('pose', p)
        for f in pair:
            print('foot', f)
    for f in pair:
        dx,dz = f[3]-x,f[5]-z
        a,b = abs(dx*u+dz*w)/length,abs(dx*w-dz*u)/length
        def depth(half):
            if y-44500 >= f[4]+1750000 or y+44500 <= f[4]:
                return 0
            l,s = a-half,b-19000
            dist = math.hypot(max(0,l),max(0,s)) + min(0,max(l,s))
            return round(max(0,280000-dist))
        reach = [round(math.hypot(f[i]-f[3],f[i+2]-f[5])) for i in (6,9,12)]
        print('project', [t,f[1],round(span),round(a),round(b),depth(914500),depth(914000),*reach])
assert rows['end'] and rows['grant'] and rows['accepted'] and turned is not None
