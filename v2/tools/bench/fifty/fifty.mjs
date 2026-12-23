#!/usr/bin/env node
// #8108: fifty Soul clients on one world. Every Soul is the released client itself (v2/client/release.json): its own
// home, paired by the ordinary `pair` and its owner's approval, its own background process with its own copy of the
// world, and one client command per thing it does. Its mind is a script (mind.mjs), never a model. The world is
// Eden, seeded and served by v2/tools/dev/run.sh on loopback, with one loose joist per pair and a few more chess tables.
//
//   node v2/tools/bench/fifty/fifty.mjs --souls 10,25,50 [--arms even,uneven] [--repeats 2] [--seconds 600] [--seed fifty]
//        [--viewers 100] [--world-cpus 8-15] [--client-cpus 16-31,40-47] [--viewer-cpus 4-7] [--profile-client]
//        [--work <short folder>] [--out <folder>] [--plan]
//
//   --plan            prints each arm's schedule in one line and starts nothing
//   --world-cpus ...  Linux: where the world's programs, the Souls' clients (and this script) and the stream's readers run
//   --profile-client  one Soul's background process is profiled for 30 s in the window's second half (client.cpuprofile)
//   --work            worlds and homes, removed after each arm (default /dev/shm on Linux, else the temp folder)
//
// V2_BIN, V2_REPLICA_PKG and V2_WEB name prebuilt parts as run.sh reads them. A world is loopback only and is new for each
// arm. Never point this at a served world: it has no way to.
import { execFileSync, spawn } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../../tools/lib/is-main.mjs';
import { exportFacts, mapFor, startWorld, stopWorld } from '../../../../tools/playtest/arena/new-engine/world.mjs';
import { REPLICA_PKG, pairSeat, seatClient } from '../../../../tools/playtest/arena/new-engine/seat.mjs';
import { pinnedClient } from '../../../../tools/lib/pinned-client.mjs';
import { act, plan } from './mind.mjs';
import { summary, table } from './report.mjs';

const HERE = dirname(fileURLToPath(import.meta.url)), REPO = resolve(HERE, '../../../..'), TEMPLATE = 'worlds/templates/eden-2026.json';
const LINUX = process.platform === 'linux';
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));

/** A hundred one-word names, none a part of another. */
export const nameOf = (i) => ['Al', 'Bo', 'Ca', 'Du', 'El', 'Fi', 'Go', 'Ha', 'Iv', 'Jo'][i % 10] + ['mar', 'nel', 'ris', 'ton', 'vey', 'lin', 'dra', 'kos', 'wen', 'bix'][Math.floor(i / 10) % 10];

/** Eden's commons and its south lawn, in metres: open mown ground, west of it is a pond. */
const LAWN = { x: [-27, 27], z: [-28, 86] };
/** `count` points in metres on that ground, those nearest its first corner's centre first, `apart` m from each other
 *  and half that from every solid thing. */
export function clearSpots(facts, count, { from = [0, 0], apart = 4 } = {}) {
  const solid = facts.things.filter((t) => t.world).flatMap((t) => {
    const [x, , z, yaw] = t.world, a = ((yaw ?? 0) / 1000) * (Math.PI / 180), scale = (t.scale_ppm ?? 1e6) / 1e6;
    const parts = t.solids?.length ? t.solids : t.shape ? [] : [[0, 0, 500, 500]]; // land has a shape and may have no solid part
    // the yaw's sense is not read: a part stands clear on either side
    return parts.flatMap(([px, pz, hx, hz]) => [a, -a].map((y) => ({ x: (x + scale * (px * Math.cos(y) + pz * Math.sin(y))) / 1000, z: (z + scale * (pz * Math.cos(y) - px * Math.sin(y))) / 1000, r: (scale * Math.hypot(hx, hz)) / 1000 })));
  });
  const all = [];
  for (let x = LAWN.x[0]; x <= LAWN.x[1]; x += apart) for (let z = LAWN.z[0]; z <= LAWN.z[1]; z += apart) all.push([x, z]);
  return all.sort((p, q) => Math.hypot(p[0] - from[0], p[1] - from[1]) - Math.hypot(q[0] - from[0], q[1] - from[1]) || p[0] - q[0] || p[1] - q[1])
    .filter(([x, z]) => Math.hypot(x, z) > 3 && solid.every((s) => Math.hypot(s.x - x, s.z - z) > s.r + apart / 2)).slice(0, count);
}

