#!/usr/bin/env node
// What the look costs on this computer, with its graphics card at full speed (#10507). docs/testing.md, "Look proof".
// The browser does not wait for the screen, so the time from picture to picture is what a picture costs. Each setting is read
// between two readings of the whole look, for a card gets slower as it warms. Every reading is written at once, and the run
// ends itself after --minutes, whatever happens. Where the browser draws without a graphics card nothing is timed.
import { createRequire } from 'node:module';
import { appendFileSync, mkdirSync, readFileSync } from 'node:fs';
import { cpus, loadavg } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { median, parseArgs, shotUrl, WORLDS } from './plan.mjs';
import { serveBuild } from './serve.mjs';

/** In the hall and before the front, at eye level. */
export const PLACES = { hall: { eye: [-32, -0.6, 8], at: [20, 5, 2] }, front: { eye: [-45, 0.35, 125], at: [5, 13, 20] } };
/** What is taken out, one at a time. */
export const PARTS = {
  'air off': { air: { beams: 0, glow: 0, specks: 0, haze: 0 } },
  'soft darkening off': { occlusion: { strength: 0 } },
  'panes off': { subjects: { glass: [] } },
};
/** The settings in order: `null` is the whole look, 'light' the level for weak cards, 'size' the whole look with the pixels of
 *  that level; `false` is look off, last because the look needs long to be whole again. */
export function plan(rounds = 1) {
  const parts = [['light', 'light'], ['only its size', 'size'], ...Object.entries(PARTS)], steps = [['whole', null]];
  for (let r = 0; r < rounds; r++) for (const p of r % 2 ? parts.slice().reverse() : parts) steps.push(p, ['whole', null]);
  return [...steps, ['look off', false], ['whole', null]];
}
/** Milliseconds a picture: the median of means of 12, because the shadows are drawn only every second or third picture. */
export function pace(times) { const m = []; for (let i = 0; i + 12 <= times.length; i += 12) m.push(times.slice(i, i + 12).reduce((x, y) => x + y) / 12); return median(m.length ? m : times); }
/** Each setting against the whole look right before and after it at the same place. */
export function table(rows) {
  const out = ['| place | setting | ms a picture | whole look before, after | saves |', '|---|---|---|---|---|'], f = (x) => x.toFixed(1);
  rows.forEach((r, i) => {
    if (r.name === 'whole') return;
    const beside = [rows[i - 1], rows[i + 1]].filter((x) => x?.name === 'whole' && x.place === r.place).map((x) => x.ms); if (!beside.length) return;
    out.push(`| ${r.place} | ${r.name} | ${f(r.ms)} | ${beside.map(f).join(', ')} | ${f(beside.reduce((x, y) => x + y) / beside.length - r.ms)} |`);
  });
  return out.join('\n');
}
/** Drawn by the processor, or not at all. */
export const noCard = (name) => /swiftshader|llvmpipe|softpipe|software|no webgl/i.test(name);

