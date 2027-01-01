// busy/busy.mjs — one recording of a busy world to judge the camera by (#10942): a local Eden with scripted minds, the
// timetable's Souls as released clients, the timetable played, everything stopped, one folder left.
//
//   node tools/film/camera-reel/busy/busy.mjs <timetable> --out <folder> [--souls 4] [--minutes 3] [--work <folder>]
//   node tools/film/camera-reel/busy/busy.mjs <timetable> --check           says what is wrong with a timetable, starts nothing
//
// <timetable>: a, b or trial (timetables/<name>.json) or a file. The world's programs are built by v2/tools/dev/run.sh
// unless V2_BIN and V2_REPLICA_PKG name prebuilt ones. No browser, no graphics card, no model. The folder it leaves:
// world/ (the world's own folder, its history in world/world/history), happened.json, cast.json, numbers.json,
// played.json (what was asked and refused), names.json (things' names). It ends with 0 when the recording is whole and at
// least 90 % of the planned scenes truly happened, with 3 when it is whole but poor, with 1 when there is none.
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { REPO_ROOT } from '../../../lib/paths.mjs';
import { isMain } from '../../../lib/is-main.mjs';
import { exportFacts, mapFor, startWorld, stopWorld } from '../../../playtest/arena/new-engine/world.mjs';
import { pairSeat } from '../../../playtest/arena/new-engine/seat.mjs';
import { historyCovering } from '../../launch-video/scene.mjs';
import { check, cut, plan } from './timetable.mjs';
import { play, refusal } from './play.mjs';
import { OPENING, report } from './happened.mjs';
import { generations, streamFault } from './generations.mjs';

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

/** Every file under `dir` with its size, in order: what a copy is compared by. */
const filesOf = (dir) => readdirSync(dir, { recursive: true, withFileTypes: true }).filter((e) => e.isFile()).map((e) => { const f = join(e.parentPath, e.name); return `${relative(dir, f)} ${statSync(f).size}`; }).sort();

/** Waits until the live stream in a world's folder has passed `toUs` by SPARE seconds: its parts are written a moment after
 *  the history's, and a world stopped in between has a stream that ends before the take does. One that never gets there is
 *  trimmed or refused once the world is copied (generations.mjs). */
const SPARE = 3;
async function streamCovering(dir, toUs, tries = 20) {
  // the world writes while this reads: a part that is half there is read again a second later, and never ends a finished take
  const there = () => { try { return generations(dir).at(-1)?.to ?? 0; } catch { return 0; } };
  for (let i = 0; i < tries && there() < toUs + SPARE * 1e6; i++) await sleep(1000);
}

/** What a world is run with here: its live stream stays one piece from beginning to end (generations.mjs says why). */
export const WORLD_ENV = { SOULS_STREAM_GENERATION_PARTS: '0' };

/** One recording. It is made in `<out>.part-…` and takes its name `out` only when it is whole: the world copied and the
 *  copy compared, its live stream in one piece, happened.json written. When that fails, the world is kept where it stands
 *  and the message says where. Whatever this starts it ends, also when it is interrupted while the world still starts.
 *  `onBegin({world, page, fromUs})`, if given, is called once as the timetable begins (`page`: the address of the world's
 *  page) and waited for before anything is stopped; its failure is logged and costs no recording. `use`: stand-ins, for
 *  the tests. → numbers.json's content; `poor` in it says what a whole recording lacks: read happened.json, not the plan */
