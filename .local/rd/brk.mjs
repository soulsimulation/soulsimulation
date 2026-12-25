// Trial, never merged: a page left open while a local test world's land grows, shrinks and loses its line, beside a page opened afterwards. Fake minds.
//   node brk.mjs <case> <out> <work>
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { launchArgs, resolvePlaywright } from '../../tools/playtest/lib/platform.mjs';
import { shot, waitLive, watchConsole } from '../../tools/first-day/page.mjs';
const CASE = process.argv[2], out = resolve(process.argv[3]), work = resolve(process.argv[4]); mkdirSync(out, { recursive: true }); mkdirSync(join(work, 'home/.souls'), { recursive: true }); mkdirSync(join(work, 'world'), { recursive: true });
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms))), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(7), ...a), J = (o, n = 900) => JSON.stringify(o ?? null).slice(0, n);
const facts = { case: CASE, rows: [], wrong: [] }, save = () => writeFileSync(join(out, 'facts.json'), JSON.stringify(facts, null, 1));
const SRC = resolve(process.env.SOUL_CLIENT_SRC), GOD = join(SRC, 'creator/souls-god.mjs'), PKG = process.env.V2_REPLICA_PKG, home = join(work, 'home/.souls');
const env = { PATH: process.env.PATH, HOME: join(work, 'home'), SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR ?? '/tmp' };
const last = (t) => { for (const l of String(t).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };
const node = (args, { ms = 200_000, onText } = {}) => new Promise((ok) => { const s = Date.now(), p = spawn(process.execPath, args, { env, cwd: work, stdio: ['ignore', 'pipe', 'pipe'] }); let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), ms); p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, ms: Date.now() - s, out: o, err: e, answer: last(o) }); }); });
const god = async (...w) => { const r = await node([GOD, ...w.map(String)]); r.ok = r.code === 0 && r.answer?.ok !== false; if (!r.ok) say('god', w.join(' ').slice(0, 90), 'NOT OK', (r.out + r.err).trim().slice(0, 360)); return r; };
let world = null, browser = null, seat = null, ground = null, over = false;
const down = async () => { over = true; await Promise.race([browser?.close().catch(() => {}), sleep(10_000)]); await Promise.race([Promise.all([node([GOD, 'quit'], { ms: 10_000 }), seat?.stop()]), sleep(12_000)]).catch(() => {}); await Promise.race([world?.stop().catch(() => {}), sleep(30_000)]); };
const mins = Number(process.env.MINS ?? 38); setTimeout(async () => { say('TIME'); facts.wrong.push('time'); save(); await down(); process.exit(3); }, mins * 60_000).unref();
async function pairHome() { const grant = `creator-${JSON.parse(readFileSync(join(world.world.dir, 'world/world.json'), 'utf8')).creator}`; let done = false;
  const r = await node([join(SRC, 'pair/pair.mjs'), '--directory', world.world.directory, '--world', world.slug, '--gateway', world.world.gateway, '--device', 'table', '--label', 'table', '--creator', grant], { onText: async (o) => { const a = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve'); if (!a || done) return; done = true; const q = await fetch(new URL('/v1/pair/approve', world.world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: a.code, confirm: true, test_person: 'Ada' }) }); if (q.status !== 200) say('approval', q.status); } }); if (r.code !== 0) throw new Error('pairing: ' + (r.out + r.err).slice(-500)); }
const PHONE = CASE.startsWith('phone');
/** Before the page's own code: what its reader says of the ground, the long pictures. */
function early() { const F = window.__g = { grounds: [], long: [], last: 0 }, Own = window.Worker;
  window.Worker = class extends Own { constructor(...a) { super(...a); this.addEventListener('message', (e) => { try { const m = e.data; if (m?.t === 'ground') { F.grounds.push([Math.round(performance.now()), m.g.t, m.g.t === 'sheets' ? m.g.sheets.length : m.g.t === 'late' ? m.g.what : `${m.g.x},${m.g.z}`, m.g.gone?.length ?? 0]); return; } const c = m?.t === 'snapshot' ? m.s : m?.t === 'part' ? m.p : null; for (const n of c?.nodes ?? []) { if (/:ground(@|$)/.test(String(n.kind))) F.grounds.push([Math.round(performance.now()), m.t, n.tiles?.length ?? null, n.far?.length ?? null, n.farBox ?? null, n.tilesChanged?.length ?? null]); if (n.bounds) F.grounds.push([Math.round(performance.now()), 'bounds', JSON.stringify(n.outline)]); } if (F.grounds.length > 4000) F.grounds.splice(0, 2000); } catch { /* no */ } }); } };
  const go = (t) => { if (F.last && t - F.last > 400) F.long.push(Math.round(t - F.last)); F.last = t; requestAnimationFrame(go); }; requestAnimationFrame(go); }
let blocked = null, aborted = 0;
async function open(who, { block = false } = {}) {
  const ctx = await browser.newContext({ ...(PHONE ? { viewport: { width: 390, height: 760 }, deviceScaleFactor: 1, isMobile: true, hasTouch: true, userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1' } : { viewport: { width: 720, height: 450 }, deviceScaleFactor: 1 }), locale: 'en-US' });
  if (block) await ctx.route((u) => /\/s\/|\/views\/|\/history\//.test(u.pathname), (r) => { if (blocked?.(r.request().url())) { aborted++; return r.abort('internetdisconnected'); } return r.continue(); });
  const p = await ctx.newPage(), con = watchConsole(p), errs = []; p.on('pageerror', (e) => { errs.push(String(e.stack ?? e).slice(0, 500)); say(who, 'PAGE ERROR', String(e.stack ?? e).slice(0, 400)); }); await p.addInitScript(early); const s = Date.now();
  await p.goto(`${world.page}${world.page.includes('?') ? '&' : '?'}hour=10:30`, { waitUntil: 'domcontentloaded', timeout: 180_000 }); const live = await waitLive(p, 240);
  await p.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.layer?.model?.entities?.size, null, { timeout: 240_000 }); await sleep(6000); say(who, 'open; live', live, 'ready after', Date.now() - s, 'ms'); return { who, p, con, errs, close: () => ctx.close().catch(() => {}) };
}
const V = { mid: { eye: [0, 160, 180], at: [0, 0, 0] } };
const aim = async (p, v, up = null) => { const q = typeof v === 'string' ? V[v] : v; const f = () => p.evaluate(([q, up]) => { const s = window.__soulsEntity; s.controls.maxDistance = 9000; const e = [...q.eye]; if (up !== null) e[1] = (s.layer.groundAt(e[0], e[2]) ?? 0) + up; s.controls.target.set(...q.at); s.camera.position.set(...e); s.camera.lookAt(...q.at); s.controls.update?.(); }, [q, up]).catch((e) => say('no aim', String(e).slice(0, 160))); const taken = await p.evaluate((q) => { const detail = { x: q.at[0], y: q.at[1], z: q.at[2], distance: 120, taken: false }; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail })); return detail.taken; }, q).catch(() => null); await sleep(2500); await f(); await sleep(1200); await f(); return taken; };
/** What a page holds and draws of the land: bounds, heights on a grid, what is drawn at each of those points, the things. */
const holds = (p) => p.evaluate(() => { const L = window.__soulsEntity.layer, R = window.__soulsEntity.renderer, B = 256, far = L.far, own = L.groundShown, g = [], d = [], X = 2300, S = 61;
  const cells = new Set(); if (far) { const ix = far.mesh.geometry.index.array, q = far.mesh.geometry.attributes.position.array; for (let t = 0; t < ix.length; t += 3) { const a = ix[t], b = ix[t + 1], c = ix[t + 2]; if (a === b || b === c) continue; const x = Math.min(q[a * 3], q[b * 3], q[c * 3]), z = Math.min(q[a * 3 + 2], q[b * 3 + 2], q[c * 3 + 2]); if (Math.max(q[a * 3], q[b * 3], q[c * 3]) > x && Math.max(q[a * 3 + 2], q[b * 3 + 2], q[c * 3 + 2]) > z) cells.add(`${x / 32},${z / 32}`); } }
  const near = new Map(); for (const [k, m] of L.sectors) { const a = m.geometry.attributes.position, q = new Map(); for (let i = 0; i < a.count; i++) { const x = a.getX(i), z = a.getZ(i), y = a.getY(i), c = `${Math.round(x / 4)},${Math.round(z / 4)}`; if (!(q.get(c) > y)) q.set(c, y); } near.set(k, q); }
  for (let x = -X; x <= X; x += S) for (let z = -X; z <= X; z += S) { let h = null; try { h = L.groundAt(x, z); } catch { h = 'threw'; } g.push(typeof h === 'number' ? Math.round(h * 100) / 100 : h);
    const q = near.get(`${Math.floor(x / B)},${Math.floor(z / B)}`); let y = q ? q.get(`${Math.round(x / 4)},${Math.round(z / 4)}`) ?? null : null; if (q === undefined && far) y = cells.has(`${Math.floor(x / 32)},${Math.floor(z / 32)}`) ? 'far' : null; d.push(y === null ? 0 : y === 'far' ? 2 : 1); }
  const things = {}, places = {}; for (const [k, e] of L.model.entities) things[k] = JSON.stringify([e.def, e.p?.map((v) => Math.round(v * 100) / 100), e.params ?? null, e.shape ?? null, e.s ?? 1, e.in]); for (const [k, r] of L.drawn) { const o = r?.obj; if (o) places[k] = [o.position.x, o.position.y, o.position.z].map((v) => Math.round(v * 20) / 20).join(); }
  let hz = null; const h = L.horizon?.geometry; if (h) { h.computeBoundingBox(); const q = h.boundingBox; hz = [q.min.x, q.min.z, q.max.x, q.max.z].map(Math.round); }
  return { bounds: L.groundExtent()?.map((v) => Math.round(v * 10) / 10) ?? null, extent: L.worldExtent(), sheets: !!L.land, tiles: own?.size ?? null, simple: far ? [far.blocks.nx, far.blocks.nz] : null, squares: L.sectors.size, coarse: L.coarse?.size ?? 0, horizon: hz, g, d, things, places, pill: document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? null, geometries: R.info.memory.geometries, textures: R.info.memory.textures, grounds: window.__g.grounds.slice(-5), long: window.__g.long.splice(0) }; });
const calm = async (p, ms = 25_000) => { const s = Date.now(); let was = ''; while (Date.now() - s < ms) { await sleep(1500); const now = await p.evaluate(() => { const L = window.__soulsEntity.layer; return JSON.stringify([L.groundExtent(), !!L.land, L.sectors.size, !!L.groundWork, L.groundMaker?.busy ?? false, L.model.entities.size, L.landChanged.size]); }).catch(() => ''); if (now === was && /false,(false),\d+,0\]$/.test(now)) return Date.now() - s; was = now; } return -1; };
const diff = (a, b) => { const k = new Set([...Object.keys(a), ...Object.keys(b)]); return [...k].filter((i) => a[i] !== b[i]); };
/** The open page beside one opened now, both looking at the same place. */
async function compare(name, A, { view = 'mid', expect = null, pics = true, reuse = null } = {}) {
  await calm(A.p); await aim(A.p, view); const C = reuse ?? await open(`fresh at ${name}`); await aim(C.p, view); await calm(C.p); await calm(A.p); const a = await holds(A.p), c = await holds(C.p);
  const gd = a.g.map((v, i) => [v, c.g[i], i]).filter(([v, w]) => v !== w && !(typeof v === 'number' && typeof w === 'number' && Math.abs(v - w) < 0.02)), dd = a.d.map((v, i) => [v, c.d[i], i]).filter(([v, w]) => (v === 0) !== (w === 0)), n = 2 * 2300 / 61 | 0, at = (i) => { const w = Math.floor(2300 * 2 / 61) + 1; return [-2300 + 61 * Math.floor(i / w), -2300 + 61 * (i % w)]; };
  const things = diff(a.things, c.things), both = Object.keys(a.places).filter((k) => k in c.places && a.places[k] !== c.places[k]), row = { name, bounds: [a.bounds, c.bounds], extent: [a.extent, c.extent], sheets: [a.sheets, c.sheets], tiles: [a.tiles, c.tiles], simple: [a.simple, c.simple], squares: [a.squares, c.squares], coarse: [a.coarse, c.coarse], horizon: [a.horizon, c.horizon], land: a.g.filter((v) => typeof v === 'number').length, heightsDiffer: gd.length, someHeights: gd.slice(0, 4).map(([v, w, i]) => [at(i), v, w]), drawnDiffer: dd.length, someDrawn: dd.slice(0, 4).map(([v, w, i]) => [at(i), v, w]), things: [Object.keys(a.things).length, Object.keys(c.things).length], thingsDiffer: things.length, someThings: things.slice(0, 3).map((k) => [k, a.things[k]?.slice(0, 160), c.things[k]?.slice(0, 160)]), placesDiffer: both.length, somePlaces: both.slice(0, 3).map((k) => [k, a.places[k], c.places[k]]), long: a.long, pill: [a.pill, c.pill], memory: [[a.geometries, c.geometries], [a.textures, c.textures]], errors: [A.errs.length, C.errs.length], grounds: a.grounds };
  row.ok = String(a.bounds) === String(c.bounds) && a.sheets === c.sheets && !gd.length && !dd.length && !things.length && String(a.horizon) === String(c.horizon) && !A.errs.length; facts.rows.push(row); if (!row.ok) facts.wrong.push(name); say(row.ok ? 'SAME ' : 'OTHER', J(row, 2600)); save();
  if (pics) { await shot(A.p, join(out, `${name}-open.png`)).catch(() => {}); await shot(C.p, join(out, `${name}-fresh.png`)).catch(() => {}); } if (!reuse) await C.close(); return row;
}
const quick = async (A, name) => { const r = await A.p.evaluate(() => { const L = window.__soulsEntity.layer; return { bounds: L.groundExtent(), sheets: !!L.land, squares: L.sectors.size, pill: document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? null, long: window.__g.long.splice(0), grounds: window.__g.grounds.slice(-4) }; }); say(name, J(r)); return r; };
const extend = async (to, m) => { const r = await god('land', 'extend', '--toward', to, '--metres', m); say('extend', to, m, r.ok, r.ms, 'ms', J(r.answer, 200)); return r; };
const undo = async () => { const r = await god('undo'); say('undo', r.ok, r.ms, 'ms', J(r.answer, 240)); return r; };
const heap = async (P) => { const c = await P.p.context().newCDPSession(P.p); await c.send('HeapProfiler.collectGarbage'); await c.send('HeapProfiler.collectGarbage'); const u = await c.send('Runtime.getHeapUsage'); await c.detach(); const g = await P.p.evaluate(() => { const i = window.__soulsEntity.renderer.info.memory; return [i.geometries, i.textures]; }); return [Math.round(u.usedSize / 1e5) / 10, Math.round((u.backingStorageSize ?? 0) / 1e5) / 10, ...g]; };
const edge = { eye: [690, 20, -90], at: [760, 5, -90] };
async function start() {
  world = await startOldPage({ template: resolve(process.env.TEMPLATE ?? 'worlds/templates/mars-two.json'), dir: join(work, 'world'), pkg: PKG, bin: process.env.V2_BIN, timeoutMs: 900_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 240)); } }); say('world stands');
  if (process.env.ONEPIECE_THEN) { await world.stop(); say('stopped; the same folder with the newer engine'); process.env.V2_BIN = process.env.ONEPIECE_THEN; process.env.V2_REPLICA_PKG = process.env.ONEPIECE_PKG; await sleep(8000); const again = () => startOldPage({ template: resolve(process.env.TEMPLATE ?? 'worlds/templates/mars-two.json'), dir: join(work, 'world'), pkg: process.env.ONEPIECE_PKG, bin: process.env.ONEPIECE_THEN, timeoutMs: 900_000 }); world = await again().catch(async (e) => { say('once more', String(e).slice(0, 200)); await sleep(15_000); return again(); }); env.SOULS_REPLICA_PKG = process.env.ONEPIECE_PKG; say('world stands again'); }
  await pairHome(); await god('status'); const D = (await god('describe')).answer; ground = D?.nodes?.find((n) => /:ground$/.test(n.kind.replace(/@.*/, '')))?.id; if (!ground) throw new Error('no ground');
  const { args } = launchArgs({ gpu: 'swiftshader' }); browser = await resolvePlaywright().chromium.launch({ headless: true, args: [...args, '--disable-dev-shm-usage', '--ignore-gpu-blocklist'], timeout: 120_000 });
}
const bench = (at) => god('place', 'eden:bench', '--in', ground, '--at', at.join(','));
/** Added, taken out, in turn, many in a minute, a size that is no whole tile. */
async function turns() {
  const A = await open('the open page'); await compare('0-start', A);
  await extend('e', 64); await sleep(3000); await compare('1-e64', A, { view: edge }); await bench([650, -90]); await sleep(3000);
  await aim(A.p, { eye: [640, 6, -90], at: [560, 2, -80] }, 1.7); await undo(); await undo(); await sleep(4000); await quick(A, 'eye 1.7 m over the edge when the land went'); await compare('2-taken-out', A);
  for (let k = 0; k < 6; k++) { await extend('e', 64); await undo(); } await sleep(4000); await compare('3-six-times-in-and-out', A);
  for (let k = 0; k < 3; k++) { await extend('w', 64 * (k + 1)); await sleep(700); await undo(); await extend('s', 128); await sleep(300); } await sleep(4000); await compare('4-in-turn', A, { view: edge });
  const s = Date.now(); for (let k = 0; k < 10; k++) await extend('ewsn'[k % 4], 64); say('ten enlargements in', Date.now() - s, 'ms'); await sleep(6000); await compare('5-ten-in-a-row', A, { view: edge });
  for (let k = 0; k < 10; k++) await undo(); await sleep(6000); await compare('6-ten-undone', A);
  await extend('e', 30); await sleep(4000); await compare('7-e30', A, { view: edge }); await undo(); await sleep(4000); await compare('8-e30-undone', A);
  const b = facts.rows.at(-1).bounds[1]; await god('land', 'extend', '--bounds', [b[0], b[1], b[2] + 100, b[3] + 20].join(',')); await sleep(4000); await compare('9-by-bounds', A, { view: edge });
}
/** Past the size at which the ground comes in sheets, and back. */
async function large() {
  const A = await open('the open page'); await extend('n', 512); await sleep(8000); await compare('1-n512', A, { view: { eye: [0, 60, -640], at: [0, 0, -900] } });
  await undo(); await sleep(6000); await compare('2-n512-undone', A); for (let k = 0; k < 3; k++) { await extend('n', 512); await sleep(k * 1200); await undo(); } await sleep(6000); await compare('3-three-times', A);
  await extend('n', 512); await sleep(6000); for (let k = 0; k < 3; k++) { await extend('n', 64); await sleep(2500); await quick(A, `in the same squares ${k}`); } await sleep(6000); await compare('4-n512-and-three-64', A, { view: { eye: [0, 260, -500], at: [0, 0, -1200] } });
  await compare('4b-seen-from-afar', A, { view: { eye: [0, 200, 500], at: [0, 0, -1300] } });
  await undo(); await undo(); await sleep(6000); await compare('5-two-undone', A, { view: { eye: [0, 60, -640], at: [0, 0, -1000] } }); await bench([20, -1000]); await sleep(3000); await extend('e', 256); await sleep(6000); await compare('6-e256-with-a-bench', A, { view: { eye: [0, 60, -900], at: [20, 0, -1000] } });
  const s = Date.now(); for (let k = 0; k < 8; k++) await extend('ew'[k % 2], 64); say('eight in', Date.now() - s, 'ms'); await sleep(8000); await compare('7-eight-in-a-row', A);
}
/** The line is lost in the middle of an edit. */
async function line() {
  const A = await open('the open page', { block: true }), all = () => true, files = (u) => /\/f\//.test(u);
  blocked = files; await extend('n', 512); await sleep(12_000); say('sheets held back:', aborted); await quick(A, 'the part is here, its sheets are not'); await aim(A.p, 'mid'); const h = await holds(A.p); facts.half = { bounds: h.bounds, sheets: h.sheets, land: h.g.filter((v) => typeof v === 'number').length }; blocked = null; await sleep(12_000); await compare('1-sheets-late', A);
  await undo(); await sleep(5000); blocked = files; await extend('n', 512); await sleep(6000); blocked = all; await sleep(2000); await undo(); await sleep(18_000); await quick(A, 'no line'); blocked = null; await sleep(20_000); await compare('2-line-lost-half-way-small-again', A);
  blocked = all; await extend('e', 64); await extend('n', 512); await bench([500, -900]); await sleep(25_000); blocked = null; await sleep(20_000); await compare('3-all-of-it-without-a-line', A);
  blocked = all; await extend('e', 128); await sleep(20_000); blocked = null; await sleep(20_000); await compare('4-larger-still-without-a-line', A, { view: { eye: [600, 60, -90], at: [860, 0, -90] } });
  blocked = all; await undo(); await sleep(75_000); blocked = null; await sleep(25_000); await compare('5-a-long-time-away', A);
}
/** Looking back. */
const look = (p) => p.evaluate(() => { const E = window.__soulsEntity, L = E.layer, P = document.querySelector('[data-time-panel]'), t = P?.querySelector('[data-moment-clock]')?.dataset.momentClock; return { mode: P?.dataset.timePanel ?? null, tick: t ? Number(t) : null, server: window.__soulsV2?.takes?.serverTick ?? null, busy: !!P?.querySelector('.time-line-at[data-loading]'), day: P?.querySelector('.time-panel-day')?.textContent?.trim() ?? null, bounds: L.groundExtent(), sheets: !!L.land }; });
const TICK = 50_000;
async function drag(p, us) { const L = p.locator('.time-line'), box = await L.boundingBox(), [a, b] = await L.evaluate((n) => [Number(n.getAttribute('aria-valuemin')) * 1e6, Number(n.getAttribute('aria-valuemax')) * 1e6]); const now = await L.evaluate((n) => { const h = n.querySelector('.time-line-at').getBoundingClientRect(); return h.left + h.width / 2; }), x = box.x + (us - a) / (b - a) * box.width, y = box.y + box.height / 2; await p.mouse.move(Math.min(now, box.x + box.width - 1), y); await p.mouse.down(); for (let k = 1; k <= 10; k++) { await p.mouse.move(now + (x - now) * k / 10, y); await sleep(60); } await p.mouse.up(); }
async function goTo(P, us) { const p = P.p; if (!await p.locator('[data-time-panel]').isVisible().catch(() => false)) { await p.locator('.time-pill').click({ timeout: 20_000 }); await p.locator('.time-line').waitFor({ timeout: 30_000 }); await sleep(2500); } const s = Date.now(); await drag(p, us); let l; do { await sleep(400); l = await look(p); } while (Date.now() - s < 90_000 && !(l.mode === 'recorded' && !l.busy && l.tick && !/loading|finding/i.test(l.day ?? ''))); await p.locator('[aria-label="Pause"]').click({ timeout: 6000 }).catch(() => {}); await sleep(6000); l = await look(p); say(P.who, 'at', l.tick ? ((l.tick * TICK - us) / 1e6).toFixed(1) : null, 's from the moment asked', J(l)); return l; }
async function past() {
  const A = await open('the open page'), us = async () => (await look(A.p)).server * TICK, T = {}; await sleep(20_000); T.before = await us(); await sleep(45_000);
  await extend('e', 128); const b = await bench([680, -90]); T.b = b.answer?.names?.['1'] ?? null; await sleep(15_000); T.added = await us(); await compare('1-live', A, { view: edge }); await sleep(45_000);
  await undo(); await undo(); await sleep(15_000); T.out = await us(); await sleep(45_000); await extend('n', 512); await sleep(15_000); T.large = await us(); await sleep(75_000); await quick(A, 'large now'); facts.T = T;
  const C = await open('fresh page looking back');
  for (const [name, at] of [['2-before', T.before], ['3-while-it-was-there', T.added], ['4-after-it-went', T.out], ['5-large', T.large]]) { const l = await goTo(A, at), m = await goTo(C, at); facts[`at-${name}`] = [l, m]; const r = await compare(name, A, { view: edge, reuse: C }); r.moment = [l.tick, m.tick]; }
  for (const P of [A, C]) { await P.p.locator('.time-panel-live').click({ timeout: 10_000 }).catch((e) => say('no live', String(e).slice(0, 120))); await sleep(8000); } await C.close(); await compare('6-live-again', A);
  // small worlds only from here: the past of a world that is told by tiles
  await undo(); await sleep(6000); await compare('7-small-again', A, { view: edge }); const S = await open('fresh page, small now');
  for (const [name, at] of [['8-before', T.before], ['9-while-it-was-there', T.added]]) { const l = await goTo(A, at), m = await goTo(S, at); facts[`at-${name}`] = [l, m]; await compare(name, A, { view: edge, reuse: S }); }
  // land comes while the page looks back
  await goTo(A, T.before); await extend('e', 64); await sleep(9000); await quick(A, 'land came while it looks back'); facts.whilePast = await look(A.p); await A.p.locator('.time-panel-live').click({ timeout: 10_000 }).catch(() => {}); await sleep(9000); await S.close(); await compare('10-live-after-an-edit-while-looking-back', A, { view: edge });
}
/** Somebody stands on the new land when it is taken out. */
async function stands() {
  await extend('e', 128); seat = await pairSeat({ world: { ...world.world, world: world.slug }, dir: join(work, 'seats'), label: 'walker', name: 'Walker', pkg: env.SOULS_REPLICA_PKG }).catch(async (e) => { say('seat by slug', String(e).slice(0, 160)); return pairSeat({ world: world.world, dir: join(work, 'seats2'), label: 'walker', name: 'Walker', pkg: env.SOULS_REPLICA_PKG }); });
  say('in', J(await seat.join(), 200)); const A = await open('the open page'); const where = () => A.p.evaluate(() => { const v = window.__soulsV2, E = window.__soulsEntity; let e = {}; try { e = E.transportFrame()?.entities ?? {}; } catch { /* none */ } return [...v.souls.values()].map((s) => { const q = e[s.entityId]?.p; return q ? [s.name, ...q.map((n) => Math.round(n * 100) / 100), E.layer.groundAt(q[0], q[2])] : [s.name, null]; }); });
  say('stands', J(await where())); for (const x of [150, 300, 450, 590, 660]) { const r = await seat.cli('walk', `${x},-90`, '--wait'); say('walk', x, J(r, 240)); } await sleep(4000); say('stands', J(facts.stood = await where())); await aim(A.p, { eye: [640, 12, -70], at: [660, 2, -90] }); await shot(A.p, join(out, 'stands-before.png'));
  const u = await undo(); facts.undoUnder = [u.ok, J(u.answer ?? u.out, 600)]; await sleep(6000); say('after the undo', J(facts.after = await where())); await shot(A.p, join(out, 'stands-after.png')); await compare('1-with-somebody-there', A, { view: edge }); const w = await seat.cli('walk', '560,-90', '--wait'); say('walks on', J(w, 240)); await sleep(3000); say('stands', J(facts.end = await where()));
}
/** Small enlargements: most of a creator's steps are no whole tile, and some add none. */
async function small() {
  const A = await open('the open page'); await compare('0-start', A);
  for (let k = 1; k <= 6; k++) { await extend('e', 50); await sleep(4000); await compare(`${k}-e50`, A, { view: edge, pics: k > 3 }); }
  await undo(); await sleep(4000); await compare('7-one-undone', A, { view: edge }); await extend('e', 10); await sleep(4000); await compare('8-e10', A, { view: edge });
}
/** A large world enlarged inside the same squares of 256 m, its edge seen from afar. */
async function afar() {
  const A = await open('the open page'), v = { eye: [250, 420, 150], at: [250, 0, -950] }; await extend('e', 512); await extend('n', 192); await sleep(20_000); await compare('0-large', A, { view: v });
  for (let k = 1; k <= 3; k++) { await extend('n', 64); await sleep(8000); await compare(`${k}-n64`, A, { view: v }); }
  await undo(); await undo(); await sleep(8000); await compare('4-two-undone', A, { view: v });
}
/** Pages opened right after an edit: when does each show the land as it is? */
async function fresh() {
  const right = async (P, want) => { const s = Date.now(); let b; do { b = await P.p.evaluate(() => [String(window.__soulsEntity?.layer?.groundExtent()), window.__soulsEntity?.layer?.groundShown?.size, !!window.__soulsEntity?.layer?.groundMaker, window.__g.grounds.slice(-6)]).catch(() => null); if (b?.[0] === want) return [Date.now() - s, b]; await sleep(1500); } while (Date.now() - s < 240_000); return [-1, b]; };
  const said = (r) => String(JSON.parse(J(r.answer?.did ?? '').match(/\[(.*?)\]/)?.[0] ?? '[]')); facts.fresh = [];
  for (const [to, m] of [['e', 64], ['s', 128], ['w', 192], ['s', 128]]) { const r = await extend(to, m), want = said(r), P = await open(`right after ${to}${m}`), t = await right(P, want); facts.fresh.push([to, m, want, ...t]); say(t[0] >= 0 ? 'SAME ' : 'OTHER', 'right after', to, m, 'wanted', want, 'ms after it was ready', J(t, 900)); if (t[0] < 0) facts.wrong.push(`fresh ${to}${m}`); await P.close(); }
}
/** Land added, taken out, other land added: a page opened then, for two minutes, and what its reader told it of the ground. */
async function undone() {
  facts.undone = []; const see = async (name, want) => { const P = await open(name), rows = []; for (let k = 0; k < 9; k++) { rows.push(await P.p.evaluate(() => { const L = window.__soulsEntity?.layer; return [String(L?.groundExtent()), L?.groundShown?.size ?? null, !!L?.groundMaker, L?.groundMaker?.busy ?? null, document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? null]; }).catch(() => null)); if (rows.at(-1)?.[1] === want && k > 1) break; await sleep(12_000); }
    const g = await P.p.evaluate(() => window.__g.grounds.filter((q) => q[1] !== 'square')); facts.undone.push([name, want, rows, g]); const ok = rows.at(-1)?.[1] === want; say(ok ? 'SAME ' : 'OTHER', name, 'wanted', want, 'tiles; seen', J(rows, 1400)); say('told', J(g, 1400)); if (!ok) facts.wrong.push(name); save(); await P.close(); };
  await see('at first', 400); await extend('e', 64); await see('one enlargement', 420); await undo(); await see('taken out', 400); await extend('s', 128); await see('other land after that', 440); await sleep(70_000); await see('the same a minute later', 440); await extend('s', 64); await see('and once more', 460);
}
/** Hours: many edits on one page, its memory after each round. */
async function hours() {
  const A = await open('the open page'); await aim(A.p, 'mid'); await calm(A.p); facts.heap = [['start', ...await heap(A)]]; say('heap MB, buffers MB, geometries, textures', J(facts.heap.at(-1))); const N = Number(process.env.ROUNDS ?? 5);
  const round = async (name, n, f) => { for (let r = 0; r < N; r++) { for (let k = 0; k < n; k++) await f(k); await sleep(5000); await calm(A.p); facts.heap.push([`${name} ${(r + 1) * n}`, ...await heap(A)]); say('heap', J(facts.heap.at(-1))); save(); } };
  await round('hill and undo', 6, async () => { await god('land', 'hill', '--at', '300,300', '--height', '6', '--radius', '20'); await sleep(900); await undo(); await sleep(900); });
  await round('e64 and undo', 8, async () => { await extend('e', 64); await sleep(900); await undo(); await sleep(900); });
  await round('n512 and undo', 6, async () => { await extend('n', 512); await sleep(3500); await undo(); await sleep(2500); }); await compare('after-it-all', A);
}
try {
  await start(); await ({ turns, phone: turns, large, phonelarge: large, line, past, stands, hours, small, afar, fresh, undone, phonefresh: fresh, old: async () => { await turns(); }, oldlarge: large, onepiece: async () => { await extend('e', 64); await undo(); await large(); } }[CASE])(); facts.done = true;
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); facts.wrong.push('failed ' + String(e).slice(0, 300)); }
save(); try { copyFileSync(join(world.world.dir, 'logs/worldd.log'), join(out, 'worldd.log')); } catch { /* none */ }
say('END', facts.done ? 'done' : 'NOT done', 'other:', J(facts.wrong)); await down(); process.exit(0);
