// What a world's saved history writes: a creator's edits of the ground, one Soul's walk, and nothing at all. Trial only.
//   node kept.mjs <repo> <out> <eden|4000> [minutes a phase]
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { deflateRawSync } from 'node:zlib';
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
/** What the store and the folder hold now, by sort; of an open minute's copies only the largest counts (`minutes`). */
function held() {
  const s = files(join(dir, 'w/store')), pub = files(join(dir, 'w/world/history')), of = {};
  for (const x of s) { const m = /\/bundles\/\d+\/(\d+)(?:-|$)/.exec(x.f); if (m) of[m[1]] = Math.max(of[m[1]] ?? 0, x.n); }
  const f = s.filter((x) => /\/history\/f\//.test(x.f)), e = s.filter((x) => /\/history\/everyone\//.test(x.f) || /\/index$/.test(x.f)), a = s.filter((x) => /\/archive\//.test(x.f));
  const log = join(dir, 'w/world/log'); let logB = 0; try { logB = statSync(log).isDirectory() ? sum(files(log)) : statSync(log).size; } catch { /* none */ }
  return { minutes: Object.keys(of).length, minutesB: Object.values(of).reduce((x, y) => x + y, 0), copiesB: sum(s.filter((x) => /\/bundles\/\d+\/\d+/.test(x.f))), groundFiles: f.length, groundB: sum(f), eventsB: sum(e), privateB: sum(a), logB, folderB: sum(pub), storeB: sum(s), of };
}
const less = (b, a) => { const o = {}; for (const k of Object.keys(b)) if (k !== 'of') o[k.replace(/B$/, 'Mb')] = /B$/.test(k) ? mb(b[k] - a[k]) : b[k] - a[k]; return o; };
let world = null, god = null; const seats = [];
try {
  const size = which === 'eden' ? null : Number(which), t0 = Date.now();
  world = await startWorld({ ...(size ? { facts: makeFacts({ size, layout: 'far', ground: 'rolling', out: join(dir, 'facts.json') }) } : { template: 'worlds/templates/eden-2026.json' }), dir: join(dir, 'w'), log: join(out, `${which}-run.log`), readyMs: 1_500_000, history: true });
  note('readyS', (Date.now() - t0) / 1000);
  ownedIn(join(dir, 'w/store'), join(dir, 'w/world'), read(join(dir, 'w/creator')).trim());
  await sleep(45_000);
  const first = held(); note('first', { ...less(first, { ...Object.fromEntries(Object.keys(first).map((k) => [k, 0])) }) });
  const phase = async (name, step) => {
    const a = held(), from = Date.now(), end = from + Number(minutes) * 60_000; let n = 0, ok = 0; const refused = {}, took = [];
    while (Date.now() < end) { const t = Date.now(), r = await step(n); n++; if (r) { took.push(Date.now() - t); if (r.ok === false) { const c = `${r.code ?? r.error ?? '?'}`.slice(0, 60); refused[c] = (refused[c] ?? 0) + 1; } else ok++; } }
    const s = (Date.now() - from) / 1000; await sleep(12_000);
    const b = held(), d = less(b, a), h = JSON.parse(read(join(dir, 'w/world/health.json')) || '{}');
    note(name, { seconds: Math.round(s), steps: n, ok, refused, tookMs: took.sort((x, y) => x - y)[took.length >> 1] ?? null, ...d, perHourMb: Object.fromEntries(['minutesMb', 'groundMb', 'eventsMb', 'folderMb', 'logMb'].map((k) => [k, Math.round(d[k] * 3600 / s)])), minuteKb: Object.values(b.of).slice(-4).map((x) => Math.round(x / 1024)), export: h.history_export ?? null, disk: h.disk ?? null });
  };
  await phase('nothing', async () => { await sleep(5000); return null; });
  seats.push(await pairSeat({ world, dir: join(dir, 'h'), label: 'one', name: 'One' }));
  note('join', (await seats[0].cli('act', 'life:join', '--wait')).ok ?? null);
  const spots = [[20, 12], [-24, 18], [8, -26], [-12, -8]];
  await phase('one walks', async (n) => { const [x, z] = spots[n % 4], r = await seats[0].cli('act', `walk:${x},${z}`); await sleep(9000); return r; });
  god = await pairCreator({ world, worldDir: join(dir, 'w'), dir });
  note('describe', (await god('describe')).ok ?? null);
  const [cx, cz] = size ? [size / 4, size / 4] : [330, 330], hill = (x, z, r = 30, h = 8) => god('land', 'hill', '--at', `${x},${z}`, '--radius', String(r), '--height', String(h));
  await phase('a hill each 20 s', async (n) => { const t = Date.now(), r = await hill(cx + (n % 5) * 70 - 140, cz + Math.floor(n / 5) * 70 - 70); await sleep(20_000 - (Date.now() - t)); return r; });
  await hill(cx, cz - 200);
  await phase('a hill dragged', async (n) => { if (n % 2 === 0) return god('undo'); const k = (n >> 1) % 40; return hill(cx + (k < 20 ? k : 40 - k) * 8, cz - 200); });
  if (size) {
    await god('land', 'mountain', '--at', `${-cx},${-cz}`, '--radius', '400', '--height', '60');
    await phase('a mountain dragged', async (n) => { if (n % 2 === 0) return god('undo'); return god('land', 'mountain', '--at', `${-cx + ((n >> 1) % 8) * 20},${-cz}`, '--radius', '400', '--height', '60'); });
  } else {
    await phase('a wide hill dragged', async (n) => { if (n % 2 === 0 && n) return god('undo'); return god('land', 'hill', '--at', `${cx - 60 + ((n >> 1) % 8) * 8},${cz - 60}`, '--radius', '100', '--height', '20'); });
  }
  // The log's own bytes, packed as the private archive packs them.
  const log = join(dir, 'w/world/log'), parts = statSync(log).isDirectory() ? files(log).map((x) => join(log, x.f)) : [log], raw = Buffer.concat(parts.map((p) => readFileSync(p)));
  note('log', { rawMb: mb(raw.length), packedMb: mb(deflateRawSync(raw, { level: 6 }).length) });
  // A start: what it writes again, and how long until it has.
  const before = held(), wlog = join(dir, 'w/logs/worldd.log'), l0 = read(wlog).length, t1 = Date.now();
  process.kill(world.pid, 'SIGUSR1'); let quiet = 0, last = -1;
  for (const end = Date.now() + 600_000; Date.now() < end && quiet < 6;) { await sleep(5000); const h = held().storeB; quiet = h === last ? quiet + 1 : 0; last = h; }
  note('started again', { quietAfterS: (Date.now() - t1) / 1000 - 30, ...less(held(), before), said: read(wlog).slice(l0).split('\n').filter((l) => /archive|history|listening/.test(l)).slice(0, 12) });
  note('sorts', Object.entries(files(join(dir, 'w/store')).reduce((o, x) => { const k = x.f.split('/').slice(0, -1).join('/').replace(/[0-9a-f]{32}/g, '…').replace(/\d{6,}/g, '#'); (o[k] ??= [0, 0])[0]++; o[k][1] += x.n; return o; }, {})).map(([k, v]) => [k, v[0], mb(v[1])]).sort((a, b) => b[2] - a[2]).slice(0, 14));
  note('worldFolder', readdirSync(join(dir, 'w/world')).map((f) => [f, mb(Number(execFileSync('du', ['-sb', join(dir, 'w/world', f)], { encoding: 'utf8' }).split('\t')[0]))]).sort((a, b) => b[1] - a[1]).slice(0, 12));
} catch (e) { note('failed', String(e.stack ?? e).slice(0, 1500)); process.exitCode = 1; } finally {
  await god?.quit().catch(() => null); for (const s of seats) await s.stop().catch(() => null);
  if (world) await stopWorld(world);
  for (const l of ['worldd', 'gatewayd', 'seed']) { const t = read(join(dir, `w/logs/${l}.log`)); if (t) writeFileSync(join(out, `${which}-${l}.log`), t.slice(-300_000)); }
}
process.exit(process.exitCode ?? 0);
