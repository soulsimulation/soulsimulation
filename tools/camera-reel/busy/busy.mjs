// busy/busy.mjs — one recording of a busy world to judge the camera by (#10942): a local Eden with scripted minds, the
// timetable's Souls as released clients, the timetable played, everything stopped, one folder left.
//
//   node tools/camera-reel/busy/busy.mjs <timetable> --out <folder> [--souls 4] [--minutes 3] [--work <folder>]
//   node tools/camera-reel/busy/busy.mjs <timetable> --check           says what is wrong with a timetable, starts nothing
//
// <timetable>: a, b or trial (timetables/<name>.json) or a file. The world's programs are built by v2/tools/dev/run.sh
// unless V2_BIN and V2_REPLICA_PKG name prebuilt ones. No browser, no graphics card, no model. The folder it leaves:
// world/ (the world's own folder, its history in world/world/history), happened.json, cast.json, numbers.json,
// played.json (what was asked and refused), names.json (things' names).
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, relative, resolve } from 'node:path';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { isMain } from '../../lib/is-main.mjs';
import { exportFacts, mapFor, startWorld, stopWorld } from '../../playtest/arena/new-engine/world.mjs';
import { pairSeat } from '../../playtest/arena/new-engine/seat.mjs';
import { historyCovering } from '../../launch-video/scene.mjs';
import { check, cut, plan } from './timetable.mjs';
import { play } from './play.mjs';
import { report } from './happened.mjs';

const HERE = import.meta.dirname, sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
const log = (...m) => console.log(new Date().toISOString().slice(11, 19), ...m);

/** A timetable's file from its name. */
export const fileOf = (name) => [join(HERE, 'timetables', `${name}.json`), join(HERE, 'timetables/unseen', `${name}.json`), resolve(name)].find((f) => existsSync(f));

/** Eden's facts with the timetable's loads laid out: a loose joist for two, as v2/tools/bench/fifty lays them. */
export function withLoads(facts, loads) {
  if (!loads.length) return facts;
  const ref = 'busy-joist@1';
  facts.kinds.push({ ref, hash: Buffer.from('souls/busy/joist').toString('hex').padEnd(64, '0').slice(0, 64), name: 'mars:two_by_four', form: 'point' });
  loads.forEach((l, i) => { const at = [l.at[0] * 1000, 0, l.at[1] * 1000, (l.yaw ?? 0) * 1000]; facts.things.push({ def: ref, ref, slots: [], id: `e_busy_load_${i}`, parent: null, pose: at, world: at, scale_ppm: 1_000_000, name: l.name }); });
  return facts;
}

/** One recording. `onBegin({world, page, fromUs})`, if given, is called once as the timetable begins (`page`: the address
 *  of the world's page) and waited for before anything is stopped; its failure is logged and costs no recording. */
