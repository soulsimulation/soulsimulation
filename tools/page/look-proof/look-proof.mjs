#!/usr/bin/env node
// Matched before and after frames of a world, and what a frame costs, with one command (#9590). docs/testing.md, "Look proof".
import { createRequire } from 'node:module';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { pagesOf, parseArgs, SETS, shotUrl, summary, timed, VIEWS } from './plan.mjs';
import { serveBuild } from './serve.mjs';
import { answerFrom, fillFrom, Kept } from './kept.mjs';
import { takeLock } from './lock.mjs';
import { sheet } from './sheet.mjs';

const HELP = `node tools/page/look-proof/look-proof.mjs [options]
  --dist <dir>            serve this build of apps/web on the real world address (else the page as released)
  --dist-before <dir>     another build for the "before" frames
  --set <names>           ${Object.keys(SETS).join(', ')}
  --view <names>          ${Object.keys(VIEWS).join(', ')}
  --eye x,y,z --at x,y,z  a camera of your own   --fov 45   --world dome|eden|<https address of a world>
  --hour 12:00,22:30      --tier full|phone        --weather clear
  --values 'A={"..."}'    a patch of the look record for an extra column; repeat it for B, C ...
  --time none|first|all|<views>   which views are timed (default: the first of each page)   --frames 120 --repeats 3
  --reload                a page load for each side, even where the page can flip the look itself
  --keep <dir>            save there what the page loads;   --kept <dir>  open it from there: the same moment every time
  --before-only           one column, no switch    --query 'k=v&k=v'  more of the page's own parameters
  --size 1920x1080        --out <dir>              --lock <dir>  shared one-browser-at-a-time folder`;

const t0 = Date.now(), say = (...a) => console.log(`${((Date.now() - t0) / 1000).toFixed(1).padStart(6)} s `, ...a);
const load = () => loadavg()[0].toFixed(1);
const CLOCK_MS = 600_000, SKY_S = 60;   // the instant every run is held at: the page's clock and the sky's seconds

async function openPage(browser, page, o, { dist, look }) {
  const ctx = await browser.newContext({ viewport: { width: o.size[0], height: o.size[1] }, deviceScaleFactor: 1, serviceWorkers: 'block', colorScheme: 'light', reducedMotion: 'no-preference' });   // fresh: no stored state, nobody signed in
  await ctx.addInitScript({ path: fileURLToPath(new URL('./inpage.js', import.meta.url)) });
  const k = o.kept ? await answerFrom(ctx, o.kept) : o.keep ? { answer: await fillFrom(ctx, o.keep) } : {};   // first, so that the build answers before it
  const served = dist ? await serveBuild(ctx, { world: page.address, dist, ask: k.answer, clock: k.clock }) : null, tab = await ctx.newPage(), errors = [];
  tab.on('pageerror', (e) => { errors.push(String(e).slice(0, 300)); say('page error:', String(e).slice(0, 300)); });
  tab.on('console', (m) => { if (m.type() === 'error' || (m.type() === 'warning' && /look|shader|WebGL/i.test(m.text()))) { errors.push(m.text().slice(0, 300)); say(`page ${m.type()}:`, m.text().slice(0, 300)); } });
  await tab.goto(shotUrl(page, o, look), { waitUntil: 'commit', timeout: 60_000 });
  await tab.waitForFunction(() => window.__shotReady === true, null, { timeout: 180_000 });
  await tab.waitForTimeout(1500);
  const clock = await tab.evaluate(async ([c, s]) => { const P = window.__lookProof; P.scene(); P.gap = 8; await P.waitFrames(5); return P.align(c, s); }, [CLOCK_MS, SKY_S]);
  const flips = await tab.evaluate(() => typeof window.__soulsLookNext?.set === 'function');
  say(`${page.world} ${page.hour} open, look=${look}${dist ? `, ${served.fromBuild} files from the build` : ''}`);
  if (o.kept) { say(`${o.kept.from.folder} answers from the kept world, ${o.kept.from.site} files from the site`); if (o.kept.missing.size) say('NOT IN THE KEPT WORLD, answered "not there":', [...o.kept.missing].map((u) => u.slice(0, 160)).join(' ')); }
  if (served?.fromSite.length) say('NOT IN THE BUILD, taken from the site:', [...new Set(served.fromSite)].join(' '));
  return { tab, ctx, clock, flips, errors };
}
const aim = (tab, v, fov) => tab.evaluate(async (v) => {
  const P = window.__lookProof; P.aim({ eye: v.eye, at: v.at, fov: v.fov });
  window.__shotCamera = { eye: v.eye, at: v.at, lifted: 0, closer: 0, raised: 0 };   // the page's own pin, so what it culls and details follows the camera
  await P.step(20, 50); await P.waitFrames(4);
}, { ...v, fov });
const flip = (tab, on) => tab.evaluate(async (on) => { await window.__soulsLookNext.set(on); await window.__lookProof.waitFrames(8); }, on);
const patch = (tab, values) => tab.evaluate(async (v) => { const L = window.__soulsLookNext; await L.values(null); if (v) await L.values(v); await window.__lookProof.waitFrames(8); }, values);
const still = (tab) => tab.evaluate(() => window.__lookProof.still());
const timeOnce = (tab, o) => tab.evaluate((n) => window.__lookProof.time(n), o.frames);

