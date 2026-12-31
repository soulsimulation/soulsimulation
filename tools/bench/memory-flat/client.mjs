// What one real Soul client costs in memory (#8107): the same Soul on the same world played by each client named in turn,
// each started as it starts itself, its size read once a minute.
//   node client.mjs --out d --bin d --pkg d --template <json|small> --clients <src>[,<src>...] [--minutes 6]
//        [--busy <n>]    n scripted Souls in the world, and this one looks, finds, walks and speaks every 15 s
//        [--node <v8 flag>,...] [--env K=V,...] [--snap yes] [--restart <minute>]    started by hand with these, a heap snapshot at the end
// A client is a soul checkout's src folder, or `pinned`, the release the worlds serve.
import { execFileSync, spawn } from 'node:child_process';
import { appendFileSync, mkdirSync, openSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
const a = Object.fromEntries(process.argv.slice(2).join(' ').split('--').filter(Boolean).map((x) => { const [k, ...v] = x.trim().split(' '); return [k, v.join(' ')]; }));
const out = resolve(a.out), bin = resolve(a.bin), pkg = resolve(a.pkg), R = process.cwd(), busy = Number(a.busy ?? 0);
const srcs = []; for (const c of (a.clients ?? a.client).split(',')) srcs.push(c === 'pinned' ? (await (await import(join(R, 'tools/lib/pinned-client.mjs'))).pinnedClient()).src : resolve(c));
mkdirSync(out, { recursive: true });
process.env.SOUL_CLIENT_SRC = srcs[0]; process.env.HOME = join(out, 'home'); mkdirSync(process.env.HOME, { recursive: true });
process.env.V2_BIN = bin; process.env.SOULS_HOME = join(out, 'souls');
const { startWorld, stopWorld } = await import(join(R, 'tools/playtest/arena/new-engine/world.mjs'));
const { pairSeat, lastJson } = await import(join(R, 'tools/playtest/arena/new-engine/seat.mjs'));
const say = (s) => console.log(new Date().toISOString().slice(11, 19), s);
const world = await startWorld({ template: a.template === 'small' ? null : a.template, dir: join(out, 'world'), env: { V2_BIN: bin } });
say(`world up ${world.bootMs} ms`);
let driver = null, driving = busy > 0, hand = null;
const drive = async () => {
  execFileSync(process.execPath, [join(R, 'v2/tools/ops/test-soul'), 'pair', world.world, String(busy), '--directory', world.directory, '--out', join(out, 'souls.tokens')], { stdio: 'ignore', timeout: 300_000 });
  for (let k = 0; driving; k++) {
    const d = join(out, `d${k}`); mkdirSync(d, { recursive: true });
    execFileSync(process.execPath, [join(R, 'v2/tools/measure/driver/loads.mjs'), `mix-${busy}-uneven-gene42`, '--agents', String(busy), '--seconds', '600', '--seed', String(k + 1), '--out', join(d, 'schedule.txt')], { stdio: 'ignore' });
    const fd = openSync(join(d, 'driver.out'), 'a');
    driver = spawn(join(bin, 'driver'), ['--schedule', join(d, 'schedule.txt'), '--dir', d, '--tokens', join(out, 'souls.tokens'), '--remote', world.gateway, '--speech', '--reconnect'], { stdio: ['ignore', fd, fd] });
    say(`driver ${k}: exit ${await new Promise((ok) => { driver.on('exit', (c, s) => ok(c ?? s)); driver.on('error', (e) => ok(e.message)); })} ${readFileSync(join(d, 'driver.out'), 'utf8').split('\n').find((l) => /^Acts/.test(l))?.slice(0, 120) ?? ''}`);
    await sleep(5000);
  }
};
// The process's own memory by what maps it: the C heap ([heap] and the allocator's 64 MB arenas), and the rest unnamed.
const kinds = (pid) => { const out = { cheap: 0, arenas: 0, nArenas: 0, other: 0 }; let what = 'other'; for (const l of readFileSync(`/proc/${pid}/smaps`, 'utf8').split('\n')) { const h = /^([0-9a-f]+)-([0-9a-f]+) \S+ \S+ \S+ (\d+)\s*(.*)$/.exec(l); if (h) { const size = parseInt(h[2], 16) - parseInt(h[1], 16); what = h[4] === '[heap]' ? 'cheap' : h[3] === '0' && h[4] === '' && parseInt(h[1], 16) % 67108864 === 0 && size < 67108864 ? 'arenas' : h[3] === '0' && h[4] === '' ? 'other' : 'files'; if (what === 'arenas') out.nArenas++; } else if (l.startsWith('Private_Dirty:')) out[what] = (out[what] ?? 0) + Number(/\d+/.exec(l)[0]) / 1024; } for (const k of Object.keys(out)) out[k] = Math.round(out[k]); return out; };
const pss = (pid) => { const t = readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8'); const g = (k) => (Number(new RegExp(`^${k}:\\s+(\\d+)`, 'm').exec(t)?.[1] ?? 0) / 1024); return { pss: (g('Pss') + g('SwapPss')).toFixed(1), swap: g('SwapPss').toFixed(1), rss: g('Rss').toFixed(1), anon: g('Pss_Anon').toFixed(1) }; };
const cpu = (pid) => { const f = readFileSync(`/proc/${pid}/stat`, 'utf8').split(') ')[1].split(' '); return (Number(f[11]) + Number(f[12])) / 100; };
try {
  const seat = await pairSeat({ world, dir: join(out, 'seats'), label: 'one', pkg });
  await seat.cli('quit');
  if (busy) drive().catch((e) => say(`driver: ${e.message}`));
  for (const [turn, src] of srcs.entries()) {
    const env = { PATH: process.env.PATH, HOME: process.env.HOME, SOULS_HOME: seat.home, SOULS_REPLICA_PKG: pkg, BRAIN_MODE: 'fake' };
    const cli = (...words) => new Promise((ok) => { const p = spawn(process.execPath, [join(src, 'cli/souls.mjs'), ...words, '--soul', seat.soul], { cwd: seat.folder, env, stdio: ['ignore', 'pipe', 'pipe'] }); let o = ''; p.stdout.on('data', (d) => { o += d; }); p.stderr.on('data', (d) => { o += d; }); p.on('close', () => ok(lastJson(o) ?? { ok: false, raw: o.slice(-300) })); });
    let pid;
    if (a.node || a.env || a.snap) {   // by hand, so that it takes the snapshot's signal; its own arguments are the client's
      const fd = openSync(join(out, 'daemon.log'), 'a');
      hand = spawn(process.execPath, ['--heapsnapshot-signal=SIGUSR2', `--diagnostic-dir=${out}`, ...(a.node ? a.node.split(',').map((f) => `--${f}`) : []), join(src, 'daemon/daemon.mjs'), '--home', seat.home, '--soul', seat.soul, '--pkg', pkg], { stdio: ['ignore', fd, fd], env: { PATH: process.env.PATH, HOME: process.env.HOME, ...(a.env ? Object.fromEntries(a.env.split(',').map((e) => e.split('='))) : {}) } });
      pid = hand.pid;
    } else pid = (await import(`${join(src, 'daemon/client.mjs')}`)).start(seat.home, seat.soul, pkg);
    const t0 = Date.now(); let peak = 0, near = null, acts = 0;
    const watch = setInterval(() => { try { peak = Math.max(peak, Number(pss(pid).pss)); } catch { /* starting */ } }, 500);
    const read = async (what) => { const s = await cli('status'), mb = (n) => (n == null ? null : +(n / 1048576).toFixed(1)); const row = { turn, client: src.split('/').slice(-2, -1)[0], s: Math.round((Date.now() - t0) / 1000), what, ...pss(pid), peak: Math.round(peak), cpu: cpu(pid), heap: mb(s.heapBytes), total: mb(s.heapTotalBytes), external: mb(s.externalBytes), buffers: mb(s.buffersBytes), wasm: mb(s.wasmBytes), ...kinds(pid), connected: s.connected, acts, entries: s.entries, drops: s.drops }; appendFileSync(join(out, 'size.jsonl'), JSON.stringify(row) + '\n'); say(JSON.stringify(row)); };
    for (const until = Date.now() + 60_000; Date.now() < until;) { const s = await cli('status'); if (s.connected) { pid = s.pid ?? pid; break; } await sleep(500); } // the one that answers: two started at once leave one
    await read('paired');
    if (!turn) say(`joined ${JSON.stringify(await cli('act', 'life:join', '--wait')).slice(0, 120)}`);
    let k = 0, at = 0, restart = Number(a.restart ?? 0) * 60_000;
    while (Date.now() - t0 < Number(a.minutes ?? 6) * 60_000) {
      if (Date.now() >= at) { at = Date.now() + 60_000; await read('at'); }
      if (restart && Date.now() - t0 >= restart) { restart = 0; say('world restart'); process.kill(world.pid, 'SIGUSR1'); }
      if (busy) { const w = [['look'], ['find', ['bench', 'tree', 'lamp', 'table'][k % 4]], ['act', near ? `walk:${near}` : 'wave'], ['say', `Line ${k}.`], ['pending']][k++ % 5]; const r = await cli(...w); acts++; if (r.found?.length) near = r.found[k % r.found.length].id ?? near; }
      await sleep(busy ? 15_000 : 5000);
    }
    await read('end');
    if (a.snap === 'yes') { process.kill(pid, 'SIGUSR2'); await sleep(20_000); await read('after snapshot'); }
    clearInterval(watch); await cli('quit'); await sleep(3000);
  }
} catch (e) { say(`failed ${e.stack}`); } finally { driving = false; try { driver?.kill('SIGTERM'); } catch { /* gone */ } try { hand?.kill('SIGTERM'); } catch { /* gone */ } await stopWorld(world); process.exit(0); }
