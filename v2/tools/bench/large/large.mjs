#!/usr/bin/env node
// What a world's size costs (scaling.md): today's Mars on a flat ground 1.2, 4 or 8 km a side (facts.mjs), seeded and
// served as run.sh serves any world, with the released client. For each world: its start and its start again, its
// memory, the first download of a page and of a client, its ticks at rest and with walking Souls, a walk from corner to
// corner, and land edits with their undos; then an edit kept over two starts, one that replays it and one from a
// checkpoint that holds it, and its undo. Linux (it reads /proc). Local worlds only; no model.
//
//   node v2/tools/bench/large/large.mjs --sizes 1200,4000,8000 [--layouts camp,far] [--souls 20] [--arms even,uneven]
//        [--history] [--rest 60] [--walk 120] [--repeats 1] [--ground flat|rolling] [--out <folder>] [--work <short folder>]
//
// `even`: the Souls walk to places all over the camp. `uneven`: they all walk to one place at once.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, chmodSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateRawSync } from 'node:zlib';
import { isMain } from '../../../../tools/lib/is-main.mjs';
import { startWorld, stopWorld } from '../../../../tools/playtest/arena/new-engine/world.mjs';
import { pairSeat, seatClient } from '../../../../tools/playtest/arena/new-engine/seat.mjs';
import { pairCreator } from '../../../../tools/playtest/rack-bay/rack-bay.mjs';
import { corners, makeFacts } from './facts.mjs';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '../../../..');
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
const read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } };
const mb = (b) => Math.round(b / 1048576 * 10) / 10;
const field = (pid, k) => Number(new RegExp(`^${k}:\\s+(\\d+)`, 'm').exec(read(`/proc/${pid}/status`))?.[1] ?? 0) / 1024;
const rss = (pid) => Math.round(field(pid, 'VmRSS')), peak = (pid) => Math.round(field(pid, 'VmHWM'));
const ppid = (pid) => { const s = read(`/proc/${pid}/stat`); return Number(s.slice(s.lastIndexOf(')') + 2).split(' ')[1]); };
/** The programs run.sh started, by name. */
const programs = (runSh) => Object.fromEntries(readdirSync('/proc').filter((p) => /^\d+$/.test(p) && ppid(p) === runSh).map((p) => {
  const c = read(`/proc/${p}/cmdline`).split('\0'); return [/origin\.mjs/.test(c.join(' ')) ? 'origin' : (c[0] ?? '').split('/').at(-1), Number(p)];
}));
/** Bytes the process `pid`'s connection to `port` has received. */
function bytesIn(port, pid) {
  const lines = execFileSync('ss', ['-tinpH', 'dport', '=', `:${port}`], { encoding: 'utf8', maxBuffer: 1 << 26 }).split('\n');
  return lines.reduce((n, l, i) => n + (l.includes(`pid=${pid},`) ? Number(/bytes_received:(\d+)/.exec(lines[i + 1] ?? '')?.[1] ?? 0) : 0), 0);
}
/** The start's stages in worldd's log from `from` on: [stage, ms since its start]. */
const stages = (log, from = 0) => [...read(log).slice(from).matchAll(/^start-up: (.*) at (\d+) ms$/gm)].map((m) => [m[1], Number(m[2])]);

/** A folder of the engine's programs `bin` whose worldd takes the words in the file `more` too, once that is there. */
function binWith(bin, at, more) {
  mkdirSync(at, { recursive: true });
  for (const f of readdirSync(bin)) if (f !== 'worldd') symlinkSync(join(bin, f), join(at, f));
  writeFileSync(join(at, 'worldd'), `#!/bin/bash\nif [ "$1" = serve ] && [ -f '${more}' ]; then set -- "$@" $(cat '${more}'); fi\nexec '${join(bin, 'worldd')}' "$@"\n`);
  chmodSync(join(at, 'worldd'), 0o755);
  return at;
}

