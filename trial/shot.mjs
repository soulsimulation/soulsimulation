// TRIAL: one picture of a local world's page, by the Chrome that is here, over its own debugging port. node shot.mjs <url> <png>
import { spawn } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const [url, out] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const bin = process.platform === 'darwin' ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' : 'google-chrome';
const c = spawn(bin, ['--headless=new', '--no-first-run', '--ignore-gpu-blocklist', '--enable-unsafe-swiftshader', ...(process.platform === 'linux' ? ['--use-angle=swiftshader', '--no-sandbox'] : []),
  '--remote-debugging-port=9444', `--user-data-dir=${mkdtempSync(join(tmpdir(), 'shot-'))}`, '--window-size=1280,800', 'about:blank'], { stdio: 'ignore' });
const end = (code) => { c.kill(); process.exit(code); };
let tab;
for (let i = 0; i < 60 && !tab; i++) { await sleep(500); try { tab = (await (await fetch('http://localhost:9444/json')).json()).find((t) => t.type === 'page'); } catch { /* not up */ } }
if (!tab) { console.log('SHOT: no browser'); end(1); }
const ws = new WebSocket(tab.webSocketDebuggerUrl), waits = new Map(), errors = []; let n = 0;
await new Promise((ok) => ws.addEventListener('open', ok));
ws.addEventListener('message', (e) => { const m = JSON.parse(e.data); if (m.id) waits.get(m.id)?.(m.result); else if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description?.slice(0, 200)); });
const ask = (method, params = {}) => new Promise((ok) => { waits.set(++n, ok); ws.send(JSON.stringify({ id: n, method, params })); });
const js = async (expression) => (await ask('Runtime.evaluate', { expression, returnByValue: true }))?.result?.value;
await ask('Runtime.enable'); await ask('Page.enable'); await ask('Page.navigate', { url });
const t0 = Date.now(); let ready = false;
while (!ready && Date.now() - t0 < 240_000) { await sleep(1000); ready = await js('window.__shotReady === true || !!window.__shotReady'); }
console.log(`SHOT: ready=${ready} after ${Math.round((Date.now() - t0) / 1000)} s; gl=${await js('(() => { const g = document.createElement("canvas").getContext("webgl2"); if (!g) return "none"; const d = g.getExtension("WEBGL_debug_renderer_info"); return d ? g.getParameter(d.UNMASKED_RENDERER_WEBGL) : "webgl2"; })()')}; text=${JSON.stringify((await js('document.body.innerText'))?.slice(0, 200))}; errors=${JSON.stringify(errors.slice(0, 5))}`);
const p = await ask('Page.captureScreenshot', { format: 'png' });
writeFileSync(out, Buffer.from(p.data, 'base64')); console.log(`SHOT: ${out} ${p.data.length} base64 characters`);
end(ready ? 0 : 1);
