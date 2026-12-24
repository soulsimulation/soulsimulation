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
// What is on it, in numbers: the Souls and where they stand on the screen; the things; the picture's colours by thirds.
console.log('PAGE:', await js(`(() => { const e = window.__soulsEntity; if (!e) return 'no scene';
  const c = e.camera, at = (p, up) => { const v = c.position.clone().set(p[0], p[1] + up, p[2]).project(c); return [Math.round((v.x + 1) * innerWidth / 2), Math.round((1 - v.y) * innerHeight / 2), v.z < 1]; };
  let meshes = 0, shown = 0; e.layer?.group?.traverse?.((o) => { if (o.isMesh) { meshes++; if (o.visible) shown++; } });
  return JSON.stringify({ souls: (e.residents?.() ?? []).map((r) => ({ metres: r.p.map((x) => +x.toFixed(2)), feet: at(r.p, 0), head: at(r.p, 1.7) })), things: e.layer?.model?.entities?.size ?? null, meshes, shown, calls: e.renderer?.info?.render?.calls, triangles: e.renderer?.info?.render?.triangles, camera: c.position.toArray().map((x) => +x.toFixed(1)) }); })()`));
await ask('Runtime.evaluate', { awaitPromise: true, expression: `(async () => { const i = new Image(); i.src = 'data:image/png;base64,${p.data}'; await i.decode();
  const k = document.createElement('canvas'); k.width = 320; k.height = 200; const g = k.getContext('2d'); g.drawImage(i, 0, 0, 320, 200); const d = g.getImageData(0, 0, 320, 200).data, rows = [];
  for (const [name, y0, y1] of [['top', 0, 66], ['middle', 66, 133], ['bottom', 133, 200]]) { const seen = new Map(); let n = 0, sum = [0, 0, 0];
    for (let y = y0; y < y1; y++) for (let x = 0; x < 320; x++) { const o = (y * 320 + x) * 4, key = [d[o] >> 4, d[o + 1] >> 4, d[o + 2] >> 4].join(); seen.set(key, (seen.get(key) ?? 0) + 1); n++; for (const c of [0, 1, 2]) sum[c] += d[o + c]; }
    rows.push({ third: name, mean: sum.map((v) => Math.round(v / n)), shades: seen.size, commonest: +(Math.max(...seen.values()) / n).toFixed(2) }); }
  window.__colours = JSON.stringify(rows); })()` });
console.log('COLOURS:', await js('window.__colours'));
end(ready ? 0 : 1);