/**
 * A world with a store asks the store who its creator is, at its start and every 30 s (worldd `creator`): the row and the
 * name's record that the directory writes for a world it makes, written here for this one.
 */
function ownedIn(store, world, creator, name = 'dev') {
  const at = /^views\/([0-9a-f]{32})\/([0-9a-f]{32})-(\d+)\//.exec(JSON.parse(read(join(world, 'views/world.json')) || '{}').stream);
  const who = /^([0-9a-f]{32})-(\d+)$/.exec(creator);
  if (!at || !who) throw new Error(`no world's stream, or no creator: ${creator}`);
  const head = (major, n) => { const [more, size] = n < 24 ? [n, 0] : n < 256 ? [24, 1] : n < 65536 ? [25, 2] : [26, 4], b = Buffer.alloc(1 + size); b[0] = major << 5 | more; if (size) b.writeUIntBE(n, 1, size); return b; };
  const bytes = (b) => Buffer.concat([head(2, b.length), b]), hex = (h) => bytes(Buffer.from(h, 'hex')), id = (scope, n) => Buffer.concat([head(4, 2), hex(scope), head(0, Number(n))]);
  const record = [bytes(Buffer.from(name)), hex(at[1]), id(at[2], at[3]), id(who[1], who[2]), hex(at[1])];
  mkdirSync(join(store, 'world-name'), { recursive: true });
  writeFileSync(join(store, 'world-name', name), Buffer.concat([head(5, record.length), ...record.flatMap((v, i) => [head(0, i + 1), v])]));
  writeFileSync(join(store, 'world-list'), JSON.stringify({ worlds: [{ name, lineage: at[1], zone: `${at[2]}:${at[3]}`, creator: `${who[1]}:${who[2]}` }] }));
}

