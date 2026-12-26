// node film.mjs [scene…] : each scene drawn by the page's own bodies, before and after beside each other, 30 pictures a second, real speed
import { build } from 'esbuild'; import { readFileSync, mkdirSync, rmSync, existsSync } from 'node:fs'; import { basename, dirname, join } from 'node:path'; import { spawnSync } from 'node:child_process';
import { resolvePlaywright } from '../../tools/playtest/lib/platform.mjs';
const here = import.meta.dirname, root = join(here, '../..'), rigs = join(root, 'mars/viewer/public/modular/environment');
const L = 1.2, W = 640, H = 480;
const SCENES = {
  alone: { say: 'alone, left hand, then right', bodies: [{ x: 0, z: 0, to: 0, moves: [['wave', 0, L, 1], ['wave', 2.6, L, 2]] }], camera: [3.2, 1.5, 0.5, 0, 1.05, 0, 36], from: -.6, until: 5 },
  partner: { say: 'two wave to each other', bodies: [{ x: 0, z: -1, to: 90, moves: [['wave', 0, L, 1, 1]] }, { x: 0, z: 1, to: -90, moves: [['wave', .35, L, 2, 0]] }], camera: [4.4, 1.6, 0, 0, 1.0, 0, 38], from: -.6, until: 3 },
  greeting: { say: 'a greeting: wave, clap, bow, one after the other', bodies: [{ x: 0, z: -.9, to: 90, moves: [['wave', 0, L, 2, 1], ['clap', L, 1.6], ['bow', L + 1.6, 1.8]] }, { x: 0, z: .9, to: -90, moves: [['wave', 0, L, 2, 0], ['clap', L, 1.6], ['bow', L + 1.6, 1.8]] }], camera: [4.4, 1.6, .4, 0, 1.0, 0, 38], from: -.6, until: 5.4 },
  seated: { say: 'seated', bodies: [{ x: 0, z: 0, to: -90, seated: true, moves: [['wave', 0, L, 1], ['wave', 2.4, L, 2]] }], camera: [3.0, 1.3, .8, 0, .85, 0, 36], from: -.6, until: 4.6 },
  cup: { say: 'a cup in the other hand', bodies: [{ x: 0, z: -.6, to: 0, holds: 2, moves: [['wave', 0, L, 1]] }, { x: 0, z: .6, to: 0, holds: 1, moves: [['wave', .4, L, 2]] }], camera: [3.8, 1.5, 0, 0, 1.0, 0, 38], from: -.6, until: 3.2 },
  sizes: { say: 'the smallest and the tallest of ten', bodies: [{ x: 0, z: -.7, to: 0, look: 8, moves: [['wave', 0, L, 1], ['wave', 2.4, L, 2]] }, { x: 0, z: .7, to: 0, look: 4, moves: [['wave', .3, L, 2], ['wave', 2.7, L, 1]] }], camera: [4.2, 1.5, 0, 0, 1.0, 0, 40], from: -.6, until: 4.6 },
  ten: { say: 'ten bodies, right hand, then left', bodies: Array.from({ length: 10 }, (_, i) => ({ x: i < 5 ? 0 : -1.3, z: (i % 5 - 2) * 1.05 + (i < 5 ? -.26 : .26), to: 0, look: i, moves: [['wave', (i % 5) * .08, L, 2], ['wave', 2.4 + (i % 5) * .08, L, 1]] })), camera: [6.6, 2.1, 0, -.4, 1.1, 0, 40], from: -.5, until: 4.5 },
  both: { say: 'both hands, standing and seated', bodies: [{ x: 0, z: .62, to: 0, look: 1, moves: [['wave', 0, L, 1], ['wave', 2, L, 2], ['wave', 8, L, 2], ['bow', 8 + L, 1.6]] }, { x: 0, z: -.62, to: -90, look: 7, seated: true, moves: [['wave', 4, L, 2], ['wave', 6, L, 1]] }], camera: [3.7, 1.5, 0, 0, 1.0, 0, 38], from: -.6, until: 10.9 },
  far: { say: '15 m away', bodies: [{ x: 0, z: 0, to: 0, moves: [['wave', 0, L, 1], ['wave', 2.4, L, 2]] }], camera: [15, 1.6, 0, 0, 1.2, 0, 40], from: -.6, until: 4.4 },
  passing: { say: 'while somebody walks past', bodies: [{ x: 0, z: 0, to: 0, moves: [['wave', .6, L, 2]] }, { x: 1.1, z: -3.2, to: 90, walk: [0, 1.35, -1.2] }], camera: [5.2, 1.6, .6, 0, 1.0, 0, 40], from: -.4, until: 3.6 },
};
const bundle = async (name, old) => (await build({ entryPoints: [join(here, 'scene.ts')], bundle: true, write: false, format: 'iife', globalName: name, platform: 'browser', target: 'es2024', define: { 'import.meta.env': '{}' }, loader: { '.json': 'json', '.glsl': 'text' }, logLevel: 'error', nodePaths: [join(root, 'apps/web/node_modules'), join(root, 'mars/viewer/node_modules')],
  plugins: [{ name: 'old', setup(b) { if (old) b.onLoad({ filter: /engine-view\/(humans|rig|activity-poses|wave-blend)\.ts$/ }, (a) => ({ contents: readFileSync(join(here, '../before', basename(a.path)), 'utf8'), loader: 'ts', resolveDir: dirname(a.path) })); } }] })).outputFiles[0].text;
