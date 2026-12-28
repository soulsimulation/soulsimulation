#!/usr/bin/env node
// camera-reel/films/film.mjs: a recorded span of a world, filmed by the page's own Broadcast (#10944).
//
//   node tools/camera-reel/films/film.mjs --recording <folder> --from <s> --to <s> --out <file.mp4>
//        [--query director=stories] [--seed 1] [--build <built page>] [--lead 110] [--hour 12:00]
//        [--size 1280x720] [--past] [--gpu gl-egl] [--deadline <s>] [--eye <x,y,z>] [--at <x,y,z>] [--hold <s>] [--takes <file>]
//
// --recording  a folder with the world's folder in `world/` and, if there, `cast.json` (`from_us`: where the seconds
//              count from; without it from the recorded stream's first part).
// --query      what the page is asked besides: the director under test. It is written into <out>.run.json only, never into
//              the picture, the film's name or its metadata.
// --seed       Broadcast's seed, and its planner's (`?camera-seed=`). The same seed, span, build and query give the same shots at the same times.
// --build      the page's build (`apps/web/dist` of the commit under test; default: this checkout's).
// --lead       how many seconds before --from the page is opened: it has arrived and settled when the film begins.
// --past       the page's own replay instead of the live page. Broadcast runs there too, but without what Souls do
//              together, what is reserved and who speaks (stream.mjs): for a look at that difference, not for a contest.
// --eye, --at  where the page's camera stands, and looks, until Broadcast takes it. A page left to itself is filmed by a
//              Broadcast of its own before, seeded by the moment it loaded, and what that one showed last steers the next.
// --hold       the page is answered so many seconds late: to see that a film does not hang on how fast a page loads.
// --deadline   when the whole take is given up, nothing kept (default: three minutes, the lead and ten times the span).
// --takes      a file that gets a line when a take begins and one when it ends, whole or not: a take that fails leaves
//              nothing else, and set.mjs counts by it. One whose turn was over has no second line. The same file for all of a set.
//
// No server and no port, under a name that cannot exist: the page, the media and the recorded stream are answered
// through the browser's own request interception, and nothing is sent anywhere. The page is a live page of that time: its clock stands at the recorded
// moment (Playwright's clock; the workers' clocks follow it), and its stream has the parts the world had written by then.
// While the page arrives the clock runs as a clock does. From --from on it is stepped one picture at a time, and a part
// that is due is waited for, so each picture is a moment of its own, however slowly the machine draws.
// The page then draws a picture every 31 ms (32.3 a second, and so many the film shows): Broadcast's choices hang on that
// too. It looks whether something stands before its camera only while nearly all its pictures come within 33 ms, as they do
// for most visitors, and 30 a second is 33.3. <out>.run.json says in what share of the pictures it looked (`paced`).
//
// Beside the film: <out>.list.json (each shot: when, of whom, cut or not; when Broadcast chose nothing, and the picture stands) and <out>.run.json (all settings, and
// in which seconds that chose nothing, and the director the page said it runs: a film for which that is not the one asked for is not made; and the sums of the film and
// of the other two, so that no film is taken for another).
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, normalize, resolve } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { resolvePlaywright } from '../../playtest/lib/platform.mjs';
import { worldArrived } from '../../playtest/lib/arrival.mjs';
import { splicePage, buildFile, typeOf } from '../../look-proof/serve.mjs';
import { blackFrames } from '../../launch-video/black-frames.mjs';
import { gpuArgs } from '../take.mjs';
import { generationFor, Live, readStream } from './stream.mjs';

export const TICK_US = 50_000;
/** From picture to picture, ms: whole, and surely under the 33 up to which the page's Broadcast looks for what is in the way.
 *  Not 32: by steps of 0.64 of a tick the page's playhead still hung, in its last digit, on when the page had loaded (films.test.mjs). */
export const STEP_MS = 31;
const FPS = 1000 / STEP_MS;
const SITE = 'https://recorded.invalid', WORLD = 'recorded', SETTLE_S = 3;
/** So long before the film its Broadcast begins, s: the film shows it mid-programme, a shot or two past its opening. */
const RUN_IN_S = 30, RUN_IN = Math.round(RUN_IN_S * FPS);
/** So long the page is stepped before its Broadcast begins, ms after the first step: ten a second, and at the film's rate
 *  for the last 5 s and a little. After 15 s its playhead was some millionths of a second off, otherwise each time, and a camera that
 *  decides every 0.3 s, at 30 pictures a second just 9 of them, then did so after 9 or after 10. After 40 s it goes on alike to the last digit. */
