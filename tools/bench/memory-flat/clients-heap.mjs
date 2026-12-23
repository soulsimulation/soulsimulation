// Trial for #8107, never merged. Some real Soul clients among scripted Souls in one Eden, each client's V8 figures and what
// maps its memory read every 5 s. Linux, fake minds, loopback.
//   node clients-heap.mjs --out d --bin d --pkg d --busy 50 --minutes 20 --arms 'name=<soul src>[;flag,flag][;gc=180,1190][;quiet]' ...
import { execFileSync, spawn } from 'node:child_process';
import { appendFileSync, mkdirSync, openSync, readFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { parseArgs } from 'node:util';
const { values: a } = parseArgs({ options: { out: { type: 'string' }, bin: { type: 'string' }, pkg: { type: 'string' }, busy: { type: 'string', default: '50' }, minutes: { type: 'string', default: '20' }, template: { type: 'string', default: 'worlds/templates/eden-2026.json' }, arm: { type: 'string', multiple: true } } });
const out = resolve(a.out), bin = resolve(a.bin), pkg = resolve(a.pkg), R = process.cwd(), busy = Number(a.busy), minutes = Number(a.minutes);
const arms = a.arm.map((x) => { const [head, ...more] = x.split(';'), [name, src] = head.split('='); return { name, src: resolve(src), gc: more.find((m) => m.startsWith('gc='))?.slice(3) ?? '', quiet: more.includes('quiet'), flags: more.filter((m) => m.startsWith('--')) }; });
mkdirSync(out, { recursive: true });
Object.assign(process.env, { SOUL_CLIENT_SRC: arms[0].src, HOME: join(out, 'home'), V2_BIN: bin, SOULS_HOME: join(out, 'souls'), BRAIN_MODE: 'fake' }); mkdirSync(process.env.HOME, { recursive: true });
const { startWorld, stopWorld } = await import(join(R, 'tools/playtest/arena/new-engine/world.mjs')), { pairSeat, lastJson } = await import(join(R, 'tools/playtest/arena/new-engine/seat.mjs'));
const say = (s) => console.log(new Date().toISOString().slice(11, 19), s);
const world = await startWorld({ template: a.template, dir: join(out, 'world'), env: { V2_BIN: bin } });
say(`world up ${world.bootMs} ms`);
let driver = null, driving = busy > 0;
const kids = [];
const drive = async () => {
  for (let k = 0; driving; k++) {
    const d = join(out, `d${k}`); mkdirSync(d, { recursive: true });
    execFileSync(process.execPath, [join(R, 'v2/tools/driver/loads.mjs'), `mix-${busy}-uneven-gene42`, '--agents', String(busy), '--seconds', '600', '--seed', String(k + 1), '--out', join(d, 'schedule.txt')], { stdio: 'ignore' });
    const fd = openSync(join(d, 'driver.out'), 'a');
    driver = spawn(join(bin, 'driver'), ['--schedule', join(d, 'schedule.txt'), '--dir', d, '--tokens', join(out, 'souls.tokens'), '--remote', world.gateway, '--speech', '--reconnect'], { stdio: ['ignore', fd, fd] });
    say(`driver ${k}: exit ${await new Promise((ok) => { driver.on('exit', (c, s) => ok(c ?? s)); driver.on('error', (e) => ok(e.message)); })} ${readFileSync(join(d, 'driver.out'), 'utf8').split('\n').find((l) => /^Acts/.test(l))?.slice(0, 160) ?? ''}`);
    await sleep(3000);
  }
};
// What maps a process's memory, MB private and dirty: [heap], the allocator's other arenas, unnamed (V8's heap, buffers, WASM), files.
const kinds = (pid) => { const o = { cheap: 0, arenas: 0, other: 0, files: 0, swap: 0 }; let what = 'other'; for (const l of readFileSync(`/proc/${pid}/smaps`, 'utf8').split('\n')) { const h = /^([0-9a-f]+)-([0-9a-f]+) \S+ \S+ \S+ (\d+)\s*(.*)$/.exec(l); if (h) { const size = parseInt(h[2], 16) - parseInt(h[1], 16), none = h[3] === '0' && h[4] === ''; what = h[4] === '[heap]' ? 'cheap' : none && parseInt(h[1], 16) % 67108864 === 0 && size < 67108864 ? 'arenas' : none ? 'other' : 'files'; } else if (l.startsWith('Private_Dirty:')) o[what] += Number(/\d+/.exec(l)[0]) / 1024; else if (l.startsWith('Swap:')) o.swap += Number(/\d+/.exec(l)[0]) / 1024; } for (const k of Object.keys(o)) o[k] = Math.round(o[k] * 10) / 10; return o; };
const put = (o) => appendFileSync(join(out, 'maps.jsonl'), `${JSON.stringify({ at: Date.now(), ...o })}\n`);
let ending = false;
try {
  if (busy) execFileSync(process.execPath, [join(R, 'v2/tools/ops/test-soul'), 'pair', world.world, String(busy), '--directory', world.directory, '--out', join(out, 'souls.tokens')], { stdio: 'ignore', timeout: 300_000 });
  for (const arm of arms) { arm.seat = await pairSeat({ world, dir: join(out, 'seats'), label: arm.name, pkg }); await arm.seat.cli('quit'); }
  if (busy) drive().catch((e) => say(`driver: ${e.message}`));
  await sleep(20_000);
  for (const arm of arms) {
    const { seat, src } = arm, env = { PATH: process.env.PATH, HOME: process.env.HOME, SOULS_HOME: seat.home, SOULS_REPLICA_PKG: pkg, BRAIN_MODE: 'fake' };
    arm.cli = (...words) => new Promise((ok) => { const p = spawn(process.execPath, [join(src, 'cli/souls.mjs'), ...words, '--soul', seat.soul], { cwd: seat.folder, env, stdio: ['ignore', 'pipe', 'pipe'] }); let o = ''; p.stdout.on('data', (d) => { o += d; }); p.stderr.on('data', (d) => { o += d; }); p.on('close', () => ok(lastJson(o) ?? { ok: false, raw: o.slice(-300) })); });
    const fd = openSync(join(out, `daemon-${arm.name}.log`), 'a');
    // as the client starts itself (client.mjs launch), with the gauge and this arm's flags
    arm.p = spawn(process.execPath, [`--import=${join(R, 'tools/bench/memory-flat/client-gauge.mjs')}`, ...arm.flags, join(src, 'daemon/daemon.mjs'), '--home', seat.home, '--soul', seat.soul, '--pkg', pkg], { stdio: ['ignore', fd, fd], env: { PATH: process.env.PATH, MALLOC_ARENA_MAX: '1', GAUGE_OUT: join(out, `gauge-${arm.name}.jsonl`), GAUGE_GC: arm.gc } });
    kids.push(arm.p); arm.p.on('exit', (c, s) => { if (!ending) say(`${arm.name} ENDED ${c ?? s}`); });
  }
  for (const arm of arms) {
    for (const until = Date.now() + 90_000; Date.now() < until;) { const s = await arm.cli('status'); if (s.connected) { if (s.pid !== arm.p.pid) say(`${arm.name}: another process answers (${s.pid}, not ${arm.p.pid})`); break; } await sleep(500); }
    say(`${arm.name} pid ${arm.p.pid} ${arm.flags.join(' ')} joined ${JSON.stringify(await arm.cli('act', 'life:join', '--wait')).slice(0, 140)}`);
  }
  const t0 = Date.now();
  const maps = setInterval(() => { for (const arm of arms) { try { put({ arm: arm.name, s: Math.round((Date.now() - t0) / 1000), load: loadavg()[0], ...kinds(arm.p.pid) }); } catch { /* gone */ } } }, 10_000);
  await Promise.all(arms.map(async (arm, i) => {
    let k = 0, near = null, acts = 0, refused = 0, at = 0;
    await sleep(i * 2500);
    while (Date.now() - t0 < minutes * 60_000) {
      if (Date.now() >= at) { at = Date.now() + 60_000; const s = await arm.cli('status'), mb = (n) => (n == null ? null : Math.round(n / 104857.6) / 10); put({ arm: arm.name, status: true, s: Math.round((Date.now() - t0) / 1000), wasm: mb(s.wasmBytes), rss: mb(s.rssBytes), heap: mb(s.heapBytes), external: mb(s.externalBytes), entries: s.entries, drops: s.drops, connected: s.connected, acts, refused }); }
      if (!arm.quiet) { const w = [['look'], ['find', ['bench', 'tree', 'lamp', 'table'][(k >> 2) % 4]], ['act', near ? `walk:${near}` : 'wave'], ['say', `Line ${k}.`], ['pending']][k++ % 5], r = await arm.cli(...w); acts++; if (r.ok === false) refused++; if (r.found?.length) near = r.found[k % r.found.length].id ?? near; }
      await sleep(12_500);
    }
    say(`${arm.name} acts ${acts} refused ${refused}`);
  }));
  driving = false; try { driver?.kill('SIGTERM'); } catch { /* gone */ }
  say('load ended'); await sleep(90_000);   // does the size fall once the world is still?
  clearInterval(maps);
} catch (e) { say(`failed ${e.stack}`); process.exitCode = 1; } finally {
  ending = true; driving = false; try { driver?.kill('SIGTERM'); } catch { /* gone */ }
  for (const p of kids) { try { p.kill('SIGTERM'); } catch { /* gone */ } }
  await stopWorld(world); say('done'); process.exit();
}
