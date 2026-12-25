// A local world's page with its pictures plain and packed (#10595): the same places in both, a walk away from a thing in small
// steps, and how much the page packed. Inside looks.mjs --run; files into $LOOKS_OUT.
//   node tools/look-proof/packed/drawn.mjs <template> '<name|eye|at|hour;...>' ['<name|from|to|at|hour|steps>']
import { mkdirSync, writeFileSync } from 'node:fs'; import { join, resolve } from 'node:path';
import { startOldPage } from '../../playtest/arena/new-engine/old-page.mjs'; import { resolvePlaywright } from '../../playtest/lib/platform.mjs'; import { waitLive, watchConsole } from '../../first-day/page.mjs';
const [, , template, list, walkOf = ''] = process.argv, out = process.env.LOOKS_OUT, sleep = (ms) => new Promise((r) => setTimeout(r, ms)), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a), facts = { template, arms: {}, errors: [] };
const xyz = (s) => s.split(',').map(Number), cams = list.split(';').filter(Boolean).map((l) => { const [name, eye, at, hour] = l.split('|'); return { name, eye: xyz(eye), at: xyz(at), hour }; });
for (const l of walkOf.split(';').filter(Boolean)) { const [name, from, to, at, hour, steps] = l.split('|'), a = xyz(from), b = xyz(to); for (let i = 0; i < +steps; i++) cams.push({ name: `${name}-${String(i).padStart(2, '0')}`, eye: a.map((x, k) => +(x + (b[k] - x) * i / (steps - 1)).toFixed(4)), at: xyz(at), hour, quick: true }); }
const save = () => writeFileSync(join(out, 'figures.json'), JSON.stringify(facts, null, 1)); mkdirSync(join(out, 'world'), { recursive: true });
let world, browser; const down = async () => { await Promise.race([browser?.close().catch(() => {}), sleep(10_000)]); await Promise.race([world?.stop().catch(() => {}), sleep(20_000)]); }; process.on('SIGTERM', async () => { save(); await down(); process.exit(143); });
const state = (p) => p.evaluate(() => { const s = window.__soulsEntity, i = s.renderer.info; return { textures: i.memory.textures, geometries: i.memory.geometries, drawn: s.layer.drawn.size, programs: i.programs.length }; });
const settle = async (p, ms) => { const t = Date.now(); let was = '', since = t, i; while (Date.now() - t < ms) { i = await state(p); const now = JSON.stringify(i); if (now !== was) { was = now; since = Date.now(); } if (Date.now() - since > 2500 && i.geometries) return i; await sleep(200); } return i; };
const packed = (p) => p.evaluate(() => { const s = window.__packedPictures; return s && { ...s }; });
// One page an hour of the day, its clock and sky held: every place plain, plain again (the control), then the page packs, and every place again.
async function round(hour) {
  const own = cams.filter((v) => v.hour === hour), ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, locale: 'en-US', serviceWorkers: 'block' }); await ctx.addInitScript({ path: new URL('../inpage.js', import.meta.url).pathname }); const p = await ctx.newPage(), con = watchConsole(p);
  await p.addInitScript(() => { let s; Object.defineProperty(window, '__packedPictures', { get: () => s, set: (v) => { s = v; v.hold = true; v.part = 1e7; } }); });
  await p.goto(`${world.page}?shot=1&hour=${hour}&weather=clear&dpr=1&eye=${own[0].eye}&at=${own[0].at}&tex=packed`); await waitLive(p, 90); await p.waitForFunction(() => window.__soulsEntity?.camera, null, { timeout: 90_000 });
  // a world whose last model never comes is looked at all the same, once nothing has changed for a while; the figures say so
  const ready = await p.waitForFunction(() => window.__shotReady === true, null, { timeout: 45_000 }).then(() => true, () => false); await settle(p, 45_000);
  if (!ready) { (facts.late ??= {})[hour] = await p.evaluate(() => ({ title: document.title, ready: window.__shotReady === true, card: performance.getEntriesByName('sim:card-done').length, marks: performance.getEntriesByType('mark').slice(-12).map((m) => `${m.name} ${Math.round(m.startTime)}`), open: performance.getEntriesByType('resource').filter((r) => !r.responseEnd).map((r) => r.name.split('/').pop()).slice(0, 8) })); facts.late[hour].console = con.errors.slice(0, 8).map((e) => String(e).slice(0, 200)); await p.screenshot({ path: join(out, `late-${hour.replace(':', '')}.png`) }).catch(() => {}); say('not ready', JSON.stringify(facts.late[hour])); save(); }
  const go = (v, n) => p.evaluate(async ([v, n]) => { const P = window.__lookProof; P.aim({ eye: v.eye, at: v.at, fov: 45 }); window.__shotCamera = { eye: v.eye, at: v.at, lifted: 0, closer: 0, raised: 0 }; await P.waitFrames(n); }, [v, n]);
  await p.evaluate(() => { const P = window.__lookProof; P.scene(); P.gap = 8; }); for (const v of own) if (!v.quick || v.name.endsWith('-00')) { await go(v, 5); await settle(p, 12_000); }
  await p.evaluate(() => window.__lookProof.align(600_000, 60)); say('stands', hour); const before = await state(p);
  const pass = async (name) => { for (const v of own) { await go(v, v.quick ? 6 : 25); const r = await p.evaluate(() => window.__lookProof.still()); writeFileSync(join(out, `${v.name}-${name}.png`), Buffer.from(r.png.split(',')[1], 'base64')); } say('pass', name, hour); };
  await pass('plain'); await pass('again'); await p.evaluate(() => { window.__packedPictures.hold = false; });
  const t = Date.now(); let came; while (Date.now() - t < 150_000) { came = await packed(p); if (!came.busy) break; await sleep(500); } say('packed', hour, JSON.stringify({ ...came, say: came.say.length }));
  await pass('packed'); facts.arms[hour] = { before, after: await state(p), came: await packed(p) }; facts.errors.push(...con.errors.slice(0, 10).map((e) => `${hour}: ${String(e).slice(0, 200)}`)); save(); await ctx.close();
}
try {
  world = await startOldPage({ template: resolve(template), dir: join(out, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 300_000, log: () => {} }); say('world stands');
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage'] });
  for (const hour of [...new Set(cams.map((v) => v.hour))]) await round(hour);
  say('errors', JSON.stringify(facts.errors).slice(0, 900));
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); facts.failed = String(e).slice(0, 300); process.exitCode = 1; } finally { save(); await down(); process.exit(); }
