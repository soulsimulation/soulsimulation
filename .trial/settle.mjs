// How large a 4 km world's folder grows in an hour of ordinary use, and three questions after it. Trial only.
//   node settle.mjs <repo> <out> <size> <minutes>
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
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
const row = { which }, note = (k, v) => { row[k] = v; writeFileSync(join(out, `${which}.json`), JSON.stringify(row, null, 1)); console.log(`${new Date().toISOString()} ${which}: ${k} ${JSON.stringify(v)}`.slice(0, 3000)); };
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
const small = `${dir}-small`, worlds = [], seats = []; let god = null;
try {
  const size = Number(which), use = Number(minutes), t0 = Date.now();
  const world = await start(dir, { size, ground: 'rolling', name: which }); worlds.push(world);
  note('readyS', (Date.now() - t0) / 1000); await sleep(45_000);
  for (const n of ['One', 'Two', 'Three']) { const s = await pairSeat({ world, dir: join(dir, `h${n}`), label: n.toLowerCase(), name: n }); seats.push(s); await s.cli('act', 'life:join', '--wait'); }
  god = await pairCreator({ world, worldDir: join(dir, 'w'), dir });
  const c = size / 4, hill = (x, z, r = 30, h = 8, k = 'hill') => god('land', k, '--at', `${x},${z}`, '--radius', String(r), '--height', String(h));
  await god('describe');
  // Ordinary use: three Souls walk, a hill every three minutes; everything read every five.
  const spots = [[20, 12], [-24, 18], [8, -26], [-12, -8], [30, -20]], from = Date.now(), end = from + use * 60_000; let hills = 0, walks = 0, bad = 0, on = true;
  const going = seats.map(async (s, i) => { for (let n = i; on; n++) { const r = await s.cli('act', `walk:${spots[n % 5].map((v) => v + i * 3)}`).catch(() => ({})); walks++; if (r?.ok === false) bad++; await sleep(15_000 + i * 4000); } });
  going.push((async () => { while (on) { const r = await hill(c + (hills % 8) * 70, c + Math.floor(hills / 8) * 70); if (r.ok) hills++; else bad++; for (let i = 0; i < 90 && on; i++) await sleep(2000); } })());
  const every = []; row.every = every;
  for (let n = 0; Date.now() < end; n++) { const f = { min: Math.round((Date.now() - from) / 60_000), ...folder(dir), store: Object.fromEntries(Object.entries(files(join(dir, 'w/store')).reduce((o, x) => { const k = x.f.split('/')[1]; o[k] = (o[k] ?? 0) + x.n; return o; }, {})).map(([k, v]) => [k, mb(v)])) }; every.push(f); note(`at ${f.min} min`, f); await sleep(from + (n + 1) * 300_000 - Date.now()); }
  on = false; await Promise.all(going); note('use', { hills, walks, bad }); note('settled', folder(dir));
  // Is the last window there after a stop that did not wait for it? A hill, then the restart at once.
  const at = join(dir, 'w/world/history'), wlog = join(dir, 'w/logs/worldd.log');
  const last = () => { const b = files(join(at, 'bundles')).filter((x) => !/index$/.test(x.f)).map((x) => ({ ...x, start: /\/(\d{20})/.exec(x.f)?.[1] })).sort((p, q) => (p.start < q.start ? 1 : -1)), top = b.filter((x) => x.start === b[0]?.start).sort((p, q) => q.n - p.n)[0]; return top ? { start: top.start, copies: b.filter((x) => x.start === top.start).length, rawKb: Math.round(inflateRawSync(readFileSync(join(at, 'bundles', top.f)), { maxOutputLength: 2 ** 30 }).length / 1024 * 10) / 10 } : null; };
  for (let n = 0; n < 3; n++) {
    await hill(-c - n * 80, c); const h = await hill(-c - n * 80, c - 90), before = last(), l0 = read(wlog).length, old = pidOf(worlds[0]), t = Date.now();
    process.kill(world.pid, 'SIGUSR1');
    while (Date.now() - t < 300_000 && !/listening \//.test(read(wlog).slice(l0))) await sleep(500);
    await sleep(30_000); note(`stop ${n}`, { hill: h.ok, before, after: last(), pid: [old, pidOf(worlds[0])], said: read(wlog).slice(l0).split('\n').filter((x) => /last window|listening|resumes/.test(x)) });
  }
  // A creator who never stops, and a small world on the same machine: what the one uses, and what the other feels.
  const other = await start(small, { size: 400, ground: 'flat', name: 'small' }); worlds.push(other); await sleep(20_000);
  const guest = await pairSeat({ world: other, dir: join(small, 'h'), label: 'guest', name: 'Guest' }); seats.push(guest); await guest.cli('act', 'life:join', '--wait');
  const felt = async (name, ms, step) => {
    const p = pidOf(worlds[0]), q = pidOf(worlds[1]), a = used(p), b = used(q), s0 = J(join(small, 'w/world/health.json')), took = [], secs = []; let run = true, steps = 0, ok = 0;
    const st = step ? (async () => { while (run) { const r = await step(steps++); if (r?.ok) ok++; } })() : null;
    const w = (async () => { for (let i = 0; run; i++) { const t = Date.now(); await guest.cli('look').catch(() => null); took.push(Date.now() - t); await sleep(1500); } })();
    for (const e = Date.now() + ms; Date.now() < e;) { const x = used(p); await sleep(1000); const y = used(p); secs.push([(y.cpuS - x.cpuS) / ((y.at - x.at) / 1000), (y.wrote - x.wrote) / 1048576 / ((y.at - x.at) / 1000)]); }
    run = false; await Promise.all([st, w]); const a1 = used(p), b1 = used(q), s = (a1.at - a.at) / 1000, s1 = J(join(small, 'w/world/health.json')); took.sort((x, y) => x - y);
    note(name, { seconds: Math.round(s), steps, ok, thisWorld: { cores: Math.round((a1.cpuS - a.cpuS) / s * 100) / 100, wroteMbS: Math.round((a1.wrote - a.wrote) / 1048576 / s * 10) / 10, worstSecond: { cores: Math.max(...secs.map((x) => x[0])), wroteMb: Math.round(Math.max(...secs.map((x) => x[1]))) } }, smallWorld: { cores: Math.round((b1.cpuS - b.cpuS) / s * 100) / 100, lookMs: [took[took.length >> 1], took.at(-1)], clockBefore: s0.clock ?? s0.stalls, clockAfter: s1.clock ?? s1.stalls, keys: Object.keys(s1).slice(0, 60) } });
  };
  await felt('quiet beside', 60_000, null);
  await god('land', 'mountain', '--at', `${-c},${-c}`, '--radius', '400', '--height', '60');
  await felt('mountains beside', 180_000, (n) => (n % 2 === 0 ? god('undo') : god('land', 'mountain', '--at', `${-c + (n >> 1) * 8},${-c}`, '--radius', '400', '--height', '60')));
  note('after the mountains', folder(dir)); await sleep(300_000); note('five minutes later', folder(dir));
} catch (e) { note('failed', String(e.stack ?? e).slice(0, 1500)); process.exitCode = 1; } finally {
  await god?.quit().catch(() => null); for (const s of seats) await s.stop().catch(() => null);
  for (const w of worlds) await stopWorld(w);
  for (const [n, d] of [[which, dir], ['small', small]]) for (const l of ['worldd', 'gatewayd']) { const t = read(join(d, `w/logs/${l}.log`)); if (t) writeFileSync(join(out, `${n}-${l}.log`), t.slice(-300_000)); }
}
process.exit(process.exitCode ?? 0);
