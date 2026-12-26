// room.mjs <name>: a world whose program runs under a real memory limit (a cgroup of its own, no swap), Linux with sudo:
// no look with too little left (said once, asked again each minute), one given up midway, one that comes through after
// it without another edit, and one begun with just enough. The kernel must never end the world.
import { join } from 'node:path'; import { readFileSync, readdirSync, writeFileSync, mkdirSync, symlinkSync, chmodSync } from 'node:fs'; import { execFileSync } from 'node:child_process';
import { stopCreators, startWorld, stopWorld, creatorOf, health, short, env, seat, PKG, sleep } from './lib.mjs';
const name = process.argv[2], dir = join(import.meta.dirname, 'w', name), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a);
const MB = 1048576, G = `/sys/fs/cgroup/l18-${process.pid}`, root = (cmd) => execFileSync('sudo', ['sh', '-c', cmd], { encoding: 'utf8' });
const bin = join(dir, 'bin'); mkdirSync(bin, { recursive: true });
for (const f of readdirSync(env.V2_BIN)) if (f !== 'worldd') symlinkSync(join(env.V2_BIN, f), join(bin, f));
writeFileSync(join(bin, 'worldd'), `#!/bin/sh\nsudo sh -c "echo $$ > ${G}/cgroup.procs" || exit 97\nexec ${join(env.V2_BIN, 'worldd')} "$@"\n`); chmodSync(join(bin, 'worldd'), 0o755);
root(`grep -q memory /sys/fs/cgroup/cgroup.subtree_control || echo +memory > /sys/fs/cgroup/cgroup.subtree_control; mkdir ${G}; echo 0 > ${G}/memory.swap.max`);
const num = (f) => Number(readFileSync(join(G, f), 'utf8')), stat = (k) => Number(readFileSync(join(G, 'memory.stat'), 'utf8').match(new RegExp(`^${k} (\\d+)`, 'm'))[1]);
const taken = () => num('memory.current') - stat('active_file') - stat('inactive_file'), left = (mb) => { root(`echo ${Math.round(taken() + mb * MB)} > ${G}/memory.max`); return `left ${mb} MB, limit ${(num('memory.max') / MB).toFixed(0)}`; };
const killed = () => Number(readFileSync(join(G, 'memory.events'), 'utf8').match(/^oom_kill (\d+)/m)[1]);
const pids = () => readFileSync(join(G, 'cgroup.procs'), 'utf8').trim().split('\n').filter(Boolean);
const looking = () => pids().some((p) => { try { return readdirSync(`/proc/${p}/task`).some((t) => { try { return readFileSync(`/proc/${p}/task/${t}/comm`, 'utf8').trim() === 'town-compare'; } catch { return false; } }); } catch { return false; } });
let world, bad = 0; const seats = [], must = (ok, what) => { say(ok ? 'OK  ' : 'BAD ', what); if (!ok) bad = 1; };
const lines = (of) => readFileSync(join(world.dir, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => l.includes(of));
const until = async (f, ms) => { const from = Date.now(); while (!f()) { if (Date.now() - from > ms) return false; await sleep(40); } return true; };
const count = () => health(world).edit_check.compared.count;
try {
  world = await startWorld({ facts: process.env.FACTS, dir, env: { ...env, V2_BIN: bin, WORLDD_TOWN_COMPARE_S: '60' }, readyMs: 900_000 }); say('ready', process.env.FACTS.split('/').pop(), pids().length, 'process in the group');
  if (!pids().length) throw new Error('the world is not in the group');
  const c = await creatorOf(world, join(dir, 'seats')), call = (r) => c.call(r);
  let nodes; for (let k = 0; !nodes; k++) { const file = join(dir, `world${Date.now()}.json`), a = await call({ op: 'export', file }); if (a.ok) nodes = JSON.parse(readFileSync(file, 'utf8')).nodes; else if (a.code !== 'edit.no-copy' || k > 20) throw new Error(short(a, 400)); else await sleep(1500); }
  const ground = Object.entries(nodes.reduce((m, n) => (m[n.parent] = (m[n.parent] ?? 0) + 1, m), {})).sort((a, b) => b[1] - a[1])[0][0];
  const kids = new Set(nodes.map((n) => n.parent)), loose = nodes.filter((n) => n.parent === ground && !kids.has(n.id) && /:(bench|barrel|crate|bollard|planter|boulder|rock|table|street_lamp|dry.bush|desert.tree|yard.heap|old.car|fan.palm|lot.fence)/.test(n.kind));
  const edit = async (k) => { const a = await call({ op: 'edit', ops: [{ op: 'remove', node: loose[Math.floor(k * loose.length)].id }] }); must(a.ok, `an edit is answered ${a.ok ? '' : short(a, 300)}`); };
  say(nodes.length, 'nodes', loose.length, 'loose things; taken', (taken() / MB).toFixed(0), 'MB');
  // Too little to begin: 110 MB left.
  await edit(0.1); await sleep(4000); say(left(110)); let lows = [1e9, 0]; const keep = setInterval(() => { try { const free = (num('memory.max') - taken()) / MB; lows = [Math.min(lows[0], free), Math.max(lows[1], free)]; if (free > 125 || free < 95) left(110); } catch {} }, 1000); const none = count(), said = () => lines('town-not-compared').length;
  must(await until(() => said() === 1, 120_000), 'it is said that no look begins'); say(lines('town-not-compared').at(-1));
  await sleep(150_000); must(said() === 1 && count() === none && !looking(), `after 150 s more: said ${said()} time, looks ${count() - none}; taken ${(taken() / MB).toFixed(0)} MB, left all the while ${lows.map((x) => x.toFixed(0)).join(' to ')} MB`);
  await edit(0.2); clearInterval(keep);
  // Room again, taken away while it looks.
  say(left(1000)); must(await until(looking, 150_000), 'with room again it begins, without being asked'); await sleep(1500); say('looking', looking(), left(60));
  must(await until(() => said() === 2, 60_000), 'the look under way is given up'); say(lines('town-not-compared').at(-1)); await sleep(1500);
  must(!looking() && count() === none, `no look goes on, none counted; taken ${(taken() / MB).toFixed(0)} MB`);
  // Room again: the ground still to be looked at is looked at, with no other edit.
  say(left(1000)); must(await until(() => count() === none + 1, 400_000), 'the next one comes through with no edit between'); say(lines('edit-check.town-').at(-1)); await sleep(15_000);
  // Just enough to begin.
  for (const [k, mb] of [[0.3, 160], [0.4, 200], [0.5, 260]]) {
    await edit(k); await sleep(4000); await sleep(12_000); say(left(mb)); const n = count(), s = said(); let top = 0; const w = setInterval(() => { try { top = Math.max(top, taken()); } catch {} }, 100);
    must(await until(() => count() > n || said() > s, 500_000), 'it ends or is given up'); clearInterval(w); say(lines('edit-check.town-').at(-1), '; most taken meanwhile', (top / MB).toFixed(0), 'of', (num('memory.max') / MB).toFixed(0), 'MB'); await sleep(15_000);
  }
  must(killed() === 0 && pids().length === 1, `the kernel ended ${killed()} processes of the world`); must(lines('town-differs').length === 0 && lines('panicked').length === 0, 'no difference, no panic');
  say('ROOM', bad ? 'BAD' : 'ALL OK');
} catch (e) { say('ENDS', String(e.stack ?? e).slice(0, 1500)); bad = 1; }
finally { for (const s of seats) await s.stop().catch(() => {}); await stopCreators(); if (world) await stopWorld(world).catch(() => {}); say('stopped'); process.exit(bad); }
