#!/usr/bin/env node
// Trial (#9942): pairs of stills on a Linux machine with NVIDIA cards, headless. Built pages are laid over the real world's
// address (serve.mjs), as on any other machine: no engine and no local world. One browser on one allowed card, a time limit,
// then everything down.
//
//   node tools/look-proof/card-pairs.mjs --job cu17 --pages <dir with one built page a name> --out <dir> [--cards 0]
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { browsersPath, resolvePlaywright } from '../playtest/lib/platform.mjs';
import { shotUrl } from './plan.mjs';
import { serveBuild } from './serve.mjs';

const { values: o } = parseArgs({ options: { job: { type: 'string' }, pages: { type: 'string' }, out: { type: 'string' }, cards: { type: 'string', default: '0' }, limit: { type: 'string', default: '600' } } });
const here = (p) => fileURLToPath(new URL(p, import.meta.url)), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const job = JSON.parse(readFileSync(here('./card-pairs.json'), 'utf8'))[o.job], out = resolve(o.out, o.job), allowed = o.cards.split(',').map(Number); mkdirSync(out, { recursive: true });
browsersPath(); const { chromium } = resolvePlaywright();

function ours() {
  const rows = execFileSync('ps', ['-eo', 'pid=,ppid='], { encoding: 'utf8' }).trim().split('\n').map((l) => l.trim().split(/\s+/).map(Number)), mine = new Set([process.pid]);
  for (let grew = true; grew;) { grew = false; for (const [pid, ppid] of rows) if (!mine.has(pid) && mine.has(ppid)) { mine.add(pid); grew = true; } }
  return mine;
}
function guard(where) {
  const mine = ours(), all = execFileSync('nvidia-smi', ['-q', '-x'], { encoding: 'utf8' }).split('<gpu id=').slice(1).map((g, card) => ({ card, usedMB: Number(/<fb_memory_usage>[\s\S]*?<used>(\d+)/.exec(g)?.[1]), mine: [...g.matchAll(/<process_info>[\s\S]*?<pid>(\d+)<\/pid>/g)].filter((m) => mine.has(+m[1])).length }));
  say('cards', where, JSON.stringify(all)); const wrong = all.filter((c) => c.mine && !allowed.includes(c.card)); if (wrong.length) throw new Error(`our browser is on card ${wrong.map((c) => c.card)}: closed`);
}
let browser = null, code = 0; const down = async () => { const b = browser; browser = null; await b?.close().catch(() => {}); };
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
const stop = setTimeout(async () => { say('time is up'); await down(); process.exit(2); }, Number(o.limit) * 1000);
try {
  guard('before'); browser = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
  for (const [label, arm] of Object.entries(job.arms)) {
    const { page: name, values } = typeof arm === 'string' ? { page: arm } : arm;
    const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, serviceWorkers: 'block', colorScheme: 'light', reducedMotion: 'no-preference' }), page = { address: 'https://soul.game/w/verdelis-eden/', hour: job.hour, views: job.views };
    await ctx.addInitScript({ path: here('./inpage.js') }); const from = await serveBuild(ctx, { world: page.address, dist: name === 'here' ? here('../../apps/web/dist') : join(resolve(o.pages), name) }), tab = await ctx.newPage(); tab.setDefaultTimeout(240_000);
    tab.on('pageerror', (e) => say('PAGEERROR', String(e).slice(0, 500))); tab.on('console', (m) => { if (m.type() === 'error' || /look|shader|webgl|three/i.test(m.text())) say(m.type(), m.text().slice(0, 1500)); });
    await tab.goto(shotUrl(page, { weather: 'clear', tier: 'full', query: job.query ?? '&merged' }, 'next'), { waitUntil: 'commit', timeout: 60_000 }); await tab.waitForFunction(() => window.__shotReady === true, null, { timeout: 240_000 });
    if (label === Object.keys(job.arms)[0]) { say('drawn by', await tab.evaluate(() => { const gl = window.__soulsEntity.renderer.getContext(), x = gl.getExtension('WEBGL_debug_renderer_info'); return gl.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : gl.RENDERER); })); guard('page open'); }
    await tab.waitForTimeout(1500); await tab.evaluate(async () => { const P = window.__lookProof; P.scene(); P.gap = 8; await P.waitFrames(5); return P.align(600000, 60); }); say('open', label, job.hour); if (values) await tab.evaluate(async (v) => { await window.__soulsLookNext.values(v); await window.__lookProof.waitFrames(40); }, values);
    let warm = false;
    for (const view of job.views) {
      const v = structuredClone(view); if (v.over) { const g = await tab.evaluate(([x, z]) => window.__soulsEntity.layer.groundAt(x, z), [v.at[0], v.at[2]]); v.eye[1] += g; v.at[1] += g; }
      await tab.evaluate(async (v) => { const P = window.__lookProof, f = v.fov ?? 45, C = P.camera ?? window.__soulsEntity?.camera; P.pin = { eye: v.eye, at: v.at, fov: f }; if (C) { Object.defineProperty(C, 'fov', { get: () => f, set() {}, configurable: true }); C.updateProjectionMatrix(); } window.__shotCamera = { eye: v.eye, at: v.at, lifted: 0, closer: 0, raised: 0 }; await P.step(20, 50); await P.waitFrames(12); }, v);
      await tab.waitForTimeout(warm ? 5000 : 45_000); warm = true; // the bounced light and the sun's map of still things
      await tab.evaluate(() => window.__lookProof.waitFrames(30)); const png = await tab.evaluate(async () => (await window.__lookProof.shot()).png); writeFileSync(join(out, `${v.name}-${label}.png`), Buffer.from(png.split(',')[1], 'base64')); say('STILL', v.name, label);
      if (job.flip) { const f = await tab.evaluate(async (flip) => {
        const P = window.__lookProof, i = window.__soulsEntity.renderer.info, set = async (on) => { window[flip] = on; await P.waitFrames(10); };
        const count = async () => { const was = i.autoReset; i.autoReset = false; i.reset(); await P.waitFrames(30); const o = [Math.round(i.render.calls / 30), Math.round(i.render.triangles / 30)]; i.autoReset = was; return o; };
        const png = async () => (await P.shot()).png, px = async (s) => { const im = await createImageBitmap(new Blob([Uint8Array.from(atob(s.split(',')[1]), (v) => v.charCodeAt(0))], { type: 'image/png' })), c = new OffscreenCanvas(im.width, im.height).getContext('2d'); c.drawImage(im, 0, 0); return c.getImageData(0, 0, im.width, im.height).data; };
        const off = (a, c) => { let sum = 0, far = 0; for (let k = 0; k < a.length; k += 4) { const d = Math.max(Math.abs(a[k] - c[k]), Math.abs(a[k + 1] - c[k + 1]), Math.abs(a[k + 2] - c[k + 2])); sum += d; if (d > 12) far++; } return [+(sum / (a.length / 4)).toFixed(3), +(400 * far / a.length).toFixed(3)]; };
        P.hold?.(); await set(false); const n = await count(), a = await px(await png()), a2 = await px(await png()); await set(true); const w = await count(), s = await png(), b = await px(s); await set(false); P.release?.(); return { png: s, said: { far: n, allMiddle: w, differs: off(a, b), againItself: off(a, a2) } }; }, job.flip);
        writeFileSync(join(out, `${v.name}-${label}-${job.flip}.png`), Buffer.from(f.png.split(',')[1], 'base64')); say('FLIP', v.name, label, 'draws and triangles a picture; mean of 255 and % of points off by more than 12', JSON.stringify(f.said)); }
    }
    for (const [n, line] of Object.entries(job.lines ?? {})) say('LINE', n, label, JSON.stringify(await tab.evaluate((t) => (0, eval)(t), line)).slice(0, 6000));
    if (job.front) { say('FRONT', JSON.stringify(await tab.evaluate(() => {
      const e = window.__soulsEntity, r = e.renderer, C = window.__lookProof.camera ?? e.camera, gl = r.getContext(); let scene = null; for (let o = e.layer.group ?? C; o; o = o.parent) scene = o;
      C.updateMatrixWorld(); const inv = C.projectionMatrixInverse, V = C.position.constructor, out = [];
      const lists = [0, 1, 2, 3].map((d) => { const l = r.renderLists.get(scene, d); return [l.opaque.length, l.transmissive.length, l.transparent.length]; }), depth = lists.findIndex((l) => l[0]), list = r.renderLists.get(scene, Math.max(0, depth)), drawn = new Set([...list.opaque, ...list.transparent].map((i) => i.object));
      const from = new V().setFromMatrixPosition(C.matrixWorld);
      for (const [px, py] of [[0, 0], [0, -0.8], [0.7, -0.6]]) {
        const dir = new V(px, py, 0.5).applyMatrix4(inv).applyMatrix4(C.matrixWorld).sub(from).normalize(), hits = [];
        scene.traverse((o) => { const g = o.geometry, P = g?.attributes?.position; if (!o.isMesh || !P || o.isInstancedMesh || o.isBatchedMesh || o.isSkinnedMesh) return; let seen = o.visible; for (let q = o.parent; q; q = q.parent) seen &&= q.visible; if (!seen && !drawn.has(o)) return;
          const M = o.matrixWorld.clone().invert(), a = from.clone().applyMatrix4(M), d = from.clone().add(dir).applyMatrix4(M).sub(a); if (!g.boundingSphere) g.computeBoundingSphere(); const c = g.boundingSphere.center.clone().sub(a), t0 = c.dot(d) / d.lengthSq(); if (c.lengthSq() - t0 * t0 * d.lengthSq() > g.boundingSphere.radius ** 2 * 1.01) return;
          const I = g.index, n = Math.min(I ? I.count : P.count, g.drawRange.start + g.drawRange.count), A = new V(), B = new V(), D = new V(); let best = Infinity, up = 0;
          for (let i = g.drawRange.start; i + 2 < n; i += 3) { const k = (j) => I ? I.getX(j) : j; A.fromBufferAttribute(P, k(i)); B.fromBufferAttribute(P, k(i + 1)).sub(A); D.fromBufferAttribute(P, k(i + 2)).sub(A); const h = d.clone().cross(D), det = B.dot(h); if (Math.abs(det) < 1e-12) continue; const s = a.clone().sub(A), u = s.dot(h) / det; if (u < 0 || u > 1) continue; const q = s.cross(B), v = d.dot(q) / det; if (v < 0 || u + v > 1) continue; const t = D.dot(q) / det; if (t > 1e-3 && t < best) { best = t; up = det; } }
          if (best < Infinity) { const m = Array.isArray(o.material) ? o.material[0] : o.material, prog = r.properties.get(m)?.currentProgram, item = [...list.opaque, ...list.transparent].find((i) => i.object === o); let way = []; for (let q = o; q; q = q.parent) way.push(q.name || q.type); hits.push({ t: +best.toFixed(3), name: way.slice(0, 5).join(' < '), id: o.id, seen, drawn: drawn.has(o), mat: m.name, type: m.type, id2: m.uuid.slice(0, 6), drawnWith: item?.material.uuid.slice(0, 6), side: m.side, up: Math.sign(up), order: o.renderOrder, transparent: m.transparent, opacity: m.opacity, write: m.colorWrite, offset: m.polygonOffset && [m.polygonOffsetFactor, m.polygonOffsetUnits], ground: prog ? gl.getShaderSource(prog.fragmentShader).includes('uGroundOwn') : null, attrs: Object.keys(g.attributes).join(), own: o.onBeforeRender.toString().length, layers: o.layers.mask }); } });
        hits.sort((x, y) => x.t - y.t); out.push({ at: [px, py], hits: hits.slice(0, 7) });
      }
      const flat = (v) => v?.isTexture ? `picture ${v.image?.width}x${v.image?.height} ${r.properties.get(v)?.__webglTexture ? 'on the card' : 'NOT ON THE CARD'}` : v?.toArray ? v.toArray() : Array.isArray(v) ? v.map(flat) : typeof v === 'object' && v ? Object.keys(v).slice(0, 5) : v, g = {}; let ground = null; scene.traverse((o) => { if (/^entity-terrain/.test(o.name)) ground ??= o; }); const u = r.properties.get(ground.material)?.uniforms ?? {}; for (const k of Object.keys(u)) if (/Ground|ground|Sun|Bounce|Volume/.test(k)) g[k] = flat(u[k].value);
      return { lists, depth, out, uniforms: g };
    })));
      for (const [name, text] of Object.entries(job.front)) { const said = await tab.evaluate(async (t) => { const e = window.__soulsEntity, r = e.renderer; let scene = null; for (let o = e.layer.group; o; o = o.parent) scene = o; try { return String(await new Function('scene', 'r', 'e', `return (async () => { ${t} })()`)(scene, r, e)); } catch (x) { return `threw ${x}`; } }, text); await tab.evaluate(async () => { await window.__lookProof.step(6, 50); await window.__lookProof.waitFrames(40); }); const png = await tab.evaluate(async () => (await window.__lookProof.shot()).png); writeFileSync(join(out, `front-${name}-${label}.png`), Buffer.from(png.split(',')[1], 'base64')); say('CHANGED', name, said.slice(0, 1500)); } }
    if (job.diag) { const found = await tab.evaluate(() => {
      const r = window.__soulsEntity.renderer, gl = r.getContext(), limits = {}; for (const k of ['MAX_TEXTURE_IMAGE_UNITS', 'MAX_VERTEX_TEXTURE_IMAGE_UNITS', 'MAX_COMBINED_TEXTURE_IMAGE_UNITS', 'MAX_VARYING_VECTORS', 'MAX_VARYING_COMPONENTS', 'MAX_VERTEX_UNIFORM_VECTORS', 'MAX_FRAGMENT_UNIFORM_VECTORS', 'MAX_FRAGMENT_UNIFORM_COMPONENTS', 'MAX_FRAGMENT_INPUT_COMPONENTS', 'MAX_VERTEX_OUTPUT_COMPONENTS', 'MAX_ARRAY_TEXTURE_LAYERS']) limits[k] = gl.getParameter(gl[k]);
      const all = r.info.programs.map((p) => { const linked = gl.getProgramParameter(p.program, gl.LINK_STATUS), n = linked ? gl.getProgramParameter(p.program, gl.ACTIVE_UNIFORMS) : 0; let pictures = 0; for (let i = 0; i < n; i++) { const u = gl.getActiveUniform(p.program, i); if (u && /^(35678|35679|35680|35682|36289|36292|36293|36298|36299|36300|36303|36306|36307|36308|36311)$/.test(u.type)) pictures += u.size; }
        return { name: p.name, key: p.cacheKey.replace(/[\s\S]{0,}?(\|look:)/, '$1').slice(0, 300), used: p.usedTimes, linked, pictures, log: linked ? '' : [gl.getProgramInfoLog(p.program), gl.getShaderInfoLog(p.vertexShader), gl.getShaderInfoLog(p.fragmentShader)].join(' || ').slice(0, 4000), text: linked ? '' : gl.getShaderSource(p.fragmentShader) }; });
      return { limits, error: gl.getError(), count: all.length, refused: all.filter((p) => !p.linked), most: all.filter((p) => p.linked).sort((a, b) => b.pictures - a.pictures).slice(0, 12).map(({ text, log, ...p }) => p) };
    }); for (const [i, p] of found.refused.entries()) { writeFileSync(join(out, `refused-${label}-${i}.glsl`), p.text ?? ''); delete p.text; } say('PROGRAMS', JSON.stringify(found)); }
    if (job.diag) say('WORN', JSON.stringify(await tab.evaluate(() => {
      const e = window.__soulsEntity, r = e.renderer, gl = r.getContext(), C = window.__lookProof.camera ?? e.camera, out = { units: gl.getParameter(gl.MAX_TEXTURE_IMAGE_UNITS), look: JSON.parse(JSON.stringify(window.__lookGround?.() ?? null)), meshes: [] }; let scene = null; for (let o = e.layer.group ?? e.layer.root ?? C; o; o = o.parent) scene = o;
      const near = [-7, 80]; out.root = scene?.type;
      scene?.traverse((o) => { const m = Array.isArray(o.material) ? o.material[0] : o.material; if (!o.isMesh || !m || !/terrain|lawn|ground|soil/i.test(o.name + ' ' + m.name)) return; const p = r.properties.get(m), prog = p?.currentProgram, src = prog ? gl.getShaderSource(prog.fragmentShader) ?? '' : '';
        let seen = o.visible; for (let q = o.parent; q; q = q.parent) seen &&= q.visible;
        out.meshes.push([o.name, o.type, m.name, m.type, seen, !!prog, src.includes('uGroundOwn'), src.includes('uGroundColour'), src.length, m.customProgramCacheKey?.().slice(0, 160)]); });
      return out;
    })));
    say('from the build', from.fromBuild, 'from the site, though the build should hold it:', from.fromSite.length, 'load', loadavg()[0].toFixed(0)); await ctx.close();
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); code = 1; } finally { clearTimeout(stop); await down(); say('everything down'); guard('after'); }
process.exit(code);