async function main() {
  const o = parseArgs(process.argv.slice(2));
  if (o.help) return console.log(HELP);
  const { chromium } = createRequire(new URL('../../../apps/web/package.json', import.meta.url))('@playwright/test');
  const out = resolve(o.out), pages = pagesOf(o), dist = o.dist && resolve(o.dist), distBefore = o.distBefore ? resolve(o.distBefore) : dist;
  for (const d of [dist, distBefore]) if (d) readFileSync(join(d, 'index.html'));
  mkdirSync(out, { recursive: true });
  if (o.keep || o.kept) { if (new Set(pages.map((p) => p.address)).size > 1) throw Error('--keep and --kept take one world'); if (o.kept) o.kept = Kept.open(resolve(o.kept)); else o.keep = Kept.make(resolve(o.keep), pages[0].address); if (o.kept && o.kept.index.world !== pages[0].address) throw Error(`the kept world is ${o.kept.index.world}`); }
  const release = o.lock ? await takeLock(resolve(o.lock), { say }) : () => {};
  const report = { size: o.size, fov: o.fov, tier: o.tier, weather: o.weather, build: { before: distBefore ? 'a local build' : 'as released', after: dist ? 'a local build' : 'as released' }, values: o.values, shots: [] };
  const browser = await chromium.launch({ channel: 'chromium', headless: true, args: ['--ignore-gpu-blocklist', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : []), '--disable-gpu-vsync', '--disable-frame-rate-limit'] });
  const sheets = [];
  try {
    for (const page of pages) {
      const rows = page.views.map((v) => ({ view: v.name, hour: page.hour, world: page.world, columns: [], times: [], timing: null }));
      const keep = async (i, label, s) => {
        const file = `${page.views[i].name}-${page.hour.replace(':', '')}-${o.tier}-${label.replace(/[^\w.-]+/g, '_')}.png`;
        writeFileSync(join(out, file), Buffer.from(s.png.split(',')[1], 'base64'));
        rows[i].columns.push({ label, file, still: s.still, lens: s.lens });
        if (!s.still) say(`${page.views[i].name} ${label}: something in this picture still moves with the clock held`);
      };
      const after = o.values.length ? o.values : [{ label: 'after', patch: null }];
      let open = await openPage(browser, page, o, { dist: distBefore, look: o.beforeOnly || o.reload || distBefore !== dist ? 'off' : 'next' });
      report.gpu = await open.tab.evaluate(() => window.__lookProof.gpuName());
      const live = !o.beforeOnly && !o.reload && distBefore === dist && open.flips;
      if (!live && !o.beforeOnly && !o.reload && distBefore === dist) { await open.ctx.close(); open = await openPage(browser, page, o, { dist, look: 'off' }); }   // this page cannot flip the look: two loads
      for (const [i, v] of page.views.entries()) {
        const t = Date.now();
        if (live) await flip(open.tab, false);
        await aim(open.tab, v, o.fov); await keep(i, 'before', await still(open.tab));
        if (live) { await flip(open.tab, true); for (const a of after) { if (a.patch) await patch(open.tab, a.patch); await keep(i, a.label, await still(open.tab)); } if (o.values.length) await patch(open.tab, o.values[0].patch); }
        if (timed(o, page, v.name)) {
          const b = [], a = [], l0 = load();
          for (let n = 0; n < o.repeats; n++) { if (live) await flip(open.tab, false); b.push(await timeOnce(open.tab, o)); if (live) { await flip(open.tab, true); a.push(await timeOnce(open.tab, o)); } }
          rows[i].times.push({ before: b, after: a, load: [l0, load()] });
        }
        say(`${v.name} ${page.hour} done in ${((Date.now() - t) / 1000).toFixed(1)} s`);
      }
      rows.forEach((r) => { r.clock = open.clock; r.errors = open.errors; });
      await open.ctx.close();
      if (!live && !o.beforeOnly) {
        open = await openPage(browser, page, o, { dist, look: 'next' });
        for (const [i, v] of page.views.entries()) {
          await aim(open.tab, v, o.fov);
          for (const a of after) { if (a.patch) { if (!open.flips) throw Error('--values needs a page that has the look switch'); await patch(open.tab, a.patch); } await keep(i, a.label, await still(open.tab)); }
          if (timed(o, page, v.name)) { const l0 = load(), a = []; for (let n = 0; n < o.repeats; n++) a.push(await timeOnce(open.tab, o)); rows[i].times.push({ before: [], after: a, load: [l0, load()] }); }
        }
        rows.forEach((r) => { r.errors = [...r.errors, ...open.errors]; });
        await open.ctx.close();
      }
      for (const r of rows) {
        const b = r.times.flatMap((t) => t.before), a = r.times.flatMap((t) => t.after), loads = r.times.flatMap((t) => t.load);
        if (b.length) r.timing = { ...summary(b, a), load: [loads[0], loads.at(-1)], samePage: live };
        delete r.times; report.shots.push(r);
        const ms = r.timing?.interval;
        sheets.push({ out: join(out, `sheet-${r.view}-${r.hour.replace(':', '')}-${o.tier}.png`), cells: r.columns.map((c, n) => ({ file: join(out, c.file), label: `${c.label}${o.beforeOnly ? '' : n ? ' (look on)' : ' (look off)'}  ${r.view} ${r.hour} ${o.tier}${ms && n < 2 && !(n && o.values.length > 1) ? `  ${(n ? ms.after : ms.before)?.toFixed(1)} ms` : ''}` })) });
      }
    }
    for (const s of sheets) await sheet(browser, s.out, s.cells, { columns: s.cells.length, width: s.cells.length > 2 ? 960 : 1280, ratio: o.size[1] / o.size[0] });
    if (sheets.length > 1) await sheet(browser, join(out, `sheet-all-${o.tier}.png`), sheets.flatMap((s) => s.cells), { columns: sheets[0].cells.length, width: 800, ratio: o.size[1] / o.size[0] });
  } finally { await browser.close(); release(); }
  if (o.keep) say(`${o.keep.save()} answers kept in ${o.keep.dir}${o.keep.index.at ? '' : ': NOT WHOLE, the state of the world was never read'}`);
  if (o.kept) report.kept = new Date(o.kept.index.at).toISOString();
  writeFileSync(join(out, 'run.json'), JSON.stringify(report, null, 1) + '\n');
  const lines = ['| view | hour | frame before, ms (p95) | after | change | GPU before, ms | after | change | script change | load average |', '|---|---|---|---|---|---|---|---|---|---|'];
  const f = (x, k) => (x?.[k] == null ? '-' : x[k].toFixed(2)), d = (x) => (x?.delta == null ? '-' : `${x.delta > 0 ? '+' : ''}${x.delta.toFixed(2)} (${x.spread[0]} to ${x.spread[1]})`);
  for (const r of report.shots) if (r.timing) { const { interval: i, gpu: g, cpu: c } = r.timing; lines.push(`| ${r.view} | ${r.hour} | ${f(i, 'before')} (${f(i, 'beforeP95')}) | ${f(i, 'after')} (${f(i, 'afterP95')}) | ${d(i)} | ${f(g, 'before')} | ${f(g, 'after')} | ${d(g)} | ${d(c)} | ${r.timing.load.join(' to ')} |`); }
  if (lines.length > 2) console.log(`\n${o.size.join('x')}, ${o.tier} tier, ${report.gpu.replace(/^ANGLE \(|, Unspecified Version\)$/g, '')}\n${lines.join('\n')}\n`);
  say(`${report.shots.length} views, ${report.shots.filter((r) => r.columns.some((c) => !c.still)).length} with something still moving; sheets and run.json in ${o.out}`);
}
main().catch((e) => { console.error(`look-proof: ${e.message}`); process.exit(1); });
