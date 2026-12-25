// Whether memory of deleted things comes back from the graphics card, or is only used again by what comes next (#10595): plain pictures,
// packed pictures and corner lists, each made, weighed, deleted, weighed, made again. Linux: the driver's number for our browser
// (NVIDIA). Mac: the footprint of the browser's graphics process, which holds the card's memory there.
//   node tools/look-proof/packed/freed.mjs [--out <file.json>]
import { execFileSync } from 'node:child_process'; import { writeFileSync } from 'node:fs'; import { browsersPath, launchArgs, resolvePlaywright } from '../../playtest/lib/platform.mjs';
browsersPath(); const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), mac = process.platform === 'darwin', at = process.argv.indexOf('--out'), file = at > 0 ? process.argv[at + 1] : null, rows = [], run = (c, a) => execFileSync(c, a, { encoding: 'utf8', maxBuffer: 1e8 });
function weigh() {
  const all = run('ps', ['-axo', 'pid=,ppid=,command=']).split('\n').map((l) => /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(l)).filter(Boolean).map((m) => ({ pid: +m[1], up: +m[2], what: m[3] })), ours = new Set([process.pid]); for (let n = 0; n !== ours.size;) { n = ours.size; for (const x of all) if (ours.has(x.up)) ours.add(x.pid); }
  if (!mac) return [...run('nvidia-smi', ['-q', '-x']).matchAll(/<process_info>[\s\S]*?<pid>(\d+)<\/pid>[\s\S]*?<used_memory>(\d+) MiB<\/used_memory>/g)].filter((m) => ours.has(+m[1])).reduce((n, m) => n + +m[2], 0);
  const gpu = all.find((x) => ours.has(x.pid) && x.what.includes('--type=gpu-process')), m = /(\d+(?:\.\d+)?)([KMG])\+?-?\s*$/.exec(run('top', ['-l', '1', '-pid', String(gpu?.pid), '-stats', 'mem']).trim()); return m ? Math.round(+m[1] * { K: 1 / 1024, M: 1, G: 1024 }[m[2]]) : NaN;
}
async function open() {
  const browser = await resolvePlaywright().chromium.launch({ args: launchArgs().args }), p = await browser.newPage(); await p.route('https://freed.test/', (r) => r.fulfill({ contentType: 'text/html', body: '<!doctype html><canvas></canvas>' })); await p.goto('https://freed.test/');
  await p.evaluate(() => {
    const gl = document.querySelector('canvas').getContext('webgl2'), bc = gl.getExtension('EXT_texture_compression_bptc'), noise = new Uint8Array(5592404).map(() => Math.random() * 256); window.kept = [];
    const say = () => { gl.finish(); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4)); return gl.getError(); };   // the read makes sure the card's process has taken everything in
    const one = { plain() { const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); gl.texStorage2D(gl.TEXTURE_2D, 11, gl.RGBA8, 1024, 1024); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 1024, 1024, gl.RGBA, gl.UNSIGNED_BYTE, noise); gl.generateMipmap(gl.TEXTURE_2D); return () => gl.deleteTexture(t); },
      packed() { const F = bc.COMPRESSED_RGBA_BPTC_UNORM_EXT, t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); gl.texStorage2D(gl.TEXTURE_2D, 11, F, 1024, 1024); for (let l = 0; l < 11; l++) { const s = Math.max(1, 1024 >> l), b = Math.ceil(s / 4); gl.compressedTexSubImage2D(gl.TEXTURE_2D, l, 0, 0, s, s, F, noise, 0, b * b * 16); } return () => gl.deleteTexture(t); },
      list() { const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, noise, gl.STATIC_DRAW); return () => gl.deleteBuffer(b); } };
    window.make = (n, kind) => { for (let i = 0; i < n; i++) window.kept.push(one[kind]()); return say(); };
    window.drop = (n) => { gl.bindTexture(gl.TEXTURE_2D, null); gl.bindBuffer(gl.ARRAY_BUFFER, null); for (const f of window.kept.splice(0, n)) f(); return say(); };
    window.swap = (kind) => { window.kept.push(one[kind]()); window.kept.shift()(); return 0; };
  });
  return { browser, p };
}
const step = async (p, group, what, f, a = [], wait = 3000) => { const e = f ? await p.evaluate(([f, a]) => window[f](...a), [f, a]) : 0; await sleep(wait); const MB = weigh(); rows.push({ group, what, MB, error: e || undefined }); console.log(group.padEnd(12), what.padEnd(44), MB, 'MB', e ? `error ${e}` : ''); if (file) writeFileSync(file, JSON.stringify(rows, null, 1)); };
for (const [kind, n, holds] of [['plain', 200, 1118], ['packed', 400, 559], ['list', 200, 1118]]) {   // a browser of its own for each
  const { browser, p } = await open(), s = (...a) => step(p, kind, ...a);
  await s('empty'); await s(`${n} made, ${holds} MB`, 'make', [n, kind]); await s('all deleted', 'drop', [n]); await s('12 s later', null, [], 12_000); await s('made again', 'make', [n, kind]); await s('all deleted again', 'drop', [n]); await browser.close();
}
{ // as the page does it: one packed made, one plain deleted, and so on; then plain ones into the room that is left
  const { browser, p } = await open(), s = (...a) => step(p, 'exchange', ...a);
  await s('empty'); await s('200 plain made, 1118 MB', 'make', [200, 'plain']); for (let i = 0; i < 200; i++) { await p.evaluate(() => window.swap('packed')); if (i % 20 === 19) await sleep(100); }
  await s('each exchanged for a packed one, 280 MB'); await s('12 s later', null, [], 12_000); await s('100 more plain, 839 MB in all', 'make', [100, 'plain']); await s('all deleted', 'drop', [300]); await browser.close();
}
process.exit();
