#!/usr/bin/env node
// What fills the time until everything of the look is there (#10581), on a Linux machine with NVIDIA cards, headless: one
// first visit of a world's page as this checkout builds it, then repeat visits, each opened anew. The world, its stream and its
// files come from the real servers, as for any visitor who only looks; the page's own files come from the build. Nothing is sent.
//   node tools/look-proof/first-picture/run.mjs --world <address> --dist <built page, with source maps> --out <dir> [--visits 3] [--once] [--trace] [--hour 18:48] [--query '...'] [--card 0]
// --count: one more visit at the end, slowed, that counts what is worked out, linked or sent more than once.
// --noclay: the world's files hold nothing the look makes anew in clay; nobody waits for it.
// --once: whatever the look works out, it works out at once and lets everybody wait (window.__lookAtOnce), until all is there.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { browsersPath, resolvePlaywright } from '../../playtest/lib/platform.mjs';
import { serveBuild } from '../serve.mjs';
import { counted, inclusive, namer, table, until } from './table.mjs';
const { values: o } = parseArgs({ options: { world: { type: 'string' }, dist: { type: 'string' }, out: { type: 'string' }, name: { type: 'string', default: 'run' }, visits: { type: 'string', default: '3' }, once: { type: 'boolean' }, trace: { type: 'boolean' }, count: { type: 'boolean' }, noclay: { type: 'boolean' }, plain: { type: 'boolean' }, template: { type: 'string' }, bin: { type: 'string' }, pkg: { type: 'string' }, quiet: { type: 'string', default: '2500' }, hour: { type: 'string', default: '18:48' }, card: { type: 'string', default: '0' }, query: { type: 'string', default: 'look=next&dpr=1' } } });
const say = (...a) => console.log(new Date().toTimeString().slice(0, 8), ...a), OUT = resolve(o.out), dist = resolve(o.dist), mapOf = (f) => { try { return JSON.parse(readFileSync(join(dist, 'assets', `${f}.map`), 'utf8')); } catch { return null; } }, ALL = o.plain ? ['card gone'] : ['card gone', 'ground, whole', 'far land', 'plants', ...(o.noclay ? [] : ['clay'])];
let world = null; if (o.template) { const { startOldPage } = await import('../../playtest/arena/new-engine/old-page.mjs'); mkdirSync(OUT, { recursive: true }); world = await startOldPage({ template: resolve(o.template), dir: join(OUT, 'world'), pkg: resolve(o.pkg), bin: resolve(o.bin), timeoutMs: 400_000, log: (l) => say('world:', String(l).slice(0, 160)) }); o.world = world.page; say('world ready'); }
function told(r) {
  const T = r.there, all = ALL, end = Math.max(...all.map((k) => T[k] ?? Infinity)), stop = Number.isFinite(end) ? end : r.pictures.at(-1);
  const w = (n) => String(n).padStart(7), out = [`\n${r.name}: load ${r.load}, everything there ${Number.isFinite(end) ? `${(end / 1000).toFixed(1)} s` : `NOT YET at ${(stop / 1000).toFixed(1)} s (missing ${all.filter((k) => T[k] === undefined).join(', ')})`}, card gone ${((T['card gone'] ?? NaN) / 1000).toFixed(1)} s`];
  out.push(`there after s: ${Object.entries(T).sort((a, b) => a[1] - b[1]).map(([k, v]) => `${k} ${(v / 1000).toFixed(1)}`).join(', ')}`, `the page's marks: ${r.marks.map(([k, v]) => `${k} ${(v / 1000).toFixed(1)}`).join(', ')}`);
  out.push(`shaders: ${r.programs} asked for (${r.kinds} texts); time inside the calls, ms: ${Object.entries(r.card).sort((a, b) => b[1] - a[1]).map(([k, v]) => `${k} ${Math.round(v)}`).join(', ')}; sent: pictures ${(r.shapes.texture / 1e6).toFixed(0)} MB, shapes ${(r.shapes.buffer / 1e6).toFixed(0)} MB`);
  out.push(`workers: ${r.workers.map((x) => `${x.name} from ${x.first} to ${x.last}, busy ${Math.round(x.busy)}, ${x.answered}/${x.asked} answers`).join(' | ')}`, `longest holds: ${r.long.filter(([t]) => t < stop).sort((a, b) => b[1] - a[1]).slice(0, 8).map(([t, d]) => `${d} ms at ${(t / 1000).toFixed(1)} s`).join(', ')}`, `the processor until everything is there, ms:`);
  for (const x of until(r.rows, stop, r.offset).slice(0, 26)) out.push(`${w(x.ms)}  ${x.stretch.padEnd(34)} from ${((x.from - r.offset) / 1000).toFixed(1)} to ${((x.by.findLastIndex((y) => y > 1) * 500 + 500 - r.offset) / 1000).toFixed(1)} s   ${x.most.slice(0, 2).join(' | ')}`);
  if (r.gpu) out.push(`the card's own process, ms by half second: ${r.gpu.by.join(' ')}`, `  most: ${r.gpu.most.slice(0, 12).map(([n, v]) => `${Math.round(v)} ${n}`).join(', ')}`);
  return out.join('\n');
}

