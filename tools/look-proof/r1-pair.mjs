// Two builds' pages of the same template beside each other, timed in the order A B B A on one graphics card that is held
// alone: an opening as a visitor's (empty cache), then a frame's cost at each camera.
//   node tools/look-proof/r1-pair.mjs <template name> <other checkout's commit, 12 letters> <frames> <order>
import { spawn, execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { waitLive, watchConsole } from '../first-day/page.mjs';
const ROOT = process.env.LOOKS_ROOT, { idle, take } = await import(join(ROOT, 'bin/line.mjs'));
const [, , name, other, frames = '200', order = 'ABBA'] = process.argv, out = process.env.LOOKS_OUT, t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(7), ...a), rows = [], save = () => writeFileSync(join(out, `pair-${name}.json`), JSON.stringify(rows, null, 1));
const VIEWS = [{ n: 'high', eye: [60, 45, 70], at: [0, 0, 0] }, { n: 'square', eye: [14, 1.75, 18], at: [0, 1.5, 0] }, { n: 'far', eye: [0, 2, 40], at: [0, 3, 200] }];
const B = join(ROOT, 'co', other), here = process.cwd();
const sides = { A: { cwd: join(B, 'src'), env: { ...process.env, ...JSON.parse(readFileSync(join(B, 'ready.json'), 'utf8')).engine } }, B: { cwd: here, env: process.env } };   // A = before, B = after
const kids = [], turns = []; let browser = null;
const stand = (k, s) => new Promise((ok, no) => { const c = spawn(process.execPath, ['tools/look-proof/r1-world.mjs', `tools/look-proof/r1/${name}.json`, join(out, 'world', k)], { cwd: s.cwd, env: { ...s.env, SOULS_HOME: join(process.env.SOULS_HOME, k) }, stdio: ['pipe', 'pipe', 'inherit'] }); kids.push(c); let t = '';
  c.stdout.on('data', (b) => { t += b; const m = /PAGE (\S+)/.exec(t); if (m) ok(m[1]); }); c.on('exit', (n) => no(new Error(`world ${k} ended ${n}`))); });
const down = async () => { await browser?.close().catch(() => {}); browser = null; for (const t of turns) t.release('done'); for (const c of kids) c.stdin.end(); await Promise.race([Promise.all(kids.map((c) => c.exitCode !== null || new Promise((r) => c.on('exit', r)))), sleep(40_000)]); };
const info = (p) => p.evaluate(() => { const s = window.__soulsEntity, r = s?.renderer?.info; return { calls: r?.render.calls, tris: r?.render.triangles, geometries: r?.memory.geometries, textures: r?.memory.textures, drawn: s?.layer?.drawn?.size }; });
const settle = async (p, ms) => { const t = Date.now(); let was = '', since = t, i = {}; while (Date.now() - t < ms) { i = await info(p); const now = `${i.drawn} ${i.geometries} ${i.textures}`; if (now !== was) { was = now; since = Date.now(); } if (Date.now() - since > 3000 && i.geometries) break; await sleep(200); } return { whole: since - t, ...i }; };
const q = (a, k) => +(a.slice().sort((x, y) => x - y)[Math.min(a.length - 1, Math.floor(a.length * k))] ?? NaN).toFixed(2);
let code = 0;
try {
  mkdirSync(out, { recursive: true }); const page = {};
  for (const k of ['A', 'B']) { page[k] = await stand(k, sides[k]); say(k === 'A' ? 'before' : 'after', 'stands'); }
  // the whole line for itself, in one turn, so that both builds meet the same machine; the worlds go back to the cores the
  // builds share, the browser and this script stay on the four that nothing else of ours uses
  const turn = await take({ who: process.env.LOOKS_LANE, run: process.env.LOOKS_RUN, only: 3, alone: true, limitS: 480, say }); turns.push(turn);
  const ps = execFileSync('ps', ['-eo', 'pid=,ppid='], { encoding: 'utf8' }).trim().split('\n').map((l) => l.trim().split(/\s+/).map(Number)), of = new Set(kids.map((c) => c.pid));
  for (let grew = true; grew;) { grew = false; for (const [pid, up] of ps) if (of.has(up) && !of.has(pid)) { of.add(pid); grew = true; } }
  for (const pid of of) try { execFileSync('taskset', ['-apc', '0-17,24-41', String(pid)], { stdio: 'ignore' }); } catch { /* ended */ }
  const launch = (extra) => resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', ...extra], env: { ...process.env, LOOKS_CARD: String(turn.card) } });
  const size = { viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, locale: 'en-US' };
  for (const k of order) {
    const row = { side: k, load: +loadavg()[0].toFixed(1), idle: +(await idle(1500)).toFixed(2), card: execFileSync('nvidia-smi', ['-i', String(turn.card), '--query-gpu=utilization.gpu,clocks.sm,memory.used', '--format=csv,noheader'], { encoding: 'utf8' }).trim(), frames: [] }; rows.push(row);
    browser = await launch([]); let c = await browser.newContext(size), p = await c.newPage(), con = watchConsole(p); const t = Date.now(); await p.goto(page[k], { waitUntil: 'commit' });
    row.cardGoneMs = await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 60_000, polling: 50 }).then(() => Date.now() - t, () => null);
    const o = await settle(p, 45_000); row.wholeMs = row.cardGoneMs + o.whole; row.openInfo = o; row.errors = con.errors.slice(0, 5); await browser.close();
    browser = await launch(['--disable-frame-rate-limit', '--disable-gpu-vsync']); c = await browser.newContext(size); await c.addInitScript({ path: fileURLToPath(new URL('./inpage.js', import.meta.url)) }); p = await c.newPage(); const v0 = VIEWS[0];
    await p.goto(`${page[k]}?shot=1&hour=12:00&weather=clear&eye=${v0.eye}&at=${v0.at}`); await waitLive(p, 60); await p.waitForFunction(() => window.__soulsEntity?.camera, null, { timeout: 60_000 }); await settle(p, 25_000);
    for (const v of VIEWS) { await p.evaluate((v) => { const P = window.__lookProof; P.scene(); P.aim({ eye: v.eye, at: v.at, fov: window.__soulsEntity.camera.fov }); }, v); const s = await settle(p, 10_000), r = await p.evaluate((n) => window.__lookProof.time(n), Number(frames));
      row.frames.push({ n: v.n, frameMs: q(r.interval, 0.5), frame95: q(r.interval, 0.95), frame99: q(r.interval, 0.99), scriptMs: q(r.cpu, 0.5), cardMs: q(r.gpu, 0.5), calls: s.calls, tris: s.tris }); }
    await browser.close(); browser = null; row.idleAfter = +(await idle(1500)).toFixed(2); say('ROW', JSON.stringify(row)); save();
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); code = 1; } finally { save(); await down(); say('all down'); }
process.exit(code);