export async function record({ timetable, file, out, work = null, souls, minutes, onBegin = null }) {
  const p = cut(plan(timetable), { souls, minutes });
  if (!p.scenes.length) throw Error('no scene of this timetable fits that cast and length');
  if (existsSync(join(out, 'cast.json'))) throw Error(`${out} already holds a recording`);
  mkdirSync(out, { recursive: true });
  const home = work ? (mkdirSync(work, { recursive: true }), mkdtempSync(join(resolve(work), 'busy-'))) : mkdtempSync(join(tmpdir(), 'busy-')), dir = join(home, 'world'), seats = {}, bodies = {};
  let world = null, over = null;
  const stop = () => (over ??= (async () => { for (const s of Object.values(seats)) await s.stop().catch((e) => log('a client did not stop:', e.message)); if (world) await stopWorld(world); })());
  const quit = async () => { await stop(); rmSync(home, { recursive: true, force: true }); process.exit(1); };
  process.on('SIGINT', quit); process.on('SIGTERM', quit);
  try {
    mkdirSync(dir, { recursive: true });
    const facts = withLoads(JSON.parse(readFileSync(exportFacts(p.template, join(home, 'eden.json'), mapFor(p.template)), 'utf8')), p.loads ?? []);
    writeFileSync(join(home, 'facts.json'), JSON.stringify(facts));
    world = await startWorld({ template: p.template, facts: join(home, 'facts.json'), dir, history: true, log: join(out, 'run.log') });
    log(`world up in ${Math.round(world.bootMs / 1000)} s`);
    for (let i = 0; i < p.cast.length; i += 4) await Promise.all(p.cast.slice(i, i + 4).map(async (c) => { seats[c.name] = await pairSeat({ world, dir: join(home, 'souls'), label: c.name.toLowerCase(), name: c.name }); }));
    log(`${p.cast.length} clients paired`);
    const settle = async (c, gait) => { bodies[c.name] = (await seats[c.name].join()).body; await seats[c.name].cli('act', `walk:${c.home[0]},${c.home[1]}`, `gait=${gait}`, '--wait'); };
    // those who are there from the start go to where they live before it begins; a later one arrives while it goes on
    const first = p.cast.filter((c) => !c.joins);
    for (let i = 0; i < first.length; i++) { settle(first[i], 'run').catch((e) => log(first[i].name, e.message)); await sleep(1500); }
    for (let i = 0; i < 60 && first.some((c) => !bodies[c.name]); i++) await sleep(1000);
    if (first.some((c) => !bodies[c.name])) throw Error(`not in the world: ${first.filter((c) => !bodies[c.name]).map((c) => c.name)}`);
    await sleep(35_000);
    const t0 = Date.now(), now = () => (Date.now() - t0) / 1000;
    log(`begins: ${p.scenes.length} scenes, ${p.cast.length} Souls, ${p.length} s`);
    const beside = onBegin && Promise.resolve().then(() => onBegin({ world, page: world.page, fromUs: t0 * 1000 })).catch((e) => log('onBegin:', String(e?.stack ?? e)));
    const late = p.cast.filter((c) => c.joins).map((c) => sleep(c.joins * 1000 - 4000).then(() => settle(c, 'walk')).catch((e) => log(c.name, e.message)));
    const played = await play({ plan: p, seats, now, log: (m) => log(`${now().toFixed(0)} s`, m) });
    await Promise.all(late);
    await sleep(p.length * 1000 - (Date.now() - t0));
    const fromUs = t0 * 1000, toUs = (t0 + p.length * 1000) * 1000;
    writeFileSync(join(out, 'cast.json'), JSON.stringify({ format: 'busy-cast/1', from_us: fromUs, to_us: toUs, yours_note: 'yours: the viewer\'s own Souls', souls: p.cast.map((c) => ({ name: c.name, body: bodies[c.name]?.replace(/-(\d+)$/, '.$1'), yours: c.yours, ...(c.joins ? { joined: c.joins } : {}) })) }, null, 1) + '\n');
    writeFileSync(join(out, 'played.json'), JSON.stringify({ timetable: relative(HERE, file), souls: p.cast.length, minutes: p.length / 60, engine: process.env.V2_BIN ? 'prebuilt' : 'built here', asked: played.asked, refused: played.refused, unheard: played.unheard }, null, 1) + '\n');
    writeFileSync(join(out, 'names.json'), JSON.stringify(Object.fromEntries(facts.things.filter((t) => t.name).map((t) => [t.id, t.name]))) + '\n');
    // a still world writes no minute: two of them wave until the last one is written
    const wave = setInterval(() => { for (const c of p.cast.slice(0, 2)) seats[c.name].cli('act', 'wave', 'for=3s').catch(() => {}); }, 15_000);
    try { await historyCovering({ history: join(dir, 'world/history'), fromUs: toUs - 5e6, toUs, waitS: 180, log }); } finally { clearInterval(wave); }
    await beside;
    await stop();
    cpSync(dir, join(out, 'world'), { recursive: true });
    log('stopped; reading what happened');
    return await report(out, { timetable: p, log });
  } finally { await stop(); rmSync(home, { recursive: true, force: true }); }
}

if (isMain(import.meta.url)) {
  const arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i >= 0 ? process.argv[i + 1] : d; }, file = fileOf(process.argv[2] ?? '');
  if (!file) { console.error(readFileSync(new URL(import.meta.url), 'utf8').split('\n').slice(0, 13).map((l) => l.replace(/^\/\/ ?/, '')).join('\n')); process.exit(2); }
  const timetable = JSON.parse(readFileSync(file, 'utf8')), wrong = check(timetable);
  for (const w of wrong) console.error(w);
  if (wrong.length) process.exit(1);
  if (process.argv.includes('--check')) { const p = plan(timetable); console.log(`${basename(file)}: ${p.cast.length} Souls, ${p.scenes.length} scenes, ${p.length / 60} minutes`); process.exit(0); }
  if (process.env.BRAIN_MODE && process.env.BRAIN_MODE !== 'fake') throw Error('minds here are fake: BRAIN_MODE=fake');
  await record({ timetable, file, out: resolve(arg('out', join(REPO_ROOT, '.local/busy', timetable.name))), work: arg('work', null), souls: Number(arg('souls', Infinity)), minutes: Number(arg('minutes', Infinity)) });
  process.exit(0);
}