const [before, after] = await Promise.all([bundle('Before', true), bundle('After', false)]);
const b = await resolvePlaywright().chromium.launch({ headless: true, channel: process.env.FILM_CHANNEL ?? 'chromium', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
setTimeout(async () => { console.log('time over'); await b.close().catch(() => {}); process.exit(3); }, 12 * 60_000).unref();
try {
  const page = await (await b.newContext({ viewport: { width: W * 2, height: H + 40 }, deviceScaleFactor: 1 })).newPage(); page.on('pageerror', (e) => console.log('page error', String(e).slice(0, 300))); page.on('console', (m) => { if (m.type() === 'error') console.log('console', m.text().slice(0, 200)); });
  await page.route('**/*', (r) => { const u = new URL(r.request().url()), f = u.pathname.startsWith('/humanoid/') ? join(rigs, '..', u.pathname) : join(rigs, u.pathname.replace('/rig/', '')); if (u.pathname === '/') return r.fulfill({ contentType: 'text/html', body: `<body style="margin:0;background:#222;color:#fff;font:600 19px system-ui"><div style="display:flex;height:40px;align-items:center"><div id=a style="width:${W}px;text-align:center"></div><div id=b style="width:${W}px;text-align:center"></div></div><canvas id=x width=${W} height=${H}></canvas><canvas id=y width=${W} height=${H}></canvas><style>canvas{float:left}</style>` }); return /^\/(rig|humanoid)\//.test(u.pathname) && existsSync(f) ? r.fulfill({ body: readFileSync(f), contentType: 'model/gltf-binary' }) : r.fulfill({ status: 404, body: '' }); });
  await page.goto('http://film.test/'); await page.addScriptTag({ content: before }); await page.addScriptTag({ content: after });
  console.log('loaded', await page.evaluate(async () => { await Before.load(); await After.load(); return 'both'; }));
  for (const [name, s] of Object.entries(SCENES).filter(([n]) => process.argv.length < 3 || process.argv.includes(n))) {
    const out = join(here, 'out', name); rmSync(out, { recursive: true, force: true }); mkdirSync(out, { recursive: true });
    await page.evaluate(([s, W, H]) => { document.getElementById('a').textContent = 'before: ' + s.say; document.getElementById('b').textContent = 'after: ' + s.say;
      const r = (id) => (window.__r ??= {})[id] ??= After.renderer(document.getElementById(id), W, H); window.__s?.forEach((x) => x.dispose()); window.__s = [Before.stage(r('x'), s, W, H), After.stage(r('y'), s, W, H)]; }, [s, W, H]);
    const n = Math.round((s.until - s.from) * 30); for (let i = -4; i < n; i++) { await page.evaluate((t) => window.__s.forEach((x) => x.draw(t)), s.from + i / 30); if (i >= 0) await page.screenshot({ path: join(out, String(i).padStart(4, '0') + '.jpg'), type: 'jpeg', quality: 95 }); }
    const r = spawnSync('ffmpeg', ['-v', 'error', '-y', '-framerate', '30', '-i', join(out, '%04d.jpg'), '-c:v', 'libx264', '-crf', '18', '-pix_fmt', 'yuv420p', join(here, 'out', name + '.mp4')]); console.log(name, n, 'pictures', r.status, String(r.stderr).slice(0, 200));
  }
} finally { await b.close(); }