async function main(argv) {
  const opt = (k, d) => { const i = argv.indexOf(`--${k}`); return i < 0 ? d : argv[i + 1]; };
  const dist = resolve(opt('dist', 'apps/web/dist')), out = resolve(opt('out', '.local/look-speed/rows.jsonl')), minutes = Number(opt('minutes', 15)), rounds = Number(opt('rounds', 1)), hour = opt('hour', '17:10'), size = [1920, 1080];
  if (!(minutes > 0 && rounds > 0)) throw Error('--minutes and --rounds are numbers above 0');
  const t0 = Date.now(), left = () => minutes * 60_000 - (Date.now() - t0), say = (...a) => console.log(`${((Date.now() - t0) / 1000).toFixed(0).padStart(4)} s `, ...a), rows = [];
  mkdirSync(dirname(out), { recursive: true }); readFileSync(join(dist, 'index.html'));
  const write = (row) => { appendFileSync(out, `${JSON.stringify({ ...row, load: +loadavg()[0].toFixed(1), at: new Date().toISOString() })}\n`); return row; };
  const { chromium } = createRequire(new URL('../../apps/web/package.json', import.meta.url))('@playwright/test');
  const browser = await chromium.launch({ channel: 'chromium', headless: true, args: ['--ignore-gpu-blocklist', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : []), '--disable-gpu-vsync', '--disable-frame-rate-limit'] });
  const end = setTimeout(() => { say(`ends: ${minutes} minutes are over`); console.log(table(rows)); setTimeout(() => process.exit(4), 5000); void browser.close().finally(() => process.exit(4)); }, Math.max(1000, left()));
  try {
    const first = await browser.newPage(), card = await first.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2'), x = gl?.getExtension('WEBGL_debug_renderer_info'); return gl ? String(gl.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : gl.RENDERER)) : 'no WebGL 2'; });
    await first.close(); write({ name: 'card', card, processor: cpus()[0]?.model }); say(card);
    if (noCard(card)) { say('no graphics card: nothing is timed'); process.exitCode = 3; return; }
    for (const [place, v] of Object.entries(PLACES)) {
      if (left() < 90_000) { say(`no time left for ${place}`); break; }
      const page = { address: WORLDS.dome, hour, views: [{ name: place, ...v }] }, o = { ...parseArgs([]), size, query: 'merged=1' };
      const ctx = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: 1, serviceWorkers: 'block', colorScheme: 'light', reducedMotion: 'no-preference' });
      await ctx.addInitScript({ path: fileURLToPath(new URL('./inpage.js', import.meta.url)) });
      await serveBuild(ctx, { world: page.address, dist });
      const tab = await ctx.newPage(); tab.on('pageerror', (e) => say('page error:', String(e).slice(0, 200)));
      await tab.goto(shotUrl(page, o, 'next'), { waitUntil: 'commit', timeout: 60_000 }); await tab.waitForFunction(() => window.__shotReady === true, null, { timeout: 180_000 });
      await tab.evaluate(async (v) => { const P = window.__lookProof; P.scene(); P.gap = 0; P.aim({ ...v, fov: 45 }); window.__shotCamera = { ...v, lifted: 0, closer: 0, raised: 0 }; await window.__soulsLookNext.set(true); }, v);
      say(`${place} is open`); await tab.waitForTimeout(20_000);
      let was = null;
      for (const [name, patch] of plan(rounds)) {
        if (left() < 25_000) { say(`no time left at ${place}, ${name}`); break; }
        await tab.evaluate(async (p) => { const L = window.__soulsLookNext, word = typeof p === 'string'; await L.values(null); await L.level(p === 'light' ? 'light' : 'full'); window.__lookProof.renderer().setPixelRatio(word ? 0.8 : 1); if (p && !word) await L.values(p); await L.set(p !== false); }, patch);
        await tab.waitForTimeout(patch === false || was === false ? 12_000 : 4000); was = patch;
        const got = await tab.evaluate((ms) => new Promise((done) => {
          const P = window.__lookProof, times = []; let last = 0, began = 0;
          const go = () => { const n = P.now(); if (began) times.push(n - last); else began = n; last = n; if (n - began < ms) requestAnimationFrame(go); else { const c = P.renderer().domElement; done({ times, size: `${c.width}x${c.height}` }); } };
          requestAnimationFrame(go);
        }), 2500);
        rows.push(write({ place, hour, name, ms: +pace(got.times).toFixed(2), pictures: got.times.length, longest: Math.round(Math.max(...got.times)), size: got.size }));
        say(`${place}, ${name}: ${rows.at(-1).ms} ms a picture`);
      }
      await ctx.close();
    }
  } finally { clearTimeout(end); await browser.close().catch(() => {}); }
  console.log(`\n${table(rows)}\n`); say('done');
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main(process.argv.slice(2)).catch((e) => { console.error(`speed: ${e.message}`); process.exit(1); });
