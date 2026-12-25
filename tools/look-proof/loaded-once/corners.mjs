// #10663: merged shapes with directions and colours in full numbers (as main), in 4 bytes, and with colours in half floats: one page, clock held,
// merged anew for each arm. Buffers on the card, programs, draws, the time packing takes, and pictures. Trial only.
// node corners.mjs pictures <template> <hours> <name in corners-views.json> [more of the address]    (inside looks.mjs --run; files into $LOOKS_OUT)
// node corners.mjs keep <template> <kept folder> [more]        node corners.mjs time <kept folder> <out> <name in corners-views.json> [seconds a turn] [hour] [more]
import { createRequire } from 'node:module'; import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'; import { loadavg } from 'node:os'; import { join, resolve } from 'node:path'; import { answerFrom, fillFrom, isPointer, Kept } from '../kept.mjs';
const { chromium } = createRequire(new URL('../../../apps/web/package.json', import.meta.url))('@playwright/test'), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const [, , mode, ...args] = process.argv, mac = process.platform === 'darwin', mid = (x, q = 0.5) => { const s = [...x].sort((a, b) => a - b); return s.length ? s[Math.min(s.length - 1, Math.floor(s.length * q))] : null; };
/** In the page, before anything else: how many bytes of buffers are on the card. */
const count = () => { const B = (window.__buffers = { bytes: 0, n: 0 }), P = WebGL2RenderingContext.prototype, size = new WeakMap(), at = new Map(), { bindBuffer, bufferData, deleteBuffer } = P;
  P.bindBuffer = function (t, b) { at.set(t, b); return bindBuffer.call(this, t, b); };
  P.bufferData = function (t, d, ...r) { let b = at.get(t); if (t === 34963) b = this.getParameter(34965); if (b) { B.bytes -= size.get(b) ?? 0; if (!size.has(b)) B.n++; const n = typeof d === 'number' ? d : d.byteLength; size.set(b, n); B.bytes += n; } return bufferData.call(this, t, d, ...r); };
  P.deleteBuffer = function (b) { if (b && size.has(b)) { B.bytes -= size.get(b); B.n--; size.delete(b); } return deleteBuffer.call(this, b); }; };
