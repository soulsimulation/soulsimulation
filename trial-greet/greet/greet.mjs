// node greet.mjs [cams|ab] [scene…]: two Souls greet each other, the page's own bodies, 30 pictures a second, real speed.
// cams: today's code from two cameras. ab: before (../before) and after beside each other, the near camera.
import { build } from 'esbuild'; import { readFileSync, mkdirSync, rmSync, existsSync } from 'node:fs'; import { basename, dirname, join } from 'node:path';
import { resolvePlaywright } from '../../tools/playtest/lib/platform.mjs';
const here = import.meta.dirname, root = join(here, '../..'), rigs = join(root, 'mars/viewer/public/modular/environment'), W = 720, H = 540, [mode = 'cams', ...only] = process.argv.slice(2), ab = mode === 'ab';
const bundle = async (name, old) => (await build({ entryPoints: [join(here, 'view.ts')], bundle: true, write: false, format: 'iife', globalName: name, platform: 'browser', target: 'es2024', define: { 'import.meta.env': '{}' }, loader: { '.json': 'json', '.glsl': 'text' }, logLevel: 'error', nodePaths: [join(root, 'apps/web/node_modules'), join(root, 'mars/viewer/node_modules')],
  plugins: [{ name: 'old', setup(b) { if (old) b.onLoad({ filter: /(engine-view|v2-engine)\/[\w-]+\.ts$/ }, (a) => existsSync(join(here, '../before', basename(a.path))) ? { contents: readFileSync(join(here, '../before', basename(a.path)), 'utf8'), loader: 'ts', resolveDir: dirname(a.path) } : undefined); } }] })).outputFiles[0].text;
const after = await bundle('After', false), before = ab ? await bundle('Before', true) : '';
const b = await resolvePlaywright().chromium.launch({ headless: true, channel: process.env.FILM_CHANNEL ?? 'chromium', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
setTimeout(async () => { console.log('time over'); await b.close().catch(() => {}); process.exit(3); }, 14 * 60_000).unref();
try {
  const page = await (await b.newContext({ viewport: { width: W * 2, height: H + 40 }, deviceScaleFactor: 1 })).newPage(); page.on('pageerror', (e) => console.log('page error', String(e).slice(0, 300))); page.on('console', (m) => { if (m.type() === 'error') console.log('console', m.text().slice(0, 200)); });
  await page.route('**/*', (r) => { const u = new URL(r.request().url()), f = u.pathname.startsWith('/humanoid/') ? join(rigs, '..', u.pathname) : join(rigs, u.pathname.replace('/rig/', '')); if (u.pathname === '/') return r.fulfill({ contentType: 'text/html', body: `<body style="margin:0;background:#222;color:#fff;font:600 19px system-ui"><div style="display:flex;height:40px;align-items:center"><div id=a style="width:${W}px;text-align:center"></div><div id=b style="width:${W}px;text-align:center"></div></div><canvas id=x width=${W} height=${H}></canvas><canvas id=y width=${W} height=${H}></canvas><style>canvas{float:left}</style>` }); return /^\/(rig|humanoid)\//.test(u.pathname) && existsSync(f) ? r.fulfill({ body: readFileSync(f), contentType: 'model/gltf-binary' }) : r.fulfill({ status: 404, body: '' }); });
  await page.goto('http://film.test/'); if (ab) await page.addScriptTag({ content: before }); await page.addScriptTag({ content: after });
  const names = await page.evaluate(async (ab) => { if (ab) await Before.load(); await After.load(); return Object.keys(After.scenes); }, ab); console.log('loaded', names.length);
  for (const name of names.filter((n) => !only.length || only.includes(n))) {
    const out = join(here, 'out', name); rmSync(out, { recursive: true, force: true }); mkdirSync(out, { recursive: true });
    const [from, until] = await page.evaluate(([name, W, H, ab]) => { const s = After.scenes[name], a = document.getElementById('a'), b = document.getElementById('b'); a.textContent = ab ? 'before: ' + s.say : s.say; b.textContent = ab ? 'after: ' + s.say : 'from close by';
      const r = (id) => (window.__r ??= {})[id] ??= After.renderer(document.getElementById(id), W, H); window.__s?.forEach((x) => x.dispose()); const near = { ...s, camera: [s.camera[1]] };
      window.__s = ab ? [Before.stage(near, W, H), After.stage(near, W, H)] : [After.stage(s, W, H)]; window.__draw = ab ? (t) => { window.__s[0].draw([r('x')], t); window.__s[1].draw([r('y')], t); } : (t) => window.__s[0].draw([r('x'), r('y')], t); return [s.from, s.until]; }, [name, W, H, ab]);
    const n = Math.round((until - from) * 30); for (let i = -4; i < n; i++) { await page.evaluate((t) => window.__draw(t), from + i / 30); if (i >= 0) await page.screenshot({ path: join(out, String(i).padStart(4, '0') + '.jpg'), type: 'jpeg', quality: 93 }); }
    console.log(name, n, 'pictures'); }
} finally { await b.close(); }
