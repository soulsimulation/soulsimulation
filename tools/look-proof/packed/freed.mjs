// Whether the driver gives deleted pictures' memory back (#10595): made, weighed, deleted, weighed; plain and packed. On Linux with an NVIDIA card.
//   node tools/look-proof/packed/freed.mjs
import { execFileSync } from 'node:child_process'; import { browsersPath, launchArgs, resolvePlaywright } from '../../playtest/lib/platform.mjs';
browsersPath(); const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), browser = await resolvePlaywright().chromium.launch({ args: launchArgs().args });
const card = () => { const all = execFileSync('ps', ['-axo', 'pid=,ppid='], { encoding: 'utf8' }).trim().split('\n').map((l) => l.trim().split(/\s+/).map(Number)), ours = new Set([process.pid]); for (let n = 0; n !== ours.size;) { n = ours.size; for (const [p, u] of all) if (ours.has(u)) ours.add(p); }
  return [...execFileSync('nvidia-smi', ['-q', '-x'], { encoding: 'utf8', maxBuffer: 1e8 }).matchAll(/<process_info>[\s\S]*?<pid>(\d+)<\/pid>[\s\S]*?<used_memory>(\d+) MiB<\/used_memory>/g)].filter((m) => ours.has(+m[1])).reduce((n, m) => n + +m[2], 0); };
const p = await browser.newPage(); await p.route('https://freed.test/', (r) => r.fulfill({ contentType: 'text/html', body: '<!doctype html><canvas></canvas>' })); await p.goto('https://freed.test/');
await p.evaluate(() => {
  const gl = document.querySelector('canvas').getContext('webgl2'), bc = gl.getExtension('EXT_texture_compression_bptc'), fb = gl.createFramebuffer(), noise = new Uint8Array(1024 * 1024 * 4).map(() => Math.random() * 256); window.kept = [];
  window.make = (n, packed) => { for (let i = 0; i < n; i++) { const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); gl.texStorage2D(gl.TEXTURE_2D, 11, packed ? bc.COMPRESSED_RGBA_BPTC_UNORM_EXT : gl.RGBA8, 1024, 1024);
    if (packed) for (let l = 0; l < 11; l++) { const s = Math.max(1, 1024 >> l), b = Math.ceil(s / 4); gl.compressedTexSubImage2D(gl.TEXTURE_2D, l, 0, 0, s, s, bc.COMPRESSED_RGBA_BPTC_UNORM_EXT, noise, 0, b * b * 16); } else { gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 1024, 1024, gl.RGBA, gl.UNSIGNED_BYTE, noise); gl.generateMipmap(gl.TEXTURE_2D); } window.kept.push(t); } gl.finish(); return gl.getError(); };
  window.drop = (n) => { for (const t of window.kept.splice(0, n)) gl.deleteTexture(t); gl.bindTexture(gl.TEXTURE_2D, null); gl.bindFramebuffer(gl.FRAMEBUFFER, fb); gl.finish(); return gl.getError(); };
});
const step = async (what, f, ...a) => { const e = f ? await p.evaluate(([f, a]) => window[f](...a), [f, a]) : 0; await sleep(3000); console.log(what.padEnd(46), card(), 'MB', e ? `error ${e}` : ''); };
await step('empty'); await step('200 plain, 1,118 MB', 'make', 200, false); await step('all deleted', 'drop', 200); await step('200 plain again', 'make', 200, false);
// as the page does it: one packed made, one plain deleted, and so on
for (let i = 0; i < 200; i++) await p.evaluate(() => { window.make(1, true); window.drop(1); }); await step('each exchanged for a packed one, 280 MB'); await sleep(15_000); await step('the same, 15 s later'); await step('200 more packed', 'make', 200, true); await step('all deleted', 'drop', 400);
await browser.close(); process.exit();
