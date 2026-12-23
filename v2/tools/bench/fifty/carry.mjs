// carry.mjs <eden|small> [label] [pairs] [others]: pairs lift, carry, set down, lift again and one of each lets go, all at once, on Eden or on Eden's
// things within 45 m; one Soul, no part of it, waves all the while; `others` more walk about the first load and pick things up and put them down.
// Ticks, the bodies phase and the waving Soul's wait. Run from the checkout's root.
import { readFileSync, writeFileSync, mkdirSync, rmSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const R = process.cwd(), im = (p) => import(`${R}/${p}`), size = process.argv[2] ?? 'eden', PAIRS = Number(process.argv[4] ?? 1), OTHERS = Number(process.argv[5] ?? 0);
const { exportFacts, mapFor, startWorld, stopWorld } = await im('tools/playtest/arena/new-engine/world.mjs');
const { pairSeat, seatClient } = await im('tools/playtest/arena/new-engine/seat.mjs');
const { pinnedClient } = await im('tools/lib/pinned-client.mjs');
const { furnish, nameOf } = await im('v2/tools/bench/fifty/fifty.mjs');
const { request } = await (await pinnedClient()).module('daemon/client.mjs'), { runtimeOf } = await (await pinnedClient()).module('home/home.mjs');
const T = 'worlds/templates/eden-2026.json', dir = `/dev/shm/g8108-carry-${process.pid}`; mkdirSync(dir, { recursive: true });
const read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } }, all = () => readdirSync('/proc').filter((p) => /^\d+$/.test(p)).map((p) => { const t = read(`/proc/${p}/stat`); return { pid: +p, ppid: +t.slice(t.lastIndexOf(')') + 2).split(' ')[1] }; });
const under = (pid, l = all()) => [pid, ...l.filter((p) => p.ppid === pid).flatMap((p) => under(p.pid, l))], comm = (p) => read(`/proc/${p}/comm`).trim();
/** How long, ms, the threads of `pids` have stood ready with no processor to run on. */
const waited = (pids) => pids.flatMap((p) => { try { return readdirSync(`/proc/${p}/task`).map((t) => Number(read(`/proc/${p}/task/${t}/schedstat`).split(' ')[1] ?? 0)); } catch { return []; } }).reduce((x, y) => x + y, 0) / 1e6;
const lag = { most: 0, at: performance.now() }; setInterval(() => { const n = performance.now(); lag.most = Math.max(lag.most, n - lag.at - 10); lag.at = n; }, 10).unref();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)); let world; const seats = [];
const health = () => { try { return JSON.parse(readFileSync(`${dir}/w/world/health.json`, 'utf8')); } catch { return null; } };
try {
  await seatClient(); const f = JSON.parse(readFileSync(exportFacts(T, `${dir}/f.json`, mapFor(T)), 'utf8'));
  if (size === 'small') { const near = (t) => t.shape || t.worldShape || Math.hypot(t.world[0], t.world[2]) < 45_000; const by = new Map(f.things.map((t) => [t.id, t])), ok = (t) => near(t) && (!t.parent || (by.has(t.parent) && ok(by.get(t.parent)))); const keep = new Set(f.things.filter(ok).map((t) => t.id)); f.things = f.things.filter((t) => keep.has(t.id)); f.doors = f.doors.filter((d) => Object.values(d).every((v) => typeof v !== 'string' || !by.has(v) || keep.has(v)) && !JSON.stringify(d).match(/e_[0-9a-f]{8}/g)?.some((x) => by.has(x) && !keep.has(x))); if (f.bake) f.bake.things = f.things.length; }
  const loads = furnish(f, Math.max(4, PAIRS * 2));
  if (OTHERS) { f.kinds.push({ ref: 'carry-stone@1', hash: Buffer.from('souls/bench/carry-stone').toString('hex').padEnd(64, '0').slice(0, 64), name: 'eden:driftwood_piece', form: 'point' }); for (let k = 0; k < OTHERS; k++) { const [x, z] = [loads[0].at[0] - 3 - k, loads[0].at[1] + 1.5]; f.things.push({ def: 'carry-stone@1', ref: 'carry-stone@1', slots: [], id: `e_carry_stone_${k}`, parent: null, pose: [x * 1000, 0, z * 1000, 0], world: [x * 1000, 0, z * 1000, 0], scale_ppm: 1_000_000, name: `carry stone ${k}` }); } }
  writeFileSync(`${dir}/facts.json`, JSON.stringify(f)); console.log(`${process.argv[3] ?? ''} ${size}: ${f.things.length} things, ${PAIRS} pairs, ${OTHERS} others; cores ${readFileSync('/proc/self/status', 'utf8').match(/Cpus_allowed_list:\s*(.*)/)?.[1]}; load ${readFileSync('/proc/loadavg', 'utf8').trim()}`);
  world = await startWorld({ template: T, facts: `${dir}/facts.json`, dir: `${dir}/w`, log: `${dir}/run.log` });
  if (process.env.WORLD_CPUS) for (const p of under(world.pid)) try { execFileSync('taskset', ['-acp', process.env.WORLD_CPUS, String(p)], { stdio: 'ignore' }); } catch { /* gone */ }
  const COUNT = PAIRS * 2 + 1 + OTHERS;
  for (let i = 0; i < COUNT; i++) seats.push(await pairSeat({ world, dir: `${dir}/h`, label: nameOf(i).toLowerCase(), name: nameOf(i) }));
  const pairs = Array.from({ length: PAIRS }, (_, p) => ({ a: seats[p * 2], b: seats[p * 2 + 1], bn: nameOf(p * 2 + 1), load: loads[p] })), c = seats[PAIRS * 2];
  await Promise.all(seats.map((s) => s.cli('act', 'life:join', '--wait'))); await sleep(8000);
  const waits = []; let on = true; const c1 = (req) => request(runtimeOf(c.home, c.soul).socket, req, 20_000);
  const waving = (async () => { while (on) { const t = Date.now(), r = await c.cli('act', 'wave'); waits.push({ t, q: r.sequence }); await sleep(Math.max(0, 1000 - (Date.now() - t))); } })();
  const worldPids = under(world.pid), clientPid = all().map((p) => p.pid).filter((p) => read(`/proc/${p}/environ`).includes(c.home) || read(`/proc/${p}/cmdline`).includes(c.home));
  console.log(`the waving Soul's processes: ${clientPid.map((p) => `${p} ${comm(p)}`).join(', ')}; the world's on ${process.env.WORLD_CPUS ?? 'the same cores'}`);
  const by = () => ({ world: waited(worldPids.filter((p) => comm(p) === 'worldd')), gate: waited(worldPids.filter((p) => comm(p) === 'gatewayd')), client: waited(clientPid) }); let q0 = by();
  let last = health(), from = Date.now(); const rows = [];
  const mark = async (what, ms = 2100) => { await sleep(ms); const h = health(), n = h.ticks.count - last.ticks.count, p = (k) => (h.phases[k].mean_us * h.phases[k].count - last.phases[k].mean_us * last.phases[k].count) / Math.max(1, n) / 1000; rows.push({ what, from, to: Date.now(), n, over: h.over_budget - last.over_budget, bodies: p('bodies'), commit: p('commit'), record: p('record'), all: (h.ticks.mean_us * h.ticks.count - last.ticks.mean_us * last.ticks.count) / 1000, worst: h.ticks.max_us > last.ticks.max_us ? h.ticks.max_us / 1000 : null }); const q1 = by(); rows.at(-1).q = Object.fromEntries(Object.keys(q1).map((k) => [k, Math.round(q1[k] - q0[k])])); rows.at(-1).lag = Math.round(lag.most); lag.most = 0; q0 = q1; last = h; from = Date.now(); };
  const say = async (s, ...w) => { const t = Date.now(), r = await s.cli(...w); if (r.ok === false) console.log(`${w.join(' ')} -> ${JSON.stringify({ code: r.code, detail: r.detail, answers: r.receipt?.answers }).slice(0, 900)}`); return { ...r, ms: Date.now() - t }; };
  const h0 = health(); console.log(`since the start: longest tick ${(h0.ticks.max_us / 1000).toFixed(0)} ms, ${h0.over_budget} over budget`);
  const others = seats.slice(PAIRS * 2 + 1).map(async (o, k) => {
    const stone = (await o.cli('find', `carry stone ${k}`, '--limit', '1')).found?.[0]?.id, near = loads[0].at; let n = 0, held = 0;
    while (on) { n++; await o.cli('act', `walk:${(near[0] - 2.5 - (n % 3)).toFixed(1)},${(near[1] + 1 + k + (n % 2)).toFixed(1)}`, '--wait'); if (stone) { const r = await o.cli('act', 'pick_up', stone, '--wait'); if (r.ok !== false && !/refus/.test(JSON.stringify(r))) held++; else if (n < 3) console.log(`pick up -> ${JSON.stringify(r).slice(0, 220)}`); await sleep(400); await o.cli('set-down', stone, 'here'); } await sleep(300); }
    return `${n} rounds, ${held} picked up`; });
  await mark('nobody carries', 6000);
  const each = (f) => Promise.all(pairs.map(f));
  await each(async (p) => { p.id = (await p.a.cli('find', p.load.name, '--limit', '1')).found[0].id; });
  for (let round = 1; round <= 2; round++) {
    await each(async (p) => {
      await Promise.all([say(p.a, 'carry', 'grip', p.id, 'front'), say(p.b, 'carry', 'grip', p.id, 'back')]);
      const c1 = (await say(p.a, 'carry', 'offer', p.bn)).crew; for (let t = 0; t < 8; t++) { const r = await p.b.cli('carry', 'accept'); p.crew = r.crew ?? c1; if (r.ok !== false) break; if (t === 7) console.log(`carry accept -> ${JSON.stringify(r).slice(0, 200)}`); await sleep(500); } });
    await mark(`${round}: gripped, crewed`);
    await each((p) => say(p.a, 'carry', 'lift', p.crew, p.id)); await mark(`${round}: the lift`);
    await each((p) => say(p.a, 'carry', 'to', p.crew, `${p.load.at[0]},${p.load.at[1] + (round === 1 ? 3 : 0)}`)); await mark(`${round}: carried 3 m`);
    if (round === 1) { await each((p) => say(p.a, 'carry', 'set-down', p.crew)); await mark('1: set down'); await each((p) => Promise.all([say(p.a, 'carry', 'leave', p.crew), say(p.b, 'carry', 'leave', p.crew)])); await mark('1: both let go'); }
    else { await each((p) => say(p.b, 'carry', 'leave', p.crew)); await mark('2: one lets go while it is held', 20_000); await each((p) => say(p.a, 'carry', 'leave', p.crew)); await mark('2: after', 6000); }
  }
  on = false; await waving; console.log((await Promise.all(others)).join('; ')); await sleep(3000);
  for (const w of waits) { const r = (await c1({ op: 'receipt', sequence: w.q, quiet: true }).catch(() => null))?.receipt; w.first = r?.answers[0] ? Date.parse(r.answers[0].at) - Date.parse(r.sentAt) : null; w.sent = r ? Date.parse(r.sentAt) : w.t; if (w.first > 200) console.log(`a wait of ${w.first} ms: asked ${w.t}, sent ${w.sent}, answers ${JSON.stringify(r.answers.map((a) => [Date.parse(a.at) - w.sent, a.status ?? a.kind ?? a.phase, a.tick ?? a.at_tick ?? null])).slice(0, 300)}`); }
  for (const r of rows) { const w = waits.filter((x) => x.sent >= r.from && x.sent < r.to).map((x) => x.first ?? 1e9).sort((x, y) => x - y); console.log(`| ${r.what} | ${(r.n / ((r.to - r.from) / 1000)).toFixed(1)} ticks/s | ${r.over} of ${r.n} over budget | all its ticks ${r.all.toFixed(0)} ms, so none over ${(r.over ? r.all - 50 * (r.over - 1) : 50).toFixed(0)} | bodies ${r.bodies.toFixed(1)} ms | commit ${r.commit.toFixed(1)} | ${r.worst ? `new longest tick ${Math.round(r.worst)} ms` : ''} | third Soul's wave: ${w.length}, median ${w[w.length >> 1] ?? '-'} ms, most ${w.at(-1) ?? '-'} ms | waited for a processor: world ${r.q.world}, gateway ${r.q.gate}, that client ${r.q.client} ms; this script's longest hold-up ${r.lag} ms |`); }
  console.log(`load ${readFileSync('/proc/loadavg', 'utf8').trim()}`);
} catch (e) { console.log(e.stack); } finally {
  for (const s of seats) await s.stop(); if (world) { console.log(readFileSync(`${dir}/w/logs/worldd.log`, 'utf8').split('\n').filter((l) => /worldd: (carry|ticking)|again after|listening/.test(l)).slice(0, 30).join('\n')); if (process.env.KEEP) writeFileSync(process.env.KEEP, readFileSync(`${dir}/w/logs/worldd.log`)); console.log(`slow ticks and readings: ${process.env.KEEP ?? 'not kept'}`); await stopWorld(world); } rmSync(dir, { recursive: true, force: true });
}
process.exit(0);
