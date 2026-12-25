// The camera by keys in an ordinary page of this checkout, the new look on by the worlds' own entries (the page's file is read with
// `on` true for the three worlds: what the switch would build). One short table of numbers.
//   node tools/look-proof/r1-keys.mjs <template> <eden|mars>
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { waitLive, watchConsole } from '../first-day/page.mjs';
const [, , template, kind] = process.argv, out = process.env.LOOKS_OUT, t0 = Date.now(), wait = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a.map((x) => typeof x === 'string' ? x : JSON.stringify(x)));
const K = { eden: { mid: [60, 60], far: [84, 0, 14], roof: { eye: [40, 9, -10], at: [100, 9, -10] } }, mars: { mid: [-1600, 1150], far: [-1560, 0, 1025], roof: { eye: [-30, 7, -15], at: [30, 7, -15] } } }[kind];
mkdirSync(out, { recursive: true }); let browser = null, code = 0; const rows = [];
const w = spawn(process.execPath, ['tools/look-proof/r1-world.mjs', template, join(out, 'world')], { env: { ...process.env, SOULS_HOME: join(out, 'home') }, stdio: ['pipe', 'pipe', 'inherit'] });
const page = await new Promise((ok, no) => { let t = ''; w.stdout.on('data', (b) => { t += b; const m = /PAGE (\S+)/.exec(t); if (m) ok(m[1]); }); w.on('exit', (n) => no(new Error(`world ended ${n}`))); });
try {
  say('world', new URL(page).pathname);
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
  const ctx = await browser.newContext({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1, locale: 'en-US', serviceWorkers: 'block' }), p = await ctx.newPage(), con = watchConsole(p); let turned = 0;
  await p.route(/\/assets\/[^/]+\.js(\?|$)/, async (r) => { const a = await r.fetch(), s = await a.text(); let n = 0;
    const b = s.replace(/((?:verdelis-eden-1|eden-2026-1|mars-2027-1)[`"'](?::|,)\s*\{\s*on:)!1/g, (_, x) => { n++; return `${x}!0`; }); turned += n; await r.fulfill({ response: a, body: b }); });
  await p.goto(`${page}?hour=12:00&weather=clear`, { waitUntil: 'commit' });
  await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0 && window.__soulsEntity?.camera, null, { timeout: 90_000 }); await waitLive(p, 30); await wait(8000);
  const st = await p.evaluate(() => ({ look: performance.getEntriesByType('resource').some((x) => /\/runtime-[\w-]+\.js/.test(x.name)), gl: (() => { const g = window.__soulsEntity.renderer.getContext(), e = g.getExtension('WEBGL_debug_renderer_info'); return e ? g.getParameter(e.UNMASKED_RENDERER_WEBGL) : ''; })() }));
  say('switched entries', turned, st); await p.screenshot({ path: join(out, `${kind}-open.jpg`), type: 'jpeg', quality: 88 });
  // the camera becomes the visitor's: a short pull at the picture, as a visitor does
  await p.click('.camera-main', { timeout: 3000 }).catch(() => {}); await p.mouse.move(800, 480); await p.mouse.down(); await p.mouse.move(814, 484, { steps: 4 }); await p.mouse.up(); await wait(400);
  const place = (v) => p.evaluate((v) => { const w = window.__soulsEntity; w.camera.position.set(...v.eye); w.controls.target.set(...v.at); w.controls.update?.(); }, v);
  // the land on a grid of 8 m, read from the page's own ground under the eye
  const grid = await p.evaluate(async ([mx, mz]) => { const w = window.__soulsEntity, g = [], next = () => new Promise(requestAnimationFrame);
    for (let i = -14; i <= 14; i++) for (let k = -14; k <= 14; k++) { const x = mx + i * 8, z = mz + k * 8; w.camera.position.set(x, 120, z); w.controls.target.set(x, 0, z - 60); await next(); await next(); g.push([x, z, window.__soulsCameraGround?.ground ?? null]); } return g; }, K.mid);
  const at = new Map(grid.map(([x, z, y]) => [`${x},${z}`, y])); let slope = null;
  for (const [x, z, y] of grid) for (const [dx, dz] of [[8, 0], [-8, 0], [0, 8], [0, -8]]) { const ys = [y, 1, 2, 3].map((n, i) => i ? at.get(`${x + dx * i},${z + dz * i}`) : n); if (ys.some((v) => v === null || v === undefined)) continue;
    const s = [1, 2, 3].map((i) => (ys[i] - ys[i - 1]) / 8); if (Math.min(...s) > 0.05 && Math.max(...s) < 0.7 && (!slope || Math.min(...s) > slope.s)) slope = { s: Math.min(...s), x, z, y, dx: dx / 8, dz: dz / 8, rise: +(ys[3] - y).toFixed(1) }; }
  say('land', { least: Math.min(...grid.map((g) => g[2] ?? 1e9)), most: Math.max(...grid.map((g) => g[2] ?? -1e9)), unknown: grid.filter((g) => g[2] === null).length, slope });
  // an upstairs room: a bed or a table that stands 2.4 to 7 m over the land
  const up = await p.evaluate(() => { const m = window.__soulsEntity.layer.model, all = []; for (const e of m.entities.values()) { if (!/bed|table|chair|desk|sofa|shelf/i.test(`${e.def} ${e.name ?? ''} ${e.id}`)) continue; const q = m.worldPose(e); if (q.y > 2.4) all.push([e.id, e.def, +q.x.toFixed(2), +q.y.toFixed(2), +q.z.toFixed(2)]); } return all; });
  say('high furniture', up.length, up.slice(0, 5));
  /** Holds keys for `ms`, then lets go and looks on for 0.8 s; every frame's eye and ground. */
  const walk = async (name, v, keys, ms, pic) => {
    await place(v); await wait(1500);
    await p.evaluate(() => { const L = window.__rows = [], c = window.__soulsEntity.camera; window.__go = true; const f = (t) => { const q = c.position, g = window.__soulsCameraGround; L.push([t, q.x, q.y, q.z, g?.ground ?? null, g?.lifted ?? 0]); if (window.__go) requestAnimationFrame(f); }; requestAnimationFrame(f); });
    for (const k of keys) await p.keyboard.down(k); const a = await p.evaluate(() => performance.now()); await wait(ms / 2); if (pic) await p.screenshot({ path: join(out, `${kind}-${name}.jpg`), type: 'jpeg', quality: 85 }); await wait(ms / 2);
    const b = await p.evaluate(() => performance.now()); for (const k of keys.slice().reverse()) await p.keyboard.up(k); await wait(800);
    const L = await p.evaluate(() => { window.__go = false; return window.__rows; }), run = keys.includes('Shift'), rise = keys.some((k) => k === 'e' || k === 'q');
    const expect = (h) => { const s = 1.5 + 0.375 * Math.max(0, Math.min(1400, h) - 1.2); return run ? 4 * s + 3 : s; };
    const held = [], dts = []; for (let i = 1; i < L.length; i++) { const dt = (L[i][0] - L[i - 1][0]) / 1000; if (L[i][0] < a + 350 || L[i][0] > b) continue; dts.push(dt); const d = rise ? Math.abs(L[i][2] - L[i - 1][2]) : Math.hypot(L[i][1] - L[i - 1][1], L[i][3] - L[i - 1][3]); held.push({ d, dt, h: L[i][2] - (L[i][4] ?? 0), y: L[i][2] }); }
    // over about 0.1 s, so that the moment a frame is written down in does not count as a jump
    const parts = []; for (let i = 0; i + 6 <= held.length; i += 6) { const s = held.slice(i, i + 6), t = s.reduce((x, y) => x + y.dt, 0), h = s.reduce((x, y) => x + y.h, 0) / 6; parts.push({ v: s.reduce((x, y) => x + y.d, 0) / t, h, e: expect(h) }); }
    const vs = parts.map((x) => x.v), med = vs.slice().sort((x, y) => x - y)[vs.length >> 1], after = L.filter((r) => r[0] > b), end = after.at(-1), still = after.find((r) => Math.hypot(r[1] - end[1], r[2] - end[2], r[3] - end[3]) < 0.002);
    const row = { name, keys: keys.join('+'), h: [held[0]?.h, held.at(-1)?.h].map((x) => +x.toFixed(2)), speed: +med.toFixed(2), from: +vs[0].toFixed(2), to: +vs.at(-1).toFixed(2), least: +Math.min(...vs).toFixed(2), most: +Math.max(...vs).toFixed(2), offRule: +Math.max(...parts.map((x) => Math.abs(x.v / x.e - 1) * 100)).toFixed(0) + '%', stepJump: +Math.max(...parts.slice(1).map((x, i) => Math.abs(x.v / parts[i].v - 1) * 100)).toFixed(0) + '%', stood: held.filter((x) => x.d < 1e-4).length, leastOverGround: +Math.min(...L.map((r) => r[2] - (r[4] ?? -1e9))).toFixed(2), climbed: +(L.at(-1)[2] - L[0][2]).toFixed(2), stillAfterMs: still ? Math.round(still[0] - b) : null, frames: held.length, slowestFrameMs: +(Math.max(...dts) * 1000).toFixed(0) };
    rows.push({ ...row, L: L.map((r) => r.map((x) => x === null ? null : +x.toFixed(3))) }); say('ROW', row); writeFileSync(join(out, `keys-${kind}.json`), JSON.stringify(rows)); };
  const g0 = at.get(`${K.mid[0]},${K.mid[1]}`) ?? 0, low = (y) => ({ eye: [K.mid[0], g0 + y, K.mid[1]], at: [K.mid[0] - 30, g0 + y, K.mid[1]] });
  for (const run of [false, true]) { const s = run ? ['Shift'] : [], n = run ? '-shift' : '';
    await walk(`ground${n}`, low(1.4), [...s, 'w'], 3000);
    if (slope) await walk(`slope-up${n}`, { eye: [slope.x, slope.y + 1.4, slope.z], at: [slope.x + slope.dx * 30, slope.y + 1.4 + slope.rise, slope.z + slope.dz * 30] }, [...s, 'w'], run ? 2200 : 5000, !run);
    await walk(`roof${n}`, K.roof, [...s, 'w'], run ? 3000 : 9000, !run);
    for (const h of [20, 60, 300]) await walk(`high-${h}${n}`, low(h), [...s, 'w'], 2500);
    await walk(`rise${n}`, low(1.4), [...s, 'e'], 4000); await walk(`sink${n}`, low(12), [...s, 'q'], 6000); }
  if (slope) await walk('slope-down', { eye: [slope.x + slope.dx * 24, slope.y + slope.rise + 1.4, slope.z + slope.dz * 24], at: [slope.x, slope.y + 1.4, slope.z] }, ['w'], 5000);
  for (const [i, u] of up.slice(0, 2).entries()) { const [, , x, y, z] = u; await walk(`upstairs-${i}`, { eye: [x, y + 1.6, z], at: [x + 10, y + 1.6, z] }, ['w'], 2000, true); await walk(`upstairs-${i}-q`, { eye: [x, y + 1.6, z], at: [x + 10, y + 1.6, z] }, ['q'], 2000); }
  say('page errors', con.errors.length, con.errors.slice(0, 6));
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); code = 1; } finally { await browser?.close().catch(() => {}); w.stdin.end(); await Promise.race([new Promise((r) => w.on('exit', r)), wait(15_000)]); say('down'); }
process.exit(code);
