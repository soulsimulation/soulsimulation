#!/usr/bin/env node
// Is a part of the world (sky, ground, a roof) left out of single pictures on a phone's page, and who leaves it out? (#10238)
//   node tools/look-proof/missing.mjs --round 1 --old <folder of another build's page> --out <folder>
// Three pages (live site, this build, the other build), two worlds, four places, 60 pictures standing and 60 turning, each looked at in up to three ways:
//   card    read from the graphics card right after the page's own draw, before anything else runs
//   canvas  the canvas copied in the same frame, as visit.mjs does
//   screen  what the browser itself shows (its screencast), before anything of ours reads the canvas; standing only
//   --long 1000   instead: that many pictures a place, standing, from the card only; for rates
//   --plain 3000  before the pages: a page without any Souls code draws 200 tiles of known colour into the same kind of canvas; which are missing?
//   --angle gl-egl | vulkan | swiftshader | metal   the way from the browser to the graphics card
// and beside each picture the list of things the page asked to be drawn. A part missing from `card` whose things are not in the list: the
// page left it out. In the list but not in the picture: the graphics card or its driver. Only in `canvas` or `screen`: the taking of the picture.
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { browsersPath, resolvePlaywright } from '../playtest/lib/platform.mjs';
import { serveBuild } from './serve.mjs';

const { values: o } = parseArgs({ options: { round: { type: 'string', default: '1' }, arms: { type: 'string', default: 'live,here,old' }, worlds: { type: 'string', default: 'mars,martians' }, old: { type: 'string', default: '' }, hour: { type: 'string', default: '17:10' }, query: { type: 'string', default: '' }, out: { type: 'string' }, limit: { type: 'string', default: '455' }, long: { type: 'string', default: '0' }, plain: { type: 'string', default: '0' }, angle: { type: 'string', default: 'gl-egl' } } });
const p = (name, eye, at) => ({ name, eye, at }), WORLDS = {
  mars: { address: 'https://soul.game/w/mars-college-2027/', places: [p('gallery', [7.8, 2.2, -34], [7.4, 1.9, -19]), p('outside', [0, 4.5, 19], [8, 1.5, -17]), p('kitchen', [19.3, 2.5, -19.5], [13, 1.6, -26]), p('yard', [36, 1.7, 15], [50, 1.5, -25])] },
  martians: { address: 'https://soul.game/w/verdelis-eden/', places: [p('habitat', [172, 1.2, -22], [190, 0.6, -45]), p('outside', [-62, 1.2, -96], [-10, 12, -20]), p('over', [-190, 70, 170], [0, 18, 0]), p('high', [-10, 260, 260], [0, 0, 0])] } };