/** One world, start to end. → its row */
async function measure({ size, layout, arm, repeat }, o) {
  const id = `${size}-${layout}-${arm}-${repeat}`, dir = join(o.work, `large-${process.pid}-${id}`), out = join(o.out, id), row = { size, layout, arm, repeat };
  rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true }); mkdirSync(out, { recursive: true });
  const note = (k, v) => { row[k] = v; writeFileSync(join(out, 'row.json'), JSON.stringify(row, null, 1)); console.log(`${new Date().toISOString()} ${id}: ${k} ${JSON.stringify(v)}`.slice(0, 1500)); };
  const tried = async (k, f) => { try { const v = await f(); note(k, v); return v; } catch (e) { note(k, { failed: String(e.stack ?? e).slice(0, 600) }); return null; } };
  const wlog = join(dir, 'w/logs/worldd.log'), healthAt = join(dir, 'w/world/health.json');
  const health = async () => { for (let i = 0; i < 100; i++) { try { return JSON.parse(readFileSync(healthAt, 'utf8')); } catch { await sleep(50); } } return null; };
  /** The clock over `s` seconds: ticks, those over budget, their mean, and the sampled ticks' worst, ms. */
  const clock = async (s) => {
    const a = await health(), seen = [], end = Date.now() + s * 1000;
    while (Date.now() < end) { await sleep(1000); const h = await health(); if (h) seen.push(Object.values(h.last_tick_us).reduce((x, y) => x + y, 0) / 1000); }
    const b = await health(), n = b.ticks.count - a.ticks.count; seen.sort((x, y) => x - y);
    return { ticks: n, perS: Math.round(n / s * 10) / 10, over: b.over_budget - a.over_budget, meanMs: Math.round((b.ticks.mean_us * b.ticks.count - a.ticks.mean_us * a.ticks.count) / Math.max(1, n)) / 1000, sampledP50: seen[seen.length >> 1], sampledMax: seen.at(-1), maxSinceStartMs: [a, b].map((h) => h.ticks.max_us / 1000), phasesMaxMs: Object.fromEntries(Object.entries(b.phases).map(([k, v]) => [k, [a.phases[k].max_us / 1000, v.max_us / 1000]])), lastPhasesUs: b.last_tick_us, streamBehindMs: b.stream_behind_ms };
  };
  const souls = []; let world = null, god = null;
  try {
    const facts = makeFacts({ size, layout, ground: o.ground, out: join(dir, 'facts.json') });
    note('factsMb', mb(statSync(facts).size));
    const more = join(dir, 'worldd-args'), env = process.env.V2_BIN ? { V2_BIN: binWith(process.env.V2_BIN, join(dir, 'bin'), more) } : {};
    world = await startWorld({ facts, dir: join(dir, 'w'), log: join(out, 'run.log'), readyMs: 1_800_000, env, history: o.history });
    note('seedStartReadyS', Math.round(world.bootMs / 100) / 10);
    if (o.history) ownedIn(join(dir, 'w/store'), join(dir, 'w/world'), read(join(dir, 'w/creator')).trim());
    note('firstStart', stages(wlog));
    let p = programs(world.pid);
    await sleep(20_000);
    note('memoryAtRestMb', Object.fromEntries(Object.entries(p).map(([k, pid]) => [k, [rss(pid), peak(pid)]])));
    // Started again on its folder, as every release and restart does.
    const startAgain = async () => {
      const from = read(wlog).length, old = p.worldd, t0 = Date.now();
      process.kill(world.pid, 'SIGUSR1');
      while (!(p = programs(world.pid)).worldd || p.worldd === old) { if (Date.now() - t0 > 900_000) throw new Error('not back in 15 min'); await sleep(20); }
      // Its memory every 20 ms, so that each stage has the most it held in it, and what comes after it listens too.
      const t1 = Date.now(), held = []; let up = 0;
      for (let n = 0; !up || Date.now() - up < 20_000; n++) {
        held.push([Date.now() - t1, rss(p.worldd)]);
        if (!up && n % 10 === 0 && /^start-up: listening/m.test(read(wlog).slice(from))) up = Date.now();
        if (!up && Date.now() - t0 > 900_000) throw new Error('not back in 15 min');
        await sleep(20);
      }
      const s = stages(wlog, from), most = (a, b) => held.reduce((m, [t, v]) => (t >= a && t < b && v > m ? v : m), 0);
      return { wallS: Math.round((up - t0) / 100) / 10, stages: s.map(([name, at], i) => [name, at, most(i ? s[i - 1][1] : 0, at)]), afterMb: [1, 2, 5, 10, 20].map((x, i, l) => most((s.at(-1)?.[1] ?? 0) + (l[i - 1] ?? 0) * 1000, (s.at(-1)?.[1] ?? 0) + x * 1000)), rssMb: rss(p.worldd), peakMb: peak(p.worldd) };
    };
    await tried('startAgain', startAgain);
    note('worldFolderMb', mb(Number(execFileSync('du', ['-sb', join(dir, 'w/world')], { encoding: 'utf8' }).split('\t')[0])));

    // A page's first download of the world: the stream's pointer, header, baseline and its words, as the origin sends them.
    await tried('pageFirst', async () => {
      const under = join(dir, 'w/world/views'), all = {};
      const files = execFileSync('find', ['-L', under, '-type', 'f', '-size', '+0', '-printf', '%T@ %s %P\\n'], { encoding: 'utf8', maxBuffer: 1 << 28 }).split('\n').filter(Boolean).map((l) => { const [t, n, ...p] = l.split(' '); return { t: Number(t), n: Number(n), p: p.join(' ') }; });
      for (const name of ['baseline', 'baseline.text']) {
        const f = files.filter((x) => x.p.endsWith(`/${name}`)).sort((x, y) => y.t - x.t)[0];
        if (!f) { all[name] = null; continue; }
        const url = `${world.page}views/${f.p}`, got = (enc) => execFileSync('curl', ['-s', '-H', `Accept-Encoding: ${enc}`, '-o', '/dev/null', '-w', '%{http_code} %{size_download} %{time_total}', url], { encoding: 'utf8' }).split(' ').map(Number);
        const [code, wire, first] = got('br'), [, raw] = got('identity'), [, , again] = got('br');
        all[name] = { code, fileKb: Math.round(f.n / 1024), wireKb: Math.round(wire / 1024), rawKb: Math.round(raw / 1024), firstS: first, againS: again };
      }
      const ground = files.filter((f) => /\/f\/[0-9a-f]+$/.test(f.p));   // a large world's ground, in files of its own
      return { all, groundFiles: { count: new Set(ground.map((f) => f.p.split('/').pop())).size, mb: mb(ground.reduce((n, f) => n + f.n, 0)) }, largest: files.sort((x, y) => y.n - x.n).slice(0, 5).map((f) => [mb(f.n), f.p.slice(-60)]), viewsMb: mb(files.reduce((n, f) => n + f.n, 0)) };
    });
    note('clockAtRest', await clock(o.rest));

    // One Soul's client from nothing: what it is sent, how long until it is in the world, what it holds.
    const port = new URL(world.gateway).port, { request } = await (await seatClient().then(async (c) => import(join(c.src, 'daemon/client.mjs')))), { runtimeOf } = await seatClient().then((c) => import(join(c.src, 'home/home.mjs')));
    const join1 = async (i) => {
      const t0 = Date.now(), name = `S${String.fromCharCode(97 + (i % 26))}${String.fromCharCode(97 + Math.floor(i / 26))}x`, seat = await pairSeat({ world, dir: join(dir, 'h'), label: name.toLowerCase(), name });
      const t1 = Date.now(), a = await seat.cli('act', 'life:join', '--wait'), t2 = Date.now();
      const st = await request(runtimeOf(seat.home, seat.soul).socket, { op: 'status' }, 20_000).catch(() => null);
      souls[i] = { i, name, seat, pid: st?.pid ?? null };
      return { pairMs: t1 - t0, joinMs: t2 - t1, ok: a.ok !== false, ...(a.ok === false ? { said: a } : {}), inMb: st?.pid ? mb(bytesIn(port, st.pid)) : null, clientMb: st?.pid ? rss(st.pid) : null, clientPeakMb: st?.pid ? peak(st.pid) : null };
    };
    await tried('firstClient', () => join1(0));
    await tried('look', async () => { const t = Date.now(), a = await souls[0].seat.cli('look'); return { ms: Date.now() - t, at: a.at ?? a.you ?? null, here: (a.here ?? []).length }; });

    // From end to end: one Soul is sent to a far corner, and to a far point where nothing stands.
    // `ms`: the command's answer; `worldMs`: from its sending to the world's own first answer; `answers`: how it went, by `waitMs`.
    const walk = async (s, to, waitMs = 0) => {
      const t = Date.now(), a = await s.seat.cli('act', `walk:${to}`), r = { to, ms: Date.now() - t, ok: a.ok !== false && a.phase !== 'refused', code: a.code ?? null };
      if (!r.ok) r.said = JSON.stringify(a).slice(0, 400);
      for (const end = Date.now() + waitMs; r.ok && a.sequence && Date.now() < end; await sleep(200)) {
        const got = (await request(runtimeOf(s.seat.home, s.seat.soul).socket, { op: 'receipt', sequence: a.sequence, quiet: true }, 20_000).catch(() => null))?.receipt, one = got?.answers ?? [];
        if (!one.length) continue;
        Object.assign(r, { worldMs: Date.parse(one[0].at) - Date.parse(got.sentAt), answers: one.map((x) => [x.answer, x.reason ?? null, x.expected_by ?? null]).slice(0, 4) });
        if (one.at(-1).answer !== 'accepted') break;
      }
      return r;
    };
    const c = size / 2 - 60;
    await tried('longWalks', async () => {
      const got = [];
      if (layout === 'far') for (const [name] of Object.entries(corners(size)).slice(0, 2)) { const f = await souls[0].seat.cli('find', name, '--limit', '1'); got.push({ find: name, metres: f.found?.[0]?.metres ?? null }); if (f.found?.[0]) got.push(await walk(souls[0], f.found[0].id, 12_000)); }
      for (const at of [`${c},${-c}`, `${-c},${c}`, '30,-30']) got.push(await walk(souls[0], at, 12_000));
      await sleep(2500);
      const h = await health(); got.push({ parts: h.parts, ticksMaxMs: h.ticks.max_us / 1000 });
      return got;
    });

    // Twenty Souls walk.
    await tried('joined', async () => { for (let i = 1; i < o.souls; i += 5) await Promise.all(Array.from({ length: Math.min(5, o.souls - i) }, (_, k) => join1(i + k))); return { souls: souls.filter(Boolean).length, worlddMb: rss(p.worldd), gatewaydMb: rss(p.gatewayd), clientsMb: souls.map((s) => s?.pid ? rss(s.pid) : null) }; });
    let going = true, orders = 0, refused = {};
    const roam = souls.filter(Boolean).map(async (s, k) => {
      for (let n = 0; going; n++) {
        const a = arm === 'even' ? [((s.i * 53 + n * 97) % 200) - 130, ((s.i * 31 + n * 61) % 140) - 115] : [[-20, -20], [60, -80]][n % 2];
        const r = await walk(s, `${a[0]},${a[1]}`); orders++; if (!r.ok) refused[r.code] = (refused[r.code] ?? 0) + 1;
        await sleep(arm === 'even' ? 8000 + (k % 5) * 1500 : 15_000);
      }
    });
    note('clockWalking', await clock(o.walk));
    going = false; await Promise.all(roam);
    note('walkOrders', { orders, refused });

    // The creator changes the land beside the camp, far off, and takes it back.
    god = await pairCreator({ world, worldDir: join(dir, 'w'), dir }).catch((e) => { note('god', String(e.stack ?? e).slice(0, 400)); return null; });
    if (god) await tried('landEdits', async () => {
      const got = [], spots = [['beside the camp', 170, 60], ...(layout === 'far' || size > 2000 ? [['far off', size / 4, size / 4]] : [])];
      const go = async (what, ...words) => { const t = Date.now(), a = await god(...words), ms = Date.now() - t, h = (await sleep(2500), await health()); got.push({ what, ms, ok: a.ok !== false, code: a.code ?? null, detail: String(a.detail ?? a.error ?? '').slice(0, 300), check: h?.edit_check ?? null, tickMaxMs: h?.ticks.max_us / 1000, phasesMaxMs: h && Object.fromEntries(Object.entries(h.phases).map(([k, v]) => [k, v.max_us / 1000])) }); };
      await go('first describe', 'describe');
      for (const [where, x, z] of spots) for (let k = 0; k < 2; k++) {
        await go(`hill ${where}`, 'land', 'hill', '--at', `${x + k * 70},${z}`, '--radius', '30', '--height', '8');
        await go(`undo hill ${where}`, 'undo');
      }
      // A wide edit, then a small one again: what the wide one leaves must not cost the small one more.
      if (size > 2000) for (const [what, x, z, ...how] of [['wide mountain', size / 4, -size / 4, 'mountain', '--radius', '400', '--height', '60'], ['hill after it', 170, 60, 'hill', '--radius', '30', '--height', '8']]) {
        const [verb, ...rest] = how; await go(what, 'land', verb, '--at', `${x},${z}`, ...rest); await go(`undo ${what}`, 'undo');
      }
      await go('pond beside the camp', 'land', 'pond', '--circle', '170,60,8');
      await go('undo pond', 'undo');
      return got;
    });
    // An edit kept over a start that replays it from the log, then over one from a checkpoint that holds it; and its undo.
    if (god && Object.keys(env).length) await tried('editKept', async () => {
      const at = join(dir, 'w/world/checkpoints'), newest = () => readdirSync(at).filter((f) => /^ckpt-\d+$/.test(f)).sort().at(-1) ?? null;
      const said = (t, a) => ({ ms: Date.now() - t, ok: a.ok !== false, code: a.code ?? null, detail: String(a.detail ?? a.error ?? '').slice(0, 300) }), got = {};
      const act = async (...words) => { for (let k = 0; ; k++) { const t = Date.now(), a = await god(...words); if (a.ok !== false || k > 5 || !/away|reach|connect/.test(`${a.code} ${a.error}`)) return said(t, a); await sleep(2000); } };
      got.hill = await act('land', 'hill', '--at', '170,60', '--radius', '30', '--height', '8');
      const before = newest();
      writeFileSync(more, '--checkpoint-every 4096');
      got.replayed = await startAgain();
      souls.filter(Boolean).slice(0, 5).forEach((s, k) => { walk(s, `${-20 - k * 4},-30`).catch(() => null); }); // so the log grows
      for (const end = Date.now() + 120_000; Date.now() < end && newest() === before;) await sleep(500);
      const now = newest(); got.checkpoint = { before, now, mb: now ? mb(Number(execFileSync('du', ['-sb', join(at, now)], { encoding: 'utf8' }).split('\t')[0])) : null, folderMb: mb(Number(execFileSync('du', ['-sb', at], { encoding: 'utf8' }).split('\t')[0])), tickMaxMs: (await health())?.ticks.max_us / 1000 };
      got.restored = await startAgain();
      got.states = [...read(wlog).matchAll(/^worldd: started at tick \d+ state [0-9a-f]+$/gm)].map((m) => m[0].slice(8)).slice(-2);
      const look = await souls[0].seat.cli('look'); got.look = { ok: look.ok !== false, at: look.at ?? null };
      got.undo = await act('undo');
      got.hillAgain = await act('land', 'hill', '--at', '170,60', '--radius', '30', '--height', '8');
      return got;
    });
    note('memoryAtEndMb', Object.fromEntries(Object.entries(programs(world.pid)).map(([k, pid]) => [k, [rss(pid), peak(pid)]])));
    // The world's public history: a bundle for each busy minute, the newest written again every few seconds.
    if (o.history) await tried('history', async () => {
      // `under`'s files whose path has `what`: when written, bytes, path.
      const list = (under, what) => execFileSync('find', ['-L', under, '-type', 'f', '-path', what, '-printf', '%T@ %s %P\\n'], { encoding: 'utf8', maxBuffer: 1 << 28 }).split('\n').filter(Boolean).map((l) => { const [t, n, ...f] = l.split(' '); return { t: Number(t), n: Number(n), f: f.join(' ') }; });
      const sum = (l) => mb(l.reduce((n, x) => n + x.n, 0)), store = list(join(dir, 'w/store'), '*/bundles/*').filter((x) => !x.f.endsWith('/index')), minutes = {};
      for (const x of store) (minutes[/\/(\d{20})(?:-|$)/.exec(x.f)?.[1] ?? '?'] ??= []).push(x);
      const busiest = Object.entries(minutes).map(([m, l]) => [m, l.length, sum(l)]).sort((x, y) => y[2] - x[2]).slice(0, 4), all = list(join(dir, 'w/store'), '*');
      const got = { storeMb: sum(all), bundles: store.length, bundlesMb: sum(store), minutes: Object.keys(minutes).length, busiest, groundFiles: all.filter((x) => /\/history\/f\//.test(x.f)).length, groundMb: sum(all.filter((x) => /\/history\/f\//.test(x.f))), publicMb: sum(list(join(dir, 'w/world/history'), '*')),
        said: [...read(wlog).matchAll(/^.*(?:history|archive|commit-parts|bodies-parts).*$/gmi)].map((m) => m[0].slice(0, 700)).slice(-60), threads: execFileSync('ps', ['-L', '-o', 'time=,comm=', '-p', String(p.worldd)], { encoding: 'utf8' }).split('\n').filter(Boolean).sort().slice(-12) };
      // The last finished minute with something in it, read as a page reads it (history-worker.ts).
      const at = join(dir, 'w/world/history'), last = list(at, '*/bundles/*').filter((x) => /\/\d{20}(?:-|$)/.test(x.f)).sort((x, y) => (x.f < y.f ? 1 : -1)), starts = [...new Set(last.map((x) => /\/(\d{20})/.exec(x.f)[1]))], one = last.find((x) => x.f.includes(starts[1] ?? starts[0]));
      if (one) {
        const t0 = Date.now(), raw = inflateRawSync(readFileSync(join(at, one.f)), { maxOutputLength: 2 ** 31 }), t1 = Date.now(), pkg = process.env.V2_REPLICA_PKG, r = await import(join(pkg, 'replica.js')); r.initSync({ module: readFileSync(join(pkg, 'replica_bg.wasm')) });
        const t2 = Date.now(), from = BigInt(/\/(\d{20})/.exec(one.f)[1]);
        try { const out = r.historyTimeline(readFileSync(join(at, 'header')), raw, createHash('sha256').update(raw).digest(), from, from + 60_000_000n); got.lookedBack = { file: one.f, storedMb: mb(one.n), rawMb: mb(raw.length), outMb: mb(out.length), inflateMs: t1 - t0, readMs: Date.now() - t2 }; } catch (e) { got.lookedBack = { file: one.f, storedMb: mb(one.n), rawMb: mb(raw.length), failed: String(e).slice(0, 300) }; }
      }
      return got;
    });
    note('wholeBuilds', [...read(wlog).matchAll(/^.*(?:ground-whole|whole).*$/gm)].map((m) => m[0]).slice(-12));
  } catch (e) { note('failed', String(e.stack ?? e).slice(0, 1500)); } finally {
    await god?.quit().catch(() => null);
    for (let i = 0; i < souls.length; i += 10) await Promise.all(souls.slice(i, i + 10).filter(Boolean).map((s) => s.seat.stop()));
    if (world) await stopWorld(world);
    for (const l of ['worldd', 'gatewayd', 'seed', 'origin']) { const t = read(join(dir, `w/logs/${l}.log`)); if (t) writeFileSync(join(out, `${l}.log`), t.slice(-1_000_000)); }
    rmSync(dir, { recursive: true, force: true });
  }
  return row;
}

async function main(argv) {
  const opt = (k, d) => { const i = argv.indexOf(`--${k}`); return i >= 0 ? argv[i + 1] : d; }, list = (k, d) => String(opt(k, d)).split(',').filter(Boolean);
  if (process.platform !== 'linux') throw new Error('Linux only: it reads /proc');
  const o = { history: argv.includes('--history'), ground: opt('ground', 'flat'), rest: Number(opt('rest', 60)), walk: Number(opt('walk', 120)), souls: Number(opt('souls', 20)), out: resolve(opt('out', join(REPO, '.local/large/out'))), work: resolve(opt('work', existsSync('/dev/shm') ? '/dev/shm' : tmpdir())) };
  mkdirSync(o.out, { recursive: true });
  for (let repeat = 1; repeat <= Number(opt('repeats', 1)); repeat++) for (const size of list('sizes', '1200,4000,8000').map(Number)) for (const layout of list('layouts', 'camp,far')) for (const arm of list('arms', 'even')) appendFileSync(join(o.out, 'rows.jsonl'), JSON.stringify(await measure({ size, layout, arm, repeat }, o)) + '\n');
  return 0;
}

if (isMain(import.meta.url)) process.exit(await main(process.argv.slice(2)));
