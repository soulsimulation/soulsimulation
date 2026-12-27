// Trial, never merged (#10991): Build's box alone, on plain grounds (snow, a white floor, sand, grass), near, small and far; no engine, no world.
import { createServer } from 'node:http';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createRequire } from 'node:module';
const [, , src, out, tag] = process.argv, web = resolve(src, 'apps/web'), req = createRequire(join(web, 'package.json'));
const vite = await import(req.resolve('vite').replace(/index\.cjs$/, 'dist/node/index.js')).catch(() => import(req.resolve('vite')));
mkdirSync(out, { recursive: true });
const entry = join(web, 'l17-plain.ts');
writeFileSync(entry, `import * as THREE from 'three';
import { EditPreview } from './src/god-ui/edit-preview.ts';
const r = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true }); r.setSize(1200, 640); document.body.append(r.domElement); r.setScissorTest(true);
const grounds = [['snow', 0xf4f8fb], ['white floor', 0xffffff], ['sand', 0xc9b48f], ['grass', 0x6d9c3c]] as const;
const views = [['near', [1.8, 0.9, 0.7], 7], ['a cup', [0.09, 0.1, 0.09], 4], ['a chair far off', [0.5, 0.9, 0.5], 45]] as const;
let q: (() => void)[] = [];
for (const [j, [, size, far]] of views.entries()) for (const [i, [, colour]] of grounds.entries()) for (const [k, state] of (['aim', 'asked', 'refused'] as const).entries()) {
  const s = new THREE.Scene(); s.background = new THREE.Color(colour); const g = new THREE.Mesh(new THREE.PlaneGeometry(400, 400).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: colour })); s.add(g);
  const cam = new THREE.PerspectiveCamera(40, 100 / 213, 0.1, 500); cam.position.set(far * 0.25, far * 0.45, far); cam.lookAt(0, size[1] / 2, 0);
  const steps: (() => void)[] = [], e = new EditPreview({ scene: () => s, drawn: () => undefined, frame: (f) => { steps.push(f); return 0; }, stop: () => {}, now: () => 0 });
  const b = { at: [0, 0, 0] as [number, number, number], yaw: 0.35, size: [...size] as [number, number, number] };
  if (state === 'aim') e.aim(b); else { e.ask(b); if (state === 'refused') e.refused(); }
  for (const f of steps.splice(0)) f();
  const x = (i * 3 + k) * 100, y = 640 - (j + 1) * 213; r.setViewport(x, y, 100, 213); r.setScissor(x, y, 100, 213); r.render(s, cam);
}
(window as unknown as { ready: boolean }).ready = true;`);
const server = await vite.createServer({ root: web, configFile: false, logLevel: 'warn', plugins: [{ name: 'p', configureServer(s) { s.middlewares.use('/plain.html', (_q, a) => { a.setHeader('content-type', 'text/html'); a.end('<body style="margin:0"><script type="module" src="/l17-plain.ts"></script>'); }); } }] });
await server.listen();
const { chromium } = await import(req.resolve('playwright')), b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
try { const p = await b.newPage({ viewport: { width: 1200, height: 640 }, deviceScaleFactor: 1 }); p.on('pageerror', (e) => console.log('page:', String(e))); p.on('console', (m) => console.log('console:', m.text()));
  await p.goto(new URL('plain.html', Object.values(server.resolvedUrls).flat()[0]).href); await p.waitForFunction(() => window.ready, null, { timeout: 60000 }); await p.screenshot({ path: join(out, `plain-${tag}.png`) }); console.log('done', tag); }
finally { await b.close(); await server.close(); }
