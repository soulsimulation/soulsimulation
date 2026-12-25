// older.mjs <dir>: a Soul on an older released client, in a world that grows meanwhile: is each command answered, does its client run on?
import { join } from 'node:path'; import { existsSync, readFileSync, writeFileSync } from 'node:fs'; import { execFileSync } from 'node:child_process';
import { seat, PKG, sleep, short } from './lib.mjs';
const dir = process.argv[2], world = JSON.parse(readFileSync(join(dir, 'world.at.json'), 'utf8')), t0 = Date.now(), log = (...a) => console.log('older', ((Date.now() - t0) / 1000).toFixed(0), ...a);
const s = await seat.pairSeat({ world, dir: join(dir, 'older'), label: 'robin', name: 'Robin', pkg: PKG }), pid = () => { try { return execFileSync('bash', ['-c', `ps -eo pid,args | grep "daemon" | grep "${join(dir, 'older')}" | grep -v grep | awk '{print $1}' | paste -sd,`], { encoding: 'utf8' }).trim(); } catch { return '?'; } };
const j = await s.join(); log('joined', short(j, 300)); const first = await s.cli('status'); writeFileSync(join(dir, 'older.up'), short({ body: j.body, version: first.version ?? first.client, ok: first.ok, daemons: pid() }, 300));
let n = 0, okd = 0, lastOk = Date.now(), gap = 0, west = false, end = null; const codes = {}, was = pid();
while (!existsSync(join(dir, 'older.stop'))) {
  if (!west && existsSync(join(dir, 'older.west'))) { west = true; await sleep(5000); const a = await s.cli('act', 'walk:-700,-60'); log('to the new land', short({ ok: a.ok, code: a.code, reason: a.reason, phase: a.phase, detail: a.detail }, 300)); }
  const a = west ? await s.cli('status') : await s.cli('act', `walk:${n % 2 ? '-560,-60' : '-575,-40'}`); n++; const c = a.ok ? 'ok' : a.code ?? a.reason ?? 'no'; codes[c] = (codes[c] ?? 0) + 1; if (a.ok) { okd++; lastOk = Date.now(); } else log('not ok', short(a, 260)); gap = Math.max(gap, Date.now() - lastOk);
  if (west && n % 10 === 0) { const l = await s.cli('look'); log('looks', short({ ok: l.ok, place: l.place, at: l.at, note: l.note }, 300)); } await sleep(6000);
}
log('commands', n, short(codes), 'longest without an answer', gap, 'ms; daemons', was, '->', pid()); await s.stop(); process.exit(0);
