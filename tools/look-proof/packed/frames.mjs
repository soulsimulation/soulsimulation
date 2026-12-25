// What a page's frames do while its pictures are packed (#10595): a world as any visitor opens it, with a branch's build laid over it
// (../serve.mjs). Nothing is written, nobody is signed in.
//   node tools/look-proof/packed/frames.mjs --world <address> --dist <build of apps/web> --out <folder> [--view 'eye=x,y,z&at=x,y,z'] [--arrivals 3] [--rest 15] [--most 240]
//  --rest 0: the arrivals alone.  --models <folder of .glb> --page <built by many.mjs>, in place of --world: a page with nothing but these files.
// First the arrivals, plain and packed in turn: the frames of the first 20 s after the start card. Then one page that rests, packs and rests again.
import { execFileSync } from 'node:child_process'; import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'; import { loadavg } from 'node:os'; import { join, resolve } from 'node:path'; import { parseArgs } from 'node:util';
import { browsersPath, launchArgs, resolvePlaywright } from '../../playtest/lib/platform.mjs'; import { buildFile, serveBuild, typeOf } from '../serve.mjs';
const { values: o } = parseArgs({ options: { world: { type: 'string' }, dist: { type: 'string' }, out: { type: 'string' }, view: { type: 'string', default: '' }, models: { type: 'string' }, page: { type: 'string' }, arrivals: { type: 'string', default: '0' }, rest: { type: 'string', default: '15' }, most: { type: 'string', default: '240' } } });
const out = resolve(o.out), sleep = (ms) => new Promise((r) => setTimeout(r, ms)), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a); mkdirSync(out, { recursive: true }); browsersPath();
const browser = await resolvePlaywright().chromium.launch({ args: launchArgs().args }), end = setTimeout(() => { say('ended: took too long'); process.exit(3); }, (Number(o.most) + 250 + Number(o.arrivals) * 140) * 1000);
const sum = (l) => { const s = [...l].sort((a, b) => a - b), at = (q) => +(s[Math.floor(q * (s.length - 1))] ?? NaN).toFixed(1); return { frames: s.length, middle: at(0.5), of100: at(0.99), longest: s.slice(-5).reverse().map((x) => +x.toFixed(1)), over20: s.filter((x) => x > 20).length, over34: s.filter((x) => x > 34).length, over60: s.filter((x) => x > 60).length }; };
// what the browser's own processes hold, MB: on a Mac the graphics card's memory is in the footprint of its 'gpu-process'
const held = () => { try {
  const all = execFileSync('ps', ['-axo', 'pid=,ppid=,command='], { encoding: 'utf8', maxBuffer: 1e8 }).split('\n').map((l) => /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(l)).filter(Boolean).map((m) => ({ pid: +m[1], up: +m[2], what: m[3] })), ours = new Set([process.pid]);
  for (let n = 0; n !== ours.size;) { n = ours.size; for (const x of all) if (ours.has(x.up)) ours.add(x.pid); }
  const r = {}; for (const x of all) { const kind = ours.has(x.pid) && /--type=(gpu-process|renderer)/.exec(x.what)?.[1]; if (!kind) continue;
    let mb = NaN; if (process.platform === 'darwin') { const m = /(\d+(?:\.\d+)?)([KMG])\+?-?\s*$/m.exec(execFileSync('top', ['-l', '1', '-pid', String(x.pid), '-stats', 'mem'], { encoding: 'utf8' }).trim()); if (m) mb = +m[1] * { K: 1 / 1024, M: 1, G: 1024 }[m[2]]; }
    else mb = +(/VmRSS:\s+(\d+)/.exec(readFileSync(`/proc/${x.pid}/status`, 'utf8'))?.[1] ?? NaN) / 1024;
    r[kind] = Math.max(r[kind] ?? 0, Math.round(mb)); }
  if (process.platform === 'linux') r.card = [...execFileSync('nvidia-smi', ['-q', '-x'], { encoding: 'utf8', maxBuffer: 1e8 }).matchAll(/<process_info>[\s\S]*?<pid>(\d+)<\/pid>[\s\S]*?<used_memory>(\d+) MiB<\/used_memory>/g)].filter((m) => ours.has(+m[1])).reduce((n, m) => n + +m[2], 0);
  return r; } catch (e) { return { failed: String(e).slice(0, 120) }; } };
const errors = [], r = { load: loadavg(), arrivals: [], phases: {} };
const save = () => writeFileSync(join(out, 'frames.json'), JSON.stringify(r, null, 1));