/** Eden's facts with one loose joist per pair and a chess table for every ten Souls. → the pairs' loads */
export function furnish(facts, n) {
  const ref = 'fifty-joist@1', loads = [];
  facts.kinds.push({ ref, hash: Buffer.from('souls/bench/fifty-joist').toString('hex').padEnd(64, '0').slice(0, 64), name: 'mars:two_by_four', form: 'point' });
  const spots = clearSpots(facts, Math.floor(n / 2) + Math.ceil(n / 10));
  if (spots.length < Math.floor(n / 2) + Math.ceil(n / 10)) throw new Error(`only ${spots.length} clear places for the loads and tables of ${n} Souls`);
  const put = (id, thing, [x, z], name) => facts.things.push({ ...thing, id, parent: null, pose: [x * 1000, 0, z * 1000, 0], world: [x * 1000, 0, z * 1000, 0], scale_ppm: 1_000_000, name });
  for (let p = 0; p < Math.floor(n / 2) && spots.length; p++) {
    const at = spots.shift(), name = `joist ${nameOf(p).toLowerCase()}`;
    put(`e_fifty_joist_${p}`, { def: ref, ref, slots: [] }, at, name);
    loads.push({ name, at, trips: 0 });
  }
  const chess = facts.things.find((t) => t.name === 'commons-chess-table');
  for (let k = 0; chess && k < Math.ceil(n / 10) && spots.length; k++) put(`e_fifty_chess_${k}`, structuredClone(chess), spots.shift(), `chess table ${k + 1}`);
  return loads;
}

// ---- what the machine says of a process (Linux; elsewhere only what the client and the world say of themselves) ----
const CLK = LINUX ? Number(execFileSync('getconf', ['CLK_TCK'], { encoding: 'utf8' })) || 100 : 100;
const read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } };
const statOf = (pid, at = `/proc/${pid}/stat`) => { const s = read(at), f = s.slice(s.lastIndexOf(')') + 2).split(' '); return s ? { name: s.slice(s.indexOf('(') + 1, s.lastIndexOf(')')), ppid: +f[1], cpuS: (+f[11] + +f[12]) / CLK, childS: (+f[13] + +f[14]) / CLK } : null; };
const rssMb = (pid) => Number(/^VmRSS:\s+(\d+)/m.exec(read(`/proc/${pid}/status`))?.[1] ?? 0) / 1024;
const threadsOf = (pid) => { const o = {}; try { for (const t of readdirSync(`/proc/${pid}/task`)) { const s = statOf(0, `/proc/${pid}/task/${t}/stat`); if (s) o[s.name] = (o[s.name] ?? 0) + s.cpuS; } } catch { /* gone */ } return o; };
/** The programs run.sh started, by name (its own children; a program's children count with it). */
function worldPrograms(runSh) {
  const all = readdirSync('/proc').filter((p) => /^\d+$/.test(p)).map((p) => ({ pid: +p, ppid: statOf(p)?.ppid })), out = {};
  const under = (pid) => [pid, ...all.filter((p) => p.ppid === pid).flatMap((p) => under(p.pid))];
  for (const { pid } of all.filter((p) => p.ppid === runSh)) {
    const cmd = read(`/proc/${pid}/cmdline`).split('\0'), name = /origin\.mjs/.test(cmd.join(' ')) ? 'origin' : (cmd[0] ?? '').split('/').at(-1);
    if (['worldd', 'gatewayd', 'directoryd', 'origin', 'caddy'].includes(name)) out[name] = under(pid);
  }
  return out;
}
const cpuList = (list) => new Set(String(list).split(',').flatMap((r) => { const [a, b = a] = r.split('-').map(Number); return Array.from({ length: b - a + 1 }, (_, i) => a + i); }));
/** Busy seconds so far of the CPUs in `set`. */
const busyOf = (set) => read('/proc/stat').split('\n').map((l) => /^cpu(\d+) (.*)/.exec(l)).filter((m) => m && set.has(+m[1])).reduce((s, m) => { const f = m[2].split(' ').map(Number); return s + (f[0] + f[1] + f[2] + f[5] + f[6]) / CLK; }, 0);
/** Bytes each client's connection to `port` has received, by pid. */
function bytesIn(port) {
  const out = {};
  try {
    const lines = execFileSync('ss', ['-tinpH', 'dport', '=', `:${port}`], { encoding: 'utf8', maxBuffer: 1 << 26 }).split('\n');
    lines.forEach((l, i) => { const pid = /pid=(\d+)/.exec(l)?.[1], got = /bytes_received:(\d+)/.exec(lines[i + 1] ?? '')?.[1]; if (pid && got) out[pid] = (out[pid] ?? 0) + Number(got); });
  } catch { /* no ss */ }
  return out;
}

