// Two hundred changes of the ground within a minute of a copied world, looked back at on a real page. Fake minds, a local test world.
//   node dug.mjs <out folder> <work folder>
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../playtest/arena/new-engine/seat.mjs';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { shot, waitLive, watchConsole } from '../first-day/page.mjs';

const { take } = await import(process.env.PAGE_LINE);
const { decode } = await import(pathToFileURL(resolve('apps/web/node_modules/cborg/cborg.js')).href);
const keys = await import(pathToFileURL(resolve('apps/web/src/v2-engine/history-keys.ts')).href);
const out = resolve(process.argv[2]), work = resolve(process.argv[3]);
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms)), MIN = 60e6, TICK_US = 50_000;
const say = (...a) => console.log('      ' + ((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const facts = { pages: {} }, save = () => writeFileSync(join(out, 'dug.json'), JSON.stringify(facts, null, 1));
const SRC = resolve(process.env.SOUL_CLIENT_SRC), GOD = join(SRC, 'creator/souls-god.mjs'), PKG = process.env.V2_REPLICA_PKG;
const home = join(work, 'home/.souls');
const { requestOf, godSeats } = await import(pathToFileURL(GOD).href), { call } = await import(pathToFileURL(join(SRC, 'daemon/client.mjs')).href);
const env = { PATH: process.env.PATH, HOME: join(work, 'home'), SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR };
const lastJson = (t) => { for (const l of String(t).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };
function node(args, { timeoutMs = 120_000, onText } = {}) {
  return new Promise((ok) => {
    const start = Date.now(), p = spawn(process.execPath, args, { env, cwd: work, stdio: ['ignore', 'pipe', 'pipe'] });
    let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), timeoutMs);
    p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; });
    p.on('close', (code) => { clearTimeout(t); ok({ code, ms: Date.now() - start, out: o, err: e, answer: lastJson(o) }); });
  });
}
const god = async (...w) => { const r = await node([GOD, ...w.map(String)]); r.ok = r.code === 0 && r.answer?.ok !== false; if (!r.ok) say('god', w.join(' ').slice(0, 80), 'NOT OK', (r.out + r.err).trim().slice(0, 300)); return r; };

