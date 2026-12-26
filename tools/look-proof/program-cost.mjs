#!/usr/bin/env node
// What each of the page's programs costs a graphics card that has never seen it (#10877). Two steps, one headless browser at a time:
//   node tools/look-proof/program-cost.mjs dump <template.json> <folder> <name>=<built page folder> ... [--id <world id>]     a local test world, opened once with each
//        built page (--id: under this world's name, for the look goes by it); writes <folder>/<name>.json: the text of every program, in the order asked for, and what it was first drawn into
//   node tools/look-proof/program-cost.mjs alone <programs.json> <out.json> [--together] [--cut <cuts.mjs>] [--only <name>,<name>]
//        an empty page builds them again, their text made new each time: one after the other, alone (time to build, time of the first draw, of the
//        second), or with --together all asked for at once as the page does. --cut: a module whose `cuts` ({name: (fragment, vertex) => [fragment,
//        vertex]}) are tried on each program too, to see which part of the text costs the time.
// The times are the card's and its driver's: run it on the machine you want to know about, alone. No world but a local one, nothing is uploaded.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const of = (p) => import(pathToFileURL(resolve(p)).href), t0 = Date.now();
const say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const [mode, ...rest] = process.argv.slice(2);
const flag = (n) => { const i = rest.indexOf(n); return i < 0 ? undefined : (rest.splice(i, 1), true); };
const value = (n) => { const i = rest.indexOf(n); return i < 0 ? undefined : rest.splice(i, 2)[1]; };