/** 30 s of one Node process's profile through its inspector (SIGUSR1 opens it; loopback). → the profile */
async function profileOf(pid, ms = 30_000) {
  process.kill(pid, 'SIGUSR1');
  let url = null;
  for (let i = 0; i < 50 && !url; i++) { await sleep(200); url = await fetch('http://127.0.0.1:9229/json/list').then((r) => r.json()).then((l) => l[0]?.webSocketDebuggerUrl, () => null); }
  if (!url) throw new Error('the process opened no inspector');
  const ws = new WebSocket(url), waits = new Map(); let n = 0;
  await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = () => no(new Error('inspector closed')); });
  ws.onmessage = (m) => { const a = JSON.parse(m.data); waits.get(a.id)?.(a.result); };
  const send = (method, params = {}) => new Promise((ok) => { waits.set(++n, ok); ws.send(JSON.stringify({ id: n, method, params })); });
  await send('Profiler.enable'); await send('Profiler.setSamplingInterval', { interval: 1000 }); await send('Profiler.start');
  await sleep(ms);
  const { profile } = await send('Profiler.stop');
  ws.close();
  return profile;
}

/** One arm: a new world and `n` new homes, the window, the report. Everything it started is stopped and removed. */
async function runArm(a, o) {
  const dir = join(o.work, `fifty-${process.pid}-${a.n}${a.arm[0]}${a.repeat}`), out = join(o.out, `${a.n}-${a.arm}-${a.repeat}`);
  rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true }); mkdirSync(out, { recursive: true });
  const p = plan({ arm: a.arm, n: a.n, seconds: o.seconds, seed: `${o.seed}|${a.repeat}` });
  const facts = JSON.parse(readFileSync(o.facts, 'utf8')), loads = furnish(facts, a.n), log = (m) => console.log(`${new Date().toISOString()} ${a.n} ${a.arm} ${a.repeat}: ${m}`);
  writeFileSync(join(dir, 'facts.json'), JSON.stringify(facts));
  const { request } = await (await pinnedClient()).module('daemon/client.mjs'), { runtimeOf } = await (await pinnedClient()).module('home/home.mjs');
  let world = null, readers = null, sampler = null;
  const souls = [], commands = [], turns = [], samples = [];
  try {
    world = await startWorld({ template: TEMPLATE, facts: join(dir, 'facts.json'), dir: join(dir, 'w'), log: join(out, 'run.log') });
    if (LINUX && o.worldCpus) for (const pid of Object.values(worldPrograms(world.pid)).flat()) execFileSync('taskset', ['-acp', o.worldCpus, String(pid)], { stdio: 'ignore' });
    log(`world up in ${Math.round(world.bootMs / 1000)} s`);
    // paired as people pair: each its own home, its owner's approval, its name
    for (let i = 0; i < a.n; i += 5) await Promise.all(Array.from({ length: Math.min(5, a.n - i) }, async (_, k) => {
      const name = nameOf(i + k), seat = await pairSeat({ world, dir: join(dir, 'h'), label: name.toLowerCase(), name });
      const s = { i: i + k, name, seat, busy: false, here: false, receipts: new Map(), restarts: 0, status: null, statusAtStart: null, load: loads[Math.floor((i + k) / 2)] ?? null };
      s.ask = (req, ms = 20_000) => request(runtimeOf(seat.home, seat.soul).socket, req, ms);
      s.cli = async (...words) => {
        const at = Date.now(), answer = await seat.cli(...words.map(String));
        const c = { i: s.i, at, ms: Date.now() - at, op: words[0], words: words.slice(0, 2).join(' '), ok: answer.ok !== false && answer.phase !== 'refused', code: answer.code ?? (answer.raw !== undefined ? 'no-answer' : null), sequence: answer.sequence ?? null, ...(answer.raw !== undefined ? { raw: answer.raw.slice(-200) } : {}) };
        if (!c.ok) c.said = JSON.stringify({ why: answer.why, note: answer.note, next: answer.next, detail: answer.detail }).slice(0, 600); // what the Soul was told
        commands.push(c); appendFileSync(join(out, 'commands.jsonl'), JSON.stringify(c) + '\n');
        return answer;
      };
      souls[s.i] = s;
    }));
    log('paired');
    // a Soul whose client only went and came back still has its body there: it looks first, and joins if it has none
    const joinWorld = async (s, back = false) => { const j = back ? await s.cli('look') : { ok: false }; s.here = j.ok !== false || (await s.cli('act', 'life:join', '--wait')).ok !== false; s.pid = (await s.ask({ op: 'status' }).catch(() => null))?.pid ?? null; };
    const early = p.souls.filter((x) => x.arrive === 0).map((x) => souls[x.i]);
    for (let i = 0; i < early.length; i += 5) await Promise.all(early.slice(i, i + 5).map((s) => joinWorld(s)));
    log(`${early.length} joined`);
    await sleep(15_000);

    // every intent's receipt, read from the client that holds it, until it has ended
    const collect = async (s) => {
      const st = await s.ask({ op: 'status' }).catch(() => null);
      if (!st?.ok) return;
      s.status = st; s.pid = st.pid;
      for (let q = Math.max(1, st.sequence - 190); q <= st.sequence; q++) {
        if (s.receipts.get(q)?.ended) continue;
        const r = (await s.ask({ op: 'receipt', sequence: q, quiet: true }).catch(() => null))?.receipt;
        if (!r) { if (!s.receipts.has(q)) s.receipts.set(q, { q, missing: true }); continue; }
        const last = r.answers.at(-1), ended = last !== undefined && last.answer !== 'accepted';
        s.receipts.set(q, { q, verb: r.verbs?.[0] ?? null, sent: Date.parse(r.sentAt), first: r.answers[0] ? Date.parse(r.answers[0].at) : null, answer: last?.answer ?? null, reason: last?.reason ?? null, end: ended ? Date.parse(last.at) : null, expected: r.answers.find((x) => x.expected_by)?.expected_by ?? null, ended });
      }
    };
    const programs = LINUX ? worldPrograms(world.pid) : {}, worldSet = cpuList(o.worldCpus ?? '0');
    const cpuOf = (pids) => pids.reduce((t, pid) => t + (statOf(pid)?.cpuS ?? 0), 0);
    const sample = () => {
      let h = null; try { h = JSON.parse(read(join(dir, 'w/world/health.json'))); } catch { /* being written */ }
      const row = { t: Date.now(), h };
      if (LINUX) Object.assign(row, { load: read('/proc/loadavg').split(' ').slice(0, 3).map(Number), busy: busyOf(worldSet), commandsCpuS: statOf(process.pid)?.childS, harnessCpuS: statOf(process.pid)?.cpuS,
        programs: Object.fromEntries(Object.entries(programs).map(([k, pids]) => [k, { cpuS: cpuOf(pids), mb: Math.round(pids.reduce((m, x) => m + rssMb(x), 0)) }])),
        threads: { worldd: threadsOf(programs.worldd?.[0]), gatewayd: threadsOf(programs.gatewayd?.[0]) },
        clients: souls.filter((s) => s.pid).map((s) => ({ i: s.i, pid: s.pid, cpuS: statOf(s.pid)?.cpuS ?? null, mb: Math.round(rssMb(s.pid)) })) });
      samples.push(row); appendFileSync(join(out, 'samples.jsonl'), JSON.stringify(row) + '\n');
    };

    await Promise.all(souls.map(collect));
    for (const s of souls) s.statusAtStart = s.status;
    const start = join(dir, 'start.txt');
    if (o.viewers) {
      const stream = JSON.parse(readFileSync(join(dir, 'w/world/views/world.json'), 'utf8')).stream.replace(/^\/|\/$/g, '');
      const args = [join(REPO, 'v2/tools/bench/stage2a/viewers.mjs'), `${world.base}/`, `s/w/dev/${stream}/`, REPLICA_PKG, String(o.viewers), a.arm, String(o.seconds), start, out];
      readers = LINUX && o.viewerCpus ? spawn('taskset', ['-c', o.viewerCpus, process.execPath, ...args], { stdio: 'inherit' }) : spawn(process.execPath, args, { stdio: 'inherit' });
      await sleep(5000);
    }
    const t0 = Date.now(), end = t0 + o.seconds * 1000, until = (s) => sleep(t0 + s * 1000 - Date.now());
    writeFileSync(start, `${t0 / 1000}\n`);
    const gatewayPort = new URL(world.gateway).port, bytes0 = LINUX ? bytesIn(gatewayPort) : {};
    sample();
    sampler = setInterval(sample, 2000);
    let collecting = true;
    const collector = (async () => { while (collecting) { await sleep(30_000); if (collecting) await Promise.all(souls.filter((s) => s.here).map(collect)); } })();
    // the minds: each Soul's turns in their order, each at its time or as soon as the one before has ended
    const mind = async (x) => {
      const s = souls[x.i], partner = souls[x.i % 2 ? x.i - 1 : x.i + 1] ?? null;
      if (x.arrive > 0) { await until(x.arrive); await joinWorld(s); }
      let gone = false;
      for (const turn of x.acts) {
        if (x.away && !gone && turn.at >= x.away[0]) {
          gone = true;
          await until(x.away[0]); while (s.busy) await sleep(500);
          await collect(s); s.here = false; await s.cli('quit'); s.pid = null;
          await until(x.away[1]);
          const back = Date.now(); await joinWorld(s, true); s.backMs = Date.now() - back; s.restarts++;
        }
        await until(turn.at);
        const due = t0 + turn.at * 1000, row = { i: x.i, at: turn.at, kind: turn.kind, party: turn.party ?? false, lateMs: Date.now() - due };
        if (Date.now() > end) row.did = 'window-over';
        else if (s.busy || (turn.kind === 'carry' && (!partner?.here || partner.busy))) row.did = 'busy';
        else {
          const took = Date.now(), holds = turn.kind === 'carry' || turn.kind === 'table';
          if (holds) s.busy = true;
          try { Object.assign(row, await act(turn, { cli: s.cli, self: s, partner: turn.kind === 'carry' ? partner : null, load: s.load, nap: sleep })); }
          catch (e) { row.did = 'threw'; row.error = String(e.message).slice(0, 200); }
          finally { if (holds) s.busy = false; }
          row.ms = Date.now() - took;
        }
        turns.push(row);
      }
    };
    const minds = Promise.all(p.souls.map(mind));
    let profiled = null;
    if (o.profileClient) profiled = until(o.seconds / 2 + 60).then(() => profileOf(early[0].pid)).then((v) => writeFileSync(join(out, 'client.cpuprofile'), JSON.stringify(v)), (e) => log(`no client profile: ${e.message}`));
    await until(o.seconds);
    sample();
    const bytes1 = LINUX ? bytesIn(gatewayPort) : {};
    clearInterval(sampler); sampler = null; collecting = false;
    await Promise.race([Promise.all([minds, profiled]), sleep(150_000)]);
    await collector;
    await sleep(15_000); // the last acts' first answers
    await Promise.all(souls.map(collect));
    if (readers) { readers.kill('SIGTERM'); await Promise.race([new Promise((r) => readers.once('exit', r)), sleep(10_000)]); readers = null; }
    const report = summary({ arm: a, options: { seconds: o.seconds, viewers: o.viewers, worldCpus: o.worldCpus, clientCpus: o.clientCpus, viewerCpus: o.viewerCpus }, plan: p.summary, window: [t0, end], collectedAt: Date.now(), partyAt: t0 + p.partyAt * 1000, turns, commands, samples,
      souls: souls.map((s) => ({ i: s.i, receipts: [...s.receipts.values()], start: s.statusAtStart, status: s.status, restarts: s.restarts, backMs: s.backMs ?? null, bytes: s.pid && bytes1[s.pid] ? bytes1[s.pid] - (bytes0[s.pid] ?? 0) : null })),
      viewers: existsSync(join(out, 'viewers.json')) ? JSON.parse(readFileSync(join(out, 'viewers.json'), 'utf8')) : null });
    writeFileSync(join(out, 'report.json'), JSON.stringify(report, null, 1));
    writeFileSync(join(out, 'receipts.jsonl'), souls.flatMap((s) => [...s.receipts.values()].map((r) => JSON.stringify({ i: s.i, ...r }))).join('\n') + '\n');
    writeFileSync(join(out, 'turns.jsonl'), turns.map((t) => JSON.stringify(t)).join('\n') + '\n');
    return report;
  } finally {
    clearInterval(sampler);
    readers?.kill('SIGTERM');
    for (let i = 0; i < souls.length; i += 10) await Promise.all(souls.slice(i, i + 10).filter(Boolean).map((s) => s.seat.stop()));
    if (world) { await stopWorld(world); for (const l of ['worldd', 'gatewayd', 'directoryd', 'origin']) { const t = read(join(dir, `w/logs/${l}.log`)); if (t) writeFileSync(join(out, `${l}.log`), t.slice(-2_000_000)); } }
    rmSync(dir, { recursive: true, force: true });
  }
}