let world = null, turn = null, seat = null, code = 0, walking = true, over = false; const browsers = new Set();
async function down(why) {
  over = true;
  for (const b of browsers) await Promise.race([b.close().catch(() => {}), sleep(10_000)]);
  turn?.release(why); turn = null;
  await Promise.race([Promise.all([node([GOD, 'quit'], { timeoutMs: 10_000 }), seat?.stop()]), sleep(12_000)]).catch(() => {});
  const w = world; world = null; if (w) await Promise.race([w.stop().catch((e) => say('stop', String(e))), sleep(30_000)]);
}
for (const s of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(s, async () => { await down('stopped'); process.exit(143); });
setTimeout(async () => { say('its time is over: ended'); facts.failed = 'time'; save(); await down('time'); process.exit(3); }, Number(process.env.MINUTES ?? 27) * 60_000).unref();

async function pairHome() {
  const grant = `creator-${JSON.parse(readFileSync(join(world.world.dir, 'world/world.json'), 'utf8')).creator}`; let approved = false;
  const paired = await node([join(SRC, 'pair/pair.mjs'), '--directory', world.world.directory, '--world', world.slug, '--gateway', world.world.gateway, '--device', 'gap', '--label', 'gap', '--creator', grant], { onText: async (o) => {
    const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve');
    if (!asked || approved) return; approved = true;
    const r = await fetch(new URL('/v1/pair/approve', world.world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
    if (r.status !== 200) say('approval', r.status, (await r.text()).slice(0, 200));
  } });
  if (paired.code !== 0) throw new Error(`pairing: ${paired.out.slice(-400)} ${paired.err.slice(-300)}`);
}
/** A page of its own in a browser of its own. */
async function open(who) {
  const b = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] }); browsers.add(b);
  const p = await (await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, locale: 'en-US' })).newPage(), con = watchConsole(p), t = Date.now(), bad = []; p.on('response', (r) => { if (r.status() >= 400) bad.push([r.status(), new URL(r.url()).pathname.split('/').slice(-4).join('/')]); });
  await p.goto(world.page); const live = await waitLive(p, 120);
  await p.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.layer?.model?.entities?.size, null, { timeout: 90_000 });
  await fly(p); await sleep(1000);
  say(who, 'open, live', live, 's; ready after', ((Date.now() - t) / 1000).toFixed(1), 's');
  return { who, b, p, con, bad, close: async () => { await b.close().catch(() => {}); browsers.delete(b); } };
}
let spot = [0, 0], ids = {}, soulId = null, far = [0, 0];
const fly = (p) => p.evaluate((aim) => {
  const detail = { ...aim, taken: false }; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail }));
  if (!detail.taken) { const s = window.__soulsEntity; s.controls.target.set(aim.x, aim.y, aim.z); s.camera.position.set(aim.x - aim.distance * 0.6, aim.y + aim.distance * 0.5, aim.z + aim.distance * 0.6); s.controls.update?.(); }
}, { x: spot[0], y: 1, z: spot[1], distance: 420 });
/** What the page shows this moment: the panel's words, the moment, where the marked things, the Soul and the land are. */
const look = (p) => p.evaluate(({ ids, far }) => {
  const E = window.__soulsEntity, L = E?.layer, v = window.__soulsV2, P = document.querySelector('[data-time-panel]'), q = (s) => document.querySelector(s)?.textContent?.trim() ?? null;
  const own = (id) => { if (/^[eh]_[a-z0-9]{4,12}$/.test(id)) return id; id = id.replace(/-(\d+)$/, '.$1'); let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619); let h2 = h ^ 0x9e3779b9; for (let i = id.length - 1; i >= 0; i--) h2 = Math.imul(h2 ^ id.charCodeAt(i), 16777619); return `e_v${((h >>> 0).toString(36) + (h2 >>> 0).toString(36)).slice(0, 11)}`; };
  const at = (id) => { const o = L?.drawn?.get?.(id)?.obj ?? L?.drawn?.get?.(own(id))?.obj; if (!o) return null; let vis = true; for (let n = o; n; n = n.parent) if (!n.visible) vis = false; return [+o.position.x.toFixed(2), +o.position.z.toFixed(2), vis ? 'seen' : 'hidden']; };
  let ents = {}; try { ents = E.transportFrame()?.entities ?? {}; } catch { /* none */ }
  const soul = v?.souls ? [...v.souls.values()].map((s) => { const e = ents[s.entityId]; return e?.p ? [+e.p[0].toFixed(2), +e.p[2].toFixed(2), s.doing ?? null] : null; })[0] ?? null : null;
  let land = null; try { land = L.groundAt(far[0], far[1]); } catch { /* none */ }
  const t = P?.querySelector('[data-moment-clock]')?.dataset.momentClock;
  return { wall: Date.now(), mode: P?.dataset.timePanel ?? null, tick: t ? Number(t) : null, drawn: E?.depictedTick ?? null, server: v?.takes?.serverTick ?? null, clock: q('[data-moment-clock]'), day: q('.time-panel-day'), busy: !!P?.querySelector('.time-line-at[data-loading]'),
    play: P?.querySelector('[aria-label="Pause"],[aria-label="Play"]')?.getAttribute('aria-label') ?? null, pill: q('[data-viewer-status]'), says: [...document.querySelectorAll('[role=alert],[role=status],.viewer-status')].filter((n) => n.offsetParent !== null && !n.classList.contains('time-panel-day')).map((n) => n.textContent.trim().slice(0, 140)).filter(Boolean),
    error: v?.error ? String(v.error).slice(0, 200) : null, bench: ids.bench ? at(ids.bench) : null, chair: ids.chair ? at(ids.chair) : null, soul, land: typeof land === 'number' ? +land.toFixed(2) : null, things: L?.model?.entities?.size ?? null };
}, { ids, far });
const worldUs = async (p) => (await look(p)).server * TICK_US;
const mmss = (us) => { const s = (us - facts.gap[0]) / 1e6; return `${s < 0 ? '−' : '+'}${Math.abs(s).toFixed(1)}s`; };
/** A drag of the timeline's handle to world time `us`, as a hand does it. */
async function drag(p, us) {
  const L = p.locator('.time-line'), box = await L.boundingBox(), [a, b] = await L.evaluate((n) => [Number(n.getAttribute('aria-valuemin')) * 1e6, Number(n.getAttribute('aria-valuemax')) * 1e6]);
  const now = await L.evaluate((n) => { const h = n.querySelector('.time-line-at').getBoundingClientRect(); return h.left + h.width / 2; }), x = box.x + (us - a) / (b - a) * box.width, y = box.y + box.height / 2;
  await p.mouse.move(Math.min(now, box.x + box.width - 1), y); await p.mouse.down();
  for (let k = 1; k <= 12; k++) { await p.mouse.move(now + (x - now) * k / 12, y); await sleep(30); }
  await p.mouse.up();
}
const all = (p) => p.evaluate(() => { const L = window.__soulsEntity.layer, o = {}, d = {}, g = []; for (const [k, e] of L.model.entities) o[k] = JSON.stringify(e);
  for (const [k, r] of L.drawn) { const q = r?.obj; if (!q) continue; let vis = true; for (let n = q; n; n = n.parent) if (!n.visible) vis = false; d[k] = [q.position.x, q.position.y, q.position.z, q.quaternion.y].map((v) => +v.toFixed(2)).join() + (vis ? '' : ' hidden'); }
  for (let x = -950; x <= 950; x += 50) for (let z = -950; z <= 950; z += 50) { let h = null; try { h = L.groundAt(x, z); } catch { /* none */ } g.push(typeof h === 'number' ? +h.toFixed(2) : null); } return { o, d, g }; });

