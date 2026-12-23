# main's facts with the bank between the restaurant and the station taken back, and nothing else (heights alone).
import json, base64, struct, sys
src, out, rows = sys.argv[1], sys.argv[2], [int(z) for z in sys.argv[3].split(',')]
f = json.load(open(src)); T = {(t['tx'], t['tz']): t for t in f['ground']['tiles']}
for t in T.values(): t['_h'] = list(struct.unpack('<4225i', base64.b64decode(t['heights'])))
n = 0
for z in rows:
    for x in range(-1, 14):
        for (tx, tz), t in T.items():
            i, j = x - tx * 64, z - tz * 64
            if 0 <= i <= 64 and 0 <= j <= 64 and t['_h'][j * 65 + i] > 34650: t['_h'][j * 65 + i] = 34650; n += 1
for t in T.values(): t['heights'] = base64.b64encode(struct.pack('<4225i', *t.pop('_h'))).decode()
json.dump(f, open(out, 'w'), separators=(',', ':')); print(out, n, 'heights lowered')