/** What ran more than once, by the time it took in the visit before; and what was linked, sent or asked twice with the same content. */
async function again(page, ran, one) {
  const src = new Map(), text = (url) => { const f = url.split('/').pop().split('?')[0]; if (!src.has(f)) { try { src.set(f, readFileSync(join(dist, 'assets', f), 'utf8')); } catch { src.set(f, null); } } return src.get(f); }, n = counted(ran, namer(mapOf), text), own = namer(mapOf);
  const rows = [...spent.ms].map(([name, ms]) => ({ name, ms: Math.round(ms), n: n.get(name) ?? 0 })).filter((x) => x.ms >= 15 && x.n > 1 && /rendering|LiveWorld|World|look|gen-mesh|engine/.test(x.name)).sort((a, b) => b.ms - a.ms).slice(0, 160); one.ran = rows;
  console.log('\nran more than once: ms with all it calls (the visit before), times'); for (const x of rows) console.log(String(x.ms).padStart(7), String(x.n).padStart(9), x.name.split('/').slice(-3).join('/'));
  const t = await page.evaluate(() => window.__first.told()); for (const k of Object.keys(t)) for (const x of t[k].most) x.what = x.what.split(' ').map((w) => { const m = /^([\w-]+\.js):(\d+):(\d+)$/.exec(w); return m ? own({ url: m[1], functionName: '', lineNumber: m[2] - 1, columnNumber: m[3] - 1 }).trim().split('/').slice(-2).join('/') : w; }).join(' < ');
  one.twice = t; for (const [k, x] of Object.entries(t)) { console.log(`\n${k}: ${x.sent} times, ${x.kinds} different; ${(x.bytes / 1e6).toFixed(1)} MB, ${(x.again / 1e6).toFixed(1)} MB of it again`); for (const m of x.most) console.log(`  ${m.n} times ${(m.bytes / 1e6).toFixed(2)} MB  ${m.what}`); }
}
/** Who sent which shape how often, and what was drawn aside how often. */
async function shapes(page, one) {
  const own = namer(mapOf), names = new Map(), ours = (stack, n = 3) => { const key = `${n} ${stack}`; if (!names.has(key)) names.set(key, stack.split(' ').filter((w) => /:\d+:\d+$/.test(w)).map((w) => { const [f, l, c] = w.split(/:(?=\d)/); return own({ url: f, functionName: '', lineNumber: l - 1, columnNumber: c - 1 }).trim(); }).filter((x) => !/node_modules|three\/(src|build)|first-picture|\.js$/.test(x)).map((x) => x.split('/').slice(-2).join('/')).slice(0, n).join(' < ')); return names.get(key); };
  const t = await page.evaluate(() => window.__first.shapesTold()), p = await page.evaluate(() => window.__first.passesTold()), MB = (n) => (n / 1e6).toFixed(1).padStart(7), rest = Math.max(...ALL.map((k) => one.there[k] ?? 0)), group = (rows, key) => { const m = new Map(); for (const r of rows) { const k = key(r), h = m.get(k); if (!h) m.set(k, { ...r, by: [...r.by] }); else { h.n += r.n; h.bytes += r.bytes; h.buffers += r.buffers; h.from = Math.min(h.from, r.from); h.to = Math.max(h.to, r.to); r.by.forEach((x, i) => h.by[i] = (h.by[i] ?? 0) + x); } } return [...m.values()].sort((a, b) => b.bytes - a.bytes); };
  for (const r of t.rows) { r.mark = ours(r.mark); r.made = ours(r.made.replace(/^drawn /, ''), 4); } one.shapesBy = t.rows; const line = (r) => `${MB(r.bytes)} MB ${String(r.n).padStart(6)} times ${String(r.buffers).padStart(5)} shapes ${(r.from / 1000).toFixed(0).padStart(3)}-${(r.to / 1000).toFixed(0)} s  ${r.how}${r.whole ? '' : ' (a piece)'}`;
  console.log(`\nshapes sent: ${MB(t.all)} MB in ${t.sends} sends; names from ${(t.countedFrom / 1000).toFixed(1)} s on; everything there at ${(rest / 1000).toFixed(1)} s`); for (const how of new Set(t.rows.map((r) => r.how))) console.log(line(group(t.rows.filter((r) => r.how === how), () => how)[0]));
  console.log(`by 5 s, MB: ${Array.from({ length: 16 }, (_, i) => t.rows.reduce((n, r) => n + (r.by[i] ?? 0), 0)).map((x) => (x / 1e6).toFixed(0)).join(' ')}`, '\nby whose they are:'); for (const r of group(t.rows, (r) => `${r.name.split(': ')[0]}|${r.how}`).slice(0, 45)) console.log(line(r), ' ', r.name.split(': ')[0]);
  console.log('\nby who marked or made them:'); for (const r of group(t.rows, (r) => `${r.how}|${r.mark || r.made}`).slice(0, 40)) console.log(line(r), ' ', r.mark || r.made, ' e.g.', r.name);
  const by = new Map(); for (const x of p) { const k = `${x.where} | ${ours(x.stack, 4)}`, h = by.get(k) ?? { n: 0, draws: 0, corners: 0, sizes: new Set(), times: [] }; h.n += x.n; h.draws += x.draws; h.corners += x.corners; h.sizes.add(x.size); h.times.push(...x.times); by.set(k, h); }
  one.passes = [...by].map(([k, h]) => ({ k, n: h.n, before: h.times.filter((t) => t <= rest).length, draws: h.draws, corners: h.corners, sizes: [...h.sizes].slice(0, 8), from: Math.min(...h.times), to: Math.max(...h.times), times: h.times.sort((a, b) => a - b).slice(0, 400) })).sort((a, b) => b.corners - a.corners);
  console.log('\npictures drawn: times (until everything is there), draws, million corners, from-to s, sizes, by whom'); for (const x of one.passes.slice(0, 50)) console.log(String(x.n).padStart(6), `(${x.before})`.padStart(8), String(x.draws).padStart(8), (x.corners / 1e6).toFixed(1).padStart(9), `${(x.from / 1000).toFixed(0)}-${(x.to / 1000).toFixed(0)}`.padStart(7), x.sizes.join(','), ' ', x.k);
}
/** Every process below this one. */
function ours() {
  const rows = execFileSync('ps', ['-eo', 'pid=,ppid='], { encoding: 'utf8' }).trim().split('\n').map((l) => l.trim().split(/\s+/).map(Number)), mine = new Set([process.pid]);
  for (let grew = true; grew;) { grew = false; for (const [pid, up] of rows) if (!mine.has(pid) && mine.has(up)) { mine.add(pid); grew = true; } } return mine;
}
/** Throws when a process of ours is on a card that is not the allowed one. */
function guard(where) {
  const mine = ours(), on = execFileSync('nvidia-smi', ['-q', '-x'], { encoding: 'utf8' }).split('<gpu id=').slice(1).map((g, i) => ({ card: i, usedMB: Number(/<fb_memory_usage>[\s\S]*?<used>(\d+)/.exec(g)?.[1]), busy: /<gpu_util>([^<]*)/.exec(g)?.[1], mine: [...g.matchAll(/<process_info>[\s\S]*?<pid>(\d+)<\/pid>/g)].filter((m) => mine.has(+m[1])).length }));
  say('cards', where, JSON.stringify(on)); if (on.some((c) => c.mine && !o.card.split(',').map(Number).includes(c.card))) throw Error('our browser is on another card: closed');
}
mkdirSync(OUT, { recursive: true }); browsersPath(); const { chromium } = resolvePlaywright(), salt = `${Math.floor(Math.random() * 1e6) + 1e5}.5`, all = [], origin = new URL(o.world).origin; let browser, spent = null;
const down = async () => { await browser?.close().catch(() => {}); browser = null; await world?.stop().catch(() => {}); world = null; }; for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
try {
  guard('before'); browser = await chromium.launch({ channel: 'chromium', headless: true, args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
  { const p = await browser.newPage(), by = await p.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2'), x = gl?.getExtension('WEBGL_debug_renderer_info'); gl?.clear(gl.COLOR_BUFFER_BIT); gl?.finish(); return gl && gl.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : gl.RENDERER); }); say('drawn by', by); guard('blank page'); if (!/NVIDIA/.test(by ?? '')) throw Error('not on a graphics card'); await p.close(); }
  for (let v = 0; v <= Number(o.visits) + (o.count ? 1 : 0); v++) {
    const counts = v > Number(o.visits);
    const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, serviceWorkers: 'block', locale: 'en-US' }); await serveBuild(ctx, { world: o.world, dist });
    await ctx.route(`${origin}/__blank`, (r) => r.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html>' }));
    await ctx.addInitScript({ content: `window.__firstSalt=${JSON.stringify(salt)};window.__firstCount=${counts};window.__lookAtOnce=${!!o.once};\n${readFileSync(new URL('./inpage.js', import.meta.url), 'utf8')}\n${readFileSync(new URL('./inpage-count.js', import.meta.url), 'utf8')}\n${readFileSync(new URL('./inpage-more.js', import.meta.url), 'utf8')}\n${readFileSync(new URL('./inpage-links.js', import.meta.url), 'utf8')}` }); const page = await ctx.newPage(); page.on('pageerror', (e) => say('page error', String(e.message).slice(0, 200)));
    await page.goto(`${origin}/__blank`); const cdp = await ctx.newCDPSession(page), whole = await browser.newBrowserCDPSession(), events = []; whole.on('Tracing.dataCollected', ({ value }) => { for (const e of value) if (e.ph === 'X' || e.name === 'thread_name' || e.name === 'process_name') events.push({ pid: e.pid, tid: e.tid, ts: e.ts, dur: e.dur, name: e.name, args: e.ph === 'M' ? e.args : undefined }); });
    if (o.trace) await whole.send('Tracing.start', { transferMode: 'ReportEvents', traceConfig: { includedCategories: ['gpu', 'toplevel', 'disabled-by-default-gpu.service'], recordMode: 'recordUntilFull' } });
    await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 500 }); await cdp.send('Profiler.start'); if (counts) await cdp.send('Profiler.startPreciseCoverage', { callCount: true, detailed: false }); const started = Date.now(), load = +loadavg()[0].toFixed(0);
    await page.goto(`${o.world}?appcdn=0&hour=${o.hour}&${o.query}`, { waitUntil: 'commit', timeout: 60_000 });
    const done = () => page.evaluate((all) => all.every((k) => window.__first.there[k] !== undefined), ALL), from = Date.now(); let since = 0;
    while (Date.now() - from < 75_000) { await page.waitForTimeout(250); if (await done()) { since ||= Date.now(); if (!counts && Date.now() - since > Number(o.quiet)) break; } else since = 0; }
    if (!v) guard('page open'); const ran = counts ? (await cdp.send('Profiler.takePreciseCoverage')).result : null; const { profile } = await cdp.send('Profiler.stop'); let gpu = null;
    if (o.trace) { const end = new Promise((r) => whole.once('Tracing.tracingComplete', r)); await whole.send('Tracing.end'); await end; gpu = card(events); }
    const r = await page.evaluate(() => { const { there, card, sent, workers, long, pictures, shapes, programs, kinds, origin, links } = window.__first, drawn = {}; window.__soulsEntity?.scene?.traverse?.((m) => { if (m.isMesh && /^eden-/.test(m.material?.name ?? '')) { const d = drawn[m.material.name] ??= { meshes: 0, corners: 0, triangles: 0 }; d.meshes++; d.corners += m.geometry.attributes.position?.count ?? 0; d.triangles += (m.geometry.index?.count ?? 0) / 3; } });
      return { links, there, card, sent, workers, long, pictures, shapes, programs, kinds, origin, drawn, marks: performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)]) }; });
    const one = { name: `${o.name}: ${counts ? 'the visit that counts (slowed)' : v ? `repeat visit ${v}` : 'first visit'}`, once: !!o.once, load, offset: Math.round(r.origin - started), rows: table(profile, namer(mapOf)), ...r, gpu }; all.push(one); console.log(told(one)); { const own = namer(mapOf), L = r.links, gone = r.there['card gone'] ?? Infinity, by = (w) => w.split(' ').map((x) => { const m = /^([\w-]+\.js):(\d+):(\d+)$/.exec(x); return m ? own({ url: m[1], functionName: '', lineNumber: m[2] - 1, columnNumber: m[3] - 1 }).trim().split('/').slice(-1)[0] : x; }).filter((x) => !/^(WebGL|three)/.test(x)).slice(0, 5).join(' < '), s = (x) => x === null ? '    -' : (x / 1000).toFixed(1).padStart(5), before = L.filter((x) => x.linked < gone);
      console.log(`links: ${L.length}, before the card goes ${before.length}; of these never drawn by then ${before.filter((x) => x.drawn === null || x.drawn > gone).length}, thrown away undrawn ${before.filter((x) => x.gone !== null && x.drawn === null).length}; with the look's text ${before.filter((x) => x.look).length}; same text twice ${L.length - new Set(L.map((x) => x.hash)).size}`); for (const x of L) { x.by = by(x.by); console.log(` ${s(x.linked)} ${s(x.ready)} ${s(x.drawn)} ${s(x.gone)} ${String(x.chars).padStart(7)} ${x.look ? 'look' : 'bare'} ${x.type} ${x.name} | ${x.by}`); } } if (!counts) spent = { ms: inclusive(profile, namer(mapOf)), whole: profile.samples.length };
    if (counts) { await again(page, ran, one); await shapes(page, one); one.more = await page.evaluate(() => window.__first.moreTold()); console.log('\nMORE', JSON.stringify(one.more, null, 1)); } console.log('the dome drawn:', JSON.stringify(r.drawn));
    await page.screenshot({ path: join(OUT, `${o.name}-${v}.jpg`), type: 'jpeg', quality: 80 }).catch((e) => say('no picture', String(e).slice(0, 120))); await ctx.close(); writeFileSync(join(OUT, `${o.name}.json`), JSON.stringify(all));
  }
} catch (e) { say('FAILED', String(e.stack).slice(0, 700)); process.exitCode = 1; } finally { await down(); say('all closed'); process.exit(); }
/** What the browser's own process for the card did: time by half second, and by name, each without what it calls. */
function card(events) {
  const names = new Map(events.filter((e) => e.name === 'process_name').map((e) => [e.pid, e.args?.name])), mine = events.filter((e) => e.dur && /GPU/i.test(names.get(e.pid) ?? '')).sort((a, b) => a.ts - b.ts || b.dur - a.dur); if (!mine.length) return null;
  const t0 = mine[0].ts, by = [], most = new Map(), open = new Map(); for (const e of mine) { const k = e.tid, stack = open.get(k) ?? []; while (stack.length && stack.at(-1).ts + stack.at(-1).dur <= e.ts) stack.pop(); most.set(e.name, (most.get(e.name) ?? 0) + e.dur / 1000); if (stack.length) most.set(stack.at(-1).name, most.get(stack.at(-1).name) - e.dur / 1000); else { const c = Math.floor((e.ts - t0) / 5e5); by[c] = (by[c] ?? 0) + e.dur / 1000; } stack.push(e); open.set(k, stack); }
  return { by: Array.from(by, (x) => Math.round(x ?? 0)), most: [...most].sort((a, b) => b[1] - a[1]).slice(0, 25) };
}
