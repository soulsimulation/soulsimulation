"""Trial only: one store, three runs of whole programs (this build, the last release, this build), then the time a list takes."""
import json, re, socket, sqlite3, subprocess, sys, time, os, tempfile, random
new, old = sys.argv[1:3]
d = tempfile.mkdtemp(); db = os.path.join(d, 'accounts.sqlite'); key = os.path.join(d, 'key'); open(key, 'w').write('ab' * 32); os.chmod(key, 0o600)
C = 'creator-' + '4d' * 16 + '-1'; S = lambda n: 'soul-%032x-0' % n
class Dir:
    def __init__(s, exe):
        s.p = subprocess.Popen([exe, '--listen', '127.0.0.1:0', '--public-url', 'http://127.0.0.1:1', '--store', db, '--test-sign-in', '--mailbox-key', key], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        while True:
            l = s.p.stdout.readline()
            if not l: raise SystemExit('the directory ended')
            m = re.search(r'listening on (\S+):(\d+)', l)
            if m: s.a = (m[1], int(m[2])); break
        import threading; threading.Thread(target=lambda: [None for _ in s.p.stdout], daemon=True).start()
    def ask(s, who, kind, body):
        b = json.dumps({kind: body}).encode(); c = socket.create_connection(s.a)
        c.sendall(f'POST /v1/mailbox/{kind} HTTP/1.1\r\nhost: x\r\nauthorization: Bearer {"ab"*32}\r\nsouls-soul: {who}\r\nsouls-creator: {C}\r\ncontent-length: {len(b)}\r\n\r\n'.encode() + b)
        o = b''
        while (x := c.recv(1 << 16)): o += x
        return json.loads(o.split(b'\r\n\r\n', 1)[1])['reply']
    def end(s): s.p.terminate(); s.p.wait()
ids = lambda r: [p['id'] for p in r['prayers']]
a = Dir(new)
sent = [a.ask(S(i), 'pray', {'text': f'letter {i}'})['id'] for i in range(5)]
print('aside', a.ask(C, 'answer', {'id': sent[0], 'aside': True})['prayer']['state']); a.ask(C, 'answer', {'id': sent[1], 'text': 'yes'})
r = a.ask(C, 'prayers', {}); assert set(ids(r)) == set(sent[2:]) and r['waiting'] == 3, r; a.end()
b = Dir(old)
r = b.ask(C, 'prayers', {}); print('last release: keys', sorted(r), 'letters', len(r['prayers'])); assert set(ids(r)) == {sent[0], *sent[2:]}, r
r = b.ask(C, 'answer', {'id': sent[2], 'aside': True}); print('last release, put aside:', r['refused']); assert r['refused'] == 'answer.empty'
assert len(b.ask(C, 'prayers', {})['prayers']) == 4, 'nothing changed'
r = b.ask(C, 'prayers', {'after': 'w.0.1.p_1', 'all': True}); assert len(r['prayers']) == 5
sent.append(b.ask(S(9), 'pray', {'text': 'sent to the last release'})['id']); assert b.ask(C, 'answer', {'id': sent[3], 'text': 'yes'})['ok']; b.end()
a = Dir(new)
r = a.ask(C, 'prayers', {'all': True}); st = {p['id']: p['state'] for p in r['prayers']}
assert [st[i] for i in sent] == ['set-aside', 'answered', 'waiting', 'answered', 'waiting', 'waiting'], st; print('switched back and forth: ok'); a.end()
for n in (200, 10_000, 100_000):
    c = sqlite3.connect(db); have = c.execute('select count(*) from prayers_v1').fetchone()[0]; random.seed(n)
    c.executemany('INSERT INTO prayers_v1(id,soul,scope,text,at,answer,answered_at,delivered) VALUES(?,?,?,?,?,?,?,0)', [('p_%012x' % random.getrandbits(48), S(0 if i % 10 else i % 200), '4d' * 16 + ':1', 'x' * 400, 1_700_000_000 + i, 'y' if i % 50 == 0 else None, 1_700_000_000 + i if i % 50 == 0 else None) for i in range(have, n)]); c.commit(); c.close()
    for name, exe in (('new', new), ('last release', old)):
        t = time.time(); x = Dir(exe); start = time.time() - t; T = []
        for _ in range(15): t = time.time(); r = x.ask(C, 'prayers', {}); T.append(time.time() - t)
        print(f'{n} letters, {name}: list {sorted(T)[7]*1000:.1f} ms (worst {max(T)*1000:.1f}), {len(r["prayers"])} rows, start {start:.2f} s'); x.end()