export const STEADY_S = 40;
/** So long before the film the page is opened: this, and 37 s to arrive. */
const LEAD_S = 110;
export const steadySteps = () => [...Array.from({ length: (STEADY_S - 5) * 10 }, (_, i) => (i + 1) * 100), ...Array.from({ length: Math.ceil(5 * FPS) }, (_, i) => (STEADY_S - 5) * 1000 + (i + 1) * STEP_MS)];
/** What a page asks its site and its world's door for (who is here, which worlds there are): a recording has neither. */
export const NO_SITE = /^\/(?:__sim\/worlds(?:\.json|\/[^/]+)|w\/[^/]+\/v1\/world\/(?:visitors|context|seq))$/;
/** How every film is encoded. */
const VIDEO = ['-c:v', 'libx264', '-crf', '18', '-preset', 'veryfast', '-pix_fmt', 'yuv420p'];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
/** Every WebGL context keeps its picture until it is read (launch-video/capture.mjs, #5798), and the page's random numbers are the same each time. */
const PRESERVE = () => { const get = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (type, attrs) { return get.call(this, type, /webgl/.test(String(type)) ? { ...(attrs ?? {}), preserveDrawingBuffer: true } : attrs); }; };
const SEEDED = () => { let a = 0x10944; Math.random = () => { a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; };
/** At the head of a worker's script: its clock says `at` (ms) and goes on by itself, until the page says a time; from then on it says what the page says. */
export const workerClock = (at, running) => `(()=>{const D=Date,b=performance.now();let at=${at},go=${running};const now=()=>Math.round(go?at+performance.now()-b:at);new BroadcastChannel('film-clock').onmessage=e=>{at=e.data;go=false};globalThis.Date=new Proxy(D,{construct:(t,a,n)=>Reflect.construct(t,a.length?a:[now()],n),apply:()=>new D(now()).toString(),get:(t,k)=>k==='now'?now:Reflect.get(t,k)})})();\n`;
/** Also at its head: it answers the page's question whether it has done all it was given (`ASKED`), after all of that. */
export const workerAnswers = "addEventListener('message',(e)=>{if(e.data?.film===undefined)return;e.stopImmediatePropagation();postMessage({film:e.data.film})});\n";
/** `window.__filmWorkers()` is done once every worker of the page has answered. What a worker works out (the map of open space
 *  the camera asks, #5346) else comes a picture or more later on a slower machine, and the camera goes another way.
 *  (A worker made from a blob has no head of ours, and is not asked: those load files.) */
export const ASKED = () => {
  const Made = window.Worker, asked = new Map(); let n = 0;
  window.Worker = class extends Made {
    constructor(url, o) {
      super(url, o); if (String(url).startsWith('blob:')) return;
      asked.set(this, null);
      this.addEventListener('message', (e) => { if (e.data?.film === undefined) return; e.stopImmediatePropagation(); const q = asked.get(this); if (q?.n === e.data.film) { asked.set(this, null); q.done(); } });
    }
    terminate() { asked.get(this)?.done(); asked.delete(this); super.terminate(); }
  };
  window.__filmWorkers = () => Promise.all([...asked.keys()].map((w) => new Promise((done) => { asked.set(w, { n: ++n, done }); w.postMessage({ film: n }); }))).then(() => asked.size);
};

/** Whether the camera stands elsewhere at the start of `r` than at the end of `q`, the record before it. Broadcast's own
 *  `cut` says how its planner took the shot; a picture that jumps is a cut to who watches. */
export const jumps = (q, r) => { const d = (a, b) => Math.hypot(...a.map((v, i) => v - b[i])); return d(q.eye1, r.eye0) > 1 || d(q.look1, r.look0) > 3; };
/** The page's records of its shots as a list on the film's time: `{t0, t1, cut, of, why, ...}`, what the film shows only. */
export function shotList(rundown, { startMs, seconds, names = {} }) {
  const s = (t) => +(t - startMs / 1000).toFixed(2), on = rundown.filter((r) => s(r.t1) > 0 && s(r.t0) < seconds);
  return on.map((r, i) => ({ t0: Math.max(0, s(r.t0)), t1: Math.min(seconds, s(r.t1)), cut: i > 0 && (r.cut || jumps(on[i - 1], r)), of: r.souls.map((id) => names[id] ?? id), key: r.key, why: r.why, tier: r.tier, scale: r.scale, move: r.move }));
}
/** When Broadcast itself chose nothing, seconds of the film `[[from, to], ...]`: its page then leaves the camera where it is.
 *  `choices`: `window.__soulsBroadcastCuts`, whose entry without a key is such a choice. */
export function nothingChosen(choices, { startMs, seconds }) {
  const s = (t) => +(t - startMs / 1000).toFixed(2);
  return choices.flatMap((c, i) => { const a = Math.max(0, s(c.t)), b = Math.min(seconds, i + 1 < choices.length ? s(choices[i + 1].t) : seconds); return c.key === '' && b > a ? [[a, b]] : []; });
}
/** How many seconds of a film are neither in a shot of Broadcast's nor in a time it chose nothing. */
export function unexplained(list, idle, seconds) {
  let at = 0, n = 0;
  for (const [a, b] of [...list.map((r) => [r.t0, r.t1]), ...idle].sort((x, y) => x[0] - y[0])) { n += Math.max(0, a - at); at = Math.max(at, b); }
  return +(n + Math.max(0, seconds - at)).toFixed(2);
}
/** Where a film cuts, seconds. */
export const cutsOf = (list) => list.filter((r) => r.cut).map((r) => r.t0);

/** `work`, or an error once `ms` are over. */
export function within(work, ms, what) {
  let timer; const over = new Promise((_, no) => { timer = setTimeout(() => no(Error(`${what} was not done in ${(ms / 1000).toFixed(0)} s: given up`)), ms); });
  return Promise.race([work, over]).finally(() => clearTimeout(timer));
}
/** A program that is fed pictures: `write` waits until it takes them, and both fail once it has ended by itself. */
export function encoder(command, args) {
  const p = spawn(command, args, { stdio: ['pipe', 'ignore', 'pipe'] }); let err = '';
  p.stderr.on('data', (d) => { err += d; }); p.stdin.on('error', () => { /* its end says why */ });
  const closed = new Promise((yes) => { p.on('error', (e) => yes(String(e))); p.on('close', (code, signal) => yes(code === 0 ? null : `ended with ${code ?? signal}: ${err.slice(0, 300)}`)); });
  let ended = false; const gone = closed.then((why) => { ended = true; throw Error(`${basename(command)} ${why ?? 'ended before the film'}`); }); gone.catch(() => { /* said by the next write */ });
  return {
    write: (bytes) => (ended || p.stdin.write(bytes) ? (ended ? gone : null) : Promise.race([new Promise((r) => p.stdin.once('drain', r)), gone])),
    end: async () => { p.stdin.end(); const why = await closed; if (why) throw Error(`${basename(command)} ${why}`); },
    kill: () => { p.kill('SIGKILL'); },
  };
}
const gitIn = (dir, ...a) => { const g = spawnSync('git', ['-C', dir, ...a], { encoding: 'utf8' }); return g.status === 0 ? g.stdout.trim() : ''; };
/** The newest commit of main that `commit` in `dir` contains, `<commit> <subject>`, or null: main's are landed by GitHub and end in
 *  their pull request's number. (A checkout's own `origin/main` may be days old.) */
export const mainIn = (dir, commit = 'HEAD') => gitIn(dir, 'log', '-1', '--committer=^GitHub ', '--grep=(#[0-9][0-9]*)$', '--all-match', '--format=%H %s', commit) || null;
/** The commit a build made at `ms` was built from: the one its checkout stood at then, by git's own record of where `HEAD`
 *  was when. Null when that goes back less far, or files outside tools/ are changed and no commit holds them. */
export function builtFrom(dir, ms) {
  if (gitIn(dir, 'status', '--porcelain', '-uno', '--', ':/', ':(top,exclude)tools')) return null;
  return gitIn(dir, 'log', '-g', '--date=unix', '--format=%H %gd', 'HEAD').split('\n').map((l) => /^(\w+) .*@\{(\d+)\}$/.exec(l)).find((m) => m && Number(m[2]) * 1000 <= ms)?.[1] ?? null;
}
/** Which build a folder holds: a hash of its page and the names of its files (Vite names them by their contents), the commit
 *  it was built from, and main's newest in that. */
function buildOf(build) {
  const index = join(build, 'index.html'), h = createHash('sha256').update(readFileSync(index)), commit = builtFrom(build, statSync(index).mtimeMs);
  for (const f of readdirSync(join(build, 'assets')).sort()) h.update(`\n${f}`);
  return { page: h.digest('hex').slice(0, 16), commit, main: commit && mainIn(build, commit) };
}

/** The director a query asks for; null: whichever the page has by itself (#10948: builds differ in it, so the page is asked). */
export const askedOf = (query) => new URLSearchParams(query ?? '').get('director') || null;
/** The director a page's Broadcast (WorldBroadcast.ts) runs, whatever its address says: a name the page does not know is
 *  today's without a word. One that has no facts of the world yet (`world().facts`, at version 0) leaves the choice to today's too. */
export function directorOf(b, filmed = true) {
  const p = b.picker;
  if (!p || typeof b.storiesFirst !== 'boolean' || b.stage === null) return 'unknown'; // (its camera's code, and the director in it, is still loading)
  if (typeof p.name === 'string') return filmed && typeof p.world === 'function' && !p.world()?.facts?.version ? `${p.name} without facts, so today` : p.name;
  return b.storiesFirst ? 'stories' : 'today';
}
/** The page's Broadcasts, to be asked who directs as often as wanted (`{ask, close}`). The page publishes none, so they are
 *  looked for once among all its objects, through the browser's debugger: nothing of the page is changed, and its clock
 *  stands meanwhile. One made later would not be among them: `take` ends a film in which the page makes another. */
async function broadcastsIn(context, page) {
  const cdp = await context.newCDPSession(page), close = () => cdp.detach().catch(() => { /* the page is gone */ });
  const on = async (objectId, functionDeclaration, more = {}) => { const { result, exceptionDetails: e } = await cdp.send('Runtime.callFunctionOn', { objectId, functionDeclaration, ...more }); if (e) throw Error(e.exception?.description ?? e.text); return result; };
  try {
    const { result: { objectId: prototypeObjectId } } = await cdp.send('Runtime.evaluate', { expression: 'Object.prototype' });
    const { objects: { objectId } } = await cdp.send('Runtime.queryObjects', { prototypeObjectId });
    const found = await on(objectId, 'function () { const has = Object.prototype.hasOwnProperty; return this.filter((o) => { try { return has.call(o, "picker") && has.call(o, "storiesFirst"); } catch { return false; } }); }');
    await cdp.send('Runtime.releaseObject', { objectId });
    return { close, ask: async (filmed) => (await on(found.objectId, `function (filmed) { const of = ${directorOf}; return [...new Set(this.map((b) => of(b, filmed)))]; }`, { returnByValue: true, arguments: [{ value: filmed }] })).value.join(' and ') || 'unknown' };
  } catch (e) { await close(); throw e; }
}

/** Answers for everything but the stream: the build, the media of this checkout and the recording's own replica. */
function files({ build, worldDir, stream, past }) {
  const config = { authProvider: 'dev', authenticationOrigin: '', publicUrl: `${SITE}/w/${WORLD}`, worldURL: `${SITE}/w/${WORLD}`, worldId: `${WORLD}-1`, worldKey: WORLD, worldEngine: true, worldName: 'Recorded', worldPath: `/w/${WORLD}`, authReady: true, build: 'film',
    v2Stream: stream, v2World: WORLD, v2Views: false, v2Replica: `/w/${WORLD}/v2/replica/recorded/replica.js`, ...(past ? { v2History: `/s/w/${WORLD}/history/` } : {}) };
  const html = splicePage(readFileSync(join(build, 'index.html'), 'utf8'), `<head><script>window.__simConfig=${JSON.stringify(config).replaceAll('<', '\\u003c')}</script></head>`);
  const viewer = join(REPO_ROOT, 'mars/viewer/dist/client'), core = coreModels();
  const under = (dir, p) => { const f = normalize(join(dir, p)); return f.startsWith(normalize(dir)) && existsSync(f) && statSync(f).isFile() ? f : null; };
  return (pathname, isDocument) => {
    if (isDocument) return { body: html, type: 'text/html; charset=utf-8' };
    const replica = /\/v2\/replica\/recorded\/(replica\.js|replica_bg\.wasm)$/.exec(pathname);
    if (replica) return { file: join(worldDir, 'client', replica[1]) };
    if (past && pathname.startsWith(`/s/w/${WORLD}/history/`)) { const f = under(join(worldDir, 'world/history'), decodeURIComponent(pathname.slice(`/s/w/${WORLD}/history/`.length))); return f ? { file: f, type: 'application/octet-stream' } : null; }
    const sha = /\/(?:asset-view|assets)\/([0-9a-f]{64})\.\w+$/.exec(pathname);
    if (sha) return core.has(sha[1]) ? { file: core.get(sha[1]) } : null;
    const f = buildFile(build, pathname) ?? under(viewer, pathname) ?? under(viewer, pathname.replace(`/w/${WORLD}/`, '/'));
    return f ? { file: f } : null;
  };
}
/** The library's models by the hash a page asks for them with (tools/world-launcher/moved-assets.mjs). */
function coreModels() {
  const dir = join(REPO_ROOT, 'worlds/core-assets'), out = new Map(), json = (f) => { try { return JSON.parse(readFileSync(join(dir, f), 'utf8')); } catch { return {}; } };
  for (const f of readdirSync(dir).filter((n) => n.endsWith('index.json'))) for (const [sha, a] of Object.entries(json(f).assets ?? {})) if (typeof a.path === 'string') out.set(sha, join(REPO_ROOT, a.path));
  for (const [sha, r] of Object.entries(json('renditions.json').renditions ?? {})) if (typeof r.path === 'string') out.set(sha, join(REPO_ROOT, r.path));
  for (const [sha, f] of out) if (!existsSync(f)) out.delete(sha);
  return out;
}

/** What the file holds, and of its pictures: how many are a moment of their own, and how far the world goes on from one to
 *  the next (`step_ms`, least and most; 31 when it is even), and how often a quarter more or less (`uneven`). `track`: `[tick, camera...]` of each. */
export function pictures(file, track) {
  const p = JSON.parse(spawnSync('ffprobe', ['-v', 'error', '-count_frames', '-select_streams', 'v:0', '-show_entries', 'stream=avg_frame_rate,nb_read_frames', '-of', 'json', file], { encoding: 'utf8', timeout: 120_000 }).stdout || '{}').streams?.[0] ?? {};
  return { file: Number(p.nb_read_frames), rate: p.avg_frame_rate, ...momentsOf(track.map((t) => t[0])), black: blackFrames(file).black };
}
export function momentsOf(ticks, ms = STEP_MS) {
  const world = ticks.filter((t) => t !== null), steps = world.slice(1).map((t, i) => (t - world[i]) * TICK_US / 1000);
  return { moments: new Set(world).size, world_s: world.length ? +((world.at(-1) - world[0]) * TICK_US / 1e6).toFixed(2) : null, step_ms: steps.length ? [Math.min(...steps), Math.max(...steps)].map((v) => +v.toFixed(1)) : null, uneven: steps.filter((v) => !(v > .75 * ms && v < 1.25 * ms)).length };
}

export const sumOf = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');

/** `make()` with a line in the file `to` before it and one after, `{take, ...what}` and `{take, sha256, flaws}` or `{take, failed}`. */
export async function noted(to, what, make) {
  if (!to) return make();
  const take = randomBytes(6).toString('hex'), line = (l) => appendFileSync(to, `${JSON.stringify({ take, ...l })}\n`);
  mkdirSync(dirname(resolve(to)), { recursive: true }); line({ began: new Date().toISOString(), ...what });
  try { const made = await make(), { flaws } = await import('./pair.mjs'); line({ sha256: made.run.sha256, flaws: flaws(made.run) }); return made; }
  catch (e) { line({ failed: String(e?.message ?? e).slice(0, 400) }); throw e; }
}

/** Films, or fails within the deadline with nothing left where the film should be. */
export async function film(o) {
  const out = resolve(o.out), ms = (o.deadline ?? 180 + (o.lead ?? LEAD_S) + 10 * (o.to - o.from)) * 1000, open = [], drop = () => { for (const f of [out, `${out}.list.json`, `${out}.run.json`, `${out}.track.json`]) rmSync(f, { force: true }); };
  mkdirSync(dirname(out), { recursive: true }); drop();
  const work = take({ ...o, out }, open); work.catch(() => { /* after the deadline nobody waits for it */ });
  try { return await within(work, ms, 'the film'); }
  catch (e) { for (const c of open) c.kill?.(); await within(Promise.all(open.map((c) => c.close?.())), 15_000, 'closing the browser').catch(() => { /* the process ends it */ }); drop(); throw e; }
}

async function take({ recording, from, to, out, query = '', seed = 1, build = join(REPO_ROOT, 'apps/web/dist'), lead = LEAD_S, hour = null, size = '1280x720', past = false, gpu = null, eye = '0,60,60', at = '0,0,0', hold = 0, log = () => {} }, open) {
  if (!past && lead < RUN_IN_S + STEADY_S + 10) throw Error(`--lead is less than ${RUN_IN_S + STEADY_S + 10} s`);
  if (!(to > from)) throw Error('--to is before --from');
  recording = resolve(recording); build = resolve(build);
  const [width, height] = size.split('x').map(Number), worldDir = join(recording, 'world'), gens = readStream(worldDir);
  const cast = existsSync(join(recording, 'cast.json')) ? JSON.parse(readFileSync(join(recording, 'cast.json'), 'utf8')) : null;
  const zeroUs = cast?.from_us ?? gens[0].parts[0].from, startMs = Math.round(zeroUs / 1000 + from * 1000), openMs = startMs - lead * 1000, seconds = to - from;
  // the past is read from the history, and its page is a live one a little after the recording's end
  const generation = past ? gens.at(-1) : generationFor(gens, openMs * 1000, (startMs + seconds * 1000) * 1000), live = new Live(generation);
  const clock0 = past ? generation.parts.at(-1).to / 1000 : openMs;
  const { stream } = JSON.parse(readFileSync(join(worldDir, 'world/views/world.json'), 'utf8')), streamPath = `/s/w/${WORLD}/${stream}`, headers = streamPath.replace(/[^/]+\/[^/]+\/[^/]+\/$/, 'headers/');
  // Broadcast over a live take or a range of the past; the page seeds it with `fromTick` (WorldShotTrack.ts NamedCamera)
  const fromTick = Math.round(startMs * 1000 / TICK_US);
  const shot = past ? { schema: 'souls-shot/1', fromTick, toTick: Math.round((startMs + seconds * 1000) * 1000 / TICK_US), dt: TICK_US / 1e6, move: 'broadcast', camera: { broadcast: true } }
    : { schema: 'souls-shot/1', live: true, seconds: seconds + RUN_IN_S, fromTick: seed, move: 'broadcast', camera: { broadcast: true } };
  for (const [f, how] of [[join(build, 'index.html'), 'build the page (pnpm --filter @souls/web build) or name a build with --build'], [join(REPO_ROOT, 'mars/viewer/dist/client/modular'), 'run node tools/assets/mars-web.mjs: without it the page has no bodies to draw']]) if (!existsSync(f)) throw Error(`${f.slice(REPO_ROOT.length + 1)} is missing: ${how}`);
  const answerFile = files({ build, worldDir, stream: streamPath, past });

  const pw = resolvePlaywright({ serverRoot: REPO_ROOT });
  if (!pw) throw Error('Playwright not found: run `pnpm install --frozen-lockfile`');
  const args = [...gpuArgs(gpu), '--host-resolver-rules=MAP * ~NOTFOUND'];
  const browser = await pw.chromium.launch({ channel: 'chromium', headless: true, args }).catch(() => pw.chromium.launch({ headless: true, args }));
  open.push(browser);
  const errors = [], missing = new Set();
  try {
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1, serviceWorkers: 'block', colorScheme: 'light' }), page = await context.newPage();
    page.on('pageerror', (e) => errors.push(String(e).slice(0, 300)));
    page.on('console', (m) => { if (m.type() === 'error' || /v2 stream|Broadcast/.test(m.text())) log(`page: ${m.text().slice(0, 200)}`); });
    const began = Date.now();
    let stood = null;                                              // the page's time once it is stepped, ms
    const pageMs = () => stood ?? clock0 + (Date.now() - began);
    await context.routeWebSocket(() => true, () => { /* a visitor who looks needs none */ });
    await context.route((u) => /^https?:$/.test(u.protocol), async (route) => {
      const q = route.request(), u = new URL(q.url()), cors = { 'access-control-allow-origin': '*' };
      try {
        if (q.method() !== 'GET') return await route.fulfill({ status: 204, headers: cors });
        if (u.pathname === '/__film/shot.json') return await route.fulfill({ contentType: 'application/json', body: JSON.stringify(shot) });
        if (u.pathname.startsWith(headers)) return await route.fulfill({ status: 200, body: generation.header, contentType: 'application/octet-stream' });
        if (u.pathname.startsWith(streamPath)) {
          const a = live.answer(u.pathname.slice(streamPath.length), pageMs()), range = /^bytes=0-(\d+)$/.exec(q.headers().range ?? '');
          return await route.fulfill(range && a.status === 200 ? { ...a, status: 206, body: a.body.subarray(0, Number(range[1]) + 1), headers: { ...a.headers, 'content-range': `bytes 0-${range[1]}/${a.body.length}` } } : a);
        }
        const a = answerFile(u.pathname, q.resourceType() === 'document');
        if (hold && q.resourceType() === 'document') await wait(hold * 1000);
        if (!a) { if (!NO_SITE.test(u.pathname)) missing.add(u.pathname); return await route.fulfill({ status: 404, headers: cors, body: '' }); }
        const body = a.body ?? readFileSync(a.file), worker = /worker[^/]*\.js$/i.test(u.pathname);
        return await route.fulfill({ status: 200, headers: { ...cors, 'cache-control': 'no-store' }, contentType: a.type ?? typeOf(a.file), body: worker ? workerClock(pageMs(), stood === null) + workerAnswers + body : body });
      } catch (e) { if (!/closed|handled/i.test(String(e))) errors.push(`answering ${u.pathname}: ${String(e).slice(0, 200)}`); }
    });
    await page.clock.install({ time: clock0 });
    await page.addInitScript(PRESERVE);
    await page.addInitScript(SEEDED);
    await page.addInitScript(ASKED);
    const params = new URLSearchParams(query), room = lead - RUN_IN_S - STEADY_S - SETTLE_S;
    hour ??= params.get('hour');
    for (const [k, v] of Object.entries({ track: '/__film/shot.json', dpr: '1', weather: params.get('weather') ?? 'clear', hour, ...(past ? {} : { eye, at }), 'camera-seed': String(seed) })) if (v) params.set(k, v);
    await page.goto(`${SITE}/w/${WORLD}/?${params}`, { waitUntil: 'commit' });
    const arrived = await page.waitForFunction(worldArrived, null, { polling: 250, timeout: past ? 180_000 : Math.max(5_000, room * 1000) }).then(() => (Date.now() - began) / 1000, () => null);
    if (arrived === null) throw Error(`the page had not arrived ${room} s after it was opened: a longer --lead (missing: ${[...missing].slice(0, 5).join(', ') || 'nothing'}; ${errors[0] ?? 'no error'})`);
    log(`arrived after ${arrived.toFixed(1)} s`);
    // the page's bar takes some of the window: grown until the picture itself has the asked size
    const drawn = await page.evaluate(() => { const c = document.querySelector('canvas[aria-label="Live 3D view of the world"]'); return c && [c.clientWidth, c.clientHeight]; });
    if (!drawn) throw Error('the page shows no world');
    if (drawn[0] !== width || drawn[1] !== height) await page.setViewportSize({ width: 2 * width - drawn[0], height: 2 * height - drawn[1] });
    await page.waitForFunction(() => !!window.__soulsShot, null, { polling: 250, timeout: 30_000 });
    if (past) { if (!(await page.evaluate(() => window.__soulsShot.cue()))) throw Error('the span is not in the recorded history'); await wait(2500); }
    const gl = await page.evaluate(() => { const c = document.createElement('canvas').getContext('webgl2'), x = c?.getExtension('WEBGL_debug_renderer_info'); return x ? c.getParameter(x.UNMASKED_RENDERER_WEBGL) : null; });
    // from the run-in on the clock is stepped, whatever the machine did before it. The run-in is not kept: the page's pace
    // settles in it, and Broadcast is at work when the film begins (a range of the past begins on its first picture)
    // Before it the page is stepped too, its camera still: its playhead goes toward its place by half in 1.4 s, so by then it
    // is where it would be however the page loaded (live-clock.ts CATCH_S), to the last digit.
    const runIn = past ? 0 : RUN_IN, stop = past ? Math.round(pageMs()) + 1000 : startMs - runIn * STEP_MS, first = stop + runIn * STEP_MS;
    const steady = past ? [] : steadySteps(), mark = stop - 500 - (steady.at(-1) ?? 0);
    if (!past) await wait(Math.max(0, mark - pageMs() - 1000));
    if (!past && pageMs() > mark) throw Error('the page was ready too late to be stepped in: a longer --lead');
    stood = past ? stop : mark; await page.clock.pauseAt(stood);
    const tell = () => page.evaluate((t) => { (window.__filmClock ??= new BroadcastChannel('film-clock')).postMessage(t); }, stood);
    /** The part that is due is in the page's view of the world, not only asked for, before the next picture is drawn: else it
     *  is one picture later now and then, and the page's playhead with it (4 s at most: then it is late, and said so).
     *  A still world's word is waited for too, and then for what the page's workers make of it. */
    let late = 0, had = 0;
    const inHand = async () => {
      const due = live.known(stood);
      for (let i = 0; due !== null && due > had; i++) { had = await page.evaluate(() => window.__soulsV2?.newestTo ?? 0); if (due > had) { if (i > 800) { late++; return; } await wait(5); } }
      await within(page.evaluate(() => window.__filmWorkers()), 20_000, 'the work of the page\'s workers');
    };
    await tell(); if (!past) await inHand();

    const names = await page.evaluate(() => Object.fromEntries([...(window.__soulsV2?.souls?.values() ?? [])].map((s) => [s.entityId, s.name])));
    const ff = encoder('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', `1000/${STEP_MS}`, '-c:v', 'mjpeg', '-i', '-', '-an', '-map_metadata', '-1', ...VIDEO, '-movflags', '+faststart', out]);
    open.push(ff);
    const s0 = Date.now();
    for (const ms of steady) { const next = mark + ms; await page.clock.fastForward(next - stood); stood = next; await tell(); await inHand(); }
    if (steady.length) log(`stepped in, ${((Date.now() - s0) / steady.length).toFixed(0)} ms a step`);
    // (half a second is left for making the film's Broadcast)
    await page.evaluate(() => window.__soulsShot.play());
    // the shot's own Broadcast is made in the next picture. It begins with no shot before it, and with its planner loaded
    const mounts = () => page.evaluate(() => (window.__soulsBroadcastLog ?? []).filter((l) => l.ev === 'mount').at(-1)?.t ?? 0), before = await mounts();
    let made = before;
    if (!past) {
      for (let i = 0; await mounts() === before; i++) { if (i === 9) throw Error('the page made no Broadcast for the film'); stood += 50; await page.clock.fastForward(50); await tell(); await inHand(); }
      made = await mounts();
      await wait(1000);
      await page.evaluate(() => { if (window.__soulsRundown) window.__soulsRundown.length = 0; });
    }
    // the page says itself who directs, before the run-in (a new director's code may still be loading), before the first picture and after the last
    let asked = askedOf(query); const found = await within(broadcastsIn(context, page), 60_000, 'looking for the page\'s Broadcast'), directs = async (filmed) => { const d = await within(found.ask(filmed), 60_000, 'asking the page for its director'); if (asked === null && d !== 'unknown' && !/ without /.test(d)) asked = d; if (d !== asked) throw Error(`the page's director is ${d}, not ${asked ?? 'one it names'}`); return d; };
    /** (the page's log keeps its last 50 entries, so this is asked every 5 s) */
    const still = async () => { if (await mounts() > made) throw Error('the page made another Broadcast during the film'); };
    for (let i = 0; ; i++) { try { await directs(false); break; } catch (e) { if (i === 5) throw e; await wait(1000); } }
    const n = Math.round(seconds * FPS), often = Math.round(5 * FPS), wall = [], track = [], souls = [];
    let t0 = Date.now(), paced = 0;
    // where the page draws each Soul, every 5 s: a page that caught up wrongly shows one elsewhere (pair.mjs compares two)
    const drawnAt = () => page.evaluate((names) => { const all = window.__soulsEntity?.transportFrame?.().entities ?? {}; return Object.fromEntries(Object.keys(names).flatMap((id) => (all[id]?.p ? [[id, [...all[id].p].map((v) => +v.toFixed(2))]] : []))); }, names);
    for (let i = -runIn; i < n; i++) {
      const f0 = Date.now(), next = first + i * STEP_MS + 1;
      // one jump, one picture (`fastForward` runs what is due once: one animation frame)
      await page.clock.fastForward(next - stood); stood = next;
      await tell(); if (!past) await inHand();
      if (i < 0) { if (!past && i % often === 0) await still(); continue; }
      if (i === 0) { await directs(true); if (runIn) log(`run in, ${((Date.now() - t0) / runIn).toFixed(0)} ms a step`); t0 = Date.now(); }
      const f = await page.evaluate(() => { const c = document.querySelector('canvas[aria-label="Live 3D view of the world"]'); return { jpeg: c.toDataURL('image/jpeg', 0.95), at: window.__soulsEntity?.depictedTick ?? null, cam: window.__soulsRundown?.at(-1), looks: window.__soulsBroadcastEmptyGate?.paced === true }; }).then(({ jpeg, at, cam, looks }) => ({ jpeg, looks, at: [at, ...(cam?.eye1 ?? []), ...(cam?.look1 ?? [])] }));
      await ff.write(Buffer.from(f.jpeg.slice(f.jpeg.indexOf(',') + 1), 'base64'));
      if (f.looks) paced++;
      track.push(f.at); if (i % often === 0 || i === n - 1) { souls.push([+(i / FPS).toFixed(2), await drawnAt()]); if (!past) await still(); }
      wall.push(Date.now() - f0);
      if (i % (2 * often) === 0) log(`${(i / FPS).toFixed(0)} of ${seconds} s, ${((Date.now() - t0) / (i + 1)).toFixed(0)} ms a picture`);
    }
    await ff.end();
    const took = (Date.now() - t0) / 1000, director = await directs(true), rundown = await page.evaluate(() => window.__soulsRundown ?? []), choices = await page.evaluate(() => (window.__soulsBroadcastCuts ?? []).map(({ t, key }) => ({ t, key })));
    const list = shotList(rundown, { startMs: first, seconds, names });
    // Broadcast's own records cover the film, or something else moved the camera
    const idle = nothingChosen(choices, { startMs: first, seconds }), left = unexplained(list, idle, seconds);
    if (left > 1) throw Error(`Broadcast did not choose the picture for ${left} of ${seconds} s: its shots are ${list.map((r) => `${r.t0} to ${r.t1} s`).join(', ') || 'none'}`);
    wall.sort((a, b) => a - b);
    const run = { schema: 'souls-film/1', recording: { name: basename(recording), stream: generation.id }, build: buildOf(build), query, director, seed: past ? fromTick : seed, camera_seed: seed, past, from, to, from_us: startMs * 1000, lead, run_in_s: runIn / FPS, eye: past ? null : eye, at: past ? null : at, hold_s: hold, hour, weather: params.get('weather'), size, fps: FPS, video: VIDEO.join(' '), gl, browser: browser.version(), arrived_s: +arrived.toFixed(1),
      ms_a_picture: { p50: wall[wall.length >> 1], p95: wall[Math.floor(wall.length * .95)], max: wall.at(-1) }, filmed_in_s: +took.toFixed(1), paced: +(paced / n).toFixed(4), parts_late: late, errors, missing: [...missing].slice(0, 40) };
    run.nothing_chosen = idle; run.pictures = pictures(out, track); run.souls = souls; run.names = names;
    writeFileSync(`${out}.list.json`, JSON.stringify({ seconds, cuts: cutsOf(list), nothing_chosen: idle, shots: list }, null, 1));
    writeFileSync(`${out}.track.json`, JSON.stringify(track));
    run.sha256 = sumOf(out); run.beside = { list: sumOf(`${out}.list.json`), track: sumOf(`${out}.track.json`) };
    writeFileSync(`${out}.run.json`, JSON.stringify(run, null, 1));
    return { run, list };
  } finally { await browser.close(); }
}

