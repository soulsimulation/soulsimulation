// The smallest proof of gen-mesh/pack-on-card.ts (#10595): the same file in an empty page, on public model files' pictures.
// Asks: does it stay on the card, are the colours equal, how close is each picture and its worst place, what does it cost.
//   node tools/look-proof/packed/proof.mjs --out <folder> [--from <checkout that has the media>] [--only name,name] [--angle metal] [--times]
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
const { values: o } = parseArgs({ options: { out: { type: 'string' }, only: { type: 'string' }, times: { type: 'boolean', default: false }, files: { type: 'string' }, tries: { type: 'string', default: '' }, from: { type: 'string' } } });   // --tries 0,1,4: the same with so many groupings tried
const root = join(import.meta.dirname, '../../..'), out = resolve(o.out); mkdirSync(out, { recursive: true });
const { browsersPath, resolvePlaywright, launchArgs } = await import(join(root, 'tools/playtest/lib/platform.mjs'));
const LM = 'worlds/littlemartians-two/assets/', CORE = 'worlds/core-assets/';
const FILES = o.files ? JSON.parse(readFileSync(o.files, 'utf8')) : { geode: LM + 'exhibit-randy3.glb', cave: LM + 'exhibit-gruta-m-republica.glb', corridor: LM + 'exhibit-pupila-corridor.glb', tree: LM + 'exhibit-golden-gate-park-tree.glb', 'blue-figure': CORE + 'packs/kin-dark-blue.glb', kalama: LM + 'character-kalama.glb', lemuet: 'worlds/littlemartians/characters/colors-lemuet.glb', tower: 'worlds/littlemartians/buildings/ceramic-tower.glb', camp: CORE + 'mars/tool-camp.glb', mimos: CORE + 'mars-fidelity/mimos.glb', writing: CORE + 'renditions/815da2e2fa40e2cfe3989bfc19b872c5239b0d8c874c68f3da07393cf6264520.glb', 'small-writing': CORE + 'renditions/3503c5157b0fe5a4859c10603f810665d964eca0cdd7b37fe526755aad3ec4a0.glb', gold: LM + 'exhibit-drive-c780e53b578a.glb', 'red-glaze': LM + 'exhibit-drive-94727a7e61b6.glb', porcelain: LM + 'exhibit-drive-16b887532619.glb', skin: LM + 'exhibit-drive-9207a5e1c4b1.glb' };
const CAP = { color: 1024, normal: 512, mr: 512, ao: 512 }, jobs = [], data = new Map();
for (const [name, path] of Object.entries(FILES)) {
  if (o.only && !o.only.split(',').includes(name)) continue;
  const b = readFileSync(join(o.from ?? root, path)), jl = b.readUInt32LE(12), j = JSON.parse(b.toString('utf8', 20, 20 + jl)), use = new Map();
  const add = (r, k) => { if (!r) return; const t = j.textures[r.index], x = t.extensions ?? {}, i = (x.EXT_texture_webp ?? x.EXT_texture_avif ?? t).source; use.set(i, k); };
  for (const m of j.materials ?? []) { const p = m.pbrMetallicRoughness ?? {}; add(p.metallicRoughnessTexture, 'mr'); add(m.normalTexture, 'normal'); add(m.occlusionTexture, 'ao'); add(p.baseColorTexture, 'color'); add(m.emissiveTexture, 'color'); }
  const bytesOf = (i) => { const v = j.bufferViews[j.images[i].bufferView], s = 28 + jl + (v.byteOffset ?? 0); return b.subarray(s, s + v.byteLength); };
  for (const kind of Object.keys(CAP)) { const mine = [...use].filter(([, k]) => k === kind).map(([i]) => i).sort((p, q) => bytesOf(q).length - bytesOf(p).length); for (const i of kind === 'color' ? [...new Set([mine[0], ...(name === 'camp' ? [97] : [])])] : mine.slice(0, 1)) { if (i === undefined) continue; const id = `${name}-${kind}${i === 97 ? '-edge' : ''}`; data.set(id, [bytesOf(i), j.images[i].mimeType]); jobs.push({ id, kind, cap: CAP[kind] }); } }
}
const code = stripTypeScriptTypes(readFileSync(join(root, 'apps/web/src/gen-mesh/pack-on-card.ts'), 'utf8'));
const inPage = async (jobs, times, tries) => {
  const { CardPacker, PACKED_FORMAT, levelsOf } = await import('/pack.js'), canvas = new OffscreenCanvas(16, 16), gl = canvas.getContext('webgl2', { powerPreference: 'high-performance' }), packer = new CardPacker(gl), packers = { bc7: packer, bc5: packer }; for (const n of tries) packers['bc7/' + n] = new (await import('/pack.js?' + n)).CardPacker(gl);
  const dbg = gl.getExtension('WEBGL_debug_renderer_info'), said = { card: dbg && gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL), reads: { bc7: packer.reads('bc7'), bc5: packer.reads('bc5'), astc: !!gl.getExtension('WEBGL_compressed_texture_astc'), etc: !!gl.getExtension('WEBGL_compressed_texture_etc') }, errors: [], rows: [] };
  const err = (at) => { for (let e; (e = gl.getError());) said.errors.push(`${at}: 0x${e.toString(16)}`); }; err('start');
  const prog = (f) => { const p = gl.createProgram(); for (const [t, s] of [[gl.VERTEX_SHADER, '#version 300 es\nvoid main(){gl_Position=vec4(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.,0.,1.);}'], [gl.FRAGMENT_SHADER, '#version 300 es\nprecision highp float;precision highp int;precision highp sampler2D;' + f]]) { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x); gl.attachShader(p, x); } gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p)); return p; };
  // reads a level as the page's shaders would see it, back in the numbers of the file
  const show = prog('uniform sampler2D t;uniform int l;uniform bool s;uniform bool z;out vec4 o;void main(){vec4 c=texelFetch(t,ivec2(gl_FragCoord.xy),l);if(z){vec2 n=c.xy*2.-1.;c=vec4(c.xy,sqrt(clamp(1.-dot(n,n),0.,1.))*.5+.5,1.);}if(s)c.rgb=mix(c.rgb*12.92,1.055*pow(max(c.rgb,vec3(.0031308)),vec3(1./2.4))-.055,step(.0031308,c.rgb));o=c;}');
  const slow = prog('uniform float n;out vec4 o;void main(){float a=gl_FragCoord.x;for(int i=0;i<int(n);i++)a=sin(a)*1.0001+cos(a*.5);o=vec4(a);}');
  const read = (t, l, w, h, s, z) => { const r = gl.createTexture(), f = gl.createFramebuffer(); gl.bindTexture(gl.TEXTURE_2D, r); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, w, h); gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, r, 0); gl.viewport(0, 0, w, h); gl.useProgram(show); gl.uniform1i(gl.getUniformLocation(show, 'l'), l); gl.uniform1i(gl.getUniformLocation(show, 's'), s ? 1 : 0); gl.uniform1i(gl.getUniformLocation(show, 'z'), z ? 1 : 0); gl.bindTexture(gl.TEXTURE_2D, t); gl.drawArrays(gl.TRIANGLES, 0, 3); const d = new Uint8Array(w * h * 4); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, d); gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.deleteTexture(r); gl.deleteFramebuffer(f); return d; };
  const plain = (bmp, w, h, levels, shown) => { const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE); gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false); gl.texStorage2D(gl.TEXTURE_2D, levels, shown ? gl.SRGB8_ALPHA8 : gl.RGBA8, w, h); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, bmp); gl.generateMipmap(gl.TEXTURE_2D); return t; };
  const room = (p, w, h, levels, shown) => { const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); gl.texStorage2D(gl.TEXTURE_2D, levels, PACKED_FORMAT[p][shown ? 'shown' : 'plain'], w, h); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); return t; };
  const done = async () => { const f = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); gl.flush(); const t = performance.now(); while (gl.clientWaitSync(f, 0, 0) === gl.TIMEOUT_EXPIRED) await new Promise((r) => setTimeout(r, 1)); gl.deleteSync(f); return performance.now() - t; };
  const url = async (d, w, x, y, side, scale) => { const c = new OffscreenCanvas(side * scale, side * scale), g = c.getContext('2d'), i = new ImageData(side, side); for (let b = 0; b < side; b++) for (let a = 0; a < side; a++) { const p = ((y + b) * w + x + a) * 4, q = (b * side + a) * 4; i.data.set([d[p], d[p + 1], d[p + 2], 255], q); } const s = new OffscreenCanvas(side, side); s.getContext('2d').putImageData(i, 0, 0); g.imageSmoothingEnabled = false; g.drawImage(s, 0, 0, side * scale, side * scale); return new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer()).toBase64?.() ?? btoa(String.fromCharCode(...new Uint8Array(await (await c.convertToBlob()).arrayBuffer()))); };
  let first = null;
  for (const job of jobs) {
    const blob = await (await fetch('/' + job.id)).blob(); let bmp = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' }); const k = job.cap / Math.max(bmp.width, bmp.height);
    if (k < 1) bmp = await createImageBitmap(bmp, { resizeWidth: Math.round(bmp.width * k), resizeHeight: Math.round(bmp.height * k), resizeQuality: 'high', premultiplyAlpha: 'none' });
    const w = bmp.width, h = bmp.height, levels = levelsOf(w, h), shown = job.kind === 'color', row = { id: job.id, w, h, ways: {} }; said.rows.push(row); if (w % 4 || h % 4) { row.left = 'not a multiple of 4'; continue; }
    const from = plain(bmp, w, h, levels, shown); err(job.id + ' plain');
    for (const way of job.kind === 'normal' ? ['bc7', 'bc5'] : Object.keys(packers).filter((x) => x !== 'bc5')) {
      const p = way.slice(0, 3), packer = packers[way]; if (!packer.reads(p)) continue; const to = room(p, w, h, levels, shown); err(job.id + ' room ' + p); const task = { from, to, w, h, levels, shown }; packer.pack(p, task); err(job.id + ' pack ' + p); let cardSays = null; if (p === 'bc7') { for (const _ of packer.measure(task)); await done(); cardSays = packer.closeness(task).map((x) => [+x.dB.toFixed(1), +x.far.toFixed(4), +x.worst.toFixed(1)]); err(job.id + ' measure'); }
      const r = (row.ways[way] = { levels: [], cardSays });
      for (let l = 0; l < levels; l++) {
        const W = Math.max(1, w >> l), H = Math.max(1, h >> l), a = read(from, l, W, H, shown, false), b = read(to, l, W, H, shown, p === 'bc5'); let e = 0, ea = 0, deg = 0, n = W * H, worst = 0; const sum = [0, 0, 0], bl = new Float64Array(Math.ceil(W / 4) * Math.ceil(H / 4));
        for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const q = (y * W + x) * 4; if (job.kind === 'normal') { const v = (d) => { const s = [d[q] / 127.5 - 1, d[q + 1] / 127.5 - 1, d[q + 2] / 127.5 - 1], m = Math.hypot(...s) || 1; return s.map((c) => c / m); }, u = v(a), t = v(b), g = Math.acos(Math.min(1, u[0] * t[0] + u[1] * t[1] + u[2] * t[2])) * 57.29578; deg += g; bl[(y >> 2) * Math.ceil(W / 4) + (x >> 2)] += g; } else { let s = 0; for (let c = 0; c < 3; c++) { const d = b[q + c] - a[q + c]; s += d * d; sum[c] += d; } e += s; ea += (b[q + 3] - a[q + 3]) ** 2; bl[(y >> 2) * Math.ceil(W / 4) + (x >> 2)] += s; } }
        const order = [...bl.keys()].sort((x, y) => bl[y] - bl[x]), dB = (s, m) => +(10 * Math.log10(65025 / Math.max(s / m, 1e-6))).toFixed(1); worst = order[0];
        r.levels.push(job.kind === 'normal' ? { degrees: +(deg / n).toFixed(3), worst1percent: +(bl[order[Math.floor(order.length / 100)]] / 16).toFixed(2), worst: +(bl[worst] / 16).toFixed(2) } : { dB: dB(e, n * 3), alpha: dB(ea, n), shift: sum.map((s) => +(s / n).toFixed(2)), worst1percent: dB(bl[order[Math.floor(order.length / 100)]], 48), worst: dB(bl[worst], 48) });
        if (l === 0) { const bw = Math.ceil(W / 4), S = Math.min(96, W, H), x = Math.max(0, Math.min(W - S, (worst % bw) * 4 - S / 2 + 2)), y = Math.max(0, Math.min(H - S, Math.floor(worst / bw) * 4 - S / 2 + 2)); r.crop = [await url(a, W, x, y, S, 3), await url(b, W, x, y, S, 3)]; }
      }
      gl.deleteTexture(to);
    }
    first ??= { bmp, w, h, levels, shown, id: job.id }; if (first.bmp !== bmp) bmp.close(); gl.deleteTexture(from); err(job.id + ' end');
  }
  // Does it wait for the card? The card gets something slow to do first; then the packing; then a question that only needs the
  // commands to be taken in, not done. If the copy went through the processor, that answer comes only when the slow thing is done.
  const f = first, t = gl.createTexture(), fb = gl.createFramebuffer(); gl.bindTexture(gl.TEXTURE_2D, t); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, 1024, 1024);
  const busy = (n) => { gl.bindFramebuffer(gl.FRAMEBUFFER, fb); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0); gl.viewport(0, 0, 1024, 1024); gl.useProgram(slow); gl.uniform1f(gl.getUniformLocation(slow, 'n'), n); for (let i = 0; i < 8; i++) gl.drawArrays(gl.TRIANGLES, 0, 3); };
  said.waits = []; let n = 200; for (;;) { await done(); const t0 = performance.now(); busy(n); gl.flush(); await done(); const ms = performance.now() - t0; if (ms > 250 || n > 60000) { said.slowMs = Math.round(ms); break; } n *= 2; }
  for (let k = 0; k < 4; k++) for (const way of ['nothing', 'pack', 'read back']) {
    const from = plain(f.bmp, f.w, f.h, f.levels, f.shown), to = room('bc7', f.w, f.h, f.levels, f.shown); await done(); gl.getError(); const t0 = performance.now(); busy(n); gl.flush();
    if (way === 'pack') packer.pack('bc7', { from, to, w: f.w, h: f.h, levels: f.levels, shown: f.shown }); if (way === 'read back') read(from, 0, 4, 4, false, false);
    const asked = performance.now() - t0; gl.getError(); const answered = performance.now() - t0; await done(); said.waits.push({ way, calls: +asked.toFixed(1), answered: +answered.toFixed(1), cardDone: +(performance.now() - t0).toFixed(1) }); gl.deleteTexture(from); gl.deleteTexture(to);
  }
  if (times) {   // the card's own clock where there is one, else a long row of packings from start to end
    const ext = gl.getExtension('EXT_disjoint_timer_query_webgl2'); said.times = { clock: !!ext, rows: [] };
    for (let k = 0; k < 9; k++) for (const way of ['upload', ...Object.keys(packers)]) { const p = way.slice(0, 3), packer = packers[way]; if (packer && !packer.reads(p)) continue; const N = 12, froms = [plain(f.bmp, f.w, f.h, f.levels, f.shown)], to = way === 'upload' ? null : room(p, f.w, f.h, f.levels, f.shown), qn = ext && gl.createQuery(); await done(); if (qn) gl.beginQuery(ext.TIME_ELAPSED_EXT, qn); const t0 = performance.now(); for (let i = 0; i < N; i++) if (way === 'upload') froms.push(plain(f.bmp, f.w, f.h, f.levels, f.shown)); else packer.pack(p, { from: froms[0], to, w: f.w, h: f.h, levels: f.levels, shown: f.shown }); const calls = performance.now() - t0; if (qn) gl.endQuery(ext.TIME_ELAPSED_EXT); await done(); const all = performance.now() - t0; let card = null; if (qn) { for (let i = 0; i < 200 && !gl.getQueryParameter(qn, gl.QUERY_RESULT_AVAILABLE); i++) await new Promise((r) => setTimeout(r, 5)); card = gl.getParameter(ext.GPU_DISJOINT_EXT) ? null : gl.getQueryParameter(qn, gl.QUERY_RESULT) / 1e6 / N; } said.times.rows.push({ p: way, callsMs: calls / N, allMs: all / N, cardMs: card }); for (const x of froms) gl.deleteTexture(x); if (to) gl.deleteTexture(to); }
  }
  err('end'); return said;
};
// no server: the browser's requests to this made-up address are answered here
const HERE = 'https://proof.test/', html = '<!doctype html><title>proof</title>';
function answer(u) {
  const hit = data.get(decodeURIComponent(u)); if (hit) return { contentType: hit[1], body: hit[0] };
  if (!u.startsWith('pack.js')) return { contentType: 'text/html', body: html };
  const n = u.split('?')[1]; return { contentType: 'text/javascript', body: n ? code.replace(/#define TRIES \d+/, `#define TRIES ${Math.max(1, +n)}`).replace(/#define ENOUGH [\d.]+/, (x) => (n === '0' ? '#define ENOUGH 1e30' : x)) : code };
}
browsersPath(); let browser; const end = setTimeout(() => { console.log('ended after 170 s'); process.exit(3); }, 170_000);
try {
  browser = await resolvePlaywright().chromium.launch({ args: [...launchArgs().args, ...(o.times ? ['--enable-webgl-developer-extensions'] : [])] });
  const page = await browser.newPage(); page.on('console', (m) => console.log('page:', m.text().slice(0, 400))); page.on('pageerror', (e) => console.log('page error', String(e).slice(0, 400)));
  await page.route((u) => u.origin === new URL(HERE).origin, (r) => r.fulfill({ status: 200, ...answer(r.request().url().slice(HERE.length)) })); await page.goto(HERE); const said = await page.evaluate(`(${inPage})(${JSON.stringify(jobs)}, ${o.times}, ${JSON.stringify(o.tries.split(',').filter(Boolean))})`);
  for (const r of said.rows) for (const [p, x] of Object.entries(r.ways)) { x.crop.forEach((c, i) => writeFileSync(join(out, `${r.id}-${p.replace('/', '-')}-${i ? 'packed' : 'plain'}.png`), Buffer.from(c, 'base64'))); delete x.crop; }
  writeFileSync(join(out, 'proof.json'), JSON.stringify(said, null, 1)); console.log('card', said.card, JSON.stringify(said.reads)); console.log('errors', JSON.stringify(said.errors.slice(0, 12)));
  for (const r of said.rows) console.log(r.id.padEnd(22), `${r.w}x${r.h}`, r.left ?? '', ...Object.entries(r.ways).map(([p, x]) => p + ' ' + JSON.stringify(x.levels[0]) + ' steps ' + x.levels.map((l) => l.dB ?? l.degrees).join(' ') + (x.cardSays ? ' card itself ' + JSON.stringify(x.cardSays) : '')));
  console.log('slow thing', said.slowMs, 'ms'); for (const x of said.waits) console.log(JSON.stringify(x)); if (said.times) { const by = {}; for (const x of said.times.rows) (by[x.p] ??= []).push(x); for (const [p, l] of Object.entries(by)) { const mid = (k) => l.map((x) => x[k] ?? NaN).sort((a, b) => a - b)[l.length >> 1]?.toFixed(2); console.log('time', p, 'card', mid('cardMs'), 'start to end', mid('allMs'), 'calls', mid('callsMs')); } }
} finally { clearTimeout(end); await Promise.race([browser?.close().catch(() => {}), new Promise((r) => setTimeout(r, 5000))]); }
process.exit();