const STILL = Number(process.env.STILL_MS ?? 3000);
let digs = [];
/** The ground where it is dug, in the order of the digs: metres. */
const ground = (p) => p.evaluate((at) => { const L = window.__soulsEntity.layer; return at.map(([x, z]) => { try { const h = L.groundAt(x, z); return typeof h === 'number' ? +h.toFixed(3) : null; } catch { return null; } }); }, digs.map((d) => d.at));
/** The ground there once the picture of it stands still: the page exchanges its tiles while it draws. */
async function still(P) {
  let g = await ground(P.p), since = Date.now(); const t = Date.now();
  while (Date.now() - since < STILL && Date.now() - t < 60_000) { await sleep(400); const n = await ground(P.p); if (n.some((h, i) => h !== g[i])) { g = n; since = Date.now(); } }
  P.stood = Date.now() - t; return g;
}
/** The renderers' memory, MB: the largest process of the browser, and all of them. */
async function memory(P) {
  const c = await P.b.newBrowserCDPSession(), { processInfo } = await c.send('SystemInfo.getProcessInfo'); await c.detach();
  const ids = processInfo.filter((x) => x.type === 'renderer').map((x) => x.id), rss = ids.map((id) => { try { return Math.round(Number(execFileSync('ps', ['-o', 'rss=', '-p', String(id)], { encoding: 'utf8' }).trim()) / 1024); } catch { return 0; } });
  return Math.max(0, ...rss);
}
/** What the ground must be at `us` (world time; null: the present) by the digs' own answers: before a dig as it was, after it as
 *  asked. A dig within 2.5 s of the moment may show or not: null. */