// (not awaited at the top: a module this one loads later, and which loads it, would wait for it without end)
async function main() {
  const a = process.argv.slice(2), opt = (k, d = null) => { const i = a.indexOf(`--${k}`); return i >= 0 ? a[i + 1] : d; };
  if (!opt('recording') || !opt('out') || opt('to') === null) { console.error(readFileSync(new URL(import.meta.url), 'utf8').split('\n').slice(3, 6).map((l) => l.replace(/^\/\/ ?/, '')).join('\n')); process.exit(2); }
  const span = { from: Number(opt('from', 0)), to: Number(opt('to')) };
  const { run, list } = await noted(opt('takes'), { recording: basename(resolve(opt('recording'))), ...span, director: askedOf(opt('query', '')) ?? undefined }, () => film({ recording: opt('recording'), ...span, out: opt('out'), query: opt('query', ''), seed: Number(opt('seed', 1)), ...(opt('build') ? { build: opt('build') } : {}), lead: Number(opt('lead', LEAD_S)), hour: opt('hour'), size: opt('size', '1280x720'), past: a.includes('--past'), gpu: opt('gpu'), eye: opt('eye', '0,60,60'), at: opt('at', '0,0,0'), hold: Number(opt('hold', 0)), ...(opt('deadline') ? { deadline: Number(opt('deadline')) } : {}), log: (s) => console.error(`film: ${s}`) }));
  console.log(JSON.stringify({ out: opt('out'), pictures: run.pictures, ms_a_picture: run.ms_a_picture, filmed_in_s: run.filmed_in_s, parts_late: run.parts_late, shots: list.length, cuts: cutsOf(list), errors: run.errors.length }));
}
if (isMain(import.meta.url)) main().catch((e) => { console.error(e); process.exit(1); });  // (a take given up may still hold something open)