async function main(argv) {
  const opt = (k, d) => { const i = argv.indexOf(`--${k}`); return i >= 0 ? argv[i + 1] : d; }, list = (k, d) => String(opt(k, d)).split(',').filter(Boolean);
  const o = { souls: list('souls', '10,25,50').map(Number), arms: list('arms', 'even,uneven'), repeats: Number(opt('repeats', 2)), seconds: Number(opt('seconds', 600)), seed: opt('seed', 'fifty'), viewers: Number(opt('viewers', 100)),
    worldCpus: opt('world-cpus', null), clientCpus: opt('client-cpus', null), viewerCpus: opt('viewer-cpus', null), profileClient: argv.includes('--profile-client'),
    work: resolve(opt('work', existsSync('/dev/shm') ? '/dev/shm' : tmpdir())), out: resolve(opt('out', join(REPO, '.local/fifty', new Date().toISOString().replace(/[:.]/g, '-')))) };
  if (o.souls.some((n) => !(n >= 2 && n <= 100))) throw new Error('--souls: 2 to 100');
  const arms = []; for (let r = 1; r <= o.repeats; r++) for (const n of o.souls) for (const arm of o.arms) arms.push({ n, arm, repeat: r });
  if (argv.includes('--plan')) { for (const a of arms) { const { summary: s } = plan({ ...a, seconds: o.seconds, seed: `${o.seed}|${a.repeat}` }); console.log(`${a.n} ${a.arm} ${a.repeat}: ${s.acts} turns, ${s.meanPerS}/s, largest one-second burst ${s.maxBurst1s}, busiest tenth ${s.topTenthShare}, ${s.arrivals.n} arrive during it`); } return 0; }
  mkdirSync(o.out, { recursive: true });
  if (LINUX && o.clientCpus) execFileSync('taskset', ['-acp', o.clientCpus, String(process.pid)], { stdio: 'ignore' });
  await seatClient();
  o.facts = exportFacts(TEMPLATE, join(o.out, 'eden.facts.json'), mapFor(TEMPLATE));
  const reports = [];
  for (const a of arms) {
    try { reports.push(await runArm(a, o)); } catch (e) { console.log(`${a.n} ${a.arm} ${a.repeat}: failed: ${e.stack}`); reports.push({ arm: a, error: String(e.message).slice(0, 300) }); }
    writeFileSync(join(o.out, 'reports.json'), JSON.stringify(reports, null, 1)); writeFileSync(join(o.out, 'table.md'), table(reports));
    console.log(table(reports.slice(-1)));
  }
  return reports.some((r) => r.error) ? 1 : 0;
}

if (isMain(import.meta.url)) process.exit(await main(process.argv.slice(2)));