let WAS = [], NEXT = 0;
const must = (us) => digs.map((d, i) => { if (us === null) return d.ok ? d.h : WAS[i]; const s = (us - NEXT) / 1e6 - d.done; return Math.abs(s) < 2.5 ? null : s > 0 && d.ok ? d.h : WAS[i]; });
const wrong = (g, want) => want.map((w, i) => (w === null || (g[i] !== null && Math.abs(g[i] - w) < 0.02) ? null : [i, g[i], w])).filter(Boolean);
/** Waits until the page's ground is what it must be; says how long that took and what was wrong at the end. */
async function settle(P, us, ms = Number(process.env.SETTLE_MS ?? 60_000)) {
  const t = Date.now(), want = must(us); let w = wrong(await ground(P.p), want); const first = w.length;
  while (w.length && Date.now() - t < ms) { await sleep(250); w = wrong(await ground(P.p), want); }
  return { right: !w.length, afterMs: Date.now() - t, wrongAtFirst: first, wrong: w.length, which: w.slice(0, 8), open: want.filter((x) => x === null).length, raised: want.filter((x, i) => x !== null && x !== WAS[i]).length };
}
async function openPanel(p) { if (!await p.locator('[data-time-panel]').isVisible().catch(() => false)) { await p.locator('.time-pill').click({ timeout: 10_000 }); await p.locator('.time-line').waitFor({ timeout: 15_000 }); await sleep(1500); } }
const press = (p, name) => p.locator(`[aria-label="${name}"]`).click({ timeout: 5000 }).then(() => true, () => false);
/** To the moment `us`, and there still. */
async function goTo(P, us) {
  const p = P.p, t = Date.now(); let l, most = 0; await drag(p, us);
  do { await sleep(150); l = await look(p); most = Math.max(most, await memory(P)); } while (Date.now() - t < 60_000 && !(l.mode === 'recorded' && !l.busy && l.tick && !/loading|finding/.test(l.day ?? '')));
  const took = Date.now() - t; await press(p, 'Pause'); await sleep(800); l = await look(p); const us2 = (l.tick ?? 0) * TICK_US, s = await settle(P, us2); return { l, took, most, us: us2, s };
}
const things = (a, c) => { const diff = (x, y) => [...new Set([...Object.keys(x), ...Object.keys(y)])].filter((i) => x[i] !== y[i]); const both = Object.keys(a.d).filter((k) => k in c.d); return { things: Object.keys(a.o).length, differ: diff(a.o, c.o).length, drawn: both.length, drawnDiffer: both.filter((k) => a.d[k] !== c.d[k]).length, landPoints: a.g.length, landDiffer: a.g.filter((v, i) => v !== c.g[i]).length }; };