export async function record({ timetable, file, out, work = null, souls, minutes, onBegin = null, use = {} }) {
  const { start = startWorld, pair = pairSeat, facts: factsFor = exportFacts, covering = historyCovering, copy = cpSync, settleMs = 35_000, enterMs = 300_000, againMs = 2000, readUp = report } = use;
  const p = cut(plan(timetable), { souls, minutes });
  if (!p.scenes.length) throw Error('no scene of this timetable fits that cast and length');
  if (existsSync(out) && readdirSync(out).length) throw Error(`${out} already holds something`);
  mkdirSync(dirname(resolve(out)), { recursive: true });
  // which recording it was and when it began stand in the names, so that one kept after a failure is known for what it is
  const mark = `${String(timetable.name).replace(/[^\w-]/g, '')}-${new Date().toISOString().slice(0, 19).replace(/[-:]/g, '')}-`;
  if (work) mkdirSync(work, { recursive: true });
  const part = mkdtempSync(`${resolve(out)}.part-${mark}`), home = mkdtempSync(join(work ? resolve(work) : tmpdir(), `busy-${mark}`)), dir = join(home, 'world'), seats = {}, bodies = {};
  let world = null, child = null, over = null, began = false, safe = false;
  const ending = new AbortController();
  const stop = () => (over ??= (async () => {
    ending.abort(Error('the recording is stopping'));
    await Promise.all(Object.values(seats).map((s) => s.stop().catch((e) => log('a client did not stop:', e.message))));
    if (child) await stopWorld({ pid: child.pid, link: world?.link ?? null });
  })());
  const tidy = () => {
    if (safe || !began) rmSync(home, { recursive: true, force: true }); else log(`the world is kept: ${dir}`);
    if (!began) rmSync(part, { recursive: true, force: true });
  };
  const quit = (why) => async (e) => { log(`${why}${e?.stack ? `: ${e.stack}` : ''}: stopping`); try { await stop(); tidy(); } finally { process.exit(1); } };
  const last = () => { if (child && child.exitCode === null && child.signalCode === null) try { process.kill(-child.pid, 'SIGTERM'); } catch { /* gone */ } };
  const hooks = [...['SIGINT', 'SIGTERM', 'SIGHUP', 'unhandledRejection', 'uncaughtException'].map((s) => [s, quit(s)]), ['exit', last]];
  for (const [on, f] of hooks) process.on(on, f);
  try {
    mkdirSync(dir, { recursive: true });
    const facts = withLoads(JSON.parse(readFileSync(factsFor(p.template, join(home, 'eden.json'), mapFor(p.template)), 'utf8')), p.loads ?? []);
    writeFileSync(join(home, 'facts.json'), JSON.stringify(facts));
    // the program that runs the world is known from its first moment, not only once the world stands
    world = await start({ template: p.template, facts: join(home, 'facts.json'), dir, history: true, log: join(part, 'run.log'), env: WORLD_ENV, onSpawn: (c) => { child = c; }, signal: ending.signal });
    log(`world up in ${Math.round(world.bootMs / 1000)} s`);
    for (let i = 0; i < p.cast.length; i += 4) await Promise.all(p.cast.slice(i, i + 4).map(async (c) => { seats[c.name] = await pair({ world, dir: join(home, 'souls'), label: c.name.toLowerCase(), name: c.name }); }));
    log(`${p.cast.length} clients paired`);
    let t0 = null; const opening = [], now = () => (Date.now() - t0) / 1000;
    // asked again until the body is there or `until` has come: on a busy machine one answer can come before the body does. What the world refuses ends it
    const answers = {}, refusedIn = {};
    const enter = async (c, until) => {
      for (;;) {
        const { answer, body } = await seats[c.name].join({ ms: 5000 }).catch((e) => ({ answer: { ok: false, reason: 'the command broke', detail: e.message } }));
        if (body) { if (answers[c.name]) log(`${c.name} is in the world now`); return body; }
        const no = refusal(answer);
        answers[c.name] = no ? `${no.reason}${no.detail ? `: ${no.detail}` : ''}` : `no body yet, the join is ${answer.phase ?? 'sent'}, answered ${JSON.stringify(answer.receipt?.answers ?? []).slice(0, 300)}`;
        const full = no?.reason === 'birth-no-free-place';   // it passes once somebody there has moved
        if (!full && ['refused', 'failed'].includes(answer?.phase)) { refusedIn[c.name] = true; return null; }
        if (Date.now() + againMs >= until || ending.signal.aborted) return null;
        log(`${c.name} is not in the world: ${answers[c.name]}; asking again`);
        // the client answers a plain join with its first one's refusal until something else was sent; any act asks for a body too
        if (full) await seats[c.name].cli('act', 'life:wave', '--wait').catch(() => {});
        await sleep(againMs);
      }
    };
    const settle = async (c, gait, until = Date.now() + enterMs) => {
      bodies[c.name] = await enter(c, until);
      const words = ['act', `walk:${c.home[0]},${c.home[1]}`, `gait=${gait}`, '--wait'], no = bodies[c.name] ? refusal(await seats[c.name].cli(...words)) : { reason: 'never-came', detail: `it has no body in the world: ${answers[c.name]}` };
      if (no) opening.push({ at: t0 === null ? null : Math.round(now() * 10) / 10, who: c.name, scene: OPENING, asked: words.join(' '), reason: no.reason, detail: no.detail });
    };
    const failed = (c) => (e) => { log(c.name, e.message); opening.push({ at: null, who: c.name, scene: OPENING, asked: 'join', reason: 'the command broke', detail: e.message }); };
    // those who are there from the start go to where they live before it begins; a later one arrives while it goes on
    const first = p.cast.filter((c) => !c.joins), until = Date.now() + enterMs, absent = () => first.filter((c) => !bodies[c.name]).map((c) => c.name);
    for (const c of first) { settle(c, 'run', until).catch(failed(c)); await sleep(Math.min(1500, settleMs)); }
    while (absent().length && !Object.keys(refusedIn).length && Date.now() < until) await sleep(200);
    if (absent().length) throw Error(`not in the world: ${absent().map((n) => `${n} (${answers[n] ?? 'its first join has not answered'})`).join('; ')}`);
    await sleep(settleMs);
    t0 = Date.now(); began = true;
    log(`begins: ${p.scenes.length} scenes, ${p.cast.length} Souls, ${p.length} s`);
    const beside = onBegin && Promise.resolve().then(() => onBegin({ world, page: world.page, fromUs: t0 * 1000 })).catch((e) => log('onBegin:', String(e?.stack ?? e)));
    const later = p.cast.filter((c) => c.joins).map((c) => sleep(c.joins * 1000 - 4000).then(() => settle(c, 'walk')).catch(failed(c)));
    const played = await play({ plan: p, seats, now, log: (m) => log(`${now().toFixed(0)} s`, m) });
    await Promise.all(later);
    await sleep(p.length * 1000 - (Date.now() - t0));
    const fromUs = t0 * 1000, toUs = (t0 + p.length * 1000) * 1000;
    writeFileSync(join(part, 'cast.json'), JSON.stringify({ format: 'busy-cast/1', from_us: fromUs, to_us: toUs, yours_note: 'yours: the viewer\'s own Souls', souls: p.cast.map((c) => ({ name: c.name, body: bodies[c.name]?.replace(/-(\d+)$/, '.$1') ?? null, yours: c.yours, ...(c.joins ? { joined: c.joins } : {}) })) }, null, 1) + '\n');
    writeFileSync(join(part, 'played.json'), JSON.stringify({ timetable: relative(HERE, file), souls: p.cast.length, minutes: p.length / 60, engine: process.env.V2_BIN ? 'prebuilt' : 'built here', asked: played.asked, refused: [...opening, ...played.refused], unheard: played.unheard, said: played.said, late: played.late }, null, 1) + '\n');
    writeFileSync(join(part, 'names.json'), JSON.stringify(Object.fromEntries(facts.things.filter((t) => t.name).map((t) => [t.id, t.name]))) + '\n');
    // a still world writes no minute: two of them wave until the last one is written
    const wave = setInterval(() => { for (const c of p.cast.slice(0, 2)) seats[c.name].cli('act', 'wave', 'for=3s').catch(() => {}); }, 15_000);
    try { await covering({ history: join(dir, 'world/history'), fromUs: toUs - 5e6, toUs, waitS: 180, log }); await streamCovering(dir, toUs); } finally { clearInterval(wave); }
    await beside;
    await stop();
    copy(dir, join(part, 'world'), { recursive: true, filter: (f) => { const x = lstatSync(f); return !x.isSocket() && !x.isFIFO(); } });
    const missing = filesOf(dir).filter(((there) => (f) => !there.has(f))(new Set(filesOf(join(part, 'world')))));
    if (missing.length) throw Error(`the copy of the world lacks ${missing.length} files, the first: ${missing[0]}`);
    safe = true;
    const fault = streamFault(generations(join(part, 'world')), fromUs, toUs);
    if (fault) throw Error(`${part} is no recording: ${fault}`);
    log('stopped; reading what happened');
    const { numbers } = await readUp(part, { timetable: p, log });
    if (existsSync(out)) rmSync(out, { recursive: true });   // empty, as asked above
    renameSync(part, out);
    return numbers;
  } catch (e) { if (began && !safe) log('no recording was made'); throw e; } finally { await stop(); tidy(); for (const [on, f] of hooks) process.off(on, f); }
}