const open = async (browser, address, hour, more, before) => {
  const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, locale: 'en-US', serviceWorkers: 'block' }); await ctx.addInitScript(count); await ctx.addInitScript({ path: new URL('../inpage.js', import.meta.url).pathname }); await before?.(ctx);
  const p = await ctx.newPage(), errors = []; p.on('pageerror', (e) => errors.push(String(e).slice(0, 200))); p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
  await p.goto(`${address}?shot=1&merged&hour=${hour}&weather=clear&dpr=1${more ? '&' + more : ''}`, { waitUntil: 'commit', timeout: 60_000 }); await p.waitForFunction(() => window.__soulsEntity?.camera && window.__shotReady === true, null, { timeout: 120_000 });
  let was = '', since = Date.now(); const t = since; while (Date.now() - t < 45_000 && Date.now() - since < 3000) { const now = await p.evaluate(() => { const s = window.__soulsEntity, i = s.renderer.info.memory; return `${s.layer.drawn.size} ${i.geometries} ${i.textures}`; }); if (now !== was) { was = now; since = Date.now(); } await sleep(250); }
  const merged = await p.waitForFunction(() => { const s = window.__corners.state(); return !s.preparing && s.batches > 0; }, null, { timeout: 60_000 }).then(() => true, () => false); if (!merged && mode !== 'keep') throw Error('nothing is merged in this page: ' + JSON.stringify(await p.evaluate(() => window.__corners.state())).slice(0, 500));
  return { ctx, p, errors, merged, settled: Date.now() - since >= 3000 ? was : `NOT SETTLED ${was}` };
};
/** Everything merged anew in one form, and what that costs. */
const arm = (p, name) => p.evaluate(async (name) => {
  const C = window.__corners, P = window.__lookProof, S = window.__soulsEntity, before = C.state().generation, t = new Event('t').timeStamp, now = () => new Event('t').timeStamp - t; C.again(name);
  while (now() < 30_000) { await new Promise((r) => setTimeout(r, 50)); const s = C.state(); if (!s.preparing && s.batches > 0 && s.generation > before) break; }
  const took = Math.round(now()); if (!C.state().batches) throw Error('nothing merged anew'); await P.waitFrames(8); const s = C.state();
  const kinds = {}; C.group.traverse((o) => { if (o.isMesh) for (const [k, a] of Object.entries(o.geometry.attributes)) { const key = `${k} ${a.array.constructor.name}`; kinds[key] = (kinds[key] ?? 0) + 1; } });
  return { arm: name, took, packing: +C.ms.toFixed(1), longest: +C.longest.toFixed(1), corners: C.corners, fine: C.fine, pieces: C.pieces, limitsMB: s.mergedBytes / 1e6, cardMB: s.cardBytes / 1e6, batches: s.batches, meshes: s.batchedMeshes, skipped: s.budgetSkippedMeshes, fallback: s.fallbackLastRender, programs: S.renderer.info.programs.length, kinds };
}, name);
/** A dark wall of a merged thing, from 1.2 m away: found from the other views by rays. */
const darkWall = (p, views) => p.evaluate((views) => {
  const S = window.__soulsEntity, sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], cr = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; let best = null;
  const meet = (m, eye, dir) => { const g = m.geometry, q = g.attributes.position, idx = g.index, n = (idx?.count ?? q.count) / 3, e = m.matrixWorld.elements, at = (k) => (idx ? idx.getX(k) : k), W = (i) => { const x = q.getX(i), y = q.getY(i), z = q.getZ(i); return [e[0] * x + e[4] * y + e[8] * z + e[12], e[1] * x + e[5] * y + e[9] * z + e[13], e[2] * x + e[6] * y + e[10] * z + e[14]]; }; let near = null;
    for (let t = 0; t < n; t++) { const i = at(t * 3), A = W(i), u = sub(W(at(t * 3 + 1)), A), v = sub(W(at(t * 3 + 2)), A), h = cr(dir, v), a = dot(u, h); if (Math.abs(a) < 1e-9) continue; const s = sub(eye, A), x = dot(s, h) / a; if (x < 0 || x > 1) continue; const k = cr(s, u), y = dot(dir, k) / a; if (y < 0 || x + y > 1) continue; const d = dot(v, k) / a; if (d > 0.3 && (!near || d < near.d)) near = { d, i, n: cr(u, v) }; }
    return near; };
  const things = []; S.scene.traverse((o) => { if (o.isMesh && !o.isInstancedMesh && !o.isSkinnedMesh && o.material?.isMeshStandardMaterial && !o.material.transparent && !o.name.startsWith('Derived') && o.geometry.attributes.position && !/ground|terrain|lawn/.test(o.name)) { o.geometry.boundingSphere ?? o.geometry.computeBoundingSphere(); things.push(o); } });
  for (const v of views) for (let k = 0; k < 40; k++) {
    const f = sub(v.at, v.eye), yaw = Math.atan2(f[0], f[2]) + ((k % 10) - 4.5) * 0.09, up = f[1] / Math.hypot(...f) + (Math.floor(k / 10) - 1) * 0.07, c = Math.sqrt(1 - Math.min(0.9, up * up)), dir = [Math.sin(yaw) * c, up, Math.cos(yaw) * c]; let hit = null;
    for (const m of things) { const s = m.geometry.boundingSphere, e = m.matrixWorld.elements, C = s.center, o = sub([e[0] * C.x + e[4] * C.y + e[8] * C.z + e[12], e[1] * C.x + e[5] * C.y + e[9] * C.z + e[13], e[2] * C.x + e[6] * C.y + e[10] * C.z + e[14]], v.eye), along = dot(o, dir), r = s.radius * Math.max(Math.hypot(e[0], e[1], e[2]), Math.hypot(e[4], e[5], e[6]), Math.hypot(e[8], e[9], e[10])); if (along < -r || dot(o, o) - along * along > r * r || (hit && along - r > hit.d)) continue; const h = meet(m, v.eye, dir); if (h && (!hit || h.d < hit.d)) hit = { ...h, m }; }
    if (!hit || hit.d > 45) continue; const nl = Math.hypot(...hit.n), n = hit.n.map((q) => q / nl); if (Math.abs(n[1]) > 0.2 || Math.abs(dot(n, dir)) < 0.3) continue;
    const mc = hit.m.material.color, vc = hit.m.material.vertexColors && hit.m.geometry.attributes.color, col = vc ? [mc.r * vc.getX(hit.i), mc.g * vc.getY(hit.i), mc.b * vc.getZ(hit.i)] : [mc.r, mc.g, mc.b], light = col[0] + col[1] + col[2];
    if (light > 0.005 && (!best || light < best.light)) { const side = dot(n, dir) > 0 ? -1 : 1, at = dir.map((q, i) => v.eye[i] + q * hit.d); best = { light, colour: col.map((q) => +q.toFixed(4)), name: hit.m.name, at, eye: at.map((q, i) => q + n[i] * side * 1.2) }; }
  }
  return best;
}, views);
const launch = () => chromium.launch({ headless: true, channel: 'chromium', args: mode === 'time' ? ['--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit', ...(mac ? ['--use-angle=metal'] : ['--no-sandbox', '--disable-dev-shm-usage'])] : ['--no-sandbox', '--disable-dev-shm-usage'] });
const start = async (template) => { const { startOldPage } = await import('../../playtest/arena/new-engine/old-page.mjs'); return startOldPage({ template: resolve(template), dir: join(process.env.LOOKS_OUT ?? '.local', 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 300_000, log: () => {} }); };
let world, browser; const png = (file, s) => writeFileSync(file, Buffer.from(s.png.split(',')[1], 'base64'));
try {
  if (mode === 'pictures') {
    const [template, hours, viewText, more] = args, out = process.env.LOOKS_OUT, views = JSON.parse(readFileSync(new URL('./corners-views.json', import.meta.url)))[viewText], r = { template, more, hours: {} }, save = () => writeFileSync(join(out, 'corners.json'), JSON.stringify(r, null, 1));
    world = await start(template); say('world stands'); browser = await launch();
    for (const hour of hours.split(',')) {
      const { ctx, p, errors, settled } = await open(browser, world.page, hour, more), h = (r.hours[hour] = { settled, errors, arms: [] }), tag = hour.replace(':', ''); say(hour, settled);
      h.clock = await p.evaluate(async () => { const P = window.__lookProof; P.scene(); P.gap = 8; await P.waitFrames(5); return P.align(600_000, 60); });
      const all = { ...views }, wall = await darkWall(p, Object.values(views)).catch((e) => ({ failed: String(e).slice(0, 200) })); h.wall = wall; if (wall?.eye) all.wall = { eye: wall.eye, at: wall.at }; say('dark wall', JSON.stringify(wall));
      for (const [i, name] of ['full', 'fine', 'half', 'full'].entries()) {
        const a = await arm(p, name); h.arms.push(a); a.draws = {};
        for (const [v, pin] of Object.entries(all)) { await p.evaluate((pin) => window.__lookProof.aim({ ...pin, fov: 45 }), pin); await p.evaluate(() => window.__lookProof.waitFrames(8)); const s = await p.evaluate(() => window.__lookProof.shot()); png(join(out, `${tag}-${v}-${i}-${name}.png`), s); a.draws[v] = await p.evaluate(() => window.__soulsEntity.renderer.info.render.calls); }
        Object.assign(a, await p.evaluate(() => ({ buffersMB: window.__buffers.bytes / 1e6, buffers: window.__buffers.n }))); say(JSON.stringify(a)); save();
      }
      await ctx.close();
    }
  } else if (mode === 'keep') {
    const [template, folder, more] = args, kept = Kept.make(resolve(folder), ''); world = await start(template); say('world stands'); kept.index.world = world.page; browser = await launch();
    const { settled, errors, ctx } = await open(browser, world.page, '12:00', more, async (ctx) => { await fillFrom(ctx, kept); ctx.on('response', (r) => { if (/\/pointer$/.test(new URL(r.url()).pathname) && r.ok()) kept.stands(Date.now()); }); });
    say('kept', kept.save(), 'answers; page:', settled, 'errors', JSON.stringify(errors).slice(0, 300), 'pointer known:', Object.keys(kept.index.answers).some((k) => isPointer(k.split(' ')[0]))); await ctx.close();
  } else {
    const [folder, outText, viewText, secs = '15', hour = '12:00', more] = args, kept = Kept.open(resolve(folder)), out = resolve(outText), views = JSON.parse(readFileSync(new URL('./corners-views.json', import.meta.url)))[viewText], r = { hour, more, views: {} }, save = () => writeFileSync(join(out, 'corners-time.json'), JSON.stringify(r, null, 1)); mkdirSync(out, { recursive: true }); browser = await launch();
    const { p, errors, settled } = await open(browser, kept.index.world, hour, more, (ctx) => answerFrom(ctx, kept)); Object.assign(r, { settled, errors, missing: [...kept.missing] });
    r.world = await p.evaluate(async () => { const P = window.__lookProof; P.scene(); P.gap = 8; await P.waitFrames(5); return { clock: await P.align(600_000, 60), gpu: P.gpuName() }; }); say('page', settled, JSON.stringify(r.world), 'missing', r.missing.length);
    const turn = async (n) => p.evaluate((n) => window.__lookProof.time(n), n), row = (t) => Object.fromEntries(['cpu', 'interval', 'gpu'].map((k) => [k, { median: mid(t[k]), p90: mid(t[k], 0.9), n: t[k].length }]));
    r.pack = []; for (const [v, pin] of Object.entries(views)) {
      await p.evaluate((pin) => window.__lookProof.aim({ ...pin, fov: 45 }), pin); await p.evaluate(() => window.__lookProof.waitFrames(8)); const first = await turn(40), n = Math.max(40, Math.round((+secs * 1000) / mid(first.interval))), turns = (r.views[v] = []);
      for (const name of ['full', 'fine', 'fine', 'full', 'full', 'fine', 'fine', 'full']) { const a = await arm(p, name); r.pack.push(a); const load = loadavg()[0], t = await turn(n); turns.push({ arm: name, load: [load, loadavg()[0]], ...row(t), disjoint: t.disjoint }); say(v, name, JSON.stringify(turns.at(-1))); save(); }
    }
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); process.exitCode = 1; } finally { await Promise.race([browser?.close().catch(() => {}), sleep(10_000)]); await Promise.race([world?.stop?.().catch(() => {}), sleep(20_000)]); process.exit(); }