try {
  mkdirSync(join(work, 'world'), { recursive: true }); mkdirSync(home, { recursive: true });
  world = await startOldPage({ template: resolve('worlds/templates/hello-hamlet.json'), dir: join(work, 'world'), pkg: PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 200)); } });
  const meta = JSON.parse(readFileSync(join(world.world.dir, 'world/world.json'), 'utf8')); facts.fork = meta.fork ?? false; say('world stands; a copied world:', facts.fork); if (!facts.fork) throw new Error('not a copied world');
  await pairHome();
  const map = (await god('map')).answer; spot = map?.arrives ?? [0, 0]; say('map', JSON.stringify(map).slice(0, 300));
  turn = await take({ say });
  // the middle of a tile of its own for each: 12 to 7 tiles from the middle, never where people stand
  const tiles = []; for (let x = -8; x < 8; x++) for (let z = -8; z < 8; z++) if (Math.max(Math.abs(x + 0.5), Math.abs(z + 0.5)) > 3 && !(z === 7 && (x === 0 || x === -1))) tiles.push([x * 64 + 32, z * 64 + 32]);
  tiles.sort((a, b) => ((a[0] * 7 + a[1] * 13) % 101 + 101) % 101 - ((b[0] * 7 + b[1] * 13) % 101 + 101) % 101 || a[0] - b[0] || a[1] - b[1]);
  digs = tiles.slice(0, 200).map((at, n) => ({ at, h: 5 + (n % 5) })); say(tiles.length, 'tiles,', digs.length, 'digs');
  const A = await open('page open all along'); facts.memory = { start: await memory(A) }; const was = await still(A); await shot(A.p, join(out, '0-start.png'));
  say('ground known at', was.filter((h) => h !== null).length, 'of', was.length); if (was.includes(null)) throw new Error('no ground at a place to dig');
  // the minutes count from the world's own first change: read from its stored minutes' names
  const minuteOf = () => { const base = join(world.world.dir, 'world/history/bundles'); const f = readdirSync(base).flatMap((d) => (statSync(join(base, d)).isDirectory() ? readdirSync(join(base, d)) : [])).filter((n) => /^\d{20}-/.test(n)); return f.length ? Number(BigInt(f.sort()[0].slice(0, 20)) % 60000000n) : 0; };
  await god('land', 'hill', '--at', '0,480', '--height', '5', '--radius', '20'); await sleep(8000); const phase = minuteOf(); say('its minutes begin at', phase / 1e6, 's');
  let u = await worldUs(A.p); const next = (Math.floor((u - phase) / MIN) + 1) * MIN + phase; facts.gap = [next, next + MIN]; NEXT = next; WAS = was;
  while ((await worldUs(A.p)) < next + 500_000) await sleep(100);
  // one after the other, as a creator's own program sends them, through the client's own code; a quiet stretch in the middle
  const who = godSeats(home)[0], off = (await worldUs(A.p)) - Date.now() * 1000, sinceUs = () => Date.now() * 1000 + off - next;
  const one = async (d, k) => {
    const t = Date.now(); let a; d.tries = 0;
    do { d.tries++; a = await call(home, who, requestOf(['land', 'hill', '--at', d.at.join(','), '--height', String(d.h), '--radius', '20']).req, { pkg: PKG, ms: 130_000 }); } while (a?.code === 'edit.stale' && d.tries < 30);
    d.ok = a?.ok !== false; d.ms = Date.now() - t; d.done = sinceUs() / 1e6; if (k < 2 || !d.ok) say('dig', k, d.ms, 'ms, tries', d.tries, JSON.stringify(a).slice(0, 220));
  };
  const EVERY = Number(process.env.EVERY_US ?? 262_000);
  const extra = { at: tiles[210], h: 9 };
  for (let k = 0; k < digs.length; k++) { const due = 700_000 + k * EVERY + (k >= 105 ? 4e6 : 0); while (sinceUs() < due) await sleep(5); await one(digs[k], k);
    if (k === 104) { await one(extra, 0); extra.undo = await god('undo'); extra.gone = sinceUs() / 1e6; facts.undone = { at: extra.at, ok: extra.ok && extra.undo.ok, done: extra.done, gone: extra.gone }; } }
  facts.digs = digs; const took = ((await worldUs(A.p)) - next) / 1e6; facts.taken = digs.filter((d) => d.ok).length; facts.tookS = took; facts.within = digs.filter((d) => d.ok && d.done < 60).length; say(facts.taken, 'of', digs.length, 'digs taken in', took.toFixed(1), 's of the world,', facts.within, 'in the one minute'); save();
  facts.memory.live = await memory(A);
  while ((await worldUs(A.p)) < next + 60e6 + 20e6) await sleep(500);
  const size = () => { const base = join(world.world.dir, 'world/history/bundles'); return readdirSync(base).flatMap((d) => (statSync(join(base, d)).isDirectory() ? readdirSync(join(base, d)).filter((n) => /^\d{20}/.test(n)).map((n) => [((Number(n.slice(0, 20)) - next) / 1e6), statSync(join(base, d, n)).size]) : [])); }; facts.minutes = size(); say('saved minutes', JSON.stringify(facts.minutes)); facts.leftOut = readFileSync(join(world.world.dir, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /goes on without/i.test(l)); say('left out:', JSON.stringify(facts.leftOut).slice(0, 300));
  // 1. live: the page open all along against a fresh one
  const gone = (p) => p.evaluate(([x, z]) => window.__soulsEntity.layer.groundAt(x, z), extra.at);
  const now = await settle(A, null); say('live, the page open all along', JSON.stringify(now));
  const F = await open('fresh page'), is = await settle(F, null); say('live, a fresh page', JSON.stringify(is)); facts.undone.live = [await gone(A.p), await gone(F.p)];
  facts.live = { open: now, fresh: is, all: things(await all(A.p), await all(F.p)) }; say('live: the two pages', JSON.stringify(facts.live.all), 'the undone dig', JSON.stringify(facts.undone)); await shot(A.p, join(out, '1-live-open.png')); await shot(F.p, join(out, '1-live-fresh.png')); await F.close(); save();
  // 2. forwards through the minute, on the page open all along
  await openPanel(A.p); facts.memory.before = await memory(A); const b0 = await goTo(A, next - 8e6); let most = b0.most; facts.before = { at: mmss(b0.us), ...b0.s }; say('before it', JSON.stringify(facts.before));
  await press(A.p, 'Play'); const row = []; let last = null, stood = 0, since = Date.now();
  const raisedIn = (g) => digs.reduce((n, x, i) => n + (g[i] !== null && Math.abs(g[i] - x.h) < 0.02), 0);
  for (const end = Date.now() + 110_000; Date.now() < end;) {
    const l = await look(A.p), g = await ground(A.p), at = (l.tick ?? 0) * TICK_US, n = raisedIn(g), due = digs.filter((x) => x.done <= (at - next) / 1e6).length, order = digs.every((x, i) => (Math.abs(g[i] - x.h) < 0.02) === (i < n));
    most = Math.max(most, await memory(A)); row.push([+((at - next) / 1e6).toFixed(1), n, due, order, l.mode, wrong(g, must(at)).length]);
    if (l.tick === last) stood = Math.max(stood, Date.now() - since); else { last = l.tick; since = Date.now(); } if (row.length === 40) await shot(A.p, join(out, '2-in-the-minute.png')); if (at > next + 66e6) break; await sleep(400);
  }
  facts.through = { row, notInOrder: row.filter((r) => !r[3]).length, wrongLooks: row.filter((r) => r[5]).length, mostBehind: Math.max(...row.map((r) => r[2] - r[1])), mostAhead: Math.max(...row.map((r) => r[1] - r[2])), longestStandMs: stood, last: row.at(-1) }; facts.memory.through = most;
  say('through it:', row.length, 'looks; second: digs shown/done by then', row.filter((_, i) => i % 6 === 0).map((r) => `${r[0]}:${r[1]}/${r[2]}`).join(' '), JSON.stringify({ ...facts.through, row: undefined }), 'memory at most', most, 'MB'); save();
  // 3. a jump into its middle, forwards from before it and backwards from after it, against a fresh page at the same moment
  const D = await open('second fresh page'); await openPanel(D.p); facts.jumps = [];
  for (const [name, from, to] of [['forwards, the quiet middle', -20e6, 30.7e6], ['backwards, the quiet middle', 80e6, 30.7e6], ['into its first seconds', 80e6, 6e6], ['into its end', 6e6, 55e6], ['the minute after', 30e6, 75e6]]) {
    const f = await goTo(A, next + from), a = await goTo(A, next + to), d = await goTo(D, next + to), [ga, gd] = [await ground(A.p), await ground(D.p)], near = Math.abs(a.us - d.us) < 1e6;
    const r = { name, from: [mmss(f.us), f.s.right], at: mmss(a.us), fresh: mmss(d.us), tookMs: [a.took, d.took], open: a.s, freshPage: d.s, samePicture: ga.every((h, i) => h === gd[i]), differAt: ga.map((h, i) => [i, h, gd[i], digs[i].done]).filter((x) => x[1] !== x[2]).slice(0, 8), near, undone: [await gone(A.p), await gone(D.p)], all: things(await all(A.p), await all(D.p)) };
    facts.jumps.push(r); facts.memory.jumps = Math.max(facts.memory.jumps ?? 0, a.most); say('jump', JSON.stringify(r)); if (name.startsWith('forwards')) { await shot(A.p, join(out, '3-middle.png')); await shot(D.p, join(out, '3-middle-fresh.png')); } save();
  }
  // 4. back to live
  await A.p.locator('.time-panel-live').click({ timeout: 8000 }); await sleep(1500); const back = await settle(A, null), E = await open('third fresh page'), e = await settle(E, null); facts.back = { open: back, fresh: e, undone: [await gone(A.p), await gone(E.p)], all: things(await all(A.p), await all(E.p)), look: await look(A.p) }; await sleep(5000); facts.memory.after = await memory(A); say('live again', JSON.stringify(facts.back).slice(0, 900), 'memory', JSON.stringify(facts.memory)); await shot(A.p, join(out, '4-live-again.png'));
  facts.refused = Object.fromEntries([A, F, D, E].map((P) => [P.who, P.bad.slice(0, 10)])); say('answers of 400 and more', JSON.stringify(facts.refused));
  facts.console = [...new Set([...A.con.errors, ...D.con.errors])].slice(0, 20); say('console', JSON.stringify(facts.console)); save();
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); facts.failed = String(e).slice(0, 500); code = 1; let k = 0; for (const b of browsers) for (const c of b.contexts()) for (const p of c.pages()) await shot(p, join(out, `failed-${k++}.png`)).catch(() => {}); }
finally {
  save(); try { if (world) { copyFileSync(join(world.world.dir, 'logs/worldd.log'), join(out, 'worldd.log')); copyFileSync(join(world.world.dir, 'world/health.json'), join(out, 'health.json')); } } catch (e) { say('copy', String(e)); }
  await down(code ? 'failed' : 'done'); say('all down');
}
process.exit(code);
