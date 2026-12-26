// Draws per frame of one world at one kept moment, two builds by turns: node draws.mjs <world address> <before dist> <after dist> <out>
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { shotUrl } from '../look-proof/plan.mjs';
import { serveBuild } from '../look-proof/serve.mjs';
import { answerFrom, fillFrom, Kept } from '../look-proof/kept.mjs';
const [address, before, after, out] = process.argv.slice(2), dists = { before: resolve(before), after: resolve(after) }; mkdirSync(out, { recursive: true });
const { chromium } = createRequire(new URL('../../apps/web/package.json', import.meta.url))('@playwright/test');
const views = [{ name: 'eden-out', eye: [140, 16, 62], at: [95, 3, 5] }, { name: 'eden-room', eye: [78, 1.7, -4], at: [70, 1.2, -10] }, { name: 'eden-over', eye: [120, 45, 75], at: [70, 0, -10] }];
const browser = await chromium.launch({ channel: 'chromium', headless: true, args: ['--ignore-gpu-blocklist', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : [])] });
const rows = [];
async function visit(arm, tier, mode, dir, n) {
  const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, serviceWorkers: 'block', colorScheme: 'light' });
  await ctx.addInitScript({ path: fileURLToPath(new URL('../look-proof/inpage.js', import.meta.url)) });
  const world = mode === 'keep' ? Kept.make(dir, address) : Kept.open(dir), k = mode === 'keep' ? { answer: await fillFrom(ctx, world) } : await answerFrom(ctx, world);
  const served = await serveBuild(ctx, { world: address, dist: dists[arm], ask: k.answer, clock: k.clock }), tab = await ctx.newPage(), errors = [];
  tab.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
  const o = { weather: 'clear', tier, query: '' }, page = { address, hour: '12:00', views };
  await tab.goto(shotUrl(page, o, null), { waitUntil: 'commit', timeout: 60_000 });
  await tab.waitForFunction(() => window.__shotReady === true, null, { timeout: 180_000 }); await tab.waitForTimeout(8000);
  await tab.evaluate(async () => { const P = window.__lookProof; P.scene(); P.gap = 8; await P.waitFrames(5); });
  for (const v of views) {
    await tab.evaluate(async (v) => { const P = window.__lookProof; P.aim({ eye: v.eye, at: v.at, fov: 45 }); window.__shotCamera = { eye: v.eye, at: v.at, lifted: 0, closer: 0, raised: 0 }; await P.waitFrames(30); }, v);
    await tab.waitForTimeout(4000);
    // per drawn frame, not per callback: a slow machine has many callbacks that draw nothing. Counted until two counts in a row agree.
    const once = () => tab.evaluate(async () => { const P = window.__lookProof, e = window.__soulsEntity, i = (e.renderer ?? P.renderer()).info; await P.waitFrames(2); i.autoReset = false; i.reset(); const f0 = P.frames; await P.waitFrames(60); const n = P.frames - f0, s = e.stats?.() ?? {};
      const o = { draws: +(i.render.calls / n).toFixed(1), triangles: Math.round(i.render.triangles / n), frames: n, entities: s.entities, instances: s.instances, instanceDraws: s.instanceDraws, geometries: i.memory.geometries }; i.autoReset = true; return o; });
    let r = await once(), tries = 1; const all = [r.draws]; for (; tries < 8; tries++) { await tab.waitForTimeout(1500); const q = await once(), same = Math.abs(q.draws - r.draws) <= 1; r = q; all.push(q.draws); if (same) break; } r.all = all;
    if (mode !== 'keep') rows.push({ arm, tier, n, view: v.name, ...r });
    console.log(`${mode} ${arm} ${tier} ${n} ${v.name}`, JSON.stringify(r));
    if (mode !== 'keep' && n === 1) await tab.screenshot({ path: join(out, `${v.name}-${tier}-${arm}.jpg`), type: 'jpeg', quality: 85 });
  }
  console.log('   files from the build', served.fromBuild, 'from the site', served.fromSite.length, 'not kept', JSON.stringify([...(world.missing ?? [])].slice(0, 4).map((u) => u.split('?')[0].split('/').slice(-2).join('/'))), 'errors', JSON.stringify(errors.slice(0, 3)));
  if (mode === 'keep') console.log(world.save(), 'answers kept');
  await ctx.close();
}
try {
  for (const tier of ['full', 'phone']) { const dir = resolve(process.env.RUNNER_TEMP ?? out, `kept-${tier}`); await visit('before', tier, 'keep', dir, 0); for (const n of [1, 2]) for (const arm of n === 1 ? ['before', 'after'] : ['after', 'before']) await visit(arm, tier, 'kept', dir, n); }
} finally { await browser.close(); writeFileSync(join(out, 'draws.json'), JSON.stringify(rows, null, 1)); }
const mean = (a) => a.reduce((x, y) => x + y, 0) / a.length;
console.log('\n| view | tier | before | after | change |\n|---|---|---|---|---|');
for (const tier of ['full', 'phone']) for (const v of views) { const of = (arm, k = 'draws') => rows.filter((r) => r.tier === tier && r.view === v.name && r.arm === arm).map((r) => r[k]), b = of('before'), a = of('after'); console.log(`| ${v.name} | ${tier} | ${b.join(', ')} | ${a.join(', ')} | ${(mean(a) - mean(b)).toFixed(1)} |`); }
