"""Trial only: writes to $2 where N pairs with a load can stand on the open level ground of the facts $1: [x, z] of the middle of the
place with no room, m, the nearest to the middle of the built place first. About each 5.5 m to the west, 3 m to the east and 2.6 m
to each side are level at height 0 with nothing standing there or within 2 m of it, and no two share ground."""
import base64, json, math, struct, sys
d = json.load(open(sys.argv[1]))
tiles = d['ground']['tiles']
tiles = json.loads(tiles) if isinstance(tiles, str) else tiles
size = int(d['ground']['tileM'])
heights = {}
for t in tiles:
    b = base64.b64decode(t['heights'])
    n = int(round(math.sqrt(len(b) / 2)))
    if n * n * 2 == len(b):
        v = struct.unpack(f'<{n * n}h', b)
    else:
        n = int(round(math.sqrt(len(b) / 4))); assert n * n * 4 == len(b), len(b)
        v = struct.unpack(f'<{n * n}i', b)
    heights[(t['tx'], t['tz'])] = (n, v)
print('tiles', len(heights), 'side', {n for n, _ in heights.values()})
taken = set()
def disk(x, z, r):
    k = math.ceil(r) + 1
    for i in range(-k, k + 1):
        for j in range(-k, k + 1):
            if math.hypot(i, j) <= r + 1: taken.add((math.floor(x) + i, math.floor(z) + j))
for t in d['things']:
    if t.get('entry') in ('eden:hill', 'eden:mountain'): continue
    x, _, z, yaw = (v / 1000 for v in t['world'])
    disk(x, z, 2)
    for s in t.get('solids', []):
        # Either way round, so that no rule of which way a turn goes is needed here.
        for turn in (yaw, -yaw):
            c, n = math.cos(math.radians(turn)), math.sin(math.radians(turn))
            disk(x + (s[0] * c - s[1] * n) / 1000, z + (s[0] * n + s[1] * c) / 1000, 2 + min(math.hypot(s[2], s[3]) / 1000, 40))
def flat(x, z):
    tx, tz = x // size, z // size
    if (tx, tz) not in heights: return False
    n, v = heights[(tx, tz)]
    s = (n - 1) / size
    i, j = int((x - tx * size) * s), int((z - tz * size) * s)
    return v[j * n + i] == 0 and v[i * n + j] == 0
out = []
for x, z in sorted(((x, z) for x in range(-250, 251) for z in range(-250, 251)), key=lambda p: math.hypot(*p)):
    cells = [(x + i, z + j) for i in range(-7, 5) for j in range(-4, 5)]
    if any(c in taken for c in cells) or not all(flat(*c) for c in cells): continue
    out.append([x, z]); taken.update(cells)
    if len(out) == int(sys.argv[3]): break
print(len(out), 'spots', out)
assert len(out) == int(sys.argv[3])
json.dump(out, open(sys.argv[2], 'w'))
