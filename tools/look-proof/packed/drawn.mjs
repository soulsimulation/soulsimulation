// A local world's page drawn with its pictures plain and packed (#10595): the same places in both, a walk away from a thing in small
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
async function arm(name, query, hour) {
  const own = cams.filter((v) => v.hour === hour), ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, locale: 'en-US', serviceWorkers: 'block' }); await ctx.addInitScript({ path: new URL('../inpage.js', import.meta.url).pathname }); const p = await ctx.newPage(), con = watchConsole(p);
  await p.goto(`${world.page}?shot=1&hour=${hour}&weather=clear&dpr=1&eye=${own[0].eye}&at=${own[0].at}${query}`); await waitLive(p, 90); await p.waitForFunction(() => window.__soulsEntity?.camera && window.__shotReady === true, null, { timeout: 90_000 }); await settle(p, 45_000);
  const before = await state(p); let came = null;
  if (query) { await p.evaluate(() => { if (window.__packedPictures) window.__packedPictures.part = 1e7; }); const t = Date.now(); while (Date.now() - t < 70_000) { came = await packed(p); if (came && !came.busy && came.packed) break; await sleep(500); } say(name, hour, 'packed', JSON.stringify({ ...came, say: came?.say.length })); }
  await p.evaluate(async () => { const P = window.__lookProof; P.scene(); P.gap = 8; await P.waitFrames(5); return P.align(600_000, 60); });
  for (const v of own) {
    await p.evaluate((v) => { window.__lookProof.aim({ eye: v.eye, at: v.at, fov: 45 }); window.__shotCamera = { eye: v.eye, at: v.at, lifted: 0, closer: 0, raised: 0 }; }, v); if (!v.quick || v.name.endsWith('-00')) await settle(p, 20_000);
    await p.evaluate(async (n) => { const P = window.__lookProof; await P.step(n, 50); await P.waitFrames(3); }, v.quick ? 3 : 20);
    const r = await p.evaluate(() => window.__lookProof.still()); writeFileSync(join(out, `${v.name}-${name}.png`), Buffer.from(r.png.split(',')[1], 'base64'));
  }
  (facts.arms[name] ??= []).push({ hour, before, after: await state(p), came: query ? await packed(p) : null }); facts.errors.push(...con.errors.slice(0, 10).map((e) => `${name}: ${String(e).slice(0, 200)}`)); save(); say('arm', name, hour, own.length); await ctx.close();
}
try {
  world = await startOldPage({ template: resolve(template), dir: join(out, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 300_000, log: () => {} }); say('world stands');
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage'] });
  for (const hour of [...new Set(cams.map((v) => v.hour))]) for (const [name, query] of [['plain', ''], ['packed', '&tex=packed'], ['again', '']]) await arm(name, query, hour);
  say('errors', JSON.stringify(facts.errors).slice(0, 900));
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); facts.failed = String(e).slice(0, 300); process.exitCode = 1; } finally { save(); await down(); process.exit(); }