if (isMain(import.meta.url)) {
  const arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i >= 0 ? process.argv[i + 1] : d; }, file = fileOf(process.argv[2] ?? '');
  if (!file) { console.error(readFileSync(new URL(import.meta.url), 'utf8').split('\n').slice(0, 13).map((l) => l.replace(/^\/\/ ?/, '')).join('\n')); process.exit(2); }
  const timetable = JSON.parse(readFileSync(file, 'utf8')), wrong = check(timetable);
  for (const w of wrong) console.error(w);
  if (wrong.length) process.exit(1);
  if (process.argv.includes('--check')) { const p = plan(timetable); console.log(`${basename(file)}: ${p.cast.length} Souls, ${p.scenes.length} scenes, ${p.length / 60} minutes`); process.exit(0); }
  if (process.env.BRAIN_MODE && process.env.BRAIN_MODE !== 'fake') throw Error('minds here are fake: BRAIN_MODE=fake');
  const numbers = await record({ timetable, file, out: resolve(arg('out', join(REPO_ROOT, '.local/busy', timetable.name))), work: arg('work', null), souls: Number(arg('souls', Infinity)), minutes: Number(arg('minutes', Infinity)) });
  process.exit(numbers.poor.length ? 3 : 0);   // 3: a whole recording, and a poor one (numbers.json `poor`)
}