/** In the page, before its own scripts: keeps the text of every program and, at its first draw, what it is drawn into. */
export const keepPrograms = () => {
  const P = window.__programs = [], G = WebGL2RenderingContext.prototype, text = new WeakMap(), of = new WeakMap(); let cur = null;
  const was = Object.fromEntries(['shaderSource', 'attachShader', 'linkProgram', 'useProgram', 'createShader'].map((k) => [k, G[k]])), kind = new WeakMap(), parts = new WeakMap();
  G.createShader = function (k) { const s = was.createShader.call(this, k); if (s) kind.set(s, k); return s; };
  G.shaderSource = function (s, src) { text.set(s, src); return was.shaderSource.call(this, s, src); };
  G.attachShader = function (p, s) { const x = parts.get(p) ?? {}; x[kind.get(s) === this.VERTEX_SHADER ? 'v' : 'f'] = text.get(s); parts.set(p, x); return was.attachShader.call(this, p, s); };
  G.linkProgram = function (p) { const { v = '', f = '' } = parts.get(p) ?? {}; of.set(p, P.length); P.push({ asked: Math.round(performance.now()), name: /#define SHADER_NAME (.*)/.exec(f)?.[1] || /#define SHADER_TYPE (.*)/.exec(f)?.[1] || '', v, f }); return was.linkProgram.call(this, p); };
  G.useProgram = function (p) { cur = p; return was.useProgram.call(this, p); };
  const into = (gl) => {
    const fb = gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING), a = [], q = (at, k) => gl.getFramebufferAttachmentParameter(gl.DRAW_FRAMEBUFFER, at, k);
    if (!fb) return { screen: true, vp: [...gl.getParameter(gl.VIEWPORT)].slice(2) };
    for (let i = 0; i < 4; i++) { const d = gl.getParameter(gl.DRAW_BUFFER0 + i); if (d === gl.NONE) continue; if (!q(d, gl.FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE)) continue; a.push([q(d, gl.FRAMEBUFFER_ATTACHMENT_RED_SIZE), q(d, gl.FRAMEBUFFER_ATTACHMENT_GREEN_SIZE), q(d, gl.FRAMEBUFFER_ATTACHMENT_ALPHA_SIZE)].join('/')); }
    return { colour: a, samples: gl.getParameter(gl.SAMPLES), vp: [...gl.getParameter(gl.VIEWPORT)].slice(2) };
  };
  for (const k of ['drawElements', 'drawElementsInstanced', 'drawArrays', 'drawArraysInstanced']) { const d = G[k]; G[k] = function (...a) { const p = cur ? P[of.get(cur)] : null; if (p && !p.drawn) { p.drawn = Math.round(performance.now()); try { p.into = into(this); } catch (e) { p.into = String(e); } } return d.apply(this, a); }; }
};

/** In the page: the config the server writes into it names this world. */
const named = (id) => { let config; Object.defineProperty(window, '__simConfig', { configurable: true, enumerable: true, get: () => config, set: (c) => { if (c && typeof c === 'object') c.worldId = id; config = c; } }); };

/** In an empty page: builds these programs again. Never asks the driver anything before it says it is done, or the page would wait inside. */
export const buildAgain = async ({ programs, nonce, together }) => {
  const canvas = document.createElement('canvas'); canvas.width = canvas.height = 64; document.body.append(canvas);
  const gl = canvas.getContext('webgl2', { antialias: false, powerPreference: 'high-performance' }), done = gl.getExtension('KHR_parallel_shader_compile').COMPLETION_STATUS_KHR;
  for (const e of ['EXT_color_buffer_float', 'EXT_color_buffer_half_float', 'OES_texture_float_linear', 'EXT_clip_control']) gl.getExtension(e);
  const MAIN = /void\s+main\s*\(\s*(void)?\s*\)/g, port = new MessageChannel(); let wake; port.port1.onmessage = () => wake(); const turn = () => new Promise((r) => { wake = r; port.port2.postMessage(0); });
  const fresh = (src, n, vertex) => { const colour = /\bout\s+(?:highp\s+|mediump\s+|lowp\s+)?vec4\s+(\w+)\s*;/.exec(src)?.[1] ?? 'gl_FragColor'; return src.replace(MAIN, 'void mainNz()') + `\nuniform highp float uNz;\nvoid main() { mainNz(); if (uNz > ${n}.5) ${vertex ? 'gl_Position = vec4(uNz);' : `${colour} = vec4(uNz);`} }\n`; };
  const store = (format, size) => { const r = gl.createRenderbuffer(); gl.bindRenderbuffer(gl.RENDERBUFFER, r); gl.renderbufferStorage(gl.RENDERBUFFER, format, size, size); return r; };
  const targets = new Map(), target = (into) => {
    const kinds = into?.colour ?? ['8/8/8'], key = kinds.join(); if (targets.has(key)) return targets.get(key);
    const fb = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    kinds.forEach((k, i) => { const [red, green] = k.split('/').map(Number); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + i, gl.RENDERBUFFER, store(red === 16 ? (green ? gl.RGBA16F : gl.R16F) : red === 32 ? gl.RGBA32F : red === 11 ? gl.R11F_G11F_B10F : green ? gl.RGBA8 : gl.R8, 64)); });
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, store(gl.DEPTH_COMPONENT24, 64));
    gl.drawBuffers(kinds.map((_, i) => gl.COLOR_ATTACHMENT0 + i)); targets.set(key, fb); return fb;
  };
  const rest = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, rest); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, store(gl.RGBA8, 4));
  // reading one point back: the only answer that comes after all that was given to the card before it
  const pixel = new Uint8Array(4), wait = () => { gl.bindFramebuffer(gl.READ_FRAMEBUFFER, rest); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel); };
  const ask = (x, n) => { const p = gl.createProgram(); for (const [k, src] of [[gl.VERTEX_SHADER, x.v], [gl.FRAGMENT_SHADER, x.f]]) { const s = gl.createShader(k); gl.shaderSource(s, fresh(src, n, k === gl.VERTEX_SHADER)); gl.compileShader(s); gl.attachShader(p, s); } gl.linkProgram(p); gl.flush(); return p; };
  const draw = (x, p) => {
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) return { failed: (gl.getProgramInfoLog(p) || gl.getAttachedShaders(p).map((s) => gl.getShaderInfoLog(s)).join(' ')).slice(0, 300) };
    gl.useProgram(p); const units = new Map(); let unit = 0;
    for (let i = 0, n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i < n; i++) { const u = gl.getActiveUniform(p, i); if (u.type < 0x8B5E || (u.type > 0x8B62 && u.type < 0x8DC1)) continue; if (!units.has(u.type)) units.set(u.type, unit++); const at = gl.getUniformLocation(p, u.name); if (at) gl.uniform1iv(at, new Int32Array(u.size).fill(units.get(u.type))); }
    const fb = target(x.into), times = []; gl.viewport(0, 0, 64, 64); wait();
    for (let k = 0; k < 2; k++) { gl.bindFramebuffer(gl.FRAMEBUFFER, fb); const a = performance.now(); gl.drawArrays(gl.TRIANGLES, 0, 3); wait(); times.push(+(performance.now() - a).toFixed(1)); }
    return { first: times[0], second: times[1], error: gl.getError() || undefined };
  };
  const row = (x) => ({ name: x.name, cut: x.cut, size: [x.v.length, x.f.length] }), rows = [], start = performance.now();
  if (!together) { for (const [i, x] of programs.entries()) { wait(); const a = performance.now(), p = ask(x, nonce + i); while (!gl.getProgramParameter(p, done)) await turn(); const built = +(performance.now() - a).toFixed(1); rows.push({ ...row(x), built, ...draw(x, p) }); gl.deleteProgram(p); } return { rows, all: Math.round(performance.now() - start) }; }
  const ps = programs.map((x, i) => ask(x, nonce + i)), at = new Array(ps.length).fill(0); while (at.includes(0)) { ps.forEach((p, i) => { if (!at[i] && gl.getProgramParameter(p, done)) at[i] = Math.round(performance.now() - start); }); await turn(); }
  const built = Math.round(performance.now() - start); programs.forEach((x, i) => rows.push({ ...row(x), ready: at[i], ...draw(x, ps[i]) })); return { rows, built, all: Math.round(performance.now() - start) };
};

