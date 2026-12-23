// owed.mjs <pairs> [label]: `pairs` crews on a copy of Eden hold a load each, the first across a pen's only way out with a Soul inside, and
// all their clients are killed at once. From carry.mjs of the fifty-client bench. Run from the checkout's root.
import { readFileSync, writeFileSync, mkdirSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const R = process.cwd(), im = (p) => import(`${R}/${p}`), P = Number(process.argv[2] ?? 4);
const { exportFacts, mapFor, startWorld, stopWorld } = await im('tools/playtest/arena/new-engine/world.mjs');
const { pairSeat, seatClient } = await im('tools/playtest/arena/new-engine/seat.mjs');
const { furnish, clearSpots, nameOf } = await im('v2/tools/bench/fifty/fifty.mjs');
const T = 'worlds/templates/eden-2026.json', dir = `/dev/shm/c9369-owed-${process.pid}`; mkdirSync(dir, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)); let world; const seats = [];
const health = () => { try { return JSON.parse(readFileSync(`${dir}/w/world/health.json`, 'utf8')); } catch { return null; } };
try {
  await seatClient(); const f = JSON.parse(readFileSync(exportFacts(T, `${dir}/f.json`, mapFor(T)), 'utf8'));
  const loads = furnish(f, 2), ref = 'fifty-joist@1', spots = clearSpots(f, P, { apart: 9 }); loads.length = 0;
  f.things = f.things.filter((t) => !String(t.id).startsWith('e_fifty_'));
  const put = (id, [x, z], solids) => f.things.push({ id, def: ref, ref, parent: null, slots: [], pose: [Math.round(x * 1000), 0, Math.round(z * 1000), 0], world: [Math.round(x * 1000), 0, Math.round(z * 1000), 0], scale_ppm: 1_000_000, name: id.replace(/^e_/, '').replaceAll('_', ' '), solids: [[0, 0, ...solids, 5, 0]] });
  spots.forEach((at, i) => { put(`e_owed_load_${i}`, at, [915, 19, 0, 0, 600]); loads.push({ name: `owed load ${i}`, at }); });
  const [px, pz] = [spots[0][0], spots[0][1] + 2.5];
  put('e_owed_wall_w', [px - 1, pz + 1.5], [50, 1050, 0, 0, 2000]); put('e_owed_wall_e', [px + 1, pz + 1.5], [50, 1050, 0, 0, 2000]); put('e_owed_wall_n', [px, pz + 2.6], [1050, 50, 0, 0, 2000]);
  writeFileSync(`${dir}/facts.json`, JSON.stringify(f)); console.log(`${process.argv[3] ?? ''}: ${f.things.length} things, ${P} loads, pen at ${px},${pz}`);
  world = await startWorld({ template: T, facts: `${dir}/facts.json`, dir: `${dir}/w`, log: `${dir}/run.log`, env: { WORLDD_GONE_AFTER_MS: '3000' } });
  for (let i = 0; i < 2 * P + 1; i++) seats.push(await pairSeat({ world, dir: `${dir}/h`, label: nameOf(i).toLowerCase(), name: nameOf(i) }));
  await Promise.all(seats.map((s) => s.cli('act', 'life:join', '--wait'))); await sleep(8000);
  const say = async (s, ...w) => { const r = await s.cli(...w); console.log(`${s.label} ${w.join(' ')} -> ${JSON.stringify(r).slice(0, 220)}`); return r; };
  let last = health(); const mark = async (what) => { await sleep(2100); const h = health(), n = h.ticks.count - last.ticks.count; console.log(`MARK ${what}: ${n} ticks, over ${h.over_budget - last.over_budget}, max_us ${h.ticks.max_us}${h.ticks.max_us > last.ticks.max_us ? ' new' : ''}, owed_maps ${JSON.stringify(h.owed_maps ?? null)}, edit_check ${JSON.stringify(h.edit_check ?? null).slice(0, 400)}`); last = h; };
  const inside = seats[2 * P]; await say(inside, 'act', `walk:${px},${pz - 1}`, '--wait'); await say(inside, 'act', `walk:${px},${pz + 1.5}`, '--wait');
  await Promise.all(loads.map(async (l, i) => {
    const a = seats[2 * i], b = seats[2 * i + 1], id = (await a.cli('find', l.name, '--limit', '1')).found[0].id;
    await Promise.all([say(a, 'carry', 'grip', id, 'front'), say(b, 'carry', 'grip', id, 'back')]);
    const c1 = (await say(a, 'carry', 'offer', nameOf(2 * i + 1))).crew, crew = (await say(b, 'carry', 'accept')).crew ?? c1;
    await say(a, 'carry', 'lift', crew, id); await say(a, 'carry', 'to', crew, `${l.at[0]},${l.at[1] + 2.5}`);
  }));
  await sleep(6000); await mark('all held');
  const pids = execFileSync('ps', ['-eo', 'pid=,args='], { encoding: 'utf8', maxBuffer: 1 << 26 }).split('\n').filter((l) => l.includes(`${dir}/h`) && !l.includes(inside.folder) && !l.includes(inside.soul)).map((l) => Number(l.trim().split(/\s+/)[0])).filter((p) => p && p !== process.pid);
  console.log(`killing ${pids.length} clients of this run`); for (const p of pids) try { process.kill(p, 'SIGKILL'); } catch { /* gone */ }
  await sleep(4000); await mark('let go'); await sleep(15_000); await mark('15 s later'); await sleep(15_000); await mark('30 s later');
  await say(inside, 'act', `walk:${px},${pz - 2}`, '--wait'); await sleep(5000); await mark('the Soul inside walked out');
} catch (e) { console.log(e.stack); } finally {
  if (world) { const log = readFileSync(`${dir}/w/logs/worldd.log`, 'utf8').split('\n'); console.log(log.filter((l) => /worldd: carry|OWED|again after|member-gone|COST/.test(l)).slice(-220).join('\n')); }
  for (const s of seats.slice(2 * P)) await s.stop(); if (world) await stopWorld(world); rmSync(dir, { recursive: true, force: true });
}
process.exit(0);
