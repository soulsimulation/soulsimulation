// carry.mjs <eden|small> [label]: one pair lifts, carries, sets down, lifts again and one lets go, on Eden or on Eden's things within 45 m; a third
// Soul, no part of it, waves all the while. Ticks, the bodies phase and the third Soul's wait. Run from the checkout's root.
import { readFileSync, writeFileSync, mkdirSync, rmSync } from 'node:fs';
const R = process.cwd(), im = (p) => import(`${R}/${p}`), size = process.argv[2] ?? 'eden';
const { exportFacts, mapFor, startWorld, stopWorld } = await im('tools/playtest/arena/new-engine/world.mjs');
const { pairSeat, seatClient } = await im('tools/playtest/arena/new-engine/seat.mjs');
const { pinnedClient } = await im('tools/lib/pinned-client.mjs');
const { furnish, nameOf } = await im('v2/tools/bench/fifty/fifty.mjs');
const { request } = await (await pinnedClient()).module('daemon/client.mjs'), { runtimeOf } = await (await pinnedClient()).module('home/home.mjs');
const T = 'worlds/templates/eden-2026.json', dir = `/dev/shm/g8108-carry-${process.pid}`; mkdirSync(dir, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)); let world; const seats = [];
const health = () => { try { return JSON.parse(readFileSync(`${dir}/w/world/health.json`, 'utf8')); } catch { return null; } };
try {
  await seatClient(); const f = JSON.parse(readFileSync(exportFacts(T, `${dir}/f.json`, mapFor(T)), 'utf8'));
  if (size === 'small') { const near = (t) => t.shape || t.worldShape || Math.hypot(t.world[0], t.world[2]) < 45_000; const by = new Map(f.things.map((t) => [t.id, t])), ok = (t) => near(t) && (!t.parent || (by.has(t.parent) && ok(by.get(t.parent)))); const keep = new Set(f.things.filter(ok).map((t) => t.id)); f.things = f.things.filter((t) => keep.has(t.id)); f.doors = f.doors.filter((d) => Object.values(d).every((v) => typeof v !== 'string' || !by.has(v) || keep.has(v)) && !JSON.stringify(d).match(/e_[0-9a-f]{8}/g)?.some((x) => by.has(x) && !keep.has(x))); if (f.bake) f.bake.things = f.things.length; }
  const loads = furnish(f, 4); writeFileSync(`${dir}/facts.json`, JSON.stringify(f)); console.log(`${process.argv[3] ?? ''} ${size}: ${f.things.length} things`);
  world = await startWorld({ template: T, facts: `${dir}/facts.json`, dir: `${dir}/w`, log: `${dir}/run.log` });
  for (let i = 0; i < 3; i++) seats.push(await pairSeat({ world, dir: `${dir}/h`, label: nameOf(i).toLowerCase(), name: nameOf(i) }));
  const [a, b, c] = seats;
  await Promise.all(seats.map((s) => s.cli('act', 'life:join', '--wait'))); await sleep(8000);
  const waits = []; let on = true; const c1 = (req) => request(runtimeOf(c.home, c.soul).socket, req, 20_000);
  const waving = (async () => { while (on) { const t = Date.now(), r = await c.cli('act', 'wave'); waits.push({ t, q: r.sequence }); await sleep(Math.max(0, 1000 - (Date.now() - t))); } })();
  let last = health(), from = Date.now(); const rows = [];
  const mark = async (what, ms = 2100) => { await sleep(ms); const h = health(), n = h.ticks.count - last.ticks.count, p = (k) => (h.phases[k].mean_us * h.phases[k].count - last.phases[k].mean_us * last.phases[k].count) / Math.max(1, n) / 1000; rows.push({ what, from, to: Date.now(), n, over: h.over_budget - last.over_budget, bodies: p('bodies'), commit: p('commit'), record: p('record'), worst: h.ticks.max_us > last.ticks.max_us ? h.ticks.max_us / 1000 : null }); last = h; from = Date.now(); };
  const say = async (s, ...w) => { const t = Date.now(), r = await s.cli(...w); if (r.ok === false) console.log(`${w.join(' ')} -> ${JSON.stringify(r).slice(0, 300)}`); return { ...r, ms: Date.now() - t }; };
  await mark('nobody carries', 6000);
  const id = (await a.cli('find', loads[0].name, '--limit', '1')).found[0].id;
  for (let round = 1; round <= 2; round++) {
    await Promise.all([say(a, 'carry', 'grip', id, 'front'), say(b, 'carry', 'grip', id, 'back')]);
    const c1 = (await say(a, 'carry', 'offer', nameOf(1))).crew, crew = (await say(b, 'carry', 'accept')).crew ?? c1; await mark(`${round}: gripped, crewed`);
    await say(a, 'carry', 'lift', crew, id); await mark(`${round}: the lift`);
    await say(a, 'carry', 'to', crew, `${loads[0].at[0]},${loads[0].at[1] + (round === 1 ? 3 : 0)}`); await mark(`${round}: carried 3 m`);
    if (round === 1) { await say(a, 'carry', 'set-down', crew); await mark('1: set down'); await Promise.all([say(a, 'carry', 'leave', crew), say(b, 'carry', 'leave', crew)]); await mark('1: both let go'); }
    else { await say(b, 'carry', 'leave', crew); await mark('2: one lets go while it is held', 20_000); await say(a, 'carry', 'leave', crew); await mark('2: after', 6000); }
  }
  on = false; await waving; await sleep(3000);
  for (const w of waits) { const r = (await c1({ op: 'receipt', sequence: w.q, quiet: true }).catch(() => null))?.receipt; w.first = r?.answers[0] ? Date.parse(r.answers[0].at) - Date.parse(r.sentAt) : null; w.sent = r ? Date.parse(r.sentAt) : w.t; }
  for (const r of rows) { const w = waits.filter((x) => x.sent >= r.from && x.sent < r.to).map((x) => x.first ?? 1e9).sort((x, y) => x - y); console.log(`| ${r.what} | ${(r.n / ((r.to - r.from) / 1000)).toFixed(1)} ticks/s | ${r.over} of ${r.n} over budget | bodies ${r.bodies.toFixed(1)} ms | commit ${r.commit.toFixed(1)} | ${r.worst ? `new longest tick ${Math.round(r.worst)} ms` : ''} | third Soul's wave: ${w.length}, median ${w[w.length >> 1] ?? '-'} ms, most ${w.at(-1) ?? '-'} ms |`); }
  console.log(`load ${readFileSync('/proc/loadavg', 'utf8').trim()}`);
} catch (e) { console.log(e.stack); } finally {
  for (const s of seats) await s.stop(); if (world) { console.log(readFileSync(`${dir}/w/logs/worldd.log`, 'utf8').split('\n').filter((l) => /worldd: (carry|ticking)|again after/.test(l)).slice(0, 30).join('\n')); await stopWorld(world); } rmSync(dir, { recursive: true, force: true });
}
process.exit(0);