const playwright = async () => { const m = await of('tools/playtest/lib/platform.mjs'); m.browsersPath?.(); return m.resolvePlaywright().chromium; };
const open = (chromium) => chromium.launch({ headless: true, channel: 'chromium', args: ['--ignore-gpu-blocklist', '--enable-gpu', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : [])] });

if (mode === 'dump') {
  const id = value('--id'), [template, folder, ...pages] = rest, chromium = await playwright(), { startOldPage } = await of('tools/playtest/arena/new-engine/old-page.mjs'), { serveBuild } = await of('tools/look-proof/serve.mjs'); let b = null, world = null, code = 0;
  mkdirSync(join(folder, 'world'), { recursive: true });
  try {
    world = await startOldPage({ template: resolve(template), dir: resolve(folder, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: () => {} }); say('the test world stands');
    for (const page of pages) {
      const [name, dist] = page.split('='), errors = []; b = await open(chromium); const c = await b.newContext({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 2, serviceWorkers: 'block', colorScheme: 'light', locale: 'en-US' });
      await serveBuild(c, { world: world.page, dist: resolve(dist) }); await c.addInitScript(keepPrograms); if (id) await c.addInitScript(named, id); const p = await c.newPage(); p.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
      await p.goto(world.page, { waitUntil: 'commit' }); await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { polling: 100, timeout: 120_000 }); await p.waitForTimeout(4000);
      const r = await p.evaluate(() => ({ card: Math.round(performance.getEntriesByName('sim:card-done')[0].startTime), look: window.__programs.some((x) => x.f.includes('uLookShare')), programs: window.__programs })); writeFileSync(join(folder, `${name}.json`), JSON.stringify(r));
      const before = r.programs.filter((x) => x.drawn && x.drawn < r.card); say(name, `look ${r.look ? 'on' : 'off'}, card gone after ${(r.card / 1000).toFixed(1)} s, ${r.programs.length} programs, ${before.length} drawn before that, text of those ${Math.round(before.reduce((a, x) => a + x.v.length + x.f.length, 0) / 1000)} thousand characters, errors ${errors.length} ${errors[0] ?? ''}`); await b.close(); b = null;
    }
  } catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); code = 1; } finally { await b?.close().catch(() => {}); await world?.stop().catch(() => {}); } process.exit(code);
} else if (mode === 'alone') {
  const together = !!flag('--together'), cuts = value('--cut'), only = value('--only'), [from, to] = rest, r = JSON.parse(readFileSync(from, 'utf8')); let list = r.programs.filter((x) => x.drawn && x.drawn < r.card);
  if (only) list = list.filter((x) => only.split(',').includes(x.name)).filter((x, i, a) => a.findIndex((y) => y.name === x.name) === i);
  if (cuts) { const C = (await of(cuts)).cuts; list = list.flatMap((x) => [{ ...x, cut: 'as it is' }, ...Object.entries(C).map(([cut, f]) => { const [fr, v] = f(x.f, x.v); return fr === x.f && v === x.v ? null : { ...x, cut, f: fr, v }; }).filter(Boolean)]); }
  const b = await open(await playwright()); try {
    const c = await b.newContext(), p = await c.newPage(); await p.goto('about:blank');
    const warm = { name: 'warm', v: '#version 300 es\nvoid main() { gl_Position = vec4(0.0); }', f: '#version 300 es\nprecision highp float;\nout vec4 o;\nvoid main() { o = vec4(1.0); }' };
    const got = await p.evaluate(buildAgain, { programs: [warm, ...list], nonce: Math.floor(Date.now() / 10) % 100_000_000 * 10, together }); got.rows.shift(); writeFileSync(to, JSON.stringify(got, null, 1));
    const sum = (k) => Math.round(got.rows.reduce((a, x) => a + (x[k] ?? 0), 0)); say(`${from}: ${got.rows.length} programs, ${got.rows.filter((x) => x.failed).length} failed; ${together ? `all built after ${got.built} ms` : `built ${sum('built')} ms`}, first draws ${sum('first')} ms, second draws ${sum('second')} ms, all ${got.all} ms`);
  } finally { await b.close().catch(() => {}); }
} else if (mode) { console.error('program-cost.mjs dump | alone: see the head of this file'); process.exit(2); }
