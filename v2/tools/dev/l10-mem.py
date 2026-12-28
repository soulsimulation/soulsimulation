# Makes from try.world.test.mjs one test in a made-up world of L10_THINGS things: `god try` on a gate, while /proc is asked for the child's highest memory.
s=open('src/creator/try.world.test.mjs').read()
def sub(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
sub("'--things', '0'","'--things', process.env.L10_THINGS")
sub("testworld-s1-t0.facts.json","testworld-s1-t${process.env.L10_THINGS}.facts.json"); s=s.replace("'testworld-s1-t${process.env.L10_THINGS}.facts.json'","`testworld-s1-t${process.env.L10_THINGS}.facts.json`")
sub("  mkdirSync(entries);\n","  mkdirSync(entries); cpSync(resolve(v2, 'kit/share/content/kinds'), entries, { recursive: true });\n")
s=s.replace("  for (const [to, from] of ENTRIES) writeFileSync(join(entries, to), readFileSync(resolve(v2, 'kit/share/content/kinds', from)));\n  const seeded","  const seeded",1)
sub("existsSync, mkdirSync","cpSync, existsSync, readdirSync, mkdirSync")
i=s.index("test('acts are tried without a Soul")
s=s[:i]+r"""
import { spawn as go } from 'node:child_process';
const most = new Map(); let polls = 0, seen = 0;
const poll = () => { polls++; for (const p of readdirSync('/proc')) { if (!/^\d+$/.test(p)) continue; try {
  const c = readFileSync(`/proc/${p}/cmdline`, 'utf8').split('\0'); if (!(/worldd$/.test(c[0]) && c[1] === 'serve') && !(c[1] === 'try' && /^\d+$/.test(c[2] ?? ''))) continue;
  const st = readFileSync(`/proc/${p}/status`, 'utf8'), n = (k) => Number(new RegExp(`${k}:\\s+(\\d+)`).exec(st)?.[1] ?? 0); const was = most.get(p) ?? { what: c.slice(1, 3).join(' '), hwm: 0, data: 0 };
  if (c[1] === 'try') seen++; most.set(p, { what: c[1] === 'try' ? c.slice(1, 3).join(' ') : 'serve', hwm: Math.max(was.hwm, n('VmHWM')), data: Math.max(was.data, n('VmData')) });
} catch { /* it ended */ } } };
const later = (path, home, args) => new Promise((ok) => { const p = go(process.execPath, [path, ...args], { env: { PATH: process.env.PATH, HOME: TEST_HOME, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG } }); let o = ''; p.stdout.on('data', (d) => { o += d; }); p.on('exit', () => ok(JSON.parse(o.trim().split('\n').at(-1)))); });
test('memory of a try', async () => {
  const all = cli(GOD, godHome, ['describe']).nodes, ground = all.find((n) => /:ground$/.test(n.kind));
  const defined = cli(GOD, godHome, ['define', file('gate.json', GATE)]); assert.equal(defined.ok, true, JSON.stringify(defined));
  const at = all.filter((n) => n.at && n.parent === ground.id).map((n) => n.at), near = (p) => at.filter((q) => Math.hypot(q[0] - p[0], q[2] - p[2]) < 15).length;
  const thick = at.map((p) => [near(p), p]).sort((a, b) => b[0] - a[0])[0]; console.log(`MEM nodes ${all.length}, most within 15 m of one: ${JSON.stringify(thick)}`);
  let id; for (const [dx, dz] of [[1, 1], [2, 0], [0, 3], [-2, 2], [3, 3], [4, -4], [-5, 5]]) { const a = cli(GOD, godHome, ['place', 'yard:gate', '--in', ground.id, '--at', `${(thick?.[1][0] ?? 9) + dx},0,${(thick?.[1][2] ?? 7) + dz}`]); if (a.ok) { id = Object.values(a.names)[0]; break; } }
  assert.ok(id, 'a gate'); poll(); console.log(`MEM before: ${JSON.stringify([...most.values()])}`);
  const t = setInterval(poll, 20), acts = ['try', `ring_low:${id}`, '--then', `ring_high:${id}`, '--then', `open:${id}`];
  for (let k = 0; k < 3; k++) { const b = Date.now(), a = await later(GOD, godHome, acts); console.log(`MEM try ${k}: ${Date.now() - b} ms, ok ${a.ok} ${JSON.stringify(a.tried?.map((r) => r.done))} ${a.code ?? ''} ${(a.detail ?? '').slice(0, 300)}`); assert.equal(a.ok, true); }
  clearInterval(t); console.log(`MEM polls ${polls}, a child seen ${seen} times`); for (const m of most.values()) console.log(`MEM ${m.what}: highest resident ${Math.round(m.hwm / 1024)} MB, data ${Math.round(m.data / 1024)} MB`);
  assert.ok(seen > 0, 'a child was measured');
});
"""
open('src/creator/l10mem.world.test.mjs','w').write(s)
