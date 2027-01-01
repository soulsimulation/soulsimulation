#!/usr/bin/env node
// Is the light of the sky the same? (#10877) Draws the map of the sky's light with the code of this checkout and with that of another commit, for
// four skies, in an empty headless page, reads every level back and prints how far they are apart, and what each cost the page and the card.
//   node tools/page/look-proof/sky-light-compare.mjs <commit> <empty folder for the bundle>
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [commit, out] = process.argv.slice(2), at = 'apps/web/src/rendering/look/environment', dir = resolve(out); mkdirSync(dir, { recursive: true });
const was = execFileSync('git', ['show', `${commit}:${at}/sky-light.ts`], { encoding: 'utf8' }).replaceAll("'../first-picture.ts'", JSON.stringify(resolve(at, '../first-picture.ts'))).replaceAll("'./sky-colours.ts'", JSON.stringify(resolve(at, 'sky-colours.ts')));
writeFileSync(join(dir, 'before.ts'), was);
writeFileSync(join(dir, 'main.ts'), `import * as THREE from 'three'; import { SkyLight as Now } from ${JSON.stringify(resolve(at, 'sky-light.ts'))}; import { SkyLight as Before } from './before.ts';
const col = (r, g, b) => new THREE.Color(r, g, b), sun = (a) => new THREE.Vector2(Math.cos(a), Math.sin(a));
const SKIES = { noon: { zenith: col(0.16, 0.36, 0.8), horizon: col(0.62, 0.74, 0.86), ground: col(0.1, 0.08, 0.05), dusk: col(0, 0, 0), toSun: sun(0) }, 'low sun': { zenith: col(0.12, 0.17, 0.36), horizon: col(0.5, 0.36, 0.3), ground: col(0.06, 0.04, 0.03), dusk: col(0.9, 0.42, 0.14), toSun: sun(0.7) }, 'low sun, other side': { zenith: col(0.12, 0.17, 0.36), horizon: col(0.5, 0.36, 0.3), ground: col(0.06, 0.04, 0.03), dusk: col(0.9, 0.42, 0.14), toSun: sun(3.9) }, night: { zenith: col(0.006, 0.009, 0.02), horizon: col(0.012, 0.016, 0.028), ground: col(0.002, 0.002, 0.002), dusk: col(0, 0, 0), toSun: sun(0) } };
globalThis.compare = () => {
  const renderer = new THREE.WebGLRenderer({ canvas: document.createElement('canvas') }), gl = renderer.getContext(), rows = [], cost = {}; gl.getExtension('EXT_color_buffer_float');
  const read = (light) => { const all = [], size = light.out.width; for (let level = 0; level < 5; level++) for (let face = 0; face < 6; face++) { const n = size >> level, px = new Float32Array(n * n * 4), half = new Uint16Array(n * n * 4); renderer.setRenderTarget(light.out, face, level); gl.readPixels(0, 0, n, n, gl.RGBA, gl.HALF_FLOAT, half); for (let i = 0; i < px.length; i++) px[i] = THREE.DataUtils.fromHalfFloat(half[i]); all.push(px); } renderer.setRenderTarget(null); return all; };
  const wait = () => gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4)); wait();
  const lights = {}; for (const [name, Light] of [['now', Now], ['before', Before]]) { const t = performance.now(), l = lights[name] = new Light(renderer), made = performance.now() - t; l.shape(); l.update(renderer, SKIES.noon, true); renderer.setRenderTarget(null); wait(); cost[name] = { made: +made.toFixed(1), all: +(performance.now() - t).toFixed(1) }; }
  for (const [sky, colours] of Object.entries(SKIES)) { for (const l of Object.values(lights)) l.update(renderer, colours, true); const a = read(lights.now), b = read(lights.before), brightest = Math.max(...b.map((x) => x.reduce((m, v, i) => i % 4 === 3 ? m : Math.max(m, v), 0)));
    for (let level = 0; level < 5; level++) { let most = 0, sum = 0, count = 0, mean = 0, light = 0; for (let face = 0; face < 6; face++) { const x = a[level * 6 + face], y = b[level * 6 + face]; for (let i = 0; i < x.length; i++) if (i % 4 !== 3) { const d = Math.abs(x[i] - y[i]); most = Math.max(most, d); sum += d; mean += x[i] - y[i]; light += y[i]; count++; } } rows.push({ sky, level, most: +(100 * most / brightest).toFixed(2), middle: +(100 * sum / count / brightest).toFixed(3), brighter: +(100 * mean / light).toFixed(3) }); } }
  return { cost, rows, error: gl.getError(), programs: renderer.info.programs.length };
};`);
// the page's own bundler, found where the page keeps it
const vite = await import(pathToFileURL(createRequire(resolve('apps/web/package.json')).resolve('vite')).href);
await vite.build({ configFile: false, root: resolve('apps/web'), logLevel: 'warn', resolve: { alias: { three: resolve('apps/web/node_modules/three') } }, build: { outDir: join(dir, 'made'), emptyOutDir: true, minify: false, rollupOptions: { input: join(dir, 'main.ts'), output: { format: 'iife', entryFileNames: 'main.js' } } } });
const { browsersPath, resolvePlaywright } = await import(pathToFileURL(resolve('tools/playtest/lib/platform.mjs')).href); browsersPath?.();
const b = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--ignore-gpu-blocklist', '--enable-gpu', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : [])] });
try { const p = await b.newPage(); p.on('pageerror', (e) => console.log('page error', String(e).slice(0, 300))); await p.goto('about:blank'); await p.addScriptTag({ content: readFileSync(join(dir, 'made', readdirSync(join(dir, 'made')).find((f) => f.endsWith('.js'))), 'utf8') }); const r = await p.evaluate(() => globalThis.compare()); console.log(JSON.stringify({ cost: r.cost, programs: r.programs, error: r.error })); console.log('in percent of the brightest light of that sky: the farthest point, the middle; and how much brighter all of it is'); for (const x of r.rows) console.log(`${x.sky.padEnd(20)} level ${x.level}  farthest ${x.most} %  middle ${x.middle} %  brighter by ${x.brighter} %`); } finally { await b.close(); }
