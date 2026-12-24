// How large a 4 km world's folder grows in an hour of ordinary use, and three questions after it. Trial only.
//   node settle.mjs <repo> <out> <size> <minutes>
import { execFileSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const [repo, outAt, which, minutes = '3'] = process.argv.slice(2), at = (p) => import(pathToFileURL(join(repo, p)));
const { startWorld, stopWorld } = await at('tools/playtest/arena/new-engine/world.mjs');
const { pairSeat } = await at('tools/playtest/arena/new-engine/seat.mjs');
const { pairCreator } = await at('tools/playtest/rack-bay/rack-bay.mjs');
const { makeFacts } = await at('v2/tools/bench/large/facts.mjs');
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms))), read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } };
const mb = (b) => Math.round(b / 1048576 * 1000) / 1000, out = resolve(outAt); mkdirSync(out, { recursive: true });
const dir = join(process.env.WORK ?? '/dev/shm', `kept-${which}`); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const short = process.env.SHORT === '1', arm = process.env.ARM;
const row = { which, arm }, note = (k, v) => { row[k] = v; writeFileSync(join(out, `${which}.json`), JSON.stringify(row, null, 1)); console.log(`${new Date().toISOString()} ${which}: ${k} ${JSON.stringify(v)}`.slice(0, 3000)); };
/** The store's row of who made the world (as the directory writes it), so its creator may edit it (N6's). */
function ownedIn(store, world, creator, name = 'dev') {
  const a = /^views\/([0-9a-f]{32})\/([0-9a-f]{32})-(\d+)\//.exec(JSON.parse(read(join(world, 'views/world.json')) || '{}').stream), who = /^([0-9a-f]{32})-(\d+)$/.exec(creator);
  if (!a || !who) throw new Error(`no world's stream, or no creator: ${creator}`);
  const head = (major, n) => { const [more, size] = n < 24 ? [n, 0] : n < 256 ? [24, 1] : n < 65536 ? [25, 2] : [26, 4], b = Buffer.alloc(1 + size); b[0] = major << 5 | more; if (size) b.writeUIntBE(n, 1, size); return b; };
  const bytes = (b) => Buffer.concat([head(2, b.length), b]), hex = (h) => bytes(Buffer.from(h, 'hex')), id = (scope, n) => Buffer.concat([head(4, 2), hex(scope), head(0, Number(n))]);
  const record = [bytes(Buffer.from(name)), hex(a[1]), id(a[2], a[3]), id(who[1], who[2]), hex(a[1])];
  mkdirSync(join(store, 'world-name'), { recursive: true });
  writeFileSync(join(store, 'world-name', name), Buffer.concat([head(5, record.length), ...record.flatMap((v, i) => [head(0, i + 1), v])]));
  writeFileSync(join(store, 'world-list'), JSON.stringify({ worlds: [{ name, lineage: a[1], zone: `${a[2]}:${a[3]}`, creator: `${who[1]}:${who[2]}` }] }));
}
const files = (under) => { const all = [], go = (d, rel) => { let l = []; try { l = readdirSync(d, { withFileTypes: true }); } catch { /* gone */ } for (const e of l) { const p = join(d, e.name), r = `${rel}/${e.name}`; if (e.isDirectory()) go(p, r); else try { all.push({ f: r, n: statSync(p).size }); } catch { /* gone */ } } }; go(under, ''); return all; };
const sum = (l) => l.reduce((n, x) => n + x.n, 0);
const J = (f) => { try { return JSON.parse(readFileSync(f, 'utf8')); } catch { return {}; } };
const du = (d) => { const l = files(d); return [mb(sum(l)), l.length]; };
/** The world folder's parts, MB and files; the stream's backup by what it holds. */
function folder(d) {
  const w = join(d, 'w/world'), o = {};
  for (const k of ['log', 'stream-backup', 'views', 'history', 'checkpoints']) { const p = join(w, k); o[k] = existsSync(p) && statSync(p).isFile() ? [mb(statSync(p).size), 1] : du(p); }
  o.backupKept = [0, 0]; o.backupWaits = [0, 0];
  for (const x of files(join(w, 'stream-backup'))) { const t = /\/kept\//.test(x.f) ? o.backupKept : /\/deleting\//.test(x.f) ? (o.backupDeleting ??= [0, 0]) : o.backupWaits; t[0] += x.n; t[1]++; }
  for (const k of ['backupKept', 'backupWaits', 'backupDeleting']) if (o[k]) o[k][0] = mb(o[k][0]);
  o.generations = existsSync(join(w, 'views')) ? files(join(w, 'views')).map((x) => /\/g\/(\d+)\//.exec(x.f)?.[1]).filter((x, i, l) => x && l.indexOf(x) === i).length : 0;
  const h = J(join(w, 'health.json')); o.health = Object.fromEntries(['stream_backup', 'stream_cleanup', 'archive', 'log', 'compactor', 'clock', 'stalls'].filter((k) => h[k] !== undefined).map((k) => [k, h[k]]));
  return o;
}
const pidOf = (w) => { try { return Number(execFileSync('pgrep', ['-g', String(w.pid), '-x', 'worldd'], { encoding: 'utf8' }).trim().split('\n').at(-1)); } catch { return 0; } };   // run.sh leads its process group
const used = (pid) => { const st = read(`/proc/${pid}/stat`).split(') ')[1]?.split(' ') ?? [], io = read(`/proc/${pid}/io`); return { cpuS: (Number(st[11]) + Number(st[12])) / 100, wrote: Number(/^write_bytes: (\d+)/m.exec(io)?.[1] ?? 0), at: Date.now() }; };
const start = async (d, o) => { rmSync(d, { recursive: true, force: true }); mkdirSync(d, { recursive: true }); const w = await startWorld({ facts: makeFacts({ size: o.size, layout: 'far', ground: o.ground, out: join(d, 'facts.json') }), dir: join(d, 'w'), log: join(out, `${o.name}-run.log`), readyMs: 1_500_000, history: true }); ownedIn(join(d, 'w/store'), join(d, 'w/world'), read(join(d, 'w/creator')).trim()); return w; };

/** One look: the log's length and what of it the disk holds, its cut, the checkpoints kept, and every reader's mark. */
function seen(d) {
  const w = join(d, 'w/world'), s = statSync(join(w, 'log')), h = J(join(w, 'health.json')); let cut = null;
  try { const b = readFileSync(join(w, 'log.cut')); cut = { record: Number(b.readBigUInt64LE(0)), mb: mb(Number(b.readBigUInt64LE(8))) }; } catch { /* none yet */ }
  return { log: mb(s.size), onDisk: mb(s.blocks * 512), cut, ckpt: readdirSync(join(w, 'checkpoints')).sort(), rest: readdirSync(w).filter((x) => /^log/.test(x)),
    backup: du(join(w, 'stream-backup')), views: du(join(w, 'views')), health: Object.fromEntries(['ticks', 'checkpoints', 'shipping', 'stream_queue', 'stream_behind_ms', 'stream_backup', 'stream_cleanup', 'archive', 'log_waiting', 'clock'].map((k) => [k, h[k]])) };
}
const small = `${dir}-small`, worlds = [], seats = []; let god = null;
try {
  const size = Number(which), use = Number(minutes), t0 = Date.now();
  const world = await start(dir, { size, ground: 'rolling', name: which }); worlds.push(world);
  note('readyS', (Date.now() - t0) / 1000); await sleep(45_000);
  for (const n of ['One', 'Two', 'Three']) { const s = await pairSeat({ world, dir: join(dir, `h${n}`), label: n.toLowerCase(), name: n }); seats.push(s); await s.cli('act', 'life:join', '--wait'); }
  god = await pairCreator({ world, worldDir: join(dir, 'w'), dir });
  const c = size / 4, hill = (x, z, r = 30, h = 8, k = 'hill') => god('land', k, '--at', `${x},${z}`, '--radius', String(r), '--height', String(h));
  await god('describe');

  // the most of the log on the disk and of the world's memory, looked at twice a second
  const store = join(dir, 'w/store'), log = join(dir, 'w/world/log'), health = join(dir, 'w/world/health.json');
  const rss = () => Number(/^VmRSS:\s+(\d+)/m.exec(read(`/proc/${pidOf(world)}/status`))?.[1] ?? 0) * 1024;
  let most = 0, big = 0; const eye = setInterval(() => { try { most = Math.max(most, statSync(log).blocks * 512); big = Math.max(big, rss()); } catch { /* moved this moment */ } }, 500);
  const parts = () => files(store).filter((x) => /\/part\//.test(x.f) && !/\.new$/.test(x.f));
  const say = (name) => { const p = parts().map((x) => x.n).sort((a, b) => b - a), s = J(health).shipping; console.log(`SEEN ${arm} ${name}: most log on the disk ${mb(most)} MiB, most memory ${mb(big)} MiB, memory now ${mb(rss())}; ${p.length} pieces, largest ${p.slice(0, 4).map(mb).join(' ')}, over 9 MiB ${p.filter((n) => n > 9 << 20).length}; shipping ${JSON.stringify(s)}`); most = big = 0; };
  const heavy = async (z) => { for (let n = 0; n < 36; n++) { const r = n % 2 ? await god('undo') : await god('land', 'mountain', '--at', `${-c + n * 4},${z}`, '--radius', '400', '--height', '60'); if (!r.ok) console.log(`refused ${n} ${JSON.stringify(r).slice(0, 200)}`); } };
  /** The store takes no piece of the log (its folders are read-only) or takes them again. */
  const away = (yes) => { let n = 0; const go = (d, under) => { for (const e of readdirSync(d, { withFileTypes: true })) if (e.isDirectory()) { const p = join(d, e.name), in_ = under || e.name === 'part'; if (!yes && in_) chmodSync(p, 0o755); go(p, in_); if (yes && in_) chmodSync(p, 0o555); if (in_) n++; } }; go(store, false); console.log(`AWAY ${yes}: ${n} folders`); if (!n) throw new Error('no folder of pieces'); };
  await sleep(15_000); say('start');
  await heavy(-c); await sleep(20_000); say('heavy edits');
  away(true); await heavy(c); await heavy(-c); await sleep(10_000); say('heavy edits twice while the store is away');
  away(false); const back = Date.now(); let left = 1e9;
  while (Date.now() - back < 300_000) { await sleep(1000); left = J(health).shipping?.behind_s ?? 1e9; if (left <= 12) break; }
  console.log(`BACK ${arm}: caught up ${left <= 12} after ${Math.round((Date.now() - back) / 1000)} s`); await sleep(20_000); say('after it came back');
  process.kill(world.pid, 'SIGUSR1'); await sleep(60_000); say('after a restart');
  const r = await god('describe'); console.log(`ANSWERS ${arm} ${r.ok !== false}`); if (left > 12) throw new Error('it did not catch up');
  clearInterval(eye);
} catch (e) { note('failed', String(e.stack ?? e).slice(0, 1500)); process.exitCode = 1; } finally {
  await god?.quit().catch(() => null); for (const s of seats) await s.stop().catch(() => null);
  for (const w of worlds) await stopWorld(w);
  for (const [n, d] of [[which, dir], ['small', small]]) for (const l of ['worldd', 'gatewayd']) { const t = read(join(d, `w/logs/${l}.log`)); if (t) writeFileSync(join(out, `${n}-${l}.log`), t.slice(-300_000)); }
}
process.exit(process.exitCode ?? 0);