// no server: the browser's requests to this made-up address are answered from the folders
const MANY = 'https://models.test/', address = o.models ? MANY : o.world, names = o.models && readdirSync(resolve(o.models)).filter((f) => f.endsWith('.glb')).sort();
async function serveModels(ctx) { const stats = { fromBuild: 0 }; await ctx.route((u) => u.origin === new URL(MANY).origin, (route) => {
  const path = new URL(route.request().url()).pathname; stats.fromBuild++; if (path === '/models.json') return route.fulfill({ json: names });
  const file = path.startsWith('/models/') ? buildFile(resolve(o.models), path.slice(7)) : buildFile(resolve(o.page), path === '/' ? '/index.html' : path) ?? buildFile(resolve(o.dist), path);
  return file ? route.fulfill({ status: 200, contentType: typeOf(file), body: readFileSync(file) }) : route.fulfill({ status: 404, body: '' }); }); return stats; }

async function open(packed, hold) {
  const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, serviceWorkers: 'block' }), served = o.models ? await serveModels(ctx) : await serveBuild(ctx, { world: o.world, dist: resolve(o.dist) }), p = await ctx.newPage();
  p.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
  await p.addInitScript((hold) => {
    let s; Object.defineProperty(window, '__packedPictures', { get: () => s, set: (v) => { s = v; v.hold = hold; } });
    const F = (window.__frames = { list: [], was: 0 }), f = (t) => { if (F.was) F.list.push(t - F.was); F.was = t; requestAnimationFrame(f); }; requestAnimationFrame(f);
    // the moment the start card goes, seen in the page itself: what came before does not count
    const w = setInterval(() => { if (performance.getEntriesByName('sim:card-done').length) { clearInterval(w); F.list.length = 0; } }, 5);
  }, hold);
  await p.goto(`${address}?${[packed && 'tex=packed', 'appcdn=0', o.view].filter(Boolean).join('&')}`, { waitUntil: 'commit', timeout: 60_000 });
  p.on('requestfailed', (q) => { if (errors.length < 20) errors.push('failed ' + q.url().split('/').pop().slice(0, 80)); }); await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 120_000 }); say(packed ? 'packed' : 'plain', 'card gone', served.fromBuild, 'files from the build');
  const state = () => p.evaluate(() => { const s = window.__packedPictures; return s && { ...s, many: window.__many, say: s.say.map((x) => ({ size: `${x.w}x${x.h}`, colour: x.shown, close: x.close, steps: x.levels.map((l) => l[0]).join(' '), far: x.levels[0]?.[1] })) }; });
  return { ctx, p, state, take: () => p.evaluate(() => window.__frames.list.splice(0)) };
}
const brief = (s) => s && { ...s, say: undefined };

try {
  for (let i = 0; i < Number(o.arrivals); i++) for (const packed of i % 2 ? [true, false] : [false, true]) {
    const { ctx, p, state, take } = await open(packed, false); await sleep(20_000);
    const row = { packed, load: loadavg()[0], ...sum(await take()), held: held(), said: brief(await state()) }; r.arrivals.push(row); say(JSON.stringify(row)); save(); if (!i) await p.screenshot({ path: join(out, `arrival-${packed ? 'packed' : 'plain'}.png`) }).catch(() => {}); await ctx.close();
  }
  if (Number(o.rest)) {
  const { p, state, take } = await open(true, true);
  let was = -1, since = Date.now(); const begun = Date.now(); while (Date.now() - begun < 120_000) { const n = (await state())?.waiting ?? -1; if (n !== was) { was = n; since = Date.now(); } if (Date.now() - since > 15_000) break; await sleep(500); }
  say('at rest', JSON.stringify(brief(await state())));
  r.card = await p.evaluate(() => { const g = document.createElement('canvas').getContext('webgl2'), e = g?.getExtension('WEBGL_debug_renderer_info'); return e && g.getParameter(e.UNMASKED_RENDERER_WEBGL); });
  await sleep(2000); await take(); await sleep(Number(o.rest) * 1000); r.phases.before = sum(await take()); r.heldBefore = held(); await take();
  const from = Date.now(); await p.evaluate(() => { if (window.__packedPictures) window.__packedPictures.hold = false; }); let s; while (Date.now() - from < Number(o.most) * 1000) { await sleep(500); s = await state(); (r.freed ??= []).push([+((Date.now() - from) / 1000).toFixed(1), s?.packed ?? 0, Math.round((s?.freed ?? 0) / 1e6)]); if (!s?.busy) break; }
  r.packedInS = +((Date.now() - from) / 1000).toFixed(1); r.phases.packing = sum(await take());
  await sleep(Number(o.rest) * 1000); r.phases.after = sum(await take()); r.heldAfter = held(); r.said = await state(); r.errors = errors.slice(0, 8); r.loadAfter = loadavg();
  save(); await p.screenshot({ path: join(out, 'frames.png') }).catch(() => {}); say(JSON.stringify({ ...r, arrivals: undefined, said: brief(r.said) }, null, 1));
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 600)); process.exitCode = 1; } finally { clearTimeout(end); await Promise.race([browser.close().catch(() => {}), sleep(8000)]); process.exit(); }
