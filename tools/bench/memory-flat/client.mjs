// One real client on one world: its size, idle, from pairing on; its heap at the end.
//   node size.mjs --out d --template <json|small> --client <src folder> --minutes 10 --bin d --pkg d [--snap yes]
import { execFileSync, spawn } from 'node:child_process';
import { appendFileSync, mkdirSync, openSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
const a = Object.fromEntries(process.argv.slice(2).join(' ').split('--').filter(Boolean).map((x) => { const [k, ...v] = x.trim().split(' '); return [k, v.join(' ')]; }));
const out = resolve(a.out), src = a.client === 'pinned' ? (await (await import(join(process.cwd(), 'tools/lib/pinned-client.mjs'))).pinnedClient()).src : resolve(a.client), bin = resolve(a.bin), pkg = resolve(a.pkg), R = process.cwd();
mkdirSync(out, { recursive: true });
process.env.SOUL_CLIENT_SRC = src; process.env.HOME = join(out, 'home'); mkdirSync(process.env.HOME, { recursive: true });
process.env.V2_BIN = bin; process.env.SOULS_HOME = join(out, 'souls');
const { startWorld, stopWorld } = await import(join(R, 'tools/playtest/arena/new-engine/world.mjs'));
const { pairSeat } = await import(join(R, 'tools/playtest/arena/new-engine/seat.mjs'));
const say = (s) => console.log(new Date().toISOString().slice(11, 19), s);
const world = await startWorld({ template: a.template === 'small' ? null : a.template, dir: join(out, 'world'), env: { V2_BIN: bin } });
say(`world up ${world.bootMs} ms`);
let daemon = null;
// The process's own memory by what maps it: the C heap ([heap] and the allocator's 64 MB arenas), and the rest unnamed.
const kinds = (pid) => { const out = { cheap: 0, arenas: 0, nArenas: 0, other: 0 }; let what = 'other'; for (const l of readFileSync(`/proc/${pid}/smaps`, 'utf8').split('\n')) { const h = /^([0-9a-f]+)-([0-9a-f]+) \S+ \S+ \S+ (\d+)\s*(.*)$/.exec(l); if (h) { const size = parseInt(h[2], 16) - parseInt(h[1], 16); what = h[4] === '[heap]' ? 'cheap' : h[3] === '0' && h[4] === '' && parseInt(h[1], 16) % 67108864 === 0 && size < 67108864 ? 'arenas' : h[3] === '0' && h[4] === '' ? 'other' : 'files'; if (what === 'arenas') out.nArenas++; } else if (l.startsWith('Private_Dirty:')) out[what] = (out[what] ?? 0) + Number(/\d+/.exec(l)[0]) / 1024; } for (const k of Object.keys(out)) out[k] = Math.round(out[k]); return out; };
const pss = (pid) => { const t = readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8'); const g = (k) => (Number(new RegExp(`^${k}:\\s+(\\d+)`, 'm').exec(t)?.[1] ?? 0) / 1024).toFixed(1); return { pss: g('Pss'), rss: g('Rss'), anon: g('Pss_Anon') }; };
try {
  const seat = await pairSeat({ world, dir: join(out, 'seats'), label: 'one', pkg });
  await seat.cli('quit');
  // the daemon started by hand, so that it takes the snapshot's signal; its own arguments are the client's
  const start = () => { const fd = openSync(join(out, 'daemon.log'), 'a'); daemon = spawn(process.execPath, ['--heapsnapshot-signal=SIGUSR2', `--diagnostic-dir=${out}`, ...(a.node ? a.node.split(',').map((f) => `--${f}`) : []), join(src, 'daemon/daemon.mjs'), '--home', seat.home, '--soul', seat.soul, '--pkg', pkg], { stdio: ['ignore', fd, fd], env: { PATH: process.env.PATH, HOME: process.env.HOME, ...(a.env ? Object.fromEntries(a.env.split(',').map((e) => e.split('='))) : {}) } }); };
  start(); const t0 = Date.now();
  const read = async (what) => { const s = await seat.cli('status'); const mb = (n) => n == null ? null : +(n / 1048576).toFixed(1); const row = { s: Math.round((Date.now() - t0) / 1000), what, ...pss(daemon.pid), heap: mb(s.heapBytes), total: mb(s.heapTotalBytes), external: mb(s.externalBytes), buffers: mb(s.buffersBytes), wasm: mb(s.wasmBytes), ...kinds(daemon.pid), connected: s.connected }; appendFileSync(join(out, 'size.jsonl'), JSON.stringify(row) + '\n'); say(JSON.stringify(row)); return s; };
  for (let i = 0; i < 10; i++) { try { say(`raw ${(Date.now() - t0) / 1000} s ${JSON.stringify(pss(daemon.pid))}`); } catch { /* */ } await sleep(500); }
  const s = await read('paired'); say(Object.keys(s).join(' '));
  const j = await seat.join(); say(`joined ${JSON.stringify(j).slice(0, 120)}`);
  const until = Date.now() + Number(a.minutes) * 60_000; let k = 0;
  while (Date.now() < until) { await read('idle'); await sleep(k++ < 6 ? 10_000 : 60_000); }
  await read('end');
  if (a.snap === 'yes') { process.kill(daemon.pid, 'SIGUSR2'); await sleep(20_000); await read('after snapshot'); say(readdirSync(out).filter((f) => f.startsWith('Heap')).join(' ')); }
  await seat.cli('quit'); 
} catch (e) { say(`failed ${e.stack}`); } finally { await stopWorld(world); try { daemon?.kill('SIGTERM'); } catch { /* gone */ } process.exit(0); }