const t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a.map((x) => typeof x === 'string' ? x : JSON.stringify(x))), out = resolve(o.out); mkdirSync(out, { recursive: true });
const dists = { here: fileURLToPath(new URL('../../apps/web/dist', import.meta.url)), old: o.old && resolve(o.old) };
let arms = o.arms.split(',').filter((a) => a === 'live' || (dists[a] && existsSync(join(dists[a], 'index.html'))) || (say('NO PAGE for', a, dists[a] || '-'), false)); const turn = (Number(o.round) - 1) % arms.length; arms = [...arms.slice(turn), ...arms.slice(0, turn)];
browsersPath(); const { chromium } = resolvePlaywright(); let browser = null;
const stop = setTimeout(async () => { say('time is up'); await browser?.close().catch(() => {}); process.exit(3); }, Number(o.limit) * 1000);
const PHONE = { viewport: { width: 390, height: 844 }, screen: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1' };

/** Lives in the page. */
const helpers = () => {
  const lum = (d) => { const l = new Uint8Array(d.length / 4); for (let i = 0; i < l.length; i++) l[i] = d[i * 4] * 0.3 + d[i * 4 + 1] * 0.59 + d[i * 4 + 2] * 0.11; return l; };
  const share = (a, b) => { let n = 0; for (let i = 0; i < a.length; i++) if (Math.abs(a[i] - b[i]) > 12) n++; return 100 * n / a.length; };
  /** Pictures that differ from the one before AND the one after while those two agree: something was gone (or there) for `reach` pictures at most. */
  const gone = (L, reach) => { const bad = new Map(), steps = []; for (let i = 0; i < L.length - 2; i++) { if (bad.has(i)) continue; if (share(L[i], L[i + 1]) < 1) continue;
      for (let j = i + 2; j < Math.min(L.length, i + 2 + reach); j++) { const ends = share(L[i], L[j]); let least = 100; for (let k = i + 1; k < j; k++) least = Math.min(least, share(L[i], L[k]), share(L[j], L[k])); if (least - ends > 1 && ends < least / 2) { for (let k = i + 1; k < j; k++) bad.set(k, { from: i, to: j, share: +least.toFixed(1), ends: +ends.toFixed(1) }); break; } }
      if (!bad.has(i + 1)) steps.push([i + 1, +share(L[i], L[i + 1]).toFixed(1)]); } return { bad, steps }; };
  const jpeg = (rgba, w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(rgba), w, h), 0, 0); return c.toDataURL('image/jpeg', 0.85); };
  const verdict = (list, w, h, reach) => { const L = list.map(lum), { bad, steps } = gone(L, reach); let worst = null; for (const [k, b] of bad) if (!worst || b.share > worst.share) worst = { k, ...b }; return { n: list.length, bad: [...bad.keys()], steps: steps.filter((s) => s[1] > 3).slice(0, 6), worst, pics: worst ? [worst.from, worst.k, worst.to].map((k) => jpeg(list[k], w, h)) : null }; };
  window.__miss = { verdict,
    /** Many pictures, looked at as they come: only the last three are kept. */
    long: async (count) => { const S = window.__missState, r = window.__soulsEntity.renderer, last = [], hits = [], pics = []; let n = 0, bad = 0; const times = []; S.names = new Map(); S.drawn = new Map(); S.pixels = null; S.on = true;
      await new Promise((done) => { const tick = (now) => { if (S.pixels) { times.push(now); n++; last.push({ l: lum(S.pixels), rgba: S.pixels, d: S.drawn, size: S.size, n: r.info.programs?.length }); if (last.length > 3) last.shift(); if (last.length === 3 && last[0].l.length === last[2].l.length && last[0].l.length === last[1].l.length) { const [a, b, c] = last, one = Math.min(share(a.l, b.l), share(c.l, b.l)); if (one > 1) { const ends = share(a.l, c.l); if (ends < one / 2) { bad++; const key = (x) => [...x.d].map(([k, v]) => k + v).join(); if (hits.length < 25) hits.push({ at: n - 2, share: +one.toFixed(1), sameList: key(a) === key(b), draws: b.d.size, programs: [a.n, b.n, c.n], gap: +(times.at(-2) - times.at(-3)).toFixed(0) }); if (pics.length < 3) pics.push(...[a, b, c].map((x) => jpeg(x.rgba, ...x.size))); } } } }
        S.pixels = null; S.drawn = new Map(); if (n >= count || now - times[0] > 45_000) return done(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); }); S.on = false;
      return { pictures: n, missing: bad, sameList: hits.filter((h) => h.sameList).length, hits: hits.slice(0, 8), ms: +((times.at(-1) - times[0]) / n).toFixed(1), errors: [...new Set(S.errors)], pics }; },
    /** `count` pictures, `turn` degrees between one and the next. */
    take: async (count, turn) => {
      const w = window.__soulsEntity, r = w.renderer, gl = r.getContext(), el = r.domElement, STEP = 4, card = [], canvas = [], lists = [], info = [], names = new Map(), S = window.__missState ??= (() => {
        const s = { on: false, drawn: null, pixels: null, renders: 0, size: null, errors: [] }, direct = r.renderBufferDirect, render = r.render; let depth = 0;
        r.renderBufferDirect = function (camera, scene, geometry, material, object, group) { if (s.on && camera.isPerspectiveCamera) { const key = `${object.id}|${material.id}`; s.drawn.set(key, (s.drawn.get(key) ?? 0) + 1); if (!s.names.has(key)) { const way = []; for (let x = object; x && way.length < 5; x = x.parent) way.push(x.name || x.type); const box = geometry.boundingSphere; s.names.set(key, `${way.join(' < ')} [${material.type}${material.name ? ' ' + material.name : ''}${box ? ` r ${box.radius.toFixed(0)}` : ''}]`); } } return direct.apply(this, arguments); };
        r.render = function () { depth++; try { return render.apply(this, arguments); } finally { if (--depth === 0 && s.on && r.getRenderTarget() === null) { s.renders++; const W = gl.drawingBufferWidth, H = gl.drawingBufferHeight; if (!s.whole || s.whole.length !== W * H * 4) s.whole = new Uint8Array(W * H * 4); gl.readPixels(0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, s.whole); const e = gl.getError(); if (e) s.errors.push(e); const a = Math.floor(W / STEP), b = Math.floor(H / STEP), small = new Uint8ClampedArray(a * b * 4); for (let y = 0; y < b; y++) for (let x = 0; x < a; x++) { const from = ((H - 1 - y * STEP) * W + x * STEP) * 4, to = (y * a + x) * 4; small[to] = s.whole[from]; small[to + 1] = s.whole[from + 1]; small[to + 2] = s.whole[from + 2]; small[to + 3] = 255; } s.pixels = small; s.size = [a, b]; } } };
        return s; })();
      S.names = names; S.drawn = new Map(); S.errors = []; S.pixels = null; S.renders = 0; const c = document.createElement('canvas'), g = c.getContext('2d', { willReadFrequently: true }); let size = null, resized = 0, idle = 0; S.on = true; const eye = w.camera.position.clone(), way = w.controls.target.clone().sub(eye), began = performance.now(), times = [];
      await new Promise((done) => { const tick = () => {
        if (S.pixels) { if (size && size[0] !== S.size[0]) { resized++; card.length = canvas.length = lists.length = info.length = 0; } size = S.size; if (c.width !== size[0] || c.height !== size[1]) { c.width = size[0]; c.height = size[1]; }
          g.drawImage(el, 0, 0, c.width, c.height); canvas.push(g.getImageData(0, 0, c.width, c.height).data); card.push(S.pixels); lists.push(S.drawn); info.push(S.renders); times.push(performance.now()); if (turn) { const a = turn * card.length * Math.PI / 180; w.controls.target.set(eye.x + way.x * Math.cos(a) - way.z * Math.sin(a), eye.y + way.y, eye.z + way.x * Math.sin(a) + way.z * Math.cos(a)); w.camera.position.copy(eye); w.controls.update?.(); } }
        else idle++;
        S.pixels = null; S.drawn = new Map(); S.renders = 0; if (card.length >= count || performance.now() - began > 9000) return done(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
      S.on = false; if (card.length < 3) return { failed: `${card.length} pictures`, idle };
      const reach = turn ? 4 : 25, a = verdict(card, ...size, reach), b = verdict(canvas, ...size, reach);
      // the lists beside each missing picture: what was asked for before or after it and not in it
      const lacking = a.bad.slice(0, 40).map((k) => { const { from } = { from: Math.max(0, k - 1) }; let f = from; while (f > 0 && a.bad.includes(f)) f--; const not = [...lists[f].keys()].filter((x) => !lists[k].has(x)); return { k, draws: [lists[f].size, lists[k].size], not: not.length, which: not.slice(0, 8).map((x) => names.get(x)) }; });
      const seen = lists.map((x) => x.size); return { card: a, canvas: b, lacking, draws: [Math.min(...seen), Math.max(...seen)], rendersInOne: Math.max(...info), idle, resized, glErrors: [...new Set(S.errors)], ms: +((times.at(-1) - times[0]) / Math.max(1, times.length - 1)).toFixed(1), size };
    } };
};
/** A page of its own: 200 tiles, 40 programs, a depth map every third picture, some buffers written anew: about what a phone's page asks for. */
const plain = async (count) => {
  document.body.innerHTML = ''; const el = document.createElement('canvas'); el.width = 585; el.height = 1266; el.style.cssText = 'position:fixed;inset:0;width:390px;height:844px'; document.body.append(el);
  const gl = el.getContext('webgl2', { antialias: true, alpha: false, depth: true, powerPreference: 'default' }); if (!gl) return 'no webgl2'; const x = gl.getExtension('WEBGL_debug_renderer_info'); gl.getExtension('KHR_parallel_shader_compile'); gl.enable(gl.DEPTH_TEST);
  const program = (n) => { const p = gl.createProgram(); for (const [t, src] of [[gl.VERTEX_SHADER, `#version 300 es\nlayout(location=0) in vec3 a; layout(location=1) in vec4 m; uniform vec4 at; out vec2 v; void main(){ v=a.xy; gl_Position=vec4(at.xy+a.xy*at.zw+m.xy*0.,a.z*.1,1.); }`], [gl.FRAGMENT_SHADER, `#version 300 es\nprecision highp float; in vec2 v; uniform vec3 c; uniform sampler2D t; out vec4 o; void main(){ float k=0.; for(int i=0;i<${20 + n};i++) k+=sin(v.x*float(i)+${n}.)*1e-6; o=vec4(c+k*texture(t,v).r*1e-3,1.); }`]]) { const s = gl.createShader(t); gl.shaderSource(s, src); gl.compileShader(s); gl.attachShader(p, s); } gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p)); return { p, at: gl.getUniformLocation(p, 'at'), c: gl.getUniformLocation(p, 'c') }; };
  const P = Array.from({ length: 40 }, (_, n) => program(n)), tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 255, 255, 255]));
  const depth = gl.createTexture(), fbo = gl.createFramebuffer(); gl.bindTexture(gl.TEXTURE_2D, depth); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, 1024, 1024); gl.bindFramebuffer(gl.FRAMEBUFFER, fbo); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, depth, 0); gl.bindTexture(gl.TEXTURE_2D, tex);
  const T = Array.from({ length: 200 }, (_, i) => { const col = i % 10, row = (i / 10) | 0, n = 30, v = [], ix = []; for (let y = 0; y <= n; y++) for (let q = 0; q <= n; q++) v.push(q / n * 2 - 1, y / n * 2 - 1, 0); for (let y = 0; y < n; y++) for (let q = 0; q < n; q++) { const a = y * (n + 1) + q; ix.push(a, a + 1, a + n + 1, a + 1, a + n + 2, a + n + 1); }
    const vao = gl.createVertexArray(); gl.bindVertexArray(vao); const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(v), gl.STATIC_DRAW); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0); const m = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, m); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(4 * 64), gl.DYNAMIC_DRAW); gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 0, 0); gl.vertexAttribDivisor(1, 1); const e = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, e); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(ix), gl.STATIC_DRAW);
    return { vao, m, n: ix.length, p: P[i % 40], at: [col * 0.2 - 0.9, row * 0.1 - 0.95, 0.095, 0.0475], c: [0.2 + (i % 7) / 10, 0.2 + (i % 5) / 7, 0.2 + (i % 3) / 4], px: Math.round((col * 0.1 + 0.05) * 585), py: Math.round((row * 0.05 + 0.025) * 1266) }; });
  const whole = new Uint8Array(585 * 1266 * 4), fresh = new Float32Array(256), hits = [], times = []; let frame = 0, missing = 0;
  await new Promise((done) => { const tick = (now) => { times.push(now); for (let i = 0; i < 20; i++) { gl.bindBuffer(gl.ARRAY_BUFFER, T[(frame * 20 + i) % 200].m); gl.bufferSubData(gl.ARRAY_BUFFER, 0, fresh); }
    const draw = (t) => { gl.useProgram(t.p.p); gl.uniform4f(t.p.at, ...t.at); gl.uniform3f(t.p.c, ...t.c); gl.bindVertexArray(t.vao); gl.drawElementsInstanced(gl.TRIANGLES, t.n, gl.UNSIGNED_SHORT, 0, 1); };
    if (frame % 3 === 0) { gl.bindFramebuffer(gl.FRAMEBUFFER, fbo); gl.viewport(0, 0, 1024, 1024); gl.clear(gl.DEPTH_BUFFER_BIT); T.forEach(draw); }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, 585, 1266); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); T.forEach(draw); gl.readPixels(0, 0, 585, 1266, gl.RGBA, gl.UNSIGNED_BYTE, whole);
    const lost = T.flatMap((t, i) => { const k = (t.py * 585 + t.px) * 4; return Math.abs(whole[k] - t.c[0] * 255) > 6 || Math.abs(whole[k + 1] - t.c[1] * 255) > 6 || Math.abs(whole[k + 2] - t.c[2] * 255) > 6 ? [[i, whole[k], whole[k + 1], whole[k + 2]]] : []; }); if (lost.length) { missing++; if (hits.length < 6) hits.push({ frame, tiles: lost.length, first: lost[0] }); }
    if (++frame >= count || times.at(-1) - times[0] > 90_000) done(); else requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
  return { card: x && gl.getParameter(x.UNMASKED_RENDERER_WEBGL).slice(0, 80), pictures: frame, withMissingTiles: missing, hits, glError: gl.getError(), ms: +((times.at(-1) - times[0]) / frame).toFixed(1) };
};
const place = (p) => { const w = window.__soulsEntity; if (!window.__visitLens) { window.__visitLens = true; Object.defineProperty(w.camera, 'fov', { configurable: true, get: () => 50, set() {} }); w.camera.updateProjectionMatrix(); } w.camera.position.set(...p.eye); w.controls.target.set(...p.at); w.controls.update?.(); };
const rows = [], save = (name, pics) => pics?.forEach((u, k) => writeFileSync(join(out, `${name}-${['before', 'missing', 'after'][k]}.jpg`), Buffer.from(u.split(',')[1], 'base64')));
try {
  browser = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', `--use-angle=${o.angle}`, ...(o.angle === 'vulkan' ? ['--enable-features=Vulkan'] : []), ...(o.angle === 'swiftshader' ? ['--enable-unsafe-swiftshader'] : [])] });
  if (Number(o.plain)) { const c = await browser.newContext(PHONE), t = await c.newPage(); say('PLAIN', o.angle, await t.evaluate(plain, Number(o.plain)), 'load', loadavg()[0].toFixed(0)); await c.close(); }
  const desk = await (await browser.newContext()).newPage(); await desk.evaluate(helpers); say('arms', arms.join(' '), 'round', o.round, 'load', loadavg()[0].toFixed(0));
  for (const world of o.worlds.split(',')) for (const arm of arms) {
    const W = WORLDS[world], ctx = await browser.newContext({ ...PHONE, serviceWorkers: 'block', colorScheme: 'light', reducedMotion: 'no-preference' }); if (arm !== 'live') await serveBuild(ctx, { world: W.address, dist: dists[arm] });
    const tab = await ctx.newPage(), words = {}; tab.setDefaultTimeout(60_000); const word = (t) => { const s = t.replace(/0x[0-9a-f]+/gi, '0x').slice(0, 160); words[s] = (words[s] ?? 0) + 1; }; tab.on('pageerror', (e) => word(`error ${e}`)); tab.on('console', (m) => { if (['error', 'warning'].includes(m.type())) word(m.text()); });
    await tab.goto(`${W.address}?${new URLSearchParams({ hour: o.hour, weather: 'clear', eye: W.places[0].eye.join(','), at: W.places[0].at.join(','), ...Object.fromEntries(new URLSearchParams(o.query)) })}`.replaceAll('%3A', ':').replaceAll('%2C', ','), { waitUntil: 'commit' });
    await tab.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0 && window.__soulsEntity, null, { polling: 100 }); const card = await tab.evaluate(() => Math.round(performance.getEntriesByName('sim:card-done')[0].startTime)); await tab.waitForTimeout(3000);
    const page = await tab.evaluate(() => { const gl = window.__soulsEntity.renderer.getContext(), x = gl.getExtension('WEBGL_debug_renderer_info'); return { card: x && gl.getParameter(x.UNMASKED_RENDERER_WEBGL).slice(0, 80), tier: window.__soulsQuality?.tier, soft: window.__soulsSoftwareGl, file: performance.getEntriesByType('resource').map((e) => e.name.split('/').at(-1)).find((n) => /^app-shared-/.test(n)) }; });
    const cdp = await ctx.newCDPSession(tab); say('PAGE', { world, arm, cardAfter: card, ...page });
    for (const at of W.places) {
      await tab.evaluate(place, at); await tab.waitForTimeout(700); const row = { world, arm, round: Number(o.round), place: at.name }, name = (s) => `${world}-${arm}-${o.round}-${at.name}-${s}`;
      if (Number(o.long)) { await tab.evaluate(helpers); await tab.evaluate(() => window.__miss.take(5, 0)); row.long = await tab.evaluate((n) => window.__miss.long(n), Number(o.long)); save(name(`long-${o.angle}`), row.long.pics); delete row.long.pics; row.angle = o.angle; rows.push(row); writeFileSync(join(out, `long-${o.angle}-${o.round}.json`), JSON.stringify(rows)); say('LONG', o.angle, world, arm, at.name, row.long, 'load', loadavg()[0].toFixed(0)); continue; }
      // 1. the browser's own pictures, nothing of ours in the page yet
      const shots = [], keep = (e) => { if (shots.length < 60) shots.push(e.data); cdp.send('Page.screencastFrameAck', { sessionId: e.sessionId }).catch(() => {}); }; cdp.on('Page.screencastFrame', keep); await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 70, maxWidth: 195, maxHeight: 422, everyNthFrame: 1 });
      for (const till = Date.now() + 6000; shots.length < 60 && Date.now() < till;) await tab.waitForTimeout(50); await cdp.send('Page.stopScreencast'); cdp.off('Page.screencastFrame', keep);
      row.screen = shots.length < 3 ? { failed: `${shots.length} pictures` } : await desk.evaluate(async (list) => { let w = 0, h = 0; const c = document.createElement('canvas'), g = c.getContext('2d', { willReadFrequently: true }), all = []; for (const b of list) { const i = await createImageBitmap(await (await fetch(`data:image/jpeg;base64,${b}`)).blob()); if (!w) { w = c.width = i.width; h = c.height = i.height; } g.drawImage(i, 0, 0, w, h); all.push(g.getImageData(0, 0, w, h).data); } return window.__miss.verdict(all, w, h, 25); }, shots);
      // 2. standing, 3. turning: from the card and from the canvas
      await tab.evaluate(helpers); row.stand = await tab.evaluate(() => window.__miss.take(60, 0)); row.turn = await tab.evaluate(() => window.__miss.take(60, 0.2));
      for (const [s, v] of [['screen', row.screen], ['stand-card', row.stand.card], ['stand-canvas', row.stand.canvas], ['turn-card', row.turn.card], ['turn-canvas', row.turn.canvas]]) { save(name(s), v?.pics); if (v) delete v.pics; }
      rows.push(row); writeFileSync(join(out, `missing-${o.round}.json`), JSON.stringify(rows)); const n = (v) => v ? v.failed ?? `${v.bad.length}/${v.n}` : '-'; say('VIEW', world, arm, at.name, 'screen', n(row.screen), 'stand', n(row.stand.card), n(row.stand.canvas), 'turn', n(row.turn.card), n(row.turn.canvas), 'draws', row.stand.draws ?? row.stand.failed, 'ms', row.stand.ms ?? '-', row.stand.lacking?.slice(0, 1) ?? '', 'gl', row.stand.glErrors ?? '');
    }
    say('WORDS', world, arm, words, 'load', loadavg()[0].toFixed(0)); await ctx.close();
  }
} catch (e) { say('FAILED', String(e?.stack ?? e).slice(0, 900)); process.exitCode = 1; } finally { clearTimeout(stop); await browser?.close().catch(() => {}); }
